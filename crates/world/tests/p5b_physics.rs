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
//! | `t16_b_*`, `t16_c_sweep_*` (Lune x 300 : phases 0 et 2 actives, balayage complet `#[ignore]`) | T16 (b) valeurs exactes, (c) balayage en phase, `TOL-53` |

mod p5a_common;
mod support;

use p5a_common::{Fixture, region_build, t0};
use pandora_model::{DynamicsRole, ObjectId, StateVector};
use pandora_sim::constants::{AU_M, DAY_S, GM_SUN_M3_PER_S2, JULIAN_YEAR_S};
use pandora_sim::det_math::{cos, sin};
use pandora_sim::{
    BodyState, ForceKernel, ForceModel, Ias15, Ias15Config, Integrator, State, elements_from_state,
    state_from_elements, test_mass_dt_max_s,
};
use pandora_world::region::nbody::{NBodyRegion, default_step_params};
use pandora_world::region::{MassiveEdit, RegionPropagator};
use pandora_world::world::{RegionBody, RegionBuild};

const T_E_DAYS: f64 = 137.3;

fn t_e() -> f64 {
    t0() + T_E_DAYS * DAY_S
}

fn region_with(build: &RegionBuild, solar_1pn: bool) -> NBodyRegion<Ias15> {
    NBodyRegion::new(
        build,
        Ias15::new(Ias15Config::default()).unwrap(),
        ForceModel {
            kernel: ForceKernel::Pairwise,
            solar_1pn,
        },
        default_step_params(build.grid_epoch_tdb_s, pandora_sim::constants::DEFAULT_EPS),
        1,
    )
    .expect("région")
}

fn massive_only(build: &RegionBuild) -> RegionBuild {
    RegionBuild {
        bodies: build
            .bodies
            .iter()
            .filter(|b| b.role == DynamicsRole::Massive)
            .cloned()
            .collect(),
        ..build.clone()
    }
}

// -------------------------------------------------------------------------- population synthétique de masses-tests

/// Orbite képlérienne héliocentrique (position, vitesse) : éléments classiques, anomalie moyenne `m`.
fn orbit(mu: f64, a: f64, e: f64, inc: f64, om: f64, w: f64, m: f64) -> (V, V) {
    let mut ea = m;
    for _ in 0..50 {
        ea -= (ea - e * sin(ea) - m) / (1.0 - e * cos(ea));
    }
    let (c, s) = (cos(ea), sin(ea));
    let (x, y) = (a * (c - e), a * (1.0 - e * e).sqrt() * s);
    let n = (mu / (a * a * a)).sqrt();
    let d = 1.0 - e * c;
    let (vx, vy) = (-a * n * s / d, a * n * (1.0 - e * e).sqrt() * c / d);
    let (cw, sw, co, so, ci, si) = (cos(w), sin(w), cos(om), sin(om), cos(inc), sin(inc));
    let rot = |x: f64, y: f64| -> V {
        let (x1, y1) = (cw * x - sw * y, sw * x + cw * y);
        let y2 = ci * y1;
        [co * x1 - so * y2, so * x1 + co * y2, si * y1]
    };
    (rot(x, y), rot(vx, vy))
}

struct Lcg(u64);

impl Lcg {
    fn next_f64(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 11) as f64 / (1_u64 << 53) as f64
    }
}

/// Les 40 masses-tests de la mesure du § 6.3 : 20 de la ceinture, 8 de Kuiper, 12 croiseuses de Mars (générateur
/// congruentiel de Knuth, graine 12345), autour du Soleil `sun`. Elles n'ont pas de rencontre proche : c'est le domaine de
/// `TOL-50` et `TOL-53`. (L'échantillon réel de 18 objets contient un géocroiseur dont les rencontres amplifient toute
/// perturbation de l'ordre de l'ulp : 1,1e2 m à + 10 ans pour une coupe neutre, hors de ce domaine.)
// 6,28 (et non 2 pi) : même population que la mesure du § 6.3.
#[allow(clippy::approx_constant)]
fn synthetic_test_masses(sun: &RegionBody) -> Vec<StateVector> {
    let mu = sun.gm_m3_per_s2;
    let mut r = Lcg(12345);
    (0..40)
        .map(|k| {
            let (a, e, inc) = if k < 20 {
                (
                    2.2 + 1.1 * r.next_f64(),
                    0.25 * r.next_f64(),
                    0.3 * r.next_f64(),
                )
            } else if k < 28 {
                (
                    39.0 + 6.0 * r.next_f64(),
                    0.2 * r.next_f64(),
                    0.3 * r.next_f64(),
                )
            } else {
                let a = 1.8 + 0.8 * r.next_f64();
                let q = 1.3 + 0.3 * r.next_f64();
                (a, 1.0 - q / a, 0.3 * r.next_f64())
            };
            let (om, w, m) = (
                6.28 * r.next_f64(),
                6.28 * r.next_f64(),
                6.28 * r.next_f64(),
            );
            let (x, v) = orbit(mu, a * AU_M, e, inc, om, w, m);
            StateVector {
                position_m: std::array::from_fn(|c| x[c] + sun.state.position_m[c]),
                velocity_m_per_s: std::array::from_fn(|c| v[c] + sun.state.velocity_m_per_s[c]),
            }
        })
        .collect()
}

/// Les 14 corps massifs de la scène et les 40 masses-tests synthétiques.
fn synthetic_build(build: &RegionBuild) -> RegionBuild {
    let mut out = massive_only(build);
    let tms = synthetic_test_masses(&out.bodies[0]);
    for (j, state) in tms.into_iter().enumerate() {
        out.bodies.push(RegionBody {
            id: ObjectId(1000 + j as u64),
            role: DynamicsRole::TestMass,
            state,
            gm_m3_per_s2: 0.0,
            radius_m: 0.0,
        });
    }
    out
}

// ------------------------------------------------------------------------------------------ invariants (poids GM)

type V = [f64; 3];

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn norm(a: V) -> f64 {
    dot(a, a).sqrt()
}

/// `E = ½ Σ μ v² − Σ_{i<j} μ_i μ_j / r_ij`, `L = Σ μ r × v`, `P = Σ μ v`, `M = Σ μ`, `R = Σ μ r / M`, `Σ|μ v|`.
struct Invariants {
    e: f64,
    l: V,
    p: V,
    mass: f64,
    r_bary: V,
    abs_p: f64,
}

fn invariants(b: &[BodyState]) -> Invariants {
    let (mut e, mut l, mut p, mut m, mut r, mut abs_p) =
        (0.0, [0.0; 3], [0.0; 3], 0.0, [0.0; 3], 0.0);
    for i in 0..b.len() {
        let mu = b[i].gm_m3_per_s2;
        e += 0.5 * mu * dot(b[i].velocity_m_per_s, b[i].velocity_m_per_s);
        let c = cross(b[i].position_m, b[i].velocity_m_per_s);
        for k in 0..3 {
            l[k] += mu * c[k];
            p[k] += mu * b[i].velocity_m_per_s[k];
            r[k] += mu * b[i].position_m[k];
        }
        m += mu;
        abs_p += mu * norm(b[i].velocity_m_per_s);
        for j in i + 1..b.len() {
            e -= mu * b[j].gm_m3_per_s2 / norm(sub(b[i].position_m, b[j].position_m));
        }
    }
    Invariants {
        e,
        l,
        p,
        mass: m,
        r_bary: [r[0] / m, r[1] / m, r[2] / m],
        abs_p,
    }
}

/// Saut attendu par la spec § 4.1 : retrait du corps `k` (`delta_mu = None`) ou GM changé de `delta_mu`.
fn expected_jump(b: &[BodyState], k: usize, delta_mu: Option<f64>) -> (f64, V, V) {
    let mu = b[k].gm_m3_per_s2;
    let (x, v) = (b[k].position_m, b[k].velocity_m_per_s);
    let u: f64 = (0..b.len())
        .filter(|j| *j != k)
        .map(|j| b[j].gm_m3_per_s2 / norm(sub(x, b[j].position_m)))
        .sum();
    let c = cross(x, v);
    match delta_mu {
        None => (
            -0.5 * mu * dot(v, v) + mu * u,
            c.map(|c| -mu * c),
            v.map(|v| -mu * v),
        ),
        Some(d) => (
            0.5 * d * dot(v, v) - d * u,
            c.map(|c| d * c),
            v.map(|v| d * v),
        ),
    }
}

#[derive(Clone, Copy)]
enum Event {
    Remove(usize),
    Gm(usize, f64),
}

/// Les 7 événements du tableau du § 4.2.
fn seven() -> [(&'static str, Event); 7] {
    [
        ("retrait de Jupiter", Event::Remove(6)),
        ("retrait de la Terre", Event::Remove(3)),
        ("retrait de la Lune", Event::Remove(4)),
        ("retrait du Soleil", Event::Remove(0)),
        ("Jupiter x 2", Event::Gm(6, 2.0)),
        ("Soleil x 0,75", Event::Gm(0, 0.75)),
        ("Soleil x 1,5", Event::Gm(0, 1.5)),
    ]
}

fn edit_of(ev: Event, build: &RegionBuild) -> MassiveEdit {
    match ev {
        Event::Remove(local) => MassiveEdit::Remove { local },
        Event::Gm(local, f) => MassiveEdit::SetGm {
            local,
            gm_m3_per_s2: f * build.bodies[local].gm_m3_per_s2,
        },
    }
}

/// État coupé à `t_e` (sans événement), exact.
fn cut_massive(build: &RegionBuild) -> State {
    let mut r = region_with(build, true);
    r.advance_to(t_e()).unwrap();
    r.hard_sync(t_e(), false).unwrap();
    r.massive().state()
}

#[test]
fn t4_the_balance_at_te_matches_the_formula_for_seven_events() {
    let fx = Fixture::load();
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
    let fx = Fixture::load();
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
    let fx = Fixture::load();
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
    let fx = Fixture::load();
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

// ------------------------------------------------------------------------------------------------------ T16 : dt_max

/// `TOL-53` : écart max des masses-tests à la règle contre la référence, + 20 ans, m.
const TOL_53_M: f64 = 40.0;

/// Les 21 événements de la table (b) du § 10.1 (scène réelle à `t_e` = T0 + 137,3 j) : événement, `dt_max` attendu en
/// jours (puissance de deux, valeur exacte). Indices : 0 Soleil, 1 Mercure, 3 Terre, 4 Lune, 6 Jupiter.
fn dt_max_cases() -> [(&'static str, Option<Event>, f64); 21] {
    [
        ("témoin", None, 32.0),
        ("retrait de Mercure", Some(Event::Remove(1)), 32.0),
        ("retrait de Jupiter", Some(Event::Remove(6)), 32.0),
        ("retrait du Soleil", Some(Event::Remove(0)), 32.0),
        ("retrait de la Terre", Some(Event::Remove(3)), 32.0),
        ("retrait de la Lune", Some(Event::Remove(4)), 32.0),
        ("Jupiter x 10", Some(Event::Gm(6, 10.0)), 32.0),
        ("Soleil x 0,75", Some(Event::Gm(0, 0.75)), 32.0),
        ("Soleil x 1,25", Some(Event::Gm(0, 1.25)), 16.0),
        ("Soleil x 1,5", Some(Event::Gm(0, 1.5)), 8.0),
        ("Soleil x 1,75", Some(Event::Gm(0, 1.75)), 8.0),
        ("Soleil x 2", Some(Event::Gm(0, 2.0)), 4.0),
        ("Soleil x 10", Some(Event::Gm(0, 10.0)), 0.25),
        ("Mercure x 100", Some(Event::Gm(1, 100.0)), 16.0),
        ("Mercure x 1000", Some(Event::Gm(1, 1000.0)), 8.0),
        ("Lune x 10", Some(Event::Gm(4, 10.0)), 16.0),
        ("Lune x 30", Some(Event::Gm(4, 30.0)), 16.0),
        ("Lune x 81", Some(Event::Gm(4, 81.0)), 4.0),
        ("Lune x 300", Some(Event::Gm(4, 300.0)), 1.0),
        ("Lune x 1000", Some(Event::Gm(4, 1000.0)), 0.125),
        ("Terre x 2", Some(Event::Gm(3, 2.0)), 8.0),
    ]
}

fn apply_to_state(s: &State, ev: Option<Event>) -> (State, Option<usize>) {
    let mut s = s.clone();
    match ev {
        None => (s, Some(0)),
        Some(Event::Remove(k)) => {
            s.bodies.remove(k);
            (s, if k == 0 { None } else { Some(0) })
        }
        Some(Event::Gm(k, f)) => {
            s.bodies[k].gm_m3_per_s2 *= f;
            (s, Some(0))
        }
    }
}

/// Simulation neuve à `te_s` depuis `s` (massifs) et les masses-tests de `template`, `dt_max` imposé.
fn fresh_from(
    template: &RegionBuild,
    te_s: f64,
    s: &State,
    tms: &[StateVector],
    primary: Option<usize>,
    dt_max_s: f64,
) -> NBodyRegion<Ias15> {
    let mut bodies = Vec::new();
    for (i, b) in s.bodies.iter().enumerate() {
        bodies.push(RegionBody {
            id: ObjectId(i as u64),
            role: DynamicsRole::Massive,
            state: StateVector {
                position_m: b.position_m,
                velocity_m_per_s: b.velocity_m_per_s,
            },
            gm_m3_per_s2: b.gm_m3_per_s2,
            radius_m: b.radius_m,
        });
    }
    for (j, st) in tms.iter().enumerate() {
        bodies.push(RegionBody {
            id: ObjectId(1000 + j as u64),
            role: DynamicsRole::TestMass,
            state: *st,
            gm_m3_per_s2: 0.0,
            radius_m: 0.0,
        });
    }
    let build = RegionBuild {
        t0_tdb_s: te_s,
        grid_epoch_tdb_s: te_s,
        primary: primary.map(|_| ObjectId(0)),
        solar_1pn: primary.is_some(),
        bodies,
        ..template.clone()
    };
    let mut params = default_step_params(te_s, pandora_sim::constants::DEFAULT_EPS);
    params.dt_max_test_mass_s = dt_max_s;
    NBodyRegion::new(
        &build,
        Ias15::new(Ias15Config::default()).unwrap(),
        ForceModel {
            kernel: ForceKernel::Pairwise,
            solar_1pn: primary.is_some(),
        },
        params,
        1,
    )
    .unwrap()
}

/// État massif coupé (exact) et masses-tests de `synthetic` à `te_s`.
fn cut_at(synthetic: &RegionBuild, te_s: f64) -> (State, Vec<StateVector>) {
    let mut probe = region_with(synthetic, true);
    probe.advance_to(te_s).unwrap();
    probe.hard_sync(te_s, false).unwrap();
    let tms = (14..synthetic.bodies.len())
        .map(|l| probe.state(l, te_s).unwrap())
        .collect();
    (probe.massive().state(), tms)
}

#[test]
fn t16_b_the_real_scene_table_is_exact_and_the_event_path_agrees() {
    let fx = Fixture::load();
    let build = region_build(&fx, t0());
    let synthetic = synthetic_build(&build);
    let cut = cut_massive(&build);
    for (name, ev, expected_days) in dt_max_cases() {
        let (s, primary) = apply_to_state(&cut, ev);
        let dt = test_mass_dt_max_s(&s.bodies, primary);
        eprintln!("T16 (b) {name} : dt_max = {} j", dt / DAY_S);
        assert_eq!(dt, expected_days * DAY_S, "{name}");
        // Le chemin d'événement applique la même règle.
        if let Some(ev) = ev {
            let mut r = region_with(&synthetic, true);
            r.advance_to(t_e()).unwrap();
            r.apply_massive(t_e(), &[edit_of(ev, &build)]).unwrap();
            assert_eq!(r.dt_max_s(), dt, "{name} : dt_max de l'événement");
        }
    }
}

/// Un scénario du balayage en phase (§ 10.1 (c)) : `t_e` = T0 + 137,3 j + `k` `step_days`, `k` = 0 à 7.
struct Sweep {
    name: &'static str,
    event: Option<Event>,
    step_days: f64,
    /// `dt_max` de la référence, en jours : `<= min(1, dt_règle / 4)`.
    reference_days: f64,
    /// Pire écart mesuré le 2026-11-10 (§ 6.3), m : seulement affiché.
    measured_m: f64,
}

/// Pire écart des 40 masses-tests, règle contre référence, à + 20 ans, sur les phases `phases`, m.
fn sweep_worst_m(sc: &Sweep, phases: &[usize]) -> f64 {
    let fx = Fixture::load();
    let build = region_build(&fx, t0());
    let synthetic = synthetic_build(&build);
    let mut worst = 0.0_f64;
    for &k in phases {
        let te_s = t0() + (T_E_DAYS + k as f64 * sc.step_days) * DAY_S;
        let (cut, tms) = cut_at(&synthetic, te_s);
        let (s, primary) = apply_to_state(&cut, sc.event);
        let dt = test_mass_dt_max_s(&s.bodies, primary);
        let reference = sc.reference_days * DAY_S;
        assert!(
            reference <= DAY_S.min(dt / 4.0),
            "{} k={k} : référence",
            sc.name
        );
        let end = te_s + 20.0 * JULIAN_YEAR_S;
        let mut rule = fresh_from(&synthetic, te_s, &s, &tms, primary, dt);
        let mut refer = fresh_from(&synthetic, te_s, &s, &tms, primary, reference);
        rule.advance_to(end).unwrap();
        refer.advance_to(end).unwrap();
        let first_tm = s.bodies.len();
        let gap = (first_tm..first_tm + tms.len())
            .map(|l| {
                norm(sub(
                    rule.state(l, end).unwrap().position_m,
                    refer.state(l, end).unwrap().position_m,
                ))
            })
            .fold(0.0, f64::max);
        eprintln!(
            "T16 (c) {} k={k} : dt_max = {} j, écart {gap:.3e} m",
            sc.name,
            dt / DAY_S
        );
        assert!(
            gap <= TOL_53_M,
            "{} k={k} : TOL-53 : {gap} m > {TOL_53_M} m",
            sc.name
        );
        worst = worst.max(gap);
    }
    eprintln!(
        "T16 (c) {} : pire écart {worst:.3e} m (mesure du § 6.3 : {:.3e} m ; TOL-53 : {TOL_53_M} m)",
        sc.name, sc.measured_m
    );
    worst
}

const ALL_PHASES: [usize; 8] = [0, 1, 2, 3, 4, 5, 6, 7];

const SWEEP_SUN_1_5: Sweep = Sweep {
    name: "Soleil x 1,5",
    event: Some(Event::Gm(0, 1.5)),
    step_days: 11.0,
    reference_days: 1.0,
    measured_m: 0.42,
};
const SWEEP_SUN_1_75: Sweep = Sweep {
    name: "Soleil x 1,75",
    event: Some(Event::Gm(0, 1.75)),
    step_days: 11.0,
    reference_days: 1.0,
    measured_m: 0.41,
};
const SWEEP_SUN_2: Sweep = Sweep {
    name: "Soleil x 2",
    event: Some(Event::Gm(0, 2.0)),
    step_days: 11.0,
    reference_days: 1.0,
    measured_m: 0.35,
};
const SWEEP_WITNESS: Sweep = Sweep {
    name: "témoin",
    event: None,
    step_days: 3.415,
    reference_days: 1.0,
    measured_m: 0.55,
};
const SWEEP_MOON_81: Sweep = Sweep {
    name: "Lune x 81",
    event: Some(Event::Gm(4, 81.0)),
    step_days: 3.415,
    reference_days: 1.0,
    measured_m: 0.96,
};
const SWEEP_MOON_300: Sweep = Sweep {
    name: "Lune x 300",
    event: Some(Event::Gm(4, 300.0)),
    step_days: 3.415,
    reference_days: 0.125,
    measured_m: 1.5,
};

#[test]
fn t16_c_sweep_sun_1_5() {
    sweep_worst_m(&SWEEP_SUN_1_5, &ALL_PHASES);
}
#[test]
fn t16_c_sweep_sun_1_75() {
    sweep_worst_m(&SWEEP_SUN_1_75, &ALL_PHASES);
}
#[test]
fn t16_c_sweep_sun_2() {
    sweep_worst_m(&SWEEP_SUN_2, &ALL_PHASES);
}
#[test]
fn t16_c_sweep_witness() {
    sweep_worst_m(&SWEEP_WITNESS, &ALL_PHASES);
}
#[test]
fn t16_c_sweep_moon_81() {
    sweep_worst_m(&SWEEP_MOON_81, &ALL_PHASES);
}
/// Sous-ensemble actif : `k` = 0 (règle 1 j) et `k` = 2 (règle 1/2 j), les deux valeurs de la règle sur ce balayage.
#[test]
fn t16_c_sweep_moon_300_representative_phases() {
    sweep_worst_m(&SWEEP_MOON_300, &[0, 2]);
}

#[test]
#[ignore = "8 phases, référence à 1/8 j, 20 ans : ~110 s ; les phases 0 et 2 sont dans la suite ordinaire"]
fn t16_c_sweep_moon_300_all_phases() {
    sweep_worst_m(&SWEEP_MOON_300, &ALL_PHASES);
}
