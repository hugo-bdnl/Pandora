//! En-tête JSON d'une partie instantanée (ADR-0027 point 2, lot U4i). Tous les types refusent les champs inconnus.
//!
//! L'en-tête ne contient aucune heure murale : enregistrer, charger, enregistrer rend le même fichier, octet pour octet
//! (les `f64` sont écrits en représentation la plus courte relue exactement, les listes sont dans un ordre canonique que
//! [`super::check`] impose à la lecture).

use pandora_events::EventEnvelope;
use pandora_model::{EventId, FileDigest, Object, ObjectId, Region, RegionId};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::digest_hex;
use crate::format::{Settings, TestMassSetName, ViewState};

/// Ancre rejouable de la partie : ce que `to_scenario` utilise à la place de l'ancre chargée (ADR-0027 points 2 et 10).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveOrigin {
    /// Date de l'ancre d'origine (T0, ou date du dernier saut), s TDB ; inférieure ou égale à `present_tdb_s`.
    pub t0_tdb_s: f64,
    /// Régions à l'ancre d'origine.
    pub regions: Vec<Region>,
}

/// Clé d'ordre d'un événement, `(epoch_tdb_s, seq)` (ADR-0021 règle 2).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveEventKey {
    pub epoch_tdb_s: f64,
    pub seq: u64,
}

/// Statut d'un événement traité (ADR-0021 règle 6). Un événement en attente n'a pas d'entrée.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SaveStatus {
    Applied,
    /// Devenu inapplicable : clé i18n du motif et ses arguments.
    Skipped {
        key: String,
        args: Vec<(String, String)>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveEventStatus {
    pub event: EventId,
    pub status: SaveStatus,
}

/// Objet créé à l'exécution et événement qui l'a créé (`creations` du monde).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveCreation {
    pub object: ObjectId,
    pub event: EventId,
}

/// Une section binaire : le snapshot d'une région, encodé par `codec` (nom et version consignés par le crate qui
/// possède le type), puis sa longueur et son empreinte SHA-256.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveSection {
    pub region: RegionId,
    pub codec: String,
    pub codec_version: u32,
    pub len: u64,
    #[serde(with = "sha_hex")]
    pub sha256: [u8; 32],
}

impl SaveSection {
    /// L'entrée d'en-tête qui décrit `bytes` : longueur et SHA-256 calculés.
    pub fn describe(region: RegionId, codec: &str, codec_version: u32, bytes: &[u8]) -> Self {
        Self {
            region,
            codec: codec.to_owned(),
            codec_version,
            len: bytes.len() as u64,
            sha256: Sha256::digest(bytes).into(),
        }
    }
}

/// SHA-256 en 64 caractères hexadécimaux minuscules (même forme que les empreintes de `data/`).
mod sha_hex {
    use serde::de::Error as _;
    use serde::{Deserialize, Deserializer, Serializer};

    use crate::digest_hex;

    pub fn serialize<S: Serializer>(digest: &[u8; 32], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&digest_hex::encode(digest))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<[u8; 32], D::Error> {
        let text = String::deserialize(d)?;
        digest_hex::decode(&text).ok_or_else(|| {
            D::Error::custom("sha256 : 64 caractères hexadécimaux minuscules exigés")
        })
    }
}

/// En-tête d'une partie (ADR-0027 point 2). Les listes sont alignées sur `regions` : `locals[i]` et `sections[i]`
/// décrivent `regions[i]`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveHeader {
    /// Vaut [`super::SAVE_FORMAT_ID`].
    pub format: String,
    /// Vaut [`super::SAVE_VERSION`] à l'écriture.
    pub version: u32,
    pub app_version: String,
    /// Commit du build ; `""` = fichier non lié à un build (partie de démo).
    pub build_id: String,
    /// Instant de l'état, s TDB.
    pub present_tdb_s: f64,
    pub origin: SaveOrigin,
    /// Empreintes des fichiers de `data/` lus à la construction du monde.
    #[serde(with = "digest_hex")]
    pub data_digests: Vec<FileDigest>,
    /// Jeu de masses-tests du monde (chargé sans repli au chargement, ADR-0019).
    pub test_mass_set: Option<TestMassSetName>,
    pub settings: Settings,
    pub view: Option<ViewState>,
    /// Nœud de la grille Horizons auquel la provenance décrit l'état (ADR-0020), s TDB.
    pub grid_epoch_tdb_s: f64,
    /// Clé du dernier événement traité (curseur du journal) ; `None` : aucun.
    pub applied: Option<SaveEventKey>,
    pub next_event_id: u64,
    pub next_seq: u64,
    pub next_runtime_object_id: u64,
    pub next_simulation_seq: u64,
    /// Prochain `RegionId` d'une région créée (ADR-0030 point 8) ; absent : plus grand identifiant + 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_region_id: Option<u32>,
    /// Régions à l'instant de l'état, par `RegionId` strictement croissant.
    pub regions: Vec<Region>,
    /// Pour chaque région, ses objets dans l'ordre des indices locaux.
    pub locals: Vec<Vec<ObjectId>>,
    /// Le magasin, par `ObjectId` strictement croissant, provenances comprises.
    pub store: Vec<Object>,
    /// Journal complet par clé strictement croissante : événements de l'utilisateur, passés et futurs, et événements
    /// de simulation de clé inférieure ou égale à `applied`.
    pub events: Vec<EventEnvelope>,
    /// Statuts des événements traités, par `EventId` strictement croissant.
    pub statuses: Vec<SaveEventStatus>,
    /// Objets créés à l'exécution, par `ObjectId` strictement croissant.
    pub creations: Vec<SaveCreation>,
    /// Une section par région, dans l'ordre des régions.
    pub sections: Vec<SaveSection>,
}
