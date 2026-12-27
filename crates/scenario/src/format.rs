//! Types du format de scénario (ADR-0014, amendement A-14 du plan P8), lot P8a.
//!
//! L'état initial est référencé, pas copié (D41) : 14 corps depuis `data/` à T0, masses-tests du jeu désigné,
//! objets créés par rejeu des événements de l'utilisateur. Règle de migration : `plan-p8.md` § 2.1.

use pandora_events::EventEnvelope;
use pandora_model::{FileDigest, Region, Selection};
use serde::{Deserialize, Serialize};

use crate::digest_hex;

pub const FORMAT_ID: &str = "pandora-scenario";
/// Version du format : 2 en E1.2 (lunes, ADR-0014 amendement D108), 1 en E1.1. La version 1 est refusée par
/// [`crate::ImportError::PreMoons`] (aucune migration).
pub const CURRENT_VERSION: u32 = 2;
/// Dernière version du format d'E1.1 : refusée comme « antérieure aux lunes » (D108).
pub const E11_VERSION: u32 = 1;
/// EF-32 « 5 Mo » = 5 x 10^6 octets.
pub const MAX_BYTES: u64 = 5_000_000;
/// Événements par fichier : à environ 500 octets par enveloppe, cela remplit `MAX_BYTES` (plan P8 § 2.4).
pub const MAX_EVENTS: usize = 10_000;
/// Empreintes de fichiers de `data/` (8 au plus aujourd'hui).
pub const MAX_DIGESTS: usize = 64;
pub const MAX_GENERATORS: usize = 64;
/// Une seule région en E1.1 ; le contrôle d'égalité est fait par le monde.
pub const MAX_REGIONS: usize = 64;
/// Caractères par texte : version, build, chemins, noms de générateur et de région.
pub const MAX_TEXT_CHARS: usize = 256;
/// Borne exclusive des `EventId`, des `seq` et des `ObjectId` créés par les événements d'un fichier (revue P8, M1) :
/// 2^62, sous la base des `seq` de simulation du monde (`SIMULATION_SEQ_BASE` = 2^63, ADR-0023) et assez loin de
/// `u64::MAX` pour que les compteurs `next_*` du monde ne saturent jamais (une saturation ferait des doublons).
pub const MAX_USER_IDENTIFIER: u64 = 1 << 62;
/// Écart toléré à 1 sur la norme du quaternion d'orientation de la vue.
pub const QUATERNION_NORM_TOLERANCE: f64 = 1.0e-6;

/// Jeu de masses-tests dont le monde a été construit (l'import charge ce jeu, sans repli).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TestMassSetName {
    Full,
    Sample,
}

/// Objets créés : reconstruits par rejeu des événements d'apparition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    /// Vaut [`FORMAT_ID`].
    pub format: String,
    /// Vaut [`CURRENT_VERSION`] à l'écriture.
    pub version: u32,
    /// `CARGO_PKG_VERSION` de l'exportateur.
    pub app_version: String,
    /// Commit du build ; `""` = fichier non lié à un build (démo livrée).
    pub build_id: String,
    /// Ancre du monde (T0, ou date du dernier saut), s TDB.
    pub t0_tdb_s: f64,
    /// Date affichée à l'export, s TDB ; `t0 <= present <= t_max`.
    pub present_tdb_s: f64,
    /// `{ "path", "sha256": "<64 hex minuscules>" }`.
    #[serde(with = "digest_hex")]
    pub data_digests: Vec<FileDigest>,
    pub test_mass_set: Option<TestMassSetName>,
    /// 0 en E1.1.
    pub universe_seed: u64,
    /// Vide en E1.1 : (identifiant, version) des générateurs procéduraux.
    pub generators: Vec<(String, u32)>,
    pub settings: Settings,
    /// Régions à l'ancre (un `set-fidelity` est dans le journal).
    pub regions: Vec<Region>,
    /// Origine `User` seule, passé et futur, dans l'ordre des clés du journal.
    pub events: Vec<EventEnvelope>,
    pub view: Option<ViewState>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub solar_1pn: bool,
    pub warp_s_per_s: f64,
    pub paused: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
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

impl ImportWarning {
    /// Clé i18n du message (`errors-scenario.ftl`).
    pub fn message_key(&self) -> &'static str {
        match self {
            Self::DataDigestMismatch { .. } => "scenario-warning-data-digest",
            Self::GeneratorVersion { .. } => "scenario-warning-generator-version",
            Self::OtherBuild { .. } => "scenario-warning-other-build",
        }
    }

    /// Arguments du message : `path` ; `generator`, `saved`, `current` ; `saved`.
    pub fn message_args(&self) -> Vec<(String, String)> {
        let arg = |k: &str, v: String| (k.to_string(), v);
        match self {
            Self::DataDigestMismatch { path } => vec![arg("path", path.clone())],
            Self::GeneratorVersion {
                generator,
                saved,
                current,
            } => vec![
                arg("generator", generator.clone()),
                arg("saved", saved.to_string()),
                arg("current", current.to_string()),
            ],
            Self::OtherBuild { saved } => vec![arg("saved", saved.clone())],
        }
    }
}

/// Ce que l'appelant sait et que le fichier ne peut pas dire (plage de dates, identifiants, clés, générateurs, build).
#[derive(Debug, Clone, Copy)]
pub struct ImportLimits<'a> {
    /// `world::time::T0_MIN_TDB_S`.
    pub t_min_tdb_s: f64,
    /// Dernière date de DÉPART admise (`t0_tdb_s`) : `world::time::T0_MAX_TDB_S`.
    pub t0_max_tdb_s: f64,
    /// Dernière date simulée admise (date présentée, événements) : `world::time::SIM_MAX_TDB_S`.
    pub t_max_tdb_s: f64,
    /// `data::FIRST_RUNTIME_OBJECT_ID`.
    pub first_runtime_object_id: u64,
    /// `i18n::keys::ALL` (app) ; `&[]` ailleurs.
    pub known_message_keys: &'a [&'a str],
    /// E1.1 : `[(procgen::GENERATOR_ID, procgen::GENERATOR_VERSION)]`.
    pub known_generators: &'a [(&'a str, u32)],
    /// Commit du build courant ; sert à `ImportWarning::OtherBuild`.
    pub current_build_id: &'a str,
}
