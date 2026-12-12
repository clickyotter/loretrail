use session_core::*;
use session_store::*;
use std::collections::HashSet;
use tempfile::tempdir;

fn sample() -> (Source, Record) {
    let source = Source {
        id: "s".into(),
        provider: Provider::Claude,
        profile: "main".into(),
        host: "lab".into(),
        project: "示范项目".into(),
        root: Default::default(),
        cwd: "D:/sample".into(),
        content: true,
    };
    let m = Message {
        number: 1,
        native_id: Some("n1".into()),
        role: Role::User,
        kind: "user".into(),
        text: "排查测试失败，上传文件返回 403".into(),
        timestamp: unix_now(),
        failed: false,
        clipped: false,
        digest: "123".into(),
    };
    let head = Head {
        key: source.key("a"),
        project: source.project.clone(),
        title: "权限检查".into(),
        native_kind: "session".into(),
        updated: m.timestamp,
        archive: Archive::Unknown,
        activity: Activity::Unknown,
        coverage: Coverage::Fresh,
        relation: None,
        issues: 0,
        message_count: 1,
        revision: fingerprint(&["test"]),
        duplicate_digest: None,
    };
    (
        source,
        Record {
            head,
            messages: vec![m],
        },
    )
}

fn put(db: &mut Store, source: &Source, record: &Record, slot: &str) {
    db.register(source).unwrap();
    let generation = db.begin_scan(&source.id).unwrap();
    db.observe(Observation {
        source,
        generation,
        slot,
        path: "a.jsonl",
        stamp: "1",
        checkpoint: None,
        record,
    })
    .unwrap();
    db.finish_scan(
        &source.id,
        generation,
        &HashSet::from([slot.to_owned()]),
        "ready",
    )
    .unwrap();
}

#[test]
fn index_rebuild_search_revoke() {
    let tmp = tempdir().unwrap();
    let path = tmp.path().join("index.sqlite3");
    let mut db = Store::open(&path, "personal").unwrap();
    let (src, r) = sample();
    put(&mut db, &src, &r, "x");
    put(&mut db, &src, &r, "x");
    assert_eq!(db.counts().unwrap()[0].visible, 1);
    for q in ["上传文件", "上", "失败 403", "403", "文件", "权限"] {
        let hits = db
            .search(&Filter {
                query: q.into(),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(hits.len(), 1, "query {q}");
        if q != "权限" {
            let evidence = db.evidence(hits[0].evidence.as_ref().unwrap()).unwrap();
            assert_eq!(evidence.message.number, 1);
        }
    }
    assert!(
        db.search(&Filter {
            query: "\" OR *".into(),
            ..Default::default()
        })
        .unwrap()
        .is_empty()
    );
    let scan = db.begin_scan("s").unwrap();
    assert_eq!(
        db.finish_scan("s", scan, &HashSet::new(), "offline")
            .unwrap(),
        1
    );
    assert_eq!(
        db.card(&r.head.key.id()).unwrap().head.coverage,
        Coverage::Stale
    );
    db.verify().unwrap();
    assert_eq!(db.revoke("s").unwrap(), 1);
    db.verify().unwrap();
    assert!(db.search(&Filter::default()).unwrap().is_empty());
    assert!(Store::open(&path, "other").is_err());
}

#[test]
fn later_scan_wins_and_old_epoch_is_invalid() {
    let tmp = tempdir().unwrap();
    let path = tmp.path().join("index.sqlite3");
    let mut a = Store::open(&path, "personal").unwrap();
    let mut b = Store::open(&path, "personal").unwrap();
    let (src, r) = sample();
    a.register(&src).unwrap();
    let generation = a.begin_scan("s").unwrap();
    put(&mut b, &src, &r, "x");
    assert!(
        a.finish_scan("s", generation, &HashSet::new(), "offline")
            .is_err()
    );
    let epoch = a.epoch().unwrap();
    let token = a
        .authorize_preview("keep", "digest", epoch, unix_now() + 90)
        .unwrap();
    let change = ReviewChange {
        id: r.head.key.id(),
        revision: r.head.revision.clone(),
        project: src.project.clone(),
        old_version: 0,
        state: ReviewState::Keep,
        tags: vec!["测试".into()],
        class: Some(SessionClass::Work),
    };
    let changes = std::slice::from_ref(&change);
    put(&mut b, &src, &r, "x");
    assert!(
        a.commit_review("keep", "digest", epoch, &token, changes)
            .is_err()
    );
    let epoch = a.epoch().unwrap();
    let token = a
        .authorize_preview("keep", "digest", epoch, unix_now() + 90)
        .unwrap();
    a.commit_review("keep", "digest", epoch, &token, changes)
        .unwrap();
    assert!(
        a.commit_review("keep", "digest", epoch, &token, changes)
            .is_err()
    );
    assert_eq!(b.card(&change.id).unwrap().review, ReviewState::Keep);
    assert_eq!(
        b.search(&Filter {
            tag: Some("测试".into()),
            ..Default::default()
        })
        .unwrap()
        .len(),
        1
    );
}

#[test]
fn old_owned_schema_upgrades_only_in_the_matching_partition() {
    let tmp = tempdir().unwrap();
    let path = tmp.path().join("v1.sqlite");
    let original = rusqlite::Connection::open(&path).unwrap();
    original
        .execute_batch(include_str!("../migrations/001_initial.sql"))
        .unwrap();
    original.execute_batch("INSERT INTO settings VALUES('domain','lab'),('host','old-host');
        INSERT INTO reviews VALUES ('id','project','keep',NULL,'[]','rev',1);
        INSERT INTO approvals(token_hash,expires,action,digest) VALUES ('one',99,'archive','test');").unwrap();
    drop(original);
    assert!(Store::reader(&path, "lab").is_err());
    assert!(Store::open(&path, "other").is_err());
    let check = rusqlite::Connection::open(&path).unwrap();
    assert_eq!(
        check
            .query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        1
    );
    drop(check);
    let store = Store::open(&path, "lab").unwrap();
    assert_eq!(store.host().unwrap(), "old-host");
    store.verify().unwrap();
    drop(store);
    Store::reader(&path, "lab").unwrap();
    let check = rusqlite::Connection::open(&path).unwrap();
    assert_eq!(
        check
            .query_row("SELECT state FROM reviews", [], |r| r.get::<_, String>(0))
            .unwrap(),
        "keep"
    );
    assert_eq!(
        check
            .query_row("SELECT count(*) FROM approvals", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        0
    );
}

#[test]
fn refuses_non_application_database() {
    let tmp = tempdir().unwrap();
    let path = tmp.path().join("unknown");
    let other = rusqlite::Connection::open(&path).unwrap();
    other
        .execute("CREATE TABLE unrelated(value TEXT)", [])
        .unwrap();
    drop(other);
    assert!(Store::open(&path, "lab").is_err());
}
