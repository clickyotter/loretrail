use super::*;

pub(super) fn score_dial(score: u8) -> Div {
    row()
        .relative()
        .size(px(72.))
        .flex_shrink_0()
        .justify_center()
        .child(
            gpui::img(SharedString::from(format!(
                "dial-{score}-{:06x}-{:06x}.svg",
                colors().base.border,
                if score >= 60 {
                    colors().base.accent
                } else {
                    colors().amber
                }
            )))
            .absolute()
            .inset_0()
            .size_full(),
        )
        .child(bold(score.to_string(), 25., colors().base.ink))
}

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
    text(s, 12., colors().muted).whitespace_nowrap()
}
pub(super) fn rule() -> Div {
    div()
        .w_full()
        .h(px(1.))
        .flex_shrink_0()
        .bg(rgb(colors().base.border))
}
pub(super) fn card() -> Div {
    col()
        .bg(rgb(colors().base.surface))
        .rounded(px(12.))
        .border_1()
        .border_color(rgb(colors().base.border))
        .p(px(17.))
        .gap(px(10.))
        .flex_shrink_0()
}
pub(super) fn heading(glyph: &'static str, title: impl Into<SharedString>) -> Div {
    row()
        .gap(px(8.))
        .child(icon(glyph, 17., colors().base.accent))
        .child(bold(title, 15., colors().base.ink))
}
pub(super) fn provider_mark(p: Provider) -> Div {
    if p.extended() {
        let pair = match p {
            Provider::Qoder => "Qo",
            Provider::Copilot => "Co",
            Provider::Cursor => "Cu",
            Provider::Opencode => "Oc",
            Provider::Kiro => "Ki",
            Provider::Gemini => "Ge",
            Provider::Pi => "Pi",
            Provider::Omp => "Om",
            Provider::Grok => "Gr",
            Provider::Kimi => "Km",
            Provider::Antigravity => "Ag",
            Provider::Hermes => "He",
            Provider::Openclaw => "Cl",
            Provider::Codebuddy => "Cb",
            Provider::Zcode => "Zc",
            Provider::Craft => "Cr",
            Provider::Devin => "De",
            Provider::Kilo => "Kl",
            Provider::GrokBot => "Gb",
            Provider::Mimo => "Mi",
            Provider::Doubao => "Db",
            Provider::Qwen => "Qw",
            _ => "·",
        };
        let (fg, bg) = [
            (colors().base.accent, colors().base.tint),
            (colors().base.blue, colors().sky),
            (colors().amber, colors().warm),
            (colors().base.violet, colors().lavender),
        ][p.slug().bytes().map(usize::from).sum::<usize>() % 4];
        return row()
            .justify_center()
            .size(px(23.))
            .rounded(px(6.))
            .flex_shrink_0()
            .bg(rgb(bg))
            .child(bold(pair, 11.5, fg));
    }
    let (glyph, fg, bg) = match p {
        Provider::Codex => ("terminal", colors().base.accent, colors().base.tint),
        Provider::Claude => ("sunburst", colors().amber, colors().warm),
        Provider::Dsh => ("wave", colors().base.blue, colors().sky),
        Provider::Workbuddy => ("orbit", colors().base.violet, colors().lavender),
        _ => ("brand", colors().base.accent, colors().base.tint),
    };
    row()
        .justify_center()
        .size(px(23.))
        .rounded(px(6.))
        .flex_shrink_0()
        .bg(rgb(bg))
        .child(icon(glyph, 16., fg))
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
    let bg = if primary {
        colors().base.accent
    } else {
        colors().base.surface
    };
    let fg = if primary {
        colors().on_accent
    } else {
        colors().body
    };
    let edge = if primary {
        colors().base.accent
    } else {
        colors().base.border
    };
    press(id, event, cx)
        .flex_shrink_0()
        .justify_center()
        .px(px(12.))
        .h(px(33.))
        .rounded(px(7.))
        .bg(rgb(bg))
        .border_1()
        .border_color(rgb(edge))
        .hover(move |s| {
            s.bg(rgb(if primary {
                colors().pressed
            } else {
                colors().hover
            }))
        })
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
        .hover(|s| s.bg(rgb(colors().base.tint)))
        .child(
            text(label, 12.5, colors().base.accent)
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
        .when(active, |s| s.bg(rgb(colors().base.tint)))
        .hover(|s| s.bg(rgb(colors().hover)))
        .child(
            text(
                label,
                12.5,
                if active {
                    colors().base.accent
                } else {
                    colors().muted
                },
            )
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
        .hover(|s| s.bg(rgb(colors().hover)))
        .child(icon(glyph, 17., colors().muted))
}

pub(super) fn input_field(input: &Entity<TextInput>) -> Div {
    row()
        .w_full()
        .bg(rgb(colors().base.surface))
        .border_1()
        .border_color(rgb(colors().base.border))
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
    bold(label, 11.5, colors().muted)
        .px(px(12.))
        .mt(px(13.))
        .mb(px(4.))
        .flex_shrink_0()
}

pub(super) fn class_badge(class: SessionClass) -> Div {
    match class {
        SessionClass::Work => badge("工作", colors().base.blue, colors().sky),
        SessionClass::Casual => badge("闲聊", colors().amber, colors().warm),
        SessionClass::Mixed => badge("混合", colors().base.violet, colors().lavender),
        SessionClass::Unknown => badge("未判定", colors().muted, colors().base.canvas),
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
                .bg(rgb(colors().base.tint))
                .rounded(px(14.))
                .justify_center()
                .mb(px(4.))
                .child(icon(glyph, 23., colors().base.accent)),
        )
        .child(bold(title.to_owned(), 16., colors().base.ink))
        .child(
            text(note.to_string(), 13., colors().muted)
                .text_center()
                .max_w(px(340.)),
        )
}
