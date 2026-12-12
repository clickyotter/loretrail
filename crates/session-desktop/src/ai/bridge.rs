//! Detect without running commands. Only explicitly selected native CLIs can be invoked.
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{
    env,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Harness {
    Codex,
    Claude,
}
impl Harness {
    pub fn label(self) -> &'static str {
        match self {
            Self::Codex => "Codex CLI",
            Self::Claude => "Claude Code",
        }
    }
    fn name(self) -> &'static str {
        match self {
            Self::Codex => "codex",
            Self::Claude => "claude",
        }
    }
}
#[derive(Clone, PartialEq, Eq)]
pub struct Installed {
    pub cli: Harness,
    pub path: PathBuf,
}
fn native(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        path.is_file() && std::fs::metadata(path).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        path.is_file()
    }
}
pub fn detect() -> Vec<Installed> {
    let mut dirs: Vec<PathBuf> = env::var_os("PATH")
        .map(|s| env::split_paths(&s).collect())
        .unwrap_or_default();
    if let Some(h) = env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }) {
        dirs.push(PathBuf::from(h).join(".local/bin"));
    }
    if cfg!(target_os = "macos") {
        dirs.extend(
            [
                "/opt/homebrew/bin",
                "/usr/local/bin",
                "/Applications/Codex.app/Contents/Resources",
            ]
            .map(PathBuf::from),
        );
    }
    let cwd = env::current_dir().ok().and_then(|p| p.canonicalize().ok());
    [Harness::Codex, Harness::Claude]
        .into_iter()
        .filter_map(|cli| {
            let name = format!("{}{}", cli.name(), env::consts::EXE_SUFFIX);
            dirs.iter()
                .filter(|p| p.is_absolute() && !p.to_string_lossy().starts_with(r"\\"))
                .find_map(|p| {
                    let candidate = p.join(&name);
                    if !native(&candidate) {
                        return None;
                    }
                    let path = candidate.canonicalize().ok()?;
                    if path.parent() == cwd.as_deref()
                        || (cfg!(windows)
                            && !path
                                .extension()
                                .is_some_and(|e| e.eq_ignore_ascii_case("exe")))
                    {
                        return None;
                    }
                    Some(Installed { cli, path })
                })
        })
        .collect()
}
impl Installed {
    pub fn run(&self, prompt: &str, cancel: &AtomicBool) -> Result<String> {
        ensure!(detect().contains(self), "本机工具路径已改变，请重新选择");
        ensure!(!cancel.load(Ordering::Relaxed), "已停止");
        let dir = tempfile::tempdir().context("无法建立临时工作目录")?;
        let mut cmd = Command::new(&self.path);
        match self.cli {
            Harness::Codex => cmd.args([
                "exec",
                "--ephemeral",
                "--ignore-user-config",
                "--ignore-rules",
                "--skip-git-repo-check",
                "--sandbox",
                "read-only",
                "--disable",
                "shell_tool",
                "--disable",
                "multi_agent",
                "--disable",
                "shell_snapshot",
                "--color",
                "never",
                "-",
            ]),
            Harness::Claude => cmd.args([
                "-p",
                "--safe-mode",
                "--tools",
                "",
                "--strict-mcp-config",
                "--no-session-persistence",
                "--disable-slash-commands",
                "--output-format",
                "text",
                "--max-turns",
                "1",
            ]),
        };
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let mut child = cmd
            .current_dir(dir.path())
            .env_remove("CODEX_THREAD_ID")
            .env_remove("CODEX_APP_SERVER_URL")
            .env_remove("CLAUDECODE")
            .env("CODEX_DISABLE_UPDATE_CHECK", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()
            .context("无法启动所选工具，请检查可执行文件权限")?;
        let mut input = child.stdin.take().context("无法打开输入流")?;
        let output = child.stdout.take().context("无法打开返回流")?;
        let data = prompt.as_bytes().to_vec();
        std::thread::spawn(move || {
            let _ = input.write_all(&data);
        });
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let mut result = String::new();
            if output.take(131073).read_to_string(&mut result).is_ok() {
                let _ = tx.send(result);
            }
        });
        let start = Instant::now();
        loop {
            if cancel.load(Ordering::Relaxed) || start.elapsed() >= Duration::from_secs(90) {
                let _ = child.kill();
                let _ = child.wait();
                bail!("已取消或等待本机工具超时")
            }
            match child.try_wait() {
                Ok(Some(status)) => {
                    ensure!(
                        status.success(),
                        "本机工具调用失败，请先在官方客户端确认登录、版本与参数支持"
                    );
                    let out = rx
                        .recv_timeout(Duration::from_secs(1))
                        .context("未收到本机工具的完整输出")?;
                    ensure!(
                        !out.trim().is_empty() && out.len() <= 131072,
                        "本机工具输出为空或过长"
                    );
                    return Ok(out);
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(80)),
                Err(_) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    bail!("无法读取本机工具状态")
                }
            }
        }
    }
}
