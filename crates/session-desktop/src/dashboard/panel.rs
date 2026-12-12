use super::*;

impl Dashboard {
    pub(super) fn session(&self, cx: &mut Context<Self>) -> Div {
        let Some(d) = &self.detail else {
            if self.registrations.is_empty() {
                return col()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .gap(px(14.))
                    .px(px(16.))
                    .text_center()
                    .when(colors().orbit, |s| s.child(book(216.)))
                    .child(bold(
                        if self.busy.is_some() {
                            "正在扫描本机会话…"
                        } else if self.device() {
                            "未找到可读取的会话目录"
                        } else {
                            "还没有登记来源"
                        },
                        18.,
                        colors().base.ink,
                    ))
                    .child(text(
                        if self.device() {
                            "仅检查本机已知路径，其他位置可在数据来源中添加。"
                        } else {
                            "先选定客户端、日志文件夹和项目，再按需刷新。"
                        },
                        13.,
                        colors().muted,
                    ))
                    .child(button(
                        "enroll",
                        "管理数据来源",
                        Ui::Navigate(View::Sources),
                        true,
                        cx,
                    ));
            }
            if self.view == View::Suggestions && self.phrase.is_empty() {
                return col().flex_1().justify_center().p(px(24.)).gap(px(15.))
                    .child(heading("shield","当前没有低风险清理建议"))
                    .child(text("完整空记录和较早的短期闲聊才可能入选。仅元数据、活动中、含任务或知识引用的记录不会入选。",13.,colors().body))
                    .child(row().gap(px(8.)).child(button("old-review","复查旧会话",Ui::Navigate(View::Aged),false,cx))
                        .child(button("check-duplicate","对照重复记录",Ui::Navigate(View::Duplicates),false,cx)))
                    .child(link("manage-review","管理正文检索授权",Ui::Navigate(View::Sources),cx));
            }
            return col()
                .flex_1()
                .items_center()
                .justify_center()
                .gap(px(14.))
                .p(px(16.))
                .text_center()
                .when(colors().orbit, |s| s.child(book(190.)))
                .child(bold("没有符合条件的会话", 17., colors().base.ink))
                .child(text(
                    "可以切换项目、调整筛选，或刷新已授权的数据来源。",
                    13.,
                    colors().muted,
                ))
                .child(button(
                    "reset-empty",
                    "清除筛选和搜索",
                    Ui::Reset,
                    false,
                    cx,
                ));
        };
        let c = &d.card;
        let h = &c.head;
        let p = h.key.agent;
        let pad = if self.small { 15. } else { 24. };
        let recovery = matches!(c.review, ReviewState::Hidden | ReviewState::LocalArchive);
        let illustrated = self.wide_detail && colors().orbit;
        let head = col()
            .relative()
            .overflow_hidden()
            .when(illustrated, |s| {
                s.child(div().absolute().top(px(3.)).right(px(9.)).child(book(223.)))
                    .pr(px(232.))
            })
            .flex_shrink_0()
            .pl(px(pad))
            .when(!illustrated, |s| s.pr(px(pad)))
            .pt(px(if self.small { 13. } else { 17. }))
            .gap(px(if self.small { 7. } else { 9. }))
            .bg(if illustrated {
                // Reach the book's dark background before its left edge, even at 550 px.
                gpui::linear_gradient(
                    90.,
                    gpui::linear_color_stop(rgb(colors().base.surface), 0.),
                    gpui::linear_color_stop(rgb(0x01030d), 0.56),
                )
            } else {
                wash(colors().base.surface, colors().base.canvas)
            })
            .border_b_1()
            .border_color(rgb(colors().base.border))
            .child(
                row()
                    .gap(px(8.))
                    .child(provider_mark(p))
                    .child(meta(p.label()))
                    .child(text(" / ", 12., colors().sub))
                    .child(text(h.project.clone(), 12.5, colors().body).truncate())
                    .child(text("·", 12., colors().sub))
                    .child(meta(date_time(h.updated)).flex_shrink_0()),
            )
            .child(
                bold(
                    h.title.clone(),
                    if self.small { 18. } else { 22. },
                    colors().base.ink,
                )
                .truncate(),
            )
            .child(
                row()
                    .gap(px(6.))
                    .flex_wrap()
                    .child(class_badge(c.assessment.class))
                    .child(badge(
                        c.review.label(),
                        if c.review == ReviewState::Keep {
                            colors().base.accent
                        } else {
                            colors().muted
                        },
                        if c.review == ReviewState::Keep {
                            colors().base.tint
                        } else {
                            colors().base.canvas
                        },
                    ))
                    .child(badge(
                        format!("原生 · {}", h.archive.label()),
                        colors().muted,
                        colors().base.canvas,
                    ))
                    .when(h.coverage != Coverage::Fresh, |s| {
                        s.child(badge(
                            if d.ephemeral {
                                "临时查看"
                            } else {
                                h.coverage.label()
                            },
                            colors().amber,
                            colors().warm,
                        ))
                    })
                    .when(h.activity == Activity::Running, |s| {
                        s.child(badge("回合未结束", colors().amber, colors().warm))
                    })
                    .children(c.tags.iter().take(3).map(|tag| {
                        badge(format!("#{tag}"), colors().base.accent, colors().base.tint)
                    })),
            )
            .child(
                row().gap(px(16.)).h(px(39.)).children(
                    [
                        (Section::Summary, "概览".to_owned()),
                        (Section::Messages, format!("消息证据  {}", d.messages.len())),
                        (
                            Section::Links,
                            format!(
                                "关联  {}",
                                d.children.len()
                                    + d.related.len()
                                    + usize::from(d.parent.is_some())
                            ),
                        ),
                    ]
                    .into_iter()
                    .enumerate()
                    .map(|(i, (section, title))| {
                        let on = self.section == section;
                        press(format!("section-{i}"), Ui::Section(section), cx)
                            .h_full()
                            .px(px(2.))
                            .border_b_2()
                            .border_color(if on {
                                rgb(colors().base.accent)
                            } else {
                                rgba(0)
                            })
                            .hover(|s| s.border_color(rgb(colors().base.accent)))
                            .gap(px(6.))
                            .child(icon(
                                ["overview", "inbox", "branch"][i],
                                15.,
                                if on {
                                    colors().base.accent
                                } else {
                                    colors().muted
                                },
                            ))
                            .child(bold(
                                title,
                                13.,
                                if on {
                                    colors().base.accent
                                } else {
                                    colors().muted
                                },
                            ))
                    }),
                ),
            );
        let mut body = col()
            .id("panel")
            .track_scroll(&self.panel_scroll)
            .flex_1()
            .overflow_y_scroll()
            .p(px(if self.small { 12. } else { 19. }))
            .gap(px(14.));
        match self.section {
            Section::Summary => body = body.children(self.summary(d, cx)),
            Section::Messages => {
                if d.can_read_once && !d.ephemeral {
                    body=body.child(card().child(heading("clock","正文未缓存"))
                        .child(text("点下方按钮可临时读取这一条，离开后不保留完整消息。检索或采纳前请在数据来源中确认正文授权。",13.,colors().body))
                        .child(row().child(button("read-once","临时读取此会话",Ui::ReadOnce,true,cx))));
                } else if d.ephemeral && d.preview_only {
                    body = body.child(
                        card()
                            .child(text(
                                "仅临时查看这条会话。保存知识或搜索正文前，请先核对目录范围。",
                                13.,
                                colors().body,
                            ))
                            .child(
                                row()
                                    .gap(px(14.))
                                    .child(link("reload-preview", "重新读取", Ui::ReadOnce, cx))
                                    .child(link(
                                        "source-permissions",
                                        "管理正文检索授权",
                                        Ui::Navigate(View::Sources),
                                        cx,
                                    )),
                            ),
                    );
                } else if d.messages.is_empty() {
                    body = body.child(empty(
                        "inbox",
                        "暂无可展示的正文",
                        "该来源只提供元数据、超出正文缓存期限，或没有可识别的消息。",
                    ));
                }
                let id = c.id();
                for msg in d
                    .messages
                    .iter()
                    .skip(self.message_page * MESSAGES)
                    .take(MESSAGES)
                {
                    let reference = msg.reference(&id);
                    let selected = self.anchor.as_ref() == Some(&reference);
                    let kind = d
                        .candidates
                        .iter()
                        .find(|v| v.reference == reference)
                        .map(|v| v.kind)
                        .unwrap_or(AssetKind::Fact);
                    body = body.child(
                        card()
                            .when(selected, |s| {
                                s.bg(rgb(colors().base.tint))
                                    .border_color(rgb(colors().base.accent))
                            })
                            .child(
                                row()
                                    .gap(px(8.))
                                    .child(badge(
                                        msg.role.label(),
                                        if msg.role == Role::User {
                                            colors().base.accent
                                        } else {
                                            colors().base.blue
                                        },
                                        if msg.role == Role::User {
                                            colors().base.tint
                                        } else {
                                            colors().sky
                                        },
                                    ))
                                    .child(meta(format!("记录 {}", msg.number)))
                                    .child(spacer())
                                    .child(meta(short_time(msg.timestamp))),
                            )
                            .child(text(msg.text.clone(), 14., colors().body))
                            .when(msg.clipped, |s| {
                                s.child(text(
                                    "已截取正文前段。回查时会核对完整脱敏内容的摘要。",
                                    12.,
                                    colors().amber,
                                ))
                            })
                            .child(
                                row()
                                    .gap(px(8.))
                                    .when(!d.preview_only, |s| {
                                        s.child(link(
                                            format!("inspect-{}", msg.number),
                                            "核对来源",
                                            Ui::Inspect(reference.clone()),
                                            cx,
                                        ))
                                    })
                                    .child(link(
                                        format!("copy-{}", msg.number),
                                        "复制锚点",
                                        Ui::Copy(reference.clone()),
                                        cx,
                                    ))
                                    .child(spacer())
                                    .when(
                                        msg.role != Role::Tool
                                            && !d.preview_only
                                            && (h.coverage == Coverage::Fresh || d.ephemeral)
                                            && !msg.text.contains("[敏感内容已省略]"),
                                        |s| {
                                            s.child(link(
                                                format!("draft-{}", msg.number),
                                                "采纳为知识",
                                                Ui::Draft(reference, kind),
                                                cx,
                                            ))
                                        },
                                    ),
                            ),
                    );
                }
                if d.messages.len() > MESSAGES {
                    body = body.child(
                        row()
                            .gap(px(12.))
                            .justify_center()
                            .flex_shrink_0()
                            .when(self.message_page > 0, |s| {
                                s.child(link("prev-msg", "上一页", Ui::MessagePage(false), cx))
                            })
                            .child(meta(format!(
                                "{} / {}",
                                self.message_page + 1,
                                d.messages.len().div_ceil(MESSAGES)
                            )))
                            .when((self.message_page + 1) * MESSAGES < d.messages.len(), |s| {
                                s.child(link("next-msg", "下一页", Ui::MessagePage(true), cx))
                            }),
                    );
                }
            }
            Section::Links => body = body.children(self.relations(d, cx)),
        }
        let mut footer = row()
            .h(px(61.))
            .flex_shrink_0()
            .gap(px(8.))
            .px(px(pad))
            .bg(rgb(colors().base.surface))
            .border_t_1()
            .border_color(rgb(colors().base.border));
        if !self.checks.is_empty() {
            footer = footer
                .child(meta("批量操作只影响已勾选的条目"))
                .child(spacer())
                .child(link("footer-uncheck", "退出多选", Ui::ClearChecks, cx));
        } else {
            footer = footer
                .child(button("more", "更多", Ui::More, false, cx))
                .child(spacer());
            if recovery {
                footer = footer.child(button(
                    "restore-view",
                    "恢复展示",
                    Ui::Review(ReviewAction::Restore),
                    true,
                    cx,
                ));
            } else if c.review == ReviewState::Keep {
                footer = footer.child(button(
                    "unlock",
                    "转回待审阅",
                    Ui::Review(ReviewAction::Pending),
                    false,
                    cx,
                ));
            } else {
                let (label, op) = if c.review == ReviewState::Reviewed {
                    ("待审阅", ReviewAction::Pending)
                } else {
                    ("已审阅", ReviewAction::Reviewed)
                };
                footer = footer
                    .child(button("mark", label, Ui::Review(op), false, cx))
                    .child(button(
                        "local-archive",
                        "本地归档",
                        Ui::Review(ReviewAction::Archive),
                        false,
                        cx,
                    ))
                    .child(button(
                        "protect",
                        "保留",
                        Ui::Review(ReviewAction::Keep),
                        true,
                        cx,
                    ));
            }
        }
        col()
            .flex_1()
            .h_full()
            .overflow_hidden()
            .child(head)
            .child(body)
            .child(footer)
    }

    fn summary(&self, d: &Detail, cx: &mut Context<Self>) -> Vec<Div> {
        let c = &d.card;
        let a = &c.assessment;
        let id = c.id();
        let mut value = card()
            .p(px(if self.small { 13. } else { 16. }))
            .bg(wash(
                colors().base.surface,
                crate::themes::mix(colors().base.tint, colors().base.surface, 105),
            ))
            .child(
                row()
                    .gap(px(if self.small { 10. } else { 16. }))
                    .child(score_dial(a.score))
                    .child(
                        col()
                            .gap(px(4.))
                            .flex_1()
                            .child(
                                row()
                                    .gap(px(10.))
                                    .flex_wrap()
                                    .child(bold("保留价值", 16., colors().base.ink))
                                    .child(badge(
                                        a.suggested.clone(),
                                        if a.protected {
                                            colors().base.accent
                                        } else {
                                            colors().body
                                        },
                                        if a.protected {
                                            colors().base.tint
                                        } else {
                                            colors().base.canvas
                                        },
                                    )),
                            )
                            .child(text(
                                format!("满分 100   ·   规则置信度 {}", a.confidence),
                                12.,
                                colors().muted,
                            )),
                    )
                    .child(
                        press("score-reasons", Ui::ToggleReasons, cx)
                            .gap(px(5.))
                            .rounded(px(7.))
                            .px(px(8.))
                            .h(px(32.))
                            .flex_shrink_0()
                            .hover(|s| s.bg(rgb(colors().base.tint)))
                            .child(text(
                                if self.show_reasons {
                                    "收起依据".to_owned()
                                } else {
                                    format!("评分依据  {}", a.reasons.len())
                                },
                                12.5,
                                colors().base.accent,
                            ))
                            .child(icon(
                                if self.show_reasons { "up" } else { "down" },
                                14.,
                                colors().base.accent,
                            )),
                    ),
            );
        if self.show_reasons {
            value = value.child(rule());
            for (i, r) in a.reasons.iter().enumerate() {
                let anchor = r.line.and_then(|n| {
                    d.messages
                        .iter()
                        .find(|m| m.number == n)
                        .map(|m| m.reference(&id))
                });
                value = value.child(
                    row()
                        .gap(px(8.))
                        .child(div().size(px(5.)).rounded_full().bg(rgb(if r.points >= 0 {
                            colors().base.accent
                        } else {
                            colors().amber
                        })))
                        .child(text(r.note.clone(), 13., colors().body).flex_1())
                        .when_some(anchor, |s, reference| {
                            s.child(link(
                                format!("reason-{i}"),
                                format!("记录 {}", r.line.unwrap_or(0)),
                                Ui::OpenSession(id.clone(), Some(reference)),
                                cx,
                            ))
                        })
                        .when(r.points != 0, |s| {
                            s.child(bold(
                                format!("{:+}", r.points),
                                13.,
                                if r.points > 0 {
                                    colors().base.accent
                                } else {
                                    colors().amber
                                },
                            ))
                        }),
                );
            }
            if a.reasons.is_empty() {
                value = value.child(text(
                    "暂未出现明确的价值信号，建议结合工作目标判断。",
                    13.,
                    colors().muted,
                ));
            }
            value = value.child(row().justify_end().child(link(
                "adjust-class",
                "调整分类",
                Ui::More,
                cx,
            )));
        }
        let mut knowledge = card().child(
            row()
                .gap(px(8.))
                .child(
                    row()
                        .gap(px(8.))
                        .child(icon("book", 18., colors().base.accent))
                        .child(bold("知识候选", 15., colors().base.ink)),
                )
                .child(badge(
                    format!("{}", d.candidates.len()),
                    colors().base.accent,
                    colors().base.tint,
                ))
                .child(spacer())
                .child(
                    press("ai-distill", Ui::Ai(AiCmd::Review(false)), cx)
                        .gap(px(7.))
                        .rounded(px(8.))
                        .h(px(30.))
                        .px(px(11.))
                        .bg(rgb(colors().lavender))
                        .hover(|s| s.bg(rgb(colors().hover)))
                        .child(icon("spark", 16., colors().base.violet))
                        .child(bold("AI 提炼", 12.5, colors().base.violet)),
                ),
        );
        if d.can_read_once && !d.ephemeral {
            knowledge = knowledge
                .child(text(
                    "正文未缓存。可临时查看这条会话，或在数据来源中开启近期正文检索。",
                    13.,
                    colors().muted,
                ))
                .child(row().child(button(
                    "temp-read",
                    "临时读取此会话",
                    Ui::ReadOnce,
                    false,
                    cx,
                )));
        } else if d.preview_only {
            knowledge = knowledge
                .child(text(
                    "临时查看不会建立正文索引。保存知识前，请先核对目录范围。",
                    13.,
                    colors().muted,
                ))
                .child(row().child(link(
                    "summary-permissions",
                    "管理正文检索授权",
                    Ui::Navigate(View::Sources),
                    cx,
                )));
        } else if d.candidates.is_empty() {
            knowledge = knowledge
                .child(text(
                    "没有匹配的规则。可从消息证据中选择原话，手动保存为知识。",
                    13.,
                    colors().muted,
                ))
                .child(row().child(link(
                    "view-msg",
                    "查看消息证据",
                    Ui::Section(Section::Messages),
                    cx,
                )));
        }
        for (i, k) in d.candidates.iter().enumerate() {
            knowledge = knowledge
                .child(rule())
                .child(
                    row()
                        .gap(px(8.))
                        .child(badge(k.kind.label(), colors().base.blue, colors().sky))
                        .child(link(
                            format!("candidate-line-{i}"),
                            format!("记录 {}", k.number),
                            Ui::OpenSession(id.clone(), Some(k.reference.clone())),
                            cx,
                        ))
                        .child(spacer())
                        .child(link(
                            format!("save-{i}"),
                            "核对并采纳",
                            Ui::Draft(k.reference.clone(), k.kind),
                            cx,
                        )),
                )
                .child(
                    text(clip(&k.body, 170), 14., colors().body)
                        .pl(px(11.))
                        .mb(px(3.))
                        .border_l_2()
                        .border_color(rgb(colors().base.border)),
                );
        }
        let source = card()
            .child(heading("source", "来源与覆盖"))
            .child(
                row()
                    .gap(px(8.))
                    .flex_wrap()
                    .child(badge(
                        c.head.native_kind.clone(),
                        colors().muted,
                        colors().base.canvas,
                    ))
                    .child(badge(
                        c.head.coverage.label(),
                        colors().muted,
                        colors().base.canvas,
                    ))
                    .child(badge(
                        c.head.activity.label(),
                        colors().muted,
                        colors().base.canvas,
                    )),
            )
            .child(text(
                format!(
                    "{} 条可见消息，{} 项读取异常。只读索引不代表客户端实时在线状态。",
                    c.head.message_count, c.head.issues
                ),
                12.,
                colors().muted,
            ))
            .child(
                row()
                    .child(link("copy-id", "复制会话 ID", Ui::Copy(id), cx))
                    .child(spacer())
                    .child(link("edit-tags", "加标签", Ui::Tag, cx)),
            );
        vec![value, knowledge, source]
    }

    fn relations(&self, d: &Detail, cx: &mut Context<Self>) -> Vec<Div> {
        let mut tree = card().child(heading("link", "父子与分支"));
        if d.parent.is_none() && d.children.is_empty() {
            tree = tree.child(text("没有找到可识别的父子关系。", 13., colors().muted));
        }
        for (i, related) in d.parent.iter().chain(d.children.iter()).enumerate() {
            let label = if d.parent.as_ref() == Some(related) {
                "上级会话"
            } else {
                "子会话或分支"
            };
            tree = if let Ok(other) = self.app.card(related) {
                tree.child(
                    row()
                        .gap(px(8.))
                        .child(badge(label, colors().muted, colors().base.canvas))
                        .child(
                            text(other.head.title, 13., colors().body)
                                .flex_1()
                                .truncate(),
                        )
                        .child(link(
                            format!("relation-{i}"),
                            "打开",
                            Ui::OpenSession(related.clone(), None),
                            cx,
                        )),
                )
            } else {
                tree.child(text(
                    format!("{label}不在可用的授权范围内"),
                    13.,
                    colors().muted,
                ))
            };
        }
        let mut similar = card().child(heading("copy", "相似与重复")).child(text(
            "仅对比同项目近期标题、标签和标识符。内容一致的会话也各自保留证据。",
            12.,
            colors().muted,
        ));
        if d.related.is_empty() {
            similar = similar.child(meta("没有找到相近会话"));
        }
        for (i, r) in d.related.iter().enumerate() {
            let same = d.card.head.duplicate_digest.is_some()
                && self
                    .app
                    .card(&r.id)
                    .ok()
                    .is_some_and(|c| c.head.duplicate_digest == d.card.head.duplicate_digest);
            let label = if same {
                "文本一致".into()
            } else {
                format!("相似 {:.0}%", r.similarity * 100.)
            };
            similar = similar.child(
                row()
                    .gap(px(8.))
                    .child(badge(label, colors().base.accent, colors().base.tint))
                    .child(
                        text(r.title.clone(), 13., colors().body)
                            .flex_1()
                            .truncate(),
                    )
                    .child(link(
                        format!("related-{i}"),
                        "打开",
                        Ui::OpenSession(r.id.clone(), None),
                        cx,
                    )),
            );
        }
        vec![tree, similar]
    }

    pub(super) fn knowledge(&self, cx: &mut Context<Self>) -> Div {
        let Some(a) = self.versions.get(self.version_index) else {
            return empty(
                "book",
                "暂无已采纳的知识",
                "在「全部会话」中核对知识候选，或从消息证据中手动采纳。",
            );
        };
        let mut versions = card().child(heading("clock", "版本历史"));
        for (i, v) in self.versions.iter().enumerate() {
            versions = versions.child(
                press(format!("version-{i}"), Ui::Version(i), cx)
                    .gap(px(10.))
                    .py(px(6.))
                    .rounded(px(6.))
                    .hover(|s| s.bg(rgb(colors().base.canvas)))
                    .child(badge(
                        format!("v{}", v.version),
                        if i == self.version_index {
                            colors().base.accent
                        } else {
                            colors().muted
                        },
                        if i == self.version_index {
                            colors().base.tint
                        } else {
                            colors().base.canvas
                        },
                    ))
                    .child(text(v.body.clone(), 13., colors().body).truncate().flex_1())
                    .child(meta(short_time(v.saved_at))),
            );
        }
        col().flex_1().h_full().child(
            col()
                .id("knowledge-detail")
                .overflow_y_scroll()
                .track_scroll(&self.panel_scroll)
                .flex_1()
                .gap(px(16.))
                .p(px(20.))
                .child(
                    card()
                        .child(
                            row()
                                .gap(px(9.))
                                .child(badge(
                                    a.kind.label(),
                                    colors().base.accent,
                                    colors().base.tint,
                                ))
                                .child(meta(format!("版本 {}", a.version)))
                                .child(spacer())
                                .child(meta(date_time(a.saved_at))),
                        )
                        .child(bold(a.body.clone(), 17., colors().base.ink))
                        .child(
                            row()
                                .gap(px(8.))
                                .child(meta(a.project.clone()))
                                .child(spacer())
                                .child(link(
                                    "ai-library",
                                    "AI 复盘来源",
                                    Ui::Ai(AiCmd::Review(false)),
                                    cx,
                                ))
                                .child(link("copy-body", "复制正文", Ui::Copy(a.body.clone()), cx))
                                .when(self.version_index == 0, |s| {
                                    s.child(button("edit", "保存新版本", Ui::Edit, true, cx))
                                }),
                        ),
                )
                .child(
                    card()
                        .child(heading("link", "采纳时的证据"))
                        .child(text(a.quote.clone(), 14., colors().body))
                        .child(meta(format!(
                            "{}   ·   {}   ·   记录 {}",
                            a.provider.label(),
                            a.source_role.map(Role::label).unwrap_or("角色未知"),
                            a.message_number
                        )))
                        .when(!a.artifacts.is_empty(), |s| {
                            s.child(text(
                                "成果线索来自陈述，尚未核验文件或提交。",
                                12.,
                                colors().amber,
                            ))
                            .children(a.artifacts.iter().map(|h| {
                                text(
                                    format!("{}   {}", h.kind.label(), h.value),
                                    13.,
                                    colors().body,
                                )
                            }))
                        })
                        .child(text(
                            "摘录仅用于追溯。打开时会重新核对会话、记录位置和内容。",
                            12.,
                            colors().muted,
                        ))
                        .child(
                            row()
                                .child(link(
                                    "copy-ref",
                                    "复制锚点",
                                    Ui::Copy(a.reference.clone()),
                                    cx,
                                ))
                                .child(spacer())
                                .child(button(
                                    "jump",
                                    "回到原始证据",
                                    Ui::OpenSession(
                                        a.session_id.clone(),
                                        Some(a.reference.clone()),
                                    ),
                                    false,
                                    cx,
                                )),
                        ),
                )
                .child(versions),
        )
    }

    pub(super) fn sources(&self, cx: &mut Context<Self>) -> Div {
        let demo = self.app.config().demo();
        let mut content = col()
            .id("sources-content")
            .flex_1()
            .overflow_y_scroll()
            .p(px(25.))
            .gap(px(16.));
        content=content.child(card().child(heading("shield",if demo{"演示分区仅使用 14 条合成记录"}else if self.device(){"本机发现 · 按渠道归类"}else{"仅访问你登记的来源"}))
            .child(text(if demo{"无需登录，也不会自动查找客户端文件。切换到独立分区后可添加只读数据来源。"}else if self.device(){
                "检查当前系统账号下的已知客户端目录。默认只保留元数据。开启正文检索后，目录中的不同项目会按渠道合并。需要项目隔离请使用独立分区。"
            }else{
                "不同分区使用独立数据库。只在明确允许的目录中匹配指定项目。默认仅索引元数据，正文授权需要单独勾选。"},14.,colors().body))
            .child(row().gap(px(10.)).child(button("switch-domain","切换或新建分区",Ui::Domain,demo,cx))
                .when(!demo,|s|s.child(button("register","添加来源",Ui::Register,true,cx)))));
        if self.device() {
            content = content.child(
                row()
                    .gap(px(12.))
                    .flex_wrap()
                    .child(button(
                        "discovery-mode",
                        if self.automatic {
                            "暂停自动发现"
                        } else {
                            "开启自动发现"
                        },
                        Ui::ToggleDiscovery,
                        false,
                        cx,
                    ))
                    .child(link(
                        "restore-auto",
                        "重新发现已撤销目录",
                        Ui::Rediscover,
                        cx,
                    ))
                    .child(meta(if self.automatic {
                        "启动时及每 45 秒检查"
                    } else {
                        "仅手动触发"
                    })),
            );
        }
        if !demo {
            for (i, reg) in self.registrations.iter().enumerate() {
                let s = &reg.source;
                let status = match reg.status.as_str() {
                    "ready" => "已扫描",
                    "partial" => "部分可用",
                    "offline" => "离线",
                    "scanning" => "扫描中",
                    "cancelled" => "已中止",
                    _ => "待刷新",
                };
                content = content.child(
                    card()
                        .child(
                            row()
                                .gap(px(9.))
                                .child(provider_mark(s.provider))
                                .child(bold(s.provider.label(), 14., colors().base.ink))
                                .child(text(s.project.clone(), 14., colors().body).truncate())
                                .child(spacer())
                                .child(badge(
                                    if s.content {
                                        "近期脱敏正文"
                                    } else {
                                        "仅元数据"
                                    },
                                    colors().base.accent,
                                    colors().base.tint,
                                ))
                                .child(badge(status, colors().muted, colors().base.canvas)),
                        )
                        .child(text(
                            format!("历史目录   {}", s.root.display()),
                            13.,
                            colors().body,
                        ))
                        .child(text(
                            if s.discovered() {
                                "本机发现 · 此渠道下所有项目".into()
                            } else {
                                format!("匹配目录   {}", s.cwd)
                            },
                            13.,
                            colors().body,
                        ))
                        .child(
                            row()
                                .child(meta(
                                    reg.scanned_at
                                        .map(date_time)
                                        .unwrap_or_else(|| "尚未扫描".to_owned()),
                                ))
                                .child(spacer())
                                .when(s.discovered() && !s.content, |row| {
                                    row.child(link(
                                        format!("allow-{i}"),
                                        "开启正文检索",
                                        Ui::AllowText(s.id.clone(), s.provider.label().into()),
                                        cx,
                                    ))
                                    .child(div().w(px(15.)))
                                })
                                .child(link(
                                    format!("revoke-{i}"),
                                    "撤销授权",
                                    Ui::Revoke(s.id.clone(), s.project.clone()),
                                    cx,
                                )),
                        ),
                );
            }
        }
        let mut caps = card().child(heading("info", "读取能力与边界"));
        for p in Provider::ALL {
            let cap = session_app::capabilities(p);
            caps = caps
                .child(rule())
                .child(
                    row()
                        .gap(px(10.))
                        .child(provider_mark(p))
                        .child(bold(p.label(), 14., colors().base.ink))
                        .child(meta(cap.format)),
                )
                .child(text(cap.reason, 13., colors().muted));
        }
        col().flex_1().child(content.child(caps))
    }
}
