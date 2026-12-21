//! Contacts internes d'un système (lot 1f d'E1.2, passe 2, CA-113 : une lune qui percute sa planète aplatie, ou une lune qui en
//! percute une autre ; lunes-et-aplatissement.md § 10).
//!
//! Détection sur le polynôme de chaque pas NATUREL du sous-système (positions `rho` barycentriques, planète en rang 0) :
//! - planète contre lune, planète aplatie : la distance du centre de la lune à la SURFACE de l'ellipsoïde (pôle à l'instant,
//!   [`Ellipsoid::signed_distance_icrf`]) atteint le rayon de la lune ; recherche du franchissement avec la tolérance `SURFACE`
//!   (`TOL-78` (a)) ;
//! - lune contre lune, et planète sans ellipsoïde : sphères, comme le contact massif–massif (`collision::earliest_contact`).
//!
//! Le tri des candidats est celui de `earliest_contact` (paire en approche ou extrémité proche), avec pour la planète aplatie le
//! rayon équatorial comme rayon de dépistage : un sur-ensemble de l'ellipsoïde, le franchissement exact décide.

use crate::collision::{
    CrossingTolerance, first_inward_crossing_with, is_encounter_candidate, step_cannot_reach,
};
use crate::constants::{
    CONTACT_ENDPOINT_DISTANCE_MULTIPLE, MASSIVE_ENCOUNTER_DT_MIN_S, MASSIVE_ENCOUNTER_FRACTION,
};
use crate::ellipsoid::Ellipsoid;
use crate::iau_pole::IauPole;
use crate::step_polynomial::StepPolynomial;
use crate::testmass::ring::eval_body;

/// Géométrie de contact d'un système : rayon de chaque membre et, pour la planète, son ellipsoïde.
#[derive(Debug, Clone, PartialEq)]
pub struct ContactWatch {
    /// Rayon de chaque membre (rang 0 : la planète), m. Un rayon nul ne touche jamais.
    pub radii_m: Vec<f64>,
    /// Ellipsoïde de la planète (rayon courant déjà pris en compte) ; `None` : sphère de `radii_m[0]`.
    pub planet: Option<Ellipsoid>,
}

/// Contact entre deux membres d'un système : rangs `a < b` dans le système.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MemberContact {
    pub t_tdb_s: f64,
    pub a: usize,
    pub b: usize,
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn norm(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

/// Contact le plus précoce du pas `step` entre deux membres (instant, puis plus petit couple `a < b`).
pub fn earliest_member_contact(
    step: &StepPolynomial,
    gm_m3_per_s2: &[f64],
    watch: &ContactWatch,
    pole: &IauPole,
) -> Option<MemberContact> {
    let n = step.len() / 3;
    let mut best: Option<MemberContact> = None;
    for a in 0..n {
        for b in (a + 1)..n {
            let Some(t) = pair_contact(step, gm_m3_per_s2, watch, pole, a, b) else {
                continue;
            };
            if best.is_none_or(|c| t < c.t_tdb_s) {
                best = Some(MemberContact { t_tdb_s: t, a, b });
            }
        }
    }
    best
}

fn pair_contact(
    step: &StepPolynomial,
    gm_m3_per_s2: &[f64],
    watch: &ContactWatch,
    pole: &IauPole,
    a: usize,
    b: usize,
) -> Option<f64> {
    let ellipsoid = watch.planet.filter(|_| a == 0);
    let screening_m = match &ellipsoid {
        Some(e) => e.equatorial_m() + watch.radii_m[b],
        None => watch.radii_m[a] + watch.radii_m[b],
    };
    if !(screening_m > 0.0 && watch.radii_m[b] > 0.0) {
        return None;
    }
    let mu_sum = gm_m3_per_s2[a] + gm_m3_per_s2[b];
    // Position de `b` relative à `a`, et vitesse relative, à l'abscisse normalisée `h` du pas.
    let relative = |h: f64| {
        let (pa, va) = eval_body(step, h, a);
        let (pb, vb) = eval_body(step, h, b);
        (sub(pb, pa), sub(vb, va))
    };
    let (r0, w0) = relative(0.0);
    let (r1, _) = relative(1.0);
    let near_ends = norm(r0).min(norm(r1)) < CONTACT_ENDPOINT_DISTANCE_MULTIPLE * screening_m;
    // Le dépistage de rencontre est écrit pour `r` de a vers b et `w` relative dans le même sens.
    if !(near_ends || is_encounter_candidate(r0, w0, screening_m, mu_sum)) {
        return None;
    }
    // Pré-filtre rigoureux (voir `step_cannot_reach`) : une recherche qui ne peut rien trouver est sautée, mêmes résultats.
    let (offset_m, target_m) = match &ellipsoid {
        Some(e) => (e.equatorial_m(), watch.radii_m[b]),
        None => (0.0, watch.radii_m[a] + watch.radii_m[b]),
    };
    if step_cannot_reach(step, a, b, norm(r0), norm(r1), offset_m, target_m) {
        return None;
    }
    let h_of = |t: f64| ((t - step.t0_tdb_s) / step.dt_s).min(1.0);
    match ellipsoid {
        Some(e) => {
            let at = |t: f64| {
                let (rel, _) = relative(h_of(t));
                e.signed_distance_icrf(rel, pole.direction_at(t))
            };
            first_inward_crossing_with(
                &at,
                watch.radii_m[b],
                step.t0_tdb_s,
                step.t0_tdb_s + step.dt_s,
                CrossingTolerance::SURFACE,
            )
        }
        None => {
            let at = |t: f64| norm(relative(h_of(t)).0);
            first_inward_crossing_with(
                &at,
                watch.radii_m[a] + watch.radii_m[b],
                step.t0_tdb_s,
                step.t0_tdb_s + step.dt_s,
                CrossingTolerance::STANDARD,
            )
        }
    }
}

/// Limiteur de pas de rencontre d'un système (étape 1 d'EF-24, comme `collision::massive_encounter_limit_s` pour le global) : la
/// plus petite borne `max(f (écart - R) / |w|, dt_min)` sur les paires en approche dont le paramètre d'impact linéaire est
/// inférieur à `2 R_cap` ; infinie sans rencontre. Sans lui, un pas naturel enjambe la planète d'un bout à l'autre (force singulière,
/// valeur non finie). L'écart d'une lune à une planète aplatie est la distance signée à la SURFACE (moins le rayon de la lune) : le
/// pas ne dépasse jamais la fraction `f` de l'espace restant avant le contact exact. `position_m`, `velocity_m_per_s` : `3 n`
/// composantes ; `pole` : direction du pôle à l'instant (ICRF).
pub fn encounter_limit_s(
    position_m: &[f64],
    velocity_m_per_s: &[f64],
    gm_m3_per_s2: &[f64],
    watch: &ContactWatch,
    pole: [f64; 3],
) -> f64 {
    let n = watch.radii_m.len();
    let at = |v: &[f64], i: usize| [v[3 * i], v[3 * i + 1], v[3 * i + 2]];
    let mut limit = f64::INFINITY;
    for a in 0..n {
        for b in (a + 1)..n {
            let ellipsoid = watch.planet.filter(|_| a == 0);
            let screening_m = match &ellipsoid {
                Some(e) => e.equatorial_m() + watch.radii_m[b],
                None => watch.radii_m[a] + watch.radii_m[b],
            };
            if !(screening_m > 0.0 && watch.radii_m[b] > 0.0) {
                continue;
            }
            let r = sub(at(position_m, b), at(position_m, a));
            let w = sub(at(velocity_m_per_s, b), at(velocity_m_per_s, a));
            if !is_encounter_candidate(r, w, screening_m, gm_m3_per_s2[a] + gm_m3_per_s2[b]) {
                continue;
            }
            let space_m = match &ellipsoid {
                Some(e) => e.signed_distance_icrf(r, pole) - watch.radii_m[b],
                None => norm(r) - screening_m,
            };
            let bound = MASSIVE_ENCOUNTER_FRACTION * space_m / norm(w);
            limit = limit.min(bound.max(MASSIVE_ENCOUNTER_DT_MIN_S));
        }
    }
    limit
}

#[cfg(test)]
mod tests {
    //! Conformité du pré-filtre (`collision::step_cannot_reach`) : mêmes contacts, mêmes bits, avec et sans filtre, dont une lune qui
    //! frôle juste au-dessus du rayon (et juste en dessous).

    use super::*;
    use crate::collision::{
        PREFILTER_TEST_LOCK, PREFILTER_TEST_SKIPS, prefilter_threshold_m,
        set_member_prefilter_enabled,
    };
    use std::sync::atomic::Ordering::Relaxed;

    const DT_S: f64 = 1000.0;
    const GM: [f64; 2] = [1.0e15, 1.0e10];

    fn pole() -> IauPole {
        IauPole::new(
            [0.0; 3],
            [90.0, 0.0, 0.0],
            Vec::new(),
            Vec::new(),
            Vec::new(),
        )
        .expect("pôle")
    }

    /// Pas rectiligne : le corps 0 au repos à l'origine, le corps 1 le long de `x` à la vitesse `speed`, à `y = offset`, qui passe
    /// à `x = 0` au milieu du pas.
    fn flyby(speed_m_per_s: f64, offset_m: f64) -> StepPolynomial {
        let mut step = StepPolynomial::zeroed(6);
        step.t0_tdb_s = 0.0;
        step.dt_s = DT_S;
        step.t1_tdb_s = DT_S;
        step.position_m = vec![0.0, 0.0, 0.0, -0.5 * speed_m_per_s * DT_S, offset_m, 0.0];
        step.velocity_m_per_s = vec![0.0, 0.0, 0.0, speed_m_per_s, 0.0, 0.0];
        step
    }

    fn contact(step: &StepPolynomial, watch: &ContactWatch, filter: bool) -> Option<MemberContact> {
        set_member_prefilter_enabled(filter);
        let found = earliest_member_contact(step, &GM, watch, &pole());
        set_member_prefilter_enabled(true);
        found
    }

    fn spheres() -> ContactWatch {
        ContactWatch {
            radii_m: vec![1.0e6, 1.0e5],
            planet: None,
        }
    }

    fn oblate() -> ContactWatch {
        ContactWatch {
            radii_m: vec![1.0e6, 1.0e5],
            planet: Some(Ellipsoid::new(1.2e6, 1.0e6).expect("ellipsoïde")),
        }
    }

    /// Rayon de contact en `y` d'un passage au-dessus de l'équateur : `R_lune + a` (ellipsoïde) ou `R_planète + R_lune` (sphères).
    const SPHERE_CONTACT_M: f64 = 1.1e6;
    const OBLATE_CONTACT_M: f64 = 1.3e6;

    #[test]
    fn a_moon_grazing_just_above_the_radius_finds_no_contact_and_just_below_finds_one() {
        let _guard = PREFILTER_TEST_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for (watch, radius) in [(spheres(), SPHERE_CONTACT_M), (oblate(), OBLATE_CONTACT_M)] {
            for speed in [3.0e2, 3.0e3, 2.0e4] {
                for (factor, touches) in [
                    (1.0 + 1.0e-6, false),
                    (1.0 + 1.0e-3, false),
                    (1.0 - 1.0e-6, true),
                    (1.0 - 1.0e-3, true),
                ] {
                    let step = flyby(speed, radius * factor);
                    let (with, without) =
                        (contact(&step, &watch, true), contact(&step, &watch, false));
                    assert_eq!(with, without, "vitesse {speed}, facteur {factor}");
                    assert_eq!(with.is_some(), touches, "vitesse {speed}, facteur {factor}");
                    if let (Some(a), Some(b)) = (with, without) {
                        assert_eq!(a.t_tdb_s.to_bits(), b.t_tdb_s.to_bits());
                    }
                }
            }
        }
    }

    /// 6 000 passages (rayon de dépistage, distance d'approche, vitesse, accélération et coefficients `b` tirés) : le filtre rend
    /// exactement ce que rend la recherche seule, instants compris, et il saute bien des recherches (sinon le test ne dirait rien).
    #[test]
    fn the_prefilter_never_changes_the_contact_found_on_random_steps() {
        let _guard = PREFILTER_TEST_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut state = 0x2545_F491_4F6C_DD1D_u64;
        let mut next = || {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 11) as f64 / (1_u64 << 53) as f64
        };
        let (mut found, mut skipped_candidates) = (0, 0);
        let skips_before = PREFILTER_TEST_SKIPS.load(Relaxed);
        for k in 0..6_000 {
            let (watch, radius) = if k % 2 == 0 {
                (spheres(), SPHERE_CONTACT_M)
            } else {
                (oblate(), OBLATE_CONTACT_M)
            };
            let speed = 1.0e2 * crate::det_math::pow(10.0, 2.5 * next());
            let mut step = flyby(speed, radius * (0.2 + 3.0 * next()));
            // Accélération et coefficients `b` : des courbures de l'ordre de la vitesse sur le pas.
            let scale = speed / DT_S;
            for c in 0..6 {
                step.acceleration_m_per_s2[c] = scale * (next() - 0.5);
            }
            for coefficient in &mut step.b {
                *coefficient = 0.2 * scale * (next() - 0.5);
            }
            let (with, without) = (contact(&step, &watch, true), contact(&step, &watch, false));
            assert_eq!(with, without, "cas {k}");
            if let (Some(a), Some(b)) = (with, without) {
                assert_eq!(a.t_tdb_s.to_bits(), b.t_tdb_s.to_bits(), "cas {k}");
                found += 1;
            } else {
                skipped_candidates += 1;
            }
        }
        // Le filtre saute réellement des recherches (sinon la comparaison avec et sans filtre ne dirait rien).
        let skips = PREFILTER_TEST_SKIPS.load(Relaxed) - skips_before;
        assert!(skips > 1_000, "recherches sautées : {skips}");
        assert!(
            found > 300 && skipped_candidates > 300,
            "{found} / {skipped_candidates}"
        );
    }

    /// Décalage `y` d'un passage rectiligne (vitesse `speed`, milieu du pas à `x = 0`) pour lequel la borne du pré-filtre vaut
    /// exactement `lower_bound_m` : `d0 = d1 = sqrt(h^2 + y^2)` avec `h = v dt / 2`, borne `d - h (1 + 1e-9)`.
    fn offset_for_bound(speed_m_per_s: f64, lower_bound_m: f64) -> f64 {
        let half_path = 0.5 * speed_m_per_s * DT_S;
        let d = lower_bound_m + half_path * (1.0 + 1.0e-9);
        (d * d - half_path * half_path).sqrt()
    }

    /// Juste au-dessus et juste au-dessous de la VRAIE frontière du filtre (`1,01 cible + 1 km`, plus le rayon équatorial pour une
    /// planète aplatie) : au-dessus la recherche est sautée, au-dessous elle a lieu ; dans les deux cas le résultat est celui de la
    /// recherche seule (ici aucun contact : la distance minimale réelle, `y`, dépasse la cible).
    #[test]
    fn the_prefilter_switches_exactly_at_its_own_boundary() {
        let _guard = PREFILTER_TEST_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for (watch, target, surface) in [(spheres(), 1.1e6, 0.0), (oblate(), 1.0e5, 1.2e6)] {
            for speed in [1.0e2, 5.0e2, 2.0e3] {
                let boundary = prefilter_threshold_m(target) + surface;
                for (factor, skipped) in [(1.0 + 1.0e-6, true), (1.0 - 1.0e-6, false)] {
                    let step = flyby(speed, offset_for_bound(speed, boundary * factor));
                    let before = PREFILTER_TEST_SKIPS.load(Relaxed);
                    let with = contact(&step, &watch, true);
                    let jumped = PREFILTER_TEST_SKIPS.load(Relaxed) - before;
                    let without = contact(&step, &watch, false);
                    assert_eq!(
                        jumped,
                        u64::from(skipped),
                        "vitesse {speed}, facteur {factor}"
                    );
                    assert_eq!(with, without, "vitesse {speed}, facteur {factor}");
                    assert!(with.is_none(), "la distance minimale dépasse la cible");
                }
            }
        }
    }
}
