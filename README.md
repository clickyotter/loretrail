<h1 align="center">LoreTrail · 知迹</h1>

<p align="center"><strong>Find the fix. Keep the decision. Reopen the exact message.</strong></p>
<p align="center"><b>English</b> &nbsp;·&nbsp; <a href="README.zh-CN.md">简体中文</a> &nbsp;·&nbsp; <a href="README.ja.md">日本語</a></p>
<p align="center">
  <a href="https://github.com/clickyotter/loretrail/releases/tag/v0.6.0"><img alt="Download v0.6.0" src="https://img.shields.io/badge/release-v0.6.0-2371AC?style=flat-square"></a>
  <a href="docs/compatibility.md"><img alt="26 readers" src="https://img.shields.io/badge/readers-26-305F99?style=flat-square"></a>
  <a href="https://github.com/clickyotter/loretrail/actions/workflows/macos.yml"><img alt="macOS packages" src="https://github.com/clickyotter/loretrail/actions/workflows/macos.yml/badge.svg?branch=release%2Fv0.6.0"></a>
  <a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-495367?style=flat-square"></a>
</p>

A week ago, one of your coding agents figured out why uploads returned `403`. Which session was it? LoreTrail searches local histories across **26 agent families**, lets you save a reviewed answer, and links it back to the message that supports it. Built with Rust, GPUI and SQLite. No model key or account needed for local search.

[Project site](https://clickyotter.github.io/loretrail/) · [Try the English demo](https://clickyotter.github.io/loretrail/?demo=en#demo) · [View the original example at record 5](fixtures/providers/codex/sessions/rollout-demo-403.jsonl#L5)

Our goal is to support every AI coding harness. The web demo uses three fictional sessions and resets on reload.

## DeepSeek Harness plugin

Install the optional [native DSH bundle](integrations/dsh/README.md) to access reviewed knowledge through a local, explicitly authorised read-only MCP server. After installation, ask the DSH Agent `/loretrail-setup help me configure LoreTrail` for guided setup; the user grants the selected project separately. Existing desktop, CLI and manual MCP configuration remain available.

## Download

| Platform | Desktop | Portable bundle with CLI |
| --- | --- | --- |
| Windows x64 | [LoreTrail.exe](https://github.com/clickyotter/loretrail/releases/download/v0.6.0/LoreTrail.exe) · [loretrail-cli.exe](https://github.com/clickyotter/loretrail/releases/download/v0.6.0/loretrail-cli.exe) | [Windows ZIP](https://github.com/clickyotter/loretrail/releases/download/v0.6.0/LoreTrail-v0.6.0-windows-x64.zip) |
| macOS 14+ · Apple Silicon | [DMG](https://github.com/clickyotter/loretrail/releases/download/v0.6.0/LoreTrail-v0.6.0-macos-arm64.dmg) | [arm64 ZIP](https://github.com/clickyotter/loretrail/releases/download/v0.6.0/LoreTrail-v0.6.0-macos-arm64.zip) |
| macOS 14+ · Intel | [DMG](https://github.com/clickyotter/loretrail/releases/download/v0.6.0/LoreTrail-v0.6.0-macos-x86_64.dmg) | [x86_64 ZIP](https://github.com/clickyotter/loretrail/releases/download/v0.6.0/LoreTrail-v0.6.0-macos-x86_64.zip) |

[Release notes](https://github.com/clickyotter/loretrail/releases/tag/v0.6.0) · [SHA-256](https://github.com/clickyotter/loretrail/releases/download/v0.6.0/SHA256SUMS.txt) · [Supported formats](docs/compatibility.md)

> Start with the ZIP for the app, CLI, fixtures and notices. Extract it first. Windows builds are unsigned. Mac builds are ad hoc signed and have no Apple notarization. Follow your device policy. The interface and CLI help are in Simplified Chinese.

### Standalone CLI · v0.6.0

[Windows x64](https://github.com/clickyotter/loretrail/releases/download/v0.6.0/LoreTrail-CLI-v0.6.0-windows-x64.zip) · [Apple Silicon](https://github.com/clickyotter/loretrail/releases/download/v0.6.0/LoreTrail-CLI-v0.6.0-macos-arm64.zip) · [Intel Mac](https://github.com/clickyotter/loretrail/releases/download/v0.6.0/LoreTrail-CLI-v0.6.0-macos-x86_64.zip)

Search across tools from your terminal. Connect Codex without copying a token. Try the synthetic demo below, then reload Codex. Omit `--sessions` to share only reviewed knowledge. Access expires within 24 hours. Run `./loretrail-cli disconnect codex` to revoke it. See the [CLI guide](docs/cli.md) for real projects, other hosts and the local account trust boundary. Existing `sessionctl` scripts still work.

```sh
./loretrail-cli recall "上传 403" --sessions --format markdown
./loretrail-cli connect codex --sessions
```

![LoreTrail on Windows showing the demo upload investigation and its evidence](docs/dashboard.jpg)

## Make it yours

**Orbit** brings the site's cyan, blue and violet light trails to the desktop. Open **主题市场** (Themes) in the sidebar to try another palette. Choose **导入本地主题** to load a local VS Code color theme, VSIX, or a supported DSH theme pack. Search by name, preview the result and choose **应用并保存** to keep it. Esc discards the preview.

[Preview six palettes](https://clickyotter.github.io/loretrail/#themes) · [Supported color formats](docs/themes.md) · [Submit a theme](https://github.com/clickyotter/loretrail/issues/new?template=theme.yml)

Only static colors are imported. Plugin commands, fonts, scripts and syntax highlighting stay outside LoreTrail.

## Find sessions on this computer

Open LoreTrail to start in **device**. The desktop checks known history folders for the current account, groups sessions by client and checks again every **45 seconds** while open. Choose **扫描本机** to scan now, or pause automatic discovery under **数据来源**. Revoked folders stay excluded. Some clients need a local export or a closed database snapshot.

The scanner parses supported records locally and keeps metadata by default. Read one session temporarily or enable text search for a directory. A directory may span projects. To avoid discovery altogether, launch with `--domain personal` for a manual space, or `--domain demo` for examples.

**清理建议** lists low-risk candidates to review before local archive. Duplicates and pending sessions older than 30 days have separate views. Age alone never triggers cleanup.

## Bring your own model

Open **AI 助手** in the desktop app. Choose a detected Codex or Claude Code CLI, or connect **OpenAI Chat Completions, OpenAI Responses, Anthropic Messages, Gemini or Ollama**. A DeepSeek preset and a custom JSON adapter cover compatible gateways. [Setup and limitations](docs/ai.md).

1. Test the connection with a fixed prompt. Keep a key in memory or opt into your operating system's credential store.
2. Open **AI 提炼** on a session, **AI 复盘来源** on a saved note or **AI 复查** for up to five selected sessions from the same project (same channel for auto-discovered sources). Text authorization is required.
3. Review the destination and remove excerpts before sending. Check each proposed decision, lesson or task against its source message before saving. A model cannot delete sessions. Local archive still requires the rule check and a separate confirmation.

The model is optional. A local CLI or gateway may send data to an external service and incur fees. No model request runs during discovery.

## Follow one fix in two minutes

Open the space switcher at bottom left and enter `demo` for **14 fictional sessions across three projects**. The CLI defaults to this space.

1. Search for **上传 403**. Choose **修复上传 403，排查临时凭证失效** from the three hits.
2. In **消息证据** (messages), select record 5 and click **采纳为知识** (save as knowledge). Edit the decision in your own words. The original excerpt stays separate.
3. In **知识库** (library), click **回到原始证据** (go to evidence). LoreTrail rechecks the message before jumping back. A changed source gets flagged.

Prefer the terminal? From the extracted folder, try the same search.

```sh
./loretrail-cli probe
./loretrail-cli sessions search "上传 403"
./loretrail-cli sessions search "上传 403" --provider codex
```

On Windows use `.\loretrail-cli.exe`. Expect three hits, then two with the Codex filter. Each result includes a session ID. Use `sessions show <id>` to inspect its message anchors.

## What you can keep

| When you need to… | What LoreTrail does |
| --- | --- |
| Reconstruct a debugging session | Search error codes, Chinese text and identifiers. Narrow by project, client, time, tag or native archive state. |
| Clear a backlog | Review the signals behind each suggestion, see duplicate groups, lock important work and preview local changes in batches. |
| Preserve a decision | Accept a fact, fix, result or open task. Keep version history and a separate source excerpt. An excerpt establishes what was said. Verify delivery independently. |
| Reuse an answer | Export Markdown to a new file, optionally in Obsidian, or grant a read-only MCP client access to reviewed knowledge in one project. |

<details>
<summary>Interactive demo</summary>

[![Project site](docs/orbit-book.webp)](https://clickyotter.github.io/loretrail/#demo)

</details>

## Architecture

![Local history flows through 26 read-only adapters into SQLite and session review. AI, saved knowledge, local actions and the Codex bridge each require a user decision.](docs/architecture-en.svg)

**Follow the cyan arrows to review a session.** All 26 adapters open their sources read-only. Search, scoring and duplicate detection run locally. The desktop sends excerpts to an AI tool only after you check the destination and approve the selection. Its drafts and cleanup suggestions return to you for review.

**Trace a decision back to its source.** LoreTrail identifies the session by client, profile, host and native ID, then checks the message position and content. Local archiving leaves that history intact. Changing Codex history requires separate authorization. The bridge checks the result after each action.

## Connect your own history

- **Choose a boundary.** For tighter isolation start with `--domain personal`, register a dedicated directory and enter the exact project working directory. Metadata is the default. For formats without a working directory, `@folder` explicitly allows the entire dedicated folder. See the [26-reader matrix](docs/compatibility.md).
- **Know what is stored.** The local database is unencrypted. Searchable text has a 30-day window and a 100 MiB budget per project. Accepted knowledge and quotes persist independently. Keep personal and company data in separate spaces. An MCP host or a synced export folder may share data externally.
- **Choose the effect.** Local archive and hide change the dashboard. [Native Codex actions](docs/compatibility.md#native-codex-actions) require explicit configuration, Codex CLI 0.177.1, a fresh preview and one target. Permanent deletion requires an archived, unprotected session and a typed confirmation. The other 25 families are read-only at the source.

## Build from source

Use Rust 1.100.1 and the locked dependencies. Windows GNU builds need GCC, `windres` and the Windows SDK shader compiler at `GPUI_FXC_PATH`. macOS needs Xcode command-line tools. For the CLI alone build `-p session-cli` instead of `--workspace`.

```sh
cargo test --locked --workspace --all-features -j 1 -- --test-threads=1
cargo build --locked --release --workspace -j 1
```

Send [issues](https://github.com/clickyotter/loretrail/issues) with fictional fixtures and the client version. Leave real transcripts, local indexes and secrets on your machine.

[User guide · 中文](docs/接入与使用.md) · [Design · 中文](docs/架构与路线图.md) · [Verification · 中文](docs/验证记录.md) · [Contributing](CONTRIBUTING.md) · [MIT](LICENSE) · [Third-party notices](THIRD_PARTY/说明.md)
