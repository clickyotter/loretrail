//! Application services shared by the GPUI, CLI and read-only stdio entry points.
mod discovery;
pub use discovery::DevicePaths;
mod index;
mod lifecycle;
pub mod mcp;
mod native;
mod recall;
pub use recall::RecallItem;
mod transfer;

use anyhow::{Context, Result, ensure};
pub use index::*;
pub use lifecycle::*;
use serde::Serialize;
use session_core::*;
pub use session_providers::{Capabilities, capabilities};
use session_providers::{DiskProvider, ReadOutcome, ReadProvider, validate_path};
use session_store::Store;
pub use session_store::{AuditEntry, Counts, Registration, SCHEMA_VERSION};
use std::path::{Path, PathBuf};
pub use transfer::*;

#[derive(Debug, Clone)]
pub struct Config {
    pub base: PathBuf,
    pub domain: String,
}

pub fn data_root() -> Result<PathBuf> {
    #[cfg(windows)]
    let root = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(target_os = "macos")]
    let root = std::env::var_os("HOME")
        .map(|home| PathBuf::from(home).join("Library/Application Support"));
    #[cfg(not(any(windows, target_os = "macos")))]
    let root = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")));
    Ok(root
        .context("无法定位本地数据目录，请指定 --data-dir")?
        .join("LoreTrail"))
}

impl Config {
    pub fn new(domain: &str, base: Option<PathBuf>) -> Result<Self> {
        validate_domain(domain)?;
        let base = match base {
            Some(p) => std::path::absolute(p)?,
            None => data_root()?,
        };
        Ok(Self {
            base,
            domain: domain.into(),
        })
    }
    pub fn file(&self) -> PathBuf {
        self.base.join(&self.domain).join("index.sqlite3")
    }
    pub fn demo(&self) -> bool {
        self.domain == "demo"
    }
}

fn safe_directory(dir: &Path) -> Result<()> {
    let mut missing = Vec::new();
    for ancestor in dir.ancestors() {
        if ancestor.try_exists()? {
            validate_path(ancestor)?;
            ensure!(ancestor.is_dir(), "目标不是本地文件夹");
            break;
        } else {
            missing.push(ancestor);
        }
    }
    for part in missing.into_iter().rev() {
        if let Err(e) = std::fs::create_dir(part)
            && e.kind() != std::io::ErrorKind::AlreadyExists
        {
            return Err(e.into());
        }
        validate_path(part)?;
    }
    validate_path(dir)
}

#[derive(Debug, Serialize)]
pub struct Detail {
    pub card: Card,
    pub messages: Vec<Message>,
    pub candidates: Vec<Candidate>,
    pub parent: Option<String>,
    pub children: Vec<String>,
    pub related: Vec<Related>,
    pub can_read_once: bool,
    pub ephemeral: bool,
    pub preview_only: bool,
}

#[derive(Debug, Serialize)]
pub struct Related {
    pub id: String,
    pub title: String,
    pub similarity: f32,
}

pub struct Manager {
    db: Store,
    config: Config,
}

impl Manager {
    pub fn open(config: Config) -> Result<Self> {
        let mut m = Self::open_empty(config)?;
        if m.config.demo() {
            m.load_demo()?;
        } else {
            m.db.trim_cache()?;
        }
        Ok(m)
    }

    pub(crate) fn open_empty(config: Config) -> Result<Self> {
        validate_domain(&config.domain)?;
        let path = config.file();
        safe_directory(path.parent().context("索引目录不合法")?)?;
        for name in [
            "index.sqlite3",
            "index.sqlite3-wal",
            "index.sqlite3-shm",
            "index.sqlite3-journal",
        ] {
            let file = config.base.join(&config.domain).join(name);
            if file.try_exists()? {
                validate_path(&file)?;
            }
        }
        let db = Store::open(&path, &config.domain)?;
        Ok(Self { db, config })
    }
    pub fn config(&self) -> &Config {
        &self.config
    }
    pub fn verify(&self) -> Result<()> {
        self.db.verify()
    }
    pub fn sqlite(&self) -> &'static str {
        self.db.version()
    }
    pub fn search(&self, filter: &Filter) -> Result<Vec<Hit>> {
        self.db.search(filter)
    }
    pub fn card(&self, id: &str) -> Result<Card> {
        self.db.card(id)
    }
    pub fn counts(&self) -> Result<Vec<Counts>> {
        self.db.counts()
    }
    pub fn history(&self, limit: usize) -> Result<Vec<AuditEntry>> {
        self.db.history(limit)
    }
    pub fn assets(
        &self,
        project: Option<&str>,
        query: &str,
        offset: usize,
        limit: usize,
    ) -> Result<Vec<Asset>> {
        self.db.assets(project, query, offset, limit)
    }
    pub fn asset(&self, id: &str) -> Result<Asset> {
        self.db.asset(id)
    }
    pub fn versions(&self, id: &str) -> Result<Vec<Asset>> {
        self.db.versions(id)
    }
    pub fn revise(&mut self, id: &str, version: u32, body: &str) -> Result<Asset> {
        self.db.revise(id, version, body.trim())
    }

    pub fn detail(&self, id: &str) -> Result<Detail> {
        let card = self.db.card(id)?;
        let record = self.db.record(id)?;
        ensure!(card.head == record.head, "索引刚发生更新，请重新打开");
        let parent = card
            .head
            .relation
            .as_ref()
            .map(|r| card.head.key.sibling(&r.parent_native_id).id());
        let children = self.db.children(id)?;
        let candidates = if record.head.coverage == Coverage::Fresh {
            candidates(&record)
        } else {
            Vec::new()
        };
        let mut related = Vec::new();
        let neighbors = self.db.search(&Filter {
            project: Some(card.head.project.clone()),
            limit: 100,
            ..Default::default()
        })?;
        for h in neighbors {
            if h.card.id() == id
                || h.card.head.coverage != Coverage::Fresh
                || card.head.coverage != Coverage::Fresh
            {
                continue;
            }
            let exact = card.head.duplicate_digest.is_some()
                && card.head.duplicate_digest == h.card.head.duplicate_digest;
            let score = if exact {
                1.0
            } else {
                similarity(
                    &card.head.title,
                    &h.card.head.title,
                    &card.tags,
                    &h.card.tags,
                )
            };
            if score >= 0.17 {
                related.push(Related {
                    id: h.card.id(),
                    title: h.card.head.title,
                    similarity: score,
                });
            }
        }
        related.sort_by(|a, b| b.similarity.total_cmp(&a.similarity));
        related.truncate(4);
        let (can_read_once, preview_only) = if card.head.coverage == Coverage::Metadata {
            let source = self.db.location(id)?.source;
            let preview = !source.content && source.discovered() && self.config.domain == "device";
            (source.content || preview, preview)
        } else {
            (false, false)
        };
        Ok(Detail {
            card,
            messages: record.messages,
            candidates,
            parent,
            children,
            related,
            can_read_once,
            ephemeral: false,
            preview_only,
        })
    }

    pub fn load_once(&self, detail: &mut Detail) -> Result<()> {
        ensure!(detail.can_read_once, "当前来源没有可供临时读取的正文");
        let record = self.read_with_permission(&detail.card.id(), true)?;
        ensure!(
            record.head.coverage == Coverage::Fresh
                && record.head.revision == detail.card.head.revision,
            "记录不完整或来源已更改，请重新刷新"
        );
        if !detail.preview_only {
            detail.candidates = candidates(&record);
        }
        detail.messages = record.messages;
        detail.ephemeral = true;
        Ok(())
    }

    /// Just-in-time read, independent of the cache and of file mtime.
    pub fn read_source(&self, id: &str) -> Result<Record> {
        self.read_with_permission(id, false)
    }
    fn read_with_permission(&self, id: &str, once: bool) -> Result<Record> {
        let loc = self.db.location(id)?;
        ensure!(
            !loc.stale
                && (loc.source.content
                    || (once && self.config.domain == "device" && loc.source.discovered())),
            "来源待核或仅授权了元数据"
        );
        let rec = if self.config.demo() {
            session_providers::examples()?
                .into_iter()
                .find(|e| e.record.head.key.id() == id)
                .context("示例已变更")?
                .record
        } else {
            let mut source = loc.source.clone();
            source.content = true;
            let p = DiskProvider::open(source)?;
            let file = p.inspect(&loc.name)?;
            let ReadOutcome::Parsed { record, .. } = p.read(&file, None)? else {
                anyhow::bail!("来源已移出授权范围");
            };
            *record
        };
        ensure!(
            rec.head.key.id() == id && rec.head.project == loc.source.project,
            "来源身份已变化"
        );
        let after = self.db.location(id)?;
        ensure!(
            after.source == loc.source && !after.stale && after.name == loc.name,
            "读取期间授权或定位已变化"
        );
        Ok(rec)
    }

    pub fn evidence(&self, reference: &str) -> Result<Evidence> {
        self.evidence_in(reference, None)
    }

    pub fn evidence_in(&self, reference: &str, project: Option<&str>) -> Result<Evidence> {
        let Ok(cached) = self.db.evidence(reference) else {
            let (id, p) = self.db.saved_anchor(reference)?;
            ensure!(project.is_none_or(|v| v == p), "锚点不在指定项目内");
            return self.live_evidence(&id, reference);
        };
        ensure!(
            project.is_none_or(|p| p == cached.project),
            "锚点不在指定项目内"
        );
        let record = self.read_source(&cached.session_id)?;
        ensure!(
            record.head.coverage == Coverage::Fresh && cached.coverage == Coverage::Fresh,
            "证据不完整，请先核对日志"
        );
        let message = record
            .messages
            .iter()
            .find(|m| m.reference(&cached.session_id) == reference)
            .context("来源已变化，旧锚点不能自动重定位")?;
        ensure!(message == &cached.message, "证据与原始消息不一致");
        Ok(cached)
    }

    pub fn live_evidence(&self, id: &str, reference: &str) -> Result<Evidence> {
        let record = self.read_source(id)?;
        ensure!(
            record.head.coverage == Coverage::Fresh,
            "记录不完整，暂不能核对证据"
        );
        let msg = record
            .messages
            .into_iter()
            .find(|m| m.reference(id) == reference)
            .context("没有与旧锚点完全匹配的消息")?;
        Ok(Evidence {
            reference: reference.to_owned(),
            session_id: id.to_owned(),
            project: record.head.project,
            title: record.head.title,
            provider: record.head.key.agent,
            message: msg,
            coverage: record.head.coverage,
        })
    }

    pub fn adopt(&mut self, reference: &str, kind: AssetKind, body: &str) -> Result<Asset> {
        let ev = self.evidence(reference)?;
        self.save_evidence(ev, kind, body)
    }

    pub fn adopt_for(
        &mut self,
        id: &str,
        reference: &str,
        kind: AssetKind,
        body: &str,
    ) -> Result<Asset> {
        let ev = self.live_evidence(id, reference)?;
        self.save_evidence(ev, kind, body)
    }

    fn save_evidence(&mut self, ev: Evidence, kind: AssetKind, body: &str) -> Result<Asset> {
        ensure!(
            ev.message.role != Role::Tool && !ev.message.text.contains("[敏感内容已省略]"),
            "该消息不适合作为正文证据"
        );
        let card = self.db.card(&ev.session_id)?;
        let asset = Asset {
            id: uuid::Uuid::new_v4().to_string(),
            version: 1,
            kind,
            project: ev.project,
            body: body.trim().into(),
            provider: ev.provider,
            session_id: ev.session_id,
            reference: ev.reference,
            source_revision: card.head.revision,
            content_hash: fingerprint(&[body.trim()]),
            supersedes: None,
            source_role: Some(ev.message.role),
            artifacts: if kind == AssetKind::Artifact {
                artifact_hints(body)
            } else {
                Vec::new()
            },
            message_number: ev.message.number,
            quote: clip(&ev.message.text, 320),
            saved_at: unix_now(),
            verified_source: true,
        };
        self.db.adopt(&asset)
    }
}
