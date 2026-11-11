//! Requête de visée (lot P6d1, EF-23) : ce qu'un événement `spawn-body` visé demande au monde.
//!
//! Le monde (lot P6d2) répond par l'état initial du projectile à l'instant de l'événement, calculé dans le bac à sable
//! de `pandora_sim::aim`. L'état rendu est dans le repère local de la région de la cible. Une requête sans réponse
//! possible est une erreur ([`crate::EventError::AimUnavailable`], [`crate::EventError::AimFailed`]), jamais un état
//! approché.

use pandora_model::ObjectId;

/// Une visée : le projectile doit toucher `target` à `impact_epoch_tdb_s` avec la vitesse relative et la direction
/// d'arrivée données (modele-dynamique.md § Tir visé).
#[derive(Debug, Clone, PartialEq)]
pub struct AimQuery {
    /// Corps visé.
    pub target: ObjectId,
    /// Instant du contact, s TDB.
    pub impact_epoch_tdb_s: f64,
    /// Vitesse relative au contact, m/s (au moins la libération mutuelle).
    pub impact_speed_m_per_s: f64,
    /// Direction de la vitesse relative au contact (non nulle, normée par le bac à sable).
    pub arrival_direction: [f64; 3],
    /// Paramètre d'impact visé `b`, en unités de `R_T + R_p`, dans `[0 ; 0,9]`.
    pub impact_parameter: f64,
    /// Azimut du point de contact autour de la direction d'arrivée, rad.
    pub azimuth_rad: f64,
    /// Rayon du projectile, m.
    pub projectile_radius_m: f64,
    /// `mu_p,dyn` (A4) : 0 pour une masse-test, `G m` pour un projectile massif ; sert à la vitesse de libération
    /// mutuelle.
    pub projectile_gm_m3_per_s2: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_query_compares_by_value() {
        let q = AimQuery {
            target: ObjectId(4),
            impact_epoch_tdb_s: 1.0e9,
            impact_speed_m_per_s: 2.0e4,
            arrival_direction: [0.0, 0.0, 1.0],
            impact_parameter: 0.5,
            azimuth_rad: 0.0,
            projectile_radius_m: 10.0,
            projectile_gm_m3_per_s2: 0.0,
        };
        assert_eq!(q.clone(), q);
    }
}
