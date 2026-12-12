//! No accounts or actual conversation histories. The transport tests bind only to loopback.
use super::*;
use serde_json::Value;
use std::{
    io::{BufRead, BufReader, Read},
    net::TcpListener,
    thread,
    time::Duration,
};
use wire::Protocol;

fn server(status: &str, body: Value, delay: u64) -> (String, thread::JoinHandle<(String, Value)>) {
    let socket = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = format!("http://{}", socket.local_addr().unwrap());
    let status = status.to_string();
    let handle = thread::spawn(move || {
        let (mut stream, _) = socket.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(4)))
            .unwrap();
        let mut reader = BufReader::new(&stream);
        let mut headers = String::new();
        let mut len = 0;
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
                break;
            }
            if let Some(size) = line.to_lowercase().strip_prefix("content-length: ") {
                len = size.trim().parse().unwrap()
            }
            headers += &line.to_lowercase();
        }
        assert!(len < 100000);
        let mut data = vec![0; len];
        reader.read_exact(&mut data).unwrap();
        let value = serde_json::from_slice(&data).unwrap();
        if delay > 0 {
            thread::sleep(Duration::from_millis(delay))
        }
        let json = body.to_string();
        let _ = write!(
            stream,
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{json}",
            json.len()
        );
        (headers, value)
    });
    (addr, handle)
}
#[test]
fn six_text_transports_preserve_prompts_and_scope_credentials() {
    let prompt = "line \"一\"\n$prompt \\";
    let key = "fixture-secret";
    for (proto, path, header, ptr, result) in [
        (
            Protocol::Chat,
            "/v1/chat/completions",
            "authorization: bearer ",
            "/messages/0/content",
            json!({"choices":[{"message":{"content":"OK"}}]}),
        ),
        (
            Protocol::Responses,
            "/v1/responses",
            "authorization: bearer ",
            "/input",
            json!({"output":[{"type":"reasoning"},{"type":"message","content":[{"type":"output_text","text":"OK"}]}]}),
        ),
        (
            Protocol::Anthropic,
            "/v1/messages",
            "x-api-key: ",
            "/messages/0/content",
            json!({"content":[{"type":"thinking","text":"skip"},{"type":"text","text":"OK"}]}),
        ),
        (
            Protocol::Gemini,
            "/v1beta/models/test:generatecontent",
            "x-goog-api-key: ",
            "/contents/0/parts/0/text",
            json!({"candidates":[{"content":{"parts":[{"thought":true,"text":"skip"},{"text":"OK"}]}}]}),
        ),
        (
            Protocol::Ollama,
            "/api/chat",
            "",
            "/messages/0/content",
            json!({"message":{"content":"OK"}}),
        ),
        (
            Protocol::Custom,
            "/v2",
            "api-key: ",
            "/data/0",
            json!({"result":[{"text":"OK"}]}),
        ),
    ] {
        let (address, task) = server("200 OK", result, 0);
        let mut p = Profile::preset(proto);
        p.address = address
            + match proto {
                Protocol::Gemini => "/v1beta",
                Protocol::Custom => "/v2",
                _ => "",
            };
        p.model = "test".into();
        if proto == Protocol::Custom {
            p.template = r#"{"data":["$prompt"],"model":"$model"}"#.into();
            p.pointer = "/result/0/text".into();
            p.auth = "api-key".into();
        }
        assert_eq!(
            p.run(if header.is_empty() { "" } else { key }, prompt)
                .unwrap(),
            "OK"
        );
        let (headers, v) = task.join().unwrap();
        assert!(headers.starts_with(&format!("post {path} http/1.1")));
        if header.is_empty() {
            assert!(!headers.contains("authorization:"))
        } else {
            assert!(headers.contains(&format!("{header}{key}\r\n")))
        }
        if proto == Protocol::Anthropic {
            assert!(headers.contains("anthropic-version: 2023-06-01"));
        }
        if proto == Protocol::Responses {
            assert_eq!(v["store"], false);
        }
        assert_eq!(v.pointer(ptr).unwrap(), prompt);
        assert!(!v.to_string().contains(key));
    }
}
#[test]
fn invalid_urls_templates_and_cross_endpoint_credentials() {
    let p = Profile::preset(Protocol::Chat);
    let mut other = p.clone();
    for address in [
        "http://192.168.0.2",
        "http://localhost.example",
        "https://user:pw@example.com",
        "file:///etc/hosts",
        "https://example.com?key=x",
        "https://example.com/path#id",
    ] {
        other.address = address.into();
        assert!(other.url().is_err());
    }
    other.address = "https://gateway.example/openai/v1/chat/completions".into();
    assert_eq!(other.url().unwrap().as_str(), other.address);
    assert_ne!(
        credential_id(Path::new("p"), &p).unwrap(),
        credential_id(Path::new("p"), &other).unwrap()
    );
    assert_ne!(
        credential_id(Path::new("a"), &p).unwrap(),
        credential_id(Path::new("b"), &p).unwrap()
    );
    let mut custom = Profile::preset(Protocol::Custom);
    custom.template = r#"{"text":"$prompt","also":"$prompt"}"#.into();
    assert!(custom.url().is_err());
    custom.template = r#"{"text":"no input"}"#.into();
    assert!(custom.url().is_err());
}
#[test]
fn handles_timeout_unauthorized_redirects_and_key_echo_without_leaks() {
    for (status, delay) in [
        ("401 Unauthorized", 0),
        ("429 Limit", 0),
        ("302 Found\r\nLocation: http://127.0.0.1:2", 0),
        ("200 OK", 0),
        ("200 OK", 350),
    ] {
        let (url, task) = server(
            status,
            json!({"choices":[{"message":{"content":"private-value"}}]}),
            delay,
        );
        let mut p = Profile::preset(Protocol::Chat);
        p.address = url;
        let result = p.run_timeout(
            "private-value",
            "ping",
            Duration::from_millis(if delay > 0 { 120 } else { 3000 }),
        );
        let err = result.unwrap_err().to_string();
        assert!(!err.contains("private-value"));
        if status.starts_with("302") {
            assert!(err.contains("重定向"))
        }
        if delay > 0 {
            assert!(err.contains("超时"))
        }
        task.join().unwrap();
    }
}
fn example() -> (tempfile::TempDir, Config, Vec<Sample>) {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = Config::new("demo", Some(tmp.path().canonicalize().unwrap())).unwrap();
    let app = Manager::open(cfg.clone()).unwrap();
    let id = app
        .search(&session_core::Filter::default())
        .unwrap()
        .into_iter()
        .find(|h| h.card.head.title.contains("修复上传"))
        .unwrap()
        .card
        .id();
    drop(app);
    let samples = prepare(cfg.clone(), vec![id], &AtomicBool::new(false)).unwrap();
    (tmp, cfg, samples)
}
#[test]
fn verify_quote_then_persist_only_after_human_review() {
    let (_temp, cfg, samples) = example();
    let mut app = Manager::open(cfg).unwrap();
    let id = samples[0].card.id();
    let original = app.card(&id).unwrap();
    let index = samples[0].lines.iter().position(|l| l.n == 5).unwrap();
    let answer = json!({"results":[{"session":1,"summary":"修复上传","advice":"archive","reason":"模拟错误建议","knowledge":[{"evidence":index+1,"kind":"decision","body":"提前刷新临时凭证"}]}]});
    let reports = parse(&answer.to_string(), &samples).unwrap();
    assert!(!may_archive(&original));
    assert_eq!(
        app.card(&id).unwrap().knowledge_count,
        original.knowledge_count
    );
    let item = &reports[0].knowledge[0];
    let line = &samples[0].lines[item.evidence - 1];
    let asset = app
        .adopt_for(&id, &line.reference, item.kind, &item.body)
        .unwrap();
    assert_eq!(asset.message_number, 5);
    assert_eq!(asset.reference, line.reference);
    assert_eq!(app.evidence(&asset.reference).unwrap().message.number, 5);
    assert!(!may_archive(&app.card(&id).unwrap()));
}
#[test]
fn rejects_forged_citations_unsupported_actions_and_missing_sessions() {
    let (_temp, _cfg, samples) = example();
    for (sid, evidence, action) in [
        (2, 1, "keep"),
        (1, 0, "review"),
        (1, 9999, "keep"),
        (1, 1, "delete"),
    ] {
        let answer = json!({"results":[{"session":sid,"summary":"a","reason":"b","advice":action,"knowledge":[{"evidence":evidence,"kind":"task","body":"c"}]}]});
        assert!(parse(&answer.to_string(), &samples).is_err());
    }
    assert!(parse(r#"{"results":[]}"#, &samples).is_err());
}
#[test]
fn preview_omits_secrets_tools_paths_and_identifiers() {
    let (_temp, cfg, samples) = example();
    let s = &samples[0];
    let app = Manager::open(cfg).unwrap();
    let mut record = app.read_source(&s.card.id()).unwrap();
    record.messages[0].text = "password=private-value".into();
    record.messages[1].role = Role::Tool;
    record.messages[1].text = "tool-private".into();
    record.messages[2].text = "hi sample@example.org".into();
    let mut scoped = sample(s.card.clone(), record).unwrap();
    scoped.card.head.title = "hidden title".into();
    let payload = prompt(&[scoped], false);
    for secret in [
        "private-value",
        "tool-private",
        "sample@example.org",
        "hidden title",
        &s.card.id(),
        &s.lines[0].reference,
    ] {
        assert!(!payload.contains(secret))
    }
    assert!(payload.contains("[已脱敏]"));
}
#[test]
fn batch_exclusions_change_prompt_and_rebase_evidence() {
    let (_temp, cfg, mut samples) = example();
    let original = samples[0].lines.remove(0);
    let retained = samples[0].lines[0].reference.clone();
    let payload = prompt(&samples, true);
    assert!(!payload.contains(&original.text));
    let reply = json!({"results":[{"session":1,"summary":"复查","advice":"keep","reason":"未完成","knowledge":[{"evidence":1,"kind":"task","body":"复测"}]}]});
    let result = parse(&reply.to_string(), &samples).unwrap();
    let line = &samples[0].lines[result[0].knowledge[0].evidence - 1];
    assert_eq!(retained, line.reference);
    let app = Manager::open(cfg).unwrap();
    recheck(&app, &samples).unwrap();
    samples[0].card.review_version += 1;
    assert!(recheck(&app, &samples).is_err());
}

#[test]
fn local_archive_gate_protects_notes_relations_and_kept_sessions() {
    let (_temp, _cfg, samples) = example();
    let mut card = samples[0].card.clone();
    card.assessment.protected = false;
    card.assessment.suggested = "可本地整理".into();
    card.children = 0;
    card.head.relation = None;
    assert!(may_archive(&card));
    card.knowledge_count = 1;
    assert!(!may_archive(&card));
    card.knowledge_count = 0;
    card.children = 1;
    assert!(!may_archive(&card));
    card.children = 0;
    card.review = ReviewState::Keep;
    assert!(!may_archive(&card));
    card.review = ReviewState::Pending;
    card.assessment.protected = true;
    assert!(!may_archive(&card));
}
#[test]
fn welcome_is_once_and_saved_settings_never_contain_key() {
    let root = tempfile::tempdir().unwrap();
    let cfg = Config::new("device", Some(root.path().canonicalize().unwrap())).unwrap();
    drop(Manager::open(cfg.clone()).unwrap());
    let mut s = Settings::new(&cfg);
    assert!(s.onboarding);
    s.dismiss();
    assert!(!Settings::new(&cfg).onboarding);
    s.select(
        Backend::Api(Profile::preset(Protocol::Chat)),
        Secret::new("fake-private-key".into()),
    )
    .unwrap();
    let file = s.dir.join("model-v1.json");
    assert!(
        !fs::read_to_string(&file)
            .unwrap()
            .contains("fake-private-key")
    );
    let mut fresh = Settings::new(&cfg);
    assert!(fresh.active.is_some() && fresh.key.is_empty());
    fresh.disable().unwrap();
    assert!(!file.exists());
}
