//! Saisie d'un astre à créer : ce que le formulaire envoie, qui est aussi la charge utile de `create-body` (ADR-0032
//! points 1 à 3). Unités SI et radians ; une étoile peut être saisie en M☉ (CRA : `GM = M (GM)☉ᴺ`, sans passer par G).
//!
//! Une valeur liée n'est portée que si elle est DÉVERROUILLÉE (ADR-0032 point 2) ; absente, la loi la calcule.

use pandora_model::StateVector;
use serde::{Deserialize, Serialize};

use super::placement::{OrbitElements, ReferencePlane};

/// Étoile ou planète (D154).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BodyKind {
    Planet,
    Star,
}

/// Centre d'une orbite : `{"body": id}` ou `{"pair": [a, b]}` (barycentre des deux corps à `t_e`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CentreRef {
    Body(u64),
    Pair(u64, u64),
}

/// Orbite par ses éléments, dans le plan écrit (G-5).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrbitInput {
    pub center: CentreRef,
    pub plane: ReferencePlane,
    pub elements: OrbitElements,
}

/// Centre et plan dont l'inclinaison de l'axe se mesure quand elle change (CRA § 5 étape 5). Sans centre : le plan seul.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TiltFrame {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub center: Option<CentreRef>,
    pub plane: ReferencePlane,
}

fn ecliptic() -> ReferencePlane {
    ReferencePlane::EclipticJ2000
}

/// Placement. `plane` d'une saisie par état : le plan dont la normale porte l'axe (`ecliptic_j2000` ou `icrf`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "frame", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Placement {
    /// État dans le repère local de la région.
    Barycentric {
        state: StateVector,
        #[serde(default = "ecliptic")]
        plane: ReferencePlane,
    },
    /// État du corps `reference` à `t_e` plus l'état saisi.
    Relative {
        reference: u64,
        state: StateVector,
        #[serde(default = "ecliptic")]
        plane: ReferencePlane,
    },
    /// Éléments autour d'un corps ou d'une paire.
    Orbital {
        center: CentreRef,
        plane: ReferencePlane,
        elements: OrbitElements,
    },
}

/// Astre à créer. Masse : `mass_kg`, ou `mass_solar` pour une étoile (l'une des deux). Fractions : obligatoires pour une
/// planète, refusées pour une étoile. `bond_albedo` et `obliquity_rad` : planète seulement ; `effective_temperature_k` :
/// étoile seulement.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewBody {
    /// Identifiant, attribué par le monde à la saisie.
    pub object: u64,
    pub region: u32,
    pub name: String,
    pub body: BodyKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mass_kg: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mass_solar: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ice_fraction: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gas_fraction: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius_m: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_temperature_k: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bond_albedo: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation_period_s: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub obliquity_rad: Option<f64>,
    /// Graine de la surface générée, planète seulement ; absente : tirée de l'identifiant de l'objet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface_seed: Option<u64>,
    pub trajectory: Placement,
}
