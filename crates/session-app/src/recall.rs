//! A bounded, citation-first projection for CLI and stdio. Never opens a source file.
use super::*;
use std::collections::HashSet;

#[derive(Serialize)]
pub struct RecallItem {
    pub origin: &'static str,
    pub provider: Provider,
    pub reference: String,
    pub line: u64,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asset_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<AssetKind>,
}

pub(super) fn visible(db: &Store, ev: &Evidence, project: &str) -> bool {
    ev.project == project
        && ev.coverage == Coverage::Fresh
        && db.location(&ev.session_id).is_ok_and(|loc| {
            !loc.stale
                && loc.source.project == project
                && loc.source.content
                && (loc.source.root.as_os_str().is_empty()
                    || ev.message.timestamp >= unix_now() - 30 * 86400)
        })
}

pub(super) fn available(db: &Store, a: &Asset, project: &str) -> bool {
    a.project == project
        && db
            .evidence(&a.reference)
            .is_ok_and(|ev| ev.session_id == a.session_id && visible(db, &ev, project))
}

fn excerpt(body: &str, limit: usize) -> String {
    clip(&redact(body).replace(char::is_control, " "), limit)
}

pub(super) fn retrieve(
    db: &Store,
    project: &str,
    query: &str,
    knowledge: bool,
    sessions: bool,
    limit: usize,
) -> Result<Vec<RecallItem>> {
    validate_label(project)?;
    ensure!(
        (1..=12).contains(&limit) && (knowledge || sessions),
        "无效召回范围"
    );
    ensure!(
        !query.trim().is_empty()
            && query.chars().count() <= 160
            && !query.chars().any(char::is_control),
        "请输入 1–160 字的关键词，不含控制字符"
    );
    let query = query.trim();
    let mut result = Vec::new();
    let mut seen = HashSet::new();
    if knowledge {
        for a in db.assets(Some(project), query, 0, 60)? {
            if !available(db, &a, project) {
                continue;
            }
            seen.insert(a.reference.clone());
            result.push(RecallItem {
                origin: "knowledge",
                provider: a.provider,
                reference: a.reference,
                line: a.message_number,
                text: excerpt(&a.body, 600),
                asset_id: Some(a.id),
                version: Some(a.version),
                kind: Some(a.kind),
            });
            if result.len() == limit {
                return Ok(result);
            }
        }
    }
    if sessions {
        let hits = db.search(&Filter {
            project: Some(project.into()),
            query: query.into(),
            limit: 60,
            ..Default::default()
        })?;
        for h in hits {
            let Some(reference) = h.evidence else {
                continue;
            };
            if seen.contains(&reference)
                || h.card.head.archive == Archive::Archived
                || h.card.head.coverage != Coverage::Fresh
                || matches!(
                    h.card.review,
                    ReviewState::Hidden | ReviewState::LocalArchive
                )
            {
                continue;
            }
            let Ok(ev) = db.evidence(&reference) else {
                continue;
            };
            if ev.session_id != h.card.id() || !visible(db, &ev, project) {
                continue;
            }
            // Only a matching message, never an entire transcript or an unrelated title match.
            let Some(snippet) = h.snippet else { continue };
            result.push(RecallItem {
                origin: "session",
                provider: ev.provider,
                reference,
                line: ev.message.number,
                text: excerpt(&snippet, 280),
                asset_id: None,
                version: None,
                kind: None,
            });
            if result.len() == limit {
                break;
            }
        }
    }
    Ok(result)
}

impl Manager {
    pub fn recall(
        config: &Config,
        project: &str,
        query: &str,
        sessions: bool,
        limit: usize,
    ) -> Result<Vec<RecallItem>> {
        if config.demo() && !config.file().try_exists()? {
            Self::open(config.clone())?;
        }
        validate_path(&config.file())?;
        let db = Store::reader(&config.file(), &config.domain)?;
        retrieve(&db, project, query, true, sessions, limit)
    }
}
