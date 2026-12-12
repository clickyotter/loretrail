//! Only normalized names and RGB values survive import. No plugin code or paths are persisted.
mod import;
#[cfg(test)]
mod tests;

use anyhow::{Context, Result, ensure};
pub use import::read_themes;
use serde::{Deserialize, Serialize};
use std::{
    cell::Cell,
    fs::File,
    io::{Read, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

const BUILTINS: [&str; 3] = [
    include_str!("../../../docs/themes/orbit.json"),
    include_str!("../../../docs/themes/trail.json"),
    include_str!("../../../docs/themes/iris.json"),
];
const LIMIT: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Colors {
    pub canvas: u32,
    pub surface: u32,
    pub nav: u32,
    pub ink: u32,
    pub accent: u32,
    pub blue: u32,
    pub violet: u32,
    pub border: u32,
    pub tint: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Theme {
    pub name: String,
    pub colors: Colors,
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub base: Colors,
    pub body: u32,
    pub muted: u32,
    pub sub: u32,
    pub hover: u32,
    pub on_accent: u32,
    pub amber: u32,
    pub warm: u32,
    pub red: u32,
    pub rose: u32,
    pub sky: u32,
    pub lavender: u32,
    pub pressed: u32,
    pub trail: bool,
    pub orbit: bool,
}

pub fn mix(fg: u32, bg: u32, weight: u32) -> u32 {
    let channel = |shift: u32| {
        ((((fg >> shift) & 255) * weight + ((bg >> shift) & 255) * (255 - weight) + 127) / 255)
            << shift
    };
    channel(16) | channel(8) | channel(0)
}

fn lum(c: u32) -> f32 {
    let linear = |shift: u32| {
        let s = ((c >> shift) & 255) as f32 / 255.;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    linear(16) * 0.2126 + linear(8) * 0.7152 + linear(0) * 0.0722
}

fn contrast(a: u32, b: u32) -> f32 {
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

fn readable(bg: u32) -> u32 {
    if lum(bg) > 0.179 { 0x000000 } else { 0xffffff }
}

impl Colors {
    fn normalize(mut self) -> Self {
        let bg = self.canvas;
        if contrast(self.ink, bg) < 4.5 {
            self.ink = readable(bg);
        }
        for c in [&mut self.surface, &mut self.nav, &mut self.tint] {
            if contrast(*c, self.ink) < 4.5 {
                *c = bg;
            }
        }
        for c in [&mut self.accent, &mut self.blue, &mut self.violet] {
            for _ in 0..10 {
                if [bg, self.surface, self.nav, self.tint]
                    .iter()
                    .all(|&v| contrast(*c, v) >= 4.5)
                {
                    break;
                }
                *c = mix(self.ink, *c, 80);
            }
        }
        self
    }

    fn palette(self, trail: bool) -> Palette {
        let base = self.normalize();
        let ink = base.ink;
        let bg = base.surface;
        let dark = lum(bg) < 0.18;
        let (amber, red) = if dark {
            (0xffb783, 0xff8e99)
        } else {
            (0x9b461e, 0xab2639)
        };
        let soften = |color| mix(color, bg, if dark { 34 } else { 23 });
        let tone = |weight| {
            let c = mix(ink, bg, weight);
            if [base.nav, bg, base.canvas, base.tint]
                .iter()
                .all(|&v| contrast(c, v) >= 4.5)
            {
                c
            } else {
                ink
            }
        };
        Palette {
            base,
            body: tone(217),
            muted: tone(175),
            sub: tone(161),
            hover: mix(ink, base.nav, 18),
            on_accent: readable(base.accent),
            pressed: mix(if dark { 0xffffff } else { 0 }, base.accent, 30),
            amber,
            warm: soften(amber),
            red,
            rose: soften(red),
            sky: soften(base.blue),
            lavender: soften(base.violet),
            trail,
            orbit: false,
        }
    }
}

// GPUI renders this single dashboard and its text inputs on the foreground thread.
// The asset loader gets explicit RGB values in the image key, including after preview.
thread_local! { static CURRENT: Cell<Palette> = Cell::new(builtin(0).colors.palette(false)); }
pub fn palette() -> Palette {
    CURRENT.get()
}
fn builtin(i: usize) -> Theme {
    import::vscode(BUILTINS[i], "LoreTrail").expect("embedded theme")
}

#[derive(Serialize, Deserialize, Clone, Default)]
struct Preferences {
    selected: usize,
    imported: Vec<Theme>,
}

pub struct Shelf {
    file: PathBuf,
    saved: Preferences,
    pub list: Vec<Theme>,
    pub selected: usize,
}

impl Shelf {
    pub fn new(base: &Path) -> Self {
        let file = base.join("themes-v1.json");
        let saved = Self::load(&file).unwrap_or_default();
        let mut shelf = Self {
            file,
            saved,
            list: vec![],
            selected: 0,
        };
        shelf.reset();
        shelf
    }
    fn load(path: &Path) -> Result<Preferences> {
        session_providers::validate_path(path)?;
        let file = File::open(path)?;
        ensure!(file.metadata()?.is_file(), "主题设置文件无效");
        let mut saved: Preferences = serde_json::from_reader(file.take(128 * 1024))?;
        ensure!(
            saved.imported.len() <= LIMIT && saved.selected < BUILTINS.len() + saved.imported.len(),
            "主题设置无效"
        );
        for t in &mut saved.imported {
            t.name = import::label(&t.name)?;
            let c = t.colors;
            ensure!(
                [
                    c.canvas, c.surface, c.nav, c.ink, c.accent, c.blue, c.violet, c.border, c.tint
                ]
                .into_iter()
                .all(|n| n <= 0xffffff),
                "颜色无效"
            );
            t.colors = c.normalize();
        }
        Ok(saved)
    }
    pub fn reset(&mut self) {
        self.list = (0..BUILTINS.len())
            .map(builtin)
            .chain(self.saved.imported.clone())
            .collect();
        self.show(self.saved.selected);
    }
    pub fn show(&mut self, index: usize) {
        if let Some(theme) = self.list.get(index) {
            self.selected = index;
            let mut palette = theme.colors.palette(index == 1);
            palette.orbit = index == 0;
            CURRENT.set(palette);
        }
    }
    pub fn add(&mut self, items: Vec<Theme>) -> Result<()> {
        let mut next = self.list.clone();
        let mut first = None;
        for t in items {
            let index = if let Some(i) = next.iter().position(|item| item == &t) {
                i
            } else {
                next.push(t);
                next.len() - 1
            };
            first.get_or_insert(index);
        }
        ensure!(
            next.len() <= LIMIT + BUILTINS.len(),
            "最多保存 128 个外部配色，请先移除不用的主题"
        );
        let i = first.context("未找到可用的主题")?;
        self.list = next;
        self.show(i);
        Ok(())
    }
    pub fn remove(&mut self, i: usize) {
        if i < BUILTINS.len() || i >= self.list.len() {
            return;
        }
        self.list.remove(i);
        self.show(if self.selected == i {
            0
        } else {
            self.selected - usize::from(self.selected > i)
        });
    }
    pub fn external(i: usize) -> bool {
        i >= BUILTINS.len()
    }
    pub fn save(&mut self) -> Result<()> {
        let pref = Preferences {
            selected: self.selected,
            imported: self.list[BUILTINS.len()..].to_vec(),
        };
        let dir = self.file.parent().context("数据目录不可用")?;
        session_providers::validate_path(dir)?;
        let mut out = NamedTempFile::new_in(dir)?;
        out.write_all(&serde_json::to_vec(&pref)?)?;
        out.as_file().sync_all()?;
        out.persist(&self.file)
            .context("无法保存主题，请检查目录权限")?;
        self.saved = pref;
        Ok(())
    }
}
