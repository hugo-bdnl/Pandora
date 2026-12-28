//! « Autour de quoi tourne un corps », cas J1 de `docs/physics/creation-astres.md` § 6 : le système réel au départ d'une
//! partie, plus une étoile créée (`TOL-87` (b) : hôte exact, `a` à `10⁻⁶` relatif, `e` à `10⁻⁵` absolu).

mod p8b_common;

use p8b_common::Env;
use pandora_content::creator::{Host, SystemBody, centre_of, hosts};
use pandora_model::{ObjectId, PropertyKey, StateVector};
use pandora_sim::constants::AU_M;
use pandora_sim::det_math;

const GM_SUN_CASE: f64 = 1.327_124_4e20;
/// Obliquité J2000, secondes d'arc : l'orbite de l'étoile est dans l'écliptique.
const OBLIQUITY_ARCSEC: f64 = 84_381.448;
const STAR: u64 = 1_000;

const SUN: u64 = 0;
const EARTH: u64 = 3;
const MOONS_AND_PLANETS: [(u64, u64); 13] = [
    (4, 3),
    (14, 6),
    (15, 6),
    (16, 6),
    (17, 6),
    (18, 7),
    (19, 8),
    (20, 8),
    (21, 8),
    (22, 8),
    (23, 8),
    (24, 9),
    (25, 10),
];

/// Les corps massifs du produit à la date de départ, sans centre saisi.
fn real_system() -> Vec<SystemBody> {
    let w = Env::load().world(2);
    let t = w.time_tdb_s();
    (0..26)
        .map(|id| {
            let object = w.objects().get(ObjectId(id)).expect("objet");
            let q = |k: &str| object.properties[&PropertyKey::new(k)].value_si;
            SystemBody {
                id: object.id,
                gm_m3_per_s2: q("gm"),
                radius_m: q("radius"),
                state: w.local_state_of(object.id, t).expect("état"),
                changed: false,
                centre: None,
            }
        })
        .collect()
}

/// Étoile circulaire autour du Soleil à `a_au`, de `GM` `orbit_gm` pour la vitesse et `gm` pour la masse.
fn with_star(mut system: Vec<SystemBody>, a_au: f64, orbit_gm: f64, gm: f64) -> Vec<SystemBody> {
    let sun = system[SUN as usize];
    let e = OBLIQUITY_ARCSEC / 3600.0 * std::f64::consts::PI / 180.0;
    let w = ((sun.gm_m3_per_s2 + orbit_gm) / (a_au * AU_M)).sqrt();
    let (r, v) = (sun.state.position_m, sun.state.velocity_m_per_s);
    system.push(SystemBody {
        id: ObjectId(STAR),
        gm_m3_per_s2: gm,
        radius_m: 6.957e8,
        state: StateVector {
            position_m: [r[0] + a_au * AU_M, r[1], r[2]],
            velocity_m_per_s: [
                v[0],
                v[1] + w * det_math::cos(e),
                v[2] + w * det_math::sin(e),
            ],
        },
        changed: false,
        centre: None,
    });
    system
}

fn host_of(system: &[SystemBody], id: u64) -> Option<Host> {
    let index = system.iter().position(|b| b.id.0 == id).expect("corps");
    hosts(system)[index]
}

fn elements(system: &[SystemBody], id: u64, host: Host) -> (f64, f64) {
    let b = system.iter().find(|b| b.id.0 == id).expect("corps");
    let c = centre_of(system, host).expect("centre");
    let mu = c.gm_m3_per_s2 + b.gm_m3_per_s2;
    let r: [f64; 3] = std::array::from_fn(|k| b.state.position_m[k] - c.position_m[k]);
    let v: [f64; 3] = std::array::from_fn(|k| b.state.velocity_m_per_s[k] - c.velocity_m_per_s[k]);
    let dot = |x: [f64; 3], y: [f64; 3]| x[0] * y[0] + x[1] * y[1] + x[2] * y[2];
    let (d, v2, rv) = (dot(r, r).sqrt(), dot(v, v), dot(r, v));
    let ev: [f64; 3] = std::array::from_fn(|k| ((v2 - mu / d) * r[k] - rv * v[k]) / mu);
    (1.0 / (2.0 / d - v2 / mu), dot(ev, ev).sqrt())
}

#[test]
fn j1_the_real_system_with_a_solar_mass_star_at_5_au() {
    let s = with_star(real_system(), 5.0, GM_SUN_CASE, GM_SUN_CASE);
    let body = |id| Host::Body(ObjectId(id));
    let pair = Host::Pair(ObjectId(SUN), ObjectId(STAR));
    // Lignes du tableau J1 : (nom, corps, hôte, a, e).
    let rows = [
        ("Io", 14, body(6), 4.220_290e8, 0.003_988),
        ("Europe", 15, body(6), 6.713_099e8, 0.009_286),
        ("Ganymède", 16, body(6), 1.070_854e9, 0.002_186),
        ("Callisto", 17, body(6), 1.882_640e9, 0.007_347),
        ("Ariel", 20, body(8), 1.909_407e8, 0.000_611),
        ("Umbriel", 21, body(8), 2.660_060e8, 0.004_152),
        ("Titania", 22, body(8), 4.362_675e8, 0.002_459),
        ("Obéron", 23, body(8), 5.836_074e8, 0.002_100),
        ("Miranda", 19, body(8), 1.298_792e8, 0.001_331),
        ("Triton", 24, body(9), 3.547_664e8, 0.000_139),
        ("Charon", 25, body(10), 1.959_576e7, 0.000_160),
        ("Saturne", 7, body(SUN), 1.427_733e12, 0.055_401),
        ("Cérès", 11, body(STAR), 2.450_463e11, 0.807_351),
    ];
    for (name, id, want, a_m, e) in rows {
        assert_eq!(host_of(&s, id), Some(want), "{name}");
        let (got_a, got_e) = elements(&s, id, want);
        println!(
            "J1 {name} : écart a {:.1e}, e {:.1e}",
            got_a / a_m - 1.0,
            got_e - e
        );
        assert!((got_a / a_m - 1.0).abs() <= 1.0e-6, "{name} : a = {got_a}");
        assert!((got_e - e).abs() <= 1.0e-5, "{name} : e = {got_e}");
    }
    assert_eq!(host_of(&s, 4), Some(body(EARTH)), "Lune");
    assert_eq!(host_of(&s, 18), Some(body(7)), "Titan");
    for planet in [6, 8, 9, 10] {
        assert_eq!(host_of(&s, planet), Some(pair), "{planet}");
    }
}

#[test]
fn j1_no_moon_is_misplaced_for_any_star() {
    let base = real_system();
    let mut systems = Vec::new();
    for mass in [0.2, 1.0, 5.0] {
        for a_au in [0.3, 1.0, 3.0, 5.0, 8.0, 15.0, 20.0, 40.0, 60.0, 100.0] {
            let gm = mass * GM_SUN_CASE;
            systems.push((
                format!("{mass} M à {a_au} au"),
                with_star(base.clone(), a_au, gm, gm),
            ));
        }
    }
    // Étoile de 2 M☉ à 5 au réduite à 1,4 M☉ (supernova sans impulsion).
    systems.push((
        "2 M réduite à 1,4".to_owned(),
        with_star(base, 5.0, 2.0 * GM_SUN_CASE, 1.4 * GM_SUN_CASE),
    ));
    for (name, s) in &systems {
        let wrong: Vec<(u64, Option<Host>)> = MOONS_AND_PLANETS
            .iter()
            .filter(|(moon, planet)| host_of(s, *moon) != Some(Host::Body(ObjectId(*planet))))
            .map(|(moon, _)| (*moon, host_of(s, *moon)))
            .collect();
        assert!(wrong.is_empty(), "{name} : {wrong:?}");
    }
}
