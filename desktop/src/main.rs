#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#![forbid(unsafe_code)]

mod app;
mod bridge;
mod catalog;
mod diff;
mod graph;
mod paint;
mod panels;
mod skill_ui;
mod workspace;

use eframe::egui::{self, Color32, CornerRadius, FontId, TextStyle};
use std::{env, path::PathBuf};

#[derive(Default)]
struct Options {
    root: Option<PathBuf>,
    project: Option<String>,
    skills: bool,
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
            Some("--help") | Some("-h") => {
                println!("kryzz-desktop [--harness TRUSTED_SOURCE_ROOT] [--project ID] [--skills] [--compact | --wide] [--reduced-motion] [--capture NEW.png]\nPress F10 to capture this window once when --capture is set.");
                std::process::exit(0);
            }
            _ => return Err("Unknown argument. Use --help.".into()),
        }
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
    let config = options()?;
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
