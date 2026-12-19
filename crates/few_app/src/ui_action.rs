//! Read-only UI snapshot (`UiView`) and emitted control actions (`UiAction`).
//!
//! Toolbar, inspector, and probe widgets read `UiView` and return `Vec<UiAction>` with zero
//! direct mutation of `SimulationEngine` or `Shell`.

use few_core::colormap::Colormap;
use few_core::command::{Mode, ProbeSample, ResolutionTier, SourceWaveform};
use few_core::presets::PresetId;

use crate::theme::Theme;

/// Read-only view of application state rendered by `ui_bar` and `ui_inspector`.
#[derive(Clone, Debug, PartialEq)]
pub struct UiView {
    pub mode: Mode,
    pub paused: bool,
    pub speed: f32,
    pub brush_radius: u16,
    pub em_permittivity: f32,
    pub em_waveform: SourceWaveform,
    pub em_pec_brush: bool,
    pub tier: ResolutionTier,
    pub colormap: Colormap,
    pub active_preset: Option<PresetId>,
    pub theme: Theme,
    pub opacity: f32,
    pub pinned: bool,
    pub expanded: bool,
    pub edge_peek: bool,
    pub probe_enabled: bool,
    pub probe: Option<ProbeSample>,
    pub tray_available: bool,
    pub preset_popover_open: bool,
}

impl Default for UiView {
    fn default() -> Self {
        Self {
            mode: Mode::Fluid,
            paused: false,
            speed: 1.0,
            brush_radius: 8,
            em_permittivity: 2.25,
            em_waveform: SourceWaveform::Sine,
            em_pec_brush: false,
            tier: ResolutionTier::Medium,
            colormap: Colormap::Viridis,
            active_preset: Some(PresetId::VonKarman),
            theme: Theme::Dark,
            opacity: 0.96,
            pinned: true,
            expanded: false,
            edge_peek: false,
            probe_enabled: true,
            probe: None,
            tray_available: true,
            preset_popover_open: false,
        }
    }
}

/// Pure UI intents emitted by controls for `app.rs` (`a0004`) to execute.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UiAction {
    SwitchMode(Mode),
    TogglePause,
    SingleStep,
    Reset,
    TogglePresetPopover,
    LoadPreset(PresetId),
    TogglePin,
    ToggleExpand,
    HideOrClose,
    SetSpeed(f32),
    SetBrushRadius(u16),
    SetEmPermittivity(f32),
    SetEmWaveform(SourceWaveform),
    ToggleEmPecBrush,
    SetResolution(ResolutionTier),
    SetColormap(Colormap),
    CycleColormap,
    ToggleProbe,
    SetOpacity(f32),
    ToggleTheme,
    ToggleEdgePeek,
}

/// Ordered preset list for the active simulation mode (`docs/UX.md` section 7).
pub fn presets_for_mode(mode: Mode) -> &'static [PresetId] {
    match mode {
        Mode::Fluid => &[
            PresetId::VonKarman,
            PresetId::Jet,
            PresetId::TwoVortices,
            PresetId::LidCavity,
        ],
        Mode::Em => &[
            PresetId::DoubleSlit,
            PresetId::ConvexLens,
            PresetId::WaveguideBend,
            PresetId::CornerReflector,
            PresetId::PhasedArray,
        ],
    }
}

/// Short preset name (content, not helper text).
pub const fn preset_name(id: PresetId) -> &'static str {
    match id {
        PresetId::VonKarman => "Von Karman",
        PresetId::Jet => "Jet",
        PresetId::TwoVortices => "Two Vortices",
        PresetId::LidCavity => "Lid Cavity",
        PresetId::DoubleSlit => "Double Slit",
        PresetId::ConvexLens => "Convex Lens",
        PresetId::WaveguideBend => "Waveguide Bend",
        PresetId::CornerReflector => "Corner Reflector",
        PresetId::PhasedArray => "Phased Array",
    }
}

/// Short colormap name (content, not helper text).
pub const fn colormap_name(map: Colormap) -> &'static str {
    match map {
        Colormap::Berlin => "Berlin",
        Colormap::Vik => "Vik",
        Colormap::PuOr => "PuOr",
        Colormap::Viridis => "Viridis",
        Colormap::Cividis => "Cividis",
        Colormap::Inferno => "Inferno",
        Colormap::Mako => "Mako",
    }
}

/// Available colormaps for `mode` (sequential for Fluid, diverging for EM).
pub fn colormaps_for_mode(mode: Mode) -> &'static [Colormap] {
    match mode {
        Mode::Fluid => &Colormap::SEQUENTIAL,
        Mode::Em => &Colormap::DIVERGING,
    }
}
