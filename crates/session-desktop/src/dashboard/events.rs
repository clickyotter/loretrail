use super::*;
use gpui::Focusable;

impl Dashboard {
    pub(super) fn dispatch(&mut self, event: Ui, window: &mut Window, cx: &mut Context<Self>) {
        self.notice = None;
        if let Err(e) = self.act(event, window, cx) {
            self.notice = Some((true, e.to_string()));
        }
        cx.notify();
    }

    pub(super) fn open(
        &mut self,
        dialog: Dialog,
        fields: &[(&'static str, &str, usize)],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.dialog = Some(dialog);
        self.fields = fields
            .iter()
            .map(|(placeholder, value, limit)| {
                cx.new(|cx| TextInput::new(*placeholder, value, *limit, cx))
            })
            .collect();
        if let Some(first) = self.fields.first() {
            window.focus(&first.focus_handle(cx), cx);
        } else {
            window.focus(&self.focus, cx);
        }
    }

    pub(super) fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Dialog::Ai(page)) = &self.dialog {
            self.model.dismiss();
            if matches!(page, AiPage::Working | AiPage::Preview) {
                self.analysis.clear();
            }
        }
        if let Some(Dialog::Preview(Preview {
            confirmation: Some(token),
            ..
        })) = &self.dialog
        {
            let _ = self.app.cancel(token);
        }
        if matches!(self.dialog, Some(Dialog::Themes)) {
            self.themes.reset();
        }
        self.dialog = None;
        self.fields.clear();
        window.focus(&self.focus, cx);
    }

    pub(super) fn value(&self, idx: usize, cx: &App) -> String {
        self.fields
            .get(idx)
            .map(|f| f.read(cx).value().trim().to_owned())
            .unwrap_or_default()
    }

    fn act(&mut self, event: Ui, window: &mut Window, cx: &mut Context<Self>) -> Result<()> {
        match event {
            Ui::Ai(cmd) => self.ai_action(cmd, window, cx)?,
            Ui::ToggleDiscovery => {
                ensure!(self.busy.is_none(), "请先停止当前扫描");
                self.app.set_discovery(!self.automatic)?;
                self.automatic = !self.automatic;
                if self.automatic {
                    self.start_scan(cx)?;
                } else {
                    self.notice = Some((false, "已暂停自动发现，仍可手动扫描。".into()));
                }
            }
            Ui::AllowText(id, project) => {
                self.open(Dialog::AllowText(id, project), &[], window, cx)
            }
            Ui::Rediscover => self.open(Dialog::Rediscover, &[], window, cx),
            Ui::SelectSuggestions => {
                ensure!(self.view == View::Suggestions, "请进入清理建议");
                self.checks = self
                    .results
                    .iter()
                    .filter(|h| {
                        !h.card.assessment.protected && h.card.assessment.suggested == "可本地整理"
                    })
                    .map(|h| h.card.id())
                    .collect();
            }
            Ui::Navigate(v) => {
                self.view = v;
                if v == View::Sources {
                    self.project = None;
                }
                self.provider = None;
                self.filters = Filters::empty();
                self.reset_search(cx);
                self.reset_page();
                self.load()?;
            }
            Ui::Project(p) => {
                if self.device() {
                    self.provider = None;
                }
                self.project = p;
                if self.view == View::Sources {
                    self.view = View::All;
                }
                self.reset_page();
                self.load()?;
            }
            Ui::Providers => self.open(Dialog::Providers, &[], window, cx),
            Ui::Provider(p) => {
                self.close(window, cx);
                if self.device() {
                    self.project = None;
                }
                self.provider = p;
                self.reset_page();
                self.load()?;
            }
            Ui::ClearSearch => {
                self.reset_search(cx);
                self.reset_page();
                self.load()?;
            }
            Ui::Filters => {
                self.filter_draft = Filters {
                    class: self.filters.class,
                    days: self.filters.days,
                    archive: self.filters.archive,
                    tag: self.filters.tag.clone(),
                };
                let tag = self.filters.tag.clone().unwrap_or_default();
                self.open(
                    Dialog::Filters,
                    &[("标签名，留空不限", &tag, 24)],
                    window,
                    cx,
                );
            }
            Ui::ClassFilter(c) => self.filter_draft.class = c,
            Ui::Time(d) => self.filter_draft.days = d,
            Ui::ArchiveFilter(a) => self.filter_draft.archive = a,
            Ui::Reset => {
                self.filters = Filters::empty();
                self.provider = None;
                self.close(window, cx);
                self.reset_search(cx);
                self.reset_page();
                self.load()?;
            }
            Ui::Select(id) => {
                self.choose(&id)?;
                window.focus(&self.focus, cx);
            }
            Ui::Check(id) => {
                if !self.checks.remove(&id) {
                    self.checks.insert(id);
                }
            }
            Ui::ClearChecks => self.checks.clear(),
            Ui::Page(next) => {
                if next && self.more {
                    self.page += 1;
                } else if !next {
                    self.page = self.page.saturating_sub(1);
                } else {
                    return Ok(());
                }
                self.selected = None;
                self.checks.clear();
                self.list_scroll.set_offset(Default::default());
                self.load()?;
            }
            Ui::MessagePage(next) => {
                if next {
                    self.message_page += 1;
                } else {
                    self.message_page = self.message_page.saturating_sub(1);
                }
                self.anchor = None;
                self.panel_scroll.set_offset(Default::default());
            }
            Ui::ToggleReasons => self.show_reasons = !self.show_reasons,
            Ui::Section(section) => {
                self.section = section;
                self.panel_scroll.set_offset(Default::default());
            }
            Ui::OpenSession(id, reference) => {
                let card = self.app.card(&id)?;
                if let Some(reference) = &reference {
                    self.app.live_evidence(&id, reference)?;
                }
                self.close(window, cx);
                self.view = match card.review {
                    ReviewState::Hidden => View::Hidden,
                    ReviewState::LocalArchive => View::Archive,
                    _ => View::All,
                };
                self.provider = None;
                self.project = Some(card.head.project);
                self.filters = Filters::empty();
                self.reset_search(cx);
                self.reset_page();
                self.selected = Some(id.clone());
                self.load()?;
                if self.selected.as_ref() != Some(&id) {
                    // Preserve the precise destination even when it is outside page 1.
                    self.results = self.app.search(&Filter {
                        session_id: Some(id.clone()),
                        include_hidden: true,
                        ..Default::default()
                    })?;
                    self.more = false;
                    self.choose(&id)?;
                    self.notice =
                        Some((false, "正在显示定位结果。点击「全部会话」返回列表。".into()));
                }
                if reference.is_some()
                    && let Some(d) = &mut self.detail
                    && d.can_read_once
                {
                    self.app.load_once(d)?;
                }
                self.show_anchor(reference);
            }
            Ui::Review(action) => {
                ensure!(!action.native() || self.busy.is_none(), "请先等待刷新结束");
                let p = self.app.preview(&self.targets(), action)?;
                if p.action == ReviewAction::NativeDelete && p.confirmation.is_some() {
                    self.open(
                        Dialog::Preview(p),
                        &[("DELETE 加空格及标识前 8 位", "", 15)],
                        window,
                        cx,
                    );
                } else {
                    self.open(Dialog::Preview(p), &[], window, cx);
                }
            }
            Ui::More => self.open(Dialog::More, &[], window, cx),
            Ui::Tag => self.open(
                Dialog::Tag,
                &[("例如：待复测、设计、灵感", "", 24)],
                window,
                cx,
            ),
            Ui::ReadOnce => {
                let d = self.detail.as_mut().context("请先选择一条会话")?;
                self.app.load_once(d)?;
                self.section = Section::Messages;
                self.panel_scroll.set_offset(Default::default());
            }
            Ui::Inspect(reference) => {
                let ev = self.app.live_evidence(
                    self.selected.as_deref().context("请先选择会话")?,
                    &reference,
                )?;
                self.open(Dialog::Evidence { ev }, &[], window, cx);
            }
            Ui::Draft(reference, kind) => {
                let ev = self.app.live_evidence(
                    self.selected.as_deref().context("请先选择会话")?,
                    &reference,
                )?;
                let body = clip(&ev.message.text.replace(['\n', '\r'], " "), 1000);
                self.open(
                    Dialog::Edit {
                        reference,
                        session_id: ev.session_id,
                        kind,
                        quote: ev.message.text,
                        revising: None,
                    },
                    &[("请核对陈述、范围和时间", &body, 1200)],
                    window,
                    cx,
                );
            }
            Ui::Edit => {
                let a = self.versions.first().context("请先选择知识条目")?.clone();
                self.open(
                    Dialog::Edit {
                        reference: a.reference,
                        session_id: a.session_id,
                        kind: a.kind,
                        quote: a.quote,
                        revising: Some((a.id, a.version)),
                    },
                    &[("写入修订内容", &a.body, 1200)],
                    window,
                    cx,
                );
            }
            Ui::Kind(k) => {
                if let Some(Dialog::Edit { kind, .. }) = &mut self.dialog {
                    *kind = k;
                }
            }
            Ui::Version(idx) => {
                if idx < self.versions.len() {
                    self.version_index = idx;
                }
            }
            Ui::Copy(value) => {
                cx.write_to_clipboard(ClipboardItem::new_string(value));
                self.notice = Some((false, "已复制到剪贴板".into()));
            }
            Ui::Refresh => self.start_scan(cx)?,
            Ui::CancelScan => {
                if let Some(flag) = &self.busy {
                    flag.store(true, Ordering::Relaxed);
                }
            }
            Ui::Close => self.close(window, cx),
            Ui::Submit => self.submit(window, cx)?,
            Ui::Domain => {
                let name = if self.app.config().demo() {
                    "device"
                } else {
                    "demo"
                };
                self.open(
                    Dialog::Domain,
                    &[("小写英文、数字、短横线或下划线", name, 48)],
                    window,
                    cx,
                );
            }
            Ui::Register => {
                ensure!(!self.app.config().demo(), "演示分区不接受外部文件");
                self.open(
                    Dialog::Register {
                        provider: Provider::Codex,
                        content: false,
                    },
                    &[
                        ("例如：我的项目", "", 80),
                        ("存放会话日志的绝对路径", "", 4096),
                        ("记录中的 cwd，须与项目完全一致", "", 4096),
                        ("安装或账号标识", "default", 48),
                    ],
                    window,
                    cx,
                );
            }
            Ui::SourceProvider(p) => {
                if let Some(Dialog::Register { provider, .. }) = &mut self.dialog {
                    *provider = p;
                }
            }
            Ui::ToggleContent => {
                if let Some(Dialog::Register { content, .. }) = &mut self.dialog {
                    *content = !*content;
                }
            }
            Ui::Choose(idx) => self.pick_folder(idx, cx),
            Ui::Revoke(id, project) => self.open(Dialog::Revoke { id, project }, &[], window, cx),
            Ui::ExportPage(i) => self.export_page = i,
            Ui::Export => {
                let project = self
                    .project
                    .clone()
                    .or_else(|| self.versions.first().map(|a| a.project.clone()))
                    .context("请先选择项目")?;
                let base = self.app.config().base.clone();
                let domain = self.app.config().domain.clone();
                let path = cx.prompt_for_new_path(&base, Some("项目知识.md"));
                cx.spawn(async move |this, cx| {
                    if let Ok(Ok(Some(dest))) = path.await {
                        this.update(cx, |this, cx| {
                            if this.app.config().base != base
                                || this.app.config().domain != domain
                                || this.dialog.is_some()
                            {
                                return;
                            }
                            match this.app.preview_export(&project, &dest, false) {
                                Ok(p) => {
                                    this.export_page = 0;
                                    this.dialog = Some(Dialog::Export(p));
                                    this.fields.clear();
                                }
                                Err(e) => this.notice = Some((true, e.to_string())),
                            }
                            cx.notify();
                        })
                        .ok();
                    }
                })
                .detach();
            }
            Ui::Themes => {
                self.open(Dialog::Themes, &[("按名称筛选配色", "", 48)], window, cx);
                cx.observe(&self.fields[0], |_, _, cx| cx.notify()).detach();
            }
            Ui::Market => cx.open_url("https://clickyotter.github.io/loretrail/#themes"),
            Ui::ShowTheme(index) => self.themes.show(index),
            Ui::RemoveTheme(index) => self.themes.remove(index),
            Ui::ImportTheme => self.pick_theme(cx),
            Ui::Help => self.open(Dialog::Help, &[], window, cx),
            Ui::Dismiss => {}
        }
        Ok(())
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Result<()> {
        if let Some(Dialog::Ai(page)) = &self.dialog {
            return self.ai_action(AiCmd::Confirm(*page), window, cx);
        }
        let first = self.value(0, cx);
        let values = (0..4).map(|i| self.value(i, cx)).collect::<Vec<_>>();
        let mut notice = String::new();
        let mut rescan = false;
        match self.dialog.as_ref().context("请先打开操作面板")? {
            Dialog::Themes => {
                self.themes.save()?;
                self.close(window, cx);
                self.notice = Some((
                    false,
                    format!("已应用「{}」", self.themes.list[self.themes.selected].name),
                ));
                return Ok(());
            }
            Dialog::Preview(p) => {
                let token = p.confirmation.as_deref().context("此操作不可用")?;
                let ids = p.items.iter().map(|it| it.id.clone()).collect::<Vec<_>>();
                self.app
                    .confirm_checked(&ids, p.action.clone(), token, &first)?;
                notice = if p.action.native() {
                    format!("Codex 已回查确认「{}」", p.action.label())
                } else {
                    format!(
                        "已完成「{}」 · {} 条，原始会话未改动",
                        p.action.label(),
                        ids.len()
                    )
                };
                self.checks.clear();
            }
            Dialog::Tag => {
                let p = self
                    .app
                    .preview(&self.targets(), ReviewAction::AddTag(first))?;
                self.open(Dialog::Preview(p), &[], window, cx);
                return Ok(());
            }
            Dialog::Edit {
                reference,
                session_id,
                kind,
                revising,
                ..
            } => {
                let saved = if let Some((id, version)) = revising {
                    self.app.revise(id, *version, &first)?
                } else {
                    self.app.adopt_for(session_id, reference, *kind, &first)?
                };
                notice = format!(
                    "{}已保存到「{}」知识库 · v{}",
                    saved.kind.label(),
                    saved.project,
                    saved.version
                );
            }
            Dialog::Filters => {
                self.filter_draft.tag = (!first.is_empty()).then_some(first);
                self.filters = std::mem::replace(&mut self.filter_draft, Filters::empty());
                self.reset_page();
            }
            Dialog::AllowText(id, _) => {
                ensure!(self.busy.is_none(), "请先等待扫描完成");
                self.app.allow_device_content(id)?;
                rescan = true;
            }
            Dialog::Rediscover => {
                ensure!(self.busy.is_none(), "请先等待扫描完成");
                self.app.restore_discovery()?;
                rescan = true;
            }
            Dialog::Domain => {
                ensure!(self.busy.is_none(), "请先等待当前分区刷新完毕");
                let config = Config::new(&first, Some(self.app.config().base.clone()))?;
                let manager = Manager::open(config)?;
                self.analysis.clear();
                self.model = ai::Settings::new(manager.config());
                self.app = manager;
                self.automatic = self.app.discovery_enabled()?;
                rescan = self.automatic;
                self.view = if self.app.config().demo() || self.device() {
                    View::All
                } else {
                    View::Sources
                };
                self.project = None;
                self.provider = None;
                self.filters = Filters::empty();
                self.reset_page();
                self.reset_search(cx);
                self.results.clear();
                self.library.clear();
                self.versions.clear();
                self.registrations.clear();
                self.counts.clear();
                self.detail = None;
                notice = format!("已切换至 {first} 分区");
            }
            Dialog::Register { provider, content } => {
                self.app.grant(Grant {
                    provider: *provider,
                    profile: values[3].clone(),
                    host: None,
                    project: first,
                    root: PathBuf::from(&values[1]),
                    cwd: values[2].clone(),
                    content: *content,
                })?;
                notice = "来源已登记。请扫描或刷新已授权范围。".into();
            }
            Dialog::Revoke { id, .. } => {
                ensure!(self.busy.is_none(), "请先等待刷新结束");
                self.analysis.clear();
                let count = self.app.revoke(id)?;
                notice = format!("已清除 {count} 条索引并撤销项目共享，保留用户采纳的知识");
            }
            Dialog::Export(p) => {
                let count = self
                    .app
                    .export(&p.project, &p.destination, false, &p.digest)?;
                notice = format!("已导出 {count} 条知识到 {}", p.destination.display());
            }
            _ => {}
        }
        self.close(window, cx);
        if rescan {
            self.start_scan(cx)?;
        }
        if !notice.is_empty() {
            self.notice = Some((false, notice));
        }
        self.reload(cx);
        if self.page > 0 && self.results.is_empty() && self.library.is_empty() {
            self.page -= 1;
            self.reload(cx);
        }
        Ok(())
    }

    fn pick_theme(&mut self, cx: &mut Context<Self>) {
        let Some(field) = self.fields.first().cloned() else {
            return;
        };
        let prompt = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("打开主题或插件包".into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(mut paths))) = prompt.await else {
                return;
            };
            let Some(path) = paths.pop() else {
                return;
            };
            let result = cx
                .background_spawn(async move { crate::themes::read_themes(&path) })
                .await;
            this.update(cx, |this, cx| {
                if !matches!(this.dialog, Some(Dialog::Themes))
                    || this.fields.first() != Some(&field)
                {
                    return;
                }
                this.notice = Some(
                    match result.and_then(|items| {
                        let count = items.len();
                        this.themes.add(items)?;
                        field.update(cx, |f, cx| f.set("", cx));
                        Ok(count)
                    }) {
                        Ok(count) => (
                            false,
                            format!("识别到 {count} 套配色，点击「应用并保存」保留。"),
                        ),
                        Err(e) => (true, format!("无法导入 · {e}")),
                    },
                );
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn pick_folder(&mut self, idx: usize, cx: &mut Context<Self>) {
        let Some(field) = self.fields.get(idx).cloned() else {
            return;
        };
        let res = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("选择文件夹".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = res.await
                && let Some(path) = paths.first()
            {
                this.update(cx, |this, cx| {
                    if this.fields.get(idx) == Some(&field) {
                        let value = path.to_string_lossy();
                        field.update(cx, |f, cx| f.set(&value, cx));
                    }
                })
                .ok();
            }
        })
        .detach();
    }

    pub(super) fn arm_discovery(&mut self, cx: &mut Context<Self>) {
        if self.automatic
            && let Err(e) = self.start_scan(cx)
        {
            self.notice = Some((true, e.to_string()));
        }
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(45))
                    .await;
                if this
                    .update(cx, |this, cx| {
                        if this.automatic
                            && this.dialog.is_none()
                            && this.busy.is_none()
                            && this.checks.is_empty()
                            && let Err(e) = this.scan_mode(cx, true)
                        {
                            this.notice = Some((true, e.to_string()));
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }

    fn start_scan(&mut self, cx: &mut Context<Self>) -> Result<()> {
        self.scan_mode(cx, false)
    }
    fn scan_mode(&mut self, cx: &mut Context<Self>, quiet: bool) -> Result<()> {
        if self.busy.is_some() {
            return Ok(());
        }
        let config = self.app.config().clone();
        let project = self.project.clone();
        let locations = self.locations.clone();
        let device = self.device();
        if device {
            ensure!(locations.is_some(), "系统用户目录不可用，请使用自定义分区");
        }
        let stop = Arc::new(AtomicBool::new(false));
        self.busy = Some(stop.clone());
        let job = cx.background_spawn(async move {
            let mut mgr = Manager::open(config)?;
            if device {
                if quiet && !mgr.discovery_enabled()? {
                    return Ok(session_app::ScanReport::default());
                }
                mgr.scan_device(locations.as_ref().context("用户目录不可用")?, &stop)
            } else {
                mgr.scan(project.as_deref(), false, &stop, |_| {})
            }
        });
        cx.spawn(async move |this, cx| {
            let result = job.await;
            this.update(cx, |this, cx| {
                this.busy = None;
                cx.notify();
                if quiet && (this.dialog.is_some() || !this.checks.is_empty()) {
                    this.pending_refresh = true;
                    return;
                }
                if quiet
                    && !this.pending_refresh
                    && result.as_ref().is_ok_and(|r| {
                        r.discovered + r.parsed + r.stale + r.evicted == 0
                            && r.issues + r.offline == 0
                    })
                {
                    return;
                }
                let old = (
                    this.selected.clone(),
                    this.section,
                    this.message_page,
                    this.anchor.clone(),
                    this.panel_scroll.offset(),
                );
                this.notice = Some(match result {
                    Ok(r) if device => (
                        r.offline + r.issues > 0,
                        format!(
                            "{} · {} 个目录 · 读取或更新 {} · 未变 {} · 离线 {} · 异常 {}",
                            if r.cancelled {
                                "已停止"
                            } else if quiet {
                                "自动发现"
                            } else {
                                "扫描完成"
                            },
                            r.sources,
                            r.parsed,
                            r.skipped,
                            r.offline,
                            r.issues
                        ),
                    ),
                    Ok(r) => (
                        r.offline + r.issues > 0,
                        format!(
                            "{} · 新读 {} · 未变 {} · 排除 {} · 待核 {} · 来源离线 {} · 异常 {}",
                            if r.cancelled {
                                "已停止"
                            } else {
                                "刷新完成"
                            },
                            r.parsed,
                            r.skipped,
                            r.excluded,
                            r.stale,
                            r.offline,
                            r.issues
                        ),
                    ),
                    Err(e) => (true, e.to_string()),
                });
                this.reload(cx);
                if quiet && this.selected == old.0 && this.detail.is_some() {
                    this.section = old.1;
                    this.message_page = old.2.min(
                        this.detail
                            .as_ref()
                            .map_or(0, |d| d.messages.len().saturating_sub(1) / MESSAGES),
                    );
                    this.anchor = old.3;
                    this.panel_scroll.set_offset(old.4);
                }
            })
            .ok();
        })
        .detach();
        Ok(())
    }

    pub(super) fn key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        if key == "escape" {
            if self.dialog.is_some() {
                self.dispatch(Ui::Close, window, cx);
            } else if !self.checks.is_empty() {
                self.dispatch(Ui::ClearChecks, window, cx);
            } else {
                self.dispatch(Ui::ClearSearch, window, cx);
            }
        } else if self.dialog.is_none()
            && (event.keystroke.modifiers.control
                || (cfg!(target_os = "macos") && event.keystroke.modifiers.platform))
            && key == "f"
            && self.view != View::Sources
        {
            window.focus(&self.search.focus_handle(cx), cx);
        } else if self.dialog.is_none() && key == "enter" && !self.search.read(cx).composing() {
            self.reset_page();
            self.reload(cx);
        } else if key == "tab" && !self.fields.is_empty() {
            let index = self
                .fields
                .iter()
                .position(|f| f.focus_handle(cx).is_focused(window))
                .unwrap_or(0);
            let n = self.fields.len();
            let next = if event.keystroke.modifiers.shift {
                (index + n - 1) % n
            } else {
                (index + 1) % n
            };
            window.focus(&self.fields[next].focus_handle(cx), cx);
        }
    }
}
