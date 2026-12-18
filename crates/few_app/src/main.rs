//! fluid_em_waves_widget desktop app.
//!
//! `--frames N` renders N frames and exits 0 (native smoke test hook).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod settings;
mod theme;
#[cfg_attr(not(test), allow(dead_code))]
mod ui_feedback;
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
    // Smoke runs never touch the user's config unless FEW_CONFIG_DIR is set.
    let dir = match max_frames {
        Some(_) => std::env::var_os("FEW_CONFIG_DIR").map(Into::into),
        None => settings::config_dir(),
    };
    let store = settings::Store::open(dir);
    let w = &store.current.window;
    let min = if w.expanded {
        window::EXPANDED_MIN
    } else {
        window::COMPACT_MIN
    };
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(format!("fluid_em_waves_widget v{}", few_core::APP_VERSION))
        .with_inner_size([w.width.max(min.x), w.height.max(min.y)])
        .with_min_inner_size(min)
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(true);
    if let (Some(x), Some(y)) = (w.x, w.y) {
        viewport = viewport.with_position([x, y]);
    }
    if w.pin_on_top {
        viewport = viewport.with_always_on_top();
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "fluid_em_waves_widget",
        options,
        Box::new(move |cc| {
            theme::Theme::Dark.apply(&cc.egui_ctx);
            Ok(Box::new(app::FewApp::new(store, max_frames)))
        }),
    )
}
