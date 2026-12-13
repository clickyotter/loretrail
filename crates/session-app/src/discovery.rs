//! Discovery is restricted to named client locations. It is never invoked by
//! Manager::open, MCP, or custom user partitions. CLI use requires explicit opt-in.
use super::*;
use Provider as P;
use std::{
    collections::BTreeSet,
    env, fs,
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Debug)]
pub struct DevicePaths {
    home: PathBuf,
    app: PathBuf,
    data: PathBuf,
    use_environment: bool,
}

impl DevicePaths {
    /// A self-contained home. Do not mix host environment overrides into a fixture.
    pub fn under(home: PathBuf) -> Self {
        let app = home.join(if cfg!(windows) {
            "AppData/Roaming"
        } else if cfg!(target_os = "macos") {
            "Library/Application Support"
        } else {
            ".config"
        });
        let data = home.join(".local/share");
        Self {
            home,
            app,
            data,
            use_environment: false,
        }
    }
    pub fn current() -> Option<Self> {
        let home =
            env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)?;
        if !home.is_absolute() {
            return None;
        }
        let mut paths = Self::under(home);
        paths.use_environment = true;
        if cfg!(windows) {
            paths.app = paths.setting("APPDATA", &paths.app);
        }
        paths.data = paths.setting("XDG_DATA_HOME", &paths.data);
        Some(paths)
    }
    fn setting(&self, key: &str, default: &Path) -> PathBuf {
        if self.use_environment
            && let Some(path) = env::var_os(key).map(PathBuf::from)
            && path.is_absolute()
            && path.parent().is_some()
            && path != self.home
        {
            return path;
        }
        default.to_owned()
    }
    fn candidates(&self) -> Vec<(Provider, PathBuf)> {
        let h = &self.home;
        let base = |k: &str, f: &str| self.setting(k, &h.join(f));
        let codex = base("CODEX_HOME", ".codex");
        let mut roots = vec![
            (
                P::Claude,
                base("CLAUDE_CONFIG_DIR", ".claude").join("projects"),
            ),
            (P::Dsh, base("DSH_HOME", ".dsh").join("sessions")),
            (
                P::Workbuddy,
                base("WORKBUDDY_CONFIG_DIR", ".workbuddy").join("projects"),
            ),
            (
                P::Qoder,
                base("QODER_CONFIG_DIR", ".qoder").join("projects"),
            ),
            (P::Copilot, h.join(".copilot")),
            (P::Cursor, h.join(".cursor/projects")),
            (P::Cursor, self.app.join("Cursor/User/globalStorage")),
            (P::Opencode, self.data.join("opencode")),
            (P::Kiro, h.join(".kiro/sessions/cli")),
            (P::Gemini, h.join(".gemini/tmp")),
            (P::Pi, h.join(".pi/agent/sessions")),
            (P::Omp, h.join(".omp/agent/sessions")),
            (P::Grok, h.join(".grok/sessions")),
            (P::Kimi, h.join(".kimi-code/sessions")),
            (P::Antigravity, h.join(".gemini/antigravity/brain")),
            (P::Antigravity, h.join(".gemini/antigravity-ide/brain")),
            (P::Antigravity, h.join(".gemini/antigravity-cli")),
            (P::Hermes, base("HERMES_HOME", ".hermes")),
            (
                P::Openclaw,
                base("OPENCLAW_STATE_DIR", ".openclaw").join("agents"),
            ),
            (
                P::Codebuddy,
                base("CODEBUDDY_CONFIG_DIR", ".codebuddy").join("projects"),
            ),
            (P::Zcode, base("ZCODE_STORAGE_DIR", ".zcode").join("cli/db")),
            (P::Craft, h.join(".craft-agent/workspaces")),
            (P::Devin, self.data.join("devin/cli")),
            (P::Kilo, self.data.join("kilo")),
            (
                P::Kilo,
                self.app
                    .join("Code/User/globalStorage/kilocode.kilo-code/tasks"),
            ),
            (
                P::GrokBot,
                self.app.join("Grok Bot/sand-client-persistence"),
            ),
            (P::Mimo, self.data.join("mimocode")),
            (P::Qwen, h.join(".qwenworkcn/projects")),
            (P::Qwen, h.join(".qoderworkcn/projects")),
        ];
        // One profile covers both locations, so archiving a conversation does
        // not manufacture a second identity.
        if validate_path(&codex).is_ok()
            && ["sessions", "archived_sessions"]
                .iter()
                .any(|n| codex.join(n).is_dir())
        {
            roots.push((P::Codex, codex));
        }
        let doubao = self.app.join("Doubao");
        if validate_path(&doubao).is_ok()
            && let Ok(profiles) = fs::read_dir(doubao)
        {
            for profile in profiles.take(128).flatten() {
                roots.push((
                    P::Doubao,
                    profile
                        .path()
                        .join(".doubao/agent_mode/workspace/.sessions"),
                ));
            }
        }
        roots
    }
}

impl Manager {
    pub fn discovery_enabled(&self) -> Result<bool> {
        Ok(self.config.domain == "device" && self.db.discovery_enabled()?)
    }
    pub fn set_discovery(&mut self, enabled: bool) -> Result<()> {
        ensure!(self.config.domain == "device", "仅本机分区支持自动发现");
        self.db.set_discovery(enabled)
    }
    pub fn restore_discovery(&mut self) -> Result<()> {
        ensure!(self.config.domain == "device", "仅本机分区支持恢复发现");
        self.db.restore_discovery()
    }
    pub fn allow_device_content(&mut self, id: &str) -> Result<()> {
        ensure!(self.config.domain == "device", "仅本机分区支持此操作");
        self.db.allow_device_content(id)
    }
    pub fn scan_device(&mut self, paths: &DevicePaths, cancel: &AtomicBool) -> Result<ScanReport> {
        ensure!(
            self.config.domain == "device",
            "自定义分区和演示分区不支持整机发现"
        );
        let host = self.db.host()?;
        let mut known: BTreeSet<_> = self
            .registrations()?
            .into_iter()
            .map(|r| r.source.id)
            .collect();
        let mut added = 0;
        let data = self.config.base.canonicalize()?;
        let mut refused = 0;
        for (provider, path) in paths.candidates() {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            if !path.is_absolute() || !path.try_exists().unwrap_or(false) {
                continue;
            }
            if validate_path(&path).is_err() || !path.is_dir() {
                refused += 1;
                continue;
            }
            let Ok(root) = path.canonicalize() else {
                refused += 1;
                continue;
            };
            if root.starts_with(&data) || data.starts_with(&root) || root.components().count() < 3 {
                refused += 1;
                continue;
            }
            let Some(raw) = root.to_str() else {
                refused += 1;
                continue;
            };
            let id = fingerprint(&["device-v1", &host, provider.slug(), raw]);
            if !known.insert(id.clone()) {
                continue;
            }
            let source = Source {
                profile: format!("device-{}", &id[..16]),
                id,
                provider,
                host: host.clone(),
                project: provider.label().into(),
                root,
                cwd: "@device".into(),
                content: false,
            };
            if self.db.register(&source)? {
                added += 1;
            }
        }
        let mut report = self.scan(None, false, cancel, |_| {})?;
        report.discovered = added;
        report.issues += refused;
        Ok(report)
    }
}
