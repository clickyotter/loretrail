use super::*;

impl Dashboard {
    fn field_row(
        &self,
        idx: usize,
        label: &'static str,
        pick: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        col()
            .gap(px(6.))
            .flex_shrink_0()
            .child(bold(label, 13., BODY))
            .child(
                row()
                    .gap(px(9.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(input_field(&self.fields[idx])),
                    )
                    .when(pick, |s| {
                        s.child(button(
                            format!("pick-{idx}"),
                            "浏览",
                            Ui::Choose(idx),
                            false,
                            cx,
                        ))
                    }),
            )
    }

    pub(super) fn dialog_view(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let Some(dialog) = self.dialog.as_ref() else {
            return div();
        };
        let mut body = col().gap(px(14.)).flex_shrink_0();
        let (title, confirm) = match dialog {
            Dialog::Preview(p) => {
                body = body
                    .child(
                        row()
                            .gap(px(8.))
                            .child(badge(p.project.clone(), BLUE, SKY))
                            .child(bold(format!("{} 条会话", p.items.len()), 14., INK)),
                    )
                    .child(text(p.explanation.clone(), 13.5, BODY));
                if let ReviewAction::AddTag(tag) | ReviewAction::RemoveTag(tag) = &p.action {
                    body = body.child(text(format!("标签  #{tag}"), 14., GREEN));
                }
                if let ReviewAction::Class(class) = p.action {
                    body = body.child(text(
                        format!(
                            "新分类  {}",
                            class.map(SessionClass::label).unwrap_or("自动判断")
                        ),
                        14.,
                        GREEN,
                    ));
                }
                for reason in &p.blockers {
                    body = body.child(
                        text(reason.clone(), 13., RED)
                            .p(px(10.))
                            .bg(rgb(ROSE))
                            .rounded(px(7.)),
                    );
                }
                for it in &p.items {
                    let mut line = col()
                        .gap(px(6.))
                        .flex_shrink_0()
                        .p(px(12.))
                        .rounded(px(8.))
                        .bg(rgb(BG))
                        .child(
                            row()
                                .gap(px(8.))
                                .child(provider_mark(it.provider))
                                .child(bold(it.title.clone(), 14., INK).truncate().flex_1()),
                        )
                        .child(text(
                            format!(
                                "{}  →  {}    ·    {}    ·    {}",
                                it.before.label(),
                                it.after.label(),
                                it.activity.label(),
                                it.coverage.label()
                            ),
                            12.,
                            MUTED,
                        ))
                        .child(
                            text(format!("标识  {}", it.id), 11., MUTED).font_family("Consolas"),
                        );
                    if !it.warnings.is_empty() {
                        line = line.child(text(it.warnings.join("。"), 12., AMBER));
                    }
                    body = body.child(line);
                }
                if p.confirmation.is_some() {
                    if p.action == ReviewAction::NativeDelete {
                        body = body
                            .child(bold(
                                format!("请输入 DELETE {}", &p.items[0].id[..8]),
                                14.,
                                RED,
                            ))
                            .child(self.field_row(0, "永久删除确认", false, cx));
                    }
                    body = body.child(text(
                        "本次预览三分钟内有效。数据发生变化后需要重新预览。",
                        12.,
                        MUTED,
                    ));
                }
                (
                    format!("{} · 影响预览", p.action.label()),
                    p.confirmation.as_ref().map(|_| "确认操作"),
                )
            }
            Dialog::Edit {
                kind,
                quote,
                revising,
                ..
            } => {
                body = body.child(bold("来源摘录", 13., MUTED)).child(
                    text(clip(quote, 380), 14., BODY)
                        .bg(rgb(BG))
                        .p(px(13.))
                        .rounded(px(8.)),
                );
                if revising.is_none() {
                    let mut kinds = row().gap(px(5.)).flex_wrap();
                    for (i, k) in AssetKind::ALL.iter().copied().enumerate() {
                        kinds = kinds.child(chip(
                            format!("asset-kind-{i}"),
                            k.label(),
                            *kind == k,
                            Ui::Kind(k),
                            cx,
                        ));
                    }
                    body = body.child(kinds);
                }
                body=body.child(self.field_row(0,"知识正文",false,cx))
                    .child(text("候选来自本地规则。请核对内容是否属实。保存时会保留摘录和锚点，后续修订不覆盖原版本。",13.,MUTED));
                if revising.is_some() {
                    ("修订知识".to_owned(), Some("保存新版本"))
                } else {
                    ("核对并采纳".to_owned(), Some("采纳到知识库"))
                }
            }
            Dialog::Evidence { ev } => {
                body = body
                    .child(
                        row()
                            .gap(px(8.))
                            .child(icon("shield", 18., GREEN))
                            .child(bold("已重新读取并匹配锚点", 14., GREEN)),
                    )
                    .child(text(
                        format!(
                            "{}   ·   {}   ·   记录 {}   ·   {}",
                            ev.provider.label(),
                            ev.project,
                            ev.message.number,
                            ev.message.role.label()
                        ),
                        13.,
                        MUTED,
                    ))
                    .child(bold(ev.title.clone(), 15., INK))
                    .child(text(ev.message.text.clone(), 14., BODY))
                    .child(text(ev.reference.clone(), 12., MUTED).font_family("Consolas"))
                    .child(
                        row()
                            .child(link(
                                "copy-evidence",
                                "复制锚点",
                                Ui::Copy(ev.reference.clone()),
                                cx,
                            ))
                            .child(spacer())
                            .when(
                                ev.message.role != Role::Tool
                                    && !ev.message.text.contains("[敏感内容已省略]"),
                                |s| {
                                    s.child(button(
                                        "draft-evidence",
                                        "采纳为知识",
                                        Ui::Draft(ev.reference.clone(), AssetKind::Fact),
                                        true,
                                        cx,
                                    ))
                                },
                            ),
                    );
                ("核对原始证据".into(), None)
            }
            Dialog::More => {
                let Some(d) = self.detail.as_ref() else {
                    return div();
                };
                let c = &d.card;
                let mut kinds = row().gap(px(4.)).flex_wrap().child(chip(
                    "class-auto",
                    "自动",
                    c.manual_class.is_none(),
                    Ui::Review(ReviewAction::Class(None)),
                    cx,
                ));
                for (i, k) in SessionClass::ALL.iter().copied().enumerate() {
                    kinds = kinds.child(chip(
                        format!("class-{i}"),
                        k.label(),
                        c.manual_class == Some(k),
                        Ui::Review(ReviewAction::Class(Some(k))),
                        cx,
                    ));
                }
                let mut tags = row().gap(px(5.)).flex_wrap();
                for (i, t) in c.tags.iter().enumerate() {
                    tags = tags.child(chip(
                        format!("remove-{i}"),
                        format!("#{t}  ×"),
                        true,
                        Ui::Review(ReviewAction::RemoveTag(t.clone())),
                        cx,
                    ));
                }
                body =
                    body.child(bold("会话分类", 14., INK))
                        .child(kinds)
                        .child(rule())
                        .child(bold("标签与整理", 14., INK))
                        .child(tags.child(link("add-tag", "加标签", Ui::Tag, cx)))
                        .child(
                            row()
                                .gap(px(8.))
                                .child(button(
                                    "hide",
                                    "本地隐藏",
                                    Ui::Review(ReviewAction::Hide),
                                    false,
                                    cx,
                                ))
                                .child(button(
                                    "back-pending",
                                    "转回待审阅",
                                    Ui::Review(ReviewAction::Pending),
                                    false,
                                    cx,
                                )),
                        )
                        .child(rule())
                        .child(bold("客户端原生操作", 14., INK))
                        .child(text(
                            session_app::capabilities(c.head.key.agent).reason,
                            13.,
                            MUTED,
                        ))
                        .child(row().gap(px(12.)).when(
                            c.head.key.agent == Provider::Codex,
                            |line| {
                                let archived = c.head.archive == Archive::Archived;
                                let action = if archived {
                                    ReviewAction::NativeUnarchive
                                } else {
                                    ReviewAction::NativeArchive
                                };
                                line.child(link(
                                    "native-archive",
                                    action.label(),
                                    Ui::Review(action),
                                    cx,
                                ))
                                .child(link(
                                    "native-delete",
                                    "永久删除…",
                                    Ui::Review(ReviewAction::NativeDelete),
                                    cx,
                                ))
                            },
                        ));
                ("会话选项".into(), None)
            }
            Dialog::Providers => {
                let mut options = row().gap(px(7.)).flex_wrap();
                for p in Provider::ALL {
                    let active = self.provider == Some(p);
                    options = options.child(
                        press(format!("provider-{p}"), Ui::Provider(Some(p)), cx)
                            .w(px(164.))
                            .h(px(43.))
                            .gap(px(9.))
                            .px(px(10.))
                            .rounded(px(8.))
                            .border_1()
                            .border_color(rgb(if active { GREEN } else { BORDER }))
                            .bg(rgb(if active { TINT } else { WHITE }))
                            .hover(|s| s.bg(rgb(TINT)).border_color(rgb(GREEN)))
                            .child(provider_mark(p))
                            .child(text(p.label(), 13., INK).truncate()),
                    );
                }
                body = body
                    .child(
                        row()
                            .child(meta("26 类来源 · 仅筛选已登记的会话"))
                            .child(spacer())
                            .child(link("clear-provider", "全部来源", Ui::Provider(None), cx)),
                    )
                    .child(options);
                ("按客户端筛选".into(), None)
            }
            Dialog::Filters => {
                let f = &self.filter_draft;
                let mut classes = row().gap(px(5.)).flex_wrap().child(chip(
                    "any-class",
                    "不限",
                    f.class.is_none(),
                    Ui::ClassFilter(None),
                    cx,
                ));
                for (i, k) in SessionClass::ALL.iter().copied().enumerate() {
                    classes = classes.child(chip(
                        format!("filter-class-{i}"),
                        k.label(),
                        f.class == Some(k),
                        Ui::ClassFilter(Some(k)),
                        cx,
                    ));
                }
                let mut time = row().gap(px(5.)).child(chip(
                    "any-time",
                    "不限",
                    f.days.is_none(),
                    Ui::Time(None),
                    cx,
                ));
                for n in [1, 7, 30, 90] {
                    time = time.child(chip(
                        format!("time-{n}"),
                        format!("近 {n} 天"),
                        f.days == Some(n),
                        Ui::Time(Some(n)),
                        cx,
                    ));
                }
                let mut archives = row().gap(px(5.)).child(chip(
                    "any-archive",
                    "不限",
                    f.archive.is_none(),
                    Ui::ArchiveFilter(None),
                    cx,
                ));
                for (i, a) in [Archive::Active, Archive::Archived, Archive::Unknown]
                    .into_iter()
                    .enumerate()
                {
                    archives = archives.child(chip(
                        format!("archive-{i}"),
                        a.label(),
                        f.archive == Some(a),
                        Ui::ArchiveFilter(Some(a)),
                        cx,
                    ));
                }
                body = body
                    .child(bold("会话分类", 13., BODY))
                    .child(classes)
                    .child(bold("最近活动时间", 13., BODY))
                    .child(time)
                    .child(bold("客户端原生状态", 13., BODY))
                    .child(archives)
                    .child(self.field_row(0, "标签", false, cx))
                    .child(row().child(link("filter-reset", "重置全部筛选", Ui::Reset, cx)));
                ("筛选会话".into(), Some("应用筛选"))
            }
            Dialog::Tag => {
                body = body
                    .child(self.field_row(0, "标签名", false, cx))
                    .child(meta("同名标签自动去重，每条最多 16 个。"));
                ("添加标签".into(), Some("查看影响"))
            }
            Dialog::Domain => {
                body=body.child(text("分区用独立的索引和授权记录隔离数据。可输入已有分区名，或新建一个空白分区。输入 demo 回到合成示例。",14.,BODY))
                    .child(self.field_row(0,"分区名",false,cx))
                    .child(text("建议将私人和公司项目放在不同分区。切换分区不会扫描客户端，也不会自动复制知识。",13.,MUTED));
                ("切换或新建分区".into(), Some("打开分区"))
            }
            Dialog::Register { provider, content } => {
                let mut providers = row().gap(px(5.)).flex_wrap();
                for p in Provider::ALL {
                    providers = providers.child(chip(
                        format!("register-{p}"),
                        p.label(),
                        p == *provider,
                        Ui::SourceProvider(p),
                        cx,
                    ));
                }
                body=body.child(providers)
                    .child(text(session_app::capabilities(*provider).format,12.,MUTED))
                    .child(self.field_row(0,"项目名称",false,cx)).child(self.field_row(1,"授权历史目录",true,cx))
                    .when(provider.extended(),|b|b.child(text("缺少工作目录时，可输入 @folder 授权整个专用目录。请勿选择混合项目或个人主目录。",12.5,AMBER)))
                    .child(self.field_row(2,"精确匹配项目工作目录",true,cx)).child(self.field_row(3,"客户端配置标识",false,cx))
                    .child(press("consent",Ui::ToggleContent,cx).gap(px(10.)).py(px(5.))
                        .child(row().justify_center().size(px(17.)).rounded(px(4.)).border_1().border_color(rgb(GREEN))
                            .when(*content,|s|s.bg(rgb(GREEN)).child(icon("check",14.,WHITE))))
                        .child(bold("允许读取并缓存近期脱敏正文",13.,INK)))
                    .child(text("默认仅建立元数据索引。刷新时会读取所选目录中的候选日志以匹配工作目录。请优先选择专用文件夹，避免混合隐私范围。",12.5,MUTED))
                    .child(text("开启正文后最近 30 天的内容可检索，每项目按正文计最多 100 MiB。索引使用本地 SQLite，未做整库加密。",12.5,AMBER));
                ("登记只读来源".into(), Some("确认登记"))
            }
            Dialog::Revoke { project, .. } => {
                body=body.child(bold(project.clone(),15.,INK))
                    .child(text("移除此来源的登记、消息缓存和全文索引，同时撤销该项目的 MCP 共享。手工采纳的知识、历史版本、审计及已有导出会保留。原始文件不受影响。",14.,BODY));
                ("撤销来源授权".into(), Some("撤销授权"))
            }
            Dialog::Export(p) => {
                const PAGE_SIZE: usize = 4096;
                let count = p.markdown.len().div_ceil(PAGE_SIZE).max(1);
                let page = self.export_page.min(count - 1);
                let start = p.markdown.floor_char_boundary(page * PAGE_SIZE);
                let end = p
                    .markdown
                    .floor_char_boundary(((page + 1) * PAGE_SIZE).min(p.markdown.len()));
                body=body.child(text(format!("{} · {} 条知识",p.project,p.count),14.,INK))
                    .child(text(p.destination.display().to_string(),12.5,MUTED))
                    .child(text("将写入以下所有页的明文，不含原始会话和采纳时的摘录。若目标目录启用同步，内容可能离开本机。",13.,AMBER))
                    .child(row().gap(px(10.)).child(meta(format!("预览第 {} / {} 页",page+1,count)))
                        .when(page>0,|s|s.child(link("export-prev","上一页",Ui::ExportPage(page-1),cx)))
                        .when(page+1<count,|s|s.child(link("export-next","下一页",Ui::ExportPage(page+1),cx))))
                    .child(rule()).child(text(p.markdown[start..end].to_owned(),13.,BODY));
                ("确认 Markdown 导出".into(), Some("写入新文件"))
            }
            Dialog::Help => {
                body=body.child(heading("shield","全部在本地完成"))
                    .child(text("首次使用从内置示例开始。试着搜索「上传 403」，点击命中消息核对来源，再采纳为知识。Ctrl + F 聚焦搜索，Esc 关闭对话框或清除搜索。",14.,BODY))
                    .child(rule()).child(heading("archive","本地整理与原生状态分开"))
                    .child(text("已归档、未归档和未知反映来源状态。本地归档和隐藏只影响本应用，可在侧栏恢复。Codex 可选原生操作需独立授权。永久删除前须先原生归档。",14.,BODY))
                    .child(rule()).child(heading("source","接入自己的项目"))
                    .child(text("点击左下角切换分区，进入数据来源登记记录。只连接获授权的目录。应用不会自动上传或把完整会话发给模型。",14.,BODY))
                    .child(text(format!("LoreTrail · 知迹 v{}   ·   GPUI 0.3.0   ·   SQLite {}",env!("CARGO_PKG_VERSION"),self.app.sqlite()),12.,MUTED));
                ("使用说明".into(), None)
            }
        };
        let max_h = (window.viewport_size().height - px(225.)).max(px(240.));
        row()
            .absolute()
            .inset_0()
            .size_full()
            .occlude()
            .justify_center()
            .bg(rgba(0x112f297a))
            .child(
                col()
                    .w(px(560.))
                    .max_w_full()
                    .bg(rgb(WHITE))
                    .rounded(px(14.))
                    .shadow_lg()
                    .overflow_hidden()
                    .child(
                        row()
                            .h(px(62.))
                            .px(px(21.))
                            .flex_shrink_0()
                            .border_b_1()
                            .border_color(rgb(BORDER))
                            .child(bold(title, 17., INK))
                            .child(spacer())
                            .child(icon_button("close", "x", Ui::Close, cx)),
                    )
                    .when(self.notice.is_some(), |s| s.child(self.notice_bar(cx)))
                    .child(
                        div()
                            .id(SharedString::from(format!(
                                "modal-scroll-{}",
                                self.export_page
                            )))
                            .max_h(max_h)
                            .overflow_y_scroll()
                            .px(px(22.))
                            .py(px(18.))
                            .child(body),
                    )
                    .child(
                        row()
                            .justify_end()
                            .h(px(62.))
                            .flex_shrink_0()
                            .gap(px(10.))
                            .px(px(21.))
                            .border_t_1()
                            .border_color(rgb(BORDER))
                            .child(button(
                                "cancel",
                                if confirm.is_some() {
                                    "取消"
                                } else {
                                    "关闭"
                                },
                                Ui::Close,
                                false,
                                cx,
                            ))
                            .when_some(confirm, |s, label| {
                                let destructive=matches!(dialog,Dialog::Preview(p) if p.action==ReviewAction::NativeDelete);
                                s.child(button("submit", if destructive{"确认永久删除"}else{label}, Ui::Submit, true, cx).when(destructive,|b|b.bg(rgb(RED)).border_color(rgb(RED)).hover(|b|b.bg(rgb(0x8a2a22)))))
                            }),
                    ),
            )
    }
}
