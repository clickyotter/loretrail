# Reader compatibility · 读取兼容性

[English](../README.md) · [简体中文](../README.zh-CN.md) · [日本語](../README.ja.md)

**0.3.0 · 26 families, tested with synthetic records.** A row describes data that LoreTrail can import. It does not certify every release, reproduce a client's complete conversation view, or grant permission to change a history. Use `sessionctl probe` for the machine-readable list. The built-in demo covers the first four families.

**Desktop discovery.** The desktop starts in `device` and looks in [known client locations](../crates/session-app/src/discovery.rs), including `~/.codex/{sessions,archived_sessions}`, `~/.claude/projects`, `~/.dsh/sessions` and `~/.workbuddy/projects`. It checks for changes every 45 seconds while idle. Click **扫描本机** to scan on demand. Some formats require a separate export or an offline database without pending writes. A listed reader does not imply every installation can be discovered. Local parsing is required even for metadata. Automatic registrations never grant native actions.

双击桌面版默认检查当前账号的已知历史目录，按渠道合并不同项目。点击「数据来源」暂停自动发现，或按目录单独开启正文检索。在混用公司与个人项目的机器上，可直接以 `--domain personal` 启动手动分区。要只看示例，请使用 `--domain demo`。

| Client | CLI ID | Local input | Coverage and limits |
| --- | --- | --- | --- |
| Codex | `codex` | `rollout-*.jsonl`, Zstd | Folder archive hints, spawn/fork links. Native actions have extra checks below. |
| Claude Code | `claude` | Project JSONL, subagents | Recognized user/assistant blocks, sidechains and subagent paths. |
| DSH | `dsh` | `session[.v1–v4].jsonl`, Zstd | Highest generation per directory. Workspace archive status is unknown. |
| WorkBuddy | `workbuddy` | Desktop message JSONL | Local messages only. No managed tasks or enterprise account connection. |
| Qoder | `qoder` | Project / task JSONL | Visible text. No active-leaf reconstruction. |
| Copilot CLI | `copilot` | `session-store.db` | Sessions and ordered turns. |
| Cursor | `cursor` | Transcript JSONL, `state.vscdb` | User query text or ordered composer bubbles. No synced history. |
| OpenCode | `opencode` | `opencode.db`, `opencode-next.db` | v1 message parts or v2 session messages, visible archive timestamps. |
| Kiro | `kiro` | CLI JSONL | Prompt and assistant events. No sidecar metadata. |
| Gemini CLI | `gemini` | `session-*.json[l]` | Last messages snapshot wins. |
| Pi | `pi` | Session / message JSONL | Text blocks, no branching UI. |
| Oh My Pi | `omp` | Pi-style JSONL | Session headers and visible message text. |
| Grok Build | `grok` | `updates.jsonl` | ACP message chunks. No remote session discovery. |
| Kimi Code | `kimi` | `wire.jsonl` | Selected turn, context and agent message events. |
| Antigravity | `antigravity` | `transcript.jsonl`, `conversation_summaries.db` | Planner/user text. The summaries database supplies metadata only. |
| Hermes Agent | `hermes` | `state.db` | Session and message rows. |
| OpenClaw | `openclaw` | JSONL, `openclaw-agent.sqlite` | Pi messages or transcript events. No gateway access. |
| CodeBuddy | `codebuddy` | Project JSONL | Visible input/output blocks. No attachment store. |
| ZCode | `zcode` | `db.sqlite` | Session, message and text part rows. |
| Craft Agents | `craft` | `session.jsonl` | Header and visible user/assistant events. |
| Devin | `devin` | `sessions.db` | Text nodes in creation order. No branch selection. |
| Kilo Code | `kilo` | `kilo.db`, `api_conversation_history.json` | Session tables or legacy conversation array. |
| Grok Bot | `grok-bot` | `.blob`, `.kblob` | Local JSON replicas with message entries. No encrypted blobs. |
| MiMo Code | `mimo` | `mimocode.db` | Session text parts. No per-agent split. |
| Doubao Work | `doubao` | `trajectory.jsonl` | User and assistant trajectory text. No assignment files. |
| Qwen Work | `qwen` | Project JSONL | Project text blocks. No cloud connection. |

![All 26 readers in the Windows demo · 来源选择器](readers.jpg)

## Import a project

Extract a full distribution. From its root, try the synthetic Codex files in an isolated space. On Windows use `.\sessionctl.exe`.

```sh
./sessionctl --domain lab --project parcel source add codex --root "$PWD/fixtures/providers/codex" --cwd D:/Demo/parcel --content
./sessionctl --domain lab --project parcel index refresh
./sessionctl --domain lab --project parcel search 403
```

- Choose the folder containing the files, with a separate profile for each account. `--cwd` matches the path recorded in the transcript. Readers may inspect candidate records while matching. Omit `--content` to retain only metadata.
- For the 22 additional readers, `--cwd @folder` explicitly selects the entire directory when there is no reliable working directory. Use a dedicated export for a single project. Never select an entire home folder, a mixed client store or a shared filesystem. In PowerShell quote `'@folder'`.
- Import a **closed, consistent, single-file SQLite snapshot** with its original filename. A live WAL or rollback journal causes rejection. Do not discard journal files. Snapshot limits include 256 MiB per file, 5,000 events per session and an 8 MiB cap on whole-document JSON. Files must be local and unlinked. Content can be redacted or clipped.
- The additional readers replay changed files or database rows. Message numbers denote logical events, which can differ from physical lines. A missing native ID may use a stable filename or source-relative fingerprint. Missing timestamps fall back to file modification time. Unsupported or damaged inputs can be missing or partial. Compare with the client before relying on completeness.

## Native Codex actions

The dashboard and CLI share one opt-in bridge to the [Codex app-server](https://learn.chatgpt.com/docs/app-server) over local stdio. Only Codex CLI **0.177.1** is enabled here. The other 25 readers have no native write path. `native_resume` means resuming agent execution and stays disabled. `native-unarchive` restores archive visibility.

1. **Back up the profile separately and close clients using it.** The LoreTrail knowledge backup excludes raw histories. A separate app-server cannot prove another process is idle. Use a trusted, dedicated local profile. Running Codex can update its own indexes and is subject to the client's configuration.
2. In the shell that launches LoreTrail, set `LORETRAIL_CODEX_BIN` to the absolute path of the trusted native `codex.exe` or `codex` executable, and `LORETRAIL_CODEX_HOME` to the exact authorized profile root containing `sessions` and `archived_sessions`. GUI launches must inherit both variables. Scripts and wrappers are unsupported.
3. In a non-demo space register that root as `codex` with the default local host and `default` profile, exact project working directory and content consent. Refresh, then choose **更多** (more) or `review`. The target must be a complete, unchanged, uncompressed UUID rollout with a finished turn, no recent activity in the last minute, no lock, parent, child or fork, and a current content index. The bridge checks both live and archived descendant lists. Unknown results block the action.
4. Preview **one** action. Review the ID and warnings. For example, substitute your actual space, project and session ID in these commands. The second command modifies Codex history.

```sh
./sessionctl --domain lab --project parcel review native-archive <id>
./sessionctl --domain lab --project parcel review native-archive <id> --confirm <confirmation>
```

To reverse an archive use `native-unarchive` with its own preview. **Permanent deletion is irreversible.** Only an already natively archived session without retention signals is eligible. Preview `native-delete` first. Confirmation requires its own token and `--value "DELETE 1234abcd"`, replacing the sample with the first eight characters of the LoreTrail ID. Each approval expires after 180 seconds. A consumed token cannot be replayed. Failure after dispatch is recorded as uncertain. Check the client and refresh before taking further action. No automatic retries.

## 原生操作要点

本地归档仅改变知迹大盘。要在 Codex 中实际归档、取消归档或删除，请先单独备份档案，关闭其他正在使用它的客户端。专用本机档案、明确授权和单条核验缺一不可。知迹的知识备份不含原始会话。独立启动的服务无法完全排除其他进程同时写入。

在启动知迹的同一 PowerShell 窗口设置下面两个变量。替换为自己确认可信的 Codex CLI 0.177.1 可执行文件和专用档案根目录。macOS 可在终端用 `export` 设置同名变量，再启动包内的 `./LoreTrail.app/Contents/MacOS/LoreTrail`。

```powershell
$env:LORETRAIL_CODEX_BIN = 'D:\Tools\codex.exe'
$env:LORETRAIL_CODEX_HOME = 'D:\DedicatedProfile'
.\LoreTrail.exe --domain lab
```

在「数据来源」登记上面同一个档案根目录，使用本机默认配置标识 `default`、准确工作目录并授权正文。刷新后打开「更多」。预览会启动 Codex 核验身份、路径、状态和归档前后的子树范围。仅允许当前正文缓存完整、已结束、最近一分钟无活动且没有父子或分支关联的未压缩会话。归档可反向操作。永久删除另需已归档、无保留理由和手输确认文字。回查不确定时请回到客户端核对，禁止盲目重试。MCP 始终没有写入口。

所有格式都用虚构数据测试。数据库仅接受已关闭且一致的单文件副本。扩展格式在没有工作目录字段时可用 `@folder`，这会授权整个专用目录。只读索引不会自动获取云端内容，格式变更、附件、分支和加密内容可能影响覆盖。详见[接入与使用](接入与使用.md)。
