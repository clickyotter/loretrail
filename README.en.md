# LoreTrail · 知迹

[简体中文](README.md) · [Architecture (中文)](docs/架构与路线图.md) · [Test report (中文)](docs/验证记录.md) · [MIT](LICENSE)

**Find the decision. Follow it back to the message.**

LoreTrail is a local Windows desktop app for AI coding sessions. Search across supported transcripts, keep a decision or a workaround in your own words, and return to the evidence when the same problem comes up again. The name pairs *lore*, accumulated know-how, with *trail*, the path back to its source.

**Windows x64 preview · Chinese interface · Rust + GPUI · SQLite FTS5**

## Try it without connecting a client

With a portable build, extract the ZIP and open `LoreTrail.exe`. A GitHub source archive needs the [build step](#build-on-windows) below. The default `demo` partition uses 14 fictional sessions across three projects. No model, account, or client installation is needed.

1. Search for `上传 403`. Open the Codex thread beginning with `修复上传 403`.
2. In **消息证据** (messages), find record 5. Select **采纳为知识** (save to knowledge), review the decision and save it.
3. In **知识库** (library), choose **回到原始证据** (return to source). The app rechecks the source and opens the matching message. If it has changed, the saved excerpt remains separate.
4. Preview **本地归档** (archive locally). Confirmation changes the local view. The original transcript, child thread, and saved knowledge remain intact. Restore the card from the archive.

The CLI prints JSON. The following commands access only the embedded demo and its local index.

```powershell
.\sessionctl.exe probe
.\sessionctl.exe doctor
.\sessionctl.exe search '上传 403'
.\sessionctl.exe search --suggestions
.\sessionctl.exe search --duplicates
```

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
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets --all-features -j 1 -- -D warnings
cargo test --locked --workspace --all-features -j 1 -- --test-threads=1
cargo build --release --locked --workspace -j 1
.\target\release\LoreTrail.exe --domain demo
```

Packaging with PowerShell 7.2+ is available in `tools\New-PortablePackage.ps1`. The `lifecycle-verification` feature enables simulated tests only. For CLI-only builds use `cargo build --release --locked -p session-cli -j 1`.

## License and contributions

Original work is available under the [MIT License](LICENSE). The adapted GPUI text field retains its [Apache-2.0 notice](THIRD_PARTY/说明.md). Please use **fictional data only** in reports and tests. Never attach a real transcript, local index, access token, or company project path. See [CONTRIBUTING](CONTRIBUTING.md).
