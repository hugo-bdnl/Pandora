//! Limites de navigation (D39, EF-09b), lot U1 : altitudes minimales, borne de 10^5 au, sphères d'exclusion.
//!
//! Toutes les distances sont des f64 relatifs à une cible ou à l'origine : `UniversePos` n'est manipulée que par
//! `try_add` et `delta_m` (ADR-0003, ADR-0010 règle 2).

use glam::DVec3;
use pandora_coords::UniversePos;
use pandora_model::ObjectId;
use pandora_model::galactic::solar_system_origin;

use crate::rig::NavTarget;

/// 1 au = 149 597 870 700 m exactement (IAU 2012, résolution B2) ; limite = 10^5 au (EF-09b), mesurée depuis
/// `solar_system_origin()` (barycentre du système solaire ; écart au Soleil ≤ 2 × 10^9 m, soit 10^-7 en relatif).
pub const MAX_DISTANCE_FROM_SUN_M: f64 = 1.0e5 * 149_597_870_700.0;

/// D39 : altitude minimale au-dessus de la Terre (m).
const EARTH_MIN_ALTITUDE_M: f64 = 400_000.0;
/// Identifiant Horizons de la Terre (centre, `"399"`).
const EARTH_HORIZONS_ID: &str = "399";
/// D39 : altitude minimale des autres corps, en fraction du rayon.
const MIN_ALTITUDE_RADIUS_FRACTION: f64 = 0.1;
/// Sous cette fraction du rayon d'exclusion, une direction radiale est jugée indéfinie.
const UNDEFINED_DIRECTION_FRACTION: f64 = 1.0e-9;

/// D39 : `"399"` (Terre) -> 400 km ; autres -> 0,1 rayon (rayon non fini ou ≤ 0 -> 0).
pub fn min_altitude_m(horizons_id: Option<&str>, radius_m: f64) -> f64 {
    if horizons_id == Some(EARTH_HORIZONS_ID) {
        EARTH_MIN_ALTITUDE_M
    } else if radius_m.is_finite() && radius_m > 0.0 {
        MIN_ALTITUDE_RADIUS_FRACTION * radius_m
    } else {
        0.0
    }
}

/// Distance (m) de `pos` à l'origine du système solaire.
pub(crate) fn origin_distance_m(pos: UniversePos) -> f64 {
    UniversePos::delta_m(solar_system_origin(), pos).length()
}

/// Une cible est utilisable si son rayon est fini et > 0, son altitude minimale finie et ≥ 0, sa sphère d'exclusion
/// finie et plus petite que la zone navigable (un rayon démesuré fait déborder les cellules), sa position finie et
/// dans la zone navigable (une position à 10^31 m ne mène nulle part et ferait sauter la caméra).
pub(crate) fn is_valid_target(t: &NavTarget) -> bool {
    let rho = exclusion_radius_m(t);
    t.radius_m.is_finite()
        && t.radius_m > 0.0
        && t.min_altitude_m.is_finite()
        && t.min_altitude_m >= 0.0
        && rho.is_finite()
        && rho < MAX_DISTANCE_FROM_SUN_M
        && t.position.offset_m.is_finite()
        && origin_distance_m(t.position) <= MAX_DISTANCE_FROM_SUN_M
}

/// Les cibles utilisables, dans l'ordre reçu ; les autres sont ignorées sans bruit (`app` les journalise).
pub(crate) fn valid_targets(targets: &[NavTarget]) -> Vec<NavTarget> {
    targets.iter().copied().filter(is_valid_target).collect()
}

/// Sphère d'exclusion : rayon + altitude minimale (D39), frontière dure.
pub(crate) fn exclusion_radius_m(t: &NavTarget) -> f64 {
    t.radius_m + t.min_altitude_m
}

/// Distance maximale caméra-cible en orbite : la caméra reste dans la sphère de 10^5 au autour de l'origine
/// (inégalité triangulaire), au moins `2 ρ`.
pub(crate) fn max_zoom_distance_m(t: &NavTarget) -> f64 {
    let rho = exclusion_radius_m(t);
    (MAX_DISTANCE_FROM_SUN_M - origin_distance_m(t.position)).max(2.0 * rho)
}

/// Ramène radialement `pos` sur la sphère de 10^5 au s'il la dépasse. Erreur de position : `pos` inchangée.
pub(crate) fn clamp_outer(pos: UniversePos) -> UniversePos {
    let origin = solar_system_origin();
    let v = UniversePos::delta_m(origin, pos);
    let len = v.length();
    if len.is_nan() || len <= MAX_DISTANCE_FROM_SUN_M {
        return pos;
    }
    origin
        .try_add(v * (MAX_DISTANCE_FROM_SUN_M / len))
        .unwrap_or(pos)
}

/// Premier contact d'un déplacement avec une sphère d'exclusion.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Contact {
    pub id: ObjectId,
    /// Fraction du déplacement (0 à 1) atteinte au contact.
    pub fraction: f64,
}

/// Fraction `s` du segment `p0 + s v` où il entre dans la sphère de rayon `rho` centrée à l'origine ; `p0` hors de
/// la sphère. Forme stable : `s = c / (-b + sqrt(b² - a c))`.
fn segment_entry_fraction(p0: DVec3, v: DVec3, rho: f64) -> Option<f64> {
    let (a, b, c) = (
        v.length_squared(),
        p0.dot(v),
        p0.length_squared() - rho * rho,
    );
    if c <= 0.0 || a == 0.0 || b >= 0.0 {
        return None;
    }
    let discriminant = b * b - a * c;
    if discriminant < 0.0 {
        return None;
    }
    let s = c / (-b + discriminant.sqrt());
    (0.0..=1.0).contains(&s).then_some(s)
}

/// Premier contact du segment `prev -> next` avec une sphère d'exclusion : un déplacement ne traverse jamais un
/// corps entre deux images. `None` si aucun contact (ou si `prev` est déjà dans une sphère : `push_out_*`).
#[allow(dead_code)] // consommé par U1b (free.rs) ; l'orchestrateur retire l'attribut après la vague 2
pub(crate) fn first_contact(
    prev: UniversePos,
    next: UniversePos,
    targets: &[NavTarget],
) -> Option<Contact> {
    let v = UniversePos::delta_m(prev, next);
    targets
        .iter()
        .filter_map(|t| {
            let p0 = UniversePos::delta_m(t.position, prev);
            segment_entry_fraction(p0, v, exclusion_radius_m(t))
                .map(|fraction| Contact { id: t.id, fraction })
        })
        .min_by(|x, y| x.fraction.total_cmp(&y.fraction).then(x.id.cmp(&y.id)))
}

/// Point du segment `prev -> next` à la fraction donnée (0 à 1). Erreur de position : `prev`.
#[allow(dead_code)] // consommé par U1b (free.rs) ; l'orchestrateur retire l'attribut après la vague 2
pub(crate) fn point_along(prev: UniversePos, next: UniversePos, fraction: f64) -> UniversePos {
    prev.try_add(UniversePos::delta_m(prev, next) * fraction)
        .unwrap_or(prev)
}

/// Direction `from` -> `pos` unitaire, ou `fallback_dir` (normalisée) si `pos` est (presque) sur le centre.
fn radial_direction(rel: DVec3, rho: f64, fallback_dir: DVec3) -> DVec3 {
    let d = rel.length();
    if d > UNDEFINED_DIRECTION_FRACTION * rho {
        rel / d
    } else {
        fallback_dir.try_normalize().unwrap_or(DVec3::X)
    }
}

/// Place `pos` à la distance radiale `distance_m` du centre de `t`. Erreur de position : `pos`.
fn place_radially(
    t: &NavTarget,
    pos: UniversePos,
    distance_m: f64,
    fallback_dir: DVec3,
) -> UniversePos {
    let rel = UniversePos::delta_m(t.position, pos);
    let dir = radial_direction(rel, exclusion_radius_m(t), fallback_dir);
    t.position.try_add(dir * distance_m).unwrap_or(pos)
}

/// Projection radiale hors de toute sphère d'exclusion (frontière dure). `fallback_dir` : direction à prendre si
/// `pos` est exactement au centre.
#[allow(dead_code)] // consommé par U1b (free.rs) ; l'orchestrateur retire l'attribut après la vague 2
pub(crate) fn push_out_hard(
    pos: UniversePos,
    targets: &[NavTarget],
    fallback_dir: DVec3,
) -> UniversePos {
    targets.iter().fold(pos, |p, t| {
        let rho = exclusion_radius_m(t);
        if UniversePos::delta_m(t.position, p).length() < rho {
            place_radially(t, p, rho, fallback_dir)
        } else {
            p
        }
    })
}

/// Remappage radial doux de classe C1 dans `[0 ; 2ρ]` de chaque corps hors `excluded` : `d' = ρ + d²/(4ρ)` (donc
/// `d' ≥ ρ`, `d'(2ρ) = 2ρ`, dérivée 1 à `2ρ`). Pour les corps de `excluded` (départ et cible d'un vol) : projection
/// dure seulement.
#[allow(dead_code)] // consommé par U1c (fly_to.rs) ; l'orchestrateur retire l'attribut après la vague 2
pub(crate) fn push_out_soft(
    pos: UniversePos,
    targets: &[NavTarget],
    excluded: &[ObjectId],
    fallback_dir: DVec3,
) -> UniversePos {
    targets.iter().fold(pos, |p, t| {
        let rho = exclusion_radius_m(t);
        let d = UniversePos::delta_m(t.position, p).length();
        if excluded.contains(&t.id) {
            if d < rho {
                place_radially(t, p, rho, fallback_dir)
            } else {
                p
            }
        } else if d < 2.0 * rho {
            place_radially(t, p, rho + d * d / (4.0 * rho), fallback_dir)
        } else {
            p
        }
    })
}

/// Distance à la sphère d'exclusion de `t` (≥ 0), en m.
fn clearance_m(pos: UniversePos, t: &NavTarget) -> f64 {
    (UniversePos::delta_m(t.position, pos).length() - exclusion_radius_m(t)).max(0.0)
}

/// Altitude (m) de `pos` au-dessus de la **surface** (distance au centre - rayon, ≥ 0) du corps dont la sphère
/// d'exclusion est la plus proche ; `None` sans cible. Ce n'est pas le dégagement `clearance_m`, qui compte à
/// partir de la sphère d'exclusion et ne sert qu'à désigner le corps.
pub(crate) fn nearest_surface_altitude_m(pos: UniversePos, targets: &[NavTarget]) -> Option<f64> {
    nearest_body(pos, targets)
        .map(|t| (UniversePos::delta_m(t.position, pos).length() - t.radius_m).max(0.0))
}

/// Le corps dont la sphère d'exclusion est la plus proche de `pos` (égalité : plus petit `ObjectId`).
pub(crate) fn nearest_body(pos: UniversePos, targets: &[NavTarget]) -> Option<&NavTarget> {
    targets.iter().min_by(|a, b| {
        clearance_m(pos, a)
            .total_cmp(&clearance_m(pos, b))
            .then(a.id.cmp(&b.id))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(m: DVec3) -> UniversePos {
        solar_system_origin().try_add(m).expect("position finie")
    }

    fn body(id: u64, centre_m: DVec3, radius_m: f64) -> NavTarget {
        NavTarget {
            id: ObjectId(id),
            position: at(centre_m),
            radius_m,
            min_altitude_m: 0.1 * radius_m,
            is_light_source: false,
        }
    }

    #[test]
    fn min_altitude_follows_d39() {
        let r = 6_371_008.4;
        assert_eq!(min_altitude_m(Some("399"), r), 400_000.0);
        assert_eq!(min_altitude_m(Some("301"), 1_737_400.0), 173_740.0);
        assert_eq!(min_altitude_m(None, 1_000.0), 100.0);
        assert_eq!(min_altitude_m(Some("10"), 695_700_000.0), 69_570_000.0);
        assert_eq!(min_altitude_m(None, f64::NAN), 0.0);
    }

    #[test]
    fn invalid_targets_are_filtered() {
        let ok = body(1, DVec3::ZERO, 1.0e6);
        let bad = [
            NavTarget {
                radius_m: 0.0,
                ..ok
            },
            NavTarget {
                radius_m: f64::NAN,
                ..ok
            },
            NavTarget {
                radius_m: f64::INFINITY,
                ..ok
            },
            NavTarget {
                radius_m: -1.0,
                ..ok
            },
            NavTarget {
                radius_m: f64::MAX,
                ..ok
            },
            NavTarget {
                radius_m: MAX_DISTANCE_FROM_SUN_M,
                ..ok
            },
            NavTarget {
                radius_m: f64::MAX,
                min_altitude_m: f64::MAX, // somme infinie
                ..ok
            },
            NavTarget {
                min_altitude_m: f64::NAN,
                ..ok
            },
            NavTarget {
                min_altitude_m: -1.0,
                ..ok
            },
            NavTarget {
                position: UniversePos {
                    cell: [i64::MAX - 1, 0, 0],
                    offset_m: DVec3::ZERO,
                },
                ..ok
            },
            NavTarget {
                position: UniversePos {
                    cell: [0; 3],
                    offset_m: DVec3::NAN,
                },
                ..ok
            },
        ];
        assert_eq!(valid_targets(&bad), Vec::new());
        assert_eq!(valid_targets(&[bad[0], ok]), vec![ok]);
    }

    #[test]
    fn clamp_outer_projects_onto_the_sphere_and_leaves_inside_points_alone() {
        let inside = at(DVec3::new(1.0e12, 0.0, 0.0));
        assert_eq!(clamp_outer(inside), inside);
        let outside = at(DVec3::new(0.0, 3.0 * MAX_DISTANCE_FROM_SUN_M, 0.0));
        let clamped = clamp_outer(outside);
        let d = origin_distance_m(clamped);
        assert!((d / MAX_DISTANCE_FROM_SUN_M - 1.0).abs() < 1.0e-12, "{d}");
        let direction = UniversePos::delta_m(solar_system_origin(), clamped).normalize();
        assert!((direction - DVec3::Y).length() < 1.0e-12);
        // Position à la limite des cellules : pas de panique, résultat sur la sphère.
        let far = UniversePos {
            cell: [i64::MAX - 1, 0, 0],
            offset_m: DVec3::ZERO,
        };
        assert!(origin_distance_m(clamp_outer(far)) <= MAX_DISTANCE_FROM_SUN_M * (1.0 + 1.0e-12));
    }

    #[test]
    fn max_zoom_distance_keeps_the_camera_inside_the_sphere_and_has_a_floor() {
        let earth_like = body(1, DVec3::new(1.5e11, 0.0, 0.0), 6.0e6);
        let d_max = max_zoom_distance_m(&earth_like);
        assert!((d_max - (MAX_DISTANCE_FROM_SUN_M - 1.5e11)).abs() < 1.0);
        // Cible hors de la sphère : plancher 2ρ.
        let outside = NavTarget {
            position: at(DVec3::new(2.0 * MAX_DISTANCE_FROM_SUN_M, 0.0, 0.0)),
            ..earth_like
        };
        assert_eq!(
            max_zoom_distance_m(&outside),
            2.0 * exclusion_radius_m(&outside)
        );
    }

    #[test]
    fn first_contact_stops_a_fast_move_that_would_tunnel_through_a_body() {
        let sun = body(1, DVec3::ZERO, 1.0e6); // ρ = 1,1e6
        let (prev, next) = (
            at(DVec3::new(-5.0e6, 0.0, 0.0)),
            at(DVec3::new(5.0e6, 0.0, 0.0)),
        );
        let contact = first_contact(prev, next, &[sun]).expect("contact");
        assert_eq!(contact.id, ObjectId(1));
        assert!((contact.fraction - (5.0e6 - 1.1e6) / 1.0e7).abs() < 1.0e-12);
        let stop = point_along(prev, next, contact.fraction);
        assert!((origin_distance_m(stop) - 1.1e6).abs() < 1.0e-3);
        // Trajet qui passe à côté, qui s'éloigne, qui s'arrête avant : aucun contact.
        let beside = at(DVec3::new(-5.0e6, 2.0e6, 0.0));
        let beside_end = at(DVec3::new(5.0e6, 2.0e6, 0.0));
        assert_eq!(first_contact(beside, beside_end, &[sun]), None);
        assert_eq!(
            first_contact(next, prev, &[body(2, DVec3::new(9.0e6, 0.0, 0.0), 1.0e6)]),
            None
        );
        assert_eq!(
            first_contact(prev, at(DVec3::new(-3.0e6, 0.0, 0.0)), &[sun]),
            None
        );
        // Deux corps sur le trajet : le premier rencontré.
        let second = body(2, DVec3::new(3.0e6, 0.0, 0.0), 1.0e5);
        assert_eq!(
            first_contact(prev, next, &[second, sun]).map(|c| c.id),
            Some(ObjectId(1))
        );
    }

    #[test]
    fn push_out_hard_projects_onto_the_exclusion_sphere() {
        let sun = body(1, DVec3::ZERO, 1.0e6);
        let pushed = push_out_hard(at(DVec3::new(3.0e5, 0.0, 4.0e5)), &[sun], DVec3::X);
        assert!((origin_distance_m(pushed) - 1.1e6).abs() < 1.0e-3);
        let direction = UniversePos::delta_m(solar_system_origin(), pushed).normalize();
        assert!((direction - DVec3::new(0.6, 0.0, 0.8)).length() < 1.0e-12);
        // Au centre : direction de repli.
        let centred = push_out_hard(at(DVec3::ZERO), &[sun], DVec3::Y * 7.0);
        let direction = UniversePos::delta_m(solar_system_origin(), centred).normalize();
        assert!((direction - DVec3::Y).length() < 1.0e-12);
        // Hors sphère : inchangé.
        let outside = at(DVec3::new(2.0e6, 0.0, 0.0));
        assert_eq!(push_out_hard(outside, &[sun], DVec3::X), outside);
    }

    #[test]
    fn push_out_soft_is_c1_and_never_enters_the_sphere() {
        let sun = body(1, DVec3::ZERO, 1.0e6);
        let rho = 1.1e6;
        let remap = |d: f64| {
            origin_distance_m(push_out_soft(
                at(DVec3::new(d, 0.0, 0.0)),
                &[sun],
                &[],
                DVec3::X,
            ))
        };
        assert!((remap(0.0) - rho).abs() < 1.0e-3);
        assert!((remap(rho) - (rho + rho / 4.0)).abs() < 1.0e-3);
        assert!((remap(2.0 * rho) - 2.0 * rho).abs() < 1.0e-3);
        assert!((remap(3.0 * rho) - 3.0 * rho).abs() < 1.0e-3);
        let step = 1.0;
        let slope_inside = (remap(2.0 * rho - 2.0 * step) - remap(2.0 * rho - 3.0 * step)) / step;
        let slope_outside = (remap(2.0 * rho + 3.0 * step) - remap(2.0 * rho + 2.0 * step)) / step;
        assert!(
            (slope_inside - slope_outside).abs() < 1.0e-3,
            "{slope_inside} {slope_outside}"
        );
        for k in 0..=100 {
            assert!(remap(f64::from(k) * 0.03 * rho) >= rho - 1.0e-3);
        }
        // Un corps exclu (départ, cible) : projection dure seulement.
        let hard = origin_distance_m(push_out_soft(
            at(DVec3::new(1.5e6, 0.0, 0.0)),
            &[sun],
            &[ObjectId(1)],
            DVec3::X,
        ));
        assert!((hard - 1.5e6).abs() < 1.0e-3);
    }

    #[test]
    fn nearest_surface_altitude_and_nearest_body() {
        let a = body(1, DVec3::ZERO, 1.0e6);
        let b = body(2, DVec3::new(1.0e8, 0.0, 0.0), 1.0e6);
        let pos = at(DVec3::new(9.0e7, 0.0, 0.0));
        assert_eq!(nearest_body(pos, &[a, b]).map(|t| t.id), Some(ObjectId(2)));
        // Altitude de surface (distance - rayon), pas de la sphère d'exclusion.
        let h = nearest_surface_altitude_m(pos, &[a, b]).expect("altitude");
        assert!((h - (1.0e7 - 1.0e6)).abs() < 1.0e-3);
        assert_eq!(nearest_surface_altitude_m(pos, &[]), None);
        assert_eq!(nearest_surface_altitude_m(at(DVec3::ZERO), &[a]), Some(0.0));
        // Entre la surface et la sphère d'exclusion : altitude positive.
        let inside = at(DVec3::new(1.05e6, 0.0, 0.0));
        let h = nearest_surface_altitude_m(inside, &[a]).expect("altitude");
        assert!((h - 5.0e4).abs() < 1.0e-3);
        // Égalité : plus petit ObjectId.
        let mid = at(DVec3::new(5.0e7, 0.0, 0.0));
        assert_eq!(nearest_body(mid, &[b, a]).map(|t| t.id), Some(ObjectId(1)));
    }
}
