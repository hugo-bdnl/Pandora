//! Lot A2a d'E2.2a : calcul du rapport de système (EF-66), sur des instantanés construits à la main.
//!
//! | Test | CA |
//! |---|---|
//! | `ca228_*` | 228 (`TOL-96` (a) : un cas par verdict, puis les quatre cas combinés) |
//! | `ca229_*` | 229 (`TOL-96` (b) : `1e-12` relatif contre un calcul à part) |
//! | `ca230_*` | 230 (déclencheurs, rapport absent) |
//!
//! Masses et orbites : `evenements-astres.md` § 1.6.

use std::collections::BTreeMap;
use std::sync::Arc;

use pandora_events::{
    BodyFate, BodyReport, BodyValues, Change, Elements, Motion, Registries, Remnant, SystemCause,
    SystemComparison, SystemMarks, SystemReport, SystemSnapshot, Temperature, Verdict, VerdictNote,
};
use pandora_model::emission::{
    LUMINOSITY_SUN_NOMINAL_W, RADIUS_SUN_NOMINAL_M, TEMPERATURE_SUN_NOMINAL_K,
};
use pandora_model::{
    CategoryId, EventId, Object, ObjectId, ObjectStore, PropertyKey, Provenance, Quantity,
    RegionId, StateVector, Unit, keys,
};
use pandora_sim::constants::{
    AU_M, ECLIPTIC_J2000_OBLIQUITY_ARCSEC, GM_SUN_NOMINAL_M3_PER_S2 as MSUN,
    STEFAN_BOLTZMANN_W_PER_M2_K4,
};
use pandora_sim::det_math::{atan2, cos, sin};
// Cas chiffrés : tools/physics-lab/e22_system_report.py.

const TOL_96_B: f64 = 1.0e-12;
const T_E: f64 = 8.0e8;
const EARTH_GM: f64 = 3.986_004e14;
const MOON_GM: f64 = 4.902_8e12;

fn registries() -> Registries {
    pandora_content::builtin().expect("registres")
}

/// Un corps d'essai : identifiant, catégorie, GM, état.
#[derive(Clone)]
struct B {
    id: u64,
    category: &'static str,
    gm: f64,
    state: StateVector,
    albedo: Option<f64>,
    region: u32,
    horizons: Option<&'static str>,
}

fn body(id: u64, category: &'static str, gm: f64, r: [f64; 3], v: [f64; 3]) -> B {
    let state = StateVector {
        position_m: r,
        velocity_m_per_s: v,
    };
    B {
        id,
        category,
        gm,
        state,
        albedo: (category != "star").then_some(0.3),
        region: 0,
        horizons: None,
    }
}

fn star(id: u64, gm: f64, r: [f64; 3], v: [f64; 3]) -> B {
    body(id, "star", gm, r, v)
}

fn sum(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|k| a[k] + b[k])
}

/// Corps en orbite képlérienne inclinée de `tilt` autour de `centre`, au périastre ou à l'apoastre d'une orbite dont
/// la vitesse vaut `speed_factor` fois la vitesse circulaire.
fn orbiting(
    id: u64,
    category: &'static str,
    gm: f64,
    centre: &B,
    distance: f64,
    speed_factor: f64,
    tilt: f64,
) -> B {
    let speed = speed_factor * ((centre.gm + gm) / distance).sqrt();
    body(
        id,
        category,
        gm,
        sum(centre.state.position_m, [distance, 0.0, 0.0]),
        sum(
            centre.state.velocity_m_per_s,
            [0.0, speed * cos(tilt), speed * sin(tilt)],
        ),
    )
}

fn snapshot(bodies: &[B]) -> SystemSnapshot {
    let reg = registries();
    let provenance = Provenance::Created { event: EventId(0) };
    let mut objects = ObjectStore::empty();
    let mut states = BTreeMap::new();
    for b in bodies {
        let quantity = |value_si, unit| Quantity {
            value_si,
            unit,
            provenance: provenance.clone(),
        };
        let mut properties = BTreeMap::new();
        if b.category != "test_mass" {
            properties.insert(PropertyKey::new(keys::GM), quantity(b.gm, Unit::M3PerS2));
        }
        if let Some(a) = b.albedo.filter(|_| b.category != "test_mass") {
            properties.insert(
                PropertyKey::new(keys::BOND_ALBEDO),
                quantity(a, Unit::Dimensionless),
            );
        }
        if b.category == "star" {
            properties.insert(
                PropertyKey::new(keys::RADIUS),
                quantity(RADIUS_SUN_NOMINAL_M, Unit::M),
            );
            properties.insert(
                PropertyKey::new(keys::EFFECTIVE_TEMPERATURE),
                quantity(TEMPERATURE_SUN_NOMINAL_K, Unit::K),
            );
        }
        let object = Object {
            id: ObjectId(b.id),
            category: CategoryId::new(b.category),
            name: format!("corps-{}", b.id),
            horizons_id: b.horizons.map(str::to_owned),
            region: RegionId(b.region),
            provenance: provenance.clone(),
            state_provenance: provenance.clone(),
            properties,
        };
        objects = objects
            .with_object(object, &reg.categories)
            .expect("objet valide");
        states.insert(ObjectId(b.id), b.state);
    }
    SystemSnapshot {
        t_tdb_s: T_E,
        objects,
        states,
    }
}

fn report_of(
    before: &[B],
    after: &[B],
    cause: SystemCause,
    fates: &[(u64, BodyFate)],
) -> SystemReport {
    let reg = registries();
    let fates: Vec<(ObjectId, BodyFate)> = fates.iter().map(|(i, f)| (ObjectId(*i), *f)).collect();
    let reporter = Arc::clone(reg.events.system_reporter().expect("calcul du rapport"));
    reporter.report(&SystemComparison {
        cause,
        fates: &fates,
        before: &snapshot(before),
        after: &snapshot(after),
        categories: &reg.categories,
    })
}

fn row(report: &SystemReport, id: u64) -> &BodyReport {
    report
        .bodies
        .iter()
        .find(|b| b.body.id == ObjectId(id))
        .unwrap_or_else(|| panic!("ligne {id} : {report:#?}"))
}

fn elements(values: &Option<BodyValues>) -> Elements {
    match &values.as_ref().expect("valeurs").motion {
        Motion::Bound(e) => *e,
        other => panic!("orbite liée attendue : {other:?}"),
    }
}

fn v_inf(values: &Option<BodyValues>) -> f64 {
    match &values.as_ref().expect("valeurs").motion {
        Motion::Unbound { v_inf_m_per_s } => *v_inf_m_per_s,
        other => panic!("non lié attendu : {other:?}"),
    }
}

/// Étoile de 10 M☉ et planète à 1 au sur une orbite circulaire.
fn ten_solar_masses() -> (B, B) {
    let s = star(0, 10.0 * MSUN, [0.0; 3], [0.0; 3]);
    let p = orbiting(1, "planet", EARTH_GM, &s, AU_M, 1.0, 0.3);
    (s, p)
}

fn with_gm(b: &B, gm: f64) -> B {
    B { gm, ..b.clone() }
}

const NS: BodyFate = BodyFate::Remnant(Remnant::NeutronStar);

// ------------------------------------------------------------------------------------------------- CA-228

#[test]
fn ca228_present_and_released_with_the_values_of_the_physics_table() {
    let (s, p) = ten_solar_masses();
    let kept = report_of(
        &[s.clone(), p.clone()],
        &[with_gm(&s, 7.0 * MSUN), p.clone()],
        SystemCause::Supernova,
        &[(0, NS)],
    );
    let planet = row(&kept, 1);
    assert_eq!((planet.verdict, planet.note), (Verdict::Present, None));
    let after = elements(&planet.after);
    // EVA § 1.6 (planète d'essai) : a = 1,75 au, e = 0,428571429.
    assert!((after.semi_major_axis_m / AU_M - 1.75).abs() < 1.0e-6);
    assert!((after.eccentricity - 0.428_571_429).abs() < 1.0e-6);
    let remnant = row(&kept, 0);
    assert_eq!(
        (remnant.verdict, remnant.remnant),
        (Verdict::Present, Some(Remnant::NeutronStar))
    );

    let lost = report_of(
        &[s.clone(), p.clone()],
        &[with_gm(&s, 1.4 * MSUN), p],
        SystemCause::Supernova,
        &[(0, NS)],
    );
    let planet = row(&lost, 1);
    assert_eq!(planet.verdict, Verdict::Released);
    assert!(!planet.also_released);
    assert!((v_inf(&planet.after) - 79_920.715).abs() < 1.0e-1);
    assert_eq!((lost.released_count(), lost.broken_count()), (1, 0));
    assert_eq!(lost.subjects.len(), 1);
    assert_eq!(lost.subjects[0].id, ObjectId(0));
}

#[test]
fn ca228_disrupted() {
    let (s, p) = ten_solar_masses();
    let r = report_of(
        &[s.clone(), p.clone()],
        &[s, p],
        SystemCause::Disruption,
        &[(1, BodyFate::Disrupted)],
    );
    assert_eq!(row(&r, 1).verdict, Verdict::Disrupted);
    assert!(!row(&r, 1).also_released);
    assert_eq!(r.broken_count(), 1);
}

#[test]
fn ca228_destroyed_star() {
    let (s, p) = ten_solar_masses();
    let r = report_of(
        &[s, p.clone()],
        &[p],
        SystemCause::Supernova,
        &[(0, BodyFate::Destroyed)],
    );
    let gone = row(&r, 0);
    assert_eq!(gone.verdict, Verdict::Destroyed);
    assert!(gone.before.is_some() && gone.after.is_none());
    let planet = row(&r, 1);
    assert_eq!(planet.verdict, Verdict::Released);
    let after = planet.after.as_ref().expect("après");
    assert!(matches!(after.motion, Motion::VanishedStar { .. }));
    assert_eq!(after.temperature, Temperature::NoLuminousStar);
}

#[test]
fn ca228_absorbed_and_removed() {
    let (s, p) = ten_solar_masses();
    let other = orbiting(2, "planet", EARTH_GM, &s, 3.0 * AU_M, 1.0, 0.1);
    let third = orbiting(3, "planet", EARTH_GM, &s, 5.0 * AU_M, 1.0, 0.2);
    let r = report_of(
        &[s.clone(), p.clone(), other, third],
        &[s, p],
        SystemCause::OnDemand,
        &[(2, BodyFate::Absorbed)],
    );
    assert_eq!(row(&r, 2).verdict, Verdict::Absorbed);
    assert_eq!(row(&r, 3).verdict, Verdict::Removed);
    assert!(r.subjects.is_empty());
}

#[test]
fn ca228_disrupted_and_released() {
    let (s, p) = ten_solar_masses();
    let r = report_of(
        &[s.clone(), p.clone()],
        &[with_gm(&s, 1.4 * MSUN), p],
        SystemCause::Disruption,
        &[(1, BodyFate::Disrupted)],
    );
    let planet = row(&r, 1);
    assert_eq!(
        (planet.verdict, planet.also_released),
        (Verdict::Disrupted, true)
    );
    assert_eq!((r.released_count(), r.broken_count()), (1, 1));
}

#[test]
fn ca228_the_second_cluster_of_a_disruption_is_a_new_disrupted_body() {
    let (s, p) = ten_solar_masses();
    let fast = orbiting(9, "planet", EARTH_GM, &s, 1.1 * AU_M, 3.0, 0.3);
    let r = report_of(
        &[s.clone(), p.clone()],
        &[s, p, fast],
        SystemCause::Disruption,
        &[
            (1, BodyFate::Disrupted),
            (9, BodyFate::Fragment { of: ObjectId(1) }),
        ],
    );
    let second = row(&r, 9);
    assert_eq!(
        (second.verdict, second.also_released),
        (Verdict::Disrupted, true)
    );
    assert!(second.before.is_none());
}

#[test]
fn ca228_moon_released_with_its_planet() {
    let (s, p) = ten_solar_masses();
    let moon = orbiting(2, "moon", MOON_GM, &p, 3.844e8, 1.0, 0.09);
    let r = report_of(
        &[s.clone(), p.clone(), moon.clone()],
        &[with_gm(&s, 1.4 * MSUN), p, moon],
        SystemCause::Supernova,
        &[(0, NS)],
    );
    let m = row(&r, 2);
    assert_eq!(
        (m.verdict, m.note),
        (Verdict::Released, Some(VerdictNote::ReleasedWithPlanet))
    );
    assert!(m.same_host());
    assert_eq!(m.after.as_ref().expect("après").host[0].id, ObjectId(1));
    // Toujours en orbite autour de sa planète : les éléments restent ceux d'une orbite liée.
    let _ = elements(&m.after);
    assert_eq!(r.released_count(), 2);
}

#[test]
fn ca228_a_moon_that_leaves_its_planet_orbits_the_star_under_another_host() {
    let (s, p) = ten_solar_masses();
    let moon = orbiting(2, "moon", MOON_GM, &p, 3.844e8, 1.0, 0.09);
    let freed = B {
        state: StateVector {
            position_m: moon.state.position_m,
            velocity_m_per_s: sum(p.state.velocity_m_per_s, [0.0, 3_000.0, 0.0]),
        },
        ..moon.clone()
    };
    let r = report_of(
        &[s.clone(), p.clone(), moon],
        &[s, p, freed],
        SystemCause::OnDemand,
        &[],
    );
    let m = row(&r, 2);
    assert_eq!(
        (m.verdict, m.note),
        (Verdict::Present, Some(VerdictNote::NowOrbitsStar))
    );
    assert!(!m.same_host(), "deux noms, pas de différence d'éléments");
    assert_eq!(m.before.as_ref().expect("avant").host[0].id, ObjectId(1));
    assert_eq!(m.after.as_ref().expect("après").host[0].id, ObjectId(0));
}

#[test]
fn ca228_a_planet_around_a_stays_present_when_companion_b_explodes() {
    let a = star(0, MSUN, [0.0; 3], [0.0; 3]);
    let b = orbiting(1, "star", 10.0 * MSUN, &a, 1000.0 * AU_M, 1.0, 0.2);
    let p = orbiting(2, "planet", EARTH_GM, &a, AU_M, 1.0, 0.3);
    let kicked = B {
        gm: 1.4 * MSUN,
        state: StateVector {
            velocity_m_per_s: sum(b.state.velocity_m_per_s, [0.0, 250_000.0, 0.0]),
            ..b.state
        },
        ..b.clone()
    };
    let r = report_of(
        &[a.clone(), b.clone(), p.clone()],
        &[a, kicked, p],
        SystemCause::Supernova,
        &[(1, NS)],
    );
    assert_eq!(row(&r, 2).verdict, Verdict::Present);
    assert_eq!(row(&r, 2).note, None);
    // La paire se défait : la compagne, liée à aucune autre étoile, est libérée.
    assert_eq!(row(&r, 1).verdict, Verdict::Released);
}

#[test]
fn ca228_a_body_already_unbound_stays_present() {
    let (s, p) = ten_solar_masses();
    let hyperbolic = orbiting(2, "planet", EARTH_GM, &s, 2.0 * AU_M, 2.0, 0.1);
    let r = report_of(
        &[s.clone(), p.clone(), hyperbolic.clone()],
        &[with_gm(&s, 7.0 * MSUN), p, hyperbolic],
        SystemCause::Supernova,
        &[(0, NS)],
    );
    let h = row(&r, 2);
    assert_eq!(
        (h.verdict, h.note),
        (Verdict::Present, Some(VerdictNote::AlreadyUnbound))
    );
    let _ = (v_inf(&h.before), v_inf(&h.after));
    // Une étoile seule n'est « non liée » à rien.
    assert_eq!(row(&r, 0).note, None);
}

#[test]
fn ca228_asteroids_and_test_masses_are_only_counted() {
    let (s, p) = ten_solar_masses();
    let bound = orbiting(2, "test_mass", 0.0, &s, 2.0 * AU_M, 1.0, 0.1);
    let lost = orbiting(3, "asteroid", 1.0e3, &s, 2.5 * AU_M, 0.5, 0.1);
    let gone = orbiting(4, "test_mass", 0.0, &s, 3.0 * AU_M, 1.0, 0.1);
    let r = report_of(
        &[s.clone(), p.clone(), bound.clone(), lost.clone(), gone],
        &[with_gm(&s, 1.4 * MSUN), p, bound, lost],
        SystemCause::Supernova,
        &[(0, NS)],
    );
    assert_eq!(r.bodies.len(), 2);
    let expected = BTreeMap::from([
        (Verdict::Released, 1),
        (Verdict::Removed, 1),
        (Verdict::Present, 1),
    ]);
    assert_eq!(r.counted, expected, "{r:#?}");
    assert_eq!(r.released_count(), 2);
}

#[test]
fn ca228_other_regions_are_left_out_of_an_event_report() {
    let (s, p) = ten_solar_masses();
    let far = B {
        region: 1,
        ..star(7, MSUN, [0.0; 3], [0.0; 3])
    };
    let after = [with_gm(&s, 7.0 * MSUN), p.clone(), far.clone()];
    let event = report_of(
        &[s.clone(), p.clone(), far.clone()],
        &after,
        SystemCause::Supernova,
        &[(0, NS)],
    );
    assert!(event.bodies.iter().all(|b| b.region == RegionId(0)));
    let asked = report_of(&[s, p, far], &after, SystemCause::OnDemand, &[(0, NS)]);
    assert!(asked.bodies.iter().any(|b| b.region == RegionId(1)));
}

// ------------------------------------------------------------------------------------------------- CA-229

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|k| a[k] - b[k])
}

/// Calcul à part, par l'énergie et le moment cinétique : `(r, ε, a, e, i, P, q)`.
fn separate(body: &B, host: &B) -> (f64, f64, [f64; 5]) {
    let mu = host.gm + body.gm;
    let r = sub(body.state.position_m, host.state.position_m);
    let v = sub(body.state.velocity_m_per_s, host.state.velocity_m_per_s);
    let distance = dot(r, r).sqrt();
    let energy = 0.5 * dot(v, v) - mu / distance;
    let h = [
        r[1] * v[2] - r[2] * v[1],
        r[2] * v[0] - r[0] * v[2],
        r[0] * v[1] - r[1] * v[0],
    ];
    let a = -mu / (2.0 * energy);
    let e = (1.0 + 2.0 * energy * dot(h, h) / (mu * mu)).sqrt();
    // Normale de l'écliptique J2000 en ICRF.
    let eps = ECLIPTIC_J2000_OBLIQUITY_ARCSEC / 3600.0 * std::f64::consts::PI / 180.0;
    let pole = [0.0, -sin(eps), cos(eps)];
    let along = dot(h, pole);
    let across = sub(h, pole.map(|c| c * along));
    let i = atan2(dot(across, across).sqrt(), along);
    let period = 2.0 * std::f64::consts::PI * (a * a * a / mu).sqrt();
    let q = dot(h, h) / (mu * (1.0 + e));
    (distance, energy, [a, e, i, period, q])
}

fn separate_temperature(body: &B, stars: &[&B]) -> f64 {
    let flux: f64 = stars
        .iter()
        .map(|s| {
            let d = sub(body.state.position_m, s.state.position_m);
            LUMINOSITY_SUN_NOMINAL_W / (4.0 * std::f64::consts::PI * dot(d, d))
        })
        .fold(0.0, |a, b| a + b);
    ((1.0 - 0.3) * flux / (4.0 * STEFAN_BOLTZMANN_W_PER_M2_K4))
        .sqrt()
        .sqrt()
}

#[track_caller]
fn close(label: &str, measured: f64, expected: f64, worst: &mut f64) {
    let error = ((measured - expected) / expected).abs();
    *worst = worst.max(error);
    assert!(
        error <= TOL_96_B,
        "{label} : {measured} / {expected} = {error:e} > TOL-96 (b)"
    );
}

fn check_values(values: &Option<BodyValues>, body: &B, host: &B, worst: &mut f64) {
    let v = values.as_ref().expect("valeurs");
    let (distance, energy, expected) = separate(body, host);
    close("distance", v.distance_m.expect("distance"), distance, worst);
    match &v.motion {
        Motion::Bound(e) => {
            assert!(energy < 0.0);
            let got = [
                e.semi_major_axis_m,
                e.eccentricity,
                e.inclination_rad,
                e.period_s,
                e.periapsis_m,
            ];
            for (name, (g, x)) in ["a", "e", "i", "P", "q"]
                .iter()
                .zip(got.into_iter().zip(expected))
            {
                close(name, g, x, worst);
            }
            close("mu", e.mu_m3_per_s2, host.gm + body.gm, worst);
        }
        Motion::Unbound { v_inf_m_per_s } => {
            close("v_inf", *v_inf_m_per_s, (2.0 * energy).sqrt(), worst);
        }
        other => panic!("mouvement attendu : {other:?}"),
    }
    match v.temperature {
        Temperature::Equilibrium(t) => close("T", t, separate_temperature(body, &[host]), worst),
        other => panic!("température : {other:?}"),
    }
}

#[test]
fn ca229_distance_orbit_escape_speed_and_temperature_match_a_separate_calculation() {
    let mut worst = 0.0;
    let s = star(0, 10.0 * MSUN, [1.0e9, -2.0e9, 5.0e8], [10.0, -3.0, 1.0]);
    let after_star = with_gm(&s, 1.4 * MSUN);
    let before_after = [
        (
            orbiting(1, "planet", EARTH_GM, &s, AU_M, 0.9, 0.3),
            1.4 * MSUN,
        ),
        (
            orbiting(2, "planet", EARTH_GM, &s, 4.0 * AU_M, 0.3, 0.7),
            1.4 * MSUN,
        ),
    ];
    for (planet, gm_after) in before_after {
        let after = with_gm(&s, gm_after);
        let r = report_of(
            &[s.clone(), planet.clone()],
            &[after.clone(), planet.clone()],
            SystemCause::Supernova,
            &[(0, NS)],
        );
        let line = row(&r, planet.id);
        check_values(&line.before, &planet, &s, &mut worst);
        check_values(&line.after, &planet, &after, &mut worst);
    }
    let r = report_of(
        std::slice::from_ref(&s),
        std::slice::from_ref(&after_star),
        SystemCause::Supernova,
        &[(0, NS)],
    );
    let central = row(&r, 0).after.as_ref().expect("après");
    assert_eq!(central.motion, Motion::None);
    assert_eq!(
        central.temperature,
        Temperature::Effective(TEMPERATURE_SUN_NOMINAL_K)
    );
    println!("CA-229 : pire écart relatif {worst:e} (TOL-96 (b) = {TOL_96_B:e})");
}

#[test]
fn ca229_a_real_body_without_bond_albedo_has_no_temperature() {
    let (s, mut p) = ten_solar_masses();
    p.albedo = None;
    let r = report_of(&[s.clone(), p.clone()], &[s, p], SystemCause::OnDemand, &[]);
    let after = row(&r, 1).after.as_ref().expect("après");
    assert_eq!(after.temperature, Temperature::NoAlbedo);
}

// ------------------------------------------------------------------------------------------------- CA-230

#[test]
fn ca230_only_the_listed_events_trigger_a_report() {
    let reg = registries();
    let reporter = reg.events.system_reporter().expect("calcul");
    let (s, p) = ten_solar_masses();
    let objects = snapshot(&[s, p]).objects;
    let cause =
        |changes: Vec<Change>, marks: SystemMarks| reporter.cause(&changes, &marks, &objects);
    let remove = |id| Change::RemoveObject { id: ObjectId(id) };
    let add = |b: &B| Change::AddObject {
        object: snapshot(std::slice::from_ref(b))
            .objects
            .get(ObjectId(b.id))
            .expect("objet")
            .clone(),
        state: Some(b.state),
    };
    let none = SystemMarks::default;
    assert_eq!(cause(vec![remove(1)], none()), None, "planète retirée");
    assert_eq!(
        cause(vec![remove(0)], none()),
        Some(SystemCause::StarRemoved)
    );
    let new_star = star(5, MSUN, [0.0; 3], [0.0; 3]);
    assert_eq!(
        cause(vec![add(&new_star)], none()),
        Some(SystemCause::StarAdded)
    );
    let new_planet = body(6, "planet", EARTH_GM, [AU_M, 0.0, 0.0], [0.0; 3]);
    assert_eq!(cause(vec![add(&new_planet)], none()), None);
    for declared in [SystemCause::Supernova, SystemCause::Disruption] {
        let marks = SystemMarks {
            cause: Some(declared),
            fates: Vec::new(),
        };
        assert_eq!(cause(Vec::new(), marks), Some(declared));
    }
}

#[test]
fn ca230_the_log_says_which_reports_are_missing() {
    use pandora_content::system_report::{SUN_OBJECT_ID, expected_cause};
    use pandora_events::{EventEnvelope, EventKind, EventLog, EventOrigin};
    let envelope = |id: u64, kind: &str, payload: serde_json::Value| EventEnvelope {
        id: EventId(id),
        seq: id,
        epoch_tdb_s: id as f64,
        kind: EventKind(kind.to_owned()),
        schema_version: 1,
        origin: EventOrigin::User,
        payload,
    };
    let events = [
        envelope(
            1,
            "create-body",
            serde_json::json!({ "object": 100, "body": "star" }),
        ),
        envelope(
            2,
            "create-body",
            serde_json::json!({ "object": 101, "body": "planet" }),
        ),
        envelope(
            3,
            "spawn-body",
            serde_json::json!({ "object": 102, "kind": "star" }),
        ),
        envelope(
            4,
            "create-system",
            serde_json::json!({ "object": 103, "name": "Alpha" }),
        ),
        envelope(5, "remove-body", serde_json::json!({ "object": 101 })),
        envelope(6, "remove-body", serde_json::json!({ "object": 102 })),
        envelope(
            7,
            "remove-body",
            serde_json::json!({ "object": SUN_OBJECT_ID }),
        ),
        envelope(
            8,
            "impact",
            serde_json::json!({ "target": 103, "projectile": 100 }),
        ),
        envelope(
            9,
            "impact",
            serde_json::json!({ "target": 100, "projectile": 101 }),
        ),
    ];
    let log = EventLog::from_envelopes(events.to_vec()).expect("journal");
    let got: Vec<Option<SystemCause>> = log.iter().map(|e| expected_cause(e, &log)).collect();
    use SystemCause::{StarAdded as A, StarRemoved as R};
    assert_eq!(
        got,
        [
            Some(A),
            None,
            Some(A),
            Some(A),
            None,
            Some(R),
            Some(R),
            Some(R),
            None
        ]
    );
}

// ------------------------------------------------------------------------------- CA-228 / 229 : revue du § 4

const TOL_96_TABLE: f64 = 1.0e-6;

#[track_caller]
fn table(label: &str, measured: f64, expected: f64) {
    let error = ((measured - expected) / expected).abs();
    println!(
        "{label} : {measured:e} contre {expected:e}, écart {error:e} (TOL-96 (b) = {TOL_96_TABLE:e})"
    );
    assert!(error <= TOL_96_TABLE, "{label} : écart {error:e}");
}

fn host_ids(values: &Option<BodyValues>) -> Vec<u64> {
    values
        .as_ref()
        .expect("valeurs")
        .host
        .iter()
        .map(|h| h.id.0)
        .collect()
}

fn at(x_au: f64, y_au: f64) -> [f64; 3] {
    [x_au * AU_M, y_au * AU_M, 0.0]
}

#[test]
fn ca228_a_planet_of_a_hierarchical_triple_is_bound_to_the_three_stars_for_any_id_order() {
    let orders = [
        [1, 2, 3],
        [1, 3, 2],
        [2, 1, 3],
        [2, 3, 1],
        [3, 1, 2],
        [3, 2, 1],
    ];
    for [i1, i2, ic] in orders {
        let a1 = star(i1, MSUN, at(-9.95, 0.0), [0.0, 59_940.536_058_04, 0.0]);
        let a2 = star(i2, MSUN, at(-10.05, 0.0), [0.0, -73_260.655_182_04, 0.0]);
        let c = star(ic, 2.0 * MSUN, at(10.0, 0.0), [0.0, 6_660.059_562_004, 0.0]);
        let p = body(9, "planet", EARTH_GM, at(0.0, 200.0), [-4000.0, 0.0, 0.0]);
        let world = [a1, a2, c, p];
        let r = report_of(&world, &world, SystemCause::OnDemand, &[]);
        let planet = row(&r, 9);
        assert_eq!(
            (planet.verdict, planet.note),
            (Verdict::Present, None),
            "{i1}{i2}{ic}"
        );
        assert_eq!(host_ids(&planet.after), [1, 2, 3]);
        assert!(planet.same_host());
        let e = elements(&planet.after);
        table("triple a", e.semi_major_axis_m, 2.724_384_439_035e13);
        table("triple e", e.eccentricity, 0.098_214_1);
        assert_eq!(
            (row(&r, ic).verdict, row(&r, ic).note),
            (Verdict::Present, None)
        );
    }
}

/// § 4, paire défaite : A (20 M☉ devenu 1,4) et B (10 M☉) à 1 au.
fn broken_pair() -> (B, B, B) {
    let a = star(
        0,
        20.0 * MSUN,
        at(-1.0 / 3.0, 0.0),
        [0.0, -54_379.158_611_51, 0.0],
    );
    let b = star(
        1,
        10.0 * MSUN,
        at(2.0 / 3.0, 0.0),
        [0.0, 108_758.317_223_0, 0.0],
    );
    let after = with_gm(&a, 1.4 * MSUN);
    (a, b, after)
}

#[test]
fn ca228_both_stars_of_a_broken_pair_are_released_each_with_its_escape_speed() {
    let (a, b, remnant) = broken_pair();
    // Une étoile étrangère, ni liée ni ancienne compagne, n'y change rien.
    let stranger = star(2, 0.5 * MSUN, at(3000.0, 0.0), [2.0e5, 0.0, 0.0]);
    for extra in [None, Some(stranger)] {
        let mut before = vec![a.clone(), b.clone()];
        let mut after = vec![remnant.clone(), b.clone()];
        before.extend(extra.clone());
        after.extend(extra);
        let r = report_of(&before, &after, SystemCause::Supernova, &[(0, NS)]);
        for (id, other) in [(0, 1), (1, 0)] {
            let line = row(&r, id);
            assert_eq!(line.verdict, Verdict::Released, "étoile {id}");
            table("paire v_inf", v_inf(&line.after), 79_920.714_744_05);
            table(
                "paire distance",
                line.after.as_ref().unwrap().distance_m.unwrap(),
                AU_M,
            );
            assert_eq!(host_ids(&line.after), [other]);
        }
    }
}

#[test]
fn ca228_a_star_whose_companions_are_all_gone_is_present_without_companion() {
    let (a, b, _) = broken_pair();
    let stranger = star(2, 0.5 * MSUN, at(3000.0, 0.0), [2.0e5, 0.0, 0.0]);
    for fate in [Some(BodyFate::Destroyed), Some(BodyFate::Absorbed), None] {
        let fates: Vec<(u64, BodyFate)> = fate.into_iter().map(|f| (0, f)).collect();
        let r = report_of(
            &[a.clone(), b.clone(), stranger.clone()],
            &[b.clone(), stranger.clone()],
            fate.map_or(SystemCause::StarRemoved, |_| SystemCause::Supernova),
            &fates,
        );
        let line = row(&r, 1);
        assert_eq!(
            (line.verdict, line.note),
            (Verdict::Present, Some(VerdictNote::NoCompanionLeft)),
            "{fate:?}"
        );
        let after = line.after.as_ref().expect("après");
        assert_eq!(after.motion, Motion::None, "pas de v∞");
        assert!(after.host.is_empty() && after.distance_m.is_none());
        assert_eq!(r.released_count(), 0);
    }
}

#[test]
fn ca228_without_any_star_left_a_planet_has_its_speed_relative_to_the_vanished_star() {
    let s = star(0, MSUN, [0.0; 3], [0.0; 3]);
    let speed = (MSUN / AU_M).sqrt();
    let p = body(
        1,
        "planet",
        pandora_sim::constants::MASSIVE_GM_MIN_M3_PER_S2,
        at(1.0, 0.0),
        [0.0, speed, 0.0],
    );
    let r = report_of(
        &[s.clone(), p.clone()],
        std::slice::from_ref(&p),
        SystemCause::Supernova,
        &[(0, BodyFate::Destroyed)],
    );
    let line = row(&r, 1);
    assert_eq!(line.verdict, Verdict::Released);
    let after = line.after.as_ref().expect("après");
    assert!(after.distance_m.is_none() && after.host.is_empty());
    match &after.motion {
        Motion::VanishedStar {
            speed_m_per_s,
            host,
        } => {
            table("étoile disparue", *speed_m_per_s, 29_784.691_829_68);
            assert_eq!(host.len(), 1);
            assert_eq!(host[0].id, ObjectId(0));
        }
        other => panic!("{other:?}"),
    }
    // À la demande : l'étoile a pu disparaître bien avant, aucune vitesse.
    let asked = report_of(&[s, p.clone()], &[p], SystemCause::OnDemand, &[]);
    assert_eq!(row(&asked, 1).after.as_ref().unwrap().motion, Motion::None);
}

#[test]
fn ca229_the_sign_of_the_energy_decides_between_ellipse_and_escape_speed() {
    // Paire égale à 10 au l'une de l'autre, au repos en ICRF le long de y (±v), barycentre à l'origine.
    let v = 0.5 * (2.0 * MSUN / (10.0 * AU_M)).sqrt();
    let a = star(1, MSUN, at(-5.0, 0.0), [0.0, -v, 0.0]);
    let b = star(2, MSUN, at(5.0, 0.0), [0.0, v, 0.0]);
    // R = 5 au. ε < 0 face à la paire, deux corps autour du barycentre non liés : près de A.
    let unit = (MSUN / (5.0 * AU_M)).sqrt();
    let near = body(
        3,
        "planet",
        EARTH_GM,
        at(-5.0, 1.25),
        [0.0, 6.0_f64.sqrt() * unit, 0.0],
    );
    // ε ≥ 0 face à la paire, ellipse à deux corps autour du barycentre : près du barycentre.
    let centre = body(
        4,
        "planet",
        EARTH_GM,
        at(0.0, 0.5),
        [6.0_f64.sqrt() * unit, 0.0, 0.0],
    );
    let world = [a, b, near, centre];
    let r = report_of(&world, &world, SystemCause::OnDemand, &[]);
    let near = row(&r, 3).after.as_ref().expect("après");
    assert_eq!(host_ids(&row(&r, 3).after), [1, 2]);
    assert_eq!(near.motion, Motion::NotComputed);
    let centre = row(&r, 4);
    let speed = v_inf(&centre.after);
    // Calcul à part de ε(G) : ½v² − (1 + μ/μ_G) Σ μ_j / |r − r_j|.
    let d = (25.25_f64).sqrt() * AU_M;
    let eps = 3.0 * unit * unit - (1.0 + EARTH_GM / (2.0 * MSUN)) * (2.0 * MSUN / d);
    close("v_inf", speed, (2.0 * eps).sqrt(), &mut 0.0);
}

#[test]
fn ca229_values_around_a_pair_of_stars() {
    let v = 0.5 * (2.0 * MSUN / (0.2 * AU_M)).sqrt();
    let a = star(1, MSUN, at(-0.1, 0.0), [0.0, -v, 0.0]);
    let b = star(2, MSUN, at(0.1, 0.0), [0.0, v, 0.0]);
    let speed = 1.1 * ((2.0 * MSUN + EARTH_GM) / (3.0 * AU_M)).sqrt();
    let p = body(
        3,
        "planet",
        EARTH_GM,
        at(3.0, 0.0),
        [0.0, speed * cos(0.5), speed * sin(0.5)],
    );
    let world = [a.clone(), b.clone(), p.clone()];
    let r = report_of(&world, &world, SystemCause::OnDemand, &[]);
    let line = row(&r, 3);
    assert_eq!(host_ids(&line.after), [1, 2]);
    // Barycentre de deux étoiles égales, symétriques : l'origine, au repos.
    let centre = star(0, 2.0 * MSUN, [0.0; 3], [0.0; 3]);
    let (distance, _, expected) = separate(&p, &centre);
    let mut worst = 0.0;
    close(
        "distance",
        line.after.as_ref().unwrap().distance_m.unwrap(),
        distance,
        &mut worst,
    );
    let e = elements(&line.after);
    let got = [
        e.semi_major_axis_m,
        e.eccentricity,
        e.inclination_rad,
        e.period_s,
        e.periapsis_m,
    ];
    for (g, x) in got.into_iter().zip(expected) {
        close("paire", g, x, &mut worst);
    }
    match line.after.as_ref().unwrap().temperature {
        Temperature::Equilibrium(t) => {
            close("T", t, separate_temperature(&p, &[&a, &b]), &mut worst)
        }
        other => panic!("{other:?}"),
    }
}

/// Soleil et un corps réel sans albédo propre, à `d` au.
fn real_temperature(horizons: &'static str, d_au: f64, albedo: Option<f64>) -> Temperature {
    let mut sun = star(0, MSUN, [0.0; 3], [0.0; 3]);
    sun.horizons = Some("10");
    let mut p = body(1, "planet", EARTH_GM, at(d_au, 0.0), [0.0, 1.0e4, 0.0]);
    (p.horizons, p.albedo) = (Some(horizons), albedo);
    let world = [sun, p];
    let r = report_of(&world, &world, SystemCause::OnDemand, &[]);
    row(&r, 1).after.as_ref().expect("après").temperature
}

#[track_caller]
fn kelvin(t: Temperature) -> f64 {
    match t {
        Temperature::Equilibrium(k) => k,
        other => panic!("{other:?}"),
    }
}

#[test]
fn ca229_real_bodies_take_their_bond_albedo_from_the_table() {
    table(
        "Vénus",
        kelvin(real_temperature("299", 0.723_331_99, None)),
        229.0572,
    );
    table(
        "Terre",
        kelvin(real_temperature("399", 1.000_000_11, None)),
        255.1297,
    );
    table(
        "Jupiter",
        kelvin(real_temperature("599", 5.203_363_01, None)),
        102.4488,
    );
    // Barycentres 4 à 9 : albédo de la planète.
    for (planet, barycentre) in [
        ("499", "4"),
        ("599", "5"),
        ("699", "6"),
        ("799", "7"),
        ("899", "8"),
        ("999", "9"),
    ] {
        assert_eq!(
            real_temperature(planet, 9.0, None),
            real_temperature(barycentre, 9.0, None)
        );
    }
    // L'albédo propre de l'objet l'emporte ; hors de la table : non disponible.
    assert_eq!(
        real_temperature("399", 1.0, Some(0.3)),
        real_temperature("999999", 1.0, Some(0.3))
    );
    assert_eq!(real_temperature("999999", 1.0, None), Temperature::NoAlbedo);
    assert_eq!(real_temperature("2;", 1.0, None), Temperature::NoAlbedo);
}
