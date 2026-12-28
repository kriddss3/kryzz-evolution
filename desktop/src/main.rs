#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#![forbid(unsafe_code)]

mod app;
mod bridge;
mod catalog;
mod companion;
mod diff;
mod graph;
mod job;
mod native_events;
mod native_lessons;
#[cfg(test)]
mod native_tests;
mod owner;
mod paint;
mod paired;
mod panels;
mod routing;
mod runtime;
mod skill_ui;
mod studio;
mod work_plan;
mod workspace;

use eframe::egui::{self, Color32, CornerRadius, FontId, TextStyle};
use std::{env, path::PathBuf};

#[derive(Default)]
struct Options {
    root: Option<PathBuf>,
    core: Option<runtime::Core>,
    rust_cli: Option<PathBuf>,
    rust_sha256: Option<String>,
    rust_home: Option<PathBuf>,
    project: Option<String>,
    skills: bool,
    demo: bool,
    folder: Option<PathBuf>,
    owner: Option<PathBuf>,
    grader: Option<String>,
    engine: Option<PathBuf>,
    engine_sha256: Option<String>,
    engine_image: Option<String>,
    worker_sha256: Option<String>,
    captures: Option<PathBuf>,
    compact: bool,
    wide: bool,
    reduced: bool,
    capture: Option<PathBuf>,
}

fn options() -> Result<Options, String> {
    let mut o = Options::default();
    let mut args = env::args_os().skip(1);
    while let Some(a) = args.next() {
        match a.to_str() {
            Some("--harness") => {
                o.root = Some(PathBuf::from(
                    args.next().ok_or("Missing trusted harness directory.")?,
                ))
            }
            Some("--core") if o.core.is_none() => {
                o.core = Some(match args.next().as_deref().and_then(|s| s.to_str()) {
                    Some("rust") => runtime::Core::Rust,
                    Some("legacy") => runtime::Core::Legacy,
                    _ => return Err("Choose --core rust or --core legacy.".into()),
                });
            }
            Some("--rust-cli") if o.rust_cli.is_none() => {
                o.rust_cli = Some(PathBuf::from(
                    args.next().ok_or("Missing absolute Rust CLI filename.")?,
                ))
            }
            Some("--rust-home") if o.rust_home.is_none() => {
                o.rust_home = Some(PathBuf::from(
                    args.next().ok_or("Missing absolute native home.")?,
                ))
            }
            Some("--rust-sha256") if o.rust_sha256.is_none() => {
                o.rust_sha256 = Some(
                    args.next()
                        .and_then(|s| s.into_string().ok())
                        .ok_or("Missing Rust CLI SHA-256.")?,
                )
            }
            Some("--project") => {
                let id = args
                    .next()
                    .ok_or("Missing desktop project ID.")?
                    .to_string_lossy()
                    .to_string();
                if !catalog::valid_slug(&id) {
                    return Err("Invalid project ID.".into());
                }
                o.project = Some(id);
            }
            Some("--skills") => o.skills = true,
            Some("--demo") => o.demo = true,
            Some("--folder") if o.folder.is_none() => {
                o.folder = Some(args.next().ok_or("Missing source folder.")?.into())
            }
            Some("--owner") if o.owner.is_none() => {
                o.owner = Some(args.next().ok_or("Missing owner manifest.")?.into())
            }
            Some("--engine") if o.engine.is_none() => {
                o.engine = Some(args.next().ok_or("Missing native engine.")?.into())
            }
            Some("--engine-sha256") if o.engine_sha256.is_none() => {
                o.engine_sha256 = Some(
                    args.next()
                        .and_then(|v| v.into_string().ok())
                        .ok_or("Missing engine pin.")?,
                )
            }
            Some("--worker-sha256") if o.worker_sha256.is_none() => {
                o.worker_sha256 = Some(
                    args.next()
                        .and_then(|v| v.into_string().ok())
                        .ok_or("Missing worker pin.")?,
                )
            }
            Some("--engine-image") if o.engine_image.is_none() => {
                o.engine_image = Some(
                    args.next()
                        .and_then(|v| v.into_string().ok())
                        .ok_or("Missing engine image ID.")?,
                )
            }
            Some("--grader") if o.grader.is_none() => {
                o.grader = Some(
                    args.next()
                        .and_then(|v| v.into_string().ok())
                        .ok_or("Missing grading image.")?,
                )
            }
            Some("--capture-dir") if o.captures.is_none() => {
                let p = PathBuf::from(args.next().ok_or("Missing private capture directory.")?);
                owner::directory(&p)?;
                if std::fs::read_dir(&p)
                    .map_err(|_| "Use a new, empty capture folder.")?
                    .next()
                    .is_some()
                {
                    return Err("Use an empty capture folder.".into());
                }
                o.captures = Some(p);
            }
            Some("--compact") => o.compact = true,
            Some("--wide") => o.wide = true,
            Some("--reduced-motion") => o.reduced = true,
            Some("--capture") => {
                let p = PathBuf::from(args.next().ok_or("Missing screenshot filename.")?);
                if p.extension().is_none_or(|e| e != "png") || p.exists() {
                    return Err("Select a new .png file for the F10 capture.".into());
                }
                o.capture = Some(p);
            }
            Some("--version") => {
                println!("{}", env!("CARGO_PKG_VERSION"));
                std::process::exit(0);
            }
            Some("--help") | Some("-h") => {
                println!("kryzz-desktop [--folder DIR --owner OWNER.json] [--grader IMAGE] [--engine ABSOLUTE_PATH --engine-sha256 DIGEST --worker-sha256 DIGEST --engine-image ID] [--demo] [--capture-dir EMPTY_DIR] [--core rust|legacy] [--rust-cli ABSOLUTE_PATH --rust-sha256 VERIFIED_DIGEST] [--rust-home DIRECTORY] [--harness TRUSTED_LEGACY_ROOT] [--project ID] [--skills] [--compact | --wide] [--reduced-motion] [--capture NEW.png]\nPress F10 to capture this window once when --capture is set.");
                std::process::exit(0);
            }
            _ => return Err("Unknown argument. Use --help.".into()),
        }
    }
    if o.rust_cli.is_some() != o.rust_sha256.is_some() {
        return Err("Supply both --rust-cli and --rust-sha256.".into());
    }
    if o.capture.is_some() && o.captures.is_some() {
        return Err("Choose one capture option.".into());
    }
    if o.engine.is_some() != o.engine_sha256.is_some() {
        return Err("Supply both --engine and --engine-sha256.".into());
    }
    if o.core == Some(runtime::Core::Legacy) && !o.demo {
        return Err("The legacy core is available with --demo. Project work uses Rust.".into());
    }
    if o.engine_sha256
        .as_ref()
        .is_some_and(|pin| pin != companion::ENGINE)
        || o.worker_sha256
            .as_ref()
            .is_some_and(|pin| pin != companion::WORKER)
    {
        return Err("The engine and worker must match the CLI release.".into());
    }
    Ok(o)
}

fn style(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.style_mut(|s| {
        s.visuals = egui::Visuals::dark();
        s.visuals.override_text_color = Some(paint::WHITE);
        s.visuals.window_fill = Color32::from_gray(8);
        s.visuals.panel_fill = Color32::BLACK;
        s.visuals.faint_bg_color = Color32::from_gray(18);
        s.visuals.extreme_bg_color = Color32::BLACK;
        s.visuals.selection.bg_fill = Color32::from_gray(75);
        s.visuals.selection.stroke.color = Color32::WHITE;
        s.visuals.window_corner_radius = CornerRadius::ZERO;
        s.visuals.menu_corner_radius = CornerRadius::ZERO;
        for w in [
            &mut s.visuals.widgets.inactive,
            &mut s.visuals.widgets.hovered,
            &mut s.visuals.widgets.active,
            &mut s.visuals.widgets.open,
        ] {
            w.corner_radius = CornerRadius::ZERO;
            w.bg_stroke = egui::Stroke::new(1., paint::LINE);
            w.fg_stroke.color = paint::WHITE;
            w.expansion = 0.;
        }
        s.visuals.widgets.inactive.weak_bg_fill = Color32::from_gray(12);
        s.visuals.widgets.hovered.weak_bg_fill = Color32::from_gray(41);
        s.visuals.widgets.active.weak_bg_fill = Color32::from_gray(56);
        s.spacing.item_spacing = egui::vec2(10., 10.);
        s.spacing.button_padding = egui::vec2(12., 7.);
        s.spacing.interact_size.y = 32.;
        s.text_styles
            .insert(TextStyle::Button, FontId::monospace(15.));
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(17.));
        s.text_styles
            .insert(TextStyle::Monospace, FontId::monospace(15.));
        s.text_styles
            .insert(TextStyle::Heading, FontId::monospace(22.));
    });
}

fn app_icon() -> egui::IconData {
    let mut rgba = Vec::new();
    for y in 0..64 {
        for x in 0..64 {
            let v = if (4..60).contains(&x)
                && (18..46).contains(&y)
                && (((x - 4) / 14) % 2 != (y - 18) / 14)
            {
                250
            } else {
                0
            };
            rgba.extend([v, v, v, 255]);
        }
    }
    egui::IconData {
        rgba,
        width: 64,
        height: 64,
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut config = options()?;
    paired::environment(&mut config)?;
    let size = if config.compact {
        [980., 700.]
    } else {
        [1320., 826.]
    };
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(size)
            .with_min_inner_size([700., 590.])
            .with_icon(app_icon()),
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        "Kryzz Evolution",
        opts,
        Box::new(move |cc| {
            style(&cc.egui_ctx);
            Ok(Box::new(app::Workbench::new(config, &cc.egui_ctx)))
        }),
    )?;
    Ok(())
}
