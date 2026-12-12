use anyhow::{Context, Result, bail, ensure};
use clap::{Args, Parser, Subcommand};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use session_app::*;
use session_core::*;
use std::{
    io::{self, BufRead, IsTerminal, Read, Write},
    path::PathBuf,
};
use zeroize::Zeroizing;

#[derive(Parser)]
#[command(
    name = "sessionctl",
    version,
    about = "LoreTrail · 知迹 · 本地会话管理。默认只使用内置示例"
)]
struct Cli {
    /// 独立数据分区。demo 永不读取客户端文件
    #[arg(long, global = true, default_value = "demo")]
    domain: String,
    /// 本应用的数据根目录，不是客户端目录
    #[arg(long, global = true)]
    data_dir: Option<PathBuf>,
    /// 在真实分区查询、审阅、登记来源和共享时必须指定项目
    #[arg(long, global = true)]
    project: Option<String>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// 显示客户端能力与当前构建，永不查找客户端安装
    Probe,
    /// 检查本分区的 SQLite、外键及索引
    Doctor,
    /// 显示项目统计
    Projects,
    /// 登记、列出或撤销项目授权
    #[command(subcommand)]
    Source(SourceCommand),
    /// 仅扫描已登记的来源
    #[command(subcommand)]
    Index(IndexCommand),
    /// 搜索中文、英文与错误码
    Search(Search),
    /// 显示会话与带定位符的消息
    Show {
        id: String,
        #[arg(long)]
        read_source: bool,
    },
    /// 重新读取原始消息并核对锚点
    #[command(subcommand)]
    Evidence(EvidenceCommand),
    /// 默认只预览，再次执行同一命令并附带 --confirm 才生效
    Review(Review),
    /// 撤销未使用的一次性预览凭据
    Cancel { confirmation: String },
    /// 采纳、检索与修订知识
    #[command(subcommand)]
    Knowledge(Knowledge),
    /// 先预览 Markdown，再用 --confirm 提交预览摘要
    Export {
        path: PathBuf,
        #[arg(long)]
        quotes: bool,
        #[arg(long)]
        confirm: Option<String>,
    },
    /// 只备份知识、版本和摘录。口令从标准输入管道读首行
    Backup { path: PathBuf },
    /// 还原至同名分区的新数据目录。口令从标准输入管道读首行
    Restore { path: PathBuf },
    /// 只读 MCP 共享。只有明确授权的客户端才可使用
    #[command(subcommand)]
    Mcp(McpCommand),
    /// 分区内的本地操作审计，不含正文
    Audit {
        #[arg(long, default_value_t = 30)]
        limit: usize,
    },
}

#[derive(Subcommand)]
enum SourceCommand {
    /// 指定日志或快照所在目录与精确工作目录。扩展格式可显式用 @folder 授权整个专用目录
    Add {
        provider: Provider,
        #[arg(long)]
        root: PathBuf,
        #[arg(long)]
        cwd: String,
        #[arg(long, default_value = "default")]
        profile: String,
        #[arg(long)]
        host: Option<String>,
        /// 允许读取、脱敏并缓存近期正文，默认仅元数据
        #[arg(long)]
        content: bool,
    },
    List,
    /// 清除本应用中的该来源投影，保留已采纳知识，不改原文件
    Revoke {
        id: String,
        #[arg(long)]
        confirm: bool,
    },
}

#[derive(Subcommand)]
enum IndexCommand {
    /// --full 忽略文件时间戳，重新核对记录
    Refresh {
        #[arg(long)]
        full: bool,
    },
}
#[derive(Subcommand)]
enum EvidenceCommand {
    Show { reference: String },
}

#[derive(Args)]
struct Search {
    #[arg(default_value = "")]
    query: String,
    #[arg(long)]
    provider: Option<Provider>,
    #[arg(long,value_parser=["active","archived","unknown"])]
    archive: Option<String>,
    #[arg(long,value_parser=["pending","reviewed","keep","hidden","local_archive"])]
    state: Option<String>,
    #[arg(long,value_parser=["work","casual","mixed","unknown"])]
    class: Option<String>,
    #[arg(long)]
    tag: Option<String>,
    /// 起点，Unix 秒，包含
    #[arg(long)]
    since: Option<i64>,
    /// 终点，Unix 秒，不包含
    #[arg(long)]
    until: Option<i64>,
    #[arg(long)]
    include_hidden: bool,
    #[arg(long)]
    duplicates: bool,
    /// 自动归入可整理集合的低风险闲聊和完整空记录
    #[arg(long)]
    suggestions: bool,
    #[arg(long, default_value_t = 0)]
    offset: usize,
    #[arg(long,default_value_t=50,value_parser=clap::value_parser!(u16).range(1..=200))]
    limit: u16,
}

#[derive(Args)]
struct Review {
    #[arg(value_parser=["keep","reviewed","pending","hide","archive","restore","tag","untag","class","native-archive","native-unarchive","native-delete"])]
    action: String,
    /// 完整会话标识，支持多个，同一项目每批不超过 100 条
    #[arg(required=true,num_args=1..)]
    ids: Vec<String>,
    /// 标签名，或指定分类 work / casual / mixed / unknown / auto
    #[arg(long)]
    value: Option<String>,
    /// 预览返回的一次性 confirmation，三分钟有效
    #[arg(long)]
    confirm: Option<String>,
}

#[derive(Subcommand)]
enum Knowledge {
    List {
        #[arg(default_value = "")]
        query: String,
        #[arg(long, default_value_t = 0)]
        offset: usize,
    },
    /// 用已核对的消息定位符采纳一条知识，类型为 decision/fact/experience/artifact/task
    Adopt {
        reference: String,
        kind: AssetKind,
        body: String,
        /// 在未缓存正文的历史中，指定刚用 show --read-source 核对过的会话
        #[arg(long)]
        session: Option<String>,
    },
    /// 保存新的知识版本，原版本和证据摘录不变
    Revise {
        id: String,
        version: u32,
        body: String,
    },
    History {
        id: String,
    },
}

#[derive(Subcommand)]
enum McpCommand {
    /// 明确允许指定客户端读取项目知识，返回一次性显示的令牌
    Grant {
        #[arg(long)]
        client: String,
        #[arg(long, default_value_t = 60)]
        minutes: u32,
        #[arg(long)]
        quotes: bool,
        #[arg(long, required = true)]
        allow_sharing: bool,
    },
    Revoke {
        #[arg(long)]
        client: String,
    },
    /// stdio 模式。要求宿主通过 ASM_MCP_GRANT 环境变量提供项目授权
    Serve {
        #[arg(long)]
        client: String,
    },
}

fn parse<T: DeserializeOwned>(s: &str) -> Result<T> {
    serde_json::from_value(Value::String(s.into())).context("选项值不合法")
}

fn output(value: impl Serialize) -> Result<()> {
    let mut out = io::stdout().lock();
    serde_json::to_writer_pretty(&mut out, &value)?;
    writeln!(out)?;
    Ok(())
}

fn password() -> Result<Zeroizing<Vec<u8>>> {
    ensure!(
        !io::stdin().is_terminal(),
        "请从密码管理器或安全管道传入口令，避免终端明文回显"
    );
    let mut value = Zeroizing::new(Vec::new());
    io::stdin()
        .lock()
        .take(1027)
        .read_until(b'\n', &mut value)?;
    while matches!(value.last(), Some(b'\r' | b'\n')) {
        value.pop();
    }
    ensure!(value.len() <= 1024, "口令过长");
    Ok(value)
}

fn execute() -> Result<()> {
    let cli = Cli::parse();
    let config = Config::new(&cli.domain, cli.data_dir)?;
    let project = cli.project.as_deref();
    if let Some(p) = project {
        validate_label(p)?;
    }
    let required = || project.context("需要显式指定 --project 项目名");
    let scope = || -> Result<Option<&str>> {
        if config.demo() {
            Ok(project)
        } else {
            Ok(Some(required()?))
        }
    };
    let check = |actual: &str| -> Result<()> {
        ensure!(scope()?.is_none_or(|p| p == actual), "不在指定项目范围内");
        Ok(())
    };
    match &cli.command {
        Command::Probe => {
            return output(
                json!({"version":env!("CARGO_PKG_VERSION"),"domain":cli.domain,"demo":config.demo(),
            "evidence":"synthetic_fixtures","providers":Provider::ALL.map(capabilities)}),
            );
        }
        Command::Restore { path } => {
            ensure!(
                cli.project.is_none(),
                "还原作用于完整知识分区，请勿设置 --project"
            );
            let count = Manager::restore_to(config, path, &password()?)?;
            return output(json!({"restored_versions":count,"restored_source_grants":0}));
        }
        Command::Mcp(McpCommand::Serve { client }) => {
            let token = Zeroizing::new(std::env::var("ASM_MCP_GRANT").context("缺少项目共享令牌")?);
            let mut server = mcp::Server::open(&config, required()?, client, &token)?;
            return server.serve(io::stdin().lock(), io::stdout().lock());
        }
        _ => {}
    }
    let mut app = Manager::open(config.clone())?;
    match cli.command {
        Command::Projects => output(
            app.counts()?
                .into_iter()
                .filter(|c| project.is_none_or(|p| p == c.project))
                .collect::<Vec<_>>(),
        ),
        Command::Doctor => {
            app.verify()?;
            output(
                json!({"domain":cli.domain,"database":app.config().file(),"sqlite":app.sqlite(),"integrity":"ok",
                "index":"FTS5","schema":SCHEMA_VERSION,"parser":PARSER_VERSION,"rules":RULE_VERSION,"demo":config.demo()}),
            )
        }
        Command::Source(command) => match command {
            SourceCommand::List => {
                let p = scope()?;
                output(
                    app.registrations()?
                        .into_iter()
                        .filter(|r| p.is_none_or(|p| r.source.project == p))
                        .collect::<Vec<_>>(),
                )
            }
            SourceCommand::Add {
                provider,
                root,
                cwd,
                profile,
                host,
                content,
            } => {
                let s = app.grant(Grant {
                    provider,
                    profile,
                    host,
                    project: required()?.into(),
                    root: std::path::absolute(root)?,
                    cwd,
                    content,
                })?;
                output(s)
            }
            SourceCommand::Revoke { id, confirm } => {
                let reg = app
                    .registrations()?
                    .into_iter()
                    .find(|s| s.source.id == id)
                    .context("来源不存在")?;
                check(&reg.source.project)?;
                if !confirm {
                    return output(
                        json!({"preview":reg,"effect":"撤销读取及项目共享，清除来源索引，保留已采纳的知识。附加 --confirm 才生效。"}),
                    );
                }
                output(json!({"purged_projections":app.revoke(&id)?,"source_files_changed":0}))
            }
        },
        Command::Index(IndexCommand::Refresh { full }) => output(app.refresh(scope()?, full)?),
        Command::Search(s) => {
            let hits = app.search(&Filter {
                project: scope()?.map(str::to_owned),
                query: s.query,
                provider: s.provider,
                archive: s.archive.as_deref().map(parse).transpose()?,
                review: s.state.as_deref().map(parse).transpose()?,
                class: s.class.as_deref().map(parse).transpose()?,
                tag: s.tag,
                since: s.since,
                until: s.until,
                include_hidden: s.include_hidden,
                only_duplicates: s.duplicates,
                only_suggestions: s.suggestions,
                offset: s.offset,
                limit: s.limit.into(),
                session_id: None,
            })?;
            let list:Vec<Value>=hits.into_iter().map(|h|{
                let c=h.card;
                json!({"id":c.id(),"project":c.head.project,"provider":c.head.key.agent,"title":c.head.title,
                    "time":date_time(c.head.updated),"updated":c.head.updated,"original_type":c.head.native_kind,
                    "native_archive":c.head.archive,"activity":c.head.activity,"coverage":c.head.coverage,
                    "review":c.review,"class":c.assessment.class,"score":c.assessment.score,"suggestion":c.assessment.suggested,
                    "tags":c.tags,"duplicate_of":c.duplicate_of,"children":c.children,"assets":c.knowledge_count,
                    "snippet":h.snippet,"reference":h.evidence})
            }).collect();
            output(list)
        }
        Command::Show { id, read_source } => {
            check(&app.card(&id)?.head.project)?;
            if read_source {
                let record = app.read_source(&id)?;
                let anchors = record
                    .messages
                    .iter()
                    .map(|m| json!({"line":m.number,"reference":m.reference(&id)}))
                    .collect::<Vec<_>>();
                return output(json!({"id":id,"record":record,"anchors":anchors,"ephemeral":true}));
            }
            let d = app.detail(&id)?;
            let anchors = d
                .messages
                .iter()
                .map(|m| json!({"line":m.number,"reference":m.reference(&id)}))
                .collect::<Vec<_>>();
            output(json!({"id":id,"detail":d,"anchors":anchors}))
        }
        Command::Evidence(EvidenceCommand::Show { reference }) => {
            let ev = app.evidence_in(&reference, scope()?)?;
            output(ev)
        }
        Command::Cancel { confirmation } => output(json!({"cancelled":app.cancel(&confirmation)?})),
        Command::Review(r) => {
            for id in &r.ids {
                check(&app.card(id)?.head.project)?;
            }
            let value = || r.value.clone().context("请通过 --value 指定值");
            let action = match r.action.as_str() {
                "keep" => Action::Keep,
                "reviewed" => Action::Reviewed,
                "pending" => Action::Pending,
                "hide" => Action::Hide,
                "archive" => Action::Archive,
                "restore" => Action::Restore,
                "tag" => Action::AddTag(value()?),
                "untag" => Action::RemoveTag(value()?),
                "class" => {
                    let v = value()?;
                    Action::Class(if v == "auto" { None } else { Some(parse(&v)?) })
                }
                "native-archive" => Action::NativeArchive,
                "native-unarchive" => Action::NativeUnarchive,
                "native-delete" => Action::NativeDelete,
                _ => bail!("未知动作"),
            };
            if let Some(token) = r.confirm {
                let native = action.native();
                app.confirm_checked(
                    &r.ids,
                    action,
                    &token,
                    r.value.as_deref().unwrap_or_default(),
                )?;
                if native {
                    output(json!({"changed":1,"native_result":"verified"}))
                } else {
                    output(json!({"changed":r.ids.len(),"source_files_changed":0}))
                }
            } else {
                output(app.preview(&r.ids, action)?)
            }
        }
        Command::Knowledge(k) => match k {
            Knowledge::List { query, offset } => {
                output(app.assets(scope()?, &query, offset, 100)?)
            }
            Knowledge::Adopt {
                reference,
                kind,
                body,
                session,
            } => {
                if let Some(id) = session {
                    check(&app.card(&id)?.head.project)?;
                    return output(app.adopt_for(&id, &reference, kind, &body)?);
                }
                app.evidence_in(&reference, scope()?)?;
                output(app.adopt(&reference, kind, &body)?)
            }
            Knowledge::Revise { id, version, body } => {
                check(&app.asset(&id)?.project)?;
                output(app.revise(&id, version, &body)?)
            }
            Knowledge::History { id } => {
                check(&app.asset(&id)?.project)?;
                output(app.versions(&id)?)
            }
        },
        Command::Export {
            path,
            quotes,
            confirm,
        } => {
            if let Some(digest) = confirm {
                output(
                    json!({"exported":app.export(required()?,&path,quotes,&digest)?,"path":path}),
                )
            } else {
                output(app.preview_export(required()?, &path, quotes)?)
            }
        }
        Command::Backup { path } => {
            ensure!(
                cli.project.is_none(),
                "备份包含整个知识分区，请勿设置 --project"
            );
            output(json!({"saved_versions":app.backup(&path,&password()?)?,"path":path}))
        }
        Command::Mcp(McpCommand::Grant {
            client,
            minutes,
            quotes,
            allow_sharing,
        }) => {
            ensure!(allow_sharing, "需要 --allow-sharing");
            output(
                json!({"token":app.grant_share(required()?,&client,minutes,quotes)?,"minutes":minutes,"quotes":quotes}),
            )
        }
        Command::Mcp(McpCommand::Revoke { client }) => {
            app.revoke_share(required()?, &client)?;
            output(json!({"revoked":true}))
        }
        Command::Audit { limit } => output(app.history(limit)?),
        _ => unreachable!(),
    }
}

fn main() {
    if let Err(e) = execute() {
        if e.downcast_ref::<io::Error>()
            .is_some_and(|e| e.kind() == io::ErrorKind::BrokenPipe)
        {
            return;
        }
        eprintln!("LoreTrail · 知迹 · {e:#}");
        std::process::exit(1);
    }
}
