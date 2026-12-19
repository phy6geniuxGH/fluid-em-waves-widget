//! Compute core for fluid_em_waves_widget.
//!
//! Holds every solver. No UI dependencies: the app and the Python bindings both call into
//! this crate, so physics lives in exactly one place.

pub mod colormap;
mod colormap_luts;
pub mod command;
mod engine;
mod engine_fdtd;
pub mod fdtd;
pub mod fluid;
pub mod grid;
pub mod pattern;
pub mod presets;

pub use engine::{Field, SimulationEngine};
pub use grid::FieldView;

/// Four-part app version (`vMAJOR.INTERMEDIATE.FEATURE.PATCH`). Keep in sync with the
/// workspace `Cargo.toml` version (`0.X.Y` for `0.0.X.Y`).
pub const APP_VERSION: &str = "0.0.11.0";

#[cfg(test)]
mod tests {
    use super::APP_VERSION;

    #[test]
    fn app_version_matches_cargo_version() {
        let parts: Vec<&str> = APP_VERSION.split('.').collect();
        assert_eq!(parts.len(), 4);
        assert_eq!(parts[0], "0", "major 0 until production");
        let semver = format!("{}.{}.{}", parts[1], parts[2], parts[3]);
        assert_eq!(semver, env!("CARGO_PKG_VERSION"));
    }
}
