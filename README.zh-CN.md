<h1 align="center">LoreTrail · 知迹</h1>

<p align="center"><strong>找回解决方案，留下决策依据，随时回到原话。</strong></p>
<p align="center"><a href="README.md">English</a> &nbsp;·&nbsp; <b>简体中文</b> &nbsp;·&nbsp; <a href="README.ja.md">日本語</a></p>
<p align="center">
  <a href="https://github.com/clickyotter/loretrail/releases/tag/v0.6.0"><img alt="Download v0.6.0" src="https://img.shields.io/badge/release-v0.6.0-2371AC?style=flat-square"></a>
  <a href="docs/compatibility.md"><img alt="26 readers" src="https://img.shields.io/badge/readers-26-305F99?style=flat-square"></a>
  <a href="https://github.com/clickyotter/loretrail/actions/workflows/macos.yml"><img alt="macOS packages" src="https://github.com/clickyotter/loretrail/actions/workflows/macos.yml/badge.svg?branch=release%2Fv0.6.0"></a>
  <a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-495367?style=flat-square"></a>
</p>

上周排查上传 `403`，到底在哪个会话里找到了原因？知迹可以在 **26 类智能体** 的本地记录里搜索，把你确认过的解决办法存入知识库，再从知识条目跳回当时的那条消息。基于 Rust、GPUI 和 SQLite，离线检索无需账号或模型密钥。

[项目主页](https://clickyotter.github.io/loretrail/) · [在线交互演示](https://clickyotter.github.io/loretrail/#demo) · [查看示例的原始记录 5](fixtures/providers/codex/sessions/rollout-demo-403.jsonl#L5)

我们的目标是支持市面上所有 AI 编程 Harness。在线演示使用三个虚构会话，刷新页面即可重置。

## DeepSeek Harness 原生插件

可选安装 [DSH 原生组合包](integrations/dsh/README.zh-CN.md)，通过本机明确授权的只读 MCP 召回已采纳知识。安装后可直接对 DSH Agent 说 `/loretrail-setup 帮我配置知迹`，由其协助配置；项目授权仍由用户单独确认。原桌面版、CLI 和手动 MCP 配置继续可用。

## 下载

| 平台 | 桌面应用 | 含命令行的便携包 |
| --- | --- | --- |
| Windows x64 | [LoreTrail.exe](https://github.com/clickyotter/loretrail/releases/download/v0.6.0/LoreTrail.exe) · [loretrail-cli.exe](https://github.com/clickyotter/loretrail/releases/download/v0.6.0/loretrail-cli.exe) | [Windows ZIP](https://github.com/clickyotter/loretrail/releases/download/v0.6.0/LoreTrail-v0.6.0-windows-x64.zip) |
| macOS 14+ · Apple Silicon | [DMG](https://github.com/clickyotter/loretrail/releases/download/v0.6.0/LoreTrail-v0.6.0-macos-arm64.dmg) | [arm64 ZIP](https://github.com/clickyotter/loretrail/releases/download/v0.6.0/LoreTrail-v0.6.0-macos-arm64.zip) |
| macOS 14+ · Intel | [DMG](https://github.com/clickyotter/loretrail/releases/download/v0.6.0/LoreTrail-v0.6.0-macos-x86_64.dmg) | [x86_64 ZIP](https://github.com/clickyotter/loretrail/releases/download/v0.6.0/LoreTrail-v0.6.0-macos-x86_64.zip) |

[版本说明](https://github.com/clickyotter/loretrail/releases/tag/v0.6.0) · [SHA-256](https://github.com/clickyotter/loretrail/releases/download/v0.6.0/SHA256SUMS.txt) · [格式对照表](docs/compatibility.md)

> 首次使用推荐 ZIP，解压后即可打开桌面应用，包内还含命令行、示例和许可声明。Windows 版未签名，Mac 版采用临时签名，未经 Apple 公证。请遵循设备安全策略。界面和命令行帮助为简体中文。

### 独立 CLI · v0.6.0

[Windows x64](https://github.com/clickyotter/loretrail/releases/download/v0.6.0/LoreTrail-CLI-v0.6.0-windows-x64.zip) · [Apple Silicon](https://github.com/clickyotter/loretrail/releases/download/v0.6.0/LoreTrail-CLI-v0.6.0-macos-arm64.zip) · [Intel Mac](https://github.com/clickyotter/loretrail/releases/download/v0.6.0/LoreTrail-CLI-v0.6.0-macos-x86_64.zip)

在终端找回上次的决定，一条命令接入 Codex，无需手动传令牌。 以下命令使用合成示例。连接后重新加载 Codex。省略 `--sessions` 时只共享已采纳的知识。授权最长 24 小时，可用 `./loretrail-cli disconnect codex` 随时撤销。接入真实项目、其他宿主及本机账号的权限说明见 [CLI 指南](docs/cli.md)。原有 `sessionctl` 脚本仍可使用。

```sh
./loretrail-cli recall "上传 403" --sessions --format markdown
./loretrail-cli connect codex --sessions
```

![知迹 Windows 实机界面，展示合成的上传故障记录及决策依据](docs/dashboard.jpg)

## 换成你熟悉的配色

默认「光轨」沿用官网的黑底和青蓝紫光线。打开左下角的**主题市场**，选山径、夜鸢，或点**导入本地主题**，选择 VS Code 配色文件、VSIX 或受支持的 DSH 主题包。按名称筛选后点选预览，点**应用并保存**保留，按 Esc 取消。

[在线试用六套配色](https://clickyotter.github.io/loretrail/#themes) · [格式与限制](docs/themes.md) · [提交主题](https://github.com/clickyotter/loretrail/issues/new?template=theme.yml)

知迹只读取静态配色，不执行插件脚本或命令，不接管编辑器语法高亮和字体。

## 找到本机的会话

双击启动，知迹会在 **device** 分区检查当前系统账号的常见历史目录，按客户端归类。运行中每 **45 秒**检查一次，也可点**扫描本机**立即更新。在「数据来源」里可暂停自动发现。撤销的目录不会自动加回。部分格式需要手动导出或关闭客户端后生成一致快照。

知迹在本地解析日志，默认只保留元数据。可**临时读取此会话**，或按目录**开启正文检索**。一个目录可能含多个项目。要跳过本机发现，用 `--domain personal` 启动手动分区，或用 `--domain demo` 只看演示。

**清理建议**列出低风险候选，核对理由和影响后才能本地归档。重复会话和超过 30 天的待审记录可单独查看。不会因为记录较旧就自动清理。

## 接入你自己的模型

首次启动可选本机 Codex CLI 或 Claude Code，也可在左下角的 **AI 助手**连接 **OpenAI Chat Completions、OpenAI Responses、Anthropic Messages、Gemini、Ollama**。另有 DeepSeek 预设和自定义 JSON 网关。详见 [接入指南](docs/ai.md)。

1. 使用固定短句测试连接。密钥默认只在本次运行中使用，可选保存到系统凭据库。
2. 在已授权正文的会话点「AI 提炼」，在知识库点「AI 复盘来源」，或勾选同项目（自动发现时为同渠道）的 1–5 条会话点「AI 复查」。
3. 检查目标服务和消息范围，排除不需要的片段后再发送。核对引用的原话后再采纳决策、事实、经验、成果或待办。模型不能删除会话。建议归档仍需通过本地规则并单独确认。

自动发现不调用模型。本机 CLI 或网关也可能转发到外部服务并产生费用。

## 两分钟找回一条解决方案

点左下角的分区名，输入 `demo`，即可看到 **3 个项目、14 条合成会话**。CLI 默认进入演示分区。

1. 搜索 **上传 403**，从 3 条结果里选择「修复上传 403，排查临时凭证失效」。
2. 进入「消息证据」，在记录 5 点击「采纳为知识」。把决策精简为「上传时提前两分钟刷新临时凭证」，原话会作为摘录单独保存。
3. 在「知识库」点击「回到原始证据」。知迹会重新核对来源和消息内容。原文一旦改变，就会提示重新核验。

也可以在解压目录打开终端，试试同一组查询。

```sh
./loretrail-cli probe
./loretrail-cli sessions search "上传 403"
./loretrail-cli sessions search "上传 403" --provider codex
```

Windows 下把 `./loretrail-cli` 换成 `.\loretrail-cli.exe`。两次搜索应依次返回 3 条和 2 条结果。复制结果中的会话 ID，运行 `sessions show <id>` 可查看每条消息的证据锚点。

## 从会话到知识

| 想解决的问题 | 在知迹里怎么做 |
| --- | --- |
| 记得报错，忘了在哪聊过 | 搜索中文、错误码和代码标识，再按项目、客户端、日期、标签或原生归档状态缩小范围。 |
| 会话太多，怕误删 | 先看分类理由、重复组和未完成事项。可以锁定重要会话，也可以批量预览同项目的本地整理操作。 |
| 想把讨论结论留给下次 | 将事实、决策、成果、经验或待办采纳为知识，保留版本与独立摘录。原话能证明讨论内容，实际交付还需核查。 |
| 换了智能体，希望复用经验 | 可选导出 Markdown 到新文件或 Obsidian，也可为指定项目短期授权只读 MCP，分享已采纳的知识。 |

<details>
<summary>在线交互演示</summary>

[![项目主页](docs/orbit-book.webp)](https://clickyotter.github.io/loretrail/#demo)

</details>

## 系统架构

![本机会话经 26 类只读适配器进入 SQLite 索引。用户在审阅时选择是否调用 AI、采纳知识、本地整理或授权 Codex 原生操作。](docs/architecture-zh-CN.svg)

**沿青色箭头，从会话走到审阅。** 26 类适配器以只读方式接入会话，检索、评分和查重都在本机完成。需要 AI 帮忙时，你先在桌面端核对片段和发送目标，确认后再发送。AI 返回带引用的草稿和清理建议，由你决定是否采纳。

**从知识回到原话。** 知迹用客户端、配置、主机和原生 ID 定位会话，再核对消息位置与正文摘要。本地归档不会改动原始记录。要改动 Codex 历史，需要另行授权，知迹会在操作后回查结果。

## 接入自己的记录

- **先划定范围。** 切换到独立分区，在「数据来源」登记专用目录和项目的精确工作目录。默认只保留元数据。缺少工作目录的扩展格式可手动填写 `@folder`，这表示授权整个所选目录。详见 [26 类格式对照表](docs/compatibility.md)。
- **明确保留什么。** 本地数据库未加密。正文按最近 30 天、每项目 100 MiB 的预算缓存。采纳后的知识及摘录独立保留。个人和公司资料应分区管理，MCP 宿主和同步目录可能把内容传到外部。
- **分清操作范围。** 本地归档和隐藏只改变大盘。使用 [Codex 原生操作](docs/compatibility.md#native-codex-actions) 需显式配置 CLI 0.177.1，每次预览并确认一条。永久删除仅允许已原生归档且未受保护的会话，还需输入确认文字。其他 25 类来源保持只读。

## 从源码构建

使用 Rust 1.100.1 和仓库内的依赖锁文件。Windows GNU 构建需 GCC、`windres`，并将 `GPUI_FXC_PATH` 设为 Windows SDK 中 `fxc.exe` 的完整路径。macOS 需 Xcode 命令行工具。仅构建命令行时，将构建命令的 `--workspace` 换成 `-p session-cli`。

```sh
cargo test --locked --workspace --all-features -j 1 -- --test-threads=1
cargo build --locked --release --workspace -j 1
```

欢迎带上客户端版本和虚构样本[反馈问题](https://github.com/clickyotter/loretrail/issues)。请勿上传真实转录、项目路径、索引库或密钥。

[接入与使用](docs/接入与使用.md) · [架构与路线图](docs/架构与路线图.md) · [验证记录](docs/验证记录.md) · [参与贡献](CONTRIBUTING.md) · [MIT](LICENSE) · [第三方声明](THIRD_PARTY/说明.md)
