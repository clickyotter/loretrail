//! Supplementary formats use bounded replay. Event numbers are logical positions.
use super::*;
use crate::database::Snapshot;
use Provider as P;
use std::io::Read;

fn first<'a>(v: &'a Value, keys: &[&str]) -> &'a str {
    keys.iter()
        .map(|k| field(v, k))
        .find(|s| !s.is_empty())
        .unwrap_or_default()
}
fn plain(v: &Value) -> String {
    if let Some(items) = v.as_array() {
        return items
            .iter()
            .filter(|b| b["thought"] != true && b["hidden"] != true && b["synthetic"] != true)
            .filter_map(|b| match first(b, &["/type", "/kind"]) {
                "text" | "input_text" | "output_text" => Some(first(b, &["/text", "/data"])),
                "" if b.get("text").is_some() && b.get("thought") != Some(&Value::Bool(true)) => {
                    Some(field(b, "/text"))
                }
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n");
    }
    if field(v, "/type") == "text" {
        return first(v, &["/text", "/content"]).to_string();
    }
    content(v)
}

impl State {
    pub(crate) fn fallback_time(&mut self, t: i64) {
        if self.meta.updated == 0 {
            self.meta.updated = t
        }
    }
    pub(crate) fn snapshot(&mut self, s: &Source, id: &str, data: Snapshot) -> Result<()> {
        self.set_id(id)?;
        self.meta.native_kind = "snapshot".into();
        self.header(s, &data.head)?;
        if data.summary_only {
            self.meta.native_kind = "summary".into();
            self.meta.issues += 1;
        }
        if data.head.get("time_archived").is_some() {
            self.archive = if as_time(&data.head["time_archived"]) > 0 {
                Archive::Archived
            } else {
                Archive::Active
            };
        }
        for v in data.events {
            self.event(s, &v)?;
        }
        Ok(())
    }
    fn header(&mut self, s: &Source, v: &Value) -> Result<i64> {
        if s.discovered() || s.cwd == "@folder" {
            self.meta.project_matches = Some(true)
        } else {
            for dir in [
                "/cwd",
                "/directory",
                "/workingDirectory",
                "/working_directory",
                "/info/cwd",
            ]
            .map(|k| field(v, k))
            .into_iter()
            .filter(|x| !x.is_empty())
            {
                if !same_project(&s.cwd, dir) {
                    self.meta.project_matches = Some(false);
                    return Ok(0);
                }
                if self.meta.project_matches.is_none() {
                    self.meta.project_matches = Some(true)
                }
            }
        }
        let kind = field(v, "/type");
        if !self.meta.native_confirmed {
            let id = first(v, &["/sessionId", "/session_id"]);
            if !id.is_empty() && self.meta.relation.is_none() {
                self.set_id(id)?
            } else if (kind == "session" || s.provider == P::Craft && self.meta.line == 0)
                && bounded_id(field(v, "/id"))
            {
                self.set_id(field(v, "/id"))?
            }
        }
        if s.content && (self.meta.line == 0 || kind == "session") {
            self.set_title(
                first(v, &["/title", "/name", "/summary", "/display_name"]),
                2,
            )
        }
        self.set_parent(
            first(
                v,
                &[
                    "/parent_id",
                    "/parent_session_id",
                    "/parent_conversation_id",
                    "/parentSessionId",
                ],
            ),
            RelationKind::Spawned,
        );
        let t = [
            "/timestamp",
            "/timestampMs",
            "/time",
            "/createdAt",
            "/created_at",
            "/updated_at",
            "/started_at",
            "/ended_at",
            "/time_updated",
            "/time_created",
            "/lastUpdated",
            "/last_modified_time",
            "/transcript_updated_at",
            "/data/meta/timestamp",
            "/value/precedingTimestampMs",
        ]
        .iter()
        .filter_map(|k| v.pointer(k))
        .map(as_time)
        .max()
        .unwrap_or(0);
        self.meta.updated = self.meta.updated.max(t);
        Ok(t)
    }
    fn event(&mut self, s: &Source, v: &Value) -> Result<()> {
        let t = self.header(s, v)?;
        self.meta.line += 1;
        if self.meta.project_matches == Some(false) {
            return Ok(());
        }
        let kind = first(v, &["/type", "/kind"]);
        if [
            "/hidden",
            "/isMeta",
            "/synthetic",
            "/providerData/isSummary",
            "/isCompactSummary",
            "/thought",
            "/isSummary",
            "/isHidden",
            "/message/hidden",
            "/ignored",
        ]
        .iter()
        .any(|k| v.pointer(k) == Some(&Value::Bool(true)))
            || matches!(
                kind,
                "reasoning"
                    | "tool_result"
                    | "function_call"
                    | "function_call_result"
                    | "summary"
                    | "thinking"
                    | "system"
            )
        {
            return Ok(());
        }
        if s.provider == P::Copilot {
            self.meta.nonempty_input = true;
            if s.content {
                self.emit(Role::User, "turn.prompt", "", field(v, "/prompt"), t, false);
                self.meta.line += 1;
                self.emit(
                    Role::Assistant,
                    "turn.response",
                    "",
                    field(v, "/answer"),
                    t,
                    false,
                );
            }
            return Ok(());
        }
        let mut msg = if v["message"].is_object() {
            &v["message"]
        } else {
            v
        };
        let mut role = first(msg, &["/role", "/type"]);
        let mut body = &msg["content"];
        match s.provider {
            P::Grok => {
                let update = &v["params"]["update"];
                role = field(update, "/sessionUpdate");
                body = &update["content"];
            }
            P::Kiro => {
                role = kind;
                body = &v["data"]["content"];
            }
            P::Kimi => match kind {
                "agent.message.appended" => {
                    msg = &v["message"]["message"];
                    role = field(msg, "/role");
                    body = &msg["content"]
                }
                "context.append_message" => {}
                "turn.prompt" | "turn.steer" => {
                    role = "user";
                    body = v["input"].get("content").unwrap_or(&v["input"]);
                }
                "context.append_loop_event" if field(v, "/event/type") == "content.part" => {
                    role = "assistant";
                    body = &v["event"]["part"];
                }
                _ => return Ok(()),
            },
            P::GrokBot if kind == "send-message" => {
                role = "assistant";
                body = msg;
            }
            P::GrokBot if kind != "message" || v.get("fromAgent").is_some() => return Ok(()),
            P::Cursor if role.is_empty() => role = field(v, "/role"),
            P::Pi | P::Omp | P::Openclaw if kind != "message" && !kind.is_empty() => return Ok(()),
            _ => {}
        }
        let role = match role {
            "user" | "human" | "USER_INPUT" | "user_message_chunk" | "Prompt" => Role::User,
            "assistant"
            | "gemini"
            | "PLANNER_RESPONSE"
            | "agent_message_chunk"
            | "AssistantMessage" => Role::Assistant,
            _ => return Ok(()),
        };
        self.meta.nonempty_input = true;
        if !s.content {
            return Ok(());
        }
        let mut text = plain(body);
        if text.is_empty() && body.is_null() {
            text = field(msg, "/text").to_string()
        }
        for (a, b) in [
            ("<USER_REQUEST>", "</USER_REQUEST>"),
            ("<user_query>", "</user_query>"),
        ] {
            if let Some((_, rest)) = text.split_once(a) {
                text = rest
                    .split_once(b)
                    .map_or("", |(val, _)| val)
                    .trim()
                    .to_string()
            }
        }
        if s.provider == P::Kimi
            && kind == "context.append_message"
            && self
                .messages
                .last()
                .is_some_and(|m| m.role == role && m.text == text.trim())
        {
            return Ok(());
        }
        let typ = if bounded_id(kind)
            && kind.len() < 48
            && kind
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "_-.".contains(c))
        {
            kind
        } else {
            "message"
        };
        self.emit(
            role,
            typ,
            first(v, &["/uuid", "/id", "/message/id"]),
            &text,
            t,
            false,
        );
        Ok(())
    }
    pub(crate) fn extra_file(
        &mut self,
        s: &Source,
        name: &str,
        mut input: impl BufRead,
    ) -> Result<()> {
        let stem = file_id(name);
        self.meta.id = if !bounded_id(stem)
            || matches!(
                stem,
                "wire"
                    | "updates"
                    | "session"
                    | "transcript"
                    | "trajectory"
                    | "api_conversation_history"
            )
            || s.provider == P::GrokBot
        {
            fingerprint(&[&s.id, name])
        } else {
            stem.to_string()
        };
        if let Some(rel) = path_relation(name) {
            self.meta.id = format!("{}:{}", rel.parent_native_id, self.meta.id);
            self.meta.relation = Some(rel);
            self.meta.native_kind = "subagent".into();
        }
        let whole = name.ends_with(".json") || s.provider == P::GrokBot;
        let mut buf = vec![];
        let mut snapshot = None;
        loop {
            buf.clear();
            if whole {
                input
                    .by_ref()
                    .take(8 * 1024 * 1024 + 1)
                    .read_to_end(&mut buf)?;
                ensure!(buf.len() <= 8 * 1024 * 1024, "JSON 快照超过读取预算");
            } else {
                input
                    .by_ref()
                    .take(MAX_LINE as u64 + 1)
                    .read_until(b'\n', &mut buf)?;
                ensure!(buf.len() <= MAX_LINE, "记录超过读取预算");
            }
            if buf.is_empty() {
                break;
            }
            self.meta.offset += buf.len() as u64;
            ensure!(self.meta.offset <= MAX_DECODED, "来源超出读取预算");
            let mut bytes = buf.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&buf);
            if name.ends_with(".kblob")
                && let Some(pos) = bytes.iter().position(|&c| c == b'\n')
            {
                bytes = &bytes[pos + 1..];
            }
            let Ok(mut row) = serde_json::from_slice::<Value>(bytes) else {
                self.meta.issues += 1;
                if whole { break } else { continue }
            };
            match s.provider {
                P::Gemini => {
                    self.header(s, &row)?;
                    if row["$set"].is_object() {
                        row = row["$set"].take();
                        self.header(s, &row)?;
                    }
                    if row["messages"].is_array() {
                        snapshot = Some(row["messages"].take());
                    } else if row["type"].is_string() {
                        self.event(s, &row)?;
                    }
                }
                P::GrokBot => {
                    self.header(s, &row)?;
                    snapshot = Some(row["value"]["entries"].take());
                }
                P::Kilo => snapshot = Some(row),
                _ => self.event(s, &row)?,
            }
            if whole || self.meta.project_matches == Some(false) {
                break;
            }
        }
        if let Some(rows) = snapshot {
            let Some(items) = rows.as_array() else {
                bail!("未知的会话快照")
            };
            for row in items {
                self.event(s, row)?
            }
        }
        if self.meta.line == 0 || !self.meta.nonempty_input && !self.meta.native_confirmed {
            self.meta.project_matches = Some(false)
        }
        Ok(())
    }
}
