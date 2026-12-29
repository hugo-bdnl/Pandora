//! Aperçu d'orbite du créateur (spec 005 P1, EF-49) : la géométrie que le rendu trace. Contrat commun avec
//! `render-dev`. Les points viennent des éléments saisis par `pandora_content::creator::state_from_orbit`, la fonction
//! de la pose : aucune loi d'orbite ne s'écrit ici.

use std::sync::Arc;

use pandora_content::creator::{Centre, OrbitElements, PlaneBasis, state_from_orbit};
use pandora_coords::UniversePos;
use pandora_model::ObjectId;

/// Segments d'une orbite, à pas constant d'anomalie excentrique : la corde s'écarte de moins de 2 × 10⁻⁵ du demi-grand
/// axe, sous le dixième de pixel pour une orbite qui remplit l'écran à 1440p.
pub const ORBIT_SEGMENTS: usize = 512;

/// Centre auquel les positions sont relatives.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PreviewCentre {
    Body(ObjectId),
    Pair(ObjectId, ObjectId),
    /// Point fixe : l'origine du repère de la région.
    Fixed(UniversePos),
}

#[derive(Debug, Clone, PartialEq)]
pub struct OrbitPreview {
    /// Change à chaque nouvelle géométrie.
    pub revision: u64,
    pub centre: PreviewCentre,
    /// La ligne est une boucle ; faux pour un visiteur, qui ne revient pas.
    pub closed: bool,
    /// Ligne en repère du monde ; vide sans orbite.
    pub points_from_centre_m: Arc<[[f64; 3]]>,
    pub body_from_centre_m: [f64; 3],
    pub body_radius_m: f64,
}

impl OrbitPreview {
    /// Même géométrie que `other`, au numéro près.
    pub fn same_geometry(&self, other: &Self) -> bool {
        self.centre == other.centre
            && self.closed == other.closed
            && self.points_from_centre_m == other.points_from_centre_m
            && self.body_from_centre_m == other.body_from_centre_m
            && self.body_radius_m == other.body_radius_m
    }
}

/// Une orbite à tracer : GM du centre et de l'astre, plan, éléments.
#[derive(Debug, Clone, Copy)]
pub struct OrbitShape {
    pub centre_gm_m3_per_s2: f64,
    pub body_gm_m3_per_s2: f64,
    pub plane: PlaneBasis,
    pub elements: OrbitElements,
}

impl OrbitShape {
    /// Position relative au centre pour les éléments `elements` ; `None` si le noyau la refuse.
    fn relative(&self, elements: &OrbitElements, t_tdb_s: f64) -> Option<[f64; 3]> {
        let origin = Centre {
            position_m: [0.0; 3],
            velocity_m_per_s: [0.0; 3],
            gm_m3_per_s2: self.centre_gm_m3_per_s2,
        };
        state_from_orbit(
            &origin,
            self.body_gm_m3_per_s2,
            &self.plane,
            elements,
            t_tdb_s,
        )
        .ok()
        .map(|s| s.position_m)
    }

    /// Ligne fermée de l'orbite (le dernier point répète le premier).
    pub fn points(&self, t_tdb_s: f64) -> Vec<[f64; 3]> {
        let e = self.elements.eccentricity;
        let mut points: Vec<[f64; 3]> = (0..ORBIT_SEGMENTS)
            .filter_map(|k| {
                let anomaly = std::f64::consts::TAU * k as f64 / ORBIT_SEGMENTS as f64;
                let elements = OrbitElements {
                    mean_anomaly_rad: anomaly - e * anomaly.sin(),
                    ..self.elements
                };
                self.relative(&elements, t_tdb_s)
            })
            .collect();
        if let Some(first) = points.first().copied() {
            points.push(first);
        }
        points
    }

    /// `Δr` de l'astre aux éléments saisis : la pose fait `r_centre + Δr`.
    pub fn body(&self, t_tdb_s: f64) -> Option<[f64; 3]> {
        self.relative(&self.elements, t_tdb_s)
    }
}
