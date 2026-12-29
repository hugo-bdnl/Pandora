//! Lot 1e d'E1.2 : contrôle des déclencheurs de hiérarchie à l'instant courant d'un sous-système (ADR-0029 § 4, « puis contrôle
//! des déclencheurs à `t_e` » après un événement utilisateur sur un membre).
//!
//! | Test | Critère |
//! |---|---|
//! | `a_bound_system_raises_nothing_now` | système synthétique lié (orbites circulaires) : aucune rupture |
//! | `a_moon_pushed_above_the_escape_speed_breaks_at_the_current_instant` | Europe à 1,01 `v_esc` : `Unbound` de la lune 2, à l'instant courant |
//! | `a_moon_just_below_the_escape_speed_does_not_break` | Europe à 0,99 `v_esc` : aucune rupture (contrôle négatif, critère strict) |
//! | `the_first_break_is_kept_and_history_clearing_forgets_it` | la première rupture est gardée ; `clear_history` l'efface |
//! | `without_a_watch_nothing_is_evaluated` | sans surveillance, aucune rupture |

mod common;
mod e12_1c_support;

use e12_1c_support::synthetic_spec;
use pandora_sim::subsystem::{
    BreakMotif, HILL_FRACTION, HierarchyWatch, SubsystemInit, SubsystemIntegrator,
};

const T0: f64 = 8.2e8;
const AU_M: f64 = 1.495_978_707e11;
const MU_SUN: f64 = 1.327_124_4e20;

fn watched(init: &SubsystemInit) -> SubsystemIntegrator {
    let mut sys = SubsystemIntegrator::new(init, true).expect("système");
    sys.set_hierarchy_watch(Some(HierarchyWatch {
        hill_fraction: HILL_FRACTION,
        sun: Some(0),
    }));
    sys
}

/// Vitesses du global des montages à deux corps : au repos, le système est lié au Soleil.
const AT_REST: [f64; 6] = [0.0; 6];

/// Global à deux corps : le Soleil en 0 et le barycentre du système en 1, à 5,2 au.
fn global(gm_system: f64) -> (Vec<f64>, Vec<f64>) {
    (
        vec![0.0, 0.0, 0.0, 5.2 * AU_M, 0.0, 0.0],
        vec![MU_SUN, gm_system],
    )
}

/// Init dont la vitesse de la lune 2 (Europe) vaut `k` fois la vitesse de libération de la paire planète-lune.
fn init_with_europa_at(k: f64) -> SubsystemInit {
    let mut init = synthetic_spec(T0).into_init().expect("spec");
    let planet = 0;
    let moon = 2;
    let mu = init.gm_m3_per_s2[planet] + init.gm_m3_per_s2[moon];
    let r: [f64; 3] = std::array::from_fn(|c| init.rho_m[moon][c] - init.rho_m[planet][c]);
    let distance = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt();
    let v: [f64; 3] =
        std::array::from_fn(|c| init.drho_m_per_s[moon][c] - init.drho_m_per_s[planet][c]);
    let speed = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let v_esc = (2.0 * mu / distance).sqrt();
    let planet_velocity = init.drho_m_per_s[planet];
    for (c, dv) in init.drho_m_per_s[moon].iter_mut().enumerate() {
        *dv = planet_velocity[c] + k * v_esc * v[c] / speed;
    }
    init
}

#[test]
fn a_bound_system_raises_nothing_now() {
    let init = synthetic_spec(T0).into_init().expect("spec");
    let mut sys = watched(&init);
    let (pos, gm) = global(init.gm_m3_per_s2.iter().sum());
    sys.check_hierarchy_now(&pos, &AT_REST, &gm);
    assert_eq!(sys.hierarchy_break(), None);
}

#[test]
fn a_moon_pushed_above_the_escape_speed_breaks_at_the_current_instant() {
    let init = init_with_europa_at(1.01);
    let mut sys = watched(&init);
    let (pos, gm) = global(init.gm_m3_per_s2.iter().sum());
    sys.check_hierarchy_now(&pos, &AT_REST, &gm);
    let found = sys.hierarchy_break().expect("une rupture");
    assert_eq!(found.motif, BreakMotif::Unbound);
    assert_eq!(found.member, 2);
    assert_eq!(found.t_tdb_s, sys.time_tdb_s());
    assert_eq!(found.t_tdb_s, T0);
}

#[test]
fn a_moon_just_below_the_escape_speed_does_not_break() {
    // 0,99 v_esc : lié (apocentre à 49 fois la distance, bien en deçà de la moitié du rayon de Hill de Jupiter à 5,2 au pour ce
    // contrôle instantané : seul le critère d'énergie s'applique à l'instant courant).
    let init = init_with_europa_at(0.99);
    let mut sys = watched(&init);
    let (pos, gm) = global(init.gm_m3_per_s2.iter().sum());
    sys.check_hierarchy_now(&pos, &AT_REST, &gm);
    assert_eq!(sys.hierarchy_break(), None);
}

#[test]
fn the_first_break_is_kept_and_history_clearing_forgets_it() {
    let init = init_with_europa_at(1.01);
    let mut sys = watched(&init);
    let (pos, gm) = global(init.gm_m3_per_s2.iter().sum());
    sys.check_hierarchy_now(&pos, &AT_REST, &gm);
    let first = sys.hierarchy_break().expect("rupture");
    // Un second contrôle (autre état de global) ne remplace pas la première rupture.
    let (far, gm_far) = global(init.gm_m3_per_s2.iter().sum());
    let mut far = far;
    far[3] = 30.0 * AU_M;
    sys.check_hierarchy_now(&far, &AT_REST, &gm_far);
    assert_eq!(sys.hierarchy_break(), Some(first));
    sys.clear_history();
    assert_eq!(sys.hierarchy_break(), None);
}

#[test]
fn without_a_watch_nothing_is_evaluated() {
    let init = init_with_europa_at(1.5);
    let mut sys = SubsystemIntegrator::new(&init, true).expect("système");
    let (pos, gm) = global(init.gm_m3_per_s2.iter().sum());
    sys.check_hierarchy_now(&pos, &AT_REST, &gm);
    assert_eq!(sys.hierarchy_break(), None);
    // État de global de taille incohérente : rien n'est évalué non plus, jamais une panique.
    let mut watched_sys = watched(&init);
    watched_sys.check_hierarchy_now(&pos[..4], &AT_REST[..4], &gm);
    assert_eq!(watched_sys.hierarchy_break(), None);
}
