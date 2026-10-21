//! Types du format de scénario (ADR-0014), lot P8.

use pandora_events::EventEnvelope;
use pandora_model::{FileDigest, Region, Selection};
use serde::{Deserialize, Serialize};

pub const FORMAT_ID: &str = "pandora-scenario";
pub const CURRENT_VERSION: u32 = 1;
/// EF-32 « 5 Mo » = 5 x 10^6 octets.
pub const MAX_BYTES: u64 = 5_000_000;

/// Objets créés : reconstruits par rejeu des événements d'apparition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scenario {
    pub format: String,
    pub version: u32,
    pub app_version: String,
    pub build_id: String,
    pub t0_tdb_s: f64,
    pub data_digests: Vec<FileDigest>,
    pub universe_seed: u64,
    pub generators: Vec<(String, u32)>,
    pub settings: Settings,
    pub regions: Vec<Region>,
    pub events: Vec<EventEnvelope>,
    pub view: Option<ViewState>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub solar_1pn: bool,
    pub warp_s_per_s: f64,
    pub paused: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ViewState {
    pub target: Option<Selection>,
    pub camera: pandora_coords::UniversePos,
    pub orientation_xyzw: [f64; 4],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportWarning {
    DataDigestMismatch {
        path: String,
    },
    GeneratorVersion {
        generator: String,
        saved: u32,
        current: u32,
    },
    OtherBuild {
        saved: String,
    },
}

#[derive(Debug, Clone, Copy)]
pub struct ImportLimits<'a> {
    pub t_min_tdb_s: f64,
    pub t_max_tdb_s: f64,
    pub first_runtime_object_id: u64,
    pub known_message_keys: &'a [&'a str],
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
