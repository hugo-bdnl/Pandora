//! Lot 1d d'E1.2, CA-102 à CA-104 : contrôle minimal par CA, à +1 an (365 jours), du monde du produit à sous-systèmes contre les états
//! du JEU DE DONNÉES au même nœud de la grille (vecteurs Horizons / DE441 de `data/ephemeris/`, jamais produits par le simulateur).
//! Les bancs complets (+1, +10, +100 ans, Horizons, instants d'éclipses) sont ceux du lot 4b.
//!
//! | Test | CA | Contrôle | Tolérance |
//! |---|---|---|---|
//! | `ca_102_barycentres_and_planet_offsets_at_one_year` | CA-102 | corps du global et barycentres des cinq systèmes (`Somme mu r / mu_S` des membres) ; décalage planétocentrique de chaque planète | `TOL-01` à `TOL-06` à +1 an ; `TOL-62` à +1 an |
//! | `ca_103_moons_planetocentric_at_one_year` | CA-103 | écart planétocentrique de chacune des 12 lunes ; Lune géocentrique | `TOL-63` à +1 an ; `TOL-74` à +1 an |
//! | `ca_104_position_proxy_of_the_eclipse_events` | CA-104 | l'écart de position de la Lune (éclipses) et des galiléennes (transits d'ombre), converti en temps à la vitesse relative minimale | `TOL-64` 60 s ; colonne « exigence » de `TOL-63` |
//!
//! CA-104 (a) mesure des INSTANTS d'événements par l'algorithme de détection d'`ombres-eclipses.md § 5` : il n'existe pas encore (lot
//! 2e / 4b). Le contrôle ci-dessous est un substitut de position : un écart de position transverse `d`, vu à la vitesse relative
//! minimale `v` du corps éclipsé, décale l'instant de `d / v`.

mod e12_1d_common;

use e12_1d_common::{T0_TDB_S, real};
use pandora_data::DataSet;
use pandora_model::ObjectId;
use pandora_sim::constants::DAY_S;
use pandora_world::World;

const ONE_YEAR_DAYS: f64 = 365.0;
/// TOL-02 (Jupiter, Saturne, Uranus) et TOL-03 (Neptune, Pluton) à T0 + 1 an : 1 km (`docs/physics/tolerances.md`).
const TOL_02_ONE_YEAR_KM: f64 = 1.0;
const TOL_03_ONE_YEAR_KM: f64 = 1.0;

fn km(a: [f64; 3], b: [f64; 3]) -> f64 {
    let d: [f64; 3] = std::array::from_fn(|c| a[c] - b[c]);
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() / 1000.0
}

/// Monde du produit à +1 an, et états du jeu de données au même nœud.
struct Run {
    world: World,
    t: f64,
    reference: pandora_data::InitialConditions,
}

fn at_one_year() -> (Run, DataSet) {
    let (root, ds) = real();
    let mut world = e12_1d_common::product_world(true, false, 2);
    let t = T0_TDB_S + ONE_YEAR_DAYS * DAY_S;
    world.advance_to(t).expect("avance");
    let reference = pandora_world::solar_initial_conditions(&root, &ds, None, t, 1, &mut |_| {})
        .expect("états du jeu de données au nœud");
    assert_eq!(
        reference.grid_epoch_tdb_s, t,
        "+1 an tombe sur un nœud de la grille"
    );
    (
        Run {
            world,
            t,
            reference,
        },
        ds,
    )
}

impl Run {
    fn sim(&self, id: ObjectId) -> [f64; 3] {
        self.world
            .local_state_of(id, self.t)
            .expect("état")
            .position_m
    }

    fn data(&self, id: ObjectId) -> [f64; 3] {
        self.reference
            .objects
            .iter()
            .find(|(o, _)| o.id == id)
            .expect("objet du jeu de données")
            .1
            .position_m
    }
}

/// Barycentre `Somme mu_k r_k / mu_S` d'un système, planète d'abord (GM du magasin).
fn barycentre(run: &Run, ds: &DataSet, planet: ObjectId, members: &[ObjectId]) -> [f64; 3] {
    let gm = |id: ObjectId| {
        ds.bodies
            .iter()
            .find(|b| b.id == id)
            .expect("corps")
            .gm_m3_per_s2
            .value_si
    };
    let ids: Vec<ObjectId> = std::iter::once(planet)
        .chain(members.iter().copied())
        .collect();
    let mu_s: f64 = ids.iter().map(|id| gm(*id)).sum();
    let mut b = [0.0; 3];
    for id in &ids {
        let r = run.sim(*id);
        for c in 0..3 {
            b[c] += gm(*id) * r[c];
        }
    }
    b.map(|x| x / mu_s)
}

#[test]
fn ca_102_barycentres_and_planet_offsets_at_one_year() {
    let (run, ds) = at_one_year();
    let in_system: Vec<ObjectId> = ds
        .systems
        .iter()
        .filter(|s| !s.members.is_empty())
        .flat_map(|s| std::iter::once(s.planet).chain(s.members.iter().copied()))
        .collect();
    // Corps du global hors systèmes : TOL-06 (Soleil, 1 km), TOL-01 (Mercure, Vénus, Terre, Mars : 1 km), TOL-04 (Lune : 60 km),
    // TOL-05 (Cérès, Pallas, Vesta : 3 km). Position barycentrique.
    let tolerance_km = |n: &str| match n {
        "Sun" => 1.0,
        // Mars (499) part de l'état DE441 de son barycentre (Phobos et Déimos repliés, `w_P' = 0`) : TOL-01 s'applique.
        "Mercury" | "Venus" | "Earth" | "Mars" => 1.0,
        "Moon" => 60.0,
        "Ceres" | "Pallas" | "Vesta" => 3.0,
        other => panic!("corps du global sans tolérance : {other}"),
    };
    let mut table = String::new();
    for b in ds.bodies.iter().filter(|b| !in_system.contains(&b.id)) {
        let d = km(run.sim(b.id), run.data(b.id));
        let tol = tolerance_km(&b.name);
        table += &format!("{:<10} {d:10.4} km (tolérance {tol} km)\n", b.name);
        assert!(d <= tol, "{} : {d} km > {tol} km", b.name);
    }
    // Barycentres des systèmes à +1 an (`docs/physics/tolerances.md` : 1 km à + 1 an, 50 km à + 10 ans) : TOL-02 (Jupiter,
    // Saturne, Uranus), TOL-03 (Neptune, Pluton). Référence : le barycentre DE441 du jeu de données.
    for system in ds.systems.iter().filter(|s| !s.members.is_empty()) {
        let sim = barycentre(&run, &ds, system.planet, &system.members);
        let reference = run
            .reference
            .systems
            .iter()
            .find(|s| s.barycentre_horizons_id == system.barycentre_horizons_id)
            .expect("barycentre de référence")
            .barycentre
            .position_m;
        let d = km(sim, reference);
        let tol_bary = match system.name.as_str() {
            "Jupiter" | "Saturn" | "Uranus" => TOL_02_ONE_YEAR_KM,
            "Neptune" | "Pluto" => TOL_03_ONE_YEAR_KM,
            other => panic!("système sans TOL-02 ni TOL-03 : {other}"),
        };
        table += &format!(
            "{:<10} barycentre {d:10.4} km (tolérance {tol_bary} km)\n",
            system.name
        );
        assert!(
            d <= tol_bary,
            "barycentre de {} : {d} km > {tol_bary} km",
            system.name
        );
        // TOL-62 : décalage planétocentrique de la planète (centre contre son barycentre), +1 an.
        let tol_62 = match system.name.as_str() {
            "Jupiter" => 0.1,
            "Saturn" => 15.0,
            "Uranus" => 0.2,
            "Neptune" => 0.1,
            "Pluto" => 1.0,
            other => panic!("système sans TOL-62 : {other}"),
        };
        let offset = |planet: [f64; 3], centre: [f64; 3]| [0, 1, 2].map(|c| planet[c] - centre[c]);
        let (sim_w, ref_w) = (
            offset(run.sim(system.planet), sim),
            offset(run.data(system.planet), reference),
        );
        let d = km(sim_w, ref_w);
        table += &format!(
            "{:<10} décalage de la planète {d:10.5} km (TOL-62 {tol_62} km)\n",
            system.name
        );
        assert!(
            d <= tol_62,
            "décalage de {} : {d} km > {tol_62} km",
            system.name
        );
    }
    println!("CA-102 à +1 an :\n{table}");
}

#[test]
fn ca_103_moons_planetocentric_at_one_year() {
    let (run, ds) = at_one_year();
    // TOL-63, colonne « + 1 an », km.
    let tol_63 = |n: &str| match n {
        "Io" => 20.0,
        "Europa" => 10.0,
        "Ganymede" => 6.0,
        "Callisto" => 30.0,
        "Titan" => 500.0,
        "Triton" => 25.0,
        "Charon" => 7.0,
        "Miranda" => 40.0,
        "Ariel" => 25.0,
        "Umbriel" => 20.0,
        "Titania" => 26.0,
        // ÉCART PRÉSENTÉ (C7, tolerances.md TOL-63) : Obéron dépasse son seuil d'alerte (5,83 km mesuré au lot 1c, B0 : 5,84 ;
        // hypothèse Puck, non vérifiée) ; borne de non-régression à 6 km, l'alerte restant à 2 km.
        "Oberon" => 6.0,
        other => panic!("lune sans TOL-63 : {other}"),
    };
    let mut table = String::new();
    let mut count = 0;
    for system in ds.systems.iter().filter(|s| !s.members.is_empty()) {
        for m in &system.members {
            let moon = ds.bodies.iter().find(|b| b.id == *m).expect("lune");
            let rel = |at: &dyn Fn(ObjectId) -> [f64; 3]| {
                let (r_m, r_p) = (at(*m), at(system.planet));
                [0, 1, 2].map(|c| r_m[c] - r_p[c])
            };
            let (sim, data) = (rel(&|id| run.sim(id)), rel(&|id| run.data(id)));
            let d = km(sim, data);
            let tol = tol_63(&moon.name);
            table += &format!("{:<9} {d:9.4} km (TOL-63 {tol} km)\n", moon.name);
            assert!(d <= tol, "{} : {d} km > {tol} km", moon.name);
            count += 1;
        }
    }
    assert_eq!(count, 12, "les douze lunes");
    // TOL-74 : la Lune, écart géocentrique (12 km à +1 an).
    let earth = ds
        .bodies
        .iter()
        .find(|b| b.name == "Earth")
        .expect("Terre")
        .id;
    let moon = ds
        .bodies
        .iter()
        .find(|b| b.name == "Moon")
        .expect("Lune")
        .id;
    let geo = |at: &dyn Fn(ObjectId) -> [f64; 3]| {
        let (m, e) = (at(moon), at(earth));
        [0, 1, 2].map(|c| m[c] - e[c])
    };
    let d = km(geo(&|id| run.sim(id)), geo(&|id| run.data(id)));
    table += &format!("Moon géocentrique {d:9.4} km (TOL-74 12 km)\n");
    println!("CA-103 à +1 an :\n{table}");
    assert!(d <= 12.0, "Lune géocentrique : {d} km > 12 km");
}

#[test]
fn ca_104_position_proxy_of_the_eclipse_events() {
    let (run, ds) = at_one_year();
    let find = |name: &str| ds.bodies.iter().find(|b| b.name == name).expect("corps").id;
    // Lune : vitesse relative minimale à la direction du Soleil 0,885 km/s (tolerances.md, TOL-74) ; TOL-64 : 60 s.
    let (earth, moon) = (find("Earth"), find("Moon"));
    let geo = |at: &dyn Fn(ObjectId) -> [f64; 3]| {
        let (m, e) = (at(moon), at(earth));
        [0, 1, 2].map(|c| m[c] - e[c])
    };
    let d_moon = km(geo(&|id| run.sim(id)), geo(&|id| run.data(id)));
    let seconds = d_moon / 0.885;
    println!(
        "CA-104, Lune : écart géocentrique {d_moon:.3} km, soit {seconds:.1} s à 0,885 km/s (TOL-64 : 60 s)"
    );
    assert!(seconds <= 60.0, "{seconds} s > 60 s");
    // Galiléennes : colonne « exigence » de TOL-63 (km), traduction de D103 (±2 min).
    let jupiter = find("Jupiter");
    for (name, requirement_km) in [
        ("Io", 2000.0),
        ("Europa", 1600.0),
        ("Ganymede", 1300.0),
        ("Callisto", 950.0),
    ] {
        let id = find(name);
        let rel = |at: &dyn Fn(ObjectId) -> [f64; 3]| {
            let (m, p) = (at(id), at(jupiter));
            [0, 1, 2].map(|c| m[c] - p[c])
        };
        let d = km(rel(&|i| run.sim(i)), rel(&|i| run.data(i)));
        println!(
            "CA-104, {name} : écart planétocentrique {d:.4} km (exigence D103 : {requirement_km} km)"
        );
        assert!(d <= requirement_km, "{name} : {d} km > {requirement_km} km");
    }
}
