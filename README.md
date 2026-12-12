# 知迹 LoreTrail

**找回 AI 编程时做过的决定，连同当时的原话。**

[项目主页](https://clickyotter.github.io/loretrail/) · [用示例试一遍](https://clickyotter.github.io/loretrail/#demo) · [从源码构建](#从源码构建) · [接入指南](docs/接入与使用.md) · [English](README.en.md)

**我们的目标是支持市面上所有 AI 编程 Harness。** 当前预览版适配四种本地日志格式，兼容性验证使用合成数据。欢迎[提交下一种格式的需求](https://github.com/clickyotter/loretrail/issues)，请只提供脱敏的结构说明。

[![知迹 · 跨工具搜索与决策回查](docs/infinity.webp)](https://clickyotter.github.io/loretrail/)

上次的上传 403 是怎么修好的？你记得讨论过刷新凭证，却忘了在哪一个项目、哪一次对话里。知迹能在本地搜索 **Codex、Claude Code、DeepSeek Harness 和 WorkBuddy** 的会话，把找到的结论和支持它的原文保存在一起。

| 想做的事 | 用知迹完成 |
| --- | --- |
| 还原一次排错 | 按项目、来源或时间缩小范围，再搜错误码、中文短语或代码标识符 |
| 给下次留个答案 | 选中具体消息，确认要保存的决定、经验、事实、成果或待办，保留修订历史 |
| 检查结论的依据 | 从知识库回到原始证据，重新核对会话身份、消息位置和摘要 |
| 清理大盘 | 审阅相似会话和整理建议，本地归档后仍可恢复显示 |

**Windows x64 · 0.1.0-preview.1 · [MIT](LICENSE)**。桌面界面为简体中文。无需模型密钥，默认打开 14 个合成会话。网页演示只展示其中三个会话的简化流程，不读取设备文件。

## 从一条报错开始

1. 打开[交互演示](https://clickyotter.github.io/loretrail/#demo)，或在桌面版的演示分区搜索 `上传 403`。
2. 选「修复上传 403，排查临时凭证失效」。[记录 5](fixtures/providers/codex/sessions/rollout-demo-403.jsonl#L5) 同时包含一条决定和一项待办。
3. 点击「采纳为知识」。把结论记为「提前两分钟刷新临时凭证」，保留「复测断点续传」这项待办。
4. 选择「回到原始证据」。原话与笔记分开保存，日后可以据此检查笔记有没有遗漏条件。

## 选择工作方式

| 入口 | 适合场景 |
| --- | --- |
| [桌面端](crates/session-desktop) | 搜索、核对上下文和人工采纳 |
| [命令行](crates/session-cli) | 刷新索引、审计、加密知识备份与还原 |
| [可选 MCP](docs/接入与使用.md) | 经限时授权，向客户端提供指定项目的已采纳知识与证据元数据 |

## 接入自己的项目

创建独立分区，例如 `personal`。在「数据来源」指定客户端、项目、历史目录、记录内的工作目录与配置标识，再点击「刷新」。默认只保留元数据，全文检索和知识采纳需要另行勾选正文授权。

优先使用单个项目的日志副本。读取器先解析候选文件，才能判断记录属于哪个项目。工作目录筛选无法代替文件权限。四种来源都只读，本地归档不会改动原客户端。

## 数据边界

- 数据默认存放在 `%LOCALAPPDATA%\LoreTrail\<分区>\`。双击始终打开 `demo`，可通过 `--domain` 直接打开指定分区。程序不自动枚举真实目录。
- 索引使用本地 SQLite WAL 和 FTS5，**数据库本身未加密**。正文按最新活动时间保留最近 30 天，每项目正文预算 100 MiB，不含分词、索引和数据库开销。超期内容在刷新或重新打开时降为元数据，授权后可临时回读单条。已采纳的知识和证据摘录独立保存。
- 未启用外部模型、遥测、自启动、云同步或后台系统服务。MCP 读取的内容可能进入调用方模型，Markdown 和 Obsidian 目录可能被其他软件同步。请在确认范围后自行启用。
- 移除来源会清理该来源的可重建索引并撤销对应项目的 MCP 共享，保留手工采纳的知识、审阅、审计和外部文件。隐藏与归档也不会清空历史。
- 当前为未签名预览。首次接入前请阅读[接入与使用](docs/接入与使用.md)和[验证记录](docs/验证记录.md)。[架构与路线图](docs/架构与路线图.md)区分已实现功能和后续计划。

## 从源码构建

源码位于 `crates/`，演示数据位于 `fixtures/providers/`。推荐 Windows 11 x64，已验证的工具链为 Rust 1.100.1 GNU、w64devkit、Windows SDK 的 `fxc.exe`。将工具加入当前构建进程 PATH，并设置 `GPUI_FXC_PATH` 指向签名有效的 Windows SDK 编译器。首次构建需要 Cargo 能访问锁文件列出的依赖。已有缓存时可附加 `--offline`。

```powershell
git clone https://github.com/clickyotter/loretrail.git
cd loretrail
cargo fmt --all -- --check
cargo clippy -j 1 --workspace --locked --all-targets --all-features -- -D warnings
cargo test -j 1 --workspace --locked --all-features -- --test-threads=1
cargo build --release --workspace --locked -j 1
.\target\release\LoreTrail.exe --domain demo
```

在源码目录执行 `tools\New-PortablePackage.ps1` 可生成便携包，脚本使用白名单收集交付文件，不覆盖旧版本。PowerShell 7.2+ 可用 `-Offline` 和 `-PackOnly` 打包已构建的产物。`lifecycle-verification` 只启用隔离测试中的模拟契约，不会开启原生写入。第三方来源与许可见[说明](THIRD_PARTY/说明.md)。

项目网站由 GitHub Pages 从 `main` 的 [docs/](docs/) 发布。要单独预览网站，可运行 `python -m http.server 8080 --bind 127.0.0.1 --directory docs`。网页演示只使用合成数据。

## 参与贡献

欢迎提供最小合成样例、改进索引和完善平台支持。请先看[贡献指南](CONTRIBUTING.md)。问题报告中不要粘贴真实会话、凭证或项目路径。原创代码、文档和演示数据遵循 [MIT 许可](LICENSE)，第三方材料保留各自的许可。
