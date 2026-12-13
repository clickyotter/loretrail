//! Process-level tests with isolated homes, synthetic records, and no external client.
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Command, Stdio},
};

fn cli(base: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_loretrail-cli"));
    c.arg("--data-dir").arg(base);
    c
}
fn run(base: &Path, args: &[&str]) -> Value {
    let out = cli(base).args(args).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

#[test]
fn recall_distinguishes_assets_and_sessions_without_exposing_paths() {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path();
    assert_eq!(run(base, &["recall", "403"])["items"], json!([]));
    let resp = run(base, &["recall", "上传 403", "--sessions", "--limit", "2"]);
    assert_eq!(resp["items"].as_array().unwrap().len(), 2);
    assert!(!resp.to_string().contains("D:/Demo"));
    let item = &resp["items"][0];
    let reference = item["reference"].as_str().unwrap();
    let asset = run(
        base,
        &[
            "knowledge",
            "adopt",
            reference,
            "decision",
            "确认 403 [不执行](example)",
        ],
    );
    let resp = run(base, &["recall", "403", "--sessions"]);
    assert_eq!(resp["items"][0]["asset_id"], asset["id"]);
    assert_eq!(
        resp["items"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|i| i["reference"] == reference)
            .count(),
        1
    );
    let text = cli(base)
        .args(["recall", "403", "--format", "markdown"])
        .output()
        .unwrap();
    let md = String::from_utf8(text.stdout).unwrap();
    assert!(md.contains(reference) && !md.contains("](example)"));
    let lines = cli(base)
        .args(["recall", "403", "--sessions", "--format", "jsonl"])
        .output()
        .unwrap();
    for line in lines
        .stdout
        .split(|b| *b == b'\n')
        .filter(|s| !s.is_empty())
    {
        assert!(serde_json::from_slice::<Value>(line).unwrap()["reference"].is_string());
    }
    assert_eq!(
        run(
            base,
            &["recall", "403", "--project", "阅读器", "--sessions"]
        )["items"],
        json!([])
    );
    for args in [
        vec!["--domain", "work", "recall", "403"],
        vec!["recall", "403", "--limit", "13"],
        vec!["recall", " "],
    ] {
        assert!(!cli(base).args(args).output().unwrap().status.success());
    }
}

#[test]
fn configuration_is_idempotent_conflict_safe_and_requires_no_secret() {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path().join("缓存 with spaces");
    let dir = tmp.path().join("private");
    fs::create_dir(&dir).unwrap();
    let file = dir.join("config.toml");
    let origin = "# keep me\nmodel = 'example'\n[mcp_servers.other]\ncommand='demo'\n";
    fs::write(&file, origin).unwrap();
    let codex = || {
        let mut cmd = cli(&base);
        cmd.env("CODEX_HOME", &dir).args(["connect", "codex"]);
        cmd
    };
    assert!(codex().arg("--dry-run").output().unwrap().status.success());
    assert_eq!(fs::read_to_string(&file).unwrap(), origin);
    assert!(!base.exists());
    for _ in 0..2 {
        assert!(codex().output().unwrap().status.success());
    }
    let content = fs::read_to_string(&file).unwrap();
    assert!(content.contains("# keep me") && content.contains("mcp_servers.other"));
    assert_eq!(content.matches("[mcp_servers.loretrail]").count(), 1);
    assert!(!content.contains("token") && !content.contains("ASM_MCP_GRANT"));
    assert_eq!(
        run(&base, &["status", "codex"])["access"]["authorized"],
        true
    );
    let existing = "[mcp_servers.loretrail]\ncommand='owned-by-another-tool'\n";
    fs::write(&file, existing).unwrap();
    assert!(!codex().arg("--sessions").output().unwrap().status.success());
    assert_eq!(fs::read_to_string(&file).unwrap(), existing);
    assert_eq!(
        run(&base, &["status", "codex"])["access"]["sessions"],
        false
    );
    let bad = dir.join("settings.json");
    fs::write(&bad, "{ invalid json secret_value").unwrap();
    let err = cli(&base)
        .args(["connect", "gemini", "--config"])
        .arg(&bad)
        .output()
        .unwrap();
    assert!(
        !err.status.success() && !String::from_utf8_lossy(&err.stderr).contains("secret_value")
    );
    assert_eq!(
        fs::read_to_string(&bad).unwrap(),
        "{ invalid json secret_value"
    );
    assert_eq!(
        run(&base, &["status", "gemini"])["access"]["authorized"],
        false
    );
}

#[test]
fn every_json_profile_launches_a_real_locked_or_scoped_stdio_process() {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path().join("demo data");
    assert_eq!(run(&base, &["hosts"]).as_array().unwrap().len(), 8);
    for host in [
        "claude",
        "dsh",
        "workbuddy",
        "gemini",
        "opencode",
        "vscode",
        "generic",
    ] {
        let path = tmp.path().join(format!("{host}.json"));
        let dest = path.to_str().unwrap();
        if host != "generic" {
            fs::write(&path, "{\"keep\":42}").unwrap();
        }
        let config = ["connect", host, "--config", dest];
        run(&base, &config);
        let profile: Value = serde_json::from_slice(&fs::read(path.clone()).unwrap()).unwrap();
        if host != "generic" {
            assert_eq!(profile["keep"], 42);
        }
        let row = match host {
            "opencode" => &profile["mcp"]["loretrail"],
            "vscode" | "dsh" => &profile["servers"]["loretrail"],
            "generic" => &profile,
            _ => &profile["mcpServers"]["loretrail"],
        };
        let mut cmd = if host == "opencode" {
            let whole = row["command"].as_array().unwrap();
            let mut cmd = Command::new(whole[0].as_str().unwrap());
            cmd.args(whole[1..].iter().map(|v| v.as_str().unwrap()));
            cmd
        } else {
            let mut cmd = Command::new(row["command"].as_str().unwrap());
            cmd.args(
                row["args"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_str().unwrap()),
            );
            cmd
        };
        let mut child = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .env_remove("ASM_MCP_GRANT")
            .spawn()
            .unwrap();
        let mut input = child.stdin.take().unwrap();
        let mut output = BufReader::new(child.stdout.take().unwrap());
        let mut call = |method: &str, params: Value| {
            writeln!(
                input,
                "{}",
                json!({"jsonrpc":"2.0","method":method,"id":1,"params":params})
            )
            .unwrap();
            let mut line = String::new();
            output.read_line(&mut line).unwrap();
            let result: Value = serde_json::from_str(&line).unwrap();
            if method == "initialize" {
                writeln!(
                    input,
                    "{}",
                    json!({"jsonrpc":"2.0","method":"notifications/initialized"})
                )
                .unwrap();
            }
            result
        };
        let hello = call(
            "initialize",
            json!({"clientInfo":{"name":"simulated-host","version":"1"},"protocolVersion":"2025-06-18","capabilities":{}}),
        );
        assert_eq!(hello["result"]["protocolVersion"], "2025-06-18");
        assert_eq!(
            call("tools/list", json!({}))["result"]["tools"]
                .as_array()
                .unwrap()
                .len(),
            4
        );
        let search = json!({"name":"search_sessions","arguments":{"query":"上传 403"}});
        assert_eq!(
            call("tools/call", search.clone())["result"]["isError"],
            true
        );
        run(&base, &["connect", host, "--config", dest, "--sessions"]);
        let result = call("tools/call", search.clone());
        let hits: Value =
            serde_json::from_str(result["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(hits.as_array().unwrap().len(), 3);
        assert_eq!(
            call(
                "tools/call",
                json!({"name":"search_sessions","arguments":{"query":"403","project":"阅读器"}})
            )["result"]["isError"],
            true
        );
        assert!(
            call("tools/call", json!({"name":"delete","arguments":{}}))
                .get("error")
                .is_some()
        );
        run(&base, &["disconnect", host]);
        assert_eq!(call("tools/call", search)["result"]["isError"], true);
        drop(input);
        assert!(child.wait().unwrap().success());
    }
}

#[test]
fn scan_is_explicit_and_only_uses_the_supplied_synthetic_home() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("fake");
    let base = tmp.path().join("state");
    let root = home.join(".codex/sessions");
    fs::create_dir_all(&root).unwrap();
    let file = root.join("rollout-test.jsonl");
    let sample = include_str!("../../../fixtures/providers/codex/sessions/rollout-demo-403.jsonl");
    fs::write(&file, sample).unwrap();
    let h = home.to_str().unwrap();
    for args in [
        vec!["scan", "--allow-discovery", "--home", h],
        vec!["--domain", "device", "scan", "--home", h],
    ] {
        assert!(!cli(&base).args(args).output().unwrap().status.success());
    }
    let res = run(
        &base,
        &[
            "--domain",
            "device",
            "scan",
            "--allow-discovery",
            "--home",
            h,
        ],
    );
    assert_eq!(res["discovered"], 1);
    assert_eq!(fs::read_to_string(&file).unwrap(), sample);
    let sessions = run(
        &base,
        &[
            "--domain",
            "device",
            "--project",
            "Codex",
            "sessions",
            "search",
        ],
    );
    assert_eq!(sessions[0]["coverage"], "metadata");
}
