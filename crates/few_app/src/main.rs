//! fluid_em_waves_widget desktop app (walking skeleton).
//!
//! Shows a Rust-generated test pattern as one texture per frame.
//! `--frames N` renders N frames and exits 0 (headless smoke test hook).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg_attr(not(test), allow(dead_code))]
mod input;
#[cfg_attr(not(test), allow(dead_code))]
mod input_bridge;

use eframe::egui;

const GRID: usize = 256;

struct SkeletonApp {
    texture: Option<egui::TextureHandle>,
    step: u32,
    max_frames: Option<u32>,
}

impl SkeletonApp {
    fn new(max_frames: Option<u32>) -> Self {
        Self {
            texture: None,
            step: 0,
            max_frames,
        }
    }

    fn upload(&mut self, ctx: &egui::Context) -> egui::TextureId {
        let rgba = few_core::pattern::test_pattern(GRID, GRID, self.step);
        let image = egui::ColorImage::from_rgba_unmultiplied([GRID, GRID], &rgba);
        match &mut self.texture {
            Some(tex) => tex.set(image, egui::TextureOptions::LINEAR),
            None => {
                self.texture = Some(ctx.load_texture("field", image, egui::TextureOptions::LINEAR));
            }
        }
        self.texture.as_ref().map(|t| t.id()).unwrap_or_default()
    }
}

impl eframe::App for SkeletonApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let id = self.upload(&ctx);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                let rect = ui.max_rect();
                let response = ui.interact(rect, ui.scope_id().with("drag"), egui::Sense::drag());
                if response.drag_started() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
                let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                ui.painter().image(id, rect, uv, egui::Color32::WHITE);
            });
        self.step = self.step.wrapping_add(1);
        if self.max_frames.is_some_and(|n| self.step >= n) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ctx.request_repaint();
    }
}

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
            .with_inner_size([360.0, 360.0])
            .with_decorations(false)
            .with_always_on_top()
            .with_resizable(true),
        ..Default::default()
    };
    eframe::run_native(
        "fluid_em_waves_widget",
        options,
        Box::new(move |_cc| Ok(Box::new(SkeletonApp::new(max_frames)))),
    )
}
