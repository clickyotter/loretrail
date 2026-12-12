//! Normalization for documented transcript families. Only allowlisted
//! text blocks enter the projection. Reasoning, raw commands and attachments stay out.
mod extended;
use anyhow::{Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use session_core::*;
use std::io::BufRead;
use std::path::Path;

const MAX_LINE: usize = 1024 * 1024;
const MAX_DECODED: u64 = 128 * 1024 * 1024;
const MAX_TEXT: usize = 4 * 1024 * 1024;
const MAX_MESSAGES: usize = 5000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct ResumeState {
    id: String,
    project_matches: Option<bool>,
    title: String,
    title_priority: u8,
    native_kind: String,
    activity: Activity,
    relation: Option<Relation>,
    updated: i64,
    line: u64,
    pub offset: u64,
    issues: u32,
    generation: Option<u64>,
    dsh_last_seq: Option<u64>,
    seed_end: Option<u64>,
    unsupported: bool,
    discarded: bool,
    user_input_seen: bool,
    native_confirmed: bool,
    awaiting_seed: bool,
    nonempty_input: bool,
}

pub(crate) struct State {
    meta: ResumeState,
    archive: Archive,
    messages: Vec<Message>,
    text_bytes: usize,
    tail_open: bool,
    is_subagent: bool,
}

fn field<'a>(row: &'a Value, path: &str) -> &'a str {
    row.pointer(path)
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
}

fn as_time(row: &Value) -> i64 {
    if let Some(v) = row.as_i64() {
        return if v > 10_000_000_000 {
            v / 1000
        } else {
            v.max(0)
        };
    }
    row.as_str()
        .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
        .map(|t| t.timestamp())
        .unwrap_or(0)
}

fn normalize_project(value: &str) -> String {
    let fixed = value.replace('\\', "/");
    let s = fixed
        .strip_prefix("//?/")
        .unwrap_or(&fixed)
        .trim_end_matches('/');
    if s.as_bytes().get(1) == Some(&b':') {
        s.to_lowercase()
    } else {
        s.into()
    }
}

pub fn same_project(requested: &str, observed: &str) -> bool {
    !requested.trim().is_empty()
        && !observed.trim().is_empty()
        && normalize_project(requested) == normalize_project(observed)
}

fn content(value: &Value) -> String {
    if let Some(s) = value.as_str() {
        return s.trim().to_owned();
    }
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter(|block| matches!(field(block, "/type"), "text" | "input_text" | "output_text"))
        .filter_map(|b| b["text"].as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

pub(crate) fn bounded_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 256
        && !id.chars().any(char::is_control)
        && !id.contains(['\\', '/', '?', '#'])
        && redact(id) == id
}

fn file_id(name: &str) -> &str {
    let name = name.trim_end_matches(".zstd").trim_end_matches(".zst");
    Path::new(name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
}

fn path_relation(name: &str) -> Option<Relation> {
    let path = Path::new(name);
    let dir = path.parent()?;
    if dir.file_name()?.to_str()? != "subagents" {
        return None;
    }
    let parent = dir.parent()?.file_name()?.to_str()?;
    bounded_id(parent).then(|| Relation {
        kind: RelationKind::Spawned,
        parent_native_id: parent.into(),
    })
}

impl State {
    pub(crate) fn new(source: &Source, name: &str) -> Self {
        let is_tree = matches!(source.provider, Provider::Claude | Provider::Workbuddy);
        let relation = if is_tree { path_relation(name) } else { None };
        let is_subagent = relation.is_some();
        let mut id = String::new();
        if is_tree && bounded_id(file_id(name)) {
            id = file_id(name).to_string();
            if let Some(parent) = &relation {
                id = format!("{}:{}", parent.parent_native_id, id);
            }
        }
        let mut archive = Archive::Unknown;
        if source.provider == Provider::Codex {
            let folder = source
                .root
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or_default();
            let first = name.split(['/', '\\']).next().unwrap_or("");
            archive = match (folder, first) {
                ("archived_sessions", _) | (_, "archived_sessions") => Archive::Archived,
                ("sessions", _) | (_, "sessions") => Archive::Active,
                _ => Archive::Unknown,
            };
        }
        let meta = ResumeState {
            id,
            project_matches: source.discovered().then_some(true),
            title: String::new(),
            title_priority: 0,
            native_kind: if is_subagent {
                "subagent".into()
            } else {
                "session".into()
            },
            activity: Activity::Unknown,
            relation,
            updated: 0,
            line: 0,
            offset: 0,
            issues: 0,
            generation: None,
            dsh_last_seq: None,
            seed_end: None,
            unsupported: false,
            discarded: false,
            user_input_seen: false,
            native_confirmed: false,
            awaiting_seed: false,
            nonempty_input: false,
        };
        Self {
            meta,
            archive,
            messages: Vec::new(),
            text_bytes: 0,
            tail_open: false,
            is_subagent,
        }
    }

    pub(crate) fn resume(
        source: &Source,
        name: &str,
        meta: ResumeState,
        messages: Vec<Message>,
    ) -> Self {
        let mut state = Self::new(source, name);
        state.text_bytes = messages.iter().map(|m| m.text.len()).sum();
        state.messages = messages;
        state.meta = meta;
        state
    }

    /// Only advance offset past complete records, even when a writer tears a final line.
    pub(crate) fn consume(&mut self, mut input: impl BufRead, source: &Source) -> Result<()> {
        let mut buf = Vec::new();
        loop {
            buf.clear();
            let mut oversized = false;
            let mut consumed = 0u64;
            loop {
                let piece = match input.fill_buf() {
                    Ok(b) => b,
                    Err(_) => {
                        self.tail_open = true;
                        return Ok(());
                    }
                };
                if piece.is_empty() {
                    if consumed > 0 {
                        self.tail_open = true;
                    }
                    return Ok(());
                }
                let boundary = piece.iter().position(|&b| b == b'\n');
                let n = boundary.map_or(piece.len(), |i| i + 1);
                consumed += n as u64;
                if self.meta.offset.saturating_add(consumed) > MAX_DECODED {
                    self.meta.issues += 1;
                    self.meta.discarded = true;
                    return Ok(());
                }
                if buf.len() + n > MAX_LINE {
                    oversized = true;
                }
                if !oversized {
                    buf.extend_from_slice(&piece[..n]);
                }
                input.consume(n);
                if boundary.is_some() {
                    break;
                }
            }
            self.meta.offset += consumed;
            self.meta.line += 1;
            if oversized {
                self.meta.issues += 1;
                continue;
            }
            if buf.iter().all(u8::is_ascii_whitespace) {
                continue;
            }
            let bytes = buf.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&buf);
            let Ok(row) = serde_json::from_slice::<Value>(bytes) else {
                self.meta.issues += 1;
                continue;
            };
            if !row.is_object() {
                self.meta.issues += 1;
                continue;
            }
            let cwd = match source.provider {
                Provider::Codex if field(&row, "/type") == "session_meta" => {
                    field(&row, "/payload/cwd")
                }
                _ => field(&row, "/cwd"),
            };
            if !cwd.is_empty() {
                let eligible = source.discovered() || same_project(&source.cwd, cwd);
                if self.meta.project_matches == Some(true) && !eligible {
                    bail!("会话跨越授权项目范围");
                }
                self.meta.project_matches = Some(eligible);
                if !eligible {
                    return Ok(());
                }
            }
            let t = as_time(&row["timestamp"])
                .max(as_time(&row["time"]))
                .max(as_time(&row["createdAt"]));
            self.meta.updated = self.meta.updated.max(t);
            let kind = field(&row, "/type");
            if kind.is_empty() {
                self.meta.issues += 1;
                continue;
            }
            if matches!(
                kind,
                "user"
                    | "assistant"
                    | "message"
                    | "user/message"
                    | "assistant/message"
                    | "function_call"
                    | "function_call_result"
            ) || (matches!(kind, "event_msg" | "response_item")
                && matches!(
                    field(&row, "/payload/type"),
                    "message"
                        | "agent_message"
                        | "user_message"
                        | "function_call"
                        | "function_call_output"
                ))
            {
                self.meta.nonempty_input = true;
            }
            match source.provider {
                Provider::Codex => self.codex(&row, kind, t, source.content)?,
                Provider::Claude => self.claude(&row, kind, t, source.content)?,
                Provider::Dsh => self.dsh(&row, kind, t, source.content)?,
                Provider::Workbuddy => self.workbuddy(&row, kind, t, source.content)?,
                _ => bail!("扩展格式需要独立读取器"),
            }
            if self.meta.unsupported {
                return Ok(());
            }
        }
    }

    fn set_id(&mut self, id: &str) -> Result<()> {
        ensure!(bounded_id(id), "无效的原生会话标识");
        if self.meta.native_confirmed && self.meta.id != id {
            bail!("单一来源出现冲突的原生标识");
        }
        self.meta.id = id.to_string();
        self.meta.native_confirmed = true;
        Ok(())
    }

    fn set_title(&mut self, title: &str, priority: u8) {
        if !title.is_empty() && priority >= self.meta.title_priority && !is_context(title) {
            self.meta.title = clip(&redact(title).replace(['\r', '\n'], " "), 90);
            self.meta.title_priority = priority;
        }
    }

    fn emit(
        &mut self,
        role: Role,
        kind: &str,
        native_id: &str,
        text: &str,
        timestamp: i64,
        failed: bool,
    ) {
        if text.trim().is_empty() || is_context(text) {
            return;
        }
        let full = redact(text.trim());
        let clipped = full.chars().nth(MAX_MESSAGE_CHARS).is_some();
        let text = clip(&full, MAX_MESSAGE_CHARS);
        if role == Role::User {
            if self.meta.title_priority == 0 {
                self.set_title(&text, 1);
            }
            self.meta.user_input_seen = true;
        }
        if self.messages.len() >= MAX_MESSAGES || self.text_bytes + text.len() > MAX_TEXT {
            if !self.meta.discarded {
                self.meta.issues += 1;
            }
            self.meta.discarded = true;
            return;
        }
        self.text_bytes += text.len();
        let digest = fingerprint(&[role.label(), kind, &full, &timestamp.to_string(), native_id]);
        self.messages.push(Message {
            native_id: bounded_id(native_id).then(|| native_id.to_string()),
            kind: kind.to_owned(),
            role,
            text,
            number: self.meta.line,
            clipped,
            timestamp,
            failed,
            digest,
        });
    }

    fn set_parent(&mut self, id: &str, kind: RelationKind) {
        if bounded_id(id) && self.meta.id != id {
            self.meta.relation = Some(Relation {
                kind,
                parent_native_id: id.to_string(),
            });
        } else if !id.is_empty() {
            self.meta.issues += 1;
        }
    }

    fn codex(&mut self, row: &Value, kind: &str, t: i64, allow: bool) -> Result<()> {
        let p = &row["payload"];
        let ty = field(p, "/type");
        match kind {
            "session_meta" => {
                self.set_id(field(p, "/id"))?;
                let parent = field(p, "/source/subagent/thread_spawn/parent_thread_id");
                let origin = field(p, "/source");
                if !parent.is_empty() {
                    self.set_parent(parent, RelationKind::Spawned);
                    self.meta.native_kind = "subagent.thread_spawn".into();
                } else if !field(p, "/forked_from_id").is_empty() {
                    self.set_parent(field(p, "/forked_from_id"), RelationKind::Forked);
                    self.meta.native_kind = "fork".into();
                } else if !origin.is_empty() {
                    self.meta.native_kind = clip(&redact(origin), 48);
                } else if p["source"].get("subagent").is_some() {
                    self.meta.native_kind = "subagent".into();
                }
            }
            "response_item" => {
                if !allow {
                    return Ok(());
                }
                match ty {
                    "message" => {
                        let role = match field(p, "/role") {
                            "user" => Role::User,
                            "assistant" => Role::Assistant,
                            _ => return Ok(()),
                        };
                        self.emit(role, ty, field(p, "/id"), &content(&p["content"]), t, false);
                    }
                    "function_call_output" | "custom_tool_call_output" => {
                        let output = field(p, "/output");
                        let lower = output.to_ascii_lowercase();
                        let failed = lower.starts_with("error")
                            || ["exit code ", "exit_code\":", "exit_code\": "]
                                .iter()
                                .any(|key| {
                                    lower.split_once(key).is_some_and(|(_, tail)| {
                                        let n = tail
                                            .trim_start()
                                            .split(|c: char| !c.is_ascii_digit() && c != '-')
                                            .next()
                                            .unwrap_or("");
                                        n.parse::<i32>().is_ok_and(|value| value != 0)
                                    })
                                });
                        let note = if failed {
                            "工具执行失败，原始输出留在来源中"
                        } else {
                            "工具已返回结果，原始输出留在来源中"
                        };
                        self.emit(Role::Tool, ty, field(p, "/call_id"), note, t, failed);
                    }
                    "reasoning"
                    | "function_call"
                    | "custom_tool_call"
                    | "web_search_call"
                    | "image_generation_call"
                    | "ghost_snapshot"
                    | "compaction" => {}
                    _ => self.meta.issues += 1,
                }
            }
            "event_msg" => match ty {
                "task_started" | "turn_started" => self.meta.activity = Activity::Running,
                "task_complete" | "turn_complete" | "turn_aborted" => {
                    self.meta.activity = Activity::Ended
                }
                "thread_name_updated" if allow => self.set_title(field(p, "/thread_name"), 3),
                _ => {}
            },
            "turn_context" | "compacted" | "context_compacted" => {}
            _ => self.meta.issues += 1,
        }
        Ok(())
    }

    fn claude(&mut self, row: &Value, kind: &str, t: i64, allow: bool) -> Result<()> {
        let id = field(row, "/sessionId");
        if !id.is_empty() && !self.is_subagent {
            self.set_id(id)?;
        }
        if row["isSidechain"] == true && !self.is_subagent {
            self.meta.native_kind = "sidechain".into();
        }
        if !allow {
            return Ok(());
        }
        let native = field(row, "/uuid");
        match kind {
            "custom-title" => self.set_title(field(row, "/customTitle"), 3),
            "ai-title" => self.set_title(field(row, "/aiTitle"), 2),
            "user" | "assistant" => {
                if row["isMeta"] == true || row["isCompactSummary"] == true {
                    return Ok(());
                }
                let value = &row["message"]["content"];
                let text = content(value);
                if !text.is_empty() {
                    self.emit(
                        if kind == "user" {
                            Role::User
                        } else {
                            Role::Assistant
                        },
                        kind,
                        native,
                        &text,
                        t,
                        false,
                    );
                } else if let Some(blocks) = value.as_array() {
                    let mut results = blocks
                        .iter()
                        .filter(|b| field(b, "/type") == "tool_result")
                        .peekable();
                    if results.peek().is_some() {
                        let failed = results.any(|v| v["is_error"] == true);
                        let note = if failed {
                            "工具执行失败，原始输出留在来源中"
                        } else {
                            "工具已返回结果，原始输出留在来源中"
                        };
                        self.emit(Role::Tool, "tool_result", native, note, t, failed);
                    }
                }
            }
            "system"
            | "progress"
            | "file-history-snapshot"
            | "queue-operation"
            | "summary"
            | "last-prompt"
            | "pr-link"
            | "agent-name"
            | "agent-color"
            | "attachment"
            | "permission-mode"
            | "mode"
            | "agent-setting"
            | "tag"
            | "thinking" => {}
            _ => self.meta.issues += 1,
        }
        Ok(())
    }

    fn dsh(&mut self, row: &Value, kind: &str, t: i64, allow: bool) -> Result<()> {
        if kind == "session" {
            self.set_id(field(row, "/id"))?;
            self.meta.generation = row["version"].as_u64().or(Some(0));
            self.meta.unsupported = self.meta.generation.is_some_and(|v| v > 4)
                || (row.get("version").is_some() && row["version"].as_u64().is_none());
            self.meta.awaiting_seed =
                row["isSeeded"] == true && self.meta.generation.is_some_and(|v| v >= 2);
            let parent = field(row, "/parentSession");
            let origin = field(row, "/origin");
            if !origin.is_empty() {
                self.meta.native_kind = clip(&redact(origin), 48);
            }
            if !parent.is_empty() {
                let child =
                    origin == "subagent" || row["delegationDepth"].as_u64().is_some_and(|v| v > 0);
                self.set_parent(
                    parent,
                    if child {
                        RelationKind::Spawned
                    } else {
                        RelationKind::Forked
                    },
                );
                self.meta.seed_end = row["seedLength"].as_u64();
            }
            return Ok(());
        }
        if let Some(seq) = row["seq"].as_u64() {
            if self
                .meta
                .dsh_last_seq
                .is_some_and(|last| last.checked_add(1) != Some(seq))
            {
                self.meta.issues += 1;
            }
            self.meta.dsh_last_seq = Some(seq);
            if self.meta.seed_end.is_some_and(|end| seq < end) {
                return Ok(());
            }
        }
        if field(row, "/surfaceOp/op") == "replace" {
            return Ok(());
        }
        let data = &row["data"];
        let msg_id = row["seq"]
            .as_u64()
            .map(|n| n.to_string())
            .unwrap_or_default();
        match kind {
            "session/end-seed" if data["inherited"] == true => {
                self.meta.awaiting_seed = false;
                self.messages.clear();
                self.text_bytes = 0;
                self.meta.title.clear();
                self.meta.title_priority = 0;
                self.meta.user_input_seen = false;
                self.meta.nonempty_input = false;
                self.meta.activity = Activity::Unknown;
            }
            "session/end-seed" => self.meta.awaiting_seed = false,
            _ if self.meta.awaiting_seed => {}
            "turn/start" => self.meta.activity = Activity::Running,
            "turn/end" => self.meta.activity = Activity::Ended,
            "session/title" if allow => self.set_title(field(data, "/title"), 2),
            "user/message" if allow && matches!(field(data, "/source/kind"), "" | "user") => {
                self.emit(
                    Role::User,
                    kind,
                    &msg_id,
                    &content(&data["content"]),
                    t,
                    false,
                );
            }
            "assistant/message" if allow => {
                self.emit(
                    Role::Assistant,
                    kind,
                    &msg_id,
                    &content(&data["message"]["content"]),
                    t,
                    false,
                );
            }
            "tool/result" if allow => {
                let failed = data["isError"] == true
                    || data["message"]["isError"] == true
                    || data["error"].is_object();
                let note = if failed {
                    "工具执行失败，原始输出留在来源中"
                } else {
                    "工具已返回结果，原始输出留在来源中"
                };
                self.emit(Role::Tool, kind, &msg_id, note, t, failed);
            }
            _ if kind.starts_with("user/")
                || kind.starts_with("assistant/")
                || kind.starts_with("session/")
                || kind.starts_with("tool/")
                || kind.starts_with("system/")
                || kind.starts_with("turn/")
                || kind.starts_with("developer/")
                || kind.starts_with("subagent/")
                || kind.starts_with("feedback/") => {}
            _ => self.meta.issues += 1,
        }
        Ok(())
    }

    fn workbuddy(&mut self, row: &Value, kind: &str, t: i64, allow: bool) -> Result<()> {
        if !self.is_subagent && !field(row, "/sessionId").is_empty() {
            self.set_id(field(row, "/sessionId"))?;
        }
        if kind == "session-meta" && !field(row, "/mode").is_empty() {
            self.meta.native_kind = clip(&redact(field(row, "/mode")), 48);
        }
        if !allow {
            return Ok(());
        }
        match kind {
            "custom-title" => self.set_title(field(row, "/customTitle"), 4),
            "ai-title" => self.set_title(field(row, "/aiTitle"), 3),
            "topic" => self.set_title(field(row, "/topic"), 2),
            "message" => {
                if [
                    "isSummary",
                    "isMeta",
                    "isCompactInternal",
                    "backgroundTaskNotification",
                    "teammateMessage",
                ]
                .iter()
                .any(|k| {
                    [row.get(k), row["providerData"].get(k)]
                        .into_iter()
                        .flatten()
                        .any(|v| !v.is_null() && *v != false)
                }) {
                    return Ok(());
                }
                let role = match field(row, "/role") {
                    "user" => Role::User,
                    "assistant" => Role::Assistant,
                    _ => return Ok(()),
                };
                self.emit(
                    role,
                    kind,
                    field(row, "/id"),
                    &content(&row["content"]),
                    t,
                    false,
                );
            }
            "function_call_result" => {
                let failed =
                    row["isError"] == true || matches!(field(row, "/status"), "error" | "failed");
                let note = if failed {
                    "工具执行失败，原始输出留在来源中"
                } else {
                    "工具已返回结果，原始输出留在来源中"
                };
                self.emit(Role::Tool, kind, field(row, "/callId"), note, t, failed);
            }
            "function_call"
            | "reasoning"
            | "session-meta"
            | "usage"
            | "system"
            | "summary"
            | "file-history-snapshot"
            | "progress"
            | "metadata" => {}
            _ => self.meta.issues += 1,
        }
        Ok(())
    }

    pub(crate) fn finish(self, source: &Source, revision: &str) -> Option<(Record, ResumeState)> {
        let mut meta = self.meta;
        if meta.project_matches != Some(true) || !bounded_id(&meta.id) {
            return None;
        }
        let unshown = source.content && meta.nonempty_input && self.messages.is_empty();
        let coverage = if meta.unsupported {
            Coverage::Unsupported
        } else if meta.issues > 0 || self.tail_open || meta.awaiting_seed || unshown {
            Coverage::Partial
        } else if !source.content {
            Coverage::Metadata
        } else {
            Coverage::Fresh
        };
        let title = if !source.content {
            format!("{} · 元数据", source.provider.label())
        } else if meta.title.is_empty() {
            format!("{} · 无标题", source.provider.label())
        } else {
            meta.title.clone()
        };
        let duplicate_digest =
            if coverage == Coverage::Fresh && meta.user_input_seen && self.messages.len() >= 2 {
                let mut h = blake3::Hasher::new();
                for m in &self.messages {
                    if m.clipped
                        || m.role == Role::Tool
                        || m.text.contains("已省略")
                        || m.text.contains("已脱敏")
                    {
                        meta.discarded = true;
                        break;
                    }
                    h.update(fingerprint(&[m.role.label(), &m.text]).as_bytes());
                }
                (!meta.discarded).then(|| h.finalize().to_hex().to_string())
            } else {
                None
            };
        let head = Head {
            key: source.key(&meta.id),
            project: source.project.clone(),
            title,
            native_kind: meta.native_kind.clone(),
            updated: meta.updated,
            archive: self.archive,
            activity: meta.activity,
            coverage,
            relation: meta.relation.clone(),
            issues: meta.issues
                + u32::from(self.tail_open)
                + u32::from(unshown || meta.awaiting_seed),
            message_count: self.messages.len() as u32,
            revision: revision.into(),
            duplicate_digest,
        };
        Some((
            Record {
                head,
                messages: self.messages,
            },
            meta,
        ))
    }
}
