//! Persisted user settings: JSON in the OS user config directory (UX.md section 8).
//!
//! Never written inside the repository. `FEW_CONFIG_DIR` overrides the directory
//! (tests, smoke runs). Missing or invalid fields fall back to defaults; a file that
//! does not parse is moved aside to `config.json.bad`. Writes are debounced and atomic.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

pub const SCHEMA_VERSION: u32 = 1;
/// Preset keys as stored on disk (snake case of `few_core::presets::PresetId`).
pub const FLUID_PRESETS: &[&str] = &["von_karman", "jet", "two_vortices", "lid_cavity"];
pub const EM_PRESETS: &[&str] = &[
    "double_slit",
    "convex_lens",
    "waveguide_bend",
    "corner_reflector",
    "phased_array",
];
const FILE: &str = "config.json";
const DEBOUNCE_S: f64 = 0.5;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowSettings {
    pub x: Option<f32>,
    pub y: Option<f32>,
    pub width: f32,
    pub height: f32,
    pub expanded: bool,
    pub pin_on_top: bool,
    pub opacity: f32,
    pub edge_peek: bool,
    pub snapped_edge: Option<String>,
}

impl Default for WindowSettings {
    fn default() -> Self {
        Self {
            x: None,
            y: None,
            width: 360.0,
            height: 360.0,
            expanded: false,
            pin_on_top: true,
            opacity: 0.96,
            edge_peek: false,
            snapped_edge: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppearanceSettings {
    pub theme: String,
    pub fluid_colormap: String,
    pub em_colormap: String,
    pub probe_enabled: bool,
}

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            theme: "dark".into(),
            fluid_colormap: "viridis".into(),
            em_colormap: "berlin".into(),
            probe_enabled: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SimulationSettings {
    pub mode: String,
    pub fluid_preset: String,
    pub em_preset: String,
    pub resolution: String,
    pub speed: f32,
    pub brush_radius: u16,
    pub em_waveform: String,
    pub em_permittivity: f32,
}

impl Default for SimulationSettings {
    fn default() -> Self {
        Self {
            mode: "fluid".into(),
            fluid_preset: "von_karman".into(),
            em_preset: "double_slit".into(),
            resolution: "med".into(),
            speed: 1.0,
            brush_radius: 8,
            em_waveform: "sine".into(),
            em_permittivity: 2.25,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub schema_version: u32,
    pub window: WindowSettings,
    pub appearance: AppearanceSettings,
    pub simulation: SimulationSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            window: WindowSettings::default(),
            appearance: AppearanceSettings::default(),
            simulation: SimulationSettings::default(),
        }
    }
}

fn one_of(value: &mut String, allowed: &[&str], default: &str) {
    if !allowed.contains(&value.as_str()) {
        *value = default.into();
    }
}

fn finite_clamp(v: f32, lo: f32, hi: f32, default: f32) -> f32 {
    if v.is_finite() {
        v.clamp(lo, hi)
    } else {
        default
    }
}

impl Settings {
    /// Clamp numbers and replace unknown enum strings with defaults.
    pub fn sanitize(mut self) -> Self {
        let d = Settings::default();
        let w = &mut self.window;
        w.width = finite_clamp(w.width, 240.0, 4096.0, d.window.width);
        w.height = finite_clamp(w.height, 240.0, 4096.0, d.window.height);
        w.opacity = finite_clamp(w.opacity, 0.2, 1.0, d.window.opacity);
        w.x = w.x.filter(|v| v.is_finite());
        w.y = w.y.filter(|v| v.is_finite());
        if !matches!(
            w.snapped_edge.as_deref(),
            None | Some("left") | Some("right")
        ) {
            w.snapped_edge = None;
        }
        let a = &mut self.appearance;
        one_of(&mut a.theme, &["dark", "light"], "dark");
        one_of(
            &mut a.fluid_colormap,
            &["viridis", "cividis", "inferno", "mako"],
            "viridis",
        );
        one_of(&mut a.em_colormap, &["berlin", "vik", "puor"], "berlin");
        let s = &mut self.simulation;
        one_of(&mut s.mode, &["fluid", "em"], "fluid");
        one_of(&mut s.fluid_preset, FLUID_PRESETS, "von_karman");
        one_of(&mut s.em_preset, EM_PRESETS, "double_slit");
        one_of(&mut s.resolution, &["low", "med", "high"], "med");
        one_of(&mut s.em_waveform, &["sine", "pulse"], "sine");
        s.speed = finite_clamp(s.speed, 0.25, 4.0, d.simulation.speed);
        s.brush_radius = s.brush_radius.clamp(2, 32);
        s.em_permittivity =
            finite_clamp(s.em_permittivity, 1.0, 12.0, d.simulation.em_permittivity);
        self.schema_version = SCHEMA_VERSION;
        self
    }

    /// Parse JSON leniently: unknown keys ignored, each missing or wrong-typed field defaults
    /// on its own (valid siblings in the same section are kept).
    pub fn from_json(text: &str) -> Option<Self> {
        let value: serde_json::Value = serde_json::from_str(text).ok()?;
        let obj = value.as_object()?;
        let section = |key: &str| obj.get(key).cloned().unwrap_or(serde_json::Value::Null);
        Some(
            Settings {
                schema_version: SCHEMA_VERSION,
                window: lenient(&section("window")),
                appearance: lenient(&section("appearance")),
                simulation: lenient(&section("simulation")),
            }
            .sanitize(),
        )
    }
}

/// Start from the section default and accept each input field only if the section still
/// deserializes with it, so one malformed field never discards its valid siblings.
fn lenient<T: Serialize + DeserializeOwned + Default>(input: &serde_json::Value) -> T {
    let Ok(serde_json::Value::Object(mut merged)) = serde_json::to_value(T::default()) else {
        return T::default();
    };
    if let Some(fields) = input.as_object() {
        for (key, value) in fields {
            if !merged.contains_key(key) {
                continue;
            }
            let mut candidate = merged.clone();
            candidate.insert(key.clone(), value.clone());
            if serde_json::from_value::<T>(serde_json::Value::Object(candidate.clone())).is_ok() {
                merged = candidate;
            }
        }
    }
    serde_json::from_value(serde_json::Value::Object(merged)).unwrap_or_default()
}

/// Default config directory: `%APPDATA%`, `~/.config` or `~/Library/Application Support`,
/// plus `fluid_em_waves_widget`. `FEW_CONFIG_DIR` overrides it.
pub fn config_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("FEW_CONFIG_DIR") {
        return Some(PathBuf::from(dir));
    }
    directories::BaseDirs::new().map(|b| b.config_dir().join("fluid_em_waves_widget"))
}

/// Loads, holds and saves settings with a debounce.
#[derive(Debug)]
pub struct Store {
    dir: Option<PathBuf>,
    saved: Settings,
    pub current: Settings,
    last_seen: Settings,
    dirty_since: Option<f64>,
}

impl Store {
    pub fn open(dir: Option<PathBuf>) -> Self {
        let loaded = dir.as_deref().map(load).unwrap_or_default();
        Self {
            dir,
            saved: loaded.clone(),
            last_seen: loaded.clone(),
            current: loaded,
            dirty_since: None,
        }
    }

    /// Call once per frame after mutating `current`. Saves 500 ms after the last change:
    /// every new edit restarts the deadline, so a resize drag writes once at the end.
    pub fn tick(&mut self, now: f64) {
        if self.current == self.saved {
            self.dirty_since = None;
            self.last_seen = self.current.clone();
            return;
        }
        if self.current != self.last_seen || self.dirty_since.is_none() {
            self.last_seen = self.current.clone();
            self.dirty_since = Some(now);
        }
        if self
            .dirty_since
            .is_some_and(|since| now - since >= DEBOUNCE_S)
        {
            self.flush();
        }
    }

    /// Write immediately if anything changed (also used on exit).
    pub fn flush(&mut self) {
        self.dirty_since = None;
        if self.current == self.saved {
            return;
        }
        if let Some(dir) = &self.dir {
            if save(dir, &self.current).is_ok() {
                self.saved = self.current.clone();
            }
        }
    }

    #[cfg(test)]
    pub fn pending(&self) -> Option<f64> {
        self.dirty_since.map(|s| s + DEBOUNCE_S)
    }
}

/// Load from `dir`. A file that does not parse is moved to `config.json.bad`.
pub fn load(dir: &Path) -> Settings {
    let path = dir.join(FILE);
    let Ok(text) = fs::read_to_string(&path) else {
        return Settings::default();
    };
    match Settings::from_json(&text) {
        Some(s) => s,
        None => {
            let _ = fs::rename(&path, dir.join(format!("{FILE}.bad")));
            Settings::default()
        }
    }
}

/// Atomic write: temp file in the same directory, then rename over the target.
pub fn save(dir: &Path, settings: &Settings) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let tmp = dir.join(format!("{FILE}.tmp"));
    let text = serde_json::to_string_pretty(settings).map_err(io::Error::other)?;
    fs::write(&tmp, text)?;
    fs::rename(&tmp, dir.join(FILE))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("few_settings_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn round_trip() {
        let dir = temp_dir("round_trip");
        let mut s = Settings::default();
        s.window.x = Some(120.0);
        s.window.opacity = 0.5;
        s.appearance.theme = "light".into();
        s.simulation.mode = "em".into();
        save(&dir, &s).unwrap();
        assert_eq!(load(&dir), s);
        assert!(!dir.join("config.json.tmp").exists());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn missing_file_gives_defaults() {
        assert_eq!(load(&temp_dir("missing")), Settings::default());
    }

    #[test]
    fn corrupt_file_moved_aside() {
        let dir = temp_dir("corrupt");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(FILE), "{ not json").unwrap();
        assert_eq!(load(&dir), Settings::default());
        assert!(dir.join("config.json.bad").exists());
        assert!(!dir.join(FILE).exists());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn bad_field_keeps_valid_siblings() {
        let text = r#"{"window": {"width": "wide", "pin_on_top": false, "opacity": 0.5},
            "simulation": {"fluid_preset": "tornado", "em_preset": "phased_array"}}"#;
        let s = Settings::from_json(text).unwrap();
        assert_eq!(s.window.width, WindowSettings::default().width);
        assert!(!s.window.pin_on_top);
        assert_eq!(s.window.opacity, 0.5);
        assert_eq!(s.simulation.fluid_preset, "von_karman");
        assert_eq!(s.simulation.em_preset, "phased_array");
    }

    #[test]
    fn debounce_restarts_on_each_edit() {
        let dir = temp_dir("debounce");
        let mut store = Store::open(Some(dir.clone()));
        store.current.window.opacity = 0.5;
        store.tick(10.0);
        store.current.window.opacity = 0.6;
        store.tick(10.4);
        store.tick(10.5);
        assert!(
            !dir.join(FILE).exists(),
            "must not save 0.5 s after the first edit"
        );
        store.tick(10.9);
        assert_eq!(load(&dir).window.opacity, 0.6);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn invalid_fields_fall_back() {
        let text = r#"{"schema_version": 7, "window": {"opacity": 9, "width": "wide"},
            "appearance": {"theme": "neon", "probe_enabled": false},
            "simulation": {"speed": 0.01, "brush_radius": 99, "resolution": "ultra"},
            "future_section": {"a": 1}}"#;
        let s = Settings::from_json(text).unwrap();
        // Wrong-typed width falls back alone; out-of-range opacity is clamped.
        assert_eq!(s.window.width, WindowSettings::default().width);
        assert_eq!(s.window.opacity, 1.0);
        assert_eq!(s.appearance.theme, "dark");
        assert!(!s.appearance.probe_enabled);
        assert_eq!(s.simulation.speed, 0.25);
        assert_eq!(s.simulation.brush_radius, 32);
        assert_eq!(s.simulation.resolution, "med");
        assert_eq!(s.schema_version, SCHEMA_VERSION);
    }

    #[test]
    fn opacity_clamped_when_section_valid() {
        let s = Settings::from_json(r#"{"window": {"opacity": 9.0}}"#).unwrap();
        assert_eq!(s.window.opacity, 1.0);
    }

    #[test]
    fn store_debounces_and_flushes() {
        let dir = temp_dir("store");
        let mut store = Store::open(Some(dir.clone()));
        store.current.window.edge_peek = true;
        store.tick(10.0);
        assert!(!dir.join(FILE).exists());
        assert_eq!(store.pending(), Some(10.5));
        store.tick(10.6);
        assert!(load(&dir).window.edge_peek);
        assert_eq!(store.pending(), None);
        store.current.window.opacity = 0.4;
        store.flush();
        assert_eq!(load(&dir).window.opacity, 0.4);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn no_dir_never_writes() {
        let mut store = Store::open(None);
        store.current.window.pin_on_top = false;
        store.flush();
        assert!(!store.current.window.pin_on_top);
    }
}
