//! Lot 1b-2 d'E2.1 dans le monde du produit : CA-173 (aller-retour des éléments, TOL-83), CA-176 (température
//! d'équilibre, TOL-82), CA-177 (stabilité, jeu de cas A à E de CRA § 6, TOL-87 ; chaque cas instable reste validable).

mod e21_common;
mod p8b_common;

use e21_common::*;
use p8b_common::Env;
use pandora_content::creator::{
    Centre, CentreRef, Criterion, Evaluation, OrbitElements, ReferencePlane,
    default_reference_plane, equilibrium_temperature_of, orbit_from_state, reference_basis,
};
use pandora_model::{ObjectId, keys};
use pandora_sim::constants::{EARTH_RADIUS_M, GM_SUN_M3_PER_S2};
use pandora_sim::det_math::{atan2, cbrt, cos, sin};
use pandora_world::World;
use serde_json::{Value, json};

const TOL_82_TABLE: f64 = 1.0e-6;
const ARCSEC_J2000: f64 = 84_381.448;

// ------------------------------------------------------------------------------------------------ CA-173

/// Forme d'orbite : `(a en m, e, i en rad, Ω, ω, M)`.
type Shape = (f64, f64, f64, f64, f64, f64);

fn shapes(a_m: f64) -> [Shape; 4] {
    [
        (a_m, 0.0, 0.0, 0.3, 0.7, 1.1),
        (a_m, 0.6, 0.4, 1.3, 2.7, 0.9),
        (a_m, 0.1, 1.2, 4.0, 0.5, 5.5),
        (a_m, 0.95, 0.2, 2.0, 1.0, 3.0),
    ]
}

fn ulp(x: f64) -> f64 {
    f64::from_bits(x.abs().to_bits() + 1) - x.abs()
}

fn norm(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

/// Écart de deux angles, ramené dans [0 ; π].
fn angle(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(std::f64::consts::TAU);
    d.min(std::f64::consts::TAU - d)
}

/// Pire erreur de TOL-83, en unités de `η` (CRA § 4).
fn tol_83(entered: &OrbitElements, read: &OrbitElements, centre: &Centre, mu: f64) -> f64 {
    let (a, e, i) = (
        entered.semi_major_axis_m,
        entered.eccentricity,
        entered.inclination_rad,
    );
    let q = a * (1.0 - e);
    let v_apo = (mu / a * (1.0 - e) / (1.0 + e)).sqrt();
    let eta = 4.0 * f64::EPSILON
        + ulp(norm(centre.position_m).max(q)) / q
        + ulp(norm(centre.velocity_m_per_s).max(v_apo)) / v_apo;
    let (o, w, m) = (
        entered.ascending_node_rad,
        entered.arg_periapsis_rad,
        entered.mean_anomaly_rad,
    );
    let (ro, rw, rm) = (
        read.ascending_node_rad,
        read.arg_periapsis_rad,
        read.mean_anomaly_rad,
    );
    let mut errors = vec![
        (1.0 - e) * (read.semi_major_axis_m - a).abs() / a,
        (read.eccentricity - e).abs(),
        (read.inclination_rad - i).abs(),
    ];
    if i == 0.0 && e == 0.0 {
        errors.push(angle(ro + rw + rm, o + w + m));
    } else if e <= 0.1 {
        errors.push(sin(i) * angle(ro, o));
        errors.push(sin(i) * (1.0 - e) * angle(rw + rm, w + m));
    } else {
        errors.push(sin(i) * angle(ro, o));
        errors.push(e * angle(rw, w));
        errors.push(e * (1.0 - e) * angle(rm, m));
    }
    errors.into_iter().fold(0.0, f64::max) / eta
}

fn centre_of_body(w: &World, id: ObjectId) -> Centre {
    let s = state(w, id);
    Centre {
        position_m: s.position_m,
        velocity_m_per_s: s.velocity_m_per_s,
        gm_m3_per_s2: value(w, id, keys::GM),
    }
}

#[test]
fn ca_173_entered_elements_are_read_back_from_the_posed_state_tol_83() {
    let env = Env::load();
    let mut w = env.world(2);
    let (sun, earth) = (id_of(&w, "Sun"), id_of(&w, "Earth"));
    let at = |w: &mut World, name: &str, x: f64, v: f64| {
        create(
            w,
            star(name, 1.0, barycentric([x, 0.0, 0.0], [0.0, v, 0.0])),
        )
    };
    let near_a = at(&mut w, "A", 3000.0 * AU, 500.0);
    let near_b = at(&mut w, "B", 3040.0 * AU, 2000.0);
    let far_a = at(&mut w, "F", 9.9e14, 100.0);
    let far_b = at(&mut w, "H", 9.899e14, 3000.0);
    let centres: [(&str, CentreRef, f64); 6] = [
        ("Soleil", CentreRef::Body(sun.0), AU),
        ("Terre", CentreRef::Body(earth.0), 1.0e8),
        ("paire", CentreRef::Pair(near_a.0, near_b.0), 200.0 * AU),
        ("étoile proche", CentreRef::Body(near_a.0), 0.05 * AU),
        ("étoile à 1e15 m", CentreRef::Body(far_a.0), 0.05 * AU),
        ("paire à 1e15 m", CentreRef::Pair(far_a.0, far_b.0), 2.0e12),
    ];
    let mut worst = 0.0_f64;
    let mut n = 0;
    for (label, centre_ref, a_m) in centres {
        let plane = with_ctx(&w, |ctx| default_reference_plane(ctx, centre_ref));
        let expected_plane = if label == "Terre" {
            ReferencePlane::CenterEquator
        } else {
            ReferencePlane::EclipticJ2000
        };
        assert_eq!(plane, expected_plane, "{label}");
        for (a, e, i, o, argp, m) in shapes(a_m) {
            let entered = OrbitElements {
                semi_major_axis_m: a,
                eccentricity: e,
                inclination_rad: i,
                ascending_node_rad: o,
                arg_periapsis_rad: argp,
                mean_anomaly_rad: m,
            };
            n += 1;
            let name = format!("C{n}");
            let trajectory = json!({ "frame": "orbital", "center": centre_ref, "plane": plane,
                "elements": entered });
            let payload = planet(&name, MEARTH_KG, 0.0, 0.0, trajectory);
            // Plan et état du centre à `t_e`, ceux de la saisie.
            let preview = evaluate(&w, &payload).expect("aperçu");
            let id = create(&mut w, payload);
            assert_eq!(
                bits(&state(&w, id)),
                bits(&preview.body.state),
                "{label} : aperçu"
            );
            let (centre, pole) = match centre_ref {
                CentreRef::Body(c) => {
                    let pole = (label == "Terre").then(|| {
                        with_ctx(&w, |ctx| {
                            ctx.states.pole_radec_rad(ObjectId(c)).expect("pôle")
                        })
                    });
                    (centre_of_body(&w, ObjectId(c)), pole)
                }
                CentreRef::Pair(x, y) => (
                    Centre::pair(
                        &centre_of_body(&w, ObjectId(x)),
                        &centre_of_body(&w, ObjectId(y)),
                    ),
                    None,
                ),
            };
            let basis = reference_basis(plane, pole).1;
            let gm = value(&w, id, keys::GM);
            let read = orbit_from_state(&centre, gm, &basis, &state(&w, id), w.time_tdb_s())
                .expect("relecture");
            let ratio = tol_83(&entered, &read, &centre, centre.gm_m3_per_s2 + gm);
            worst = worst.max(ratio);
            assert!(ratio <= 20.0, "{label} e = {e} i = {i} : {ratio} η");
        }
        println!("CA-173 {label} : {n} cas cumulés, pire {worst:.2} η (TOL-83 : 20 η)");
    }
}

// ------------------------------------------------------------------------------------------------ CA-176

/// Planète d'albédo `albedo` à `au` de `centre` selon `axis`, au repos par rapport à lui (deux sondes au même point
/// fusionneraient).
fn probe(
    w: &mut World,
    name: &str,
    centre: ObjectId,
    au: f64,
    axis: [f64; 3],
    albedo: f64,
) -> ObjectId {
    let position = axis.map(|x| x * au * AU);
    let payload = planet(
        name,
        MEARTH_KG,
        0.0,
        0.0,
        relative(centre, position, [0.0; 3]),
    );
    create(w, with(payload, json!({ "bond_albedo": albedo })))
}

fn t_eq(w: &World, id: ObjectId) -> Option<f64> {
    with_ctx(w, |ctx| equilibrium_temperature_of(id, ctx))
}

fn check_t(label: &str, got: Option<f64>, want: f64, worst: &mut f64) {
    let got = got.expect("température");
    let error = rel(got, want);
    *worst = worst.max(error);
    println!(
        "CA-176 {label} : {got:.4} K, attendu {want} K, écart {error:e} (TOL-82 {TOL_82_TABLE:e})"
    );
    assert!(error <= TOL_82_TABLE, "{label}");
}

#[test]
fn ca_176_equilibrium_temperature_in_the_world_tol_82() {
    let env = Env::load();
    let mut worst = 0.0_f64;
    let mut w = env.world(2);
    let sun = id_of(&w, "Sun");
    for (name, au, axis, albedo, want) in [
        ("a", 1.0, [0.0, 1.0, 0.0], 0.306, 254.0386),
        ("b", 1.0, [0.0, -1.0, 0.0], 0.294, 255.1297),
        ("c", 0.05, [0.0, 0.0, 1.0], 0.25, 1158.351),
    ] {
        let id = probe(&mut w, name, sun, au, axis, albedo);
        check_t(
            &format!("Soleil, {au} au, A = {albedo}"),
            t_eq(&w, id),
            want,
            &mut worst,
        );
    }
    // Étoile créée à 6 000 au : le Soleil y apporte 3e-8 du flux.
    let host_x = 6000.0 * AU;
    let host = |w: &mut World| {
        create(
            w,
            star("Hôte", 1.0, barycentric([host_x, 0.0, 0.0], [0.0; 3])),
        )
    };
    for (label, second, at_au, want) in [
        ("1 M☉ seule", None, 0.0, 257.9736),
        ("1 M☉ et 0,3 M☉ à 0,5 au", Some(0.3), 0.5, 260.3514),
        ("1 M☉ et 5 M☉ à 50 au", Some(5.0), 50.0, 275.3795),
    ] {
        for second_first in [false, true] {
            if second.is_none() && second_first {
                continue;
            }
            let mut w = env.world(2);
            // La planète est à 1 au de l'hôte sur y ; la seconde étoile à `at_au` d'elle sur z.
            let other = |w: &mut World| {
                if let Some(m) = second {
                    let position = [host_x, AU, at_au * AU];
                    create(w, star("Autre", m, barycentric(position, [0.0; 3])));
                }
            };
            if second_first {
                other(&mut w);
            }
            let h = host(&mut w);
            let id = probe(&mut w, "p", h, 1.0, [0.0, 1.0, 0.0], 0.25);
            if !second_first {
                other(&mut w);
            }
            let order = if second_first {
                "ordre inversé"
            } else {
                "ordre direct"
            };
            check_t(&format!("{label}, {order}"), t_eq(&w, id), want, &mut worst);
        }
    }
    let mut w = env.world(2);
    let sun = id_of(&w, "Sun");
    let white = probe(&mut w, "blanche", sun, 1.0, [0.0, 1.0, 0.0], 1.0);
    assert_eq!(t_eq(&w, white), Some(0.0));
    let now = w.time_tdb_s();
    apply_at(&mut w, now, "remove-body", json!({ "object": sun.0 }));
    assert_eq!(t_eq(&w, white), None);
    println!("CA-176 : albédo 1 -> 0 K ; sans étoile -> « — » ; pire écart {worst:e}");
}

// ------------------------------------------------------------------------------------------------ CA-177

const HOST_AU: f64 = 6000.0;

/// Le Soleil et une étoile créée de 1 M☉ à 6 000 au, sur une orbite circulaire : le « 1 M☉ seul » de CRA § 6.
fn with_host(env: &Env) -> (World, ObjectId) {
    let mut w = env.world(2);
    let sun = id_of(&w, "Sun");
    let trajectory = orbital(sun, "ecliptic_j2000", elements(HOST_AU * AU, 0.0, 0.0, 0.0));
    let host = create(&mut w, star("Hôte", 1.0, trajectory));
    (w, host)
}

/// Orbite d'inclinaison `i_deg` sur le plan de l'écliptique, plan commun à tous les cas.
fn around(center: ObjectId, a_m: f64, e: f64, i_deg: f64, m_deg: f64) -> Value {
    orbital(center, "ecliptic_j2000", elements(a_m, e, i_deg, m_deg))
}

fn earths(name: &str, m: f64, trajectory: Value) -> Value {
    planet(name, m * MEARTH_KG, 0.0, 0.0, trajectory)
}

fn jupiter(name: &str, trajectory: Value) -> Value {
    planet(name, 317.83 * MEARTH_KG, 0.04, 0.92, trajectory)
}

fn warned(e: &Evaluation) -> Vec<Criterion> {
    e.stability.warnings.iter().map(|w| w.criterion).collect()
}

/// Évalue, compare au tableau, puis valide : le cas instable reste validable.
fn check_case(w: &mut World, case: &str, payload: Value, expected: Option<Criterion>) {
    let evaluation = evaluate(w, &payload).expect("évaluation");
    let got = warned(&evaluation);
    println!(
        "CA-177 {case} : critères {got:?}, attendu {expected:?} (TOL-87 b : classement exact) ; validé"
    );
    match expected {
        None => assert!(got.is_empty(), "{case} : {:?}", evaluation.stability),
        Some(c) => assert!(got.contains(&c), "{case} : {:?}", evaluation.stability),
    }
    create(w, payload);
}

#[test]
fn ca_177_pairs_of_planets_of_the_a_series() {
    let env = Env::load();
    type P = (f64, f64, f64, bool);
    // (M⊕ ou Jupiter, a en au, e, Jupiter) des deux planètes ; la seconde est à l'opposé.
    let cases: [(&str, P, P, Option<Criterion>); 8] = [
        (
            "A1",
            (0.815, 0.7233, 0.0, false),
            (1.0, 1.0, 0.0, false),
            None,
        ),
        ("A6", (1.0, 1.0, 0.0, false), (1.0, 1.1, 0.0, false), None),
        ("A2", (0.0, 5.2, 0.05, true), (0.0, 9.6, 0.05, true), None),
        (
            "A3",
            (0.0, 5.2, 0.0, true),
            (0.0, 5.8, 0.0, true),
            Some(Criterion::S3),
        ),
        ("A7", (1.0, 2.5, 0.0, false), (0.0, 5.2, 0.05, true), None),
        ("A8", (0.1, 1.5, 0.09, false), (0.0, 5.2, 0.05, true), None),
        (
            "A4",
            (10.0, 1.0, 0.0, false),
            (10.0, 1.05, 0.0, false),
            Some(Criterion::S3),
        ),
        (
            "A5",
            (0.0, 1.0, 0.0, true),
            (0.0, 1.3, 0.4, true),
            Some(Criterion::S3),
        ),
    ];
    for (case, first, second, expected) in cases {
        let (mut w, host) = with_host(&env);
        let body = |name: &str, p: P, m_deg: f64| {
            let trajectory = around(host, p.1 * AU, p.2, 0.0, m_deg);
            if p.3 {
                jupiter(name, trajectory)
            } else {
                earths(name, p.0, trajectory)
            }
        };
        create(&mut w, body("un", first, 0.0));
        check_case(&mut w, case, body("deux", second, 180.0), expected);
    }
}

#[test]
fn ca_177_moons_of_the_b_series() {
    let env = Env::load();
    // (a en rayons de Hill, e de la planète, inclinaison de la lune en degrés)
    for (case, fraction, e_planet, i_deg, expected) in [
        ("B1", 0.257, 0.0, 0.0, None),
        ("B2", 0.35, 0.0, 0.0, None),
        ("B3", 0.55, 0.0, 0.0, Some(Criterion::S4)),
        ("B7", 0.15, 0.5, 0.0, None),
        ("B4", 0.25, 0.5, 0.0, Some(Criterion::S4)),
        ("B5", 0.6, 0.0, 180.0, None),
        ("B6", 1.1, 0.0, 180.0, Some(Criterion::S5)),
    ] {
        let (mut w, host) = with_host(&env);
        let planet_id = create(
            &mut w,
            earths("Planète", 1.0, around(host, AU, e_planet, 0.0, 0.0)),
        );
        let hill = AU * cbrt(value(&w, planet_id, keys::GM) / (3.0 * value(&w, host, keys::GM)));
        let moon = earths(
            "Lune",
            1.23e-4,
            around(planet_id, fraction * hill, 0.0, i_deg, 0.0),
        );
        check_case(&mut w, case, moon, expected);
    }
}

#[test]
fn ca_177_planets_of_a_binary_of_the_c_and_d_series() {
    let env = Env::load();
    // Planète autour d'une étoile de la paire : (compagnon M☉, a_b au, e, planète au, attendu).
    for (case, m, a_b, e, a, expected) in [
        ("C1", 1.0, 20.0, 0.5, 1.0, None),
        ("C2", 1.0, 20.0, 0.5, 4.0, Some(Criterion::S6)),
        ("C3", 1.0, 10.0, 0.0, 1.0, None),
        ("C4", 1.0, 10.0, 0.0, 5.2, Some(Criterion::S6)),
        ("C5", 0.3, 40.0, 0.2, 5.2, None),
    ] {
        let (mut w, host) = with_host(&env);
        create(
            &mut w,
            star("Compagnon", m, around(host, a_b * AU, e, 0.0, 180.0)),
        );
        check_case(
            &mut w,
            case,
            earths("p", 3.0, around(host, a * AU, 0.0, 0.0, 0.0)),
            expected,
        );
    }
    // Planète autour de la paire.
    for (case, a_b, e, a, expected) in [
        ("D1", 0.2, 0.0, 1.0, None),
        ("D2", 0.2, 0.0, 0.36, Some(Criterion::S7)),
        ("D3", 1.0, 0.5, 5.0, None),
        ("D4", 1.0, 0.5, 2.5, Some(Criterion::S7)),
    ] {
        let (mut w, host) = with_host(&env);
        let other = create(
            &mut w,
            star("Compagnon", 1.0, around(host, a_b * AU, e, 0.0, 180.0)),
        );
        let payload = earths(
            "p",
            3.0,
            around_pair(host, other, elements(a * AU, 0.0, 0.0, 0.0)),
        );
        check_case(&mut w, case, payload, expected);
    }
}

/// E1, E2 : étoile de 1 M☉ posée à 0,2 au du Soleil, à l'opposé ou en quadrature de la Terre NON modifiée.
#[test]
fn ca_177_a_star_posed_inside_the_orbit_of_the_earth() {
    let env = Env::load();
    for (case, separation_deg, earth_warned) in [("E1", 180.0, true), ("E2", 90.0, false)] {
        let mut w = env.world(2);
        let (sun, earth) = (id_of(&w, "Sun"), id_of(&w, "Earth"));
        w.advance_to(te()).expect("avance");
        // Longitude écliptique de la Terre à `t_e`.
        let (e_state, s_state) = (state(&w, earth), state(&w, sun));
        let d: [f64; 3] = std::array::from_fn(|k| e_state.position_m[k] - s_state.position_m[k]);
        let eps = (ARCSEC_J2000 / 3600.0) * DEG;
        let y = cos(eps) * d[1] + sin(eps) * d[2];
        let longitude_deg = atan2(y, d[0]) / DEG;
        let payload = star(
            "Intruse",
            1.0,
            around(sun, 0.2 * AU, 0.0, 0.0, longitude_deg + separation_deg),
        );
        let evaluation = evaluate(&w, &payload).expect("évaluation");
        let on_earth = evaluation
            .stability
            .warnings
            .iter()
            .any(|x| x.criterion == Criterion::S7 && x.bodies[0] == earth);
        println!(
            "CA-177 {case} : Terre S-7 = {on_earth}, non évaluée = {} (TOL-87)",
            evaluation.stability.not_evaluated.contains(&earth)
        );
        assert_eq!(
            on_earth, earth_warned,
            "{case} : {:?}",
            evaluation.stability
        );
        assert_eq!(
            evaluation.stability.not_evaluated.contains(&earth),
            !earth_warned
        );
        create(&mut w, payload);
    }
}

/// S-1 et S-2 à ± 1 % de leur limite.
#[test]
fn ca_177_contact_and_roche_at_one_percent() {
    let env = Env::load();
    let (w, host) = with_host(&env);
    let gm_host = value(&w, host, keys::GM);
    let r_host = value(&w, host, keys::RADIUS);
    let body = |a: f64| earths("p", 1.0, around(host, a, 0.0, 0.0, 0.0));
    let posed = evaluate(&w, &body(AU)).expect("évaluation");
    let q =
        |key: &str| posed.body.object.properties[&pandora_model::PropertyKey::new(key)].value_si;
    let (radius, gm) = (q(keys::RADIUS), q(keys::GM));
    assert!(rel(radius, EARTH_RADIUS_M) < 1.0e-9 && gm < GM_SUN_M3_PER_S2);
    let contact = r_host + radius;
    let roche = 2.456 * radius * cbrt(gm_host / gm);
    for (criterion, limit) in [(Criterion::S1, contact), (Criterion::S2, roche)] {
        for (factor, expected) in [(0.99, true), (1.01, false)] {
            let got = warned(&evaluate(&w, &body(factor * limit)).expect("évaluation"));
            println!("CA-177 {criterion:?} à {factor} × {limit:e} m : {got:?} (± 1 %, TOL-87)");
            assert_eq!(got.contains(&criterion), expected, "{criterion:?} {factor}");
        }
    }
}
