//! Orientation des corps de la scène de mesure du lab (`crates/lab/src/bodies.rs`) par le MÊME modèle que le produit (lot 3g d'E1.2,
//! D136, `docs/physics/orientation-corps.md` § 1, règle 3 : « une seule source »).
//!
//! Il n'y a plus de table d'éléments ici (l'ancienne ignorait les termes séculaires et périodiques : 1,6 degré d'erreur de pôle pour la
//! Lune et Mars). Les éléments sont ceux de `data/bodies/subsystems.json` (`pck00011.tpc`), embarqué à la compilation ; le modèle est
//! [`pandora_world::orientation`], celui que `publish_view` applique à chaque image du produit. Ce module ne fait que traduire
//! l'identifiant de scène du lab (`earth`, `jupiter`...) en numéro Horizons de l'objet du produit.
//!
//! Repère « sphère » (identique au rendu) : +Y = pôle, +X = longitude 0, la longitude croît vers -Z. Passage à l'ICRF :
//! `R_z(alpha0 + 90) R_x(90 - delta0) R_z(W) R_x(+90)` (`pandora_sim::IauPole::orientation_xyzw`).

use std::sync::OnceLock;

use pandora_coords::glam::DQuat;
use pandora_world::orientation::{OrientationTable, orientation_at};

/// `data/bodies/subsystems.json`, le fichier que le produit charge : même octets, même source.
const SUBSYSTEMS_JSON: &str = include_str!("../../../data/bodies/subsystems.json");

/// Numéro Horizons de l'objet du produit pour un identifiant de la scène de mesure ; `None` : corps inconnu de la scène.
pub fn horizons_id(scene_id: &str) -> Option<&'static str> {
    Some(match scene_id {
        "sun" => "10",
        "mercury" => "199",
        "venus" => "299",
        "earth" => "399",
        "moon" => "301",
        "mars" => "499",
        "jupiter" => "599",
        "saturn" => "699",
        "uranus" => "799",
        "neptune" => "899",
        "pluto" => "999",
        "ceres" => "1;",
        "pallas" => "2;",
        "vesta" => "4;",
        _ => return None,
    })
}

/// Les modèles d'orientation du fichier embarqué, construits une fois.
fn table() -> &'static OrientationTable {
    static TABLE: OnceLock<OrientationTable> = OnceLock::new();
    TABLE.get_or_init(|| {
        let poles = pandora_data::subsystem_bodies::poles_from_json(SUBSYSTEMS_JSON.as_bytes())
            .expect("data/bodies/subsystems.json embarqué : éléments de rotation lisibles");
        OrientationTable::from_poles(poles.iter().map(|(h, p)| (h.as_str(), p)))
            .expect("data/bodies/subsystems.json embarqué : modèles d'orientation valides")
    })
}

/// Orientation d'un corps de la scène à `t_tdb_s` secondes depuis J2000 TDB (rotation repère « sphère » vers ICRF) ; identité pour
/// un corps sans éléments de rotation.
pub fn body_orientation(scene_id: &str, t_tdb_s: f64) -> DQuat {
    horizons_id(scene_id)
        .and_then(|h| table().get(h))
        .map_or(DQuat::IDENTITY, |pole| orientation_at(pole, t_tdb_s))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pandora_coords::glam::DVec3;

    const SCENE_IDS: [&str; 14] = [
        "sun", "mercury", "venus", "earth", "moon", "mars", "jupiter", "saturn", "uranus",
        "neptune", "pluto", "ceres", "pallas", "vesta",
    ];

    /// Pôle du modèle de pôle de `pandora_sim::IauPole` seul (celui du zonal, sans W) à `t`.
    fn zonal_pole(scene_id: &str, t_tdb_s: f64) -> DVec3 {
        let poles =
            pandora_data::subsystem_bodies::poles_from_json(SUBSYSTEMS_JSON.as_bytes()).unwrap();
        let hid = horizons_id(scene_id).unwrap();
        let (_, pole) = poles.iter().find(|(h, _)| h == hid).unwrap();
        DVec3::from_array(
            pandora_world::zonal::iau_pole(pole)
                .unwrap()
                .direction_at(t_tdb_s),
        )
    }

    #[test]
    fn every_scene_body_has_elements_and_its_y_axis_is_the_zonal_pole() {
        for id in SCENE_IDS {
            for t in [-7.4e8, 0.0, 8.2e8, 2.4e9] {
                let axis = body_orientation(id, t) * DVec3::Y;
                let gap = zonal_pole(id, t).cross(axis).length();
                assert!(gap < 1.0e-12, "{id} à {t} : {gap}");
                assert_ne!(body_orientation(id, t), DQuat::IDENTITY, "{id}");
            }
        }
    }

    /// Le modèle complet (secondaire et périodique) change l'axe de la Lune et de Mars de plus d'un degré sur le siècle : l'ancienne
    /// table à constantes seules ne passerait pas ce test (écarts calculés au § 3 de `orientation-corps.md`).
    #[test]
    fn the_full_model_moves_the_moon_and_mars_away_from_their_j2000_constants() {
        for (id, alpha0, delta0) in [
            ("moon", 269.9949_f64, 66.5392_f64),
            ("mars", 317.269202, 54.432516),
        ] {
            let constant = DVec3::new(
                delta0.to_radians().cos() * alpha0.to_radians().cos(),
                delta0.to_radians().cos() * alpha0.to_radians().sin(),
                delta0.to_radians().sin(),
            );
            let worst = [-7.4e8, 8.36e8, 2.4e9]
                .iter()
                .map(|&t| (body_orientation(id, t) * DVec3::Y).angle_between(constant))
                .fold(0.0_f64, f64::max);
            assert!(worst.to_degrees() > 1.0, "{id} : {}", worst.to_degrees());
        }
    }

    #[test]
    fn earth_rotates_once_per_sidereal_day_about_a_pole_near_icrf_z() {
        let pole = body_orientation("earth", 0.0) * DVec3::Y;
        assert!((pole - DVec3::Z).length() < 1.0e-12);
        let sidereal_day_s = 86_400.0 * 360.0 / 360.985_623_5;
        let x0 = body_orientation("earth", 0.0) * DVec3::X;
        let x1 = body_orientation("earth", sidereal_day_s) * DVec3::X;
        // Une précession de 2,7e-7 rad par jour reste : le méridien revient à 1e-6 près.
        assert!((x0 - x1).length() < 1.0e-6, "{}", (x0 - x1).length());
    }

    #[test]
    fn an_unknown_body_stays_unrotated_and_the_small_bodies_have_elements() {
        assert_eq!(
            body_orientation("ganymede-of-nowhere", 0.0),
            DQuat::IDENTITY
        );
        for id in ["ceres", "pallas", "vesta", "sun"] {
            assert_ne!(body_orientation(id, 0.0), DQuat::IDENTITY, "{id}");
        }
        // Période de rotation de Cérès (9,074 h) et de Vesta (5,342 h) : Ẇ de la table du § 3.
        assert!((360.0_f64 / 952.1532 * 24.0 - 9.074).abs() < 1.0e-3);
        assert!((360.0_f64 / 1617.3329428 * 24.0 - 5.342).abs() < 1.0e-3);
    }
}
