//! Demo data is embedded. Loading the demo never discovers client installations.
use crate::parse_fixture;
use anyhow::{Context, Result};
use session_core::*;
use std::path::PathBuf;

pub struct Example {
    pub source: Source,
    pub name: &'static str,
    pub record: Record,
}

macro_rules! sample {
    ($agent:ident, $project:ident, $path:literal) => {
        (
            Provider::$agent,
            $project,
            $path,
            include_str!(concat!("../../../fixtures/providers/", $path)),
        )
    };
}

pub fn examples() -> Result<Vec<Example>> {
    let parcel = ("上传服务", "parcel");
    let reader = ("阅读器", "reader");
    let personal = ("日常", "personal");
    let all = [
        sample!(Codex, parcel, "codex/sessions/rollout-demo-403.jsonl"),
        sample!(Codex, parcel, "codex/sessions/rollout-demo-child.jsonl"),
        sample!(
            Codex,
            parcel,
            "codex/archived_sessions/rollout-demo-cache.jsonl"
        ),
        sample!(Codex, reader, "codex/sessions/rollout-reader-01.jsonl"),
        sample!(Claude, parcel, "claude/retry.jsonl"),
        sample!(Claude, reader, "claude/dark.jsonl"),
        sample!(Claude, reader, "claude/notes.jsonl"),
        sample!(Claude, personal, "claude/chat.jsonl"),
        sample!(Dsh, parcel, "dsh/queue/session.v4.jsonl"),
        sample!(Dsh, parcel, "dsh/queue-check/session.v4.jsonl"),
        sample!(Dsh, reader, "dsh/reader/session.v4.jsonl"),
        sample!(Workbuddy, personal, "workbuddy/weather.jsonl"),
        sample!(Workbuddy, reader, "workbuddy/dark-copy.jsonl"),
        sample!(Workbuddy, parcel, "workbuddy/weekly.jsonl"),
    ];
    all.into_iter()
        .map(|(provider, (project, slug), path, text)| {
            let source = Source {
                id: format!("demo-{provider}-{slug}"),
                provider,
                host: "demo-pc".into(),
                profile: "example".into(),
                project: project.into(),
                root: PathBuf::new(),
                cwd: format!("D:/Demo/{slug}"),
                content: true,
            };
            let name = path.split_once('/').context("演示记录名无效")?.1;
            let mut record =
                parse_fixture(&source, name, text.as_bytes())?.context("无法解析内置示例")?;
            record.head.revision = fingerprint(&[name, text]);
            Ok(Example {
                source,
                name,
                record,
            })
        })
        .collect()
}
