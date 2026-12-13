//! Human-initiated setup. Never invoke another executable to update its settings.
use super::*;
use harness::Host;
use std::{env, fs, path::Path};
use toml_edit::DocumentMut;

#[derive(Args)]
pub(super) struct Connect {
    host: Host,
    /// 指定独立配置或现有设置文件。默认位置见 hosts
    #[arg(long)]
    config: Option<PathBuf>,
    /// 另允许查询近期已索引的完整会话片段
    #[arg(long)]
    sessions: bool,
    /// 另允许返回用户采纳知识时的证据摘录
    #[arg(long)]
    quotes: bool,
    /// 有效期（分钟），重新运行即可续期
    #[arg(long,default_value_t=1440,value_parser=clap::value_parser!(u32).range(1..=1440))]
    minutes: u32,
    /// 仅检查合并并显示计划，不写入配置、不授权
    #[arg(long)]
    dry_run: bool,
}

fn user_home() -> Result<PathBuf> {
    let key = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    let p = PathBuf::from(env::var_os(key).context("找不到用户目录，请指定 --config")?);
    ensure!(p.is_absolute(), "请用 --config 指定文件");
    Ok(p)
}

fn default_path(host: Host, cfg: &Config, project: &str) -> Result<PathBuf> {
    let path = match host {
        Host::Codex => match env::var_os("CODEX_HOME") {
            Some(home) => PathBuf::from(home).join("config.toml"),
            None => user_home()?.join(".codex/config.toml"),
        },
        Host::Claude => env::current_dir()?.join(".mcp.json"),
        Host::Gemini => user_home()?.join(".gemini/settings.json"),
        Host::Opencode => {
            let root = match env::var_os("XDG_CONFIG_HOME") {
                Some(root) => PathBuf::from(root),
                None => user_home()?.join(".config"),
            };
            ensure!(
                !root.join("opencode/opencode.jsonc").try_exists()?,
                "已存在 JSONC，请用 harness config opencode 查看片段后手动合并，或显式指定 --config"
            );
            root.join("opencode/opencode.json")
        }
        Host::Vscode => {
            #[cfg(windows)]
            let root = PathBuf::from(env::var_os("APPDATA").context("请指定 --config")?);
            #[cfg(target_os = "macos")]
            let root = user_home()?.join("Library/Application Support");
            #[cfg(not(any(windows, target_os = "macos")))]
            let root = user_home()?.join(".config");
            root.join("Code/User/mcp.json")
        }
        other => cfg.base.join(&cfg.domain).join("harnesses").join(format!(
            "{}-{}.json",
            other.key(),
            &fingerprint(&[project])[..12]
        )),
    };
    ensure!(
        path.is_absolute(),
        "默认配置目录不是绝对路径，请指定 --config"
    );
    Ok(path)
}

const COLLISION: &str =
    "已有不同的 loretrail 配置，未覆盖。请核对分区、项目及程序路径，或使用 --config 指定新文件";
fn merge_toml(old: &str, fragment: &str) -> Result<String> {
    let mut doc = old
        .parse::<DocumentMut>()
        .map_err(|_| anyhow::anyhow!("现有 TOML 无法安全解析，未修改"))?;
    let new = fragment.parse::<DocumentMut>()?;
    if doc.get("mcp_servers").is_none() {
        doc["mcp_servers"] = toml_edit::Item::Table(toml_edit::Table::new());
    }
    let servers = doc["mcp_servers"]
        .as_table_mut()
        .context("mcp_servers 不是可合并的表")?;
    let entry = &new["mcp_servers"]["loretrail"];
    if let Some(prev) = servers.get("loretrail") {
        let args = |i: &toml_edit::Item| {
            i.get("args")?
                .as_array()?
                .iter()
                .map(|a| a.as_str().map(str::to_owned))
                .collect::<Option<Vec<String>>>()
        };
        ensure!(
            prev.get("command").and_then(|v| v.as_str()) == entry["command"].as_str()
                && args(prev) == args(entry)
                && prev
                    .get("enabled")
                    .is_none_or(|v| v.as_bool() == Some(true)),
            COLLISION
        );
        return Ok(old.into());
    }
    servers.insert("loretrail", entry.clone());
    Ok(doc.to_string())
}

fn merge_json(old: &str, fragment: &str, host: Host) -> Result<String> {
    let new: Value = serde_json::from_str(fragment)?;
    let mut doc: Value = serde_json::from_str(old)
        .map_err(|_| anyhow::anyhow!("无法安全合并，请使用严格 JSON 文件或 --config 新路径"))?;
    if matches!(host, Host::Generic) {
        ensure!(doc == new, COLLISION);
        return Ok(old.into());
    }
    let key = match host {
        Host::Opencode => "mcp",
        Host::Vscode | Host::Dsh => "servers",
        _ => "mcpServers",
    };
    let obj = doc.as_object_mut().context("配置不是 JSON 对象")?;
    let servers = obj
        .entry(key)
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .context("服务器配置不是对象")?;
    let item = &new[key]["loretrail"];
    if let Some(existing) = servers.get("loretrail") {
        ensure!(existing == item, COLLISION);
        return Ok(old.into());
    }
    servers.insert("loretrail".into(), item.clone());
    Ok(serde_json::to_string_pretty(&doc)? + "\n")
}

fn read_existing(path: &Path) -> Result<Option<String>> {
    match fs::symlink_metadata(path) {
        Ok(m) => {
            ensure!(
                m.is_file() && !m.is_symlink() && m.len() <= 4 * 1024 * 1024,
                "配置必须是普通小文件"
            );
            Ok(Some(fs::read_to_string(path)?))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

fn save(path: &Path, old: Option<&str>, new: &str) -> Result<()> {
    let parent = path.parent().context("缺少配置目录")?;
    fs::create_dir_all(parent)?;
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    tmp.write_all(new.as_bytes())?;
    tmp.as_file().sync_all()?;
    if old.is_some() {
        ensure!(
            read_existing(path)?.as_deref() == old,
            "配置出现并发变更，已停止"
        );
        tmp.persist(path)?;
    } else {
        tmp.persist_noclobber(path)?;
    }
    Ok(())
}

impl Connect {
    pub(super) fn execute(self, config: Config, project: &str, custom_base: bool) -> Result<()> {
        let host = self.host;
        let path = match self.config {
            Some(p) => std::path::absolute(p)?,
            None => default_path(host, &config, project)?,
        };
        let fragment = host.render(&config, project, custom_base)?;
        let original = read_existing(&path)?;
        let merged = match &original {
            None => fragment,
            Some(text) if matches!(host, Host::Codex) => merge_toml(text, &fragment)?,
            Some(text) => merge_json(text, &fragment, host)?,
        };
        let changed = original.as_deref() != Some(merged.as_str());
        let manual = matches!(host, Host::Dsh | Host::Workbuddy | Host::Generic);
        let mut report = json!({"domain":config.domain,"project":project,"host":host.key(),"config":path,
            "sessions":self.sessions,"quotes":self.quotes,"minutes":self.minutes,
            "mode":if manual {"import_fragment"} else {"settings"},
            "write":changed,"dry_run":self.dry_run});
        if self.dry_run {
            return output(report);
        }
        let mut app = Manager::open(config)?;
        ensure!(
            app.counts()?.iter().any(|c| c.project == project),
            "未找到项目，请运行 projects 核对名称"
        );
        if changed {
            save(&path, original.as_deref(), &merged)?;
        }
        let expires = app
            .connect_harness(
                project,
                host.key(),
                self.minutes,
                self.quotes,
                self.sessions,
            )
            .context("配置已就绪，但未能更新本地授权。请用 status 核对")?;
        report["expires_at"] = expires.into();
        report["next"] = if manual {
            "将此配置片段合并到对应宿主，重新加载后调用 loretrail_status"
        } else {
            "重新加载宿主配置后调用 loretrail_status 核对授权"
        }
        .into();
        output(report)
    }
}
