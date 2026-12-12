# AI assistant · AI 助手

**English** — Open **AI 助手** on the desktop. Choose a trusted Codex or Claude Code executable, a model API, or a local Ollama endpoint. The optional connection test sends a fixed instruction asking for “OK”. Enable text indexing only for approved sources. Select one to five sessions in one project (one channel for auto-discovered sources), inspect the destination and excerpts, remove any unwanted messages, and explicitly send. Check the original quote before saving a proposal. Model output cannot delete a session. Remote models and local CLI accounts may send data off the device and incur charges. Keys stay in memory by default. OS credential storage and retrieval are opt-in.

**日本語** — 「AI 助手」で接続先を選び、本文検索を許可した会話だけを確認します。送信前に抜粋を確認し、不要な発言を除外できます。外部サービスや端末の CLI を使用すると、通信や課金が発生する場合があります。原文と照合した上で知識を保存してください。

![Windows 0.4.0 AI 审阅，合成会话及本地模拟 CLI 回答](ai-review.jpg)

*Windows desktop with a synthetic transcript and a simulated CLI response. 合成样本的实机画面，模拟回复用于验证审阅流程。*

## 第一次使用

1. 打开桌面版。首次进入本机分区时，向导会列出检测到的可用工具。关闭向导即可继续使用本地扫描、搜索和规则建议。以后从左侧「AI 助手」重新配置。
2. 选择可信工具，或选择下表中的接口，填写地址、可用的模型标识和所需密钥，点「保存配置」。预填模型只是示例，请按供应商和账号权限修改。保存配置不会发出推理请求。
3. 可选「测试连接」。它只要求模型回答 `OK`，不携带会话，仍可能计费。成功表示收到了预期文字，结构化审阅能力还需单独验证。
4. 在「数据来源」核对目录和项目范围，只为获授权的来源开启正文检索并完成扫描。仅元数据和临时阅读都不能授权模型访问正文。
5. 在会话详情选「AI 提炼」，在知识库选「AI 复盘来源」，或勾选同项目的 1–5 条会话（自动发现按渠道分组，一个渠道可能跨多个实际项目）选「AI 复查」。先检查发送目标和每条摘录，用「排除此条」移去不希望发送的消息。取消后可重新选择。
6. 发送后，逐项检查摘要、理由和引文。「核对并采纳」会打开可编辑草稿，再次确认才写入本地知识库。知识保留来源引用。若要复查旧结论，请打开原始会话，不要只依赖生成的摘要。

## 五种内置协议

| 选择 | 基地址示例 | POST 路径 | 密钥 |
| --- | --- | --- | --- |
| [OpenAI Chat Completions](https://platform.openai.com/docs/api-reference/chat/create) | `https://api.openai.com/v1` | `/chat/completions` | Bearer |
| [OpenAI Responses](https://platform.openai.com/docs/api-reference/responses/create) | `https://api.openai.com/v1` | `/responses` | Bearer |
| [Anthropic Messages](https://platform.claude.com/docs/en/api/messages/create) | `https://api.anthropic.com/v1` | `/messages` | `x-api-key` |
| [Gemini generateContent](https://ai.google.dev/api/generate-content) | `https://generativelanguage.googleapis.com/v1beta` | `/models/{模型}:generateContent` | `x-goog-api-key` |
| [Ollama Chat](https://docs.ollama.com/api/chat) | `http://127.0.0.1:11434` | `/api/chat` | 本机通常留空，有密钥时用 Bearer |

- 也可以填写含上述路径的完整地址。Gemini 模型名不带 `models/`。Responses 请求设置 `store: false`，服务端实际留存以服务商政策为准。
- [DeepSeek](https://api-docs.deepseek.com/) 预设使用 OpenAI Chat 兼容接口。兼容服务可替换基地址和模型名。Ollama 需要已运行的服务和已安装的模型，知迹不会下载模型。回环地址背后的服务仍可能转发请求。
- 外部地址必须使用 HTTPS。只有本机回环可用 HTTP。禁止地址内嵌凭据、查询串和片段，禁止重定向。直连不使用环境代理。请勿在模板、模型名或地址里填写秘密。

### 自定义 JSON 网关

适用于同步、非流式、一次 POST 返回 JSON 的文本服务。填写完整 URL、模型名、请求模板、响应文本的 JSON Pointer 和认证方式。例如，请求模板可以是

```json
{"model":"$model","input":{"text":"$prompt"},"stream":false}
```

其中 `"$prompt"` 必须作为完整字符串值出现一次，`"$model"` 可选。知迹在解析 JSON 后注入字符串，不求值脚本。对 `{"data":{"reply":"OK"}}`，填写 `/data/reply`。目标字段需为字符串。认证可选 `Bearer`、`x-api-key`、`api-key`、`x-goog-api-key` 或直接的 `Authorization`，留空密钥时不加认证头。当前不支持 SSE、WebSocket、OAuth 登录、请求签名或多轮工具调用。

## 使用本机编程助手

- 向导只查找 [Codex CLI](https://developers.openai.com/codex/cli/reference) 和 [Claude Code](https://code.claude.com/docs/en/cli-reference) 的可执行文件位置。请核对完整路径。Windows 需要原生 `.exe`，仅有 `.cmd` 包装脚本时请用 API。检测成功不能证明版本、登录状态或权限可用。
- 实际调用以临时目录为工作目录，经标准输入传入文本。Codex 采用临时只读执行并关闭 shell 等工具。Claude Code 使用单轮、禁用工具与会话持久化的模式。不支持这些参数时会报错，不自动降级运行。外部进程仍可访问其运行环境和账号，请仅选择信任的程序。
- 会话格式与推理工具独立。可用本机 Ollama 复查 DSH 的历史，也可用已选 API 分析 Codex 的历史。不会启动 [DSH](https://github.com/deepseek-ai/deepseek-harness/blob/master/apps/cli/README.md) 或导入其他客户端保存的密钥。

## 数据与清理边界

- 当前分区保存一个模型配置。`model-v1.json` 记录协议、地址、模型名和必要的模板信息，或所选 CLI 的种类。密钥默认仅在本次运行中使用。可勾选「保存到系统凭据库」使用 Windows 凭据管理器或 macOS 钥匙串。下次在相同配置点「使用已存密钥」。更换地址、分区或模型后需重新授权。
- 要彻底移除已保存的凭据，请先在对应配置点「移除已存密钥」，再「停用并清除配置」。停用本身不会删除系统凭据。清除分析结果不会删除已采纳知识或服务端可能留存的内容。
- 每条会话从最近消息回溯，最多 16 条，每条约 640 字，总预算约 3,600 字。跳过工具消息和规则标记的敏感消息。发送审阅指令、序号、角色和选中片段，不额外发送项目路径、会话 ID 或标题。正文仍可能包含个人信息、路径或业务秘密，自动过滤可能漏判，请逐条核对。
- 模型只能提出保留、复查或本地归档建议。每条会话最多有三项知识草稿。引用编号存在并不证明结论正确。来源变化、错误编号、缺项或格式异常会中止处理。受保护、有知识或有父子关系的会话不会获得 AI 归档入口。符合本地规则时仍需查看操作预览并确认。AI 无权执行原生删除或归档。
- 请求最长等待约 90 秒。关闭等待窗口可丢弃本次结果，已经发送的内容无法撤回。若模型只返回解释、推理文字或无效 JSON，请改用能遵循 JSON 指令的模型，先用公开样本测试。验证范围见 [验证记录](验证记录.md)。
