//! Limite de Roche fluide et masse d'impact (lot P6a ; impacts.md § Limite de Roche, § Règle sans état, § Masse
//! d'impact). Seule source de la formule : la détection (P6e1) et le rapport d'impact (P6a) l'appellent.
//!
//! Fonctions pures sur des nombres, en GM : `G` ne figure que dans la masse d'impact d'une masse saisie en kg.

use crate::collision::{first_inward_crossing, is_encounter_candidate};
use crate::constants::{CONTACT_ENDPOINT_DISTANCE_MULTIPLE, GRAVITATIONAL_CONSTANT_M3_PER_KG_S2};
use crate::det_math;
use crate::state::BodyState;
use crate::step_polynomial::StepPolynomial;
use crate::testmass::encounter::osculating_shell;
use crate::testmass::ring::eval_body;

/// Coefficient de la limite de Roche fluide : `a_fluide = 2,456 R_P (rho_P / rho_S)^(1/3)`. Murray & Dermott 1999,
/// *Solar System Dynamics* (CUP), cité et écrit par Hesselbrock & Minton 2019, arXiv:1811.11884, éq. 1-2 (vérifié
/// dans le preprint ; Murray & Dermott non relu) ; impacts.md § Limite de Roche.
pub const ROCHE_FLUID_COEFFICIENT: f64 = 2.456;

/// Rapport de masses maximal `mu_S / mu_P` d'une paire éligible : la formule suppose `m_S << m_P` (règle R1 et R-1
/// d'impacts.md § Limite de Roche).
pub const ROCHE_SECONDARY_MASS_RATIO_MAX: f64 = 0.1;

/// Limite de Roche fluide en forme GM, m : `a_fluide = 2,456 R_S (mu_P / mu_S)^(1/3)`, équivalente à
/// `2,456 R_P (rho_P / rho_S)^(1/3)` pour des densités moyennes (impacts.md § Règle sans état, « Forme en GM »,
/// vérifiée par le calcul). Vaut 0 si `mu_S`, `mu_P` ou `R_S` n'est pas un nombre fini strictement positif.
pub fn fluid_roche_limit_m(
    r_secondary_m: f64,
    mu_primary_m3_per_s2: f64,
    mu_secondary_m3_per_s2: f64,
) -> f64 {
    let valid = |x: f64| x.is_finite() && x > 0.0;
    if !(valid(r_secondary_m) && valid(mu_primary_m3_per_s2) && valid(mu_secondary_m3_per_s2)) {
        return 0.0;
    }
    ROCHE_FLUID_COEFFICIENT
        * r_secondary_m
        * det_math::cbrt(mu_primary_m3_per_s2 / mu_secondary_m3_per_s2)
}

/// Vrai si la paire est éligible à la règle de Roche : `0 < mu_S <= 0,1 mu_P` (R-1 d'impacts.md ; égalité incluse).
pub fn roche_applies(mu_primary_m3_per_s2: f64, mu_secondary_m3_per_s2: f64) -> bool {
    mu_primary_m3_per_s2.is_finite()
        && mu_primary_m3_per_s2 > 0.0
        && mu_secondary_m3_per_s2.is_finite()
        && mu_secondary_m3_per_s2 > 0.0
        && mu_secondary_m3_per_s2 <= ROCHE_SECONDARY_MASS_RATIO_MAX * mu_primary_m3_per_s2
}

/// Périastre osculateur de l'état relatif `(r, v)` sous `mu`, m (`testmass::encounter::osculating_shell`, partie
/// `q`). `mu` = `mu_P` pour une masse-test, `mu_P + mu_S` pour une paire massive (R-3 d'impacts.md).
pub fn osculating_periapsis_m(
    mu_m3_per_s2: f64,
    r_rel_m: [f64; 3],
    v_rel_m_per_s: [f64; 3],
) -> f64 {
    osculating_shell(mu_m3_per_s2, r_rel_m, v_rel_m_per_s).0
}

/// Masse d'impact d'une masse-test, m^3/s^2 (A5, impacts.md § Masse d'impact) : `gm` s'il est fini et > 0, sinon
/// `G x mass` si `mass` est finie et > 0, sinon `None` (masse inconnue : absorption sans transfert, D62).
/// Placée ici parce que `world` (propriétés de contact) et `content` (lois, fusion) en ont besoin et que `world` ne
/// dépend pas de `content`. Sert aussi de `mu_S` pour Roche (R-1).
pub fn impact_mass_m3_per_s2(gm_m3_per_s2: f64, mass_kg: f64) -> Option<f64> {
    if gm_m3_per_s2.is_finite() && gm_m3_per_s2 > 0.0 {
        Some(gm_m3_per_s2)
    } else if mass_kg.is_finite() && mass_kg > 0.0 {
        Some(GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 * mass_kg)
    } else {
        None
    }
}

/// Entrée d'une paire sous la limite de Roche fluide (lot P6e1 ; impacts.md § Règle sans état, R-2). Les indices sont
/// ceux de l'appelant : pour une masse-test, `primary` est un corps massif et `secondary` la particule.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TidalEntry {
    pub t_tdb_s: f64,
    pub primary: usize,
    pub secondary: usize,
}

/// R-1 : paire éligible, rayons > 0 et GM > 0 des deux corps, `mu_S <= 0,1 mu_P`.
pub fn roche_pair_eligible(mu_p: f64, mu_s: f64, r_p_m: f64, r_s_m: f64) -> bool {
    let radius = |r: f64| r.is_finite() && r > 0.0;
    radius(r_p_m) && radius(r_s_m) && roche_applies(mu_p, mu_s)
}

/// R-3 : contact prévu si et seulement si `r.v < 0` (approche) et `q <= R_P + R_S`, `q` étant le périastre osculateur
/// sous `mu_rel` (`mu_P + mu_S` pour une paire massive ; `mu_P` seul face à une masse-test, que l'appelant passe).
pub fn contact_predicted(
    mu_rel_m3_per_s2: f64,
    r_rel_m: [f64; 3],
    v_rel_m_per_s: [f64; 3],
    radius_sum_m: f64,
) -> bool {
    dot(r_rel_m, v_rel_m_per_s) < 0.0
        && osculating_periapsis_m(mu_rel_m3_per_s2, r_rel_m, v_rel_m_per_s) <= radius_sum_m
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn norm(a: [f64; 3]) -> f64 {
    dot(a, a).sqrt()
}

/// `(P, S)` d'une paire massive : `P` = le plus grand GM (à égalité, le plus petit indice).
fn order_pair(gm: &[f64], i: usize, j: usize) -> (usize, usize) {
    if gm[j] > gm[i] { (j, i) } else { (i, j) }
}

/// Limite `a_fluide` de la paire massive `(p, s)` si elle est éligible (R-1), sinon `None`.
fn pair_limit_m(gm: &[f64], radii: &[f64], p: usize, s: usize) -> Option<f64> {
    if !roche_pair_eligible(gm[p], gm[s], radii[p], radii[s]) {
        return None;
    }
    let limit = fluid_roche_limit_m(radii[s], gm[p], gm[s]);
    (limit > 0.0).then_some(limit)
}

/// Entrées des paires massives dans le pas `step` (R-1, `P` = le plus grand GM) : passage de `d > a_fluide` à
/// `d <= a_fluide` dans le pas, sans contact prévu à l'instant du franchissement (R-3, `mu_rel = mu_P + mu_S`).
/// Sans état : une paire déjà sous la limite au début du pas n'a pas d'entrée, la sortie réarme (R-4). Même
/// routine de franchissement que les contacts ([`first_inward_crossing`]) ; lecture seule. Ordre : paires `(i, j)`,
/// `i < j`.
pub fn tidal_entries(
    step: &StepPolynomial,
    gm_m3_per_s2: &[f64],
    radii_m: &[f64],
) -> Vec<TidalEntry> {
    let n = step.len() / 3;
    let mut out = Vec::new();
    for i in 0..n {
        for j in (i + 1)..n {
            let (p, s) = order_pair(gm_m3_per_s2, i, j);
            let Some(limit) = pair_limit_m(gm_m3_per_s2, radii_m, p, s) else {
                continue;
            };
            if let Some(t) = pair_entry_t(step, (p, s), gm_m3_per_s2, radii_m, limit) {
                out.push(TidalEntry {
                    t_tdb_s: t,
                    primary: p,
                    secondary: s,
                });
            }
        }
    }
    out
}

fn pair_entry_t(
    step: &StepPolynomial,
    (p, s): (usize, usize),
    gm: &[f64],
    radii: &[f64],
    limit_m: f64,
) -> Option<f64> {
    let relative = |h: f64| {
        let (ps, vs) = eval_body(step, h, s);
        let (pp, vp) = eval_body(step, h, p);
        (sub(ps, pp), sub(vs, vp))
    };
    let mu_rel = gm[p] + gm[s];
    let (r0, w0) = relative(0.0);
    if norm(r0) <= limit_m {
        return None;
    }
    let (r1, _) = relative(1.0);
    let near_ends = norm(r0).min(norm(r1)) < CONTACT_ENDPOINT_DISTANCE_MULTIPLE * limit_m;
    if !(near_ends || is_encounter_candidate(r0, w0, limit_m, mu_rel)) {
        return None;
    }
    // Pré-filtre rigoureux (voir `collision::step_cannot_reach`) : une recherche qui ne peut rien trouver est sautée.
    if crate::collision::step_cannot_reach(step, s, p, norm(r0), norm(r1), 0.0, limit_m) {
        return None;
    }
    let h_of = |t: f64| ((t - step.t0_tdb_s) / step.dt_s).min(1.0);
    let distance = |t: f64| norm(relative(h_of(t)).0);
    let t = first_inward_crossing(&distance, limit_m, step.t0_tdb_s, step.t0_tdb_s + step.dt_s)?;
    let (r, v) = relative(h_of(t));
    (!contact_predicted(mu_rel, r, v, radii[p] + radii[s])).then_some(t)
}

/// Entrée « à l'instant » (R-2 b) des paires massives dont un des corps est dans `changed` (créé, déplacé, GM ou
/// rayon changé à `t_tdb_s`) : la paire est sous `a_fluide` recalculée avec les valeurs courantes, sans contact prévu
/// (R-3). Une paire dont les deux corps ont changé n'est émise qu'une fois ; ordre des paires `(i, j)`, `i < j`.
pub fn tidal_entry_at(
    t_tdb_s: f64,
    bodies: &[BodyState],
    radii_m: &[f64],
    changed: &[usize],
) -> Vec<TidalEntry> {
    let gm: Vec<f64> = bodies.iter().map(|b| b.gm_m3_per_s2).collect();
    let mut out = Vec::new();
    for i in 0..bodies.len() {
        for j in (i + 1)..bodies.len() {
            if !(changed.contains(&i) || changed.contains(&j)) {
                continue;
            }
            let (p, s) = order_pair(&gm, i, j);
            let Some(limit) = pair_limit_m(&gm, radii_m, p, s) else {
                continue;
            };
            let r = sub(bodies[s].position_m, bodies[p].position_m);
            let v = sub(bodies[s].velocity_m_per_s, bodies[p].velocity_m_per_s);
            if norm(r) <= limit && !contact_predicted(gm[p] + gm[s], r, v, radii_m[p] + radii_m[s])
            {
                out.push(TidalEntry {
                    t_tdb_s,
                    primary: p,
                    secondary: s,
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Conformité du pré-filtre (`collision::step_cannot_reach`) sur les entrées de Roche : mêmes entrées, mêmes bits, avec et sans
    /// filtre, sur des passages rectilignes au-dessus et au-dessous de `a_fluide`, dont des frôlements à `1e-6` près.
    #[test]
    fn the_prefilter_never_changes_the_roche_entries_found() {
        use crate::collision::{
            PREFILTER_TEST_LOCK, PREFILTER_TEST_SKIPS, set_member_prefilter_enabled,
        };
        use std::sync::atomic::Ordering::Relaxed;
        let _guard = PREFILTER_TEST_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let (gm, radii) = ([1.0e15, 1.0e10], [1.0e6, 1.0e5]);
        let limit = fluid_roche_limit_m(radii[1], gm[0], gm[1]);
        let mut state = 0x9E37_79B9_7F4A_7C15_u64;
        let mut next = || {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 11) as f64 / (1_u64 << 53) as f64
        };
        let (mut found, mut none) = (0, 0);
        let skips_before = PREFILTER_TEST_SKIPS.load(Relaxed);
        for k in 0..4_000 {
            let speed = 1.0e2 * crate::det_math::pow(10.0, 2.5 * next());
            let dt = 1000.0;
            let offset = match k % 4 {
                0 => limit * (1.0 + 1.0e-6),
                1 => limit * (1.0 - 1.0e-6),
                _ => limit * (0.2 + 3.0 * next()),
            };
            let mut step = StepPolynomial::zeroed(6);
            step.dt_s = dt;
            step.t1_tdb_s = dt;
            step.position_m = vec![0.0, 0.0, 0.0, -0.5 * speed * dt, offset, 0.0];
            step.velocity_m_per_s = vec![0.0, 0.0, 0.0, speed, 0.0, 0.0];
            let scale = speed / dt;
            for c in 0..6 {
                step.acceleration_m_per_s2[c] = scale * (next() - 0.5);
            }
            for coefficient in &mut step.b {
                *coefficient = 0.2 * scale * (next() - 0.5);
            }
            set_member_prefilter_enabled(true);
            let with = tidal_entries(&step, &gm, &radii);
            set_member_prefilter_enabled(false);
            let without = tidal_entries(&step, &gm, &radii);
            set_member_prefilter_enabled(true);
            assert_eq!(with, without, "cas {k}");
            for (a, b) in with.iter().zip(&without) {
                assert_eq!(a.t_tdb_s.to_bits(), b.t_tdb_s.to_bits(), "cas {k}");
            }
            if with.is_empty() {
                none += 1
            } else {
                found += 1
            }
        }
        let skips = PREFILTER_TEST_SKIPS.load(Relaxed) - skips_before;
        assert!(skips > 500, "recherches sautées : {skips}");
        assert!(found > 300 && none > 300, "{found} / {none}");
    }

    /// Frontière exacte du filtre pour Roche (`1,01 a_fluide + 1 km`) : au-dessus la recherche est sautée, au-dessous elle a lieu, et
    /// les entrées sont celles de la recherche seule (aucune : la distance minimale réelle dépasse `a_fluide`).
    #[test]
    fn the_roche_prefilter_switches_exactly_at_its_own_boundary() {
        use crate::collision::{
            PREFILTER_TEST_LOCK, PREFILTER_TEST_SKIPS, prefilter_threshold_m,
            set_member_prefilter_enabled,
        };
        use std::sync::atomic::Ordering::Relaxed;
        let _guard = PREFILTER_TEST_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let (gm, radii) = ([1.0e15, 1.0e10], [1.0e6, 1.0e5]);
        let limit = fluid_roche_limit_m(radii[1], gm[0], gm[1]);
        let dt = 1000.0;
        for speed in [1.0e2, 5.0e2, 2.0e3] {
            let half_path = 0.5 * speed * dt;
            for (factor, skipped) in [(1.0 + 1.0e-6, true), (1.0 - 1.0e-6, false)] {
                let d = prefilter_threshold_m(limit) * factor + half_path * (1.0 + 1.0e-9);
                let offset = (d * d - half_path * half_path).sqrt();
                let mut step = StepPolynomial::zeroed(6);
                step.dt_s = dt;
                step.t1_tdb_s = dt;
                step.position_m = vec![0.0, 0.0, 0.0, -half_path, offset, 0.0];
                step.velocity_m_per_s = vec![0.0, 0.0, 0.0, speed, 0.0, 0.0];
                let before = PREFILTER_TEST_SKIPS.load(Relaxed);
                set_member_prefilter_enabled(true);
                let with = tidal_entries(&step, &gm, &radii);
                let jumped = PREFILTER_TEST_SKIPS.load(Relaxed) - before;
                set_member_prefilter_enabled(false);
                let without = tidal_entries(&step, &gm, &radii);
                set_member_prefilter_enabled(true);
                assert_eq!(
                    jumped,
                    u64::from(skipped),
                    "vitesse {speed}, facteur {factor}"
                );
                assert_eq!(with, without);
                assert!(with.is_empty());
            }
        }
    }

    #[test]
    fn invalid_inputs_give_no_limit() {
        assert_eq!(fluid_roche_limit_m(f64::NAN, 1.0, 1.0), 0.0);
        assert_eq!(fluid_roche_limit_m(1.0, f64::INFINITY, 1.0), 0.0);
        assert_eq!(fluid_roche_limit_m(1.0, 0.0, 1.0), 0.0);
    }

    #[test]
    fn equal_bodies_have_the_bare_coefficient() {
        assert_eq!(
            fluid_roche_limit_m(3.0, 5.0, 5.0),
            ROCHE_FLUID_COEFFICIENT * 3.0
        );
    }

    #[test]
    fn circular_orbit_periapsis_is_its_radius() {
        let q = osculating_periapsis_m(
            4.0e14,
            [7.0e6, 0.0, 0.0],
            [0.0, (4.0e14_f64 / 7.0e6).sqrt(), 0.0],
        );
        assert!((q / 7.0e6 - 1.0).abs() < 1e-7);
    }
}
