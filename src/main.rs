//! RustNotepad — a modern Notepad++ rewritten in Rust.

// Release builds on Windows must use the GUI subsystem, otherwise launching
// RustNotepad.exe opens an empty black console window behind the editor.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod document;
mod encoding;
mod find;
mod goto;
mod highlight;
mod icons;
mod language;
mod search;
mod settings;
mod theme;
mod ui;
mod widgets;

#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::process::ExitCode;

use eframe::egui;

use crate::app::{ShotMode, StartupOptions};
use crate::theme::ThemeId;

const HELP: &str = "\
RustNotepad — 用 Rust 重写的现代文本编辑器

用法:
  rustnotepad [选项] [文件或文件夹...]

选项:
  --theme <ocean|paper|solarized-dark|solarized-light>   启动时使用的主题
  --font-size <px>                                        编辑器字号（10-28）
  --config-dir <目录>                                     使用自定义配置目录
  --no-restore                                            不恢复上次会话
  -h, --help                                              显示本帮助
  -V, --version                                           显示版本

示例:
  rustnotepad README.md src/main.rs
  rustnotepad ~/Documents/RustNotepad
  rustnotepad --theme paper --font-size 15 src/lib.rs
";

fn parse_args(args: impl IntoIterator<Item = String>) -> Result<StartupOptions, String> {
    let mut opts = StartupOptions::default();
    let mut iter = args.into_iter().peekable();
    let mut positional_only = false;
    while let Some(arg) = iter.next() {
        if positional_only {
            opts.paths.push(PathBuf::from(arg));
            continue;
        }
        match arg.as_str() {
            "--" => positional_only = true,
            "-h" | "--help" => {
                print!("{HELP}");
                std::process::exit(0);
            }
            "-V" | "--version" => {
                println!("RustNotepad {}", env!("CARGO_PKG_VERSION"));
                std::process::exit(0);
            }
            "--no-restore" => opts.no_restore = true,
            "--theme" => {
                let value = iter.next().ok_or_else(|| "--theme 需要一个参数".to_owned())?;
                let id = match value.as_str() {
                    "ocean" | "dark" => ThemeId::Ocean,
                    "paper" | "light" => ThemeId::Paper,
                    "solarized-dark" => ThemeId::SolarizedDark,
                    "solarized-light" => ThemeId::SolarizedLight,
                    other => return Err(format!("未知主题：{other}（可选 ocean、paper、solarized-dark、solarized-light）")),
                };
                opts.theme = Some(id);
            }
            "--font-size" => {
                let value = iter.next().ok_or_else(|| "--font-size 需要一个参数".to_owned())?;
                let size: f32 = value.parse().map_err(|_| format!("无效字号：{value}"))?;
                if !(8.0..=48.0).contains(&size) {
                    return Err("字号必须位于 8 到 48 之间".to_owned());
                }
                opts.font_size = Some(size);
            }
            "--config-dir" => {
                let value = iter.next().ok_or_else(|| "--config-dir 需要一个参数".to_owned())?;
                opts.config_dir = Some(PathBuf::from(value));
            }
            "--screenshot" => {
                let value = iter.next().ok_or_else(|| "--screenshot 需要一个输出路径".to_owned())?;
                let mode = match iter.peek() {
                    Some(next) if !next.starts_with('-') && ShotMode::parse(next).is_some() && !std::path::Path::new(next).exists() => {
                        let m = ShotMode::parse(&iter.next().unwrap()).unwrap();
                        m
                    }
                    _ => ShotMode::Default,
                };
                opts.shot = Some((PathBuf::from(value), mode));
            }
            "--state" => {
                let value = iter.next().ok_or_else(|| "--state 需要一个状态名".to_owned())?;
                let mode = ShotMode::parse(&value).ok_or_else(|| format!("未知截图状态：{value}"))?;
                opts.shot = Some((opts.shot.take().map(|(p, _)| p).unwrap_or_else(|| PathBuf::from("rustnotepad.png")), mode));
            }
            other if other.starts_with('-') => {
                return Err(format!("未知选项：{other}\n运行 rustnotepad --help 查看用法。"));
            }
            other => opts.paths.push(PathBuf::from(other)),
        }
    }
    Ok(opts)
}

fn load_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../assets/icon.png");
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData { rgba: img.into_raw(), width, height })
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opts = match parse_args(args) {
        Ok(o) => o,
        Err(err) => {
            eprintln!("错误：{err}");
            return ExitCode::from(2);
        }
    };

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("RustNotepad")
        .with_app_id("RustNotepad")
        .with_inner_size([1400.0, 880.0])
        .with_min_inner_size([1040.0, 660.0]);
    if let Some(icon) = load_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    let result = eframe::run_native(
        "RustNotepad",
        options,
        Box::new(move |cc| Ok(Box::new(app::App::new(cc, opts)))),
    );

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("RustNotepad 启动失败：{err}");
            ExitCode::from(1)
        }
    }
}
