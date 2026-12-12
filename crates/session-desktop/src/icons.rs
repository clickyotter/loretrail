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
            "infinity.webp" => {
                return Ok(Some(Cow::Borrowed(include_bytes!(
                    "../../../docs/infinity.webp"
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
            let mut ticks = String::new();
            for i in 0..40 {
                let color = if i * 100 >= u32::from(n) * 40 {
                    low
                } else {
                    high
                };
                ticks.push_str(&format!(r##"<path d="M50 4v8" stroke="#{color:06x}" stroke-width="3.6" stroke-linecap="round" transform="rotate({} 50 50)"/>"##,i*9));
            }
            let dial = format!(
                r#"<svg width="256" height="256" viewBox="0 0 100 100" xmlns="http://www.w3.org/2000/svg">{ticks}</svg>"#
            );
            return Ok(Some(Cow::Owned(dial.into_bytes())));
        }
        let d = match path {
            "brand" => "M4 5.5 12 2l8 3.5-8 3.6z M4 10.9l8 3.6 8-3.6M4 16.5l8 3.7 8-3.7",
            "terminal" => "M4 6h16v13H4zM7 10l3 3-3 3m6 0h4",
            "sunburst" => {
                "M12 2v20M2 12h20M5 5l14 14M19 5 5 19M8 3l8 18M3 16l18-8M3 8l18 8M8 21 16 3"
            }
            "wave" => "M2 13q4-9 10 0t10 0M6 9q4-7 9-1m-9 9q5 5 11 1",
            "orbit" => "M12 8l4-4q7-3 5 5l-5 5M12 16l-4 4q-7 3-5-5l5-5M8 16l8-8",
            "inbox" => "M3 5h18v12H9l-5 4V5z M7 9h10M7 13h7",
            "review" => "M4 4h16v16H4z M8 12l3 3 5-6",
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
            "spark" => "M10 4q1 7 8 8-7 1-8 8-1-7-8-8 7-1 8-8zM19 2v6M16 5h6",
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
