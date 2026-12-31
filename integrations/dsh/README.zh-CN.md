# 知迹 · DSH 原生组合包

将现有本地 LoreTrail CLI 原生接入 DeepSeek Harness 的 MCP Manager，让智能体召回已采纳的知识及来源。知迹桌面版、CLI 和原手动 MCP 接入不变。

## 推荐：让 DSH Agent 帮你配置

安装后打开或重启原 DSH profile，直接对它的 Agent 说：**/loretrail-setup 帮我配置知迹**。插件自带真实可发现的技能，加载 [AGENTS.md](https://github.com/clickyotter/loretrail/blob/main/integrations/dsh/AGENTS.md)，即使 MCP 默认关闭也可用。Agent 帮你核对本机 CLI 和当前 profile、选择明确项目，在你明确同意并获得 Host 正常权限后只修改知迹对应 profile 配置，并验证 MCP。你只需要在自己的终端执行一次限时只读 CLI 授权命令；Agent 不会替自己授权。不会修改全局 AGENTS.md。如果工作区有同名自定义技能，DSH 可能优先使用它，请先核对是否为已安装的知迹指南。技能或配置权限不可用时，可用下面的手动方法。

## 安装与使用

目标 DSH 版本 `0.3.0-rc.4` / `0.3.0-rc.5` / `0.4.0-rc.1` / `0.4.0-rc.2`，使用具备 MCP Manager 的 Web、Desktop 或 SDK profile。版本范围是适配目标，不代表已完成所有真机验收。请从 [知迹 0.6.0 发行页](https://github.com/clickyotter/loretrail/releases/tag/v0.6.0) 获取自己的平台 CLI，解压至受信任的固定位置。组合包不下载或编译 Rust CLI。v0.6.0 未发布 Linux 二进制；Linux 可以使用官方 Rust（1.96 或更新）从源码运行 `cargo build --locked -p session-cli --bin loretrail-cli`，然后将插件指向 `target/debug/loretrail-cli`。

从已审阅的仓库克隆根目录运行（示例使用 Web profile）：

```sh
dsh plugin --profile web add .
dsh --profile web --dump-config
```

Desktop 也可在插件页安装已审阅的 Git 仓库及具体提交。固定提交，组合包没有构建脚本，不需要给予构建脚本执行权限。此时默认不启动 CLI、不共享数据，也不代表已发布 npm。

先在**自己的终端**授权一个明确项目，例如合成演示：

```sh
/path/to/loretrail-cli --domain demo --project '上传服务' connect dsh --minutes 30
/path/to/loretrail-cli --domain demo --project '上传服务' status dsh
```

`connect` 会生成旧式手动导入片段。使用本插件时无需导入，已有同名 `loretrail` 服务请自行移除或改名（冲突会由 DSH Manager 拒绝，插件不会覆盖）。如果使用自定义数据根，授权、核对及下面的 `dataDir` 必须指向同一绝对路径。

在该 profile 的插件设置或 `cordis.patch.yml` 中填写完整配置。若文件只有空数组 `[]` 则替换该数组；否则将条目添加到原 YAML 数组，不删除其他设置：

```yaml
- id: loretrail-knowledge
  config:
    enabled: true
    executable: '/absolute/path/to/loretrail-cli'
    domain: demo
    project: '上传服务'
    dataDir: ''
```

Windows 请填真实 `.exe` 路径，YAML 单引号可保留反斜杠，例如 `C:\Tools\LoreTrail\loretrail-cli.exe`；在 PowerShell 中按实际路径运行命令。远程 DSH Host 无法直接读取本机桌面路径。安装后重启 profile，在 DSH 的 `loretrail` MCP 服务中先调用 `loretrail_status` 确认项目和权限，再使用 `search_knowledge`、`get_evidence`。工具的实际命名可能带宿主前缀。默认不返回原始会话搜索或摘录，只有项目政策允许并由用户在 CLI 分别授予 `--sessions`、`--quotes` 才会开启。插件安装、启用及配置本身不会授权项目。MCP Manager 属于整个 DSH Host，授权不是某一条对话或某一个 Agent 的隔离边界；敏感项目请使用单独的 DSH profile / Host。

## 替换已有的固定 Git 提交安装

Git 提交变化不一定意味着插件包版本变化。例如，已审阅的提交 `8535340dd2e93a24115b5efd23738941fc557928` 支持 DSH rc.4/rc.5，`3773bee491827dab311618f3be8c3f80993bbe73` 增加 rc.1 支持，但包版本都是 `0.1.0`。DSH 0.4.0-rc.1 的实验性 Discover 更新要求包版本严格升高（[Host 选择逻辑](https://github.com/deepseek-ai/deepseek-harness/blob/a27af8b2726eccfcbdbffc1c79b5100248bb81bc/packages/boot/plugin-market/src/index.ts#L509-L543)、[更新校验](https://github.com/deepseek-ai/deepseek-harness/blob/a27af8b2726eccfcbdbffc1c79b5100248bb81bc/packages/boot/plugin-manager/src/index.ts#L796-L812)）。仅刷新列表或查看 `0.1.0` 无法确认提交已经替换。对于 rc.2，应选择已经审阅、且 `engines.dsh` 明确包含 `0.4.0-rc.2` 的完整 Git 提交；上面的旧 rc.1 提交不兼容 rc.2。建议在升级 Host 前、仍兼容的旧 Host 中换好提交；若已升级，也可在新 Host 用相同的卸载安装流程换到已审阅的兼容提交。

以旧 Host（例如 rc.5）迁移到 rc.1 为例，关闭目标 profile、保存原有知迹配置行，使用实际 profile 名（下例为 `web`）：

```sh
dsh plugin --profile web remove dsh-plugin-loretrail
dsh plugin --profile web add github:clickyotter/loretrail#3773bee491827dab311618f3be8c3f80993bbe73
```

rc.2 迁移时，将上例中的 Git 提交换为已经审阅且明确支持 rc.2 的完整提交。不要重置 profile、强制覆盖引擎版本检查或授予构建脚本权限。重启同一个 profile 前，检查已安装依赖及 lockfile 中的准确提交与插件 manifest 的 DSH 版本范围。独立核对已有 `loretrail-knowledge` 配置行和 CLI 授权；一次性 Linux rc.5 SDK 测试中卸载再安装保留了两者，但其他 profile 或 Desktop 路径尚不能保证。如果配置行缺失，只在你明确同意后恢复已审阅字段；授权已过期或撤销时，应由用户本人在终端重新执行明确项目的限时授权，而不能由 Agent 自行授权。用 `loretrail_status` 和允许的知识搜索核对域、项目及权限，并确认无法访问其他项目。若不再使用连接，请按下文显式撤销 CLI 授权；仅卸载组合包不会撤销授权。

## 撤销

用授权时同一数据根、分区和项目执行 `loretrail-cli --domain <分区> --project <项目> disconnect dsh`，随后将 `enabled` 改为 `false` 或执行 `dsh plugin --profile web remove dsh-plugin-loretrail`。DSH 卸载组件会撤销其 MCP 注册，但单独建立的 CLI 授权仍需上述命令撤销；已发给模型的内容无法收回。

本插件不扫描或修改历史、不归档删除、不运行模型、不开放网络端口、不自动获取授权。MCP 宿主可能把用户明确授权的结果传给模型。更多说明：[知迹 CLI](https://github.com/clickyotter/loretrail/blob/main/docs/cli.md)、[DSH 组合包规范](https://github.com/deepseek-ai/deepseek-harness/blob/dsh-v0.3.0-rc.4/docs/user/develop/basic/publish.md)、[MCP Manager 注册约定](https://github.com/deepseek-ai/deepseek-harness/blob/dsh-v0.3.0-rc.4/packages/mcp/mcp-manager/README.md#registering-a-server-from-a-plugin)。

## 验证

仓库根执行 `npm ci --ignore-scripts`、`npm test`。Linux/macOS 上安装目标 DSH 版本后，可运行 `python3 tools/check-dsh-bundle.py --dsh /path/to/dsh`，在临时 profile 完成真实组合包打包安装、启动、合成 MCP 工具发现与卸载；不调用模型、不连接真实知迹二进制或数据库。

真实 CLI 通过 DSH 原生工具注册表联调，可运行 `python3 tools/check-dsh-real-cli.py --loretrail-cli /path/to/loretrail-cli --dsh /path/to/dsh`。测试只使用合成知识库，验证授权范围、同进程实时撤销、禁用和卸载，两者都必须是可信本机程序；不调用模型。它是 POSIX 端测试，不代表 Windows/macOS Desktop 界面已验收。
