//! Offline snippets and local checks. Only connect installs settings.
use super::*;
use clap::ValueEnum;
use std::fs::OpenOptions;

#[derive(Clone, Copy, ValueEnum)]
pub(super) enum Host {
    Codex,
    Claude,
    Dsh,
    Workbuddy,
    Gemini,
    Opencode,
    Vscode,
    Generic,
}

impl Host {
    pub(super) fn key(self) -> &'static str {
        match self {
            Self::Codex => "codex",
            Self::Claude => "claude",
            Self::Dsh => "dsh",
            Self::Workbuddy => "workbuddy",
            Self::Gemini => "gemini",
            Self::Opencode => "opencode",
            Self::Vscode => "vscode",
            Self::Generic => "generic",
        }
    }
    pub(super) fn location(self) -> &'static str {
        match self {
            Self::Codex => "CODEX_HOME/config.toml · mcp_servers",
            Self::Claude => "./.mcp.json · mcpServers",
            Self::Dsh => "@deepseek-ai/dsh-mcp-manager · config.servers",
            Self::Workbuddy => "Connector · mcpServers",
            Self::Gemini => "~/.gemini/settings.json · mcpServers",
            Self::Opencode => "opencode.json · mcp",
            Self::Vscode => "mcp.json · servers",
            Self::Generic => "stdio · command + args",
        }
    }
    pub(super) fn render(
        self,
        config: &Config,
        project: &str,
        custom_base: bool,
    ) -> Result<String> {
        let path = std::env::current_exe()?;
        let exe = path.to_str().context("程序路径需要有效 Unicode")?;
        let mut args = vec!["--domain", config.domain.as_str(), "--project", project];
        if custom_base {
            args.extend([
                "--data-dir",
                config.base.to_str().context("目录需要有效 Unicode")?,
            ]);
        }
        args.extend(["harness", "serve", self.key()]);
        ensure!(
            std::iter::once(&exe)
                .chain(&args)
                .all(|s| !s.chars().any(char::is_control)),
            "路径或项目不能包含控制字符"
        );
        let plain = json!({"command":exe,"args":args});
        let stdio = json!({"type":"stdio","command":exe,"args":args});
        let cfg = match self {
            Self::Codex => {
                return Ok(format!(
                    "[mcp_servers.loretrail]\ncommand = {}\nargs = {}\n",
                    json!(exe),
                    json!(args)
                ));
            }
            Self::Claude | Self::Workbuddy => json!({"mcpServers":{"loretrail":stdio}}),
            Self::Gemini => json!({"mcpServers":{"loretrail":plain}}),
            Self::Dsh => {
                json!({"servers":{"loretrail":{"transport":"stdio","command":exe,"args":args}}})
            }
            Self::Opencode => {
                json!({"mcp":{"loretrail":{"type":"local","command":std::iter::once(exe).chain(args).collect::<Vec<_>>()}}})
            }
            Self::Vscode => json!({"servers":{"loretrail":stdio}}),
            Self::Generic => plain,
        };
        Ok(serde_json::to_string_pretty(&cfg)? + "\n")
    }
}

#[derive(Subcommand)]
pub(super) enum Harness {
    /// 列出接入模板及放置位置，不检测或启动本机工具
    List,
    /// 输出不含凭据的配置片段，可选写入新文件。请合并到受信的私有设置
    Config {
        host: Host,
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// 自检现有分区的只读连接与协议，不启动宿主，不获取正文
    Check { host: Host },
    /// 启动本机 MCP stdio 子进程，仅供宿主调用
    Serve { host: Host },
    /// 即时撤销该项目与宿主的本机授权
    Revoke { host: Host },
    /// 打印可供智能体直接使用的只读操作指南
    Skill,
}

impl Harness {
    pub(super) fn execute(
        self,
        config: Config,
        project: Option<&str>,
        custom_base: bool,
    ) -> Result<()> {
        let required = || project.context("接入必须指定 --project，请先用 projects 核对项目名");
        match self {
            Self::List => output(
                Host::value_variants()
                    .iter()
                    .map(|h| json!({"host":h.key(),"target":h.location(),"transport":"stdio","mode":if matches!(h, Host::Dsh|Host::Workbuddy|Host::Generic){"import_fragment"}else{"settings"}}))
                    .collect::<Vec<_>>(),
            ),
            Self::Skill => {
                io::stdout()
                    .write_all(include_bytes!("../../../docs/skills/loretrail/SKILL.md"))?;
                Ok(())
            }
            Self::Config { host, out } => {
                let content = host.render(&config, required()?, custom_base)?;
                if let Some(path) = out {
                    let mut f = OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .open(&path)
                        .context("只能写入新文件，请勿直接覆盖现有配置")?;
                    f.write_all(content.as_bytes())?;
                    f.flush()?;
                    output(json!({"saved":path,"target":host.location(),"authorized":false}))
                } else {
                    io::stdout().write_all(content.as_bytes())?;
                    Ok(())
                }
            }
            Self::Serve { host } => {
                let mut server = mcp::Server::local(&config, required()?, host.key())?;
                server.serve(io::stdin().lock(), io::stdout().lock())
            }
            Self::Check { host } => {
                let mut server = mcp::Server::local(&config, required()?, host.key())?;
                let init=server.handle(&json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
                    "clientInfo":{"name":"local-check","version":"1"},"protocolVersion":"2025-11-25","capabilities":{}}})).context("握手失败")?;
                ensure!(
                    init["result"]["serverInfo"]["name"] == "loretrail",
                    "本地握手失败"
                );
                server.handle(&json!({"jsonrpc":"2.0","method":"notifications/initialized"}));
                let tools = server
                    .handle(&json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}))
                    .context("工具不可用")?;
                let names = tools["result"]["tools"]
                    .as_array()
                    .context("无工具")?
                    .iter()
                    .map(|t| &t["name"])
                    .collect::<Vec<_>>();
                let status=server.handle(&json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"loretrail_status","arguments":{}}})).context("状态不可用")?;
                let grant: Value = serde_json::from_str(
                    status["result"]["content"][0]["text"]
                        .as_str()
                        .context("状态无效")?,
                )?;
                output(
                    json!({"local_protocol":"ok","host":host.key(),"launched_host":false,"target":host.location(),"tools":names,"access":grant}),
                )
            }
            Self::Revoke { host } => {
                let project = required()?;
                Manager::open(config)?.revoke_harness(project, host.key())?;
                output(json!({"revoked":true,"project":project,"host":host.key()}))
            }
        }
    }
}
