use super::*;
use std::{fs, io::Cursor};
use tempfile::tempdir;

const CODE: &str = r##"{
  // colors only, no executable activation
  "name":"http://test/*literal*/",
  "colors":{"editor.background":"#123", "editor.foreground":"#eee",
  "focusBorder":"#52dfff", "panel.border":"#ffffff80",},
}"##;
const MANIFEST: &str = r#"{"main":"./bad.js","contributes":{"themes":[{"label":"Sky","uiTheme":"vs-dark","path":"./themes/sky.json"}]}}"#;
const DSH: &str = r##"[{"name":"North","css":"body[data-dsh-theme]{--dsw-alias-bg-base:#eafafa;--dsw-alias-label-primary:#16262c;}body[data-dsh-theme][data-ds-dark-theme]{--dsw-alias-bg-base:#05070d;--dsw-alias-brand-primary:#61e9fa;}"}]"##;

#[test]
fn bundled_and_market_themes_have_readable_foregrounds() {
    for i in 0..BUILTINS.len() {
        let c = builtin(i).colors;
        assert!(contrast(c.ink, c.canvas) >= 4.5 && contrast(c.accent, c.nav) >= 4.5);
    }
    assert_eq!(builtin(0).colors.accent, 0x61e9fa);
    for t in [
        include_str!("../../../../docs/themes/ember.json"),
        include_str!("../../../../docs/themes/aurora.json"),
        include_str!("../../../../docs/themes/shoal.json"),
    ] {
        assert!(import::vscode(t, "fallback").is_ok());
    }
}

#[test]
fn jsonc_comments_alpha_and_invalid_input() {
    let t = import::vscode(CODE, "").unwrap();
    assert_eq!(t.colors.canvas, 0x112233);
    assert_eq!(t.name, "http://test/*literal*/");
    assert_eq!(t.colors.border, mix(0xffffff, 0x112233, 128));
    for bad in [
        "/*",
        "{}",
        r#"{"colors":{"editor.background":"url(file://x)"}}"#,
    ] {
        assert!(import::vscode(bad, "bad").is_err());
    }
}

#[test]
fn preview_cancel_apply_remove_and_reload() {
    let temp = tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let mut shelf = Shelf::new(&root);
    let t = import::vscode(CODE, "Sky").unwrap();
    shelf.add(vec![t.clone(), t.clone()]).unwrap();
    assert_eq!(shelf.list.len(), 4);
    shelf.reset();
    assert_eq!(palette().base, builtin(0).colors);
    assert!(!shelf.file.exists());
    shelf.add(vec![t.clone()]).unwrap();
    shelf.save().unwrap();
    let mut next = Shelf::new(&root);
    assert_eq!(next.list[next.selected], t);
    next.remove(0);
    next.remove(3);
    assert_eq!(next.selected, 0);
    next.save().unwrap();
    assert_eq!(Shelf::new(&root).list.len(), 3);
    fs::write(&shelf.file, "broken").unwrap();
    assert_eq!(Shelf::new(&root).selected, 0);
}

#[test]
fn vscode_extension_reads_only_scoped_theme_data() {
    let temp = tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    fs::create_dir(root.join("themes")).unwrap();
    fs::write(root.join("themes/sky.json"), CODE).unwrap();
    let file = root.join("package.json");
    fs::write(&file, MANIFEST).unwrap();
    assert_eq!(read_themes(&file).unwrap()[0].name, "Sky");
    let child = root.join("themes/sky.json");
    fs::write(root.join("themes/base.json"), CODE).unwrap();
    fs::write(
        &child,
        r##"{"include":"./base.json","colors":{"focusBorder":"#55f6ff"}}"##,
    )
    .unwrap();
    let merged = read_themes(&file).unwrap();
    assert_eq!(merged[0].colors.accent, 0x55f6ff);
    assert_eq!(merged[0].colors.canvas, 0x112233);
    for base in ["sky.json", "../base.json", "https://site/sky.json"] {
        fs::write(&child, format!(r#"{{"include":"{base}"}}"#)).unwrap();
        assert!(read_themes(&file).is_err());
    }
    for escape in [
        "../sky.json",
        "/sky.json",
        "C:/temp/sky.json",
        "https://site/theme.json",
        "themes/../sky.json",
    ] {
        fs::write(&file, MANIFEST.replace("./themes/sky.json", escape)).unwrap();
        assert!(read_themes(&file).is_err());
    }
    let vsix = root.join("sky.vsix");
    let mut zip = zip::ZipWriter::new(File::create(&vsix).unwrap());
    for (key, content) in [
        ("extension/package.json", MANIFEST),
        ("extension/themes/sky.json", CODE),
        ("extension/bad.js", "throw 42"),
    ] {
        zip.start_file(key, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(content.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
    let t = read_themes(&vsix).unwrap();
    assert_eq!(t[0].name, "Sky");
    assert_eq!(t[0].colors.canvas, 0x112233);
}

#[test]
fn dsh_npm_bundle_keeps_light_and_dark_without_extraction() {
    let temp = tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let file = root.join("north.tgz");
    let mut archive = tar::Builder::new(flate2::write::GzEncoder::new(
        File::create(&file).unwrap(),
        flate2::Compression::fast(),
    ));
    let mut head = tar::Header::new_gnu();
    head.set_size(DSH.len() as u64);
    head.set_mode(0o644);
    head.set_cksum();
    archive
        .append_data(&mut head, "package/lib/themes.data.json", Cursor::new(DSH))
        .unwrap();
    archive.into_inner().unwrap().finish().unwrap();
    let themes = read_themes(&file).unwrap();
    assert_eq!(themes.len(), 2);
    assert_eq!(themes[1].colors.accent, 0x61e9fa);
    assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
}

#[test]
fn archives_reject_traversal_and_oversized_resources() {
    let temp = tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let file = root.join("bad.zip");
    for (name, length) in [("../outside.css", 20), ("bomb.json", 2 * 1024 * 1024 + 1)] {
        let mut zip = zip::ZipWriter::new(File::create(&file).unwrap());
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(&vec![0; length]).unwrap();
        zip.finish().unwrap();
        assert!(read_themes(&file).is_err());
    }
}

#[test]
#[ignore = "optional public compatibility fixture, supplied outside the repository"]
fn public_vs_code_dark() {
    let path = PathBuf::from(std::env::var_os("LORETRAIL_VSCODE_FIXTURE").unwrap());
    let themes = read_themes(&path).unwrap();
    assert_eq!(themes[0].name, "Dark (Visual Studio)");
    assert_eq!(themes[0].colors.canvas, 0x1e1e1e);
    assert_eq!(themes[0].colors.ink, 0xd4d4d4);
}

#[test]
#[ignore = "optional public compatibility fixture, supplied outside the repository"]
fn public_dsh_pack() {
    let path = PathBuf::from(std::env::var_os("LORETRAIL_DSH_FIXTURE").unwrap());
    let themes = read_themes(&path).unwrap();
    assert_eq!(themes.len(), 60);
    assert_eq!(themes[0].colors.canvas, 0xd5e7ef);
    assert_eq!(themes[1].colors.canvas, 0x0b1722);
    assert!(
        themes
            .iter()
            .all(|t| contrast(t.colors.ink, t.colors.canvas) >= 4.5)
    );
}
