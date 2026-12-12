//! Plain data shared by the providers, projections and presentation layers.
mod classify;
mod privacy;
mod provenance;

use anyhow::{Result, bail, ensure};
pub use classify::*;
pub use privacy::*;
pub use provenance::*;
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};
use std::path::PathBuf;
use std::str::FromStr;

pub const PARSER_VERSION: i64 = 2;
pub const RULE_VERSION: i64 = 2;
pub const MAX_MESSAGE_CHARS: usize = 4_096;

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    Codex,
    Claude,
    Dsh,
    Workbuddy,
}

impl Provider {
    pub const ALL: [Self; 4] = [Self::Codex, Self::Claude, Self::Dsh, Self::Workbuddy];

    pub fn slug(self) -> &'static str {
        match self {
            Self::Codex => "codex",
            Self::Claude => "claude",
            Self::Dsh => "dsh",
            Self::Workbuddy => "workbuddy",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Codex => "Codex",
            Self::Claude => "Claude Code",
            Self::Dsh => "DSH",
            Self::Workbuddy => "WorkBuddy",
        }
    }
}

impl Display for Provider {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.slug())
    }
}

impl FromStr for Provider {
    type Err = anyhow::Error;
    fn from_str(value: &str) -> Result<Self> {
        match value.to_ascii_lowercase().as_str() {
            "claude" | "claude-code" => Ok(Self::Claude),
            "codex" => Ok(Self::Codex),
            "dsh" => Ok(Self::Dsh),
            "workbuddy" => Ok(Self::Workbuddy),
            _ => bail!("请选择 codex、claude、dsh 或 workbuddy"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionKey {
    pub agent: Provider,
    pub profile: String,
    pub host: String,
    pub native_id: String,
}

impl SessionKey {
    /// Length framing keeps IDs opaque and prevents delimiter collisions.
    pub fn id(&self) -> String {
        fingerprint(&[
            self.agent.slug(),
            &self.profile,
            &self.host,
            &self.native_id,
        ])
    }

    pub fn sibling(&self, id: &str) -> Self {
        Self {
            native_id: id.to_owned(),
            ..self.clone()
        }
    }
}

pub fn fingerprint(parts: &[&str]) -> String {
    let mut hasher = blake3::Hasher::new();
    for part in parts {
        hasher.update(&(part.len() as u64).to_le_bytes());
        hasher.update(part.as_bytes());
    }
    hasher.finalize().to_hex().to_string()
}

/// Domain names also identify directories. Use portable, unambiguous names.
pub fn validate_domain(value: &str) -> Result<()> {
    let reserved = ["con", "prn", "aux", "nul", "clock$"];
    ensure!(
        !value.is_empty()
            && value.len() <= 48
            && value
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'))
            && !reserved.contains(&value)
            && !(value.len() == 4
                && (value.starts_with("com") || value.starts_with("lpt"))
                && value.as_bytes()[3].is_ascii_digit()),
        "分区名只允许 1–48 位小写英文字母、数字、下划线和短横线，且须避开系统保留名"
    );
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    pub id: String,
    pub provider: Provider,
    pub profile: String,
    pub host: String,
    pub project: String,
    pub root: PathBuf,
    pub cwd: String,
    pub content: bool,
}

impl Source {
    pub fn key(&self, id: &str) -> SessionKey {
        SessionKey {
            agent: self.provider,
            profile: self.profile.clone(),
            host: self.host.clone(),
            native_id: id.to_string(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Archive {
    Active,
    Archived,
    #[default]
    Unknown,
}

impl Archive {
    pub fn label(self) -> &'static str {
        match self {
            Self::Active => "未归档",
            Self::Archived => "已归档",
            Self::Unknown => "归档未知",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Activity {
    Running,
    Ended,
    #[default]
    Unknown,
}

impl Activity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Running => "有未结束的回合",
            Self::Ended => "末次回合已结束",
            Self::Unknown => "活动未知",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Coverage {
    #[default]
    Fresh,
    Partial,
    Metadata,
    Stale,
    Unsupported,
}

impl Coverage {
    pub fn label(self) -> &'static str {
        match self {
            Self::Fresh => "已索引",
            Self::Partial => "记录不完整",
            Self::Metadata => "仅元数据",
            Self::Stale => "来源待核",
            Self::Unsupported => "版本待适配",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RelationKind {
    Spawned,
    Forked,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Relation {
    pub kind: RelationKind,
    pub parent_native_id: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    User,
    Assistant,
    Tool,
}

impl Role {
    pub fn label(self) -> &'static str {
        match self {
            Self::User => "用户",
            Self::Assistant => "助手",
            Self::Tool => "工具",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    pub number: u64,
    pub native_id: Option<String>,
    pub role: Role,
    pub kind: String,
    pub text: String,
    pub timestamp: i64,
    pub failed: bool,
    pub clipped: bool,
    pub digest: String,
}

impl Message {
    pub fn reference(&self, id: &str) -> String {
        fingerprint(&[
            id,
            &self.number.to_string(),
            self.native_id.as_deref().unwrap_or(""),
            &self.digest,
        ])
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Head {
    pub key: SessionKey,
    pub project: String,
    pub title: String,
    pub native_kind: String,
    pub updated: i64,
    pub archive: Archive,
    pub activity: Activity,
    pub coverage: Coverage,
    pub relation: Option<Relation>,
    pub issues: u32,
    pub message_count: u32,
    pub revision: String,
    pub duplicate_digest: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Record {
    pub head: Head,
    pub messages: Vec<Message>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Evidence {
    pub reference: String,
    pub session_id: String,
    pub project: String,
    pub title: String,
    pub provider: Provider,
    pub message: Message,
    pub coverage: Coverage,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asset {
    pub id: String,
    pub version: u32,
    pub kind: AssetKind,
    pub project: String,
    pub body: String,
    pub provider: Provider,
    pub session_id: String,
    pub reference: String,
    pub source_revision: String,
    pub message_number: u64,
    pub quote: String,
    pub saved_at: i64,
    pub verified_source: bool,
    #[serde(default)]
    pub source_role: Option<Role>,
    #[serde(default)]
    pub content_hash: String,
    #[serde(default)]
    pub supersedes: Option<u32>,
    #[serde(default)]
    pub artifacts: Vec<ArtifactHint>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssetKind {
    Decision,
    Fact,
    Experience,
    Artifact,
    Task,
}

impl AssetKind {
    pub const ALL: [Self; 5] = [
        Self::Decision,
        Self::Fact,
        Self::Experience,
        Self::Artifact,
        Self::Task,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Decision => "决策",
            Self::Fact => "事实",
            Self::Experience => "经验",
            Self::Artifact => "成果",
            Self::Task => "待办",
        }
    }
}

impl FromStr for AssetKind {
    type Err = anyhow::Error;
    fn from_str(s: &str) -> Result<Self> {
        match s {
            "decision" => Ok(Self::Decision),
            "fact" => Ok(Self::Fact),
            "experience" => Ok(Self::Experience),
            "artifact" => Ok(Self::Artifact),
            "task" => Ok(Self::Task),
            _ => bail!("未知知识类型"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ReviewState {
    #[default]
    Pending,
    Reviewed,
    Keep,
    Hidden,
    LocalArchive,
}

impl ReviewState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Pending => "待审阅",
            Self::Reviewed => "已审阅",
            Self::Keep => "已保留",
            Self::Hidden => "本地隐藏",
            Self::LocalArchive => "本地归档",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Card {
    pub head: Head,
    pub review: ReviewState,
    pub assessment: Assessment,
    pub tags: Vec<String>,
    pub knowledge_count: u32,
    pub duplicate_of: Option<String>,
    pub children: u32,
    pub manual_class: Option<SessionClass>,
    pub review_version: u64,
}

impl Card {
    pub fn id(&self) -> String {
        self.head.key.id()
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filter {
    pub project: Option<String>,
    pub provider: Option<Provider>,
    pub archive: Option<Archive>,
    pub review: Option<ReviewState>,
    pub class: Option<SessionClass>,
    pub tag: Option<String>,
    pub query: String,
    pub since: Option<i64>,
    pub until: Option<i64>,
    pub include_hidden: bool,
    pub only_duplicates: bool,
    pub only_suggestions: bool,
    pub session_id: Option<String>,
    pub offset: usize,
    pub limit: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Hit {
    pub card: Card,
    pub evidence: Option<String>,
    pub snippet: Option<String>,
}

pub fn unix_now() -> i64 {
    chrono::Utc::now().timestamp()
}

pub fn date_time(timestamp: i64) -> String {
    if timestamp <= 0 {
        return "时间未知".to_owned();
    }
    chrono::DateTime::from_timestamp(timestamp, 0)
        .map(|t| {
            t.with_timezone(&chrono::Local)
                .format("%Y-%m-%d %H:%M")
                .to_string()
        })
        .unwrap_or_else(|| "时间未知".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_framed_and_profile_specific() {
        let a = SessionKey {
            agent: Provider::Dsh,
            profile: "a:b".into(),
            host: "c".into(),
            native_id: "d".into(),
        };
        let b = SessionKey {
            profile: "a".into(),
            host: "b:c".into(),
            ..a.clone()
        };
        assert_ne!(a.id(), b.id());
        assert_ne!(a.id(), a.sibling("different").id());
        assert!(validate_domain("company-2").is_ok());
        for bad in [
            "NUL",
            "con",
            "com1",
            "..",
            "a:b",
            "domain/../other",
            "C:\\foo",
        ] {
            assert!(validate_domain(bad).is_err());
        }
    }
}
