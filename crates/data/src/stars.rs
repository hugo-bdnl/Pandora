//! Catalogue d'étoiles (EF-43, EF-44), table statique hors magasin d'objets (lot R3).
//! Photométrie et astrométrie : `docs/physics/catalogue-etoiles.md`.
#![expect(
    unused_variables,
    dead_code,
    unreachable_code,
    clippy::diverging_sub_expression
)]

use pandora_model::{SourceId, StarId};

/// Indice de couleur avec sa bande (Gaia : BP - RP ; Hipparcos : B - V).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StarColor {
    BpRp(f32),
    BV(f32),
}

#[derive(Debug, Clone, PartialEq)]
pub struct StarRecord {
    pub id: StarId,
    pub name: Option<String>,
    pub gaia_dr3_id: Option<u64>,
    pub hip_id: Option<u32>,
    /// ICRS, à l'époque de référence commune `STAR_EPOCH_TDB_S` (J2016,0).
    pub ra_rad: f64,
    pub dec_rad: f64,
    /// Mouvement propre (0 si absent).
    pub pm_ra_cosdec_rad_per_s: f64,
    pub pm_dec_rad_per_s: f64,
    pub distance_m: Option<f64>,
    /// V de Johnson calculée au build (§ 4 bis) : seule magnitude de la chaîne photométrique.
    pub v_mag: f32,
    /// Conservée pour traçabilité ; `None` pour le complément Hipparcos.
    pub g_mag: Option<f32>,
    pub color: Option<StarColor>,
    /// Un `SourceId` par catalogue (« gaia-dr3 », « hipparcos-1997 »), partagé.
    pub source: SourceId,
}

/// J2016,0 = JD 2457389,0, en secondes TDB depuis J2000 (`docs/physics/catalogue-etoiles.md` § 8).
pub const STAR_EPOCH_TDB_S: f64 = 504_921_600.0;

impl StarRecord {
    /// Propagation linéaire à T0 (§ 5), à l'exécution car T0 change (EF-07).
    pub fn direction_icrf_at(&self, t_tdb_s: f64) -> [f64; 3] {
        unimplemented!("lot R3")
    }
}

/// `Vec<StarRecord>` trié par `StarId`.
#[derive(Debug, Clone, Default)]
pub struct StarCatalog {
    records: Vec<StarRecord>,
}

impl StarCatalog {
    pub fn get(&self, id: StarId) -> Option<&StarRecord> {
        unimplemented!("lot R3")
    }

    pub fn iter(&self) -> impl Iterator<Item = &StarRecord> {
        let it: std::iter::Empty<&StarRecord> = unimplemented!("lot R3");
        it
    }

    pub fn len(&self) -> usize {
        unimplemented!("lot R3")
    }

    pub fn is_empty(&self) -> bool {
        unimplemented!("lot R3")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn star_epoch_matches_jd_2457389() {
        assert_eq!(
            super::STAR_EPOCH_TDB_S,
            (2_457_389.0 - 2_451_545.0) * 86_400.0
        );
    }
}
