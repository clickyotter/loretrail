use rusqlite::Connection;
use session_core::{Archive, Coverage, Provider as P, Source};
use session_providers::{DiskProvider, ReadOutcome, ReadProvider};
use std::{fs, path::Path};

fn open(root: &Path, provider: P, cwd: &str, content: bool) -> DiskProvider {
    DiskProvider::open(Source {
        id: "sample".into(),
        provider,
        host: "lab".into(),
        profile: "test".into(),
        project: "demo".into(),
        root: root.into(),
        cwd: cwd.into(),
        content,
    })
    .unwrap()
}
fn verify(p: P, name: &str, input: &str, sql: bool) {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join(name);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    if sql {
        Connection::open(&file)
            .unwrap()
            .execute_batch(input)
            .unwrap()
    } else {
        fs::write(&file, input).unwrap()
    }
    let before = blake3::hash(&fs::read(&file).unwrap());
    for body in [false, true] {
        let disk = open(tmp.path(), p, "@folder", body);
        let inv = disk.enumerate().unwrap();
        assert_eq!(inv.files.len(), 1, "{p:?} {name}");
        let f = &inv.files[0];
        let ReadOutcome::Parsed {
            record, checkpoint, ..
        } = disk.read(f, None).unwrap()
        else {
            panic!("excluded {p:?}")
        };
        if p == P::Antigravity && sql {
            assert_eq!(record.head.coverage, Coverage::Partial);
        } else if body {
            assert_eq!(record.messages.len(), 1, "{p:?} {name}");
            assert_eq!(record.messages[0].text, "Parcel", "{p:?}");
        } else {
            assert!(record.messages.is_empty());
            assert!(!record.head.title.contains("Parcel"));
        }
        if name == "opencode.db" {
            assert_eq!(record.head.archive, Archive::Archived)
        }
        assert!(matches!(
            disk.read(f, Some((*checkpoint, *record))).unwrap(),
            ReadOutcome::Unchanged
        ));
        let wrong = open(tmp.path(), p, "/other", body);
        assert!(matches!(
            wrong.read(f, None).unwrap(),
            ReadOutcome::Excluded
        ));
    }
    assert_eq!(before, blake3::hash(&fs::read(&file).unwrap()));
    if sql {
        fs::write(file.with_file_name(format!("{name}-wal")), b"live").unwrap();
        let inventory = open(tmp.path(), p, "@folder", true).enumerate().unwrap();
        assert!(inventory.incomplete && inventory.files.is_empty());
    }
}

#[test]
fn supplementary_transcripts() {
    let pi = r#"{"type":"session","id":"s","cwd":"/project"}
{"type":"message","message":{"role":"user","content":[{"type":"text","text":"Parcel"},{"type":"thinking","text":"private"},{"type":"text","thought":true,"text":"private"}]}}"#;
    let project = r#"{"type":"user","sessionId":"a","cwd":"/project","message":{"role":"user","content":"Parcel"}}"#;
    for (p, n, v) in [
        (P::Pi, "pi.jsonl", pi),
        (P::Openclaw, "session1.jsonl", pi),
        (P::Omp, "omp.jsonl", pi),
        (P::Qoder, "task.jsonl", project),
        (P::Qwen, "chat.jsonl", project),
        (
            P::Codebuddy,
            "s.jsonl",
            r#"{"type":"message","role":"user","content":[{"type":"input_text","text":"Parcel"}]}"#,
        ),
        (
            P::Cursor,
            "a.jsonl",
            r#"{"role":"user","message":{"content":[{"type":"text","text":"<user_query>Parcel</user_query>"}]}}"#,
        ),
        (
            P::Kiro,
            "a.jsonl",
            r#"{"kind":"Prompt","data":{"content":[{"kind":"text","data":"Parcel"}]}}"#,
        ),
        (
            P::Gemini,
            "session-1.jsonl",
            r#"{"sessionId":"abc"}
{"$set":{"messages":[{"type":"user","content":"old"}]}}
{"$set":{"messages":[{"type":"gemini","content":"Parcel"}]}}"#,
        ),
        (
            P::Gemini,
            "session-2.json",
            r#"{"sessionId":"abc","messages":[{"type":"user","content":[{"text":"Parcel"}]}]}"#,
        ),
        (
            P::Grok,
            "updates.jsonl",
            r#"{"params":{"update":{"sessionUpdate":"user_message_chunk","content":{"type":"text","text":"Parcel"}}}}"#,
        ),
        (
            P::Kimi,
            "agents/main/wire.jsonl",
            r#"{"type":"turn.prompt","input":{"content":"Parcel"}}
{"type":"context.append_message","message":{"role":"user","content":"Parcel"}}"#,
        ),
        (
            P::Antigravity,
            ".system_generated/logs/transcript.jsonl",
            r#"{"type":"USER_INPUT","content":"<USER_REQUEST>Parcel</USER_REQUEST>other"}"#,
        ),
        (
            P::Craft,
            "session.jsonl",
            r#"{"id":"abc","workingDirectory":"/project"}
{"type":"assistant","content":"Parcel"}
{"type":"user","content":"hidden","hidden":true}"#,
        ),
        (
            P::Kilo,
            "api_conversation_history.json",
            r#"[{"role":"user","content":"Parcel"}]"#,
        ),
        (
            P::GrokBot,
            "thread.kblob",
            r#"key
{"schemaVersion":1,"value":{"entries":[{"kind":"send-message","message":{"type":"text","content":"Parcel"}}]}}"#,
        ),
        (
            P::Doubao,
            ".sessions/a/agents/main/system/trajectory.jsonl",
            r#"{"role":"assistant","content":"Parcel"}"#,
        ),
    ] {
        verify(p, n, v, false)
    }
}
#[test]
fn closed_database_formats() {
    let parts = r#"CREATE TABLE session(id,directory,time_archived);INSERT INTO session VALUES('s','/project',1);
 CREATE TABLE message(id,session_id,data);INSERT INTO message VALUES('m','s','{"role":"user"}');
 CREATE TABLE part(id,session_id,message_id,data);INSERT INTO part VALUES('p','s','m','{"type":"text","text":"Parcel"}')"#;
    for (p, n, sql) in [
        (P::Opencode, "opencode.db", parts),
        (P::Kilo, "kilo.db", parts),
        (P::Zcode, "db.sqlite", parts),
        (P::Mimo, "mimocode.db", parts),
        (
            P::Opencode,
            "opencode-next.db",
            r#"CREATE TABLE session_v2(id);INSERT INTO session_v2 VALUES('s');CREATE TABLE session_message(session_id,seq,type,data);INSERT INTO session_message VALUES('s',1,'user','{"content":"Parcel"}')"#,
        ),
        (
            P::Copilot,
            "session-store.db",
            "CREATE TABLE sessions(id,cwd);INSERT INTO sessions VALUES('s','/project');CREATE TABLE turns(session_id,turn_index,user_message,assistant_response,timestamp);INSERT INTO turns VALUES('s',1,'Parcel',NULL,1)",
        ),
        (
            P::Hermes,
            "state.db",
            "CREATE TABLE sessions(id);INSERT INTO sessions VALUES('s');CREATE TABLE messages(session_id,id,role,content,timestamp);INSERT INTO messages VALUES('s',1,'user','Parcel',1)",
        ),
        (
            P::Openclaw,
            "openclaw-agent.sqlite",
            r#"CREATE TABLE session_windows(session_id);INSERT INTO session_windows VALUES('s');CREATE TABLE transcript_events(session_id,seq,event_json);INSERT INTO transcript_events VALUES('s',1,'{"type":"message","message":{"role":"assistant","content":"Parcel"}}')"#,
        ),
        (
            P::Devin,
            "sessions.db",
            r#"CREATE TABLE sessions(id);INSERT INTO sessions VALUES('s');CREATE TABLE message_nodes(session_id,node_id,chat_message,created_at);INSERT INTO message_nodes VALUES('s','m','{"role":"user","content":"Parcel"}',1)"#,
        ),
        (
            P::Antigravity,
            "conversation_summaries.db",
            "CREATE TABLE conversation_summaries(conversation_id,title);INSERT INTO conversation_summaries VALUES('s','Parcel')",
        ),
        (
            P::Cursor,
            "state.vscdb",
            r#"CREATE TABLE cursorDiskKV(key,value);INSERT INTO cursorDiskKV VALUES('composerData:s','{"fullConversationHeadersOnly":[{"type":1,"bubbleId":"m"}]}'),('bubbleId:s:m','{"text":"Parcel"}')"#,
        ),
    ] {
        verify(p, n, sql, true)
    }
}
