//! fluid_em_waves_widget desktop app.
//!
//! `--frames N` renders N frames and exits 0 (native smoke test hook).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
#[cfg_attr(not(test), allow(dead_code))]
mod icons;
mod theme;
#[cfg_attr(not(test), allow(dead_code))]
mod ui_action;
#[cfg_attr(not(test), allow(dead_code))]
mod ui_bar;
#[cfg_attr(not(test), allow(dead_code))]
mod ui_inspector;
mod window;

use eframe::egui;

fn parse_frames() -> Option<u32> {
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        if a == "--frames" {
            return args.next().and_then(|v| v.parse().ok());
        }
    }
    None
}

fn main() -> eframe::Result {
    let max_frames = parse_frames();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(format!("fluid_em_waves_widget v{}", few_core::APP_VERSION))
            .with_inner_size(window::COMPACT_SIZE)
            .with_min_inner_size(window::COMPACT_MIN)
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_resizable(true),
        ..Default::default()
    };
    eframe::run_native(
        "fluid_em_waves_widget",
        options,
        Box::new(move |cc| {
            theme::Theme::Dark.apply(&cc.egui_ctx);
            Ok(Box::new(app::FewApp::new(max_frames)))
        }),
    )
}
