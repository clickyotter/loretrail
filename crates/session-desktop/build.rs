//! Build the Windows executable resources without a separate icon editor or network step.
use std::{env, fs, path::PathBuf, process::Command};

fn raster(side: usize) -> Vec<u8> {
    use resvg::{tiny_skia, usvg};
    let art = usvg::Tree::from_data(include_bytes!("art/trail.svg"), &usvg::Options::default())
        .expect("trail artwork");
    let mut bitmap = tiny_skia::Pixmap::new(side as u32, side as u32).expect("icon dimensions");
    let scale = side as f32 / art.size().width();
    resvg::render(
        &art,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut bitmap.as_mut(),
    );
    bitmap.encode_png().expect("icon PNG")
}

fn icon() -> Vec<u8> {
    let sizes = [16usize, 24, 32, 48, 64, 128, 256];
    let mut out = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut data = Vec::new();
    for size in sizes {
        let image = raster(size);
        out.extend([size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
        out.extend((image.len() as u32).to_le_bytes());
        out.extend(((6 + 16 * sizes.len() + data.len()) as u32).to_le_bytes());
        data.extend(image);
    }
    out.extend(data);
    out
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=art/trail.svg");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        let dir =
            PathBuf::from(env::var_os("OUT_DIR").expect("build output")).join("LoreTrail.iconset");
        fs::create_dir_all(&dir).expect("iconset");
        for side in [16, 32, 128, 256, 512] {
            for (factor, suffix) in [(1, ""), (2, "@2x")] {
                fs::write(
                    dir.join(format!("icon_{side}x{side}{suffix}.png")),
                    raster(side * factor),
                )
                .expect("mac icon");
            }
        }
        return;
    }
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let dir = PathBuf::from(env::var_os("OUT_DIR").expect("cargo build output"));
    let ver = env!("CARGO_PKG_VERSION");
    let numeric = ver.split('-').next().unwrap().replace('.', ",");
    fs::write(dir.join("app.ico"), icon()).expect("icon output");
    // GPUI 0.3 supplies the asInvoker / PerMonitorV2 manifest on Windows.
    // A second manifest with the same resource ID makes GNU ld drop a resource.
    let rc = format!(
        r#"
1 ICON "app.ico"
1 VERSIONINFO
 FILEVERSION {numeric},0
 PRODUCTVERSION {numeric},0
 FILEFLAGSMASK 0x3fL
 FILEFLAGS 0
 FILEOS 0x40004L
 FILETYPE 1
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904B0"
  BEGIN
   VALUE "FileDescription", "LoreTrail - Local Session Manager\0"
   VALUE "FileVersion", "{ver}\0"
   VALUE "InternalName", "LoreTrail\0"
   VALUE "OriginalFilename", "LoreTrail.exe\0"
   VALUE "ProductName", "LoreTrail\0"
   VALUE "ProductVersion", "{ver}\0"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
  VALUE "Translation", 0x409, 1200
 END
END
"#
    );
    fs::write(dir.join("app.rc"), rc).expect("resource file");
    let msvc = env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
    let (tool, args, out) = if msvc {
        ("rc.exe", vec!["/nologo", "/foapp.res", "app.rc"], "app.res")
    } else {
        (
            "windres",
            vec!["-J", "rc", "-O", "coff", "app.rc", "app.o"],
            "app.o",
        )
    };
    let status = Command::new(tool)
        .current_dir(&dir)
        .args(args)
        .status()
        .expect("Windows resource compiler");
    assert!(status.success(), "Windows resource compile failed");
    if msvc {
        println!("cargo:rustc-link-arg-bin=LoreTrail=/MANIFEST:NO");
    }
    println!(
        "cargo:rustc-link-arg-bin=LoreTrail={}",
        dir.join(out).display()
    );
}
