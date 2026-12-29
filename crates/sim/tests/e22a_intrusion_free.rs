//! `Intrusion` dans un système non lié à l'étoile (lunes-et-aplatissement.md § 6.0, tests H2 à H7). Montage : Jupiter et
//! Callisto seule (circulaire), étoile à 100 au ; constantes et seuils du tableau du § 6.0.
//!
//! | Test | Attendu |
//! |---|---|
//! | H2 | libre, intrus de GM 10¹³ : seuil `R_E` = 0,351119 au |
//! | H3 | libre, intrus de GM solaire : seuil `R_E` = 1,997530 au |
//! | H4 | lié (4 000 m/s) : ancienne règle, `d < R_H` |
//! | H5 | étoile absente ou de GM nul : réponses de H2 et H3 |
//! | H6 | deux intrus : la boucle continue après le premier |
//! | H7 | lune très allégée : seuil `10 r_max` |

use pandora_sim::subsystem::{BreakMotif, HILL_FRACTION, HierarchyWatch, first_break};

const MU_PLANET: f64 = 1.266_865_3e17;
const MU_CALLISTO: f64 = 7.179_283_402_579_837e12;
const R_CALLISTO_M: f64 = 1.88e9;
const MU_STAR: f64 = 1.327_124_4e20;
const AU_M: f64 = 1.495_978_707e11;
/// Au-dessus et au-dessous de la vitesse de libération de l'étoile à 100 au (4 214,2 m/s).
const FREE_M_PER_S: f64 = 5_000.0;
const BOUND_M_PER_S: f64 = 4_000.0;

#[derive(Clone, Copy)]
enum Star {
    Present,
    Absent,
    Massless,
}

/// Verdict pour les intrus `(distance à B en au, GM)`, B allant à `speed` relativement à l'étoile.
fn breaks(star: Star, speed: f64, moon_gm: f64, intruders: &[(f64, f64)]) -> bool {
    let gm = [MU_PLANET, moon_gm];
    let v = ((MU_PLANET + MU_CALLISTO) / R_CALLISTO_M).sqrt();
    let pos = [0.0, 0.0, 0.0, R_CALLISTO_M, 0.0, 0.0];
    let vel = [0.0, 0.0, 0.0, 0.0, v, 0.0];
    let b = [100.0 * AU_M, 0.0, 0.0];
    let mut global_pos = vec![0.0, 0.0, 0.0, b[0], b[1], b[2]];
    let mut global_gm = vec![MU_STAR, MU_PLANET + moon_gm];
    for &(d_au, mu) in intruders {
        global_pos.extend_from_slice(&[b[0], d_au * AU_M, 0.0]);
        global_gm.push(mu);
    }
    if matches!(star, Star::Massless) {
        global_gm[0] = 0.0;
    }
    let watch = HierarchyWatch {
        hill_fraction: HILL_FRACTION,
        sun: (!matches!(star, Star::Absent)).then_some(0),
    };
    let found = first_break(&watch, &gm, &pos, &vel, &global_pos, &global_gm, 1, |i| {
        if i == 1 { [0.0, speed, 0.0] } else { [0.0; 3] }
    });
    assert!(matches!(found, None | Some((BreakMotif::Intrusion, 0))));
    found.is_some()
}

fn free(d_au: f64, mu: f64) -> bool {
    breaks(Star::Present, FREE_M_PER_S, MU_CALLISTO, &[(d_au, mu)])
}

#[test]
fn h2_a_light_intruder_is_seen_at_the_quadrupole_radius() {
    assert!(free(0.350, 1.0e13));
    assert!(!free(0.352, 1.0e13));
    assert!(!free(3.0, 1.0e13));
}

#[test]
fn h3_a_star_sized_intruder_is_seen_further_out() {
    assert!(free(1.99, MU_STAR));
    assert!(!free(2.01, MU_STAR));
}

#[test]
fn h4_a_bound_planet_keeps_the_hill_sphere_rule() {
    let bound = |d| breaks(Star::Present, BOUND_M_PER_S, MU_CALLISTO, &[(d, 1.0e13)]);
    assert!(bound(3.0));
    assert!(!bound(7.0));
}

#[test]
fn h5_without_a_star_only_proximity_counts() {
    for star in [Star::Absent, Star::Massless] {
        let at = |d, mu| breaks(star, FREE_M_PER_S, MU_CALLISTO, &[(d, mu)]);
        assert!(at(0.350, 1.0e13));
        assert!(!at(0.352, 1.0e13));
        assert!(!at(3.0, 1.0e13));
        assert!(at(1.99, MU_STAR));
        assert!(!at(2.01, MU_STAR));
    }
}

#[test]
fn h6_a_distant_first_body_does_not_hide_a_close_second_one() {
    let two = [(3.0, 1.0e13), (0.3, 1.0e13)];
    assert!(breaks(Star::Present, FREE_M_PER_S, MU_CALLISTO, &two));
}

#[test]
fn h7_a_very_light_moon_keeps_a_margin_of_ten_orbit_radii() {
    let light = MU_CALLISTO / 1.0e9;
    let at = |d_m: f64| {
        let d_au = d_m / AU_M;
        breaks(Star::Present, FREE_M_PER_S, light, &[(d_au, 1.0e13)])
    };
    assert!(at(1.87e10));
    assert!(!at(1.89e10));
}
