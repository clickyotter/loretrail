use super::*;

impl Dashboard {
    pub(super) fn field_row(
        &self,
        idx: usize,
        label: &'static str,
        pick: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        col()
            .gap(px(6.))
            .flex_shrink_0()
            .child(bold(label, 13., colors().body))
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
            Dialog::Ai(page) => {
                let (content, title, action) = self.ai_view(*page, cx);
                body = content;
                (title.into(), action)
            }
            Dialog::Preview(p) => {
                body = body
                    .child(
                        row()
                            .gap(px(8.))
                            .child(badge(p.project.clone(), colors().base.blue, colors().sky))
                            .child(bold(
                                format!("{} 条会话", p.items.len()),
                                14.,
                                colors().base.ink,
                            )),
                    )
                    .child(text(p.explanation.clone(), 13.5, colors().body));
                if let ReviewAction::AddTag(tag) | ReviewAction::RemoveTag(tag) = &p.action {
                    body = body.child(text(format!("标签  #{tag}"), 14., colors().base.accent));
                }
                if let ReviewAction::Class(class) = p.action {
                    body = body.child(text(
                        format!(
                            "新分类  {}",
                            class.map(SessionClass::label).unwrap_or("自动判断")
                        ),
                        14.,
                        colors().base.accent,
                    ));
                }
                for reason in &p.blockers {
                    body = body.child(
                        text(reason.clone(), 13., colors().red)
                            .p(px(10.))
                            .bg(rgb(colors().rose))
                            .rounded(px(7.)),
                    );
                }
                for it in &p.items {
                    let mut line = col()
                        .gap(px(6.))
                        .flex_shrink_0()
                        .p(px(12.))
                        .rounded(px(8.))
                        .bg(rgb(colors().base.canvas))
                        .child(
                            row().gap(px(8.)).child(provider_mark(it.provider)).child(
                                bold(it.title.clone(), 14., colors().base.ink)
                                    .truncate()
                                    .flex_1(),
                            ),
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
                            colors().muted,
                        ))
                        .child(
                            text(format!("标识  {}", it.id), 11., colors().muted)
                                .font_family("Consolas"),
                        );
                    if !it.warnings.is_empty() {
                        line = line.child(text(it.warnings.join("。"), 12., colors().amber));
                    }
                    body = body.child(line);
                }
                if p.confirmation.is_some() {
                    if p.action == ReviewAction::NativeDelete {
                        body = body
                            .child(bold(
                                format!("请输入 DELETE {}", &p.items[0].id[..8]),
                                14.,
                                colors().red,
                            ))
                            .child(self.field_row(0, "永久删除确认", false, cx));
                    }
                    body = body.child(text(
                        "本次预览三分钟内有效。数据发生变化后需要重新预览。",
                        12.,
                        colors().muted,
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
                body = body.child(bold("来源摘录", 13., colors().muted)).child(
                    text(clip(quote, 380), 14., colors().body)
                        .bg(rgb(colors().base.canvas))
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
                    .child(text("请对照原话核实候选内容。AI 草稿可能有误。保存时会保留摘录和锚点，后续修订不覆盖原版本。",13.,colors().muted));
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
                            .child(icon("shield", 18., colors().base.accent))
                            .child(bold("已重新读取并匹配锚点", 14., colors().base.accent)),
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
                        colors().muted,
                    ))
                    .child(bold(ev.title.clone(), 15., colors().base.ink))
                    .child(text(ev.message.text.clone(), 14., colors().body))
                    .child(text(ev.reference.clone(), 12., colors().muted).font_family("Consolas"))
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
                    body.child(bold("会话分类", 14., colors().base.ink))
                        .child(kinds)
                        .child(rule())
                        .child(bold("标签与整理", 14., colors().base.ink))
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
                        .child(bold("客户端原生操作", 14., colors().base.ink))
                        .child(text(
                            session_app::capabilities(c.head.key.agent).reason,
                            13.,
                            colors().muted,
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
                            .border_color(rgb(if active {
                                colors().base.accent
                            } else {
                                colors().base.border
                            }))
                            .bg(rgb(if active {
                                colors().base.tint
                            } else {
                                colors().base.surface
                            }))
                            .hover(|s| {
                                s.bg(rgb(colors().base.tint))
                                    .border_color(rgb(colors().base.accent))
                            })
                            .child(provider_mark(p))
                            .child(text(p.label(), 13., colors().base.ink).truncate()),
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
                    .child(bold("会话分类", 13., colors().body))
                    .child(classes)
                    .child(bold("最近活动时间", 13., colors().body))
                    .child(time)
                    .child(bold("客户端原生状态", 13., colors().body))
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
            Dialog::AllowText(id, label) => {
                let source = self.registrations.iter().find(|r| r.source.id == *id);
                body=body.child(heading("shield","开启本地全文检索"))
                    .child(text(format!("将读取 {label} 下方目录内所有项目的会话正文。近期脱敏正文按渠道最多保留 30 天、100 MiB。索引未整库加密，不会自动分享。"),14.,colors().body))
                    .child(text(source.map_or_else(String::new,|r|r.source.root.display().to_string()),13.,colors().base.accent))
                    .child(text("含公司或私人资料时，建议取消并在独立分区按工作目录登记。",13.,colors().amber));
                ("确认范围".into(), Some("允许并扫描"))
            }
            Dialog::Rediscover => {
                body=body.child(text("清除本分区的自动发现排除记录，重新检查标准路径。恢复的来源只索引元数据，不恢复正文授权。",14.,colors().body));
                ("重新发现已撤销的来源".into(), Some("重新扫描"))
            }
            Dialog::Domain => {
                body=body.child(text("分区用独立的索引和授权记录隔离数据。可输入已有分区名，或新建一个空白分区。输入 demo 回到合成示例。",14.,colors().body))
                    .child(self.field_row(0,"分区名",false,cx))
                    .child(text("输入 device 返回本机发现。自定义分区只读你指定的目录，适合分隔私人和公司项目。",13.,colors().muted));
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
                    .child(text(session_app::capabilities(*provider).format,12.,colors().muted))
                    .child(self.field_row(0,"项目名称",false,cx)).child(self.field_row(1,"授权历史目录",true,cx))
                    .when(provider.extended(),|b|b.child(text("缺少工作目录时，可输入 @folder 授权整个专用目录。请勿选择混合项目或个人主目录。",12.5,colors().amber)))
                    .child(self.field_row(2,"精确匹配项目工作目录",true,cx)).child(self.field_row(3,"客户端配置标识",false,cx))
                    .child(press("consent",Ui::ToggleContent,cx).gap(px(10.)).py(px(5.))
                        .child(row().justify_center().size(px(17.)).rounded(px(4.)).border_1().border_color(rgb(colors().base.accent))
                            .when(*content,|s|s.bg(rgb(colors().base.accent)).child(icon("check",14.,colors().on_accent))))
                        .child(bold("允许读取并缓存近期脱敏正文",13.,colors().base.ink)))
                    .child(text("默认仅建立元数据索引。刷新时会读取所选目录中的候选日志以匹配工作目录。请优先选择专用文件夹，避免混合隐私范围。",12.5,colors().muted))
                    .child(text("开启正文后最近 30 天的内容可检索，每项目按正文计最多 100 MiB。索引使用本地 SQLite，未做整库加密。",12.5,colors().amber));
                ("登记只读来源".into(), Some("确认登记"))
            }
            Dialog::Revoke { project, .. } => {
                body=body.child(bold(project.clone(),15.,colors().base.ink))
                    .child(text("移除此来源的登记、消息缓存和全文索引，同时撤销该项目的 MCP 共享。手工采纳的知识、历史版本、审计及已有导出会保留。原始文件不受影响。本机发现的目录会加入排除列表，扫描时不再自动添加。",14.,colors().body));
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
                body=body.child(text(format!("{} · {} 条知识",p.project,p.count),14.,colors().base.ink))
                    .child(text(p.destination.display().to_string(),12.5,colors().muted))
                    .child(text("将写入以下所有页的明文，不含原始会话和采纳时的摘录。若目标目录启用同步，内容可能离开本机。",13.,colors().amber))
                    .child(row().gap(px(10.)).child(meta(format!("预览第 {} / {} 页",page+1,count)))
                        .when(page>0,|s|s.child(link("export-prev","上一页",Ui::ExportPage(page-1),cx)))
                        .when(page+1<count,|s|s.child(link("export-next","下一页",Ui::ExportPage(page+1),cx))))
                    .child(rule()).child(text(p.markdown[start..end].to_owned(),13.,colors().body));
                ("确认 Markdown 导出".into(), Some("写入新文件"))
            }
            Dialog::Themes => {
                body=body.child(row().gap(px(10.))
                    .child(button("import","导入本地主题",Ui::ImportTheme,true,cx))
                    .child(button("browse","浏览社区主题 ↗",Ui::Market,false,cx)))
                    .child(text("支持 VS Code 的 VSIX、JSON / JSONC、package.json，以及 DSH 的 CSS、主题数据和 ZIP / TGZ 插件包。只读配色，不运行插件。",13.,colors().muted))
                    .child(rule())
                    .child(row().child(bold("我的主题",14.,colors().base.ink)).child(spacer()).child(meta("点击预览 · 取消可还原")));
                let needle = self.fields[0].read(cx).value().trim().to_lowercase();
                body = body.child(input_field(&self.fields[0]));
                let mut found = false;
                for (i, theme) in self.themes.list.iter().enumerate() {
                    if !theme.name.to_lowercase().contains(&needle) {
                        continue;
                    }
                    found = true;
                    let c = theme.colors;
                    let on = self.themes.selected == i;
                    body = body.child(
                        row()
                            .gap(px(6.))
                            .flex_shrink_0()
                            .child(
                                press(format!("theme-{i}"), Ui::ShowTheme(i), cx)
                                    .flex_1()
                                    .h(px(52.))
                                    .rounded(px(9.))
                                    .border_1()
                                    .border_color(rgb(if on {
                                        colors().base.accent
                                    } else {
                                        colors().base.border
                                    }))
                                    .bg(rgb(if on {
                                        colors().base.tint
                                    } else {
                                        colors().base.canvas
                                    }))
                                    .hover(|s| s.border_color(rgb(colors().base.accent)))
                                    .px(px(12.))
                                    .gap(px(12.))
                                    .child(
                                        row()
                                            .gap(px(4.))
                                            .rounded(px(6.))
                                            .bg(rgb(c.canvas))
                                            .p(px(7.))
                                            .flex_shrink_0()
                                            .children(
                                                [c.ink, c.accent, c.blue, c.violet]
                                                    .into_iter()
                                                    .map(|v| {
                                                        div()
                                                            .w(px(10.))
                                                            .h(px(17.))
                                                            .rounded(px(3.))
                                                            .bg(rgb(v))
                                                    }),
                                            ),
                                    )
                                    .child(
                                        bold(theme.name.clone(), 14., colors().base.ink)
                                            .truncate()
                                            .flex_1(),
                                    )
                                    .when(i == 0, |s| s.child(meta("默认")))
                                    .when(on, |s| {
                                        s.child(icon("check", 17., colors().base.accent))
                                    }),
                            )
                            .when(Shelf::external(i), |s| {
                                s.child(icon_button(
                                    format!("remove-theme-{i}"),
                                    "x",
                                    Ui::RemoveTheme(i),
                                    cx,
                                ))
                            }),
                    );
                }
                if !found {
                    body = body.child(meta("没有匹配的配色，请换一个名称。"));
                }
                (
                    format!(
                        "主题市场  /  {}",
                        self.themes.list[self.themes.selected].name
                    ),
                    Some("应用并保存"),
                )
            }
            Dialog::Help => {
                body=body.child(heading("shield","默认本地处理 · AI 按需调用"))
                    .child(text("首次打开会按渠道发现本机会话，默认只索引元数据。点击「扫描本机」随时更新，切换 demo 可试搜「上传 403」。Ctrl + F 聚焦搜索，Esc 关闭对话框或清除搜索。",14.,colors().body))
                    .child(rule()).child(heading("archive","本地整理与原生状态分开"))
                    .child(text("已归档、未归档和未知反映来源状态。本地归档和隐藏只影响本应用，可在侧栏恢复。Codex 可选原生操作需独立授权。永久删除前须先原生归档。",14.,colors().body))
                    .child(rule()).child(heading("source","接入自己的项目"))
                    .child(text("点击左下角切换分区，进入数据来源登记记录。只连接获授权的目录。联网分析需要你先确认目标和消息范围。",14.,colors().body))
                    .child(text(format!("LoreTrail · 知迹 v{}   ·   GPUI 0.3.0   ·   SQLite {}",env!("CARGO_PKG_VERSION"),self.app.sqlite()),12.,colors().muted));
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
            .bg(rgba(0x02061399))
            .child(
                col()
                    .w(px(if matches!(dialog,Dialog::Ai(_)){650.}else{560.}))
                    .max_w_full()
                    .bg(rgb(colors().base.surface))
                    .rounded(px(17.))
                    .border_1().border_color(rgb(colors().base.border))
                    .shadow_lg()
                    .overflow_hidden()
                    .child(
                        row()
                            .h(px(62.))
                            .px(px(21.))
                            .flex_shrink_0()
                            .border_b_1()
                            .border_color(rgb(colors().base.border))
                            .bg(wash(colors().base.tint,colors().base.surface))
                            .gap(px(10.))
                            .child(icon(match dialog {
                                Dialog::Ai(_)=>"spark", Dialog::Themes=>"palette", Dialog::Providers=>"source",
                                Dialog::Filters=>"sliders", Dialog::Edit {..}=>"book", Dialog::Tag=>"tag",
                                Dialog::Preview(_)=>"shield", Dialog::Domain=>"folder",Dialog::More=>"more",
                                Dialog::Export(_)=>"export", _=>"info"
                            },20.,if matches!(dialog,Dialog::Ai(_)){colors().base.violet}else{colors().base.accent}))
                            .child(bold(title, 17., colors().base.ink).truncate().min_w_0())
                            .child(spacer())
                            .child(icon_button("close", "x", Ui::Close, cx)),
                    )
                    .when(self.notice.is_some(), |s| s.child(self.notice_bar(cx)))
                    .child(
                        div()
                            .id(SharedString::from(format!(
                                "modal-scroll-{}-{:?}",
                                self.export_page, match dialog {Dialog::Ai(p)=>Some(p),_=>None}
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
                            .border_color(rgb(colors().base.border))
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
                                s.child(if destructive{press("submit",Ui::Submit,cx).px(px(12.)).h(px(33.)).rounded(px(7.)).bg(rgb(0xb2293e)).hover(|s|s.bg(rgb(0x8a2a22))).child(bold("确认永久删除",13.,0xffffff))}else{button("submit",label,Ui::Submit,true,cx)})
                            }),
                    ),
            )
    }
}
