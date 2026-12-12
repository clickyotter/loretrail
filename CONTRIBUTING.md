# Contributing to LoreTrail · 参与贡献

欢迎提交格式兼容、检索、可访问性与数据安全方面的改进。Please use synthetic data only.

## Themes · 主题投稿

[Browse the gallery](https://clickyotter.github.io/loretrail/#themes) or [submit a static palette](https://github.com/clickyotter/loretrail/issues/new?template=theme.yml). Please include authorship and redistribution terms. 先看[主题格式](docs/themes.md)，请只提供静态 JSON，写清作者、来源和许可。预览使用演示分区。

## 复现问题

报告里写明系统、LoreTrail 版本、来源家族、预期结果、实际结果与最短步骤。请重新编造几行可以触发问题的样例。不要发送真实转录、索引、备份、账号、密钥、公司路径或带有这些内容的截图。不要把授权令牌放进命令行参数或工单。

For a privacy or security issue, avoid posting sensitive details publicly. If the repository offers private vulnerability reporting, use that channel. Otherwise contact the maintainer through a private channel before sharing a reproducer.

## 提交前

1. 一个改动解决一个问题，给异常和拒绝路径补上测试。最小样例优先放在测试内。`fixtures/providers` 目录会编译进演示程序，变更它时需一起审查演示清单与便携包清单。
2. 新增来源需说明读取边界、原生身份、原生类型、活动与归档可信度、未知版本、尾行、父子关系、隐私处理与撤销行为。客户端日志只读。任何原生写入提议都应先写清授权与恢复方案，单独讨论。
3. 遵循工作区格式。先运行受影响模块的测试，再运行 [README 的检查命令](README.md#从源码构建)。说明本机实际测过的平台、未测项目与迁移影响。
4. 新增第三方代码须记录上游版本、改动和许可，保留必要声明。提交原创修改时请确认你有权依本仓库的 [MIT 许可](LICENSE) 提交。

A useful pull request explains the failure, the change, the smallest test that proves it, and any effect on stored data or permissions. Include the exact commands you ran and the platforms you verified.
