//! Only synthetic homes. No production profile or installed client is required.
use session_app::{Config, DevicePaths, Manager};
use session_core::{Coverage, Filter, Provider, unix_now};
use std::{fs, path::Path, sync::atomic::AtomicBool};

fn put(home: &Path, name: &str, data: &str) {
    let file = home.join(name);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, data).unwrap();
}
fn sample(id: &str, cwd: &str) -> String {
    let now = unix_now();
    format!(
        r#"{{"type":"session_meta","timestamp":{now},"payload":{{"id":"{id}","cwd":"{cwd}","source":"cli"}}}}
{{"type":"response_item","timestamp":{now},"payload":{{"type":"message","role":"user","content":[{{"type":"input_text","text":"hello fixture98765"}}]}}}}
{{"type":"event_msg","timestamp":{now},"payload":{{"type":"task_complete"}}}}
"#
    )
}
#[test]
fn empty_device_new_files_multiple_cwds_and_persistent_exclusion() {
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path().canonicalize().unwrap();
    let home = base.join("fake");
    let paths = DevicePaths::under(home.clone());
    let cfg = Config::new("device", Some(base.join("data"))).unwrap();
    let stop = AtomicBool::new(false);
    let mut m = Manager::open(cfg.clone()).unwrap();
    assert!(m.discovery_enabled().unwrap());
    assert_eq!(m.scan_device(&paths, &stop).unwrap().seen, 0);
    let first = sample("one", "/first");
    put(&home, ".codex/sessions/rollout-one.jsonl", &first);
    put(
        &home,
        ".codex/rollout-never.jsonl",
        &sample("outside", "/first"),
    );
    put(
        &home,
        ".codex/memories/rollout-secret.jsonl",
        &sample("hidden", "/first"),
    );
    put(
        &home,
        "unrelated/rollout-never.jsonl",
        &sample("outside2", "/first"),
    );
    let r = m.scan_device(&paths, &stop).unwrap();
    assert_eq!((r.seen, r.parsed, r.discovered), (1, 1, 1));
    let hit = m.search(&Filter::default()).unwrap().pop().unwrap();
    assert_eq!(hit.card.head.coverage, Coverage::Metadata);
    let mut detail = m.detail(&hit.card.id()).unwrap();
    assert!(detail.messages.is_empty() && detail.can_read_once);
    assert!(m.read_source(&hit.card.id()).is_err());
    m.load_once(&mut detail).unwrap();
    assert!(detail.ephemeral && !detail.messages.is_empty());
    assert!(detail.preview_only && detail.candidates.is_empty());
    let anchor = detail.messages[0].reference(&hit.card.id());
    assert!(m.live_evidence(&hit.card.id(), &anchor).is_err());
    m.load_once(&mut detail).unwrap();
    let query = Filter {
        query: "fixture98765".into(),
        ..Default::default()
    };
    assert!(m.search(&query).unwrap().is_empty());
    put(
        &home,
        ".codex/archived_sessions/rollout-two.jsonl",
        &sample("two", "/second"),
    );
    let r = m.scan_device(&paths, &stop).unwrap();
    assert_eq!((r.parsed, r.skipped, r.seen), (1, 1, 2));
    let id = m.registrations().unwrap()[0].source.id.clone();
    m.allow_device_content(&id).unwrap();
    assert_eq!(m.scan_device(&paths, &stop).unwrap().parsed, 2);
    assert_eq!(m.search(&query).unwrap().len(), 2);
    m.set_discovery(false).unwrap();
    m.revoke(&id).unwrap();
    drop(m);
    let mut m = Manager::open(cfg).unwrap();
    assert!(!m.discovery_enabled().unwrap());
    m.set_discovery(true).unwrap();
    assert_eq!(m.scan_device(&paths, &stop).unwrap().sources, 0);
    assert!(m.search(&query).unwrap().is_empty());
    m.restore_discovery().unwrap();
    assert_eq!(m.scan_device(&paths, &stop).unwrap().parsed, 2);
    assert!(!m.registrations().unwrap()[0].source.content);
    assert_eq!(
        fs::read_to_string(home.join(".codex/sessions/rollout-one.jsonl")).unwrap(),
        first
    );
}

#[test]
fn channel_counts_new_client_corruption_and_isolation() {
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path().canonicalize().unwrap();
    let home = base.join("profiles");
    let paths = DevicePaths::under(home.clone());
    let stop = AtomicBool::new(false);
    let config = |s: &str| Config::new(s, Some(base.join("db"))).unwrap();
    let mut m = Manager::open(config("device")).unwrap();
    put(
        &home,
        ".codex/sessions/rollout-ok.jsonl",
        &sample("abc", "/a"),
    );
    put(&home, ".codex/sessions/rollout-broken.jsonl", "bad\n");
    put(
        &home,
        ".claude/projects/a/chat.jsonl",
        include_str!("../../../fixtures/providers/claude/chat.jsonl"),
    );
    put(
        &home,
        ".dsh/sessions/sample/session.v4.jsonl",
        include_str!("../../../fixtures/providers/dsh/queue/session.v4.jsonl"),
    );
    assert_eq!(m.scan_device(&paths, &stop).unwrap().discovered, 3);
    put(
        &home,
        ".workbuddy/projects/b/weekly.jsonl",
        include_str!("../../../fixtures/providers/workbuddy/weekly.jsonl"),
    );
    let r = m.scan_device(&paths, &stop).unwrap();
    assert_eq!((r.discovered, r.sources), (1, 4));
    let counts = m.counts().unwrap();
    assert_eq!(counts.len(), 4);
    for agent in Provider::DEMO {
        assert!(
            counts
                .iter()
                .any(|c| c.project == agent.label() && c.visible == 1)
        );
        let hits = m
            .search(&Filter {
                provider: Some(agent),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(hits.len(), 1);
        assert!(hits[0].card.assessment.protected);
    }
    assert!(
        m.search(&Filter {
            only_suggestions: true,
            ..Default::default()
        })
        .unwrap()
        .is_empty()
    );
    let mut manual = Manager::open(config("personal")).unwrap();
    assert!(manual.scan_device(&paths, &stop).is_err());
    assert!(manual.registrations().unwrap().is_empty());
    let mut demo = Manager::open(config("demo")).unwrap();
    assert!(demo.scan_device(&paths, &stop).is_err());
    assert_eq!(demo.search(&Filter::default()).unwrap().len(), 14);
    assert!(
        m.scan_device(&paths, &AtomicBool::new(true))
            .unwrap()
            .cancelled
    );
}
