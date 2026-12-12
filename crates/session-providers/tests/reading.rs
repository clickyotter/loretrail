use session_core::*;
use session_providers::*;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

fn source(provider: Provider, path: &Path) -> Source {
    Source {
        id: "fixture".into(),
        provider,
        profile: "test".into(),
        host: "lab".into(),
        project: "演示".into(),
        cwd: "D:/Demo/parcel".into(),
        root: path.into(),
        content: true,
    }
}

#[test]
fn embedded_sources_have_stable_identity_and_states() {
    let items = examples().unwrap();
    assert_eq!(items.len(), 14);
    for provider in Provider::DEMO {
        assert!(items.iter().any(|s| s.source.provider == provider));
        let caps = capabilities(provider);
        assert_eq!(
            caps.native_delete && caps.native_archive,
            provider == Provider::Codex
        );
        assert!(!caps.native_resume);
    }
    let find = |id: &str| {
        items
            .iter()
            .find(|x| x.record.head.key.native_id == id)
            .unwrap()
    };
    assert_eq!(find("demo-cache").record.head.archive, Archive::Archived);
    assert_eq!(find("demo-403").record.head.archive, Archive::Active);
    assert_eq!(
        find("demo-child")
            .record
            .head
            .relation
            .as_ref()
            .unwrap()
            .parent_native_id,
        "demo-403"
    );
    assert_eq!(find("queue").record.head.activity, Activity::Running);
    assert_eq!(find("queue").record.head.archive, Archive::Unknown);
    assert_eq!(find("weather").record.head.archive, Archive::Unknown);
    assert_eq!(
        find("dark").record.head.duplicate_digest,
        find("dark-copy").record.head.duplicate_digest
    );
    for item in &items {
        assert_eq!(item.record.head.coverage, Coverage::Fresh);
    }
}

#[test]
fn read_only_append_repair_and_partial_tail() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("a.jsonl");
    let first = "{\"sessionId\":\"a\",\"cwd\":\"D:/Demo/parcel\",\"type\":\"user\",\"message\":{\"content\":\"修复上传\"}}\n";
    fs::write(&path, format!("{first}{{\"type\":\"assistant\",")).unwrap();
    let p = DiskProvider::open(source(Provider::Claude, tmp.path())).unwrap();
    let mtime = fs::metadata(&path).unwrap().modified().unwrap();
    let entry = p.enumerate().unwrap().files.remove(0);
    let ReadOutcome::Parsed {
        record, checkpoint, ..
    } = p.read(&entry, None).unwrap()
    else {
        panic!()
    };
    assert_eq!(record.head.coverage, Coverage::Partial);
    assert_eq!(record.messages.len(), 1);
    assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), mtime);
    assert!(matches!(
        p.read(&entry, Some((*checkpoint.clone(), *record.clone())))
            .unwrap(),
        ReadOutcome::Unchanged
    ));
    let mut file = OpenOptions::new().append(true).open(&path).unwrap();
    writeln!(file, r#""message":{{"content":"已修复"}}}}"#).unwrap();
    drop(file);
    let new_entry = p.enumerate().unwrap().files.remove(0);
    let ReadOutcome::Parsed {
        record,
        appended,
        checkpoint,
    } = p.read(&new_entry, Some((*checkpoint, *record))).unwrap()
    else {
        panic!()
    };
    assert!(appended);
    assert_eq!(record.head.coverage, Coverage::Fresh);
    assert_eq!(record.messages.len(), 2);
    fs::write(&path, first.replace("上传", "配置")).unwrap();
    let entry = p.enumerate().unwrap().files.remove(0);
    let ReadOutcome::Parsed {
        record, appended, ..
    } = p.read(&entry, Some((*checkpoint, *record))).unwrap()
    else {
        panic!()
    };
    assert!(!appended);
    assert_eq!(record.messages[0].text, "修复配置");
}

#[test]
fn multiple_dsh_generations_and_corrupt_frames() {
    let tmp = tempfile::tempdir().unwrap();
    let p = DiskProvider::open(source(Provider::Dsh, tmp.path())).unwrap();
    fs::write(tmp.path().join("session.v1.jsonl"), b"old version\n").unwrap();
    let header=b"{\"type\":\"session\",\"id\":\"x\",\"cwd\":\"D:/Demo/parcel\",\"version\":4,\"parentSession\":\"o\"}\n";
    let mut encoded = zstd::encode_all(header.as_slice(), 1).unwrap();
    let data=b"{\"type\":\"user/message\",\"seq\":5,\"data\":{\"content\":\"seed\"}}\n{\"type\":\"session/end-seed\",\"seq\":6,\"data\":{\"inherited\":true}}\n{\"type\":\"user/message\",\"seq\":7,\"data\":{\"content\":\"child\"}}\n";
    encoded.extend(zstd::encode_all(data.as_slice(), 1).unwrap());
    let path = tmp.path().join("session.v4.jsonl.zstd");
    fs::write(&path, &encoded).unwrap();
    let inventory = p.enumerate().unwrap();
    assert_eq!(inventory.files.len(), 1);
    let ReadOutcome::Parsed { record, .. } = p.read(&inventory.files[0], None).unwrap() else {
        panic!()
    };
    assert_eq!(
        record.head.relation.as_ref().unwrap().kind,
        RelationKind::Forked
    );
    assert_eq!(record.messages.len(), 1);
    assert_eq!(record.messages[0].text, "child");
    fs::write(&path, &encoded[..encoded.len() - 4]).unwrap();
    let ReadOutcome::Parsed { record, .. } =
        p.read(&p.enumerate().unwrap().files[0], None).unwrap()
    else {
        panic!()
    };
    assert_eq!(record.head.coverage, Coverage::Partial);
}

#[test]
fn ignore_reasoning_context_and_other_projects() {
    let src = source(Provider::Workbuddy, Path::new(""));
    let sample = concat!(
        r#"{"type":"reasoning","content":"hidden","cwd":"D:/Demo/parcel"}"#,
        "\n",
        r#"{"type":"message","role":"user","content":[{"type":"input_text","text":"上传 403"}]}"#,
        "\n",
        r#"{"type":"message","role":"assistant","content":[{"type":"reasoning","text":"private"},{"type":"text","text":"api_key = demo-secret-012345"}]}"#,
        "\n",
        "bad record\n"
    );
    let v = parse_fixture(&src, "q.jsonl", sample.as_bytes())
        .unwrap()
        .unwrap();
    assert_eq!(v.messages.len(), 2);
    assert_eq!(v.head.coverage, Coverage::Partial);
    assert_eq!(v.messages[1].text, "[敏感内容已省略]");
    let other = Source {
        cwd: "D:/other".into(),
        ..src.clone()
    };
    assert!(
        parse_fixture(&other, "q.jsonl", sample.as_bytes())
            .unwrap()
            .is_none()
    );
    let metadata = Source {
        content: false,
        ..src
    };
    let r = parse_fixture(&metadata, "q.jsonl", sample.as_bytes())
        .unwrap()
        .unwrap();
    assert!(r.messages.is_empty() && !r.head.title.contains("403"));
}

#[test]
fn oversized_input_is_bounded_and_skipped() {
    let src = source(Provider::Claude, Path::new(""));
    let mut input =
        b"{\"type\":\"user\",\"cwd\":\"D:/Demo/parcel\",\"message\":{\"content\":\"hello\"}}\n"
            .to_vec();
    input.resize(1024 * 1024 + 256, b'x');
    input.push(b'\n');
    let value = parse_fixture(&src, "chat.jsonl", input.as_slice())
        .unwrap()
        .unwrap();
    assert_eq!(value.head.coverage, Coverage::Partial);
    assert_eq!(value.messages.len(), 1);
}

#[test]
fn workbuddy_skips_injected_summaries_and_does_not_trust_archived_hint() {
    let src = source(Provider::Workbuddy, Path::new(""));
    let sample = concat!(
        r#"{"type":"session-meta","sessionId":"s1","cwd":"D:/Demo/parcel","archived":false}"#,
        "\n",
        r#"{"type":"message","role":"user","providerData":{"isSummary":true},"content":"old summary"}"#,
        "\n",
        r#"{"type":"message","role":"user","providerData":{"teammateMessage":"injected"},"content":"injected note"}"#,
        "\n"
    );
    let record = parse_fixture(&src, "filename.jsonl", sample.as_bytes())
        .unwrap()
        .unwrap();
    assert_eq!(record.head.key.native_id, "s1");
    assert!(record.messages.is_empty());
    assert_eq!(record.head.coverage, Coverage::Partial);
    assert_eq!(record.head.archive, Archive::Unknown);
    let assessment = classify(&record, unix_now(), &[], false, false);
    assert_ne!(assessment.suggested, "可本地整理");
}

#[test]
fn incomplete_dsh_seed_and_unrecognized_future_versions_never_become_fresh() {
    let src = source(Provider::Dsh, Path::new(""));
    let text = concat!(
        r#"{"type":"session","version":4,"isSeeded":true,"id":"s","cwd":"D:/Demo/parcel"}"#,
        "\n",
        r#"{"type":"user/message","seq":1,"data":{"content":"seed"}}"#,
        "\n"
    );
    let record = parse_fixture(&src, "session.v4.jsonl", text.as_bytes())
        .unwrap()
        .unwrap();
    assert_eq!(record.head.coverage, Coverage::Partial);
    assert!(record.messages.is_empty());
    let future = text.replace("\"version\":4", "\"version\":99");
    let record = parse_fixture(&src, "session.v99.jsonl", future.as_bytes())
        .unwrap()
        .unwrap();
    assert_eq!(record.head.coverage, Coverage::Unsupported);
}
