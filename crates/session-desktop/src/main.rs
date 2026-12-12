#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod ai;
mod dashboard;
mod icons;
mod input;
mod themes;

use clap::Parser;
use dashboard::Dashboard;
use gpui::{App, Bounds, TitlebarOptions, WindowBounds, WindowOptions, prelude::*, px, size};
use gpui_platform::application;
use session_app::{Config, Manager};
use std::io::Write;
use std::path::PathBuf;

#[derive(Parser)]
#[command(version, about = "LoreTrail · 知迹 · 会话与知识管理")]
struct Args {
    #[arg(long, default_value = "device")]
    domain: String,
    #[arg(long)]
    data_dir: Option<PathBuf>,
    /// 仅在指定的隔离用户目录内查找标准会话路径，需使用单独的数据目录
    #[arg(long, requires = "data_dir")]
    scan_home: Option<PathBuf>,
    /// 在应用数据目录中写入仅含图形设备和版本的启动诊断
    #[arg(long)]
    diagnostics: bool,
}

fn alert(message: &str) {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn MessageBoxW(
                hwnd: *mut std::ffi::c_void,
                text: *const u16,
                title: *const u16,
                style: u32,
            ) -> i32;
        }
        let title: Vec<u16> = "LoreTrail · 知迹 · 启动失败\0".encode_utf16().collect();
        let text: Vec<u16> =
            format!("{message}\n可使用同目录的 sessionctl.exe doctor 检查数据。\0")
                .encode_utf16()
                .collect();
        // SAFETY: both strings are NUL-terminated UTF-16 and live for the duration of this modal call.
        unsafe {
            MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), 16);
        }
    }
    #[cfg(not(windows))]
    eprintln!("{message}");
}

fn main() {
    let args = Args::parse();
    let locations = match args.scan_home {
        Some(home) => std::path::absolute(home)
            .ok()
            .map(session_app::DevicePaths::under),
        None => session_app::DevicePaths::current(),
    };
    let manager = match Config::new(&args.domain, args.data_dir).and_then(Manager::open) {
        Ok(manager) => manager,
        Err(e) => {
            alert(&e.to_string());
            return;
        }
    };
    application()
        .with_assets(icons::Icons)
        .run(move |cx: &mut App| {
            input::bind(cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let display = cx
                .primary_display()
                .map(|d| d.bounds().size)
                .unwrap_or(size(px(1440.), px(920.)));
            let width = (display.width - px(48.)).clamp(px(860.), px(1410.));
            let height = (display.height - px(92.)).clamp(px(560.), px(890.));
            let bounds = Bounds::centered(None, size(width, height), cx);
            let options = WindowOptions {
                titlebar: Some(TitlebarOptions {
                    title: Some("LoreTrail · 知迹  |  会话与知识管理".into()),
                    ..Default::default()
                }),
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(860.), px(560.))),
                ..Default::default()
            };
            let task = cx.open_window(options, move |window, cx| {
                if args.diagnostics {
                    let path = manager
                        .config()
                        .base
                        .join(&manager.config().domain)
                        .join("renderer.txt");
                    window.on_next_frame(move |window, _| {
                        if let Ok(mut f) = std::fs::OpenOptions::new()
                            .create_new(true)
                            .write(true)
                            .open(&path)
                        {
                            let _ = writeln!(
                                f,
                                "version={} gpui=0.3.0 scale={} viewport={:?}\ngpu={:?}",
                                env!("CARGO_PKG_VERSION"),
                                window.scale_factor(),
                                window.viewport_size(),
                                window.gpu_specs()
                            );
                        }
                    });
                }
                cx.new(|cx| Dashboard::new(manager, locations, window, cx))
            });
            cx.spawn(async move |cx| {
                if let Err(e) = task.await {
                    alert(&format!("GPUI 无法打开窗口。{e}"));
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();
            cx.activate(true);
        });
}
