use super::*;

pub(super) const NAV: u32 = 0x172534;
pub(super) const NAV_HOVER: u32 = 0x233647;
pub(super) const NAV_SUB: u32 = 0x9dadbe;
pub(super) const INK: u32 = 0x182734;
pub(super) const BODY: u32 = 0x394959;
pub(super) const MUTED: u32 = 0x657587;
pub(super) const SUB: u32 = 0x8492a2;
pub(super) const BORDER: u32 = 0xe1e7ed;
pub(super) const WHITE: u32 = 0xffffff;
pub(super) const BG: u32 = 0xf5f7f9;
pub(super) const GREEN: u32 = 0x087c68;
pub(super) const TINT: u32 = 0xe4f5ef;
pub(super) const SEA: u32 = 0x65dcc0;
pub(super) const AMBER: u32 = 0xa65a10;
pub(super) const WARM: u32 = 0xfff1dd;
pub(super) const RED: u32 = 0xb94334;
pub(super) const ROSE: u32 = 0xfdebe8;
pub(super) const BLUE: u32 = 0x3e64a7;
pub(super) const SKY: u32 = 0xeaf1fe;

pub(super) fn row() -> Div {
    div().flex().flex_row().items_center().min_w_0()
}
pub(super) fn col() -> Div {
    div().flex().flex_col().min_w_0().min_h_0()
}
pub(super) fn spacer() -> Div {
    div().flex_1().min_w_0()
}
pub(super) fn text(s: impl Into<SharedString>, size: f32, color: u32) -> Div {
    div()
        .text_size(px(size))
        .line_height(px(size * 1.62))
        .text_color(rgb(color))
        .child(s.into())
}
pub(super) fn bold(s: impl Into<SharedString>, size: f32, color: u32) -> Div {
    text(s, size, color).font_weight(FontWeight::SEMIBOLD)
}
pub(super) fn badge(s: impl Into<SharedString>, fg: u32, bg: u32) -> Div {
    text(s, 11.5, fg)
        .font_weight(FontWeight::MEDIUM)
        .bg(rgb(bg))
        .rounded(px(5.))
        .px(px(7.))
        .py(px(2.))
        .flex_shrink_0()
        .whitespace_nowrap()
}
pub(super) fn meta(s: impl Into<SharedString>) -> Div {
    text(s, 12., MUTED).whitespace_nowrap()
}
pub(super) fn rule() -> Div {
    div().w_full().h(px(1.)).flex_shrink_0().bg(rgb(BORDER))
}
pub(super) fn card() -> Div {
    col()
        .bg(rgb(WHITE))
        .rounded(px(11.))
        .border_1()
        .border_color(rgb(BORDER))
        .p(px(17.))
        .gap(px(10.))
        .flex_shrink_0()
}
pub(super) fn heading(glyph: &'static str, title: impl Into<SharedString>) -> Div {
    row()
        .gap(px(8.))
        .child(icon(glyph, 17., GREEN))
        .child(bold(title, 14., INK))
}
pub(super) fn provider_mark(p: Provider) -> Div {
    let (mark, fg, bg) = match p {
        Provider::Codex => ("C", 0x07624e, 0xd9f1e8),
        Provider::Claude => ("A", 0x98472b, 0xfce8de),
        Provider::Dsh => ("D", 0x345cc5, 0xe2ebff),
        Provider::Workbuddy => ("W", 0x7854ae, 0xf0e8fc),
    };
    row()
        .justify_center()
        .size(px(24.))
        .rounded(px(7.))
        .flex_shrink_0()
        .bg(rgb(bg))
        .child(bold(mark, 13., fg).font_family("Segoe UI"))
}

pub(super) fn press(
    id: impl Into<SharedString>,
    event: Ui,
    cx: &mut Context<Dashboard>,
) -> Stateful<Div> {
    let id: SharedString = id.into();
    row()
        .id(id)
        .cursor_pointer()
        .on_click(cx.listener(move |this, _event, window, cx| {
            cx.stop_propagation();
            this.dispatch(event.clone(), window, cx);
        }))
}

pub(super) fn button(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    event: Ui,
    primary: bool,
    cx: &mut Context<Dashboard>,
) -> Stateful<Div> {
    let bg = if primary { GREEN } else { WHITE };
    let fg = if primary { WHITE } else { BODY };
    let edge = if primary { GREEN } else { BORDER };
    press(id, event, cx)
        .flex_shrink_0()
        .justify_center()
        .px(px(12.))
        .h(px(33.))
        .rounded(px(7.))
        .bg(rgb(bg))
        .border_1()
        .border_color(rgb(edge))
        .hover(move |s| s.bg(rgb(if primary { 0x056958 } else { 0xf2f6f8 })))
        .child(
            text(label, 13., fg)
                .font_weight(FontWeight::MEDIUM)
                .whitespace_nowrap(),
        )
}

pub(super) fn link(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    event: Ui,
    cx: &mut Context<Dashboard>,
) -> Stateful<Div> {
    press(id, event, cx)
        .flex_shrink_0()
        .rounded(px(5.))
        .px(px(6.))
        .h(px(26.))
        .hover(|s| s.bg(rgb(TINT)))
        .child(
            text(label, 12.5, GREEN)
                .font_weight(FontWeight::MEDIUM)
                .whitespace_nowrap(),
        )
}

pub(super) fn chip(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    active: bool,
    event: Ui,
    cx: &mut Context<Dashboard>,
) -> Stateful<Div> {
    press(id, event, cx)
        .flex_shrink_0()
        .rounded(px(6.))
        .px(px(10.))
        .h(px(29.))
        .when(active, |s| s.bg(rgb(TINT)))
        .hover(|s| s.bg(rgb(0xe6f1ee)))
        .child(
            text(label, 12.5, if active { GREEN } else { MUTED })
                .font_weight(if active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .whitespace_nowrap(),
        )
}

pub(super) fn icon_button(
    id: impl Into<SharedString>,
    glyph: &'static str,
    event: Ui,
    cx: &mut Context<Dashboard>,
) -> Stateful<Div> {
    press(id, event, cx)
        .size(px(30.))
        .flex_shrink_0()
        .justify_center()
        .rounded(px(6.))
        .hover(|s| s.bg(rgb(0xe9eff2)))
        .child(icon(glyph, 17., MUTED))
}

pub(super) fn input_field(input: &Entity<TextInput>) -> Div {
    row()
        .w_full()
        .bg(rgb(WHITE))
        .border_1()
        .border_color(rgb(0xd6dfe7))
        .rounded(px(7.))
        .h(px(38.))
        .px(px(10.))
        .child(input.clone())
}

pub(super) fn short_time(ts: i64) -> String {
    let formatted = date_time(ts);
    if formatted.len() != 16 || !formatted.is_ascii() {
        return "未知".into();
    }
    let now = date_time(unix_now());
    if now.get(..10) == formatted.get(..10) {
        formatted[11..].to_owned()
    } else {
        formatted[5..10].to_string()
    }
}

pub(super) fn nav_label(label: &'static str) -> Div {
    bold(label, 11.5, NAV_SUB)
        .px(px(12.))
        .mt(px(18.))
        .mb(px(6.))
        .flex_shrink_0()
}

pub(super) fn class_badge(class: SessionClass) -> Div {
    match class {
        SessionClass::Work => badge("工作", BLUE, SKY),
        SessionClass::Casual => badge("闲聊", 0x87633b, 0xf7eee1),
        SessionClass::Mixed => badge("混合", 0x7854ae, 0xf0e8fc),
        SessionClass::Unknown => badge("未判定", MUTED, BG),
    }
}

pub(super) fn empty(glyph: &'static str, title: &str, note: &str) -> Div {
    col()
        .flex_1()
        .items_center()
        .justify_center()
        .p(px(24.))
        .gap(px(8.))
        .child(
            row()
                .size(px(46.))
                .bg(rgb(TINT))
                .rounded(px(14.))
                .justify_center()
                .mb(px(6.))
                .child(icon(glyph, 23., GREEN)),
        )
        .child(bold(title.to_owned(), 16., INK))
        .child(
            text(note.to_string(), 13., MUTED)
                .text_center()
                .max_w(px(340.)),
        )
}
