//! Stable preset identifiers. Geometry is supplied by the preset implementation.
use crate::command::Mode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresetId {
    VonKarman,
    Jet,
    TwoVortices,
    LidCavity,
    DoubleSlit,
    ConvexLens,
    WaveguideBend,
    CornerReflector,
    PhasedArray,
}

impl PresetId {
    pub fn mode(self) -> Mode {
        match self {
            Self::VonKarman | Self::Jet | Self::TwoVortices | Self::LidCavity => Mode::Fluid,
            Self::DoubleSlit
            | Self::ConvexLens
            | Self::WaveguideBend
            | Self::CornerReflector
            | Self::PhasedArray => Mode::Em,
        }
    }
}
