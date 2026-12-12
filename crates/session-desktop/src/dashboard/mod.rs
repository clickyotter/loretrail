mod assistant;
mod dialogs;
use crate::ai::{
    self, Backend,
    wire::{Profile, Protocol, Secret},
};
use assistant::{AiCmd, AiPage};
mod events;
mod layout;
mod panel;
mod widgets;

use super::icons::icon;
use super::input::TextInput;
use crate::themes::{Shelf, palette as colors};
use anyhow::{Context as _, Result, ensure};
use gpui::{
    App, ClipboardItem, Context, Div, Entity, FocusHandle, FontWeight, KeyDownEvent,
    PathPromptOptions, ScrollHandle, SharedString, Stateful, Window, div, prelude::*, px, rgb,
    rgba,
};
use session_app::{
    Action as ReviewAction, Config, Counts, Detail, ExportPreview, Grant, Manager, Preview,
    Registration,
};
use session_core::*;
use std::{
    collections::BTreeSet,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use widgets::*;

const PAGE: usize = 40;
const MESSAGES: usize = 16;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum View {
    All,
    Pending,
    Keep,
    Duplicates,
    Suggestions,
    Aged,
    Knowledge,
    Archive,
    Hidden,
    Sources,
}

impl View {
    fn title(self) -> &'static str {
        match self {
            Self::All => "全部会话",
            Self::Pending => "待审阅",
            Self::Keep => "已保留",
            Self::Duplicates => "重复会话",
            Self::Knowledge => "知识库",
            Self::Suggestions => "清理建议",
            Self::Aged => "旧会话复查",
            Self::Archive => "本地归档",
            Self::Hidden => "已隐藏",
            Self::Sources => "数据来源",
        }
    }
    fn glyph(self) -> &'static str {
        match self {
            Self::All => "inbox",
            Self::Pending => "review",
            Self::Keep => "bookmark",
            Self::Duplicates => "copy",
            Self::Knowledge => "book",
            Self::Suggestions => "spark",
            Self::Aged => "clock",
            Self::Archive => "archive",
            Self::Hidden => "hidden",
            Self::Sources => "source",
        }
    }
    fn state(self) -> Option<ReviewState> {
        match self {
            Self::Pending | Self::Aged => Some(ReviewState::Pending),
            Self::Keep => Some(ReviewState::Keep),
            Self::Archive => Some(ReviewState::LocalArchive),
            Self::Hidden => Some(ReviewState::Hidden),
            _ => None,
        }
    }
    fn sessions(self) -> bool {
        !matches!(self, Self::Knowledge | Self::Sources)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Summary,
    Messages,
    Links,
}

enum Dialog {
    Ai(AiPage),
    Preview(Preview),
    AllowText(String, String),
    Rediscover,
    Edit {
        reference: String,
        session_id: String,
        kind: AssetKind,
        quote: String,
        revising: Option<(String, u32)>,
    },
    More,
    Providers,
    Tag,
    Filters,
    Domain,
    Register {
        provider: Provider,
        content: bool,
    },
    Revoke {
        id: String,
        project: String,
    },
    Evidence {
        ev: Evidence,
    },
    Export(ExportPreview),
    Themes,
    Help,
}

#[derive(Clone)]
enum Ui {
    Ai(AiCmd),
    Navigate(View),
    SelectSuggestions,
    ToggleDiscovery,
    AllowText(String, String),
    Rediscover,
    Project(Option<String>),
    Provider(Option<Provider>),
    Filters,
    Reset,
    ClassFilter(Option<SessionClass>),
    Time(Option<u32>),
    ArchiveFilter(Option<Archive>),
    Select(String),
    Check(String),
    ClearChecks,
    Page(bool),
    MessagePage(bool),
    Section(Section),
    ToggleReasons,
    OpenSession(String, Option<String>),
    Review(ReviewAction),
    More,
    Providers,
    Tag,
    Inspect(String),
    ReadOnce,
    Draft(String, AssetKind),
    Kind(AssetKind),
    Edit,
    Version(usize),
    Copy(String),
    Refresh,
    CancelScan,
    Close,
    Submit,
    Domain,
    Register,
    SourceProvider(Provider),
    ToggleContent,
    Choose(usize),
    Revoke(String, String),
    Export,
    ExportPage(usize),
    Help,
    Themes,
    ShowTheme(usize),
    RemoveTheme(usize),
    ImportTheme,
    Market,
    Dismiss,
    ClearSearch,
}

struct Filters {
    class: Option<SessionClass>,
    days: Option<u32>,
    archive: Option<Archive>,
    tag: Option<String>,
}
impl Filters {
    fn empty() -> Self {
        Self {
            class: None,
            days: None,
            archive: None,
            tag: None,
        }
    }
    fn active(&self) -> bool {
        self.class.is_some() || self.days.is_some() || self.archive.is_some() || self.tag.is_some()
    }
}

pub struct Dashboard {
    model: ai::Settings,
    analysis: ai::Workspace,
    app: Manager,
    locations: Option<session_app::DevicePaths>,
    automatic: bool,
    pending_refresh: bool,
    themes: Shelf,
    focus: FocusHandle,
    search: Entity<TextInput>,
    phrase: String,
    view: View,
    project: Option<String>,
    provider: Option<Provider>,
    filters: Filters,
    filter_draft: Filters,
    page: usize,
    more: bool,
    counts: Vec<Counts>,
    results: Vec<Hit>,
    selected: Option<String>,
    checks: BTreeSet<String>,
    detail: Option<Detail>,
    section: Section,
    show_reasons: bool,
    wide_detail: bool,
    message_page: usize,
    anchor: Option<String>,
    library: Vec<Asset>,
    versions: Vec<Asset>,
    version_index: usize,
    registrations: Vec<Registration>,
    dialog: Option<Dialog>,
    fields: Vec<Entity<TextInput>>,
    notice: Option<(bool, String)>,
    list_scroll: ScrollHandle,
    panel_scroll: ScrollHandle,
    busy: Option<Arc<AtomicBool>>,
    query_no: u64,
    export_page: usize,
    small: bool,
}

impl Dashboard {
    pub fn new(
        app: Manager,
        locations: Option<session_app::DevicePaths>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx.new(|cx| TextInput::new("搜索会话、消息或错误码", "", 200, cx));
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        cx.observe(&search, |this, search, cx| {
            let input = search.read(cx);
            if input.composing() || this.phrase == input.value() {
                return;
            }
            this.phrase = input.value().to_owned();
            this.query_no += 1;
            let seq = this.query_no;
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(135))
                    .await;
                this.update(cx, |this, cx| {
                    if seq == this.query_no {
                        this.reset_page();
                        this.reload(cx);
                    }
                })
                .ok();
            })
            .detach();
        })
        .detach();
        let mut dashboard = Self {
            model: ai::Settings::new(app.config()),
            analysis: ai::Workspace::default(),
            automatic: app.discovery_enabled().unwrap_or(false),
            locations,
            themes: Shelf::new(&app.config().base),
            app,
            focus,
            search,
            phrase: String::new(),
            view: View::All,
            project: None,
            provider: None,
            filters: Filters::empty(),
            filter_draft: Filters::empty(),
            page: 0,
            more: false,
            counts: Vec::new(),
            results: Vec::new(),
            selected: None,
            checks: BTreeSet::new(),
            detail: None,
            section: Section::Summary,
            show_reasons: false,
            wide_detail: false,
            message_page: 0,
            anchor: None,
            library: Vec::new(),
            versions: Vec::new(),
            version_index: 0,
            registrations: Vec::new(),
            dialog: None,
            fields: Vec::new(),
            notice: None,
            list_scroll: ScrollHandle::new(),
            panel_scroll: ScrollHandle::new(),
            busy: None,
            pending_refresh: false,
            query_no: 0,
            export_page: 0,
            small: false,
        };
        dashboard.reload(cx);
        dashboard.arm_discovery(cx);
        if dashboard.model.onboarding {
            dashboard.open(Dialog::Ai(AiPage::Welcome), &[], window, cx);
        }
        dashboard
    }

    fn device(&self) -> bool {
        self.app.config().domain == "device"
    }
    fn reset_page(&mut self) {
        self.page = 0;
        self.selected = None;
        self.checks.clear();
        self.list_scroll.set_offset(Default::default());
        self.panel_scroll.set_offset(Default::default());
        self.section = Section::Summary;
        self.anchor = None;
    }

    fn filter(&self) -> Filter {
        Filter {
            project: self.project.clone(),
            provider: self.provider,
            archive: self.filters.archive,
            review: self.view.state(),
            class: self.filters.class,
            tag: self.filters.tag.clone(),
            query: self.phrase.clone(),
            since: self.filters.days.map(|d| unix_now() - i64::from(d) * 86400),
            until: (self.view == View::Aged).then(|| unix_now() - 30 * 86400),
            only_duplicates: self.view == View::Duplicates,
            only_suggestions: self.view == View::Suggestions,
            offset: self.page * PAGE,
            limit: PAGE + 1,
            ..Default::default()
        }
    }

    fn reset_search(&mut self, cx: &mut Context<Self>) {
        self.query_no += 1;
        self.phrase.clear();
        self.search.update(cx, |input, cx| input.set("", cx));
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        self.pending_refresh = false;
        if let Err(e) = self.load() {
            self.results.clear();
            self.detail = None;
            self.library.clear();
            self.versions.clear();
            self.selected = None;
            self.notice = Some((true, e.to_string()));
        }
        cx.notify();
    }

    fn load(&mut self) -> Result<()> {
        self.counts = self.app.counts()?;
        self.registrations = self.app.registrations()?;
        self.detail = None;
        self.results.clear();
        self.library.clear();
        self.versions.clear();
        self.more = false;
        if self.view == View::Sources {
            return Ok(());
        }
        if self.view == View::Knowledge {
            self.library = self.app.assets(
                self.project.as_deref(),
                &self.phrase,
                self.page * PAGE,
                PAGE + 1,
            )?;
            self.more = self.library.len() > PAGE;
            self.library.truncate(PAGE);
            let id = self
                .selected
                .as_ref()
                .filter(|id| self.library.iter().any(|a| a.id == **id))
                .cloned()
                .or_else(|| self.library.first().map(|a| a.id.clone()));
            if let Some(id) = id {
                self.choose(&id)?;
            } else {
                self.selected = None;
            }
        } else {
            self.results = self.app.search(&self.filter())?;
            self.more = self.results.len() > PAGE;
            self.results.truncate(PAGE);
            self.checks
                .retain(|id| self.results.iter().any(|h| h.card.id() == *id));
            let id = self
                .selected
                .as_ref()
                .filter(|id| self.results.iter().any(|h| h.card.id() == **id))
                .cloned()
                .or_else(|| self.results.first().map(|h| h.card.id()));
            if let Some(id) = id {
                self.choose(&id)?;
            } else {
                self.selected = None;
            }
        }
        Ok(())
    }

    fn choose(&mut self, id: &str) -> Result<()> {
        self.panel_scroll.set_offset(Default::default());
        self.anchor = None;
        self.section = Section::Summary;
        self.message_page = 0;
        if self.view == View::Knowledge {
            self.versions = self.app.versions(id)?;
            self.version_index = 0;
        } else {
            self.detail = Some(self.app.detail(id)?);
            let anchor = self
                .results
                .iter()
                .find(|h| h.card.id() == id)
                .and_then(|h| h.evidence.clone());
            self.show_anchor(anchor);
        }
        self.selected = Some(id.to_string());
        Ok(())
    }

    fn show_anchor(&mut self, reference: Option<String>) {
        if let (Some(detail), Some(reference)) = (&self.detail, &reference) {
            let id = detail.card.id();
            if let Some(pos) = detail
                .messages
                .iter()
                .position(|m| m.reference(&id) == *reference)
            {
                self.section = Section::Messages;
                self.message_page = pos / MESSAGES;
                self.anchor = Some(reference.clone());
                self.panel_scroll.scroll_to_top_of_item(pos % MESSAGES);
            }
        }
    }

    fn targets(&self) -> Vec<String> {
        if !self.checks.is_empty() {
            self.checks.iter().cloned().collect()
        } else {
            self.selected.clone().into_iter().collect()
        }
    }
}

impl Drop for Dashboard {
    fn drop(&mut self) {
        self.analysis.clear();
        if let Some(c) = &self.busy {
            c.store(true, Ordering::Relaxed);
        }
        if let Some(Dialog::Preview(Preview {
            confirmation: Some(token),
            ..
        })) = &self.dialog
        {
            let _ = self.app.cancel(token);
        }
    }
}
