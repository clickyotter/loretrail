//! Build the Windows executable resources without a separate icon editor or network step.
use std::{env, fs, path::PathBuf, process::Command};

fn bitmap(side: usize) -> Vec<u8> {
    let mut bytes = Vec::new();
    let height = side * 2;
    for v in [40, side, height] {
        bytes.extend((v as u32).to_le_bytes());
    }
    bytes.extend(1u16.to_le_bytes());
    bytes.extend(32u16.to_le_bytes());
    bytes.extend([0; 24]);
    for y in (0..side).rev() {
        for x in 0..side {
            let mut count = 0;
            let mut mark = 0;
            for dy in 0..4 {
                for dx in 0..4 {
                    let sample =
                        |position, sub| ((position * 4 + sub) as f32 + 0.5) * 6.0 / (side as f32);
                    let xx = (sample(x, dx) - 12.).abs();
                    let yy = sample(y, dy);
                    let dx = (xx - 5.8).max(0.);
                    let dy = ((yy - 12.).abs() - 5.8).max(0.);
                    if dx * dx + dy * dy > 35.0 {
                        continue;
                    }
                    count += 1;
                    if xx < 8.3
                        && ((yy - 3.6 - 0.44 * xx).abs() < 1.05
                            || [10.7, 15.4, 20.1]
                                .into_iter()
                                .any(|base| (yy - base + 0.44 * xx).abs() < 1.05))
                    {
                        mark += 1;
                    }
                }
            }
            for channel in [119, 145, 12] {
                bytes.push(((mark * 255 + (count - mark) * channel) / count.max(1)) as u8);
            }
            bytes.push((count * 255 / 16) as u8);
        }
    }
    bytes.resize(bytes.len() + side.div_ceil(32) * 4 * side, 0);
    bytes
}

fn icon() -> Vec<u8> {
    let sizes = [16usize, 24, 32, 48, 64, 128];
    let mut out = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut data = Vec::new();
    for size in sizes {
        let image = bitmap(size);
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
