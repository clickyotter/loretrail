use serde_json::{Value, json};
use std::{
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

fn cli(base: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_sessionctl"));
    c.arg("--data-dir").arg(base);
    c
}
fn run(base: &Path, args: &[&str]) -> Value {
    let output = cli(base).args(args).output().unwrap();
    assert!(
        output.status.success(),
        "command failed {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn real_cli_commands_reopen_shared_index_and_require_previews() {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path();
    assert_eq!(
        run(base, &["probe"])["providers"].as_array().unwrap().len(),
        26
    );
    assert!(!base.join("demo").exists());
    assert_eq!(run(base, &["doctor"])["integrity"], "ok");
    assert_eq!(run(base, &["index", "refresh"])["skipped"], 14);
    let matches = run(
        base,
        &[
            "search",
            "上传 403",
            "--project",
            "上传服务",
            "--provider",
            "codex",
        ],
    );
    assert_eq!(matches.as_array().unwrap().len(), 2);
    let id = matches[1]["id"].as_str().unwrap();
    let anchor = matches[1]["reference"].as_str().unwrap();
    assert_eq!(
        run(base, &["evidence", "show", anchor])["message"]["number"],
        3
    );
    assert!(
        cli(base)
            .args(["evidence", "show", anchor, "--project", "阅读器"])
            .output()
            .unwrap()
            .stdout
            .is_empty()
    );
    let p = run(base, &["review", "archive", id]);
    let token = p["confirmation"].as_str().unwrap();
    assert_eq!(
        run(base, &["review", "archive", id, "--confirm", token])["source_files_changed"],
        0
    );
    assert!(
        !cli(base)
            .args(["review", "archive", id, "--confirm", token])
            .output()
            .unwrap()
            .status
            .success()
    );
    assert_eq!(
        run(base, &["search", "--state", "local_archive"])[0]["id"],
        id
    );
    let p = run(base, &["review", "native-delete", id]);
    assert!(p["confirmation"].is_null());
    assert!(!p["blockers"].as_array().unwrap().is_empty());
    assert!(
        !cli(base)
            .args(["--domain", "private", "search", "403"])
            .output()
            .unwrap()
            .status
            .success()
    );
}

#[test]
fn stdio_entry_points_only_return_approved_project_knowledge() {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path();
    let results = run(base, &["search", "断点续传"]);
    let reference = results[0]["reference"].as_str().unwrap();
    let asset = run(
        base,
        &[
            "knowledge",
            "adopt",
            reference,
            "decision",
            "提前刷新合成凭证",
        ],
    );
    let id = asset["id"].as_str().unwrap();
    let grant = run(
        base,
        &[
            "--project",
            "上传服务",
            "mcp",
            "grant",
            "--client",
            "test-client",
            "--allow-sharing",
        ],
    );
    let mut child = cli(base)
        .args([
            "mcp",
            "serve",
            "--project",
            "上传服务",
            "--client",
            "test-client",
        ])
        .env("ASM_MCP_GRANT", grant["token"].as_str().unwrap())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let requests = [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test-client","version":"1"}}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
        json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"search_knowledge","arguments":{"query":"提前"}}}),
        json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"get_evidence","arguments":{"asset_id":id}}}),
        json!({"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"search_knowledge","arguments":{"query":"提前","project":"阅读器"}}}),
    ];
    for request in requests {
        writeln!(input, "{request}").unwrap();
    }
    drop(input);
    let result = child.wait_with_output().unwrap();
    assert!(result.status.success());
    assert!(result.stderr.is_empty());
    let out = String::from_utf8(result.stdout).unwrap();
    let responses = out
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(responses.len(), 5);
    assert_eq!(responses[1]["result"]["tools"].as_array().unwrap().len(), 2);
    assert!(responses[2].to_string().contains("提前刷新合成凭证"));
    assert!(responses[3].to_string().contains(reference));
    assert_eq!(responses[4]["result"]["isError"], true);
    assert!(!out.contains("断点续传") && !out.contains("D:/Demo") && !out.contains("cwd"));
}
