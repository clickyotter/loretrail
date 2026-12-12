use super::*;

impl Dashboard {
    fn total(&self, v: View) -> u32 {
        self.counts
            .iter()
            .filter(|c| self.project.as_ref().is_none_or(|p| p == &c.project))
            .map(|c| match v {
                View::All => c.visible,
                View::Pending => c.pending,
                View::Keep => c.kept,
                View::Archive => c.archived,
                View::Hidden => c.hidden,
                View::Knowledge => c.assets,
                _ => 0,
            })
            .sum()
    }

    fn nav(&self, view: View, cx: &mut Context<Self>) -> Stateful<Div> {
        let active = self.view == view;
        let fg = if active {
            colors().base.accent
        } else {
            colors().body
        };
        let number = self.total(view);
        press(format!("nav-{view:?}"), Ui::Navigate(view), cx)
            .flex_shrink_0()
            .h(px(37.))
            .gap(px(11.))
            .px(px(12.))
            .rounded(px(8.))
            .when(active, |s| s.bg(wash(colors().base.tint, colors().sky)))
            .hover(move |s| {
                s.bg(rgb(if active {
                    colors().base.tint
                } else {
                    colors().hover
                }))
            })
            .child(icon(
                view.glyph(),
                17.,
                if active {
                    colors().base.accent
                } else {
                    colors().muted
                },
            ))
            .child(text(view.title(), 14., fg).font_weight(if active {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::NORMAL
            }))
            .child(spacer())
            .when(number > 0, |s| {
                s.child(
                    text(
                        number.to_string(),
                        12.,
                        if active {
                            colors().base.accent
                        } else {
                            colors().muted
                        },
                    )
                    .font_family(if cfg!(target_os = "macos") {
                        "Helvetica Neue"
                    } else {
                        "Segoe UI"
                    }),
                )
            })
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> Div {
        let demo = self.app.config().demo();
        let mut links = col()
            .id("side-scroll")
            .flex_1()
            .overflow_y_scroll()
            .px(px(12.))
            .gap(px(3.))
            .child(nav_label("工作台"));
        for v in [
            View::All,
            View::Pending,
            View::Keep,
            View::Duplicates,
            View::Knowledge,
        ] {
            links = links.child(self.nav(v, cx));
        }
        links = links.child(nav_label(if self.device() {
            "会话渠道"
        } else {
            "项目"
        }));
        for (i, item) in std::iter::once(None)
            .chain(self.counts.iter().map(Some))
            .enumerate()
        {
            let project = item.map(|c| c.project.clone());
            let selected = project == self.project;
            let label = project.clone().unwrap_or_else(|| {
                if self.device() {
                    "所有渠道".into()
                } else {
                    "全部项目".into()
                }
            });
            let color = [
                colors().muted,
                colors().amber,
                colors().base.accent,
                colors().base.blue,
                colors().base.violet,
            ][i % 5];
            links = links.child(
                press(format!("project-{i}"), Ui::Project(project), cx)
                    .h(px(32.))
                    .flex_shrink_0()
                    .rounded(px(7.))
                    .px(px(13.))
                    .gap(px(12.))
                    .hover(|s| s.bg(rgb(colors().hover)))
                    .when(selected, |s| s.bg(rgb(colors().hover)))
                    .child(if i == 0 {
                        row()
                            .w(px(16.))
                            .child(icon("folder", 16., colors().base.accent))
                    } else {
                        row()
                            .w(px(16.))
                            .justify_center()
                            .child(div().size(px(8.)).rounded_full().bg(rgb(color)))
                    })
                    .child(
                        text(
                            label,
                            13.5,
                            if selected {
                                colors().base.ink
                            } else {
                                colors().body
                            },
                        )
                        .truncate()
                        .flex_1(),
                    )
                    .when_some(item, |s, c| {
                        s.child(text(c.visible.to_string(), 12., colors().muted))
                    }),
            );
        }
        links = links
            .child(nav_label("整理"))
            .child(self.nav(View::Suggestions, cx))
            .child(self.nav(View::Aged, cx))
            .child(self.nav(View::Archive, cx))
            .child(self.nav(View::Hidden, cx))
            .child(div().h(px(16.)).flex_shrink_0());
        let width = if self.small { 180. } else { 218. };
        col()
            .w(px(width))
            .h_full()
            .flex_shrink_0()
            .bg(rgb(colors().base.nav))
            .border_r_1()
            .border_color(rgb(colors().base.border))
            .child(
                row()
                    .h(px(68.))
                    .flex_shrink_0()
                    .px(px(if self.small { 12. } else { 20. }))
                    .gap(px(7.))
                    .border_b_1()
                    .border_color(rgb(colors().base.border))
                    .bg(wash(colors().base.tint, colors().base.nav))
                    .child(
                        gpui::img("mark.svg")
                            .w(px(if self.small { 30. } else { 36. }))
                            .h(px(31.))
                            .flex_shrink_0(),
                    )
                    .child(
                        bold(
                            "知迹",
                            if self.small { 16. } else { 19. },
                            colors().base.ink,
                        )
                        .whitespace_nowrap(),
                    )
                    .child(
                        bold(
                            "LoreTrail",
                            if self.small { 17. } else { 20. },
                            colors().base.ink,
                        )
                        .font_family(if cfg!(target_os = "macos") {
                            "Helvetica Neue"
                        } else {
                            "Segoe UI"
                        })
                        .whitespace_nowrap(),
                    ),
            )
            .when(colors().trail, |s| {
                s.child(
                    gpui::img("ridgeline.svg")
                        .w_full()
                        .h(px(62.))
                        .flex_shrink_0(),
                )
            })
            .child(links)
            .child(
                col()
                    .px(px(12.))
                    .py(px(12.))
                    .gap(px(5.))
                    .flex_shrink_0()
                    .border_t_1()
                    .border_color(rgb(colors().base.border))
                    .child(
                        press("model", Ui::Ai(AiCmd::Setup), cx)
                            .h(px(36.))
                            .gap(px(11.))
                            .px(px(12.))
                            .rounded(px(8.))
                            .hover(|s| s.bg(rgb(colors().hover)))
                            .child(icon("spark", 18., colors().base.violet))
                            .child(text("AI 助手", 14., colors().body))
                            .child(spacer())
                            .child(meta(if !self.analysis.reports.is_empty() {
                                "有结果"
                            } else if self.model.active.is_some() {
                                "已配置"
                            } else {
                                "设置"
                            })),
                    )
                    .child(
                        press("appearance", Ui::Themes, cx)
                            .h(px(36.))
                            .gap(px(11.))
                            .px(px(12.))
                            .rounded(px(8.))
                            .hover(|s| s.bg(rgb(colors().hover)))
                            .child(icon("palette", 17., colors().muted))
                            .child(text("主题市场", 14., colors().body))
                            .child(spacer())
                            .children(
                                [
                                    colors().base.accent,
                                    colors().base.blue,
                                    colors().base.violet,
                                ]
                                .into_iter()
                                .map(|c| div().rounded_full().size(px(7.)).bg(rgb(c))),
                            ),
                    )
                    .child(self.nav(View::Sources, cx))
                    .child(
                        press("domain", Ui::Domain, cx)
                            .rounded(px(8.))
                            .bg(wash(colors().base.tint, colors().base.surface))
                            .border_1()
                            .border_color(rgb(colors().base.border))
                            .gap(px(10.))
                            .p(px(11.))
                            .hover(|s| s.bg(rgb(colors().base.tint)))
                            .child(icon("shield", 18., colors().base.accent))
                            .child(
                                col()
                                    .flex_1()
                                    .child(
                                        bold(
                                            if demo {
                                                "演示分区".into()
                                            } else {
                                                if self.device() {
                                                    "本机会话".into()
                                                } else {
                                                    self.app.config().domain.clone()
                                                }
                                            },
                                            13.,
                                            colors().base.accent,
                                        )
                                        .truncate(),
                                    )
                                    .child(text(
                                        if demo {
                                            "仅含合成示例"
                                        } else {
                                            if self.device() {
                                                if self.automatic {
                                                    "自动发现 · 45 秒"
                                                } else {
                                                    "已暂停自动发现"
                                                }
                                            } else {
                                                "本地独立索引"
                                            }
                                        },
                                        11.,
                                        colors().muted,
                                    )),
                            )
                            .child(icon("right", 14., colors().muted)),
                    ),
            )
    }

    fn toolbar(&self, cx: &mut Context<Self>) -> Div {
        let busy = self.busy.is_some();
        let bar = row()
            .px(px(if self.small { 16. } else { 24. }))
            .h(px(68.))
            .gap(px(13.))
            .bg(rgb(colors().base.surface))
            .flex_shrink_0()
            .border_b_1()
            .border_color(rgb(colors().base.border))
            .when(!self.small, |s| {
                s.child(icon(self.view.glyph(), 21., colors().base.accent))
            })
            .child(
                bold(self.view.title(), 20., colors().base.ink)
                    .whitespace_nowrap()
                    .flex_shrink_0(),
            )
            .when_some(self.project.as_ref(), |s, p| {
                s.child(
                    text(format!(" /  {p}"), 14., colors().muted)
                        .truncate()
                        .max_w(px(145.)),
                )
            })
            .child(spacer());
        bar.when(self.view != View::Sources, |s| {
            s.child(
                row()
                    .w(px(if self.small { 238. } else { 356. }))
                    .min_w(px(145.))
                    .h(px(38.))
                    .gap(px(8.))
                    .px(px(11.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(rgb(colors().base.border))
                    .bg(rgb(colors().base.canvas))
                    .child(icon("search", 17., colors().muted))
                    .child(self.search.clone())
                    .when(self.phrase.is_empty() && !self.small, |s| {
                        s.child(
                            text(
                                if cfg!(target_os = "macos") {
                                    "⌘ F"
                                } else {
                                    "Ctrl F"
                                },
                                11.,
                                colors().sub,
                            )
                            .px(px(6.))
                            .rounded(px(4.))
                            .border_1()
                            .border_color(rgb(colors().base.border))
                            .whitespace_nowrap(),
                        )
                    })
                    .when(!self.phrase.is_empty(), |s| {
                        s.child(icon_button("clear-search", "x", Ui::ClearSearch, cx))
                    }),
            )
        })
        .child(
            press(
                "refresh",
                if busy { Ui::CancelScan } else { Ui::Refresh },
                cx,
            )
            .px(px(11.))
            .gap(px(7.))
            .rounded(px(8.))
            .border_1()
            .border_color(rgb(colors().base.border))
            .flex_shrink_0()
            .h(px(37.))
            .bg(rgb(colors().base.tint))
            .hover(|s| s.bg(rgb(colors().hover)))
            .child(icon(
                if busy { "x" } else { "refresh" },
                16.,
                if busy {
                    colors().amber
                } else {
                    colors().base.accent
                },
            ))
            .child(text(
                if busy {
                    "停止扫描"
                } else if self.device() {
                    "扫描本机"
                } else {
                    "刷新"
                },
                13.,
                if busy {
                    colors().amber
                } else {
                    colors().base.accent
                },
            )),
        )
        .child(icon_button("help", "info", Ui::Help, cx))
    }

    fn filters(&self, cx: &mut Context<Self>) -> Div {
        let mut bar = row()
            .px(px(if self.small { 12. } else { 21. }))
            .h(px(52.))
            .gap(px(4.))
            .bg(rgb(colors().base.surface))
            .flex_shrink_0()
            .border_b_1()
            .border_color(rgb(colors().base.border));
        if self.view == View::Knowledge {
            bar = bar
                .child(icon("shield", 16., colors().base.accent))
                .child(meta("仅显示已采纳的知识"))
                .child(spacer())
                .child(link("export", "导出 Markdown", Ui::Export, cx));
        } else if !self.checks.is_empty() {
            let recovery = matches!(self.view, View::Archive | View::Hidden);
            bar = bar
                .child(bold(
                    format!("已选 {} 条", self.checks.len()),
                    13.,
                    colors().base.accent,
                ))
                .child(spacer())
                .child(link("clear-checks", "取消选择", Ui::ClearChecks, cx))
                .child(link("ai-batch", "AI 复查", Ui::Ai(AiCmd::Review(true)), cx))
                .child(button("tag-batch", "加标签", Ui::Tag, false, cx))
                .when(!recovery, |s| {
                    s.child(button(
                        "batch-keep",
                        "保留",
                        Ui::Review(ReviewAction::Keep),
                        false,
                        cx,
                    ))
                    .child(button(
                        "batch-h",
                        "隐藏",
                        Ui::Review(ReviewAction::Hide),
                        false,
                        cx,
                    ))
                    .child(button(
                        "batch-a",
                        "本地归档",
                        Ui::Review(ReviewAction::Archive),
                        true,
                        cx,
                    ))
                })
                .when(recovery, |s| {
                    s.child(button(
                        "batch-restore",
                        "恢复展示",
                        Ui::Review(ReviewAction::Restore),
                        true,
                        cx,
                    ))
                });
        } else {
            bar = bar.child(chip(
                "provider-all",
                "全部来源",
                self.provider.is_none(),
                Ui::Provider(None),
                cx,
            ));
            let fast: Vec<_> = if self.app.config().demo() {
                Provider::DEMO.to_vec()
            } else {
                Provider::ALL
                    .into_iter()
                    .filter(|p| self.registrations.iter().any(|r| r.source.provider == *p))
                    .take(4)
                    .collect()
            };
            if !self.small {
                for p in &fast {
                    bar = bar.child(chip(
                        format!("quick-{p}"),
                        p.label(),
                        self.provider == Some(*p),
                        Ui::Provider(Some(*p)),
                        cx,
                    ));
                }
            }
            let other = self.provider.filter(|p| self.small || !fast.contains(p));
            bar = bar.child(
                press("provider-list", Ui::Providers, cx)
                    .gap(px(4.))
                    .h(px(29.))
                    .px(px(9.))
                    .rounded(px(6.))
                    .when(other.is_some(), |s| s.bg(rgb(colors().base.tint)))
                    .hover(|s| s.bg(rgb(colors().base.canvas)))
                    .child(text(
                        other.map_or(
                            if self.small || fast.is_empty() {
                                "选择客户端"
                            } else {
                                "更多来源"
                            },
                            Provider::label,
                        ),
                        12.5,
                        if other.is_some() {
                            colors().base.accent
                        } else {
                            colors().muted
                        },
                    ))
                    .child(icon("down", 13., colors().muted)),
            );
            bar = bar
                .child(spacer())
                .when(self.filters.active(), |s| {
                    s.child(link("reset", "清除", Ui::Reset, cx))
                })
                .child(
                    press("filters", Ui::Filters, cx)
                        .gap(px(6.))
                        .px(px(10.))
                        .h(px(31.))
                        .rounded(px(6.))
                        .flex_shrink_0()
                        .hover(|s| s.bg(rgb(colors().base.tint)))
                        .child(icon("sliders", 16., colors().base.accent))
                        .child(text(
                            if self.filters.active() {
                                "已筛选"
                            } else {
                                "筛选"
                            },
                            13.,
                            colors().base.accent,
                        )),
                );
        }
        bar
    }

    fn session_row(&self, hit: &Hit, index: usize, cx: &mut Context<Self>) -> Stateful<Div> {
        let c = &hit.card;
        let id = c.id();
        let checked = self.checks.contains(&id);
        let active = self.selected.as_ref() == Some(&id);
        let p = c.head.key.agent;
        let show_sub = c.head.relation.is_some();
        let desc = if let Some(ref snippet) = hit.snippet {
            snippet.clone()
        } else {
            let mut bits = vec![c.head.project.clone(), c.assessment.class.label().into()];
            if c.head.coverage != Coverage::Fresh {
                bits.push(c.head.coverage.label().into());
            } else if c.head.activity == Activity::Running {
                bits.push("回合未结束".into());
            } else if c.head.archive == Archive::Archived {
                bits.push("原生已归档".into());
            } else if c.duplicate_of.is_some() {
                bits.push("重复副本".into());
            } else if c.review != ReviewState::Pending {
                bits.push(c.review.label().into());
            } else {
                bits.push(c.assessment.suggested.clone());
            }
            bits.join("   ·   ")
        };
        press(format!("session-{index}"), Ui::Select(id.clone()), cx)
            .w_full()
            .flex_shrink_0()
            .gap(px(8.))
            .px(px(if self.small { 8. } else { 12. }))
            .py(px(11.))
            .border_1()
            .rounded(px(11.))
            .border_color(rgb(if active {
                crate::themes::mix(colors().base.accent, colors().base.tint, 94)
            } else {
                colors().base.nav
            }))
            .relative()
            .when(active, |s| {
                s.child(
                    div()
                        .absolute()
                        .left(px(0.))
                        .top(px(19.))
                        .bottom(px(19.))
                        .w(px(3.))
                        .rounded_r(px(3.))
                        .bg(rgb(colors().base.accent)),
                )
            })
            .bg(rgb(colors().base.nav))
            .when(active, |s| s.bg(wash(colors().base.tint, colors().sky)))
            .hover(move |s| {
                s.bg(rgb(if active {
                    colors().base.tint
                } else {
                    colors().hover
                }))
            })
            .child(
                press(format!("check-{index}"), Ui::Check(id), cx)
                    .size(px(16.))
                    .flex_shrink_0()
                    .justify_center()
                    .rounded(px(4.))
                    .border_1()
                    .border_color(rgb(if checked {
                        colors().base.accent
                    } else {
                        colors().sub
                    }))
                    .bg(rgb(if checked {
                        colors().base.accent
                    } else {
                        colors().base.surface
                    }))
                    .hover(|s| s.border_color(rgb(colors().base.accent)))
                    .when(checked, |s| s.child(icon("check", 13., colors().on_accent))),
            )
            .child(
                col()
                    .flex_1()
                    .gap(px(5.))
                    .child(
                        row()
                            .gap(px(7.))
                            .child(provider_mark(p))
                            .child(text(p.label(), 12.5, colors().body).truncate().font_family(
                                if cfg!(target_os = "macos") {
                                    "Helvetica Neue"
                                } else {
                                    "Segoe UI"
                                },
                            ))
                            .when(show_sub, |s| {
                                s.child(icon("branch", 15., colors().base.blue))
                                    .child(meta("分支"))
                            })
                            .when(c.knowledge_count > 0, |s| {
                                s.child(icon("book", 14., colors().base.accent))
                            })
                            .child(spacer())
                            .child(
                                text(short_time(c.head.updated), 12., colors().muted)
                                    .flex_shrink_0()
                                    .whitespace_nowrap()
                                    .font_family(if cfg!(target_os = "macos") {
                                        "Helvetica Neue"
                                    } else {
                                        "Segoe UI"
                                    }),
                            ),
                    )
                    .child(
                        bold(
                            c.head.title.clone(),
                            14.5,
                            if active {
                                colors().base.accent
                            } else {
                                colors().base.ink
                            },
                        )
                        .truncate(),
                    )
                    .child(text(desc, 12., colors().muted).truncate()),
            )
    }

    fn results_list(&self, cx: &mut Context<Self>) -> Div {
        let mut list = col()
            .id("results-scroll")
            .gap(px(4.))
            .p(px(if self.small { 6. } else { 9. }))
            .flex_1()
            .overflow_y_scroll()
            .track_scroll(&self.list_scroll);
        if self.view == View::Knowledge {
            for (i, a) in self.library.iter().enumerate() {
                let active = self.selected.as_ref() == Some(&a.id);
                list = list.child(
                    press(format!("asset-{i}"), Ui::Select(a.id.clone()), cx)
                        .w_full()
                        .flex_shrink_0()
                        .p(px(15.))
                        .rounded(px(10.))
                        .border_1()
                        .border_color(rgb(if active {
                            colors().base.blue
                        } else {
                            colors().base.border
                        }))
                        .bg(rgb(if active {
                            colors().base.tint
                        } else {
                            colors().base.surface
                        }))
                        .hover(|s| s.bg(rgb(colors().base.tint)))
                        .child(
                            col()
                                .flex_1()
                                .gap(px(8.))
                                .child(
                                    row()
                                        .gap(px(8.))
                                        .child(badge(
                                            a.kind.label(),
                                            colors().base.accent,
                                            colors().base.tint,
                                        ))
                                        .child(meta(format!("v{}", a.version)))
                                        .child(spacer())
                                        .child(meta(short_time(a.saved_at))),
                                )
                                .child(bold(a.body.clone(), 14., colors().base.ink).truncate())
                                .child(
                                    text(
                                        format!("{}   ·   {}", a.project, a.provider.label()),
                                        12.,
                                        colors().muted,
                                    )
                                    .truncate(),
                                ),
                        ),
                );
            }
        } else {
            for (i, h) in self.results.iter().enumerate() {
                list = list.child(self.session_row(h, i, cx));
            }
        }
        let n = if self.view == View::Knowledge {
            self.library.len()
        } else {
            self.results.len()
        };
        let top = self.page * PAGE;
        let page = if n == 0 {
            "0 条".to_string()
        } else {
            format!("{} – {} 条", top + 1, top + n)
        };
        let heading = match self.view {
            View::Knowledge => "最近更新",
            View::Duplicates => "同项目文本一致",
            View::Suggestions => "短期闲聊与空记录",
            View::Aged => "超过 30 天 · 待复查",
            _ => "最近活动",
        };
        col()
            .h_full()
            .w(px(if self.small { 272. } else { 354. }))
            .flex_shrink_0()
            .bg(rgb(colors().base.nav))
            .border_r_1()
            .border_color(rgb(colors().base.border))
            .child(
                row()
                    .h(px(40.))
                    .flex_shrink_0()
                    .px(px(17.))
                    .border_b_1()
                    .border_color(rgb(colors().base.border))
                    .gap(px(7.))
                    .child(icon("clock", 14., colors().sub))
                    .child(bold(heading, 12.5, colors().body))
                    .child(spacer())
                    .child(meta(page)),
            )
            .child(list)
            .child(
                row()
                    .h(px(42.))
                    .flex_shrink_0()
                    .gap(px(7.))
                    .px(px(13.))
                    .border_t_1()
                    .border_color(rgb(colors().base.border))
                    .child(meta(if self.view.sessions() {
                        "勾选可批量审阅"
                    } else {
                        "按版本保存"
                    }))
                    .child(spacer())
                    .when(self.page > 0, |s| {
                        s.child(icon_button("prev", "left", Ui::Page(false), cx))
                    })
                    .child(meta(format!("第 {} 页", self.page + 1)))
                    .when(self.more, |s| {
                        s.child(icon_button("next", "right", Ui::Page(true), cx))
                    }),
            )
    }

    pub(super) fn notice_bar(&self, cx: &mut Context<Self>) -> Div {
        let Some((error, message)) = &self.notice else {
            return div();
        };
        let fg = if *error {
            colors().red
        } else {
            colors().base.accent
        };
        row()
            .w_full()
            .gap(px(8.))
            .px(px(16.))
            .py(px(5.))
            .bg(rgb(if *error {
                colors().rose
            } else {
                colors().base.tint
            }))
            .flex_shrink_0()
            .child(icon(if *error { "info" } else { "check" }, 16., fg))
            .child(text(message.clone(), 13., fg).flex_1())
            .child(icon_button("dismiss", "x", Ui::Dismiss, cx))
    }
}

impl Render for Dashboard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.small = window.viewport_size().width < px(1150.);
        let reserved = if self.small { 452. } else { 572. };
        self.wide_detail = window.viewport_size().width >= px(reserved + 550.)
            && window.viewport_size().height >= px(640.);
        let content = if self.view == View::Sources {
            self.sources(cx)
        } else {
            let body = if self.view == View::Knowledge {
                self.knowledge(cx)
            } else {
                self.session(cx)
            };
            col()
                .flex_1()
                .child(self.filters(cx))
                .when(
                    matches!(self.view, View::Suggestions | View::Aged | View::Duplicates),
                    |s| {
                        let note = match self.view {
                            View::Aged => {
                                "30 天前的待审阅记录。时间仅供排查，先核对原文再决定是否归档。"
                            }
                            View::Duplicates => {
                                "仅对照完整、文本一致的记录。先检查原始来源、分支与知识引用。"
                            }
                            _ => "仅列出低风险候选。确认后可本地归档，不删除源文件。",
                        };
                        s.child(
                            row()
                                .gap(px(12.))
                                .px(px(16.))
                                .py(px(9.))
                                .flex_shrink_0()
                                .bg(rgb(colors().base.tint))
                                .child(text(note, 12.5, colors().body).flex_1())
                                .when(self.selected.is_some() && self.checks.is_empty(), |s| {
                                    s.child(link(
                                        "ai-clean",
                                        "AI 复查本条",
                                        Ui::Ai(AiCmd::Review(true)),
                                        cx,
                                    ))
                                })
                                .when(
                                    self.view == View::Suggestions
                                        && !self.results.is_empty()
                                        && self.checks.is_empty(),
                                    |r| {
                                        r.child(link(
                                            "select-safe",
                                            "选择本页建议",
                                            Ui::SelectSuggestions,
                                            cx,
                                        ))
                                    },
                                ),
                        )
                    },
                )
                .child(
                    row()
                        .items_stretch()
                        .min_h_0()
                        .flex_1()
                        .child(self.results_list(cx))
                        .child(body),
                )
        };
        let modal = self.dialog.is_some();
        row()
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(rgb(colors().base.canvas))
            .text_color(rgb(colors().base.ink))
            .font_family(if cfg!(target_os = "macos") {
                "PingFang SC"
            } else {
                "Microsoft YaHei UI"
            })
            .text_size(px(14.))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key_down))
            .child(self.sidebar(cx))
            .child(
                col()
                    .h_full()
                    .flex_1()
                    .child(self.toolbar(cx))
                    .when(!modal && self.notice.is_some(), |s| {
                        s.child(self.notice_bar(cx))
                    })
                    .child(content),
            )
            .when(modal, |s| s.child(self.dialog_view(window, cx)))
    }
}
