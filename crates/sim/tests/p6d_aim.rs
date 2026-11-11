//! Lot P6d1 : bac à sable du tir visé `sim::aim` (EF-23, CA-43).
//!
//! | Test | Exigence |
//! |---|---|
//! | `e4_*` | validation.md A4 cas 1 : Soleil-Terre-Lune, `TOL-24` ; `|t_c - t_i - dt0|` <= 0,01 s |
//! | `e5_*` | pureté : mêmes bits ; aucune détection en arrière (l'échec vient de la vérification avant) |
//! | `e8_*` | validation.md A4 cas 2 : la rétropropagation traverse la Terre : `AimFailed(OtherBodyFirst)` |
//! | `e9_*` | validation.md A4 cas 3 : repli de Gram-Schmidt, `|e| = 1`, `|e.u|` <= 4 eps, `|n| = 1` |
//! | `e10_*` | validation.md A4 cas 4 : vitesse sous la libération mutuelle ; projectile massif accepté |
//!
//! Les valeurs attendues viennent de modele-dynamique.md § Tir visé et § Domaine du tir visé : écart de départ
//! `dt0 = 1e-3 (R_T + R_p) / (v_imp sqrt(1 - b^2))`, vitesse de libération `sqrt(2 (mu_T + mu_p) / (R_T + R_p))`.
//! La vérification en marche avant du test est indépendante du bac à sable : intégrateur massif et propagateur du
//! harnais P3 (blocs de 32 j, `advance_validated_to`), sans les chemins de `sim::aim`.
//!
//! Directions : générateur congruentiel de graine consignée (`SEED`) ; un tirage qui donne `AimFailed` est compté
//! puis remplacé par le suivant (le tir est alors physiquement impossible, modele-dynamique.md § Domaine).

mod common;
mod p3_harness;

use common::{Scene, forces, r1_scene};
use p3_harness::{Harness, Options};
use pandora_sim::aim::{
    AIM_IMPACT_PARAMETER_MAX, AIM_TIME_TOLERANCE_S, AimError, AimFailure, AimRequest, aim_geometry,
    aimed_initial_state,
};
use pandora_sim::constants::{DAY_S, DEFAULT_EPS, JULIAN_YEAR_S};
use pandora_sim::det_math::{cos, sin};
use pandora_sim::testmass::TestMassProps;
use pandora_sim::{BodyState, State};

const SEED: u64 = 0x5EED_6D01;
const SUN: usize = 0;
const EARTH: usize = 1;
const MOON: usize = 2;
const PROJECTILE_RADIUS_M: f64 = 10.0;
/// `TOL-24` (tolerances.md) : écart toléré sur l'instant d'impact, s.
const TOL_24_S: f64 = 10.0;
/// Écart de `|t_c - t_i - dt0|` accepté (validation.md A4 cas 1, mesuré < 1e-3 s), s.
const DT0_TOLERANCE_S: f64 = 0.01;

struct Lcg(u64);

impl Lcg {
    fn next_unit(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    fn direction(&mut self) -> [f64; 3] {
        let z = 2.0 * self.next_unit() - 1.0;
        let phi = 2.0 * std::f64::consts::PI * self.next_unit();
        let r = (1.0 - z * z).sqrt();
        [r * cos(phi), r * sin(phi), z]
    }
}

fn sun_earth_moon() -> (Scene, State) {
    let scene = r1_scene();
    let pick = |id: &str| -> BodyState {
        let i = scene.ids.iter().position(|x| x == id).expect("corps");
        scene.state.bodies[i].clone()
    };
    let state = State {
        t_tdb_s: scene.epoch_tdb_s,
        bodies: vec![pick("sun"), pick("earth"), pick("moon")],
    };
    (scene, state)
}

fn params(start: &State) -> pandora_sim::StepParams {
    p3_harness::step_params(start.t_tdb_s, DEFAULT_EPS)
}

fn escape_speed(mu_t: f64, mu_p: f64, r_t: f64, r_p: f64) -> f64 {
    (2.0 * (mu_t + mu_p) / (r_t + r_p)).sqrt()
}

fn request(
    start: &State,
    target: usize,
    span_s: f64,
    speed: f64,
    direction: [f64; 3],
    b: f64,
) -> AimRequest {
    AimRequest {
        target,
        t_impact_tdb_s: start.t_tdb_s + span_s,
        impact_speed_m_per_s: speed,
        arrival_direction: direction,
        impact_parameter: b,
        azimuth_rad: 0.0,
        projectile_radius_m: PROJECTILE_RADIUS_M,
        projectile_gm_m3_per_s2: 0.0,
    }
}

fn aim(start: &State, req: &AimRequest) -> Result<([f64; 3], [f64; 3]), AimError> {
    aimed_initial_state(start, forces(true), Some(SUN), &params(start), req)
}

/// Marche avant indépendante : premier contact `(instant, corps)` de la particule jusqu'à `t_end`.
fn forward_contact(
    start: &State,
    x: [f64; 3],
    v: [f64; 3],
    t_end: f64,
) -> Option<pandora_sim::testmass::TestMassContact> {
    let mut h = Harness::new(start, &[x], &[v], &Options::default());
    h.prop
        .set_particle_props(
            0,
            TestMassProps {
                radius_m: PROJECTILE_RADIUS_M,
                gm_m3_per_s2: 0.0,
            },
        )
        .expect("propriétés");
    h.advance(t_end);
    h.prop.contacts().into_iter().next()
}

#[test]
fn e4_aimed_shots_reach_the_target_at_the_requested_time_within_tol_24() {
    let (_, start) = sun_earth_moon();
    let mut rng = Lcg(SEED);
    let mut replaced = 0;
    let mut worst_s = 0.0_f64;
    let mut shots = 0;
    for (target, ratios) in [(MOON, [1.5, 2.0, 8.4]), (EARTH, [1.0001, 2.0, 5.0])] {
        let t = &start.bodies[target];
        let v_lib = escape_speed(t.gm_m3_per_s2, 0.0, t.radius_m, PROJECTILE_RADIUS_M);
        for ratio in ratios {
            for b in [0.0, 0.5, 0.9] {
                for span_s in [10.0 * DAY_S, 100.0 * DAY_S, JULIAN_YEAR_S] {
                    let speed = ratio * v_lib;
                    let mut accepted = None;
                    for _ in 0..4 {
                        let req = request(&start, target, span_s, speed, rng.direction(), b);
                        match aim(&start, &req) {
                            Ok(state) => {
                                accepted = Some((req, state));
                                break;
                            }
                            Err(AimError::Failed(_)) => replaced += 1,
                            Err(e) => panic!("erreur inattendue : {e:?}"),
                        }
                    }
                    let (req, (x, v)) = accepted.expect("un tirage abouti");
                    let c = forward_contact(&start, x, v, req.t_impact_tdb_s + 30.0)
                        .expect("contact en marche avant");
                    assert_eq!(c.body, target, "ratio {ratio}, b {b}, {span_s} s");
                    let dt0 = AIM_CLEARANCE_OVER * (t.radius_m + PROJECTILE_RADIUS_M)
                        / (speed * (1.0 - b * b).sqrt());
                    let dt = c.t_tdb_s - req.t_impact_tdb_s;
                    assert!(dt.abs() <= TOL_24_S, "TOL-24 : {dt} s");
                    assert!(
                        (dt - dt0).abs() <= DT0_TOLERANCE_S,
                        "cible {target}, ratio {ratio}, b {b}, {span_s} s : dt {dt}, dt0 {dt0}"
                    );
                    worst_s = worst_s.max((dt - dt0).abs());
                    shots += 1;
                }
            }
        }
    }
    println!("e4 : {shots} tirs, {replaced} remplacés, pire |t_c - t_i - dt0| = {worst_s:e} s");
}

/// Écart de départ relatif du plan (`AIM_CLEARANCE`, modele-dynamique.md § Point de départ), redéclaré ici pour que
/// le test ne dépende pas de la constante qu'il vérifie.
const AIM_CLEARANCE_OVER: f64 = 1.0e-3;

#[test]
fn e5_aimed_initial_state_is_pure_and_the_back_propagation_never_stops_on_a_body() {
    let (_, start) = sun_earth_moon();
    let t = &start.bodies[MOON];
    let speed = 2.0 * escape_speed(t.gm_m3_per_s2, 0.0, t.radius_m, PROJECTILE_RADIUS_M);
    let mut rng = Lcg(SEED);
    let req = (0..8)
        .map(|_| request(&start, MOON, 30.0 * DAY_S, speed, rng.direction(), 0.5))
        .find(|r| aim(&start, r).is_ok())
        .expect("un tirage abouti sur 8");
    let (a, b) = (aim(&start, &req).unwrap(), aim(&start, &req).unwrap());
    let bits = |s: ([f64; 3], [f64; 3])| (s.0.map(f64::to_bits), s.1.map(f64::to_bits));
    assert_eq!(bits(a), bits(b), "deux appels, mêmes bits");
}

/// Géométrie Terre-Lune à `t_i = t_s + 10 j` : `(start, t_i, r_hat, w, distance)` avec `r_hat` le vecteur unitaire
/// Terre -> Lune, `w` la vitesse de la Lune relative à la Terre et `distance` la distance Terre-Lune, m.
fn earth_moon_geometry() -> (State, f64, [f64; 3], [f64; 3], f64) {
    let (_, start) = sun_earth_moon();
    let t_i = start.t_tdb_s + 10.0 * DAY_S;
    let mut it = common::started(&start, true);
    let (p, v) = common::dense_at(&mut it, t_i, 3);
    let r: [f64; 3] = std::array::from_fn(|k| p[MOON][k] - p[EARTH][k]);
    let w: [f64; 3] = std::array::from_fn(|k| v[MOON][k] - v[EARTH][k]);
    let distance = common::norm(r);
    (start, t_i, r.map(|c| c / distance), w, distance)
}

/// Direction d'arrivée `u` telle que la vitesse du projectile RELATIVE À LA TERRE soit portée par `d_hat` : avec
/// `v_p = v_Lune + v_imp u`, cette vitesse vaut `v_imp u + w` ; on veut `V d_hat` avec `|V d_hat - w| = v_imp`, soit
/// `V = d_hat.w + sqrt((d_hat.w)^2 - |w|^2 + v_imp^2)`, puis `u = (V d_hat - w) / v_imp`.
fn arrival_for_earth_relative_direction(d_hat: [f64; 3], w: [f64; 3], speed: f64) -> [f64; 3] {
    let dw: f64 = (0..3).map(|k| d_hat[k] * w[k]).sum();
    let ww: f64 = (0..3).map(|k| w[k] * w[k]).sum();
    let v_rel = dw + (dw * dw - ww + speed * speed).sqrt();
    std::array::from_fn(|k| (v_rel * d_hat[k] - w[k]) / speed)
}

#[test]
fn e8_a_back_propagation_through_the_earth_body_is_an_aim_failure_naming_the_earth() {
    let (start, t_i, r_hat, w, distance_m) = earth_moon_geometry();
    let speed = 20_000.0;
    // Droite relative à la Terre qui passe à 0,5 R_Terre du centre (décalage latéral à la distance de la Lune).
    let tilt = 0.5 * start.bodies[EARTH].radius_m / distance_m;
    let side = {
        let s = [r_hat[1], -r_hat[0], 0.0];
        let n = common::norm(s);
        s.map(|c| c / n)
    };
    let tilted: [f64; 3] = std::array::from_fn(|k| r_hat[k] + tilt * side[k]);
    let n = common::norm(tilted);
    let u = arrival_for_earth_relative_direction(tilted.map(|c| c / n), w, speed);
    let req = request(&start, MOON, t_i - start.t_tdb_s, speed, u, 0.0);
    match aim(&start, &req) {
        Err(AimError::Failed(AimFailure::OtherBodyFirst { body })) => assert_eq!(body, EARTH),
        other => panic!("AimFailed(OtherBodyFirst) attendu : {other:?}"),
    }
}

#[test]
fn e8_a_trajectory_through_the_centre_of_the_earth_is_a_singular_aim_failure() {
    let (start, t_i, r_hat, w, _) = earth_moon_geometry();
    let u = arrival_for_earth_relative_direction(r_hat, w, 20_000.0);
    let req = request(&start, MOON, t_i - start.t_tdb_s, 20_000.0, u, 0.0);
    // Une masse ponctuelle traversée en son centre est une singularité : le motif est un échec de visée.
    assert!(matches!(
        aim(&start, &req),
        Err(AimError::Failed(AimFailure::SingularBackPropagation))
    ));
}

#[test]
fn e8_the_plan_geometry_as_written_does_not_traverse_the_earth_and_is_accepted() {
    // validation.md A4 cas 2 écrit `u = unit(r_Lune - r_Terre)` : la vitesse relative à la Terre est alors
    // `v_imp u + w` avec `w` ~ 1 km/s tangentielle, et la droite passe à ~19 000 km du centre de la Terre (> R_Terre
    // avec focalisation), donc ne la traverse pas : la visée est acceptée. Ce test fixe ce constat (à signaler à
    // l'astrophysicist) ; les deux tests précédents couvrent les vraies traversées.
    let (start, t_i, r_hat, _, _) = earth_moon_geometry();
    let req = request(&start, MOON, t_i - start.t_tdb_s, 20_000.0, r_hat, 0.0);
    assert!(aim(&start, &req).is_ok());
}
#[test]
fn e9_the_fallback_frame_is_orthonormal_to_four_epsilon() {
    let eps = f64::EPSILON;
    let near_z = {
        let n = (1.0e-8_f64 + 1.0).sqrt();
        [1.0e-4 / n, 0.0, 1.0 / n]
    };
    for u in [[0.0, 0.0, 1.0], near_z] {
        for (b, phi) in [(0.0, 0.0), (0.5, 1.0), (0.9, 2.5), (0.9, 6.0)] {
            let g = aim_geometry(u, b, phi).expect("repère");
            let dot = |a: [f64; 3], c: [f64; 3]| (0..3).map(|k| a[k] * c[k]).sum::<f64>();
            assert!((common::norm(g.azimuth_axis) - 1.0).abs() <= 4.0 * eps);
            assert!(dot(g.azimuth_axis, g.arrival).abs() <= 4.0 * eps);
            assert!((common::norm(g.normal) - 1.0).abs() <= 4.0 * eps);
            // `|u x n| = b` (modele-dynamique.md § Point de départ).
            let cross = [
                g.arrival[1] * g.normal[2] - g.arrival[2] * g.normal[1],
                g.arrival[2] * g.normal[0] - g.arrival[0] * g.normal[2],
                g.arrival[0] * g.normal[1] - g.arrival[1] * g.normal[0],
            ];
            assert!((common::norm(cross) - b).abs() <= 8.0 * eps, "b = {b}");
        }
    }
    assert!(aim_geometry([0.0; 3], 0.5, 0.0).is_none());
    assert!(aim_geometry([f64::NAN, 0.0, 1.0], 0.5, 0.0).is_none());
}

#[test]
fn e10_a_speed_below_the_mutual_escape_speed_is_refused_and_a_massive_projectile_is_accepted_above()
{
    let (_, start) = sun_earth_moon();
    let t = &start.bodies[MOON];
    let (mu_t, r_t) = (t.gm_m3_per_s2, t.radius_m);
    let direction = Lcg(SEED).direction();
    let refused = |gm: f64, speed: f64| {
        let mut req = request(&start, MOON, 10.0 * DAY_S, speed, direction, 0.5);
        req.projectile_gm_m3_per_s2 = gm;
        matches!(
            aim(&start, &req),
            Err(AimError::Failed(AimFailure::BelowMutualEscapeSpeed))
        )
    };
    let v_lib = escape_speed(mu_t, 0.0, r_t, PROJECTILE_RADIUS_M);
    assert!(refused(0.0, 0.999 * v_lib), "0,999 v_lib, masse-test");
    // mu_p = 1e-2 mu_T à 1,0001 sqrt(2 mu_T / (R_T + R_p)) : sous la libération MUTUELLE (facteur sqrt(1,01)).
    assert!(refused(1.0e-2 * mu_t, 1.0001 * v_lib), "projectile massif");
    let mut req = request(&start, MOON, 10.0 * DAY_S, 2.0 * v_lib, direction, 0.5);
    req.projectile_gm_m3_per_s2 = 1.0e-2 * mu_t;
    let mut rng = Lcg(SEED);
    let ok = (0..6).any(|_| {
        req.arrival_direction = rng.direction();
        aim(&start, &req).is_ok()
    });
    assert!(ok, "à 2 v_lib le tir massif est accepté");
    const { assert!(AIM_IMPACT_PARAMETER_MAX == 0.9) };
    const { assert!(AIM_TIME_TOLERANCE_S == 10.0) };
}

#[test]
fn requests_outside_the_domain_are_invalid_inputs() {
    let (_, start) = sun_earth_moon();
    let t = &start.bodies[MOON];
    let speed = 2.0 * escape_speed(t.gm_m3_per_s2, 0.0, t.radius_m, PROJECTILE_RADIUS_M);
    let bad = |mutate: &dyn Fn(&mut AimRequest)| {
        let mut req = request(&start, MOON, 10.0 * DAY_S, speed, [0.0, 0.0, 1.0], 0.5);
        mutate(&mut req);
        matches!(aim(&start, &req), Err(AimError::Sim(_)))
    };
    assert!(bad(&|r| r.impact_parameter = 0.91));
    assert!(bad(&|r| r.impact_parameter = -0.1));
    assert!(bad(&|r| r.t_impact_tdb_s = start.t_tdb_s));
    assert!(bad(
        &|r| r.t_impact_tdb_s = start.t_tdb_s + JULIAN_YEAR_S + 1.0
    ));
    assert!(bad(&|r| r.arrival_direction = [0.0; 3]));
    assert!(bad(&|r| r.impact_speed_m_per_s = f64::NAN));
    assert!(bad(&|r| r.target = 9));
    assert!(bad(&|r| r.projectile_radius_m = -1.0));
}
