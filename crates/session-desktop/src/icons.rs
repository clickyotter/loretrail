//! Original single-stroke icons. All paths are embedded, no web requests.
use gpui::{AssetSource, SharedString, prelude::*, px, rgb, svg};
use std::borrow::Cow;

pub struct Icons;

impl AssetSource for Icons {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        match path {
            "mark.svg" => {
                return Ok(Some(Cow::Borrowed(include_bytes!(
                    "../../../docs/mark.svg"
                ))));
            }
            "orbit-book.webp" => {
                return Ok(Some(Cow::Borrowed(include_bytes!(
                    "../../../docs/orbit-book.webp"
                ))));
            }
            "ridgeline.svg" => {
                return Ok(Some(Cow::Borrowed(include_bytes!("../art/ridgeline.svg"))));
            }
            "trail.svg" => return Ok(Some(Cow::Borrowed(include_bytes!("../art/trail.svg")))),
            _ => {}
        }
        if let Some(data) = path
            .strip_prefix("dial-")
            .and_then(|s| s.strip_suffix(".svg"))
        {
            let mut args = data.split('-');
            let n = args.next().unwrap_or_default().parse::<u8>()?.min(100);
            let low = u32::from_str_radix(args.next().unwrap_or_default(), 16)?;
            let high = u32::from_str_radix(args.next().unwrap_or_default(), 16)?;
            // Two stops follow the current palette. A zero score has no arc or round end cap.
            let arc = if n == 0 {
                String::new()
            } else {
                let length = std::f32::consts::TAU * 44.;
                let dash = length * f32::from(n) / 100.;
                format!(
                    r##"<circle cx="50" cy="50" r="44" stroke="url(#score)" stroke-dasharray="{dash} {length}" transform="rotate(-90 50 50)" stroke-linecap="round"/>"##
                )
            };
            let end = u32::from_str_radix(args.next().unwrap_or_default(), 16)?;
            let dial = format!(
                r##"<svg width="192" height="192" viewBox="0 0 100 100" xmlns="http://www.w3.org/2000/svg">
                <defs><linearGradient id="score" x2=".45" y2="1"><stop stop-color="#{high:06x}"/><stop offset="1" stop-color="#{end:06x}"/></linearGradient></defs>
                <g fill="none" stroke-width="7"><circle cx="50" cy="50" r="44" stroke="#{low:06x}"/>{arc}</g></svg>"##
            );
            return Ok(Some(Cow::Owned(dial.into_bytes())));
        }
        let d = match path {
            "brand" => "M4 5.5 12 2l8 3.5-8 3.6z M4 10.9l8 3.6 8-3.6M4 16.5l8 3.7 8-3.7",
            "terminal" => "M3 6 12 2l9 4v12l-9 4-9-4Zm5 3 3 3-3 3m5 0h3",
            "sunburst" => {
                "M12 1v22M1 12h22M4.2 4.2l15.6 15.6m0-15.6L4.2 19.8M7.8 1.8l8.4 20.4M1.8 7.8l20.4 8.4M1.8 16.2l20.4-8.4M7.8 22.2l8.4-20.4"
            }
            "wave" => {
                "M2 7q7-4 13 4l4 3c-2 5-10 6-14 0L2 7Zm8 3c4-6 7 0 9-1l3-2q0 4-3 7m-12-4 .2.1"
            }
            "orbit" => {
                "M3 9a5 5 0 0 1 9-3 5 5 0 0 1 9 3v6a5 5 0 0 1-9 3 5 5 0 0 1-9-3Zm5 2v2m8-2v2"
            }
            "cube" => "m12 2 9 5v10l-9 5-9-5V7zm0 0L3 17h12L21 7H3l9 15",
            "nova" => "M12 2C11 8 8 11 2 12c6 1 9 4 10 10 1-6 4-9 10-10-6-1-9-4-10-10Z",
            "quill" => "M4 20 15 9M7 17V9l6-6h8v8l-6 6Zm5-5h7",
            "visor" => "M3 9q0-5 9-5t9 5v6q0 5-5 3l-4-2-4 2q-5 2-5-3Zm5 1v3m8-3v3",
            "command" => "m5 5 7 7-7 7m9-1h6",
            "ghost" => "M4 20V11a8 8 0 0 1 16 0v9l-4-3-4 3-4-3ZM9 10v2m6-2v2",
            "pi" => "M3 7h18M9 7q0 8-3 12M16 7v10q0 3 4 1",
            "pi-ring" => "M3 12a9 9 0 1 0 18 0 9 9 0 1 0-18 0M7 9h10m-7 0-1 7m5-7 1 7",
            "comet" => "M21 3 9 16m8-12a9 9 0 1 0 3 4",
            "kite" => "M3 4v16M20 4l-9 8 9 8M11 4v16",
            "arc" => "M3 18Q12-10 21 18M8 17q4-10 8 0",
            "wing" => "M3 5h18l-5 5H7Zm4 8h9l-4 6Z",
            "claw" => "M9 9 4 4q-3 9 5 11m6-6 5-5q3 9-5 11M9 10h6v7l-3 4-3-4Z",
            "braces" => "M8 3H6v6l-3 3 3 3v6h2M16 3h2v6l3 3-3 3v6h-2m-5-9h2",
            "zig" => "M5 5h14L5 19h14M8 12h8",
            "prism" => "M12 2 3 19h18ZM12 2v11l9 6m-9-6-9 6",
            "facet" => "M5 4h7a8 8 0 1 1 0 16H5Zm5 5 3 3-3 3",
            "kilo" => "M5 4v16M19 4 8 12l11 8",
            "bot" => "M3 8h18v12H3Zm9 0V3m-2 0h4m-6 9v3m8-3v3",
            "mount" => "M3 18V6l5 6 4-6 4 6 5-6v12",
            "bubble" => "M4 19l1-4a9 8 0 1 1 5 4ZM9 11h.1m6 0h.1",
            "weave" => "m12 2 4 7h6l-4 6 2 6-8-3-8 3 2-6-4-6h6z",
            "overview" => "M3 3h7v8H3zm11 0h7v5h-7zM3 15h7v6H3zm11-3h7v9h-7z",
            "branch" => {
                "M5 6a2 2 0 1 1 4 0 2 2 0 0 1-4 0m2 2v8m-2 2a2 2 0 1 1 4 0 2 2 0 0 1-4 0m11-12a2 2 0 1 1 4 0 2 2 0 0 1-4 0m2 2q0 6-6 6H7"
            }
            "sliders" => {
                "M3 7h3m4 0h11M3 17h10m4 0h4M6 7a2 2 0 1 0 4 0 2 2 0 1 0-4 0m7 10a2 2 0 1 0 4 0 2 2 0 1 0-4 0"
            }
            "inbox" => "M6 4h12q3 0 3 3v7q0 3-3 3h-8l-5 4v-4q-2 0-2-3V7q0-3 3-3ZM7 9h10M7 13h6",
            "review" => "M3 12a9 9 0 1 0 18 0 9 9 0 1 0-18 0M8 12l3 3 5-6",
            "bookmark" => "M6 3.5h12v17L12 17l-6 3.5z",
            "archive" => "M3 4h18v4H3z M5 8v12h14V8 M10 12h4",
            "eye" => "M2 12Q12-2 22 12 12 26 2 12Z M9 12a3 3 0 1 1 6 0 3 3 0 1 1-6 0",
            "hidden" => "M3 3l18 18M3 9l-1 3q5 7 12 6M7 6q9-3 15 6l-3 4M9 11q-1 4 4 4",
            "copy" => "M8 8h12v13H8zM15 5V3H4v13h1",
            "book" => "M12 6Q7 3 2.5 5v14Q8 17 12 20q4-3 9.5-1V5Q17 3 12 6v14",
            "folder" => "M3 5h7l2 2h9v12H3z",
            "source" => "M4 6c0-4 16-4 16 0s-16 4-16 0v12c0 4 16 4 16 0V6M4 12c0 4 16 4 16 0",
            "search" => "M17 10.5a6.5 6.5 0 1 1-13 0 6.5 6.5 0 1 1 13 0M15.5 15.5 21 21",
            "refresh" => "M20 4v6h-6M4 20v-6h6M20 10A8.2 8.2 0 0 0 5 7M4 14a8.2 8.2 0 0 0 15 3",
            "filter" => "M3 6h18M6 12h12M9 18h6",
            "check" => "M5 12l4 4L19 6",
            "up" => "M6 15l6-6 6 6",
            "down" => "M6 9l6 6 6-6",
            "right" => "M9 6l6 6-6 6",
            "left" => "M15 6l-6 6 6 6",
            "x" => "M6 6l12 12M6 18 18 6",
            "plus" => "M12 5v14M5 12h14",
            "shield" => "M12 3l8 3v5q0 7-8 10-8-3-8-10V6zM8 12l3 3 5-6",
            "link" => "M9 15l6-6M9 10l-3 3c-5 5 0 10 5 5l3-3M10 9l3-3c5-5 10 0 5 5l-3 3",
            "tag" => "M3 4h9l9 9-8 8-10-10zM8 8h.5",
            "info" => "M12 3a9 9 0 1 1 0 18 9 9 0 1 1 0-18M12 11v5m0-9v.3",
            "arrow" => "M5 19 19 5M8 5h11v11",
            "export" => "M12 3v12M7 8l5-5 5 5M4 14v6h16v-6",
            "clock" => "M12 3a9 9 0 1 0 0 18 9 9 0 1 0 0-18M12 7v5l3 2",
            "activity" => "M3 13h4l3-8 4 14 3-8 2 2h2",
            "palette" => {
                "M12 3a9 9 0 1 0 0 18h1a2 2 0 0 0 1-3.7 2 2 0 0 1 1-3.8h3C24 13 21 3 12 3M7 12h.4M9 8h.4M14 7h.4M17 10h.4"
            }
            "spark" => "M10 3q1 8 9 9-8 1-9 9-1-8-9-9 8-1 9-9ZM19 2v6m-3-3h6",
            "more" => "M5 12h.2M12 12h.2M19 12h.2",
            _ => return Ok(None),
        };
        let data = format!(
            r#"<svg width="24" height="24" viewBox="0 0 24 24" xmlns="http://www.w3.org/2000/svg"><path d="{d}" stroke="black" fill="none" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.8"/></svg>"#
        );
        Ok(Some(Cow::Owned(data.into_bytes())))
    }

    fn list(&self, _: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}

pub fn icon(id: &'static str, size: f32, color: u32) -> gpui::Svg {
    svg()
        .path(id)
        .size(px(size))
        .flex_shrink_0()
        .text_color(rgb(color))
}
