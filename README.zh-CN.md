<h1 align="center">LoreTrail · 知迹</h1>

<p align="center"><strong>找回解决方案，留下决策依据，随时回到原话。</strong></p>
<p align="center"><a href="README.md">English</a> &nbsp;·&nbsp; <b>简体中文</b> &nbsp;·&nbsp; <a href="README.ja.md">日本語</a></p>
<p align="center">
  <a href="https://github.com/clickyotter/loretrail/releases/tag/v0.2.0"><img alt="Download v0.2.0" src="https://img.shields.io/badge/release-v0.2.0-087E71?style=flat-square"></a>
  <a href="docs/compatibility.md"><img alt="26 readers" src="https://img.shields.io/badge/readers-26-305F99?style=flat-square"></a>
  <a href="https://github.com/clickyotter/loretrail/actions/workflows/macos.yml"><img alt="macOS packages" src="https://github.com/clickyotter/loretrail/actions/workflows/macos.yml/badge.svg?branch=release%2Fv0.2.0"></a>
  <a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-495367?style=flat-square"></a>
</p>

上周排查上传 `403`，到底在哪个会话里找到了原因？知迹可以在 **26 类智能体** 的本地记录里搜索，把你确认过的解决办法存入知识库，再从知识条目跳回当时的那条消息。基于 Rust、GPUI 和 SQLite，离线检索无需账号或模型密钥。

[项目主页](https://clickyotter.github.io/loretrail/) · [在线交互演示](https://clickyotter.github.io/loretrail/#demo) · [查看示例的原始记录 5](fixtures/providers/codex/sessions/rollout-demo-403.jsonl#L5)

我们的目标是支持市面上所有 AI 编程 Harness。在线演示使用三个虚构会话，刷新页面即可重置。

## 下载

| 平台 | 桌面应用 | 含命令行的便携包 |
| --- | --- | --- |
| Windows x64 | [LoreTrail.exe](https://github.com/clickyotter/loretrail/releases/download/v0.2.0/LoreTrail.exe) · [sessionctl.exe](https://github.com/clickyotter/loretrail/releases/download/v0.2.0/sessionctl.exe) | [Windows ZIP](https://github.com/clickyotter/loretrail/releases/download/v0.2.0/LoreTrail-v0.2.0-windows-x64.zip) |
| macOS 14+ · Apple Silicon | [DMG](https://github.com/clickyotter/loretrail/releases/download/v0.2.0/LoreTrail-v0.2.0-macos-arm64.dmg) | [arm64 ZIP](https://github.com/clickyotter/loretrail/releases/download/v0.2.0/LoreTrail-v0.2.0-macos-arm64.zip) |
| macOS 14+ · Intel | [DMG](https://github.com/clickyotter/loretrail/releases/download/v0.2.0/LoreTrail-v0.2.0-macos-x86_64.dmg) | [x86_64 ZIP](https://github.com/clickyotter/loretrail/releases/download/v0.2.0/LoreTrail-v0.2.0-macos-x86_64.zip) |

[版本说明](https://github.com/clickyotter/loretrail/releases/tag/v0.2.0) · [SHA-256](https://github.com/clickyotter/loretrail/releases/download/v0.2.0/SHA256SUMS.txt) · [格式对照表](docs/compatibility.md)

> 首次使用推荐 ZIP，解压后即可打开桌面应用，包内还含命令行、示例和许可声明。Windows 版未签名，Mac 版采用临时签名，未经 Apple 公证。请遵循设备安全策略。界面和命令行帮助为简体中文。

![知迹 Windows 实机界面，展示合成的上传故障记录及决策依据](docs/dashboard.jpg)

## 两分钟找回一条解决方案

打开知迹，默认进入 `demo` 演示分区。这里有 **3 个项目、14 条合成会话**，程序不会自行查找真实历史。

1. 搜索 **上传 403**，从 3 条结果里选择「修复上传 403，排查临时凭证失效」。
2. 进入「消息证据」，在记录 5 点击「采纳为知识」。把决策精简为「上传时提前两分钟刷新临时凭证」，原话会作为摘录单独保存。
3. 在「知识库」点击「回到原始证据」。知迹会重新核对来源和消息内容。原文一旦改变，就会提示重新核验。

也可以在解压目录打开终端，试试同一组查询。

```sh
./sessionctl probe
./sessionctl search "上传 403"
./sessionctl search "上传 403" --provider codex
```

Windows 下把 `./sessionctl` 换成 `.\sessionctl.exe`。两次搜索应依次返回 3 条和 2 条结果。复制结果中的会话 ID，运行 `show <id>` 可查看每条消息的证据锚点。

## 从会话到知识

| 想解决的问题 | 在知迹里怎么做 |
| --- | --- |
| 记得报错，忘了在哪聊过 | 搜索中文、错误码和代码标识，再按项目、客户端、日期、标签或原生归档状态缩小范围。 |
| 会话太多，怕误删 | 先看分类理由、重复组和未完成事项。可以锁定重要会话，也可以批量预览同项目的本地整理操作。 |
| 想把讨论结论留给下次 | 将事实、决策、成果、经验或待办采纳为知识，保留版本与独立摘录。原话能证明讨论内容，实际交付还需核查。 |
| 换了智能体，希望复用经验 | 可选导出 Markdown 到新文件或 Obsidian，也可为指定项目短期授权只读 MCP，分享已采纳的知识。 |

<details>
<summary>在线交互演示</summary>

[![项目主页](docs/infinity.webp)](https://clickyotter.github.io/loretrail/#demo)

</details>

## 系统架构

```mermaid
flowchart TB
    A["授权文件与离线快照"] --> R["26 类读取器 · 项目校验与脱敏"]
    R --> I[("SQLite · WAL · FTS5")]
    I --> D["检索 · 分类规则 · 重复组"]
    D --> U["GPUI · sessionctl"]
    U --> K["确认知识与历史版本"]
    K --> E["Markdown · MCP"]
    K -.->|"核验证据"| R
    U --> P{"预览并确认"}
    P --> L["本地审阅与审计"]
    P -->|"单独授权"| C["Codex app-server"]
    C --> V["回查与刷新"]
    V --> I
```

读取器只读，原生操作经独立通道执行。会话身份由客户端、配置、主机和原生标识组成。证据锚点还会核对位置与正文摘要，避免误跳到内容相似的另一条消息。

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
