use super::*;

/// Keep decorative surfaces in the user's palette, including imported light themes.
pub(super) fn wash(from: u32, to: u32) -> gpui::Background {
    gpui::linear_gradient(
        110.,
        gpui::linear_color_stop(rgb(from), 0.),
        gpui::linear_color_stop(rgb(to), 1.),
    )
}

pub(super) fn book(width: f32) -> Div {
    div()
        .w(px(width))
        .h(px(width * 2. / 3.))
        .rounded(px(14.))
        .overflow_hidden()
        .flex_shrink_0()
        .child(gpui::img("orbit-book.webp").size_full())
}

pub(super) fn score_dial(score: u8) -> Div {
    let c = colors();
    let (from, to) = if score >= 60 {
        (c.base.accent, c.base.blue)
    } else {
        (c.amber, c.amber)
    };
    row()
        .relative()
        .size(px(58.))
        .flex_shrink_0()
        .justify_center()
        .child(
            gpui::img(SharedString::from(format!(
                "dial-{score}-{:06x}-{from:06x}-{to:06x}.svg",
                c.base.border
            )))
            .absolute()
            .inset_0()
            .size_full(),
        )
        .child(bold(score.to_string(), 20., c.base.ink))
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
        .px(px(8.))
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
        .rounded(px(14.))
        .border_1()
        .border_color(rgb(colors().base.border))
        .p(px(18.))
        .gap(px(10.))
        .flex_shrink_0()
}
pub(super) fn heading(glyph: &'static str, title: impl Into<SharedString>) -> Div {
    row()
        .gap(px(8.))
        .child(icon(glyph, 17., colors().base.accent))
        .child(bold(title, 15., colors().base.ink))
}
fn provider_glyph(p: Provider) -> &'static str {
    match p {
        Provider::Codex => "terminal",
        Provider::Claude => "sunburst",
        Provider::Dsh => "wave",
        Provider::Workbuddy => "orbit",
        Provider::Qoder => "quill",
        Provider::Copilot => "visor",
        Provider::Cursor => "cube",
        Provider::Opencode => "command",
        Provider::Kiro => "ghost",
        Provider::Gemini => "nova",
        Provider::Pi => "pi",
        Provider::Omp => "pi-ring",
        Provider::Grok => "comet",
        Provider::Kimi => "kite",
        Provider::Antigravity => "arc",
        Provider::Hermes => "wing",
        Provider::Openclaw => "claw",
        Provider::Codebuddy => "braces",
        Provider::Zcode => "zig",
        Provider::Craft => "prism",
        Provider::Devin => "facet",
        Provider::Kilo => "kilo",
        Provider::GrokBot => "bot",
        Provider::Mimo => "mount",
        Provider::Doubao => "bubble",
        Provider::Qwen => "weave",
    }
}

pub(super) fn provider_mark(p: Provider) -> Div {
    use Provider::*;
    let c = colors();
    let (fg, bg) = match p {
        Codex | Qoder | Opencode | Pi | Hermes | Craft | Qwen => (c.base.accent, c.base.tint),
        Claude | Kimi | Openclaw | GrokBot | Kilo | Doubao => (c.amber, c.warm),
        Workbuddy | Gemini | Kiro | Omp | Antigravity | Zcode => (c.base.violet, c.lavender),
        Dsh | Copilot | Cursor | Grok | Codebuddy | Devin | Mimo => (c.base.blue, c.sky),
    };
    row()
        .justify_center()
        .size(px(23.))
        .rounded(px(7.))
        .flex_shrink_0()
        .bg(rgb(bg))
        .child(icon(provider_glyph(p), 16., fg))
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
    let glyph = match &event {
        Ui::Review(ReviewAction::Keep) => Some("bookmark"),
        Ui::Review(ReviewAction::Archive) => Some("archive"),
        Ui::Review(ReviewAction::Restore) => Some("refresh"),
        _ => None,
    };
    let id: SharedString = id.into();
    let show_icon = matches!(id.as_ref(), "protect" | "restore-view" | "local-archive");
    press(id, event, cx)
        .flex_shrink_0()
        .justify_center()
        .px(px(11.))
        .gap(px(6.))
        .h(px(34.))
        .rounded(px(9.))
        .bg(rgb(bg))
        .border_1()
        .border_color(rgb(edge))
        .when(primary && colors().orbit, |s| {
            s.bg(wash(colors().base.accent, 0x8acfff))
        })
        .when_some(glyph.filter(|_| show_icon), |s, g| {
            s.child(icon(g, 15., fg))
        })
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
    row()
        .px(px(11.))
        .mt(px(13.))
        .mb(px(5.))
        .gap(px(12.))
        .flex_shrink_0()
        .child(bold(label, 12., colors().sub))
        .child(div().flex_1().h(px(1.)).bg(rgb(colors().base.border)))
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
        .when(colors().orbit && glyph == "book", |s| s.child(book(224.)))
        .when(!colors().orbit || glyph != "book", |s| {
            s.child(
                row()
                    .size(px(46.))
                    .bg(rgb(colors().base.tint))
                    .rounded(px(14.))
                    .justify_center()
                    .mb(px(4.))
                    .child(icon(glyph, 23., colors().base.accent)),
            )
        })
        .child(bold(title.to_owned(), 16., colors().base.ink))
        .child(
            text(note.to_string(), 13., colors().muted)
                .text_center()
                .max_w(px(340.)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icons::Icons;
    use gpui::AssetSource;

    #[test]
    fn every_provider_has_its_own_embedded_glyph() {
        let mut paths = BTreeSet::new();
        for provider in Provider::ALL {
            let glyph = provider_glyph(provider);
            let path = Icons.load(glyph).unwrap().expect("missing provider icon");
            assert!(paths.insert(path), "duplicate glyph for {provider:?}");
        }
    }

    #[test]
    fn dial_uses_an_empty_track_at_zero_and_rejects_incomplete_keys() {
        let asset =
            |name| String::from_utf8(Icons.load(name).unwrap().unwrap().into_owned()).unwrap();
        assert!(!asset("dial-0-123456-abcdef-101030.svg").contains("stroke-dasharray"));
        assert!(asset("dial-100-123456-abcdef-101030.svg").contains("stroke-dasharray"));
        assert!(Icons.load("dial-12-aaaaaa.svg").is_err());
    }
}
