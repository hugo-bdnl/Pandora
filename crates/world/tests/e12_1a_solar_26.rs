//! Lot 1a d'E1.2 : le monde du produit charge et expose les 26 corps massifs (EF-02, ADR-0029), sur les données réelles.
//!
//! Tant que les sous-systèmes (lots 1c, 1d) ne sont pas branchés, la région N-corps intègre les 26 corps dans **un seul
//! bloc**, c'est-à-dire l'état de repli de la dissolution d'ADR-0029 § 4 (planètes et lunes absolues `B + rho`, GM conservés,
//! barycentres sans objet hors de la région). Ce test pose ce contrat : chaque corps est dans le magasin et dans la région, à
//! son état de construction, et la marche donne aux lunes une position cohérente avec leur orbite.

mod support;

use std::path::{Path, PathBuf};

use pandora_data::{DataRoot, DataSet, load, locate_root};
use pandora_model::ObjectId;
use pandora_model::galactic::solar_system_origin;
use pandora_sim::constants::DAY_S;
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{SolarBuild, World, WorldConfig, solar_initial_conditions};

/// 2026-01-01 00:00 TDB : T0 de la scène de référence (`product.rs::DEFAULT_T0_TDB_S`).
const T0_2026: f64 = 820_497_600.0;

fn real() -> (DataRoot, DataSet) {
    let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = locate_root(Some(&dir), Path::new(".")).expect("racine des données");
    let ds = load(&root).expect("chargement");
    (root, ds)
}

fn build(root: &DataRoot, ds: &DataSet, t0: f64) -> World {
    let solar = SolarBuild {
        root,
        ds,
        test_masses: None,
        origin: solar_system_origin(),
        cfg: WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads: 1,
        },
    };
    World::new_solar_with_categories(support::product_registry(), &solar, t0, &mut |_| {})
        .expect("monde à 26 corps")
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

#[test]
fn the_world_holds_the_26_massive_bodies_at_their_construction_state() {
    let (root, ds) = real();
    let world = build(&root, &ds, T0_2026);
    assert_eq!(world.objects().iter().count(), 26);
    assert_eq!(world.regions().len(), 1);
    let init = solar_initial_conditions(&root, &ds, None, T0_2026, 1, &mut |_| {}).unwrap();
    assert_eq!(init.objects.len(), 26);
    for (object, state) in &init.objects {
        let selected = world
            .state_of(object.id)
            .unwrap_or_else(|| panic!("{} : pas d'état", object.name));
        assert_eq!(
            selected.local, *state,
            "{} : l'état de la région à T0 est celui de la construction",
            object.name
        );
    }
    // Aucun barycentre n'est un objet : les numéros Horizons 4 à 9 ne désignent aucun objet du magasin.
    assert!(world.objects().iter().all(|o| !matches!(
        o.horizons_id.as_deref(),
        Some("4" | "5" | "6" | "7" | "8" | "9")
    )));
    // Les planètes gardent les identifiants des barycentres d'E1.1 (5 à 10), les lunes ont 14 à 25.
    let name = |id: u64| world.objects().get(ObjectId(id)).unwrap().name.clone();
    assert_eq!(
        [name(5), name(6), name(10), name(14), name(25)],
        ["Mars", "Jupiter", "Pluto", "Io", "Charon"]
    );
}

#[test]
fn moons_move_on_their_orbits_while_the_world_advances_and_the_construction_is_deterministic() {
    let (root, ds) = real();
    let mut a = build(&root, &ds, T0_2026);
    let b = build(&root, &ds, T0_2026);
    assert_eq!(a.state_hash(), b.state_hash());
    let separation = |w: &World, moon: u64, planet: u64| {
        let m = w.state_of(ObjectId(moon)).unwrap().local.position_m;
        let p = w.state_of(ObjectId(planet)).unwrap().local.position_m;
        distance(m, p)
    };
    // (lune, planète) : Io, Titan, Charon. Les orbites sont celles des données (distance de T0, excentricités <= 0,03) :
    // aucune valeur n'est recopiée ici.
    let orbits = [(14, 6), (18, 7), (25, 10)];
    let before: Vec<f64> = orbits.iter().map(|(m, p)| separation(&a, *m, *p)).collect();
    a.advance_to(T0_2026 + 5.0 * DAY_S)
        .expect("avance de 5 jours");
    for ((moon, planet), d0) in orbits.iter().zip(before) {
        let d = separation(&a, *moon, *planet);
        println!("lune {moon} : {d0:.4e} m -> {d:.4e} m");
        assert!(
            d > 0.9 * d0 && d < 1.1 * d0,
            "lune {moon} : distance {d} m hors de l'orbite de départ ({d0} m)"
        );
        assert_ne!(d, d0, "lune {moon} n'a pas bougé");
    }
    let mut b = b;
    b.advance_to(T0_2026 + 5.0 * DAY_S).unwrap();
    assert_eq!(a.state_hash(), b.state_hash(), "déterminisme (D7)");
}

#[test]
fn a_jump_to_each_t0_of_ca101_equals_a_direct_construction_and_a_rewind_is_bit_exact() {
    let (root, ds) = real();
    // 1976-01-01, 2026-01-01, 2076-12-30 (JD 2442778,5 ; 2461041,5 ; 2479667,5).
    let t0s = [-757_425_600.0, T0_2026, 2_429_784_000.0];
    let mut world = build(&root, &ds, t0s[1]);
    for t0 in t0s {
        world.jump_to(&root, &ds, t0).expect("saut");
        let direct = build(&root, &ds, t0);
        assert_eq!(world.objects().iter().count(), 26, "t0 = {t0}");
        assert_eq!(world.state_hash(), direct.state_hash(), "t0 = {t0}");
    }
    // Retour arrière : après 20 jours, revenir à +5 jours redonne le monde de +5 jours, bit à bit (EF-08).
    let mut a = build(&root, &ds, T0_2026);
    a.advance_to(T0_2026 + 5.0 * DAY_S).unwrap();
    let at_5_days = a.state_hash();
    a.advance_to(T0_2026 + 20.0 * DAY_S).unwrap();
    a.rewind_to(T0_2026 + 5.0 * DAY_S).expect("retour arrière");
    assert_eq!(a.state_hash(), at_5_days);
}
