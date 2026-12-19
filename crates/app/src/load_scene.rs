//! Scène de charge (ENF-26, lot 4c d'E1.2, CA-158) : 300 corps massifs et 10^4 masses-tests, chargés par `--load-scene`.
//!
//! MODE DE MESURE, pas une fonction utilisateur : la campagne de performance Q3 y mesure en même temps le rendu (fps médian)
//! et la physique (débit en an/s) dans le vrai produit. Sans l'option rien n'est lu ni construit ici.
//!
//! Composition (même recette que la scène du prototype, `bench-massive.json`, spec 002 § 2.2, champ `provenance`) :
//! - corps massifs : les 14 corps réels de la scène d'E1.1 (`pandora_data::load_e11_scene` : Soleil, Mercure, Vénus, Terre, Lune,
//!   Mars à Neptune au barycentre de leur système, Pluton, Cérès, Pallas, Vesta), puis `300 - 14 = 286` corps synthétiques de la
//!   ceinture principale : exactement la scène du prototype et du banc `pandora-sim bench` (`bench-massive.json`) ;
//! - 10^4 masses-tests synthétiques : 8 000 de la ceinture principale et 2 000 de Kuiper (jeu `Sample` / `Full` de `data/`
//!   écarté : la scène de charge a toujours le même contenu, quel que soit le jeu installé).
//! - UN SEUL bloc N-corps (`World::new_solar_with_extras`), sans les 12 lunes ni les sous-systèmes : le schéma P-B des masses-tests
//!   refuse plus de 64 corps massifs (`crates/sim/src/testmass/pb.rs`), et un bloc avec les lunes (périodes de 0,3 à 17 j) intègre
//!   à ~0,006 an/s (mesuré, 300 massifs seuls). La scène de charge ne mesure donc pas le chemin à lunes d'E1.2.
//!
//! Éléments képlériens héliocentriques dans l'écliptique J2000, tirés indépendamment et uniformément dans leurs plages (peuplement
//! non réaliste, choix de la scène du prototype, voir `docs/specs/002-prototype-departage-natif.md`) :
//! ceinture a dans [2,1 ; 3,3] ua, Kuiper a dans [30 ; 50] ua, e <= 0,2, i <= 15 degrés, nœud, argument du périhélie et
//! anomalie moyenne dans [0 ; 2 pi[. Corps synthétiques massifs : masse log-uniforme dans [1e17 ; 1e20] kg, densité 2 000 kg/m^3.
//! Les états s'ajoutent à l'état barycentrique du Soleil. Générateur : mulberry32, graines `SEED` (masses-tests) et
//! `SEED ^ 0x9e3779b9` (corps massifs), comme le prototype ; l'ORDRE des tirages est celui de ce module, la scène n'est donc pas
//! identique octet pour octet à celle du prototype (le générateur `tools/perf-scene/generate.ts` n'est pas dans l'arbre).
//!
//! Constantes : ua = 149 597 870 700 m, G = 6,674 30e-11 (CODATA 2022, `pandora_sim::constants`), obliquité J2000 = 84 381,406 "
//! (IAU 2006, la valeur du reste du projet, `crates/navigation/src/orbit.rs`), GM du Soleil et état du Soleil : DE440 / DE441 du
//! jeu de données, par `pandora_data::initial_conditions` de la scène d'E1.1.
//!
//! Date de départ : 1980-01-01 00:00 TDB (nœud de la grille d'éphémérides), pas le 2026-01-01 du produit : à 1 an/s la scène de
//! mesure dure ~78 s, et l'horloge s'arrête en 2076 (D42) ; la campagne Q3 joue d'ordinaire un saut de date vers 1980, mais un
//! saut reconstruit le monde du jeu de données SANS la scène de charge. Partir de 1980 évite ce saut.

use std::f64::consts::PI;

use pandora_model::{
    CategoryId, Object, ObjectId, PropertyKey, Provenance, Quantity, StateVector, Unit, keys,
};
use pandora_sim::constants::{AU_M, GRAVITATIONAL_CONSTANT_M3_PER_KG_S2};
use pandora_world::world::SOLAR_SYSTEM_REGION;

/// Corps massifs de la scène de charge (ENF-26).
pub const MASSIVE_COUNT: usize = 300;
/// Masses-tests de la scène de charge (ENF-26).
pub const TEST_MASS_COUNT: usize = 10_000;
/// Dont la part de la ceinture principale ; le reste est de Kuiper.
pub const MAIN_BELT_TEST_MASSES: usize = 8_000;
/// 1980-01-01 00:00:00 TDB en secondes depuis J2000 TDB : (JD 2444239,5 - JD 2451545,0) x 86 400.
pub const T0_TDB_S: f64 = -631_195_200.0;
/// Graine du prototype (`bench-massive.json`, champ `seed`).
pub const SEED: u32 = 1_346_456_132;
/// Graine des corps massifs synthétiques (prototype : `seed ^ 0x9e3779b9`).
pub const MASSIVE_SEED: u32 = SEED ^ 0x9e37_79b9;
/// Premier identifiant des corps massifs synthétiques : au-dessus des corps de `data/` (0 à 25), sous les masses-tests.
pub const FIRST_SYNTHETIC_MASSIVE_ID: u64 = 1_000;

const GENERATOR: &str = "load-scene";
const GENERATOR_VERSION: u32 = 1;
const OBLIQUITY_J2000_RAD: f64 = 84_381.406 / 3600.0 * PI / 180.0;
const BELT_A_AU: (f64, f64) = (2.1, 3.3);
const KUIPER_A_AU: (f64, f64) = (30.0, 50.0);
const ECCENTRICITY_MAX: f64 = 0.2;
const INCLINATION_MAX_RAD: f64 = 15.0 * PI / 180.0;
const MASSIVE_MASS_KG: (f64, f64) = (1.0e17, 1.0e20);
const DENSITY_KG_PER_M3: f64 = 2_000.0;

/// Ce que `--load-scene` ajoute au monde du jeu de données : les corps massifs synthétiques, PUIS les masses-tests (l'ordre
/// que la région N-corps exige).
#[derive(Debug, Clone)]
pub struct LoadScene {
    pub synthetic_massive: usize,
    pub test_masses: usize,
    pub extras: Vec<(Object, StateVector)>,
}

/// mulberry32 (Tommy Ettinger, domaine public), le générateur du prototype : `f64` dans [0 ; 1[.
#[derive(Debug, Clone)]
struct Mulberry32(u32);

impl Mulberry32 {
    fn next_f64(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }

    fn uniform(&mut self, (lo, hi): (f64, f64)) -> f64 {
        lo + (hi - lo) * self.next_f64()
    }
}

/// Éléments d'une orbite héliocentrique (ecliptique J2000).
#[derive(Debug, Clone, Copy)]
struct Elements {
    a_m: f64,
    e: f64,
    i: f64,
    node: f64,
    arg_peri: f64,
    mean_anomaly: f64,
}

fn draw_elements(rng: &mut Mulberry32, a_au: (f64, f64)) -> Elements {
    Elements {
        a_m: rng.uniform(a_au) * AU_M,
        e: rng.uniform((0.0, ECCENTRICITY_MAX)),
        i: rng.uniform((0.0, INCLINATION_MAX_RAD)),
        node: rng.uniform((0.0, 2.0 * PI)),
        arg_peri: rng.uniform((0.0, 2.0 * PI)),
        mean_anomaly: rng.uniform((0.0, 2.0 * PI)),
    }
}

/// Équation de Kepler `E - e sin E = M` par Newton (e <= 0,2 : converge en quelques itérations).
fn eccentric_anomaly(mean: f64, e: f64) -> f64 {
    let mut big_e = mean + e * mean.sin();
    for _ in 0..50 {
        let step = (big_e - e * big_e.sin() - mean) / (1.0 - e * big_e.cos());
        big_e -= step;
        if step.abs() < 1e-14 {
            break;
        }
    }
    big_e
}

/// Rotation écliptique J2000 -> ICRF : autour de l'axe x, d'un angle égal à l'obliquité.
fn ecliptic_to_icrf(v: [f64; 3]) -> [f64; 3] {
    let (s, c) = OBLIQUITY_J2000_RAD.sin_cos();
    [v[0], c * v[1] - s * v[2], s * v[1] + c * v[2]]
}

/// État ICRF barycentrique d'une orbite képlérienne autour du Soleil (`sun`, GM `sun_gm`).
fn state_of(el: &Elements, sun_gm: f64, sun: &StateVector) -> StateVector {
    let big_e = eccentric_anomaly(el.mean_anomaly, el.e);
    let (sin_e, cos_e) = big_e.sin_cos();
    let root = (1.0 - el.e * el.e).sqrt();
    let r = el.a_m * (1.0 - el.e * cos_e);
    let pos = [el.a_m * (cos_e - el.e), el.a_m * root * sin_e];
    let speed = (sun_gm * el.a_m).sqrt() / r;
    let vel = [-speed * sin_e, speed * root * cos_e];
    let (so, co) = el.node.sin_cos();
    let (si, ci) = el.i.sin_cos();
    let (sw, cw) = el.arg_peri.sin_cos();
    let rotate = |p: [f64; 2]| {
        let (x1, y1) = (cw * p[0] - sw * p[1], sw * p[0] + cw * p[1]);
        let (y2, z2) = (ci * y1, si * y1);
        ecliptic_to_icrf([co * x1 - so * y2, so * x1 + co * y2, z2])
    };
    let (p, v) = (rotate(pos), rotate(vel));
    StateVector {
        position_m: [
            sun.position_m[0] + p[0],
            sun.position_m[1] + p[1],
            sun.position_m[2] + p[2],
        ],
        velocity_m_per_s: [
            sun.velocity_m_per_s[0] + v[0],
            sun.velocity_m_per_s[1] + v[1],
            sun.velocity_m_per_s[2] + v[2],
        ],
    }
}

fn generated(seed: u32) -> Provenance {
    Provenance::Generated {
        generator: GENERATOR.to_owned(),
        version: GENERATOR_VERSION,
        seed: u64::from(seed),
    }
}

fn quantity(value_si: f64, unit: Unit, seed: u32) -> Quantity {
    Quantity {
        value_si,
        unit,
        provenance: generated(seed),
    }
}

fn synthetic_massive(index: usize, gm: f64, radius_m: f64) -> Object {
    let id = ObjectId(FIRST_SYNTHETIC_MASSIVE_ID + index as u64);
    let mut properties = std::collections::BTreeMap::new();
    properties.insert(
        PropertyKey::new(keys::GM),
        quantity(gm, Unit::M3PerS2, MASSIVE_SEED),
    );
    properties.insert(
        PropertyKey::new(keys::RADIUS),
        quantity(radius_m, Unit::M, MASSIVE_SEED),
    );
    Object {
        id,
        category: CategoryId::new("asteroid"),
        name: format!("Load massive {index:03}"),
        horizons_id: None,
        region: SOLAR_SYSTEM_REGION,
        provenance: generated(MASSIVE_SEED),
        state_provenance: generated(MASSIVE_SEED),
        properties,
    }
}

fn synthetic_test_mass(index: usize) -> Object {
    Object {
        id: ObjectId(pandora_data::testmasses::FIRST_TESTMASS_OBJECT_ID + index as u64),
        category: CategoryId::new(pandora_data::testmasses::TEST_MASS_CATEGORY),
        name: format!("Load test mass {index:05}"),
        horizons_id: None,
        region: SOLAR_SYSTEM_REGION,
        provenance: generated(SEED),
        state_provenance: generated(SEED),
        properties: Default::default(),
    }
}

/// Construit la scène de charge : `real_massive` corps massifs existent déjà (jeu de données), `sun_gm_m3_per_s2` et `sun` sont le GM et
/// l'état barycentrique du Soleil à [`T0_TDB_S`]. Déterministe : mêmes entrées, mêmes octets.
///
/// # Errors
/// Plus de [`MASSIVE_COUNT`] corps massifs déjà là, ou GM du Soleil non fini ou négatif.
pub fn build(
    real_massive: usize,
    sun_gm_m3_per_s2: f64,
    sun: &StateVector,
) -> Result<LoadScene, String> {
    if real_massive > MASSIVE_COUNT {
        return Err(format!(
            "scène de charge : {real_massive} corps massifs réels, plus que les {MASSIVE_COUNT} demandés"
        ));
    }
    if !(sun_gm_m3_per_s2.is_finite() && sun_gm_m3_per_s2 > 0.0) {
        return Err("scène de charge : GM du Soleil invalide".to_owned());
    }
    let synthetic = MASSIVE_COUNT - real_massive;
    let mut extras = Vec::with_capacity(synthetic + TEST_MASS_COUNT);
    let mut rng = Mulberry32(MASSIVE_SEED);
    for index in 0..synthetic {
        let elements = draw_elements(&mut rng, BELT_A_AU);
        let (lo, hi) = (MASSIVE_MASS_KG.0.ln(), MASSIVE_MASS_KG.1.ln());
        let mass_kg = (lo + (hi - lo) * rng.next_f64()).exp();
        let radius_m = (3.0 * mass_kg / (4.0 * PI * DENSITY_KG_PER_M3)).cbrt();
        let gm = GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 * mass_kg;
        extras.push((
            synthetic_massive(index, gm, radius_m),
            state_of(&elements, sun_gm_m3_per_s2, sun),
        ));
    }
    let mut rng = Mulberry32(SEED);
    for index in 0..TEST_MASS_COUNT {
        let band = if index < MAIN_BELT_TEST_MASSES {
            BELT_A_AU
        } else {
            KUIPER_A_AU
        };
        let elements = draw_elements(&mut rng, band);
        extras.push((
            synthetic_test_mass(index),
            state_of(&elements, sun_gm_m3_per_s2, sun),
        ));
    }
    Ok(LoadScene {
        synthetic_massive: synthetic,
        test_masses: TEST_MASS_COUNT,
        extras,
    })
}

/// Scène de charge du jeu de données : le Soleil de `data/` à `t0_tdb_s` donne le GM et l'état auxquels s'ajoutent les orbites
/// synthétiques ; les corps massifs de `data/` comptent dans les [`MASSIVE_COUNT`].
///
/// # Errors
/// Données illisibles ou date hors plage ; voir [`build`].
pub fn for_dataset(
    root: &pandora_data::DataRoot,
    data: &pandora_data::DataSet,
    t0_tdb_s: f64,
) -> Result<LoadScene, String> {
    let init = pandora_data::initial_conditions(root, data, t0_tdb_s).map_err(|e| e.to_string())?;
    let (sun, sun_state) = init
        .objects
        .first()
        .ok_or("scène de charge : aucun corps")?;
    let sun_gm = sun
        .properties
        .get(&PropertyKey::new(keys::GM))
        .map_or(0.0, |q| q.value_si);
    build(init.objects.len(), sun_gm, sun_state)
}

/// (corps massifs, masses-tests) réellement présents dans le monde construit : tout objet qui n'est pas une masse-test est massif.
pub fn count_in(world: &pandora_world::World) -> (usize, usize) {
    let test_masses = world
        .objects()
        .iter()
        .filter(|o| o.category.0 == pandora_data::testmasses::TEST_MASS_CATEGORY)
        .count();
    (world.objects().iter().count() - test_masses, test_masses)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SUN_GM: f64 = 1.327_124_400_412_794_7e20;
    const SUN: StateVector = StateVector {
        position_m: [1.0e8, -2.0e8, 3.0e7],
        velocity_m_per_s: [1.0, 2.0, -0.5],
    };

    fn scene() -> LoadScene {
        build(14, SUN_GM, &SUN).expect("scène")
    }

    #[test]
    fn counts_reach_the_load_scene_targets() {
        let s = scene();
        assert_eq!(s.synthetic_massive, 286);
        assert_eq!(14 + s.synthetic_massive, MASSIVE_COUNT);
        assert_eq!(s.test_masses, TEST_MASS_COUNT);
        assert_eq!(s.extras.len(), 286 + 10_000);
        // Les corps massifs d'abord, puis les masses-tests (ordre exigé par la région).
        assert!(
            s.extras[..286]
                .iter()
                .all(|(o, _)| o.category.0 == "asteroid")
        );
        assert!(
            s.extras[286..]
                .iter()
                .all(|(o, _)| o.category.0 == "test_mass")
        );
    }

    #[test]
    fn ids_are_unique_and_in_their_ranges() {
        let s = scene();
        let mut ids: Vec<u64> = s.extras.iter().map(|(o, _)| o.id.0).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), s.extras.len());
        for (o, _) in &s.extras[..286] {
            assert!((14..pandora_data::testmasses::FIRST_TESTMASS_OBJECT_ID).contains(&o.id.0));
        }
        for (o, _) in &s.extras[286..] {
            assert!(
                (pandora_data::testmasses::FIRST_TESTMASS_OBJECT_ID
                    ..pandora_data::FIRST_RUNTIME_OBJECT_ID)
                    .contains(&o.id.0)
            );
        }
    }

    #[test]
    fn the_scene_is_deterministic() {
        let (a, b) = (scene(), scene());
        assert_eq!(a.extras.len(), b.extras.len());
        for ((oa, sa), (ob, sb)) in a.extras.iter().zip(&b.extras) {
            assert_eq!((oa, sa), (ob, sb));
        }
    }

    #[test]
    fn orbits_stay_in_the_documented_ranges() {
        let s = scene();
        for (index, (_, state)) in s.extras[286..].iter().enumerate() {
            let rel = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
            let r = rel(state.position_m, SUN.position_m);
            let v = rel(state.velocity_m_per_s, SUN.velocity_m_per_s);
            let (r_n, v2) = (
                r.iter().map(|x| x * x).sum::<f64>().sqrt(),
                v.iter().map(|x| x * x).sum::<f64>(),
            );
            // Énergie képlérienne : a = 1 / (2/r - v^2/mu).
            let a_au = 1.0 / (2.0 / r_n - v2 / SUN_GM) / AU_M;
            let (lo, hi) = if index < MAIN_BELT_TEST_MASSES {
                BELT_A_AU
            } else {
                KUIPER_A_AU
            };
            assert!(
                (lo - 1e-9..=hi + 1e-9).contains(&a_au),
                "masse-test {index} : a = {a_au} ua"
            );
            // Inclinaison sur l'écliptique J2000 : moment cinétique tourné en retour vers l'écliptique.
            let h = [
                r[1] * v[2] - r[2] * v[1],
                r[2] * v[0] - r[0] * v[2],
                r[0] * v[1] - r[1] * v[0],
            ];
            let (s_e, c_e) = OBLIQUITY_J2000_RAD.sin_cos();
            let h_ecl_z = -s_e * h[1] + c_e * h[2];
            let h_n = h.iter().map(|x| x * x).sum::<f64>().sqrt();
            let incl = (h_ecl_z / h_n).acos();
            assert!(incl <= INCLINATION_MAX_RAD + 1e-9, "i = {incl} rad");
        }
    }

    #[test]
    fn massive_bodies_have_a_consistent_gm_and_radius() {
        let s = scene();
        for (o, _) in &s.extras[..286] {
            let gm = o.properties[&PropertyKey::new(keys::GM)].value_si;
            let radius = o.properties[&PropertyKey::new(keys::RADIUS)].value_si;
            let mass = gm / GRAVITATIONAL_CONSTANT_M3_PER_KG_S2;
            assert!((MASSIVE_MASS_KG.0 * 0.999..=MASSIVE_MASS_KG.1 * 1.001).contains(&mass));
            let density = mass / (4.0 / 3.0 * PI * radius.powi(3));
            assert!((density - DENSITY_KG_PER_M3).abs() < 1e-6 * DENSITY_KG_PER_M3);
        }
    }

    #[test]
    fn t0_is_the_1980_grid_node() {
        // JD 2444239,5 = 1980-01-01 00:00 TDB ; JD 2451545,0 = J2000.
        assert_eq!(T0_TDB_S, (2_444_239.5 - 2_451_545.0) * 86_400.0);
        const { assert!(T0_TDB_S >= pandora_data::T0_MIN_TDB_S) };
        assert_eq!(
            (T0_TDB_S - pandora_data::T0_MIN_TDB_S).rem_euclid(86_400.0),
            0.0
        );
    }

    #[test]
    fn refuses_an_inconsistent_input() {
        assert!(build(MASSIVE_COUNT + 1, SUN_GM, &SUN).is_err());
        assert!(build(14, f64::NAN, &SUN).is_err());
        assert!(build(14, -1.0, &SUN).is_err());
    }
}
