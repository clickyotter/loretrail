# LoreTrail · 知迹

**Recover a coding decision and read the exact message behind it.**

[Project site](https://clickyotter.github.io/loretrail/) · [Interactive demo](https://clickyotter.github.io/loretrail/#demo) · [Build on Windows](#build-on-windows) · [简体中文](README.md) · [MIT](LICENSE)

**Our goal is to support every AI coding harness.** The preview currently reads four local log formats. Compatibility tests use synthetic fixtures. [Request another format](https://github.com/clickyotter/loretrail/issues) using a sanitized schema description.

[![LoreTrail · Trace decisions back to their source](docs/infinity.webp)](https://clickyotter.github.io/loretrail/)

You remember fixing an upload failure. Was the decision to retry, change the timeout, or refresh credentials earlier? LoreTrail searches local Codex, Claude Code, DeepSeek Harness and WorkBuddy transcripts. Save a decision in your own words and keep a reference to the original exchange.

## Try the workflow

The [browser demo](https://clickyotter.github.io/loretrail/#demo) uses three fictional conversations and never opens a local file. Search for `上传 403`, select the first session, then choose **采纳为知识** to save a note. Choose **回到原始证据** to compare it with [record 5](fixtures/providers/codex/sessions/rollout-demo-403.jsonl#L5). Reloading clears the demo.

The Windows x64 preview (`0.1.0-preview.1`) starts with 14 synthetic sessions. Its Chinese desktop UI, CLI and optional MCP tools share the same Rust application core. No model credentials are needed. Use a separate domain for real work and grant access to a narrow copy of a single project's history.

## What this preview reads

| Family | Supported input | What remains uncertain |
| --- | --- | --- |
| Codex | Rollout JSONL and Zstd, explicit child or fork links, active and archive directory hints | Official live state and remote threads |
| Claude Code | Project JSONL and identifiable subagent logs | Desktop or cloud archive state |
| DeepSeek Harness (DSH) | Session JSONL through v4 and Zstd, generation selection and inherited-history checks | Workspace lifecycle and live jobs |
| WorkBuddy | Selected local JSONL events, excluding known injected context | Managed tasks, enterprise storage and version differences |

Coverage comes from synthetic fixtures. No native mutation or resume API is enabled. A log path alone cannot establish permissions, whether a job is running, or what a client might delete.

## Your data

- Default data lives in `%LOCALAPPDATA%\LoreTrail\<domain>`. Use `--data-dir` for a separate local base. The app never auto-discovers your clients. In a new partition, grant a specific directory, profile, project, and recorded working directory. Refresh manually.
- Prefer an isolated copy of one project's logs. Candidate files under a granted root must be read to check the project. Metadata is the default. Full-text indexing requires a separate opt-in. Redaction is best effort. The local SQLite database **is not encrypted**.
- Searchable text ages out at refresh or reopen after 30 days of session inactivity. The per-project text budget is 100 MiB before database overhead. Accepted knowledge, its versions, and selected excerpts persist separately.
- Optional Markdown export writes a new file after preview. Knowledge backups are encrypted and contain every accepted version with its excerpt. They exclude source grants and raw transcripts.
- Optional stdio MCP exposes `search_knowledge` and `get_evidence` for a specific project through an expiring token. Quotes require a separate grant. A client may forward results to its model. No MCP settings are installed automatically.

The [usage guide](docs/接入与使用.md) includes four sample grants, review confirmation, backup and restore, and a scoped MCP example.

## Build on Windows

Use a Windows x64 Rust GNU toolchain, a compatible GCC and `windres` on PATH, and the Windows SDK shader compiler. Set `GPUI_FXC_PATH` to the full path of `fxc.exe` in your build shell. The preview was tested with Rust 1.100.1. The initial build downloads the dependencies in `Cargo.lock`.

```powershell
git clone https://github.com/clickyotter/loretrail.git
cd loretrail
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets --all-features -j 1 -- -D warnings
cargo test --locked --workspace --all-features -j 1 -- --test-threads=1
cargo build --release --locked --workspace -j 1
.\target\release\LoreTrail.exe --domain demo
```

Packaging with PowerShell 7.2+ is available in `tools\New-PortablePackage.ps1`. The `lifecycle-verification` feature enables simulated tests only. For CLI-only builds use `cargo build --release --locked -p session-cli -j 1`.

## License and contributions

Original work is available under the [MIT License](LICENSE). The adapted GPUI text field retains its [Apache-2.0 notice](THIRD_PARTY/说明.md). Please use **fictional data only** in reports and tests. Never attach a real transcript, local index, access token, or company project path. See [CONTRIBUTING](CONTRIBUTING.md).
