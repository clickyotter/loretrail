//! File providers have no mutation or command execution API.
mod database;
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
            "需明确授权本机 Codex app-server，通过预览与依赖检查。仅允许删除已归档会话。",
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
        Provider::Qoder => (
            "项目或 transcript/*.jsonl",
            "未知",
            "可识别的父项字段",
            "只读导入。缺少工作目录时可在独立样本目录中显式选择 @folder。",
        ),
        Provider::Copilot => (
            "session-store.db",
            "未知",
            "可识别的父项字段",
            "只读导入。缺少工作目录时可在独立样本目录中显式选择 @folder。",
        ),
        Provider::Cursor => (
            "agent-transcripts JSONL 或 state.vscdb",
            "未知",
            "可识别的父项字段",
            "只读导入。缺少工作目录时可在独立样本目录中显式选择 @folder。",
        ),
        Provider::Opencode => (
            "opencode.db / opencode-next.db · v1 / v2",
            "time_archived（若可见）",
            "可识别的父项字段",
            "只读导入。缺少工作目录时可在独立样本目录中显式选择 @folder。",
        ),
        Provider::Kiro => (
            "CLI JSONL",
            "未知",
            "可识别的父项字段",
            "只读导入。缺少工作目录时可在独立样本目录中显式选择 @folder。",
        ),
        Provider::Gemini => (
            "chats/session-*.jsonl 或 JSON",
            "未知",
            "可识别的父项字段",
            "只读导入。缺少工作目录时可在独立样本目录中显式选择 @folder。",
        ),
        Provider::Pi => (
            "session / message JSONL",
            "未知",
            "可识别的父项字段",
            "只读导入。缺少工作目录时可在独立样本目录中显式选择 @folder。",
        ),
        Provider::Omp => (
            "Pi 兼容 JSONL",
            "未知",
            "可识别的父项字段",
            "只读导入。缺少工作目录时可在独立样本目录中显式选择 @folder。",
        ),
        Provider::Grok => (
            "updates.jsonl · ACP",
            "未知",
            "可识别的父项字段",
            "只读导入。缺少工作目录时可在独立样本目录中显式选择 @folder。",
        ),
        Provider::Kimi => (
            "wire.jsonl · context / agent",
            "未知",
            "可识别的父项字段",
            "只读导入。缺少工作目录时可在独立样本目录中显式选择 @folder。",
        ),
        Provider::Antigravity => (
            "transcript.jsonl 或 conversation_summaries.db",
            "未知",
            "可识别的父项字段",
            "只读导入。缺少工作目录时可在独立样本目录中显式选择 @folder。",
        ),
        Provider::Hermes => (
            "state.db · sessions 与 messages",
            "未知",
            "可识别的父项字段",
            "只读导入。缺少工作目录时可在独立样本目录中显式选择 @folder。",
        ),
        Provider::Openclaw => (
            "JSONL 或 openclaw-agent.sqlite",
            "未知",
            "可识别的父项字段",
            "只读导入。缺少工作目录时可在独立样本目录中显式选择 @folder。",
        ),
        Provider::Codebuddy => (
            "项目对话 JSONL",
            "未知",
            "可识别的父项字段",
            "只读导入。缺少工作目录时可在独立样本目录中显式选择 @folder。",
        ),
        Provider::Zcode => (
            "db.sqlite · session 与 part",
            "time_archived（若可见）",
            "可识别的父项字段",
            "只读导入。缺少工作目录时可在独立样本目录中显式选择 @folder。",
        ),
        Provider::Craft => (
            "工作区 session.jsonl",
            "未知",
            "可识别的父项字段",
            "只读导入。缺少工作目录时可在独立样本目录中显式选择 @folder。",
        ),
        Provider::Devin => (
            "sessions.db · message_nodes",
            "未知",
            "可识别的父项字段",
            "只读导入。缺少工作目录时可在独立样本目录中显式选择 @folder。",
        ),
        Provider::Kilo => (
            "kilo.db 或 api_conversation_history.json",
            "time_archived（若可见）",
            "可识别的父项字段",
            "只读导入。缺少工作目录时可在独立样本目录中显式选择 @folder。",
        ),
        Provider::GrokBot => (
            "会话副本 .blob / .kblob",
            "未知",
            "可识别的父项字段",
            "只读导入。缺少工作目录时可在独立样本目录中显式选择 @folder。",
        ),
        Provider::Mimo => (
            "mimocode.db",
            "time_archived（若可见）",
            "可识别的父项字段",
            "只读导入。缺少工作目录时可在独立样本目录中显式选择 @folder。",
        ),
        Provider::Doubao => (
            "本地 trajectory.jsonl",
            "未知",
            "可识别的父项字段",
            "只读导入。缺少工作目录时可在独立样本目录中显式选择 @folder。",
        ),
        Provider::Qwen => (
            "千问办公项目 JSONL",
            "未知",
            "可识别的父项字段",
            "只读导入。缺少工作目录时可在独立样本目录中显式选择 @folder。",
        ),
    };
    Capabilities {
        provider,
        format,
        native_archive_read,
        relations,
        native_archive: provider == Provider::Codex,
        native_resume: false,
        native_delete: provider == Provider::Codex,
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
    if source.provider.extended() {
        state.extra_file(source, name, input)?;
    } else {
        state.consume(input, source)?;
    }
    Ok(state.finish(source, "fixture").map(|(r, _)| r))
}
