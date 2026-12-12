//! Treat an extension as a bounded collection of inert color resources.
//! Never extract archives, evaluate JavaScript, resolve URLs or load fonts.
use super::{Colors, LIMIT, Theme, lum, mix};
use anyhow::{Context, Result, bail, ensure};
use serde_json::Value;
use session_providers::validate_path;
use std::{
    collections::BTreeMap,
    fs::File,
    io::{Cursor, Read},
    path::Path,
};

const MIB: u64 = 1 << 20;
const MAX_PACK: u64 = 24 * MIB;
const MAX_TEXT: u64 = 2 * MIB;
const MAX_TOTAL: u64 = 12 * MIB;
const MAX_ENTRIES: usize = 1500;

pub(super) fn label(name: &str) -> Result<String> {
    let name: String = name
        .trim()
        .chars()
        .filter(|c| {
            !c.is_control() && !matches!(*c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
        })
        .take(48)
        .collect();
    ensure!(!name.is_empty(), "主题名称为空");
    Ok(name)
}

fn color(value: &str, back: u32) -> Option<u32> {
    let h = value.trim().strip_prefix('#')?;
    if !h.as_bytes().iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    let x = u32::from_str_radix(h, 16).ok()?;
    match h.len() {
        3 | 4 => {
            let c = if h.len() == 4 { x >> 4 } else { x };
            let rgb = (((c >> 8) * 17) << 16) | ((((c >> 4) & 15) * 17) << 8) | ((c & 15) * 17);
            Some(if h.len() == 4 {
                mix(rgb, back, (x & 15) * 17)
            } else {
                rgb
            })
        }
        6 => Some(x),
        8 => Some(mix(x >> 8, back, x & 255)),
        _ => None,
    }
}

fn theme(name: &str, values: &Value) -> Result<Theme> {
    let raw = |key: &str| values.get(key).and_then(Value::as_str);
    let canvas = raw("editor.background")
        .and_then(|v| color(v, 0))
        .context("缺少有效的 editor.background 配色")?;
    let dark = lum(canvas) < 0.18;
    let get = |k: &str, default| raw(k).and_then(|v| color(v, canvas)).unwrap_or(default);
    let ink = get(
        "editor.foreground",
        get("foreground", if dark { 0xf2f5ff } else { 0x15202c }),
    );
    let blue = get(
        "textLink.foreground",
        if dark { 0x89bdff } else { 0x265993 },
    );
    let accent = get("focusBorder", get("button.background", blue));
    let surface = get("editorWidget.background", mix(ink, canvas, 7));
    let nav = get("sideBar.background", canvas);
    let violet = get("charts.purple", if dark { 0xb8a1ff } else { 0x7040a4 });
    let border = get("panel.border", get("sideBar.border", mix(ink, canvas, 42)));
    let tint = get("list.activeSelectionBackground", mix(accent, canvas, 39));
    Ok(Theme {
        name: label(name)?,
        colors: Colors {
            canvas,
            surface,
            nav,
            ink,
            accent,
            blue,
            violet,
            border,
            tint,
        }
        .normalize(),
    })
}

fn parse(text: &str) -> Result<Value> {
    let text = text.trim_start_matches('\u{feff}');
    // Strip comments and trailing commas outside quoted strings, then keep
    // serde_json's normal recursion limit even on deliberately nested data.
    let mut buf = text.as_bytes().to_vec();
    let (mut i, mut quoted, mut comma) = (0, false, None);
    while i < buf.len() {
        let b = buf[i];
        if quoted {
            if b == b'\\' {
                i += 1;
            } else if b == b'"' {
                quoted = false;
            }
        } else if b == b'/' && buf.get(i + 1) == Some(&b'/') {
            while i < buf.len() && !matches!(buf[i], b'\n' | b'\r') {
                buf[i] = b' ';
                i += 1;
            }
            continue;
        } else if b == b'/' && buf.get(i + 1) == Some(&b'*') {
            let start = i;
            i += 2;
            while i + 1 < buf.len() && &buf[i..i + 2] != b"*/" {
                i += 1;
            }
            ensure!(i + 1 < buf.len(), "主题注释没有结束");
            i += 2;
            buf[start..i].fill(b' ');
            continue;
        } else if !b.is_ascii_whitespace() {
            if matches!(b, b']' | b'}')
                && let Some(pos) = comma
            {
                buf[pos] = b' ';
            }
            comma = (b == b',').then_some(i);
            quoted = b == b'"';
        }
        i += 1;
    }
    serde_json::from_slice(&buf).context("无法解析 JSON / JSONC 主题")
}

pub(super) fn vscode(text: &str, fallback: &str) -> Result<Theme> {
    let value = parse(text)?;
    theme(value["name"].as_str().unwrap_or(fallback), &value["colors"])
}

fn css(text: &str, name: &str) -> Result<Vec<Theme>> {
    let mut out = Vec::new();
    for rule in text.split('}') {
        let Some((selector, block)) = rule.rsplit_once('{') else {
            continue;
        };
        let mut values = serde_json::Map::new();
        for pair in block.split(';') {
            let Some((key, v)) = pair.split_once(':') else {
                continue;
            };
            let key = match key.trim() {
                "--dsw-alias-bg-base" => "editor.background",
                "--dsw-alias-bg-layer-1" => "editorWidget.background",
                "--dsw-alias-bg-module-platform" => "sideBar.background",
                "--dsw-alias-label-primary" => "editor.foreground",
                "--dsw-alias-brand-primary" => "focusBorder",
                "--dsw-alias-button-info-fill" => "textLink.foreground",
                "--dsw-alias-bg-multi-select" => "list.activeSelectionBackground",
                "--dsw-alias-border-l3" => "panel.border",
                _ => continue,
            };
            values.insert(key.into(), Value::String(v.trim().to_owned()));
        }
        if values.contains_key("editor.background") {
            let suffix = if selector.contains("data-ds-dark-theme") {
                " · Dark"
            } else if selector.contains("data-dsh-theme") {
                " · Light"
            } else {
                ""
            };
            let title = format!("{}{suffix}", name.chars().take(38).collect::<String>());
            out.push(theme(&title, &Value::Object(values))?);
            ensure!(out.len() <= LIMIT, "主题数量过多");
        }
    }
    ensure!(!out.is_empty(), "未找到 DSH 的 --dsw-alias-bg-base 配色");
    Ok(out)
}

fn dsh_pack(value: &Value) -> Result<Vec<Theme>> {
    let mut out = Vec::new();
    for item in value.as_array().context("未找到 DSH 主题集合")? {
        let name = item["name"]
            .as_str()
            .or_else(|| item["id"].as_str())
            .context("缺少主题名")?;
        out.extend(css(item["css"].as_str().context("缺少静态 CSS")?, name)?);
        ensure!(out.len() <= LIMIT, "主题数量过多");
    }
    ensure!(!out.is_empty(), "主题包为空");
    Ok(out)
}

fn safe(name: &str) -> Result<&str> {
    let name = name.strip_prefix("./").unwrap_or(name);
    ensure!(
        !name.contains(['\\', ':', '\0'])
            && name
                .split('/')
                .all(|s| !matches!(s, "" | ".." | ".") && !s.ends_with([' ', '.'])),
        "主题包含无效或越界路径"
    );
    Ok(name)
}

fn bounded(reader: impl Read, max: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    reader.take(max + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= max, "主题文件过大");
    Ok(bytes)
}

fn local(path: &Path, max: u64) -> Result<Vec<u8>> {
    validate_path(path)?;
    let meta = path.metadata()?;
    ensure!(
        meta.is_file() && meta.len() <= max,
        "请选择大小符合限制的本地文件"
    );
    bounded(File::open(path)?, max)
}

// Package references may inherit colors from another file in the same folder
// or a subfolder. Never follow external URLs or resolve a parent traversal.
fn extension_colors(
    path: &str,
    read: &mut impl FnMut(&str) -> Result<String>,
    depth: u8,
) -> Result<Value> {
    ensure!(depth < 8, "主题继承层数过多或存在循环");
    let path = safe(path)?;
    ensure!(
        path.ends_with(".json") || path.ends_with(".jsonc"),
        "仅支持 JSON 或 JSONC 主题"
    );
    let mut value = parse(&read(path)?)?;
    if let Some(base) = value.get("include").and_then(Value::as_str) {
        let directory = path.rsplit_once('/').map_or("", |(parent, _)| parent);
        let base = safe(base)?;
        let next = if directory.is_empty() {
            base.to_owned()
        } else {
            format!("{directory}/{base}")
        };
        let mut inherited = extension_colors(&next, read, depth + 1)?;
        let map = inherited["colors"]
            .as_object_mut()
            .context("基础主题缺少 colors")?;
        if let Some(overrides) = value["colors"].as_object() {
            map.extend(overrides.clone());
        }
        value["colors"] = inherited["colors"].take();
    }
    Ok(value)
}

fn package(manifest: &Value, mut read: impl FnMut(&str) -> Result<String>) -> Result<Vec<Theme>> {
    if let Some(themes) = manifest
        .pointer("/contributes/themes")
        .and_then(Value::as_array)
    {
        ensure!(
            !themes.is_empty() && themes.len() <= LIMIT,
            "清单没有主题或数量过多"
        );
        let mut out = vec![];
        for entry in themes {
            let path = safe(entry["path"].as_str().context("VS Code 清单缺少主题路径")?)?;
            let value = extension_colors(path, &mut read, 0)?;
            let name = entry["label"]
                .as_str()
                .filter(|s| !s.starts_with('%'))
                .or_else(|| value["name"].as_str())
                .unwrap_or("VS Code");
            let item = theme(name, &value["colors"])?;
            out.push(item);
        }
        return Ok(out);
    }
    if manifest["name"]
        .as_str()
        .is_some_and(|s| s == "dsh-theme" || s.ends_with("/dsh-theme"))
    {
        return dsh_pack(&parse(&read("lib/themes.data.json")?)?);
    }
    bail!("插件未声明支持的静态配色，请直接选择主题 JSON 或 CSS")
}

#[derive(Default)]
struct Resources {
    files: BTreeMap<String, String>,
    size: u64,
}

impl Resources {
    fn add(&mut self, path: &str, file: impl Read) -> Result<()> {
        let path = safe(path)?;
        if ![".json", ".jsonc", ".css"]
            .iter()
            .any(|suffix| path.ends_with(suffix))
        {
            return Ok(());
        }
        let content = bounded(file, MAX_TEXT)?;
        self.size += content.len() as u64;
        ensure!(self.size <= MAX_TOTAL, "主题资源总量过大");
        let entry = String::from_utf8(content).context("主题应为 UTF-8 文本")?;
        ensure!(
            self.files.insert(path.into(), entry).is_none(),
            "重复的主题路径"
        );
        Ok(())
    }
    fn finish(self) -> Result<Vec<Theme>> {
        if let Some((_, data)) = self
            .files
            .iter()
            .find(|(k, _)| k.ends_with("/themes.data.json") || k.as_str() == "themes.data.json")
        {
            return dsh_pack(&parse(data)?);
        }
        for (key, data) in &self.files {
            if let Some(prefix) = key.strip_suffix("package.json")
                && (prefix.is_empty() || prefix.ends_with('/'))
            {
                let value = parse(data)?;
                if value.pointer("/contributes/themes").is_some() {
                    let mut total = 0;
                    return package(&value, |name| {
                        let text = self
                            .files
                            .get(&format!("{prefix}{name}"))
                            .context("插件中未找到清单指定的主题")?;
                        total += text.len() as u64;
                        ensure!(total <= MAX_TOTAL, "主题资源总量过大");
                        Ok(text.clone())
                    });
                }
            }
        }
        let mut out = Vec::new();
        for (key, data) in self.files {
            if key.ends_with(".css") && data.contains("--dsw-alias-bg-base") {
                out.extend(css(
                    &data,
                    Path::new(&key)
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("DSH"),
                )?);
                ensure!(out.len() <= LIMIT, "主题数量过多");
            }
        }
        ensure!(!out.is_empty(), "包内没有可用的静态主题");
        Ok(out)
    }
}

pub fn read_themes(path: &Path) -> Result<Vec<Theme>> {
    let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("Theme");
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let mut resources = Resources::default();
    match ext.as_str() {
        "zip" | "vsix" => {
            let bytes = local(path, MAX_PACK)?;
            let mut archive =
                zip::ZipArchive::new(Cursor::new(bytes)).context("无法读取 ZIP / VSIX")?;
            ensure!(archive.len() <= MAX_ENTRIES, "插件包含太多文件");
            for i in 0..archive.len() {
                let file = archive.by_index(i)?;
                if file.is_dir() {
                    continue;
                }
                ensure!(!file.is_symlink(), "拒绝压缩包中的链接");
                let name = file.name().to_owned();
                resources.add(&name, file)?;
            }
            resources.finish()
        }
        "tgz" | "gz" => {
            let bytes = local(path, MAX_PACK)?;
            let decoder = flate2::read::GzDecoder::new(Cursor::new(bytes));
            let data = bounded(decoder, MAX_PACK)?;
            let mut archive = tar::Archive::new(Cursor::new(data));
            for (i, entry) in archive.entries()?.enumerate() {
                ensure!(i < MAX_ENTRIES, "插件包含太多文件");
                let file = entry?;
                let kind = file.header().entry_type();
                if kind.is_dir() {
                    continue;
                }
                ensure!(kind.is_file(), "拒绝链接和特殊文件");
                let key = file.path()?.to_str().context("无效路径")?.to_owned();
                resources.add(&key, file)?;
            }
            resources.finish()
        }
        "css" | "json" | "jsonc" => {
            let text = String::from_utf8(local(path, MAX_TEXT)?)?;
            if ext == "css" {
                return css(&text, name);
            }
            let value = parse(&text)?;
            if value.is_array() {
                return dsh_pack(&value);
            }
            if path.file_name().is_some_and(|s| s == "package.json") {
                let root = path.parent().context("缺少插件目录")?;
                let mut total = 0;
                return package(&value, |path| {
                    let bytes = local(&root.join(path), MAX_TEXT)?;
                    total += bytes.len() as u64;
                    ensure!(total <= MAX_TOTAL, "主题资源总量过大");
                    Ok(String::from_utf8(bytes)?)
                });
            }
            Ok(vec![theme(
                value["name"].as_str().unwrap_or(name),
                &value["colors"],
            )?])
        }
        _ => bail!("请选择 JSON、JSONC、CSS、VSIX、ZIP 或 TGZ 主题文件"),
    }
}
