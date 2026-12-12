use serde_json::{Value, json};
use session_app::*;
use session_core::*;
use std::fs;
use std::io::Write;
use tempfile::TempDir;

fn demo() -> (TempDir, Manager) {
    let tmp = tempfile::tempdir().unwrap();
    let app = Manager::open(Config::new("demo", Some(tmp.path().join("data"))).unwrap()).unwrap();
    (tmp, app)
}

fn id(app: &Manager, native: &str) -> String {
    app.search(&Filter {
        include_hidden: true,
        ..Default::default()
    })
    .unwrap()
    .into_iter()
    .find(|h| h.card.head.key.native_id == native)
    .unwrap()
    .card
    .id()
}

fn review(app: &mut Manager, ids: &[String], action: Action) {
    let p = app.preview(ids, action.clone()).unwrap();
    assert!(p.blockers.is_empty(), "{:?}", p.blockers);
    let token = p.confirmation.unwrap();
    app.confirm(ids, action.clone(), &token).unwrap();
    assert!(app.confirm(ids, action, &token).is_err());
}

fn adopt(app: &mut Manager) -> Asset {
    let detail = app.detail(&id(app, "demo-403")).unwrap();
    let decision = detail
        .candidates
        .iter()
        .find(|v| v.kind == AssetKind::Decision)
        .unwrap();
    app.adopt(&decision.reference, decision.kind, "临时凭证提前两分钟刷新")
        .unwrap()
}

#[test]
fn four_client_demo_search_and_relationships() {
    let (_tmp, mut app) = demo();
    assert_eq!(app.search(&Filter::default()).unwrap().len(), 14);
    let refresh = app.refresh(None, false).unwrap();
    assert_eq!((refresh.parsed, refresh.skipped), (0, 14));
    let hits = app
        .search(&Filter {
            query: "上传 403".into(),
            project: Some("上传服务".into()),
            ..Default::default()
        })
        .unwrap();
    let first = hits
        .iter()
        .find(|h| h.card.head.key.native_id == "demo-403")
        .unwrap();
    assert_eq!(first.card.assessment.class, SessionClass::Work);
    assert!(first.card.assessment.protected);
    let reference = first.evidence.as_ref().unwrap();
    assert_eq!(app.evidence(reference).unwrap().message.number, 3);
    let detail = app.detail(&first.card.id()).unwrap();
    assert_eq!(detail.children, vec![id(&app, "demo-child")]);
    assert_eq!(
        app.detail(&detail.children[0]).unwrap().parent,
        Some(first.card.id())
    );
    let copies = app
        .search(&Filter {
            only_duplicates: true,
            ..Default::default()
        })
        .unwrap();
    assert_eq!(copies.len(), 2);
    assert_eq!(
        copies
            .iter()
            .filter(|x| x.card.duplicate_of.is_some())
            .count(),
        1
    );
    assert_eq!(
        app.card(&id(&app, "chat")).unwrap().assessment.class,
        SessionClass::Casual
    );
    let suggestions = app
        .search(&Filter {
            only_suggestions: true,
            ..Default::default()
        })
        .unwrap();
    assert_eq!(suggestions.len(), 2);
    assert!(
        suggestions
            .iter()
            .all(|h| h.card.assessment.class == SessionClass::Casual)
    );
    assert_eq!(
        app.search(&Filter {
            archive: Some(Archive::Archived),
            ..Default::default()
        })
        .unwrap()
        .len(),
        1
    );
    assert!(
        app.search(&Filter {
            query: "403".into(),
            project: Some("日常".into()),
            ..Default::default()
        })
        .unwrap()
        .is_empty()
    );
    app.verify().unwrap();
}

#[test]
fn local_actions_only_with_previews_and_overrides() {
    let (_tmp, mut app) = demo();
    let ids = vec![id(&app, "weather"), id(&app, "chat")];
    let cancelled = app
        .preview(&ids, Action::Archive)
        .unwrap()
        .confirmation
        .unwrap();
    assert!(app.cancel(&cancelled).unwrap());
    assert!(!app.cancel(&cancelled).unwrap());
    assert!(app.confirm(&ids, Action::Archive, &cancelled).is_err());
    let p = app.preview(&ids, Action::Hide).unwrap();
    assert!(
        app.confirm(&ids, Action::Archive, p.confirmation.as_ref().unwrap())
            .is_err()
    );
    review(&mut app, &ids, Action::Hide);
    assert_eq!(app.search(&Filter::default()).unwrap().len(), 12);
    review(&mut app, &ids, Action::Restore);
    review(&mut app, &ids, Action::AddTag("回顾".into()));
    review(&mut app, &ids, Action::Class(Some(SessionClass::Mixed)));
    review(&mut app, &ids, Action::Keep);
    assert!(
        app.preview(&ids, Action::Archive)
            .unwrap()
            .confirmation
            .is_none()
    );
    let mut app = Manager::open(app.config().clone()).unwrap();
    let results = app
        .search(&Filter {
            tag: Some("回顾".into()),
            class: Some(SessionClass::Mixed),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(results.len(), 2);
    assert!(results.iter().all(|h| h.card.assessment.score >= 90));
    review(&mut app, &ids, Action::Pending);
    review(&mut app, &ids, Action::Archive);
    assert_eq!(app.card(&ids[0]).unwrap().head.archive, Archive::Unknown);
    assert_eq!(
        app.search(&Filter {
            review: Some(ReviewState::LocalArchive),
            ..Default::default()
        })
        .unwrap()
        .len(),
        2
    );
}

#[test]
fn native_mutations_and_running_or_cross_project_batches_are_blocked() {
    let (_tmp, mut app) = demo();
    for provider in Provider::DEMO {
        let sid = app
            .search(&Filter {
                provider: Some(provider),
                ..Default::default()
            })
            .unwrap()[0]
            .card
            .id();
        for action in [
            Action::NativeArchive,
            Action::NativeUnarchive,
            Action::NativeDelete,
        ] {
            let ids = std::slice::from_ref(&sid);
            let p = app.preview(ids, action.clone()).unwrap();
            assert!(!p.blockers.is_empty() && p.confirmation.is_none());
            assert!(app.confirm(ids, action, "fake").is_err());
        }
    }
    let active = id(&app, "queue");
    assert!(
        app.preview(std::slice::from_ref(&active), Action::Hide)
            .unwrap()
            .confirmation
            .is_none()
    );
    let other = id(&app, "chat");
    assert!(app.preview(&[active, other], Action::Keep).is_err());
}

#[test]
fn versioned_knowledge_export_conflict_and_offline_restore() {
    let (tmp, mut app) = demo();
    let a = adopt(&mut app);
    assert_eq!(adopt(&mut app).id, a.id);
    let md = tmp.path().join("项目.md");
    let before = app.preview_export("上传服务", &md, false).unwrap();
    assert!(!md.exists());
    assert!(!before.markdown.contains(&a.quote));
    let b = app
        .revise(&a.id, 1, "临时凭证在到期前两分钟主动刷新")
        .unwrap();
    assert_eq!(b.version, 2);
    assert_eq!(b.supersedes, Some(1));
    assert_ne!(b.content_hash, a.content_hash);
    assert_eq!(a.source_role, Some(Role::User));
    assert!(app.revise(&a.id, 1, "旧编辑").is_err());
    assert!(app.export("上传服务", &md, false, &before.digest).is_err());
    let after = app.preview_export("上传服务", &md, true).unwrap();
    assert_eq!(app.export("上传服务", &md, true, &after.digest).unwrap(), 1);
    assert!(app.export("上传服务", &md, true, &after.digest).is_err());
    assert_eq!(fs::read_to_string(&md).unwrap(), after.markdown);
    let backup = tmp.path().join("backup.asmkb");
    let pass = b"synthetic passphrase only";
    assert_eq!(app.backup(&backup, pass).unwrap(), 2);
    let bytes = fs::read(&backup).unwrap();
    assert!(!bytes.windows(a.body.len()).any(|w| w == a.body.as_bytes()));
    let dest = Config::new("demo", Some(tmp.path().join("recovered"))).unwrap();
    assert!(Manager::restore_to(dest.clone(), &backup, b"wrong test passphrase").is_err());
    assert!(!dest.file().exists());
    assert_eq!(Manager::restore_to(dest.clone(), &backup, pass).unwrap(), 2);
    let recovered = Manager::open(dest).unwrap();
    let history = recovered.versions(&a.id).unwrap();
    assert_eq!(history.len(), 2);
    assert!(history.iter().all(|v| !v.verified_source));
    assert_eq!(history[0].body, b.body);
    assert_eq!(history[1].quote, a.quote);
}

fn handshake(server: &mut mcp::Server, client: &str) -> Value {
    let init = server
        .handle(&json!({"jsonrpc":"2.0","id":1,"method":"initialize",
        "params":{"protocolVersion":"2025-11-25","clientInfo":{"name":client}}}))
        .unwrap();
    server.handle(&json!({"jsonrpc":"2.0","method":"notifications/initialized"}));
    init
}

#[test]
fn mcp_is_scoped_to_an_explicit_grant_and_revokes_live() {
    let (_tmp, mut app) = demo();
    let a = adopt(&mut app);
    let token = app
        .grant_share("上传服务", "sample-client", 5, false)
        .unwrap();
    assert!(mcp::Server::open(app.config(), "阅读器", "sample-client", &token).is_err());
    let mut server = mcp::Server::open(app.config(), "上传服务", "sample-client", &token).unwrap();
    assert!(handshake(&mut server, "wrong").get("error").is_some());
    assert_eq!(
        handshake(&mut server, "sample-client")["result"]["protocolVersion"],
        "2025-11-25"
    );
    let search = json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"search_knowledge","arguments":{"query":"刷新"}}});
    assert!(
        server
            .handle(&search)
            .unwrap()
            .to_string()
            .contains(&a.body)
    );
    let evidence = json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"get_evidence","arguments":{"asset_id":a.id}}});
    let result = server.handle(&evidence).unwrap().to_string();
    assert!(result.contains(&a.reference) && !result.contains(&a.quote));
    assert!(
        server
            .handle(
                &json!({"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"delete"}})
            )
            .unwrap()
            .get("error")
            .is_some()
    );
    app.revoke_share("上传服务", "sample-client").unwrap();
    assert_eq!(server.handle(&search).unwrap()["result"]["isError"], true);
}

fn event(id: &str, body: &str, when: i64) -> String {
    format!(
        "{}\n",
        json!({"sessionId":id,"uuid":format!("{id}-{when}"),"type":"user","cwd":"D:/synthetic",
        "timestamp":when,"message":{"content":body}})
    )
}

fn grant(root: &std::path::Path, profile: &str, content: bool) -> Grant {
    Grant {
        provider: Provider::Claude,
        profile: profile.into(),
        host: None,
        project: "试验".into(),
        root: root.into(),
        cwd: "D:/synthetic".into(),
        content,
    }
}

#[test]
fn archive_move_preserves_identity_and_conflicting_copies_are_not_authoritative() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("copies");
    let active = root.join("sessions/rollout-moving.jsonl");
    let archived = root.join("archived_sessions/rollout-moving.jsonl");
    fs::create_dir_all(active.parent().unwrap()).unwrap();
    fs::create_dir_all(archived.parent().unwrap()).unwrap();
    let body = format!(
        "{}\n{}\n",
        json!({"type":"session_meta","timestamp":unix_now(),"payload":{"cwd":"D:/synthetic","id":"moving","source":"cli"}}),
        json!({"type":"response_item","timestamp":unix_now(),"payload":{"type":"message","role":"user","id":"m1","content":[{"type":"input_text","text":"确认采用二次复核"}]}})
    );
    fs::write(&active, &body).unwrap();
    let mut app = Manager::open(Config::new("lab", Some(tmp.path().join("db"))).unwrap()).unwrap();
    app.grant(Grant {
        provider: Provider::Codex,
        ..grant(&root, "primary", true)
    })
    .unwrap();
    app.refresh(None, false).unwrap();
    let sid = id(&app, "moving");
    let d = app.detail(&sid).unwrap();
    assert_eq!(d.card.head.archive, Archive::Active);
    let reference = d.messages[0].reference(&sid);
    review(
        &mut app,
        std::slice::from_ref(&sid),
        Action::AddTag("保留线索".into()),
    );
    app.adopt(&reference, AssetKind::Decision, "二次复核")
        .unwrap();

    // Simulate the overlap during a provider move, using only the test's own files.
    fs::copy(&active, &archived).unwrap();
    app.refresh(None, false).unwrap();
    let ambiguous = app.detail(&sid).unwrap();
    assert_eq!(ambiguous.card.head.archive, Archive::Unknown);
    assert_eq!(ambiguous.card.head.coverage, Coverage::Stale);
    assert!(ambiguous.candidates.is_empty());
    assert!(app.evidence(&reference).is_err());
    assert!(
        app.preview(std::slice::from_ref(&sid), Action::Archive)
            .unwrap()
            .confirmation
            .is_none()
    );
    for (archive, count) in [
        (Archive::Unknown, 1),
        (Archive::Active, 0),
        (Archive::Archived, 0),
    ] {
        assert_eq!(
            app.search(&Filter {
                archive: Some(archive),
                ..Default::default()
            })
            .unwrap()
            .len(),
            count
        );
    }
    fs::rename(&active, tmp.path().join("detached")).unwrap();
    app.refresh(None, false).unwrap();
    let d = app.detail(&sid).unwrap();
    assert_eq!(d.card.head.archive, Archive::Archived);
    assert_eq!(d.card.knowledge_count, 1);
    assert_eq!(d.card.tags, vec!["保留线索"]);
    assert!(app.evidence(&reference).is_ok());
    assert_eq!(app.search(&Filter::default()).unwrap().len(), 1);
    assert_eq!(fs::read_to_string(archived).unwrap(), body);
}

#[test]
fn unchanged_corrupt_log_stays_partial_until_repaired() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("damaged");
    fs::create_dir(&root).unwrap();
    let valid = event("case", "短期记录", unix_now());
    let f = root.join("case.jsonl");
    fs::write(&f, format!("{valid}broken line\n")).unwrap();
    let mut app =
        Manager::open(Config::new("lab", Some(tmp.path().join("data"))).unwrap()).unwrap();
    app.grant(grant(&root, "primary", true)).unwrap();
    for skip in [0, 1] {
        let report = app.refresh(None, false).unwrap();
        assert_eq!((report.skipped, report.issues), (skip, 1));
        assert_eq!(app.registrations().unwrap()[0].status, "partial");
    }
    fs::write(f, valid).unwrap();
    assert_eq!(app.refresh(None, false).unwrap().issues, 0);
    assert_eq!(app.registrations().unwrap()[0].status, "ready");
}

#[test]
fn incremental_disk_source_preserves_original_and_handles_loss() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("fixtures");
    fs::create_dir(&root).unwrap();
    let path = root.join("case.jsonl");
    let now = unix_now();
    let initial = event("case", "实现日志检查", now - 5);
    fs::write(&path, &initial).unwrap();
    fs::write(
        root.join("other.jsonl"),
        event("other", "另一个项目", now).replace("D:/synthetic", "D:/other"),
    )
    .unwrap();
    let mtime = fs::metadata(&path).unwrap().modified().unwrap();
    let mut app =
        Manager::open(Config::new("lab", Some(tmp.path().join("data"))).unwrap()).unwrap();
    let src = app.grant(grant(&root, "first", true)).unwrap();
    let first = app.refresh(None, false).unwrap();
    assert_eq!((first.parsed, first.excluded), (1, 1));
    assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), mtime);
    assert_eq!(fs::read_to_string(&path).unwrap(), initial);
    assert_eq!(app.refresh(None, false).unwrap().skipped, 1);
    let sid = id(&app, "case");
    let reference = app.detail(&sid).unwrap().messages[0].reference(&sid);
    review(&mut app, std::slice::from_ref(&sid), Action::Reviewed);
    let add = event("case", "下一步是复测", now);
    let token = app
        .preview(std::slice::from_ref(&sid), Action::Archive)
        .unwrap()
        .confirmation
        .unwrap();
    fs::OpenOptions::new()
        .append(true)
        .open(&path)
        .unwrap()
        .write_all(add.as_bytes())
        .unwrap();
    assert!(
        app.confirm(std::slice::from_ref(&sid), Action::Archive, &token)
            .is_err()
    );
    assert_eq!(app.refresh(None, false).unwrap().appended, 1);
    assert_eq!(app.card(&sid).unwrap().review, ReviewState::Pending);
    assert!(app.evidence(&reference).is_ok());
    fs::write(&path, event("case", "另一条记录", now)).unwrap();
    assert!(app.evidence(&reference).is_err());
    assert_eq!(app.refresh(None, false).unwrap().appended, 0);
    let new = tmp.path().join("offline");
    fs::rename(&root, &new).unwrap();
    let report = app.refresh(None, false).unwrap();
    assert_eq!((report.offline, report.stale), (1, 1));
    assert_eq!(app.card(&sid).unwrap().head.coverage, Coverage::Stale);
    fs::rename(&new, &root).unwrap();
    assert_eq!(app.refresh(None, false).unwrap().parsed, 1);
    assert_eq!(app.revoke(&src.id).unwrap(), 1);
    assert!(app.card(&sid).is_err());
    assert!(path.exists());
}

#[test]
fn profile_isolation_metadata_and_expired_content() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("samples");
    fs::create_dir(&root).unwrap();
    fs::write(
        root.join("case.jsonl"),
        event("case", "旧会话正文", unix_now() - 40 * 86400),
    )
    .unwrap();
    let mut app =
        Manager::open(Config::new("lab", Some(tmp.path().join("data"))).unwrap()).unwrap();
    let a = app.grant(grant(&root, "first", true)).unwrap();
    let b = app.grant(grant(&root, "second", false)).unwrap();
    app.refresh(None, false).unwrap();
    let all = app.search(&Filter::default()).unwrap();
    assert_eq!(all.len(), 2);
    assert!(
        all.iter()
            .all(|h| h.card.head.coverage == Coverage::Metadata)
    );
    assert!(
        app.search(&Filter {
            query: "旧会话".into(),
            ..Default::default()
        })
        .unwrap()
        .is_empty()
    );
    let record = app.read_source(&a.key("case").id()).unwrap();
    assert_eq!(record.messages[0].text, "旧会话正文");
    let sid = a.key("case").id();
    let mut detail = app.detail(&sid).unwrap();
    assert!(detail.can_read_once && !detail.ephemeral && detail.messages.is_empty());
    app.load_once(&mut detail).unwrap();
    assert!(detail.ephemeral);
    let reference = detail.messages[0].reference(&sid);
    let old_asset = app
        .adopt_for(&sid, &reference, AssetKind::Fact, "历史核对说明")
        .unwrap();
    assert_eq!(
        app.evidence(&old_asset.reference).unwrap().message.text,
        "旧会话正文"
    );
    assert!(app.detail(&sid).unwrap().messages.is_empty());
    assert!(
        app.search(&Filter {
            query: "旧会话".into(),
            ..Default::default()
        })
        .unwrap()
        .is_empty()
    );
    assert!(app.read_source(&b.key("case").id()).is_err());
    let different =
        Manager::open(Config::new("other", Some(tmp.path().join("data"))).unwrap()).unwrap();
    assert!(different.search(&Filter::default()).unwrap().is_empty());
}
