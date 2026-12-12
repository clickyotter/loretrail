use super::*;
fn note(s: impl Into<SharedString>) -> Div {
    text(s, 13., colors().body)
}
impl Dashboard {
    pub(in crate::dashboard) fn ai_view(
        &self,
        page: AiPage,
        cx: &mut Context<Self>,
    ) -> (Div, &'static str, Option<&'static str>) {
        let mut body = col().gap(px(13.)).flex_shrink_0();
        let (title, confirm) = match page {
            AiPage::Welcome | AiPage::Setup => {
                if page == AiPage::Welcome {
                    body=body.child(row().gap(px(14.)).child(col().flex_1().gap(px(7.))
                        .child(heading("spark","从本机会话开始，按需开启 AI"))
                        .child(note("默认只保留元数据，空闲时每 45 秒检查一次已知目录。可在「数据来源」暂停。关闭引导即可使用本地规则。")))
                        .when(colors().orbit,|s|s.child(book(150.))));
                }
                if self.model.active.is_some() {
                    body=body.child(card()
                        .child(heading("spark",self.model.label()))
                        .child(note(self.model.runner().and_then(|r|r.target()).unwrap_or_else(|e|e.to_string())))
                        .child(meta(if self.model.key.is_empty(){"未载入 API 密钥 · 可使用本地免密服务或工具账号"}else{"密钥已载入 · 不显示明文"}))
                        .child(note("测试仅发送固定的 OK 请求，可能产生费用。启用后在会话详情点「AI 提炼」，或勾选同项目（自动发现时为同渠道）的 1–5 条会话点「AI 复查」。"))
                        .child(row().gap(px(12.)).flex_wrap()
                            .child(button("ai-probe","测试连接",event(AiCmd::Probe),true,cx))
                            .child(link("ai-off","停用并清除配置",event(AiCmd::Disable),cx)))
                        .child(meta("停用会清除本次密钥和结果。已存系统密钥请在对应协议中单独移除。")));
                }
                if !self.analysis.reports.is_empty() {
                    body = body.child(
                        row()
                            .gap(px(12.))
                            .child(button(
                                "reports",
                                "查看上次分析",
                                event(AiCmd::Results),
                                false,
                                cx,
                            ))
                            .child(link("forget-result", "清除结果", event(AiCmd::Clear), cx)),
                    );
                }
                body=body.child(heading("source","使用已安装的编程助手"))
                    .child(note("只检查可执行文件位置，不读取账号或登录凭据。选择可信路径。工具可能把片段发送至自己的服务商并计费。"));
                if self.model.tools.is_empty() {
                    body = body.child(meta("未找到受支持的原生 CLI。可选择下面的模型接口。"));
                }
                for (i, t) in self.model.tools.iter().enumerate() {
                    body = body.child(
                        row()
                            .gap(px(10.))
                            .child(button(
                                format!("cli-{i}"),
                                t.cli.label(),
                                event(AiCmd::Select(t.cli)),
                                false,
                                cx,
                            ))
                            .child(
                                text(t.path.display().to_string(), 12., colors().muted)
                                    .min_w_0()
                                    .flex_1(),
                            ),
                    );
                }
                let sources = self
                    .registrations
                    .iter()
                    .map(|r| r.source.provider.label())
                    .collect::<BTreeSet<_>>()
                    .into_iter()
                    .collect::<Vec<_>>();
                if !sources.is_empty() {
                    body = body.child(note(format!(
                        "已接入历史 · {}。会话来源与推理服务相互独立。",
                        sources.join("、")
                    )));
                }
                body=body.child(rule()).child(heading("spark","使用 API 或本地模型"))
                    .child(note("每个分区独立配置。Ollama 可连接本机服务。DeepSeek 预设使用 OpenAI Chat 协议。"));
                let mut protocols = row().gap(px(7.)).flex_wrap();
                for (i, p) in Protocol::ALL.into_iter().enumerate() {
                    protocols = protocols.child(button(
                        format!("protocol-{i}"),
                        p.label(),
                        event(AiCmd::Form(p)),
                        false,
                        cx,
                    ));
                }
                body=body.child(protocols.child(button("deepseek","DeepSeek",event(AiCmd::DeepSeek),false,cx)))
                    .child(note("不会自动向模型提交历史。使用 AI 前请确认内容可分享，并核对服务商的数据保留政策。"));
                (
                    if page == AiPage::Welcome {
                        "欢迎使用知迹"
                    } else {
                        "AI 助手 · 当前分区"
                    },
                    None,
                )
            }
            AiPage::Form(p) => {
                body=body.child(row().gap(px(10.)).child(link("ai-all","返回服务列表",event(AiCmd::Setup),cx)).child(badge(p.label(),colors().base.accent,colors().base.tint)))
                    .child(self.field_row(0,"服务地址 · 基础路径或完整接口地址",false,cx))
                    .child(self.field_row(1,"模型 ID · 以服务商实际可用模型为准",false,cx))
                    .child(self.field_row(2,"API Key · 可粘贴，仅在输入时使用遮罩",false,cx))
                    .child(note("地址和模型名称会保存在本分区。请勿在地址或模板内填写密钥。留空并保存会清空本次密钥。"));
                if p == Protocol::Custom {
                    body = body
                        .child(self.field_row(
                            3,
                            "JSON 模板 · $prompt 和 $model 须为完整的字符串值",
                            false,
                            cx,
                        ))
                        .child(self.field_row(4, "返回文字的 JSON Pointer", false, cx))
                        .child(self.field_row(
                            5,
                            "认证 · Bearer / x-api-key / api-key / x-goog-api-key / Authorization",
                            false,
                            cx,
                        ));
                }
                body=body.child(row().gap(px(9.)).flex_wrap()
                    .child(chip("remember","保存到系统凭据库",self.model.remember,event(AiCmd::Remember),cx))
                    .child(link("restore-key","使用已存密钥",event(AiCmd::Restore),cx))
                    .child(link("forget-key","移除已存密钥",event(AiCmd::Forget),cx)))
                    .child(note("默认只在本次运行中使用。系统凭据按分区、协议、模型和地址隔离。下次打开对应配置点「使用已存密钥」。"));
                ("连接模型", Some("保存配置"))
            }
            AiPage::Working => {
                body=body.child(heading("clock","正在处理，请稍候…"))
                    .child(note("可以关闭窗口停止等待。已发送的请求可能仍会在服务端运行并计费。迟到的结果将被丢弃。"));
                ("AI 助手", None)
            }
            AiPage::Error => {
                body = body
                    .child(note(
                        "没有保存知识或执行清理。请核对服务配置、来源授权和记录完整性后重试。",
                    ))
                    .child(
                        row()
                            .gap(px(10.))
                            .child(button(
                                "settings",
                                "检查模型",
                                event(AiCmd::Setup),
                                false,
                                cx,
                            ))
                            .child(button(
                                "sources",
                                "数据来源",
                                event(AiCmd::Sources),
                                false,
                                cx,
                            )),
                    );
                ("无法完成分析", None)
            }
            AiPage::Preview => {
                body=body.child(heading("shield","核对发送范围"))
                    .child(note(self.model.runner().and_then(|r|r.target()).unwrap_or_else(|e|e.to_string())))
                    .child(note("仅发送下方片段、顺序号、发言角色与内置审阅指令。标题只在此处展示。未选取工具输出，长消息会截断。自动脱敏可能遗漏敏感信息，请逐条检查。"))
                    .child(meta(format!("共 {} 条会话 · {} 条片段 · 按次确认，可能计费",self.analysis.samples.len(),self.analysis.samples.iter().map(|s|s.lines.len()).sum::<usize>())));
                if self.analysis.samples.len() > 1
                    && self
                        .analysis
                        .samples
                        .iter()
                        .any(|s| s.card.head.key.profile.starts_with("device-"))
                {
                    body = body.child(note("本机发现按渠道分组，同一渠道可能含多个项目。此批会一并发送，请勿混合公司和个人资料。"));
                }
                for (i, s) in self.analysis.samples.iter().enumerate() {
                    body = body
                        .child(bold(
                            format!(
                                "{} · {} · {}",
                                i + 1,
                                s.card.head.key.agent.label(),
                                clip(&s.card.head.title, 55)
                            ),
                            14.,
                            colors().base.ink,
                        ))
                        .child(meta(format!(
                            "选取最近 {} 条可用消息，另有 {} 条未选取",
                            s.lines.len(),
                            s.omitted
                        )));
                    for (j, line) in s.lines.iter().enumerate() {
                        body = body.child(
                            card()
                                .child(
                                    row()
                                        .child(meta(format!(
                                            "片段 {} · {} · 记录 {}",
                                            j + 1,
                                            line.role.label(),
                                            line.n
                                        )))
                                        .child(spacer())
                                        .when(s.lines.len() > 1, |s| {
                                            s.child(link(
                                                format!("omit-{i}-{j}"),
                                                "排除此条",
                                                event(AiCmd::Exclude(i, j)),
                                                cx,
                                            ))
                                        }),
                                )
                                .child(note(line.text.clone())),
                        );
                    }
                }
                (
                    if self.analysis.cleanup {
                        "清理复查 · 发送预览"
                    } else {
                        "提炼知识 · 发送预览"
                    },
                    Some("确认发送并分析"),
                )
            }
            AiPage::Results => {
                body = body.child(note(format!(
                    "{} · 只审阅已选片段。AI 结论可能有误，请对照来源。结果只保留在当前窗口。",
                    self.model.label()
                )));
                for (i, (r, sample)) in self
                    .analysis
                    .reports
                    .iter()
                    .zip(&self.analysis.samples)
                    .enumerate()
                {
                    let mut c = card()
                        .child(heading("spark", clip(&sample.card.head.title, 54)))
                        .child(note(r.summary.clone()))
                        .child(bold(r.advice.label(), 14., colors().base.accent))
                        .child(note(r.reason.clone()));
                    if r.advice == Advice::Archive {
                        c = if ai::may_archive(&sample.card) {
                            c.child(row().child(button(
                                format!("ai-archive-{i}"),
                                "预览本地归档",
                                event(AiCmd::Archive(i)),
                                false,
                                cx,
                            )))
                        } else {
                            c.child(meta("本地规则保护此会话，不提供 AI 归档入口。"))
                        };
                    }
                    for (j, item) in r.knowledge.iter().enumerate() {
                        let line = &sample.lines[item.evidence - 1];
                        c = c
                            .child(rule())
                            .child(
                                row()
                                    .gap(px(9.))
                                    .child(badge(
                                        item.kind.label(),
                                        colors().base.accent,
                                        colors().base.tint,
                                    ))
                                    .child(meta(format!("{} · 记录 {}", line.role.label(), line.n)))
                                    .child(spacer())
                                    .child(link(
                                        format!("ai-adopt-{i}-{j}"),
                                        "核对并采纳",
                                        event(AiCmd::Draft(i, j)),
                                        cx,
                                    )),
                            )
                            .child(note(item.body.clone()))
                            .child(text(
                                format!("原话 · {}", clip(&line.text, 210)),
                                12.5,
                                colors().muted,
                            ));
                    }
                    body = body.child(c);
                }
                body = body.child(link("discard", "清除本次结果", event(AiCmd::Clear), cx));
                ("AI 审阅 · 待核实", None)
            }
        };
        (body, title, confirm)
    }
}
