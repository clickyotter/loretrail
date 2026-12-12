//! Read a closed SQLite snapshot only. No client connection, WAL recovery or writes.
//! U+001F separates a logical session from its physical container inside the index.
use anyhow::{Context, Result, bail, ensure};
use rusqlite::{Connection, OpenFlags, OptionalExtension, limits::Limit, types::ValueRef};
use serde_json::{Map, Value as V, json};
use session_core::Provider as P;
use std::{
    path::Path,
    time::{Duration, Instant},
};

pub const SEP: char = '\u{1f}';
pub fn matches(p: P, name: &str) -> bool {
    matches!(
        (p, name),
        (P::Copilot, "session-store.db")
            | (P::Cursor, "state.vscdb")
            | (P::Opencode, "opencode.db" | "opencode-next.db")
            | (P::Hermes, "state.db")
            | (P::Zcode, "db.sqlite")
            | (P::Kilo, "kilo.db")
            | (P::Mimo, "mimocode.db")
            | (P::Openclaw, "openclaw-agent.sqlite")
            | (P::Devin, "sessions.db")
            | (P::Antigravity, "conversation_summaries.db")
    )
}

pub fn open(path: &Path) -> Result<Connection> {
    crate::validate_path(path)?;
    let path = path.canonicalize()?;
    let raw = path.to_str().context("快照路径必须为 UTF-8")?;
    for suffix in ["-wal", "-journal"] {
        ensure!(
            !Path::new(&format!("{raw}{suffix}")).try_exists()?,
            "请使用数据库关闭后的单文件快照"
        );
    }
    let clean = raw
        .strip_prefix(r"\\?\")
        .unwrap_or(raw)
        .replace('\\', "/")
        .replace('%', "%25")
        .replace('#', "%23")
        .replace('?', "%3F");
    let url = format!("file:{clean}?mode=ro&immutable=1");
    let mut db = Connection::open_with_flags(
        url,
        OpenFlags::SQLITE_OPEN_READ_ONLY
            | OpenFlags::SQLITE_OPEN_URI
            | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    db.execute_batch("PRAGMA query_only=ON; PRAGMA trusted_schema=OFF; PRAGMA temp_store=MEMORY; PRAGMA cache_size=-2048;")?;
    db.set_limit(Limit::SQLITE_LIMIT_LENGTH, 4 * 1024 * 1024)?;
    let start = Instant::now();
    db.progress_handler(
        10000,
        Some(move || start.elapsed() > Duration::from_secs(4)),
    )?;
    Ok(db)
}
fn table(db: &Connection, t: &str) -> bool {
    db.query_row("SELECT 1 FROM sqlite_schema WHERE type='table' AND name=? AND sql NOT LIKE 'CREATE VIRTUAL%'",[t],|_|Ok(())).is_ok()
}
pub fn ids(db: &Connection, p: P) -> Result<Vec<String>> {
    let sql = match p {
        P::Copilot | P::Hermes | P::Devin => "SELECT id FROM sessions",
        P::Cursor => "SELECT substr(key,14) FROM cursorDiskKV WHERE key GLOB 'composerData:*'",
        P::Openclaw => "SELECT session_id FROM session_windows",
        P::Antigravity => "SELECT conversation_id FROM conversation_summaries",
        P::Opencode if table(db, "session_v2") && table(db, "session") => {
            "SELECT id FROM session UNION SELECT id FROM session_v2"
        }
        P::Opencode if table(db, "session_v2") => "SELECT id FROM session_v2",
        P::Opencode | P::Kilo | P::Zcode | P::Mimo => "SELECT id FROM session",
        _ => bail!("未知快照类型"),
    };
    let mut st = db.prepare(&format!("{sql} LIMIT 30001"))?;
    let mut ids = Vec::new();
    let mut rows = st.query([])?;
    while let Some(r) = rows.next()? {
        let id: String = r.get(0)?;
        ensure!(
            crate::parser::bounded_id(&id) && ids.len() < 30000,
            "快照超出范围或标识异常"
        );
        ids.push(id);
    }
    Ok(ids)
}
pub struct Snapshot {
    pub head: V,
    pub events: Vec<V>,
    pub summary_only: bool,
}
fn to_json(v: ValueRef<'_>) -> V {
    match v {
        ValueRef::Null => V::Null,
        ValueRef::Text(s) | ValueRef::Blob(s) => std::str::from_utf8(s)
            .ok()
            .map_or(V::Null, |s| V::String(s.to_owned())),
        ValueRef::Integer(i) => i.into(),
        ValueRef::Real(n) => n.into(),
    }
}
fn row_object(r: &rusqlite::Row<'_>) -> rusqlite::Result<V> {
    let mut m = Map::new();
    for key in [
        "id",
        "title",
        "summary",
        "parent_id",
        "parent_session_id",
        "parent_conversation_id",
        "cwd",
        "working_directory",
        "directory",
        "updated_at",
        "started_at",
        "ended_at",
        "time_created",
        "time_updated",
        "time_archived",
        "last_modified_time",
        "display_name",
        "transcript_updated_at",
    ] {
        if let Ok(v) = r.get_ref(key) {
            m.insert(key.to_string(), to_json(v));
        }
    }
    Ok(V::Object(m))
}
fn events(
    db: &Connection,
    sql: &str,
    id: &str,
    mut map: impl FnMut(&rusqlite::Row<'_>) -> Result<Option<V>>,
) -> Result<Vec<V>> {
    let mut q = db.prepare(&format!("{sql} LIMIT 5001"))?;
    let mut rows = q.query([id])?;
    let mut all = vec![];
    let mut bytes = 0usize;
    let mut count = 0;
    while let Some(r) = rows.next()? {
        count += 1;
        ensure!(count <= 5000, "快照事件超出预算");
        if let Some(v) = map(r)? {
            bytes += serde_json::to_vec(&v)?.len();
            ensure!(
                all.len() < 5000 && bytes <= 16 * 1024 * 1024,
                "会话快照超过读取预算"
            );
            all.push(v)
        }
    }
    Ok(all)
}
fn parsed(r: &rusqlite::Row<'_>, i: usize) -> Result<V> {
    let s = r.get_ref(i)?.as_bytes()?;
    Ok(serde_json::from_slice(s)?)
}
fn value(db: &Connection, key: &str) -> Result<V> {
    let raw: Vec<u8> = db.query_row(
        "SELECT CAST(value AS BLOB) FROM cursorDiskKV WHERE key=?",
        [key],
        |r| r.get(0),
    )?;
    Ok(serde_json::from_slice(&raw)?)
}
fn cursor(db: &Connection, id: &str, body: bool) -> Result<Snapshot> {
    let h = value(db, &format!("composerData:{id}"))?;
    let mut out = Snapshot {
        head: json!({"title":h["name"],"updated_at":h["lastUpdatedAt"],"parent_id":h.pointer("/subagentInfo/parentComposerId")}),
        events: vec![],
        summary_only: false,
    };
    if body {
        let list = h["fullConversationHeadersOnly"]
            .as_array()
            .context("缺少气泡顺序")?;
        ensure!(list.len() <= 5000, "气泡数超出预算");
        let mut total = 0;
        for b in list {
            let Some(bid) = b["bubbleId"].as_str() else {
                bail!("缺少气泡 ID")
            };
            let m = value(db, &format!("bubbleId:{id}:{bid}"))?;
            let role = match b["type"].as_i64().or_else(|| m["type"].as_i64()) {
                Some(1) => "user",
                Some(2) => "assistant",
                _ => continue,
            };
            total += m["text"].as_str().map_or(0, str::len);
            ensure!(total <= 4 * 1024 * 1024, "气泡正文超过预算");
            out.events
                .push(json!({"role":role,"content":m["text"],"timestamp":m["createdAt"],"id":bid}))
        }
    }
    Ok(out)
}

pub fn read(db: &Connection, p: P, id: &str, scope: &str, content: bool) -> Result<Snapshot> {
    if p == P::Cursor {
        return cursor(db, id, content && scope == "@folder");
    }
    let (table_name, key) = match p {
        P::Copilot | P::Hermes | P::Devin => ("sessions", "id"),
        P::Openclaw => ("session_windows", "session_id"),
        P::Antigravity => ("conversation_summaries", "conversation_id"),
        P::Opencode
            if table(db, "session_v2")
                && db
                    .query_row("SELECT 1 FROM session_v2 WHERE id=?", [id], |_| Ok(()))
                    .optional()?
                    .is_some() =>
        {
            ("session_v2", "id")
        }
        P::Opencode | P::Kilo | P::Zcode | P::Mimo => ("session", "id"),
        _ => bail!("未知快照类型"),
    };
    ensure!(table(db, table_name), "不支持的快照表");
    let header = db.query_row(
        &format!("SELECT * FROM {table_name} WHERE {key}=?"),
        [id],
        row_object,
    )?;
    let match_scope = scope == "@folder"
        || ["cwd", "directory", "working_directory"]
            .iter()
            .filter_map(|k| header[*k].as_str())
            .any(|s| crate::same_project(scope, s));
    let mut out = Snapshot {
        head: header,
        events: vec![],
        summary_only: p == P::Antigravity,
    };
    if p == P::Openclaw {
        out.events = events(
            db,
            "SELECT event_json FROM transcript_events WHERE session_id=? ORDER BY seq",
            id,
            |r| Ok(Some(parsed(r, 0)?)),
        )?;
        return Ok(out);
    }
    if !content || !match_scope || out.summary_only {
        return Ok(out);
    }
    out.events = match p {
        P::Copilot => events(
            db,
            "SELECT user_message,assistant_response,timestamp FROM turns WHERE session_id=? ORDER BY turn_index",
            id,
            |r| {
                Ok(Some(
                    json!({"prompt":to_json(r.get_ref(0)?),"answer":to_json(r.get_ref(1)?),"timestamp":to_json(r.get_ref(2)?)}),
                ))
            },
        )?,
        P::Hermes => events(
            db,
            "SELECT role,content,timestamp FROM messages WHERE session_id=? ORDER BY timestamp,id",
            id,
            |r| {
                Ok(Some(
                    json!({"role":to_json(r.get_ref(0)?),"content":to_json(r.get_ref(1)?),"timestamp":to_json(r.get_ref(2)?)}),
                ))
            },
        )?,
        P::Devin => events(
            db,
            "SELECT chat_message,created_at FROM message_nodes WHERE session_id=? ORDER BY created_at,node_id",
            id,
            |r| {
                let mut m = parsed(r, 0)?;
                if !m.is_object()
                    || m.pointer("/telemetry/source")
                        .and_then(V::as_str)
                        .is_some_and(|s| !matches!(s, "user" | "assistant" | "human"))
                {
                    return Ok(None);
                }
                m["timestamp"] = to_json(r.get_ref(1)?);
                Ok(Some(m))
            },
        )?,
        P::Opencode | P::Kilo | P::Zcode | P::Mimo => {
            let mut list = vec![];
            if table(db, "session_message") {
                list = events(
                    db,
                    "SELECT type,data FROM session_message WHERE session_id=? ORDER BY seq",
                    id,
                    |r| {
                        let m = parsed(r, 1)?;
                        Ok(Some(
                            json!({"role":to_json(r.get_ref(0)?),"content":m["content"],"text":m["text"],"timestamp":m.pointer("/time/created")}),
                        ))
                    },
                )?;
            }
            if list.is_empty() && table(db, "message") && table(db, "part") {
                list = events(
                    db,
                    "SELECT m.data,p.data,m.id FROM message m JOIN part p ON p.message_id=m.id AND p.session_id=m.session_id WHERE m.session_id=? ORDER BY m.id,p.id",
                    id,
                    |r| {
                        let part = parsed(r, 1)?;
                        if part["type"] != "text"
                            || part["synthetic"] == true
                            || part["ignored"] == true
                        {
                            return Ok(None);
                        }
                        let msg = parsed(r, 0)?;
                        Ok(Some(
                            json!({"role":msg["role"],"content":part["text"],"timestamp":msg.pointer("/time/created"),"id":to_json(r.get_ref(2)?)}),
                        ))
                    },
                )?;
            }
            ensure!(
                !list.is_empty()
                    || table(db, "session_message")
                    || (table(db, "message") && table(db, "part")),
                "缺少可识别的消息表"
            );
            list
        }
        _ => bail!("未知快照类型"),
    };
    Ok(out)
}
