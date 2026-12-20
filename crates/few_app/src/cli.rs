//! Command line for smoke runs and media capture:
//! `--frames N` (exit after N frames), `--mode fluid|em`, `--preset <key>`,
//! `--screenshot <path.png>` (capture the window after N frames, then exit),
//! `--theme dark|light`, `--expanded` (start in the expanded layout).
//! Under `--frames`, each frame advances exactly one simulation step.

use std::path::PathBuf;

use few_core::command::Mode;
use few_core::presets::PresetId;

#[derive(Debug, Default, PartialEq)]
pub struct Cli {
    pub frames: Option<u32>,
    pub mode: Option<Mode>,
    pub preset: Option<PresetId>,
    pub screenshot: Option<PathBuf>,
    pub theme: Option<crate::theme::Theme>,
    pub expanded: bool,
}

/// Preset keys as used in settings and `scripts/capture.py`.
pub fn preset_from_key(key: &str) -> Option<PresetId> {
    Some(match key {
        "von_karman" => PresetId::VonKarman,
        "jet" => PresetId::Jet,
        "two_vortices" => PresetId::TwoVortices,
        "lid_cavity" => PresetId::LidCavity,
        "double_slit" => PresetId::DoubleSlit,
        "convex_lens" => PresetId::ConvexLens,
        "waveguide_bend" => PresetId::WaveguideBend,
        "corner_reflector" => PresetId::CornerReflector,
        "phased_array" => PresetId::PhasedArray,
        _ => return None,
    })
}

/// Parse arguments (without the program name).
pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Cli, String> {
    let mut cli = Cli::default();
    let mut args = args.into_iter();
    while let Some(flag) = args.next() {
        let mut value = || args.next().ok_or(format!("{flag} needs a value"));
        match flag.as_str() {
            "--frames" => {
                let v = value()?;
                let n: u32 = v
                    .parse()
                    .ok()
                    .filter(|&n| n >= 1)
                    .ok_or(format!("bad --frames {v} (at least 1)"))?;
                cli.frames = Some(n);
            }
            "--mode" => {
                cli.mode = Some(match value()?.as_str() {
                    "fluid" => Mode::Fluid,
                    "em" => Mode::Em,
                    other => return Err(format!("bad --mode {other}")),
                });
            }
            "--preset" => {
                let v = value()?;
                cli.preset = Some(preset_from_key(&v).ok_or(format!("unknown preset {v}"))?);
            }
            "--screenshot" => cli.screenshot = Some(PathBuf::from(value()?)),
            "--theme" => {
                cli.theme = Some(match value()?.as_str() {
                    "dark" => crate::theme::Theme::Dark,
                    "light" => crate::theme::Theme::Light,
                    other => return Err(format!("bad --theme {other}")),
                });
            }
            "--expanded" => cli.expanded = true,
            other => return Err(format!("unknown argument {other}")),
        }
    }
    if cli.screenshot.is_some() && cli.frames.is_none() {
        return Err("--screenshot needs --frames".into());
    }
    if let (Some(mode), Some(preset)) = (cli.mode, cli.preset) {
        if preset.mode() != mode {
            return Err("--preset belongs to the other mode".into());
        }
    }
    Ok(cli)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> Result<Cli, String> {
        parse(s.split_whitespace().map(String::from))
    }

    #[test]
    fn empty_is_interactive() {
        assert_eq!(p("").unwrap(), Cli::default());
    }

    #[test]
    fn capture_contract() {
        let c = p("--preset double_slit --frames 600 --screenshot out.png").unwrap();
        assert_eq!(c.preset, Some(PresetId::DoubleSlit));
        assert_eq!(c.frames, Some(600));
        assert_eq!(c.screenshot, Some(PathBuf::from("out.png")));
        assert!(!c.expanded);
        assert!(p("--theme light --expanded").unwrap().expanded);
    }

    #[test]
    fn every_preset_key_resolves_once() {
        let keys = [
            "von_karman",
            "jet",
            "two_vortices",
            "lid_cavity",
            "double_slit",
            "convex_lens",
            "waveguide_bend",
            "corner_reflector",
            "phased_array",
        ];
        let ids: Vec<_> = keys.iter().filter_map(|k| preset_from_key(k)).collect();
        let all: Vec<_> = PresetId::ALL_FLUID
            .iter()
            .chain(PresetId::ALL_EM.iter())
            .copied()
            .collect();
        assert_eq!(ids, all);
        assert_eq!(
            keys.to_vec(),
            crate::settings::FLUID_PRESETS
                .iter()
                .chain(crate::settings::EM_PRESETS)
                .copied()
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn rejects_bad_input() {
        for bad in [
            "--frames",
            "--frames x",
            "--frames 0",
            "--mode water",
            "--theme sepia",
            "--preset tornado",
            "--screenshot a.png",
            "--mode em --preset jet",
            "--bogus",
        ] {
            assert!(p(bad).is_err(), "{bad}");
        }
    }
}
