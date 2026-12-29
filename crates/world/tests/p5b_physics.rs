//! Lot P5b, physique d'un événement massif au niveau région (evenements-corps-massifs.md § 4, § 6, § 7 ; tolérances
//! `TOL-49` à `TOL-53`, `TOL-10` à `TOL-14`).
//!
//! | Test | Spec / tolérance |
//! |---|---|
//! | `t4_the_balance_at_te_matches_the_formula_for_seven_events` | T4, `TOL-49` |
//! | `t5_after_te_the_new_invariants_hold_for_100_years_newton` | T5, `TOL-10` à `TOL-13` |
//! | `t17_with_1pn_the_momentum_barycentre_and_newtonian_energy_hold` | T17, `TOL-14`, `TOL-12`, `TOL-13` |
//! | `t6_a_gm_change_follows_the_new_conic_and_a_one_second_delay_fails` | T6, `TOL-51` |
//! | `t7_after_removing_the_only_attractor_the_motion_is_a_uniform_line` | T7, `TOL-52` |
//! | `t8_a_neutral_cut_matches_the_continuous_run` | T8, `TOL-50` |
//! | `t16_b_*`, `t16_c_sweep_*` (Lune x 300 : phases 0 et 2 actives, balayage complet `#[ignore]`) | T16 (b) valeurs exactes, (c) balayage en phase, `TOL-53` ; Soleil x 1,75 et x 2 : phases avec contact massif remplacées, contact (3, 4) vérifié (§ 5.5, § 10.1 (c)) |
//!
//! Suite : `p5b_physics_t16.rs`.

// Scène d'E1.1 (`Fixture::load_e11`, 14 corps) : le critère est une référence figée à 14 corps (REBOUND, tables T16, `region_build` à 14 corps).
mod p5a_common;
mod p5b_physics_common;
mod support;

use p5b_physics_common::*;

#[test]
fn t4_the_balance_at_te_matches_the_formula_for_seven_events() {
    let fx = Fixture::load_e11();
    let build = region_build(&fx, t0());
    let before = cut_massive(&build).bodies;
    let inv_before = invariants(&before);
    let mut worst = (0.0_f64, 0.0_f64, 0.0_f64);
    for (name, ev) in seven() {
        let mut r = region_with(&build, true);
        r.advance_to(t_e()).unwrap();
        r.apply_massive(t_e(), &[edit_of(ev, &build)]).unwrap();
        let after = r.massive().state().bodies;
        let inv_after = invariants(&after);
        let (k, delta) = match ev {
            Event::Remove(k) => (k, None),
            Event::Gm(k, f) => (k, Some((f - 1.0) * before[k].gm_m3_per_s2)),
        };
        let (de, dl, dp) = expected_jump(&before, k, delta);
        let e_err =
            (inv_after.e - inv_before.e - de).abs() / (inv_before.e.abs() + inv_after.e.abs());
        let l_diff: V = std::array::from_fn(|c| inv_after.l[c] - inv_before.l[c] - dl[c]);
        let l_err = norm(l_diff) / norm(inv_before.l).max(norm(inv_after.l));
        let p_diff: V = std::array::from_fn(|c| inv_after.p[c] - inv_before.p[c] - dp[c]);
        let p_err = norm(p_diff) / inv_after.abs_p;
        eprintln!("T4 {name} : E {e_err:.2e}, L {l_err:.2e}, P {p_err:.2e}");
        worst = (worst.0.max(e_err), worst.1.max(l_err), worst.2.max(p_err));
        // TOL-49 : 1e-14.
        assert!(
            e_err <= 1.0e-14 && l_err <= 1.0e-14 && p_err <= 1.0e-14,
            "{name}"
        );
        // La masse totale saute de la quantité attendue.
        let dm = match ev {
            Event::Remove(k) => -before[k].gm_m3_per_s2,
            Event::Gm(k, f) => (f - 1.0) * before[k].gm_m3_per_s2,
        };
        assert!(
            ((inv_after.mass - inv_before.mass - dm) / inv_after.mass).abs() <= 1.0e-15,
            "{name}"
        );
    }
    eprintln!(
        "T4 pire : E {:.2e}, L {:.2e}, P {:.2e} (TOL-49 : 1e-14)",
        worst.0, worst.1, worst.2
    );
}

/// Dérives sur `years` ans, un échantillon tous les 0,1 an, depuis les invariants de l'état juste après l'événement.
fn drifts(
    build: &RegionBuild,
    ev: Event,
    solar_1pn: bool,
    years: f64,
) -> (f64, f64, f64, f64, f64) {
    let mut r = region_with(&massive_only(build), solar_1pn);
    r.advance_to(t_e()).unwrap();
    r.apply_massive(t_e(), &[edit_of(ev, build)]).unwrap();
    let n = r.massive().state().bodies.len();
    let new = invariants(&r.massive().state().bodies);
    let (mut de, mut dl, mut dp, mut dr, mut dnewton) =
        (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
    let samples = (years * 10.0).round() as usize;
    for s in 1..=samples {
        let t = t_e() + 0.1 * (s as f64) * JULIAN_YEAR_S;
        r.advance_to(t).unwrap();
        let bodies: Vec<BodyState> = (0..n)
            .map(|l| {
                let st = r.state(l, t).unwrap();
                BodyState {
                    position_m: st.position_m,
                    velocity_m_per_s: st.velocity_m_per_s,
                    ..r.massive_bodies()[l].clone()
                }
            })
            .collect();
        let now = invariants(&bodies);
        de = de.max(((now.e - new.e) / new.e).abs());
        dnewton = dnewton.max(((now.e - new.e) / new.e).abs());
        dl = dl.max(norm(sub(now.l, new.l)) / norm(new.l));
        dp = dp.max(norm(sub(now.p, new.p)) / now.abs_p);
        let dt = t - t_e();
        let expected: V = std::array::from_fn(|c| new.r_bary[c] + new.p[c] / new.mass * dt);
        dr = dr.max(norm(sub(now.r_bary, expected)));
    }
    (de, dl, dp, dr, dnewton)
}

#[test]
fn t5_after_te_the_new_invariants_hold_for_100_years_newton() {
    let fx = Fixture::load_e11();
    let build = region_build(&fx, t0());
    for (name, ev) in seven() {
        let (de, dl, dp, dr, _) = drifts(&build, ev, false, 100.0);
        eprintln!("T5 {name} : E' {de:.2e}, L' {dl:.2e}, P' {dp:.2e}, barycentre {dr:.2e} m");
        // TOL-10 à TOL-13 sur les NOUVELLES valeurs.
        assert!(de <= 1.0e-12, "{name} : TOL-10");
        assert!(dl <= 1.0e-12, "{name} : TOL-11");
        assert!(dp <= 1.0e-14, "{name} : TOL-12");
        assert!(dr <= 1.0, "{name} : TOL-13");
    }
}

#[test]
fn t17_with_1pn_the_momentum_barycentre_and_newtonian_energy_hold() {
    let fx = Fixture::load_e11();
    let build = region_build(&fx, t0());
    for (name, ev) in [
        ("retrait de Jupiter", Event::Remove(6)),
        ("retrait de la Terre", Event::Remove(3)),
        ("Jupiter x 2", Event::Gm(6, 2.0)),
    ] {
        let (_, _, dp, dr, dnewton) = drifts(&build, ev, true, 100.0);
        eprintln!(
            "T17 {name} : P' {dp:.2e}, barycentre {dr:.2e} m, énergie newtonienne {dnewton:.2e}"
        );
        assert!(dnewton <= 1.0e-8, "{name} : TOL-14");
        assert!(dp <= 1.0e-14, "{name} : TOL-12");
        assert!(dr <= 1.0, "{name} : TOL-13");
    }
}

// ----------------------------------------------------------------------------------------------- T6 : coniques

fn body(id: u64, role: DynamicsRole, state: StateVector, gm: f64) -> RegionBody {
    RegionBody {
        id: ObjectId(id),
        role,
        state,
        gm_m3_per_s2: gm,
        radius_m: if gm > 0.0 { 1.0 } else { 0.0 },
    }
}

/// Soleil au repos plus, selon `massive_companion`, un corps de GM 1e-3 mu ou une masse-test, au péricentre d'une orbite de
/// demi-grand axe 1 au et d'excentricité `e0`.
fn conic_build(e0: f64, massive_companion: bool) -> RegionBuild {
    let mu = GM_SUN_M3_PER_S2;
    let companion_gm = if massive_companion { 1.0e-3 * mu } else { 0.0 };
    let rp = AU_M * (1.0 - e0);
    let vp = ((mu + companion_gm) * (1.0 + e0) / rp).sqrt();
    let still = StateVector {
        position_m: [0.0; 3],
        velocity_m_per_s: [0.0; 3],
    };
    let orbit = StateVector {
        position_m: [rp, 0.0, 0.0],
        velocity_m_per_s: [0.0, vp, 0.0],
    };
    let role = if massive_companion {
        DynamicsRole::Massive
    } else {
        DynamicsRole::TestMass
    };
    RegionBuild {
        non_gravity: Vec::new(),
        flat_planets: Default::default(),
        zonal: None,
        systems: None,
        t0_tdb_s: 0.0,
        grid_epoch_tdb_s: 0.0,
        primary: Some(ObjectId(0)),
        solar_1pn: false,
        test_mass_categories: Vec::new(),
        bodies: vec![
            body(0, DynamicsRole::Massive, still, mu),
            body(1, role, orbit, companion_gm),
        ],
    }
}

/// Erreur relative `|Δr| / a'` à `t_e + k P'` pour `k` donné, contre la conique d'éléments pris à `t_e`.
/// `delay_s` : retard du changement (contrôle de mutation), la référence part toujours de l'état à `t_e`.
fn conic_errors(f: f64, e0: f64, massive_companion: bool, ks: &[f64], delay_s: f64) -> Vec<f64> {
    let build = conic_build(e0, massive_companion);
    let mut r = region_with(&build, false);
    let mu_sun = GM_SUN_M3_PER_S2;
    let companion_gm = build.bodies[1].gm_m3_per_s2;
    let te = 0.37 * JULIAN_YEAR_S;
    r.advance_to(te).unwrap();
    // État à `t_e` : conique de référence (relatif au Soleil), `mu' = f mu_sun + mu_compagnon`.
    let rel_at_te = |r: &NBodyRegion<Ias15>, t: f64| -> (V, V) {
        let (s, c) = (r.state(0, t).unwrap(), r.state(1, t).unwrap());
        (
            sub(c.position_m, s.position_m),
            sub(c.velocity_m_per_s, s.velocity_m_per_s),
        )
    };
    let (rel_r, rel_v) = rel_at_te(&r, te);
    let mu_new = f * mu_sun + companion_gm;
    let el = elements_from_state(rel_r, rel_v, mu_new, te).expect("orbite liée après l'événement");
    let period = std::f64::consts::TAU * (el.a_m * el.a_m * el.a_m / mu_new).sqrt();
    if delay_s > 0.0 {
        r.advance_to(te + delay_s).unwrap();
    }
    r.apply_massive(
        te + delay_s,
        &[MassiveEdit::SetGm {
            local: 0,
            gm_m3_per_s2: f * mu_sun,
        }],
    )
    .unwrap();
    ks.iter()
        .map(|k| {
            let t = te + k * period;
            r.advance_to(t).unwrap();
            let (got_r, _) = rel_at_te(&r, t);
            let (want_r, _) = state_from_elements(&el, t).unwrap();
            norm(sub(got_r, want_r)) / el.a_m
        })
        .collect()
}

#[test]
fn t6_a_gm_change_follows_the_new_conic_and_a_one_second_delay_fails() {
    let mut worst = [0.0_f64; 4];
    for massive in [false, true] {
        for e0 in [0.0, 0.2] {
            for f in [0.75, 1.5, 2.0, 10.0] {
                let errors = conic_errors(f, e0, massive, &[100.37, 1000.37], 0.0);
                eprintln!(
                    "T6 {} f={f} e0={e0} : {:.2e} (100,37 P'), {:.2e} (1000,37 P')",
                    if massive { "massif" } else { "masse-test" },
                    errors[0],
                    errors[1]
                );
                let slot = if massive { 2 } else { 0 };
                worst[slot] = worst[slot].max(errors[0]);
                worst[slot + 1] = worst[slot + 1].max(errors[1]);
                // TOL-51 : 1e-10 à 100,37 P', 1e-8 à 1000,37 P'.
                assert!(
                    errors[0] <= 1.0e-10,
                    "f={f} e0={e0} massif={massive} : 100,37 P'"
                );
                assert!(
                    errors[1] <= 1.0e-8,
                    "f={f} e0={e0} massif={massive} : 1000,37 P'"
                );
            }
        }
    }
    eprintln!(
        "T6 pire : masse-test {:.2e} / {:.2e}, massif {:.2e} / {:.2e}",
        worst[0], worst[1], worst[2], worst[3]
    );
    // Mutation : un changement retardé d'une seconde doit échouer le même seuil (sensibilité au retard).
    for massive in [false, true] {
        let late = conic_errors(1.5, 0.2, massive, &[100.37], 1.0)[0];
        eprintln!(
            "T6 retard de 1 s ({}) : {late:.2e}",
            if massive { "massif" } else { "masse-test" }
        );
        assert!(
            late > 1.0e-10,
            "le retard de 1 s doit être détecté : {late:.2e}"
        );
    }
}

#[test]
fn t7_after_removing_the_only_attractor_the_motion_is_a_uniform_line() {
    let build = conic_build(0.0, true);
    for years in [1.0, 100.0] {
        let mut r = region_with(&build, false);
        let te = 0.37 * JULIAN_YEAR_S;
        r.advance_to(te).unwrap();
        r.apply_massive(te, &[MassiveEdit::Remove { local: 0 }])
            .unwrap();
        let s0 = r.massive().state().bodies[0].clone();
        let t = te + years * JULIAN_YEAR_S;
        r.advance_to(t).unwrap();
        let got = r.state(0, t).unwrap();
        let dt = t - te;
        let want: V = std::array::from_fn(|c| s0.position_m[c] + s0.velocity_m_per_s[c] * dt);
        let err = norm(sub(got.position_m, want));
        let bound = 2.0e-15 * norm(want);
        eprintln!(
            "T7 +{years} an : |Δr| = {err:.3e} m pour {bound:.3e} m (|r| = {:.3e})",
            norm(want)
        );
        assert!(got.position_m.iter().all(|c| c.is_finite()));
        assert!(err <= bound, "TOL-52 : {err} > {bound}");
        assert_eq!(
            got.velocity_m_per_s.map(f64::to_bits),
            s0.velocity_m_per_s.map(f64::to_bits),
            "vitesse constante bit à bit"
        );
    }
}

// ------------------------------------------------------------------------------------- T8 : coupe neutre contre continu

#[test]
fn t8_a_neutral_cut_matches_the_continuous_run() {
    let fx = Fixture::load_e11();
    let build = synthetic_build(&region_build(&fx, t0()));
    let locals = build.bodies.len();
    // TOL-50 : 0,1 m à + 1 an, 5 m à + 10 ans, 100 m à + 100 ans.
    let horizons = [(1.0, 0.1), (10.0, 5.0), (100.0, 100.0)];
    let mut worst = [0.0_f64; 3];
    for days in [3.21, 33.0, 137.3, 512.77, 1001.9] {
        let te = t0() + days * DAY_S;
        for (slot, (years, tol)) in horizons.iter().enumerate() {
            let end = te + years * JULIAN_YEAR_S;
            let mut continuous = region_with(&build, true);
            continuous.advance_to(end).unwrap();
            let mut cut = region_with(&build, true);
            cut.advance_to(te).unwrap();
            cut.apply_massive(te, &[]).unwrap();
            cut.advance_to(end).unwrap();
            let gap = (0..locals)
                .map(|l| {
                    let (a, b) = (
                        continuous.state(l, end).unwrap(),
                        cut.state(l, end).unwrap(),
                    );
                    norm(sub(a.position_m, b.position_m))
                })
                .fold(0.0, f64::max);
            worst[slot] = worst[slot].max(gap);
            assert!(
                gap <= *tol,
                "t_e = +{days} j, +{years} ans : {gap} m > {tol} m"
            );
        }
    }
    eprintln!(
        "T8 pire (massifs et masses-tests) : {:.3e} m / {:.3e} m / {:.3e} m",
        worst[0], worst[1], worst[2]
    );
}
