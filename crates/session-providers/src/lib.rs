//! File providers have no mutation or command execution API.
mod demo;
mod disk;
mod parser;

pub use demo::*;
pub use disk::*;
pub use parser::same_project;
use serde::Serialize;
use session_core::{Provider, Record, Source};
use std::io::BufRead;

#[derive(Clone, Debug, Serialize)]
pub struct Capabilities {
    pub provider: Provider,
    pub format: &'static str,
    pub native_archive_read: &'static str,
    pub relations: &'static str,
    pub native_archive: bool,
    pub native_resume: bool,
    pub native_delete: bool,
    pub reason: &'static str,
}

pub fn capabilities(provider: Provider) -> Capabilities {
    let (format, native_archive_read, relations, reason) = match provider {
        Provider::Codex => (
            "rollout JSONL / Zstd",
            "授权目录的 sessions 和 archived_sessions",
            "thread_spawn / fork 来源字段",
            "文件导入没有实时活动与完整级联保障。请在 Codex 中管理原生历史。",
        ),
        Provider::Claude => (
            "Claude Code JSONL",
            "未知",
            "subagents 路径",
            "仅支持本地历史读取，未验证本地 SDK 的归档和删除契约。",
        ),
        Provider::Dsh => (
            "session v0–v4 JSONL / Zstd",
            "需要独立的 Workspace 授权",
            "父会话与种子边界",
            "Workspace 归档状态独立于日志。ACP 的会话列表权限不包含删除。",
        ),
        Provider::Workbuddy => (
            "桌面 JSONL，格式待实机确认",
            "未知",
            "subagents 路径待验",
            "桌面记录与企业托管会话分开处理。未核实桌面写接口。",
        ),
    };
    Capabilities {
        provider,
        format,
        native_archive_read,
        relations,
        native_archive: false,
        native_resume: false,
        native_delete: false,
        reason,
    }
}

pub trait ReadProvider {
    fn source(&self) -> &Source;
    fn enumerate(&self) -> anyhow::Result<Inventory>;
    fn read(
        &self,
        file: &Entry,
        previous: Option<(Checkpoint, Record)>,
    ) -> anyhow::Result<ReadOutcome>;
}

pub fn parse_fixture(
    source: &Source,
    name: &str,
    input: impl BufRead,
) -> anyhow::Result<Option<Record>> {
    let mut state = parser::State::new(source, name);
    state.consume(input, source)?;
    Ok(state.finish(source, "fixture").map(|(r, _)| r))
}
