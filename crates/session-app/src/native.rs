//! Optional local Codex bridge. The reader never gains write access to a client file.
use super::*;
use serde_json::{Value, json};
use std::{
    fs::File,
    io::{BufRead, BufReader, Read, Write},
    process::{Child, Command, Stdio},
    sync::mpsc::{Receiver, sync_channel},
    time::Duration,
};

struct Server {
    child: Child,
    lines: Receiver<Value>,
    seq: u32,
}
impl Drop for Server {
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        for _ in 0..10 {
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                return;
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
fn absolute(key: &str) -> Result<PathBuf> {
    let path = std::env::var_os(key)
        .map(PathBuf::from)
        .with_context(|| format!("未授权。需设置 {key} 的绝对路径"))?;
    validate_path(&path)?;
    path.canonicalize().context("无法核对授权路径")
}
fn digest(path: &Path) -> Result<String> {
    validate_path(path)?;
    let file = File::open(path)?;
    let mut hash = blake3::Hasher::new();
    let n = std::io::copy(&mut file.take(268435457), &mut hash)?;
    ensure!(n <= 268435456, "来源超过预算");
    Ok(hash.finalize().to_hex().to_string())
}

impl Server {
    fn launch(exe: &Path, home: &Path) -> Result<Self> {
        let mut cmd = Command::new(exe);
        cmd.args(["app-server", "--listen", "stdio://"])
            .current_dir(home)
            .env("CODEX_HOME", home)
            .env("CODEX_SQLITE_HOME", home)
            .env("CODEX_DISABLE_UPDATE_CHECK", "1")
            .env_remove("CODEX_THREAD_ID")
            .env_remove("CODEX_APP_SERVER_URL")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let mut child = cmd.spawn().context("无法启动指定 Codex")?;
        let mut reader = BufReader::new(child.stdout.take().context("缺少标准输出")?);
        let (tx, lines) = sync_channel(4);
        std::thread::spawn(move || {
            loop {
                let mut buf = Vec::new();
                if !matches!(
                    reader.by_ref().take(1_048_577).read_until(b'\n', &mut buf),
                    Ok(1..=1_048_576)
                ) {
                    break;
                }
                let Ok(v) = serde_json::from_slice::<Value>(&buf) else {
                    break;
                };
                if v.get("id").is_some() && tx.send(v).is_err() {
                    break;
                }
            }
        });
        let mut srv = Self {
            child,
            lines,
            seq: 0,
        };
        let init=srv.call("initialize",json!({"clientInfo":{"name":"loretrail","title":"LoreTrail","version":env!("CARGO_PKG_VERSION")},"capabilities":{"experimentalApi":true}}))?;
        let reported = init["codexHome"].as_str().context("缺少 Codex 主目录")?;
        ensure!(
            Path::new(reported).canonicalize()? == home,
            "Codex 主目录不符"
        );
        ensure!(
            init["userAgent"]
                .as_str()
                .is_some_and(|v| v.starts_with("loretrail/0.177.1 ")),
            "原生操作目前只验证了 Codex CLI 0.177.1"
        );
        srv.send(&json!({"method":"initialized","params":{}}))?;
        Ok(srv)
    }
    fn send(&mut self, data: &Value) -> Result<()> {
        let input = self.child.stdin.as_mut().context("连接已关闭")?;
        writeln!(input, "{data}")?;
        input.flush()?;
        Ok(())
    }
    fn exchange(&mut self, method: &str, params: Value) -> Result<Value> {
        self.seq += 1;
        self.send(&json!({"id":self.seq,"method":method,"params":params}))?;
        let v = self
            .lines
            .recv_timeout(Duration::from_secs(6))
            .context("Codex 超时或响应异常")?;
        ensure!(
            v["id"] == self.seq && v.get("method").is_none(),
            "响应不匹配"
        );
        Ok(v)
    }
    fn call(&mut self, method: &str, params: Value) -> Result<Value> {
        let mut response = self.exchange(method, params)?;
        ensure!(
            response.get("error").is_none() && response["result"].is_object(),
            "Codex 未确认 {method}"
        );
        Ok(response["result"].take())
    }
    fn thread(&mut self, id: &str, cwd: &str) -> Result<PathBuf> {
        let result = self.call("thread/read", json!({"threadId":id,"includeTurns":false}))?;
        let t = &result["thread"];
        ensure!(
            t["id"] == id
                && t["ephemeral"] == false
                && t["cwd"]
                    .as_str()
                    .is_some_and(|s| session_providers::same_project(cwd, s)),
            "Codex 返回的身份或项目不符"
        );
        ensure!(
            matches!(t["status"]["type"].as_str(), Some("notLoaded" | "idle")),
            "Codex 未报告空闲"
        );
        ensure!(
            matches!(
                t["source"].as_str(),
                Some("cli" | "vscode" | "appServer" | "exec")
            ) && ["parentThreadId", "forkedFromId", "attachedToThreadId"]
                .iter()
                .all(|k| t.get(k).is_some_and(Value::is_null)),
            "拒绝子会话、挂接会话或分支"
        );
        let path = PathBuf::from(t["path"].as_str().context("来源路径未知")?);
        validate_path(&path)?;
        Ok(path.canonicalize()?)
    }
    fn no_children(&mut self, id: &str) -> Result<()> {
        for archived in [false, true] {
            let list=self.call("thread/list",json!({"ancestorThreadId":id,"archived":archived,"limit":1,"modelProviders":[],"sourceKinds":["cli","vscode","exec","appServer","subAgent","subAgentReview","subAgentCompact","subAgentThreadSpawn","subAgentOther","unknown"]}))?;
            ensure!(
                list["data"].as_array().is_some_and(Vec::is_empty)
                    && list.get("nextCursor").is_some_and(Value::is_null),
                "存在下级会话或无法排除级联影响"
            );
        }
        Ok(())
    }
}

pub(super) struct Bridge {
    rpc: Server,
    path: PathBuf,
    hash: String,
    cwd: String,
    id: String,
    home: PathBuf,
    pub binding: String,
    _lock: File,
}
impl Bridge {
    pub fn prepare(manager: &Manager, card: &Card) -> Result<Self> {
        let sid = card.id();
        let loc = manager.db.location(&sid)?;
        let source = loc.source;
        let home = absolute("LORETRAIL_CODEX_HOME")?;
        let exe = absolute("LORETRAIL_CODEX_BIN")?;
        ensure!(
            exe.is_file()
                && exe.file_name().and_then(|n| n.to_str())
                    == Some(if cfg!(windows) { "codex.exe" } else { "codex" }),
            "仅接受可信 Codex 可执行文件"
        );
        ensure!(
            home == source.root
                && source.host == manager.db.host()?
                && source.profile == "default"
                && source.provider == Provider::Codex,
            "只允许本机默认档案，须登记完整 Codex 主目录"
        );
        ensure!(
            manager
                .registrations()?
                .iter()
                .any(|r| r.source == source && r.status == "ready"),
            "请先完整刷新来源"
        );
        let lock = File::options()
            .write(true)
            .create(true)
            .truncate(false)
            .open(manager.config.file().with_extension("native-lock"))?;
        lock.try_lock().context("同一分区已有原生操作")?;
        let id = card.head.key.native_id.clone();
        ensure!(uuid::Uuid::parse_str(&id).is_ok(), "需要原生 UUID");
        let path = home.join(&loc.name);
        validate_path(&path)?;
        let path = path.canonicalize()?;
        let from = if card.head.archive == Archive::Archived {
            "archived_sessions"
        } else {
            "sessions"
        };
        ensure!(
            path.starts_with(home.join(from)) && loc.name.ends_with(&format!("-{id}.jsonl")),
            "只接受匹配的未压缩 Codex 原生记录"
        );
        let rec = manager.read_source(&sid)?;
        ensure!(
            rec.head.revision == card.head.revision
                && rec.head.activity == Activity::Ended
                && rec.head.coverage == Coverage::Fresh
                && rec.head.relation.is_none(),
            "记录变化或有未结束的回合"
        );
        let hash = digest(&path)?;
        let mut rpc = Server::launch(&exe, &home)?;
        ensure!(
            rpc.thread(&id, &source.cwd)? == path,
            "Codex 来源与预览不一致"
        );
        rpc.no_children(&id)?;
        let binding = fingerprint(&[
            &id,
            &hash,
            &path.to_string_lossy(),
            &exe.to_string_lossy(),
            &exe.metadata()?.len().to_string(),
            &format!("{:?}", exe.metadata()?.modified()?),
        ]);
        Ok(Self {
            rpc,
            path,
            hash,
            cwd: source.cwd,
            id,
            home,
            binding,
            _lock: lock,
        })
    }
    pub fn perform(&mut self, action: &Action) -> Result<()> {
        let method = match action {
            Action::NativeArchive => "thread/archive",
            Action::NativeUnarchive => "thread/unarchive",
            Action::NativeDelete => "thread/delete",
            _ => anyhow::bail!("操作不适用"),
        };
        self.rpc.no_children(&self.id)?;
        ensure!(
            self.rpc.thread(&self.id, &self.cwd)? == self.path && digest(&self.path)? == self.hash,
            "确认前来源发生变化"
        );
        self.rpc.call(method, json!({"threadId":self.id}))?;
        ensure!(!self.path.try_exists()?, "原路径仍存在");
        if *action == Action::NativeDelete {
            let v = self.rpc.exchange(
                "thread/read",
                json!({"threadId":self.id,"includeTurns":false}),
            )?;
            ensure!(
                v["error"]["code"] == -32600
                    && v["error"]["message"] == format!("thread not loaded: {}", self.id),
                "未能确认原生删除结果"
            );
        } else {
            let path = self.rpc.thread(&self.id, &self.cwd)?;
            let dir = if *action == Action::NativeArchive {
                "archived_sessions"
            } else {
                "sessions"
            };
            ensure!(
                path.starts_with(self.home.join(dir)) && path.file_name() == self.path.file_name(),
                "未能确认归档路径"
            );
        }
        Ok(())
    }
}
