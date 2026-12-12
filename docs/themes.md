# LoreTrail themes · 知迹主题市场

![Theme preview on Windows with fictional sessions · Windows 演示分区中的主题预览](themes.jpg)

[预览和下载六套主题](https://clickyotter.github.io/loretrail/#themes) · [提交主题](https://github.com/clickyotter/loretrail/issues/new?template=theme.yml)

**Desktop 0.3.0.** Open **主题市场** (Themes) in the sidebar and click a palette to preview it. Choose **导入本地主题** to import a file, then **应用并保存** to keep the selection and library. Esc cancels all pending edits. Import reads static colors only. It never installs the extension, runs its scripts or sends conversations to the market.

## 换一套配色

1. 在侧栏左下角打开「主题市场」。内置光轨、山径、夜鸢。选中一项即可在桌面窗口预览。
2. 选择「浏览社区主题」会在浏览器打开公开目录。点卡片可把配色试用到网页上的合成会话，点「下载 JSON」获取文件。也可以直接使用手头的插件包。
3. 回到桌面，选择「导入本地主题」，选中本地文件。整包导入时先预览第一套，在列表里继续选。完全相同的名称和颜色只保留一份。
4. 点击「应用并保存」才会写入本机。外部主题旁的 × 从列表移除配色，保留原文件。取消或按 Esc 会撤销本轮的导入、删除及预览。

## 能导入什么

| 来源 | 可选文件 | 读取范围 |
| --- | --- | --- |
| 知迹及 VS Code 配色 | UTF-8 `.json` / `.jsonc` | 读取顶层 `colors`。允许注释和末尾逗号，须提供十六进制 `editor.background`。单独打开文件时只读该文件。 |
| VS Code 扩展 | `.vsix`、`.zip`、解包目录里的 `package.json` | 遍历 `contributes.themes` 的 JSON / JSONC。可读取同目录和子目录中的 `include`，最多 8 层。禁止访问上级目录。依赖其他扩展、缺少基础配色或混入不支持的格式时，可单独选择完整的主题文件。 |
| DSH 静态主题 | `.css`、`themes.data.json`、`.zip`、`.tgz`、`.tar.gz` | 识别含 `--dsw-alias-bg-base` 的规则块。支持 `dsh-theme` 的 `lib/themes.data.json` 名称和 CSS 数组，以及这个插件的解包清单。保留 `data-ds-dark-theme` 的深色变体。 |

配色按桌面组件映射。优先读取背景、前景、侧栏、卡片、选中项、焦点、链接、边框和紫色强调色。支持 `#RGB`、`#RGBA`、`#RRGGBB` 和 `#RRGGBBAA`，半透明色与背景合成。未映射的字段使用默认值，必要时调整文字对比度。图标包、编辑器语法高亮、字体、布局、动态 CSS 表达式、插件命令和 JavaScript 不会生效。不同插件版本的变量可能不同。

格式依据见 [VS Code 颜色主题指南](https://code.visualstudio.com/api/extension-guides/color-theme)、[工作台配色字段](https://code.visualstudio.com/api/references/theme-color)和社区项目 [dsh-theme](https://github.com/mux9056-bot/dsh-theme)。DSH 兼容范围按这个公开插件的静态文件定义，其他插件只有提供同类资源时才能读取。

## 数据与限制

- 主题只影响本地外观。桌面版不自动连接市场。点击网站链接时浏览器会访问 GitHub Pages，网址不含项目、日志或本地路径。
- 数据根下的 `themes-v1.json` 保存选择、名称和映射后的 RGB 数值。同一数据根的各个分区共享外观，独立的 `--data-dir` 互不影响。主题不进入索引、知识导出或 MCP。
- 外部主题最多 128 套。压缩文件最多 24 MiB、1,500 个条目，单个文本最多 2 MiB，资源合计最多 12 MiB。TGZ 展开后的 TAR 最多 24 MiB。文件在内存中解析，不向磁盘解包，不访问远程依赖。遇到越界路径、链接或超限文件会中止。
- 请只从可信来源下载主题。仅含运行时代码的插件无法导入。若设置文件损坏，重启会回到默认外观。关闭应用后可先备份该文件，再重新选择主题。

## 贡献一个主题

复制 [光轨 JSON](themes/orbit.json)，改名并替换 `colors`，或从下面的最小示例开始。

```json
{
  "name": "Blue Hour",
  "colors": {
    "editor.background": "#0c1321",
    "editor.foreground": "#eff6ff",
    "focusBorder": "#83e7ff",
    "textLink.foreground": "#94baff",
    "charts.purple": "#c4aaff"
  }
}
```

请在演示分区检查搜索框、侧栏、选中行、引用、警告和确认按钮。通过[主题投稿表单](https://github.com/clickyotter/loretrail/issues/new?template=theme.yml)分享配色、作者和许可，或提交仅包含静态 JSON、许可说明和预览的 PR。请勿提交真实日志、插件二进制、密钥或含私人信息的截图。目录由维护者审核后更新，投稿不会自动发布或安装。
