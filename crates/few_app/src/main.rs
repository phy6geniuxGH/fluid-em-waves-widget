//! fluid_em_waves_widget desktop app.
//!
//! Smoke and capture flags: see `cli.rs` (`--frames`, `--mode`, `--preset`, `--screenshot`,
//! `--theme`, `--expanded`).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod cli;
mod clock;
mod controller;
mod icons;
mod input;
mod input_bridge;
mod png;
mod settings;
mod sim;
mod theme;
mod tray;
mod ui_action;
mod ui_bar;
mod ui_feedback;
mod ui_inspector;
mod window;

use eframe::egui;

fn main() -> eframe::Result {
    let cli = match cli::parse(std::env::args().skip(1)) {
        Ok(cli) => cli,
        Err(e) => {
            eprintln!("fluid_em_waves_widget: {e}");
            std::process::exit(2);
        }
    };
    let max_frames = cli.frames;
    // Smoke runs never touch the user's config unless FEW_CONFIG_DIR is set.
    let dir = match max_frames {
        Some(_) => std::env::var_os("FEW_CONFIG_DIR").map(Into::into),
        None => settings::config_dir(),
    };
    let mut store = settings::Store::open(dir);
    if cli.expanded {
        store.current.window.expanded = true;
    }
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
        .with_resizable(true)
        .with_icon(egui::IconData {
            rgba: tray::icon_rgba(
                theme::ThemeTokens::DARK.accent.to_array()[..3]
                    .try_into()
                    .unwrap_or([0; 3]),
            ),
            width: 32,
            height: 32,
        });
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
            Ok(Box::new(app::FewApp::new(&cc.egui_ctx, store, cli)))
        }),
    )
}
