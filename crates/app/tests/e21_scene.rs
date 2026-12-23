//! Banc d'entrée d'E2.1 (CA-169) : `--e21-scene` pose les astres du § 5 de la spec 005 dans le monde du PRODUIT (26 corps,
//! sous-systèmes, jeu complet de masses-tests). Contrôles : décomptes, orbites osculatrices contre les éléments demandés, et
//! un an d'avance sans événement parasite (collision, dissolution de sous-système).

#![allow(clippy::disallowed_methods)] // hors chemin déterministe (clippy.toml)

mod support;

use std::f64::consts::{PI, TAU};
use std::sync::Arc;

use pandora_app::e21_scene::{
    self, Centre, E21Variant, OBLIQUITY_RAD, T0_TDB_S, astres, expected_massive, object_id,
};
use pandora_app::load_scene;
use pandora_data::testmasses::{TestMassSet, load_index_of};
use pandora_model::{ObjectId, PropertyKey, RegionId, keys};
use pandora_sim::constants::{AU_M, DAY_S, GRAVITATIONAL_CONSTANT_M3_PER_KG_S2, JULIAN_YEAR_S};
use pandora_sim::kepler::{ConicElements, elements_from_state};
use pandora_world::{SnapshotPolicy, SolarBuild, World, WorldConfig};
use support::Fixture;

const REGION_0: RegionId = RegionId(0);
const TEST_MASSES: usize = 10_000;

/// Le monde que `ProductSource::new` construit avec `--e21-scene`, jeu complet exigé.
fn product_world(fx: &Fixture) -> World {
    let index = load_index_of(&fx.root, &fx.data.sources, TestMassSet::Full)
        .expect("jeu complet data/testmasses/full/ requis");
    let build = SolarBuild {
        root: &fx.root,
        ds: &fx.data,
        test_masses: Some(Arc::new(index)),
        origin: pandora_model::galactic::solar_system_origin(),
        cfg: WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads: std::thread::available_parallelism().map_or(1, usize::from),
        },
    };
    World::new_solar(Arc::clone(&fx.registries), &build, T0_TDB_S, &mut |_| {}).expect("monde")
}

fn gm(world: &World, id: ObjectId) -> f64 {
    world.objects().get(id).expect("objet").properties[&PropertyKey::new(keys::GM)].value_si
}

/// Éléments osculateurs de `id` autour de `centre`, dans l'écliptique J2000 du placement.
fn elements(world: &World, id: ObjectId, centre: ObjectId) -> ConicElements {
    let t = world.time_tdb_s();
    let body = world.local_state_of(id, t).expect("état");
    let base = world.local_state_of(centre, t).expect("centre");
    let (s, c) = OBLIQUITY_RAD.sin_cos();
    let back = |v: [f64; 3]| [v[0], c * v[1] + s * v[2], -s * v[1] + c * v[2]];
    let rel = |a: [f64; 3], b: [f64; 3]| back(std::array::from_fn(|k| a[k] - b[k]));
    elements_from_state(
        rel(body.position_m, base.position_m),
        rel(body.velocity_m_per_s, base.velocity_m_per_s),
        gm(world, centre) + gm(world, id),
        t,
    )
    .expect("orbite liée")
}

fn angle_gap(a: f64, b: f64) -> f64 {
    ((a - b + PI).rem_euclid(TAU) - PI).abs()
}

fn centre_id(centre: Centre) -> ObjectId {
    match centre {
        Centre::Sun => ObjectId(0),
        Centre::StarA => object_id(0),
    }
}

fn check_counts(fx: &Fixture, world: &World, variant: E21Variant, t: f64) {
    let massive = expected_massive(variant);
    assert_eq!(
        load_scene::count_in(world),
        (massive, TEST_MASSES),
        "chargés"
    );
    let frame = fx.frame_of(world, t);
    assert_eq!(frame.objects.len(), massive, "corps massifs publiés");
    assert_eq!(frame.test_mass_positions.len(), TEST_MASSES);
}

fn check_placed(world: &World, variant: E21Variant) {
    for (index, astre) in astres(variant).iter().enumerate() {
        let object = world.objects().get(object_id(index)).expect("astre");
        assert_eq!(object.name, astre.name);
        // GM = G m pour la masse de la spec (étoile saisie en M☉ : GM = M GM☉ nominal).
        let expected_gm = GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 * astre.mass_kg();
        assert!((gm(world, object_id(index)) / expected_gm - 1.0).abs() < 1e-12);
        let el = elements(world, object_id(index), centre_id(astre.centre));
        let name = astre.name;
        assert!(
            (el.a_m / (astre.a_au * AU_M) - 1.0).abs() < 1e-9,
            "{name} a = {}",
            el.a_m / AU_M
        );
        assert!(el.e < 1e-8, "{name} e = {}", el.e);
        assert!(el.i_rad < 1e-8, "{name} i = {} rad", el.i_rad);
        // Cercle dans le plan de référence : seule la longitude moyenne Ω + ω + M a un sens (creation-astres.md § 4).
        let longitude = el.raan_rad + el.arg_periapsis_rad + el.mean_anomaly_at_epoch_rad;
        assert!(
            angle_gap(longitude, astre.mean_anomaly_rad()) < 1e-6,
            "{name} longitude = {longitude}"
        );
    }
}

/// Un an d'avance : aucun événement de plus que les poses (le monde journalise collisions et dissolutions), tous les corps
/// présents, les 5 sous-systèmes de lunes vivants, chaque planète encore liée à A.
fn check_one_year(fx: &Fixture, world: &mut World, variant: E21Variant) {
    let created = astres(variant).len();
    let systems = world.live_subsystems(REGION_0).expect("région");
    assert_eq!(systems, 5, "sous-systèmes au départ");
    let end = T0_TDB_S + JULIAN_YEAR_S;
    while world.time_tdb_s() < end {
        let next = end.min(world.time_tdb_s() + 32.0 * DAY_S);
        let report = world.advance_to(next).expect("avance");
        assert!(report.applied.is_empty() && report.skipped.is_empty());
    }
    assert_eq!(world.event_log().len(), created, "événement parasite");
    assert_eq!(
        world.live_subsystems(REGION_0),
        Some(systems),
        "dissolution"
    );
    check_counts(fx, world, variant, end);
    for (index, astre) in astres(variant).iter().enumerate().skip(2) {
        let el = elements(world, object_id(index), object_id(0));
        assert!(
            (el.a_m / (astre.a_au * AU_M) - 1.0).abs() < 0.05,
            "{} a = {} au après 1 an",
            astre.name,
            el.a_m / AU_M
        );
    }
}

fn run(variant: E21Variant) {
    let fx = Fixture::load();
    let mut world = product_world(&fx);
    let created = e21_scene::place(&mut world, variant).expect("scène");
    assert_eq!(created, astres(variant).len());
    assert_eq!(
        world.time_tdb_s(),
        T0_TDB_S,
        "les poses n'avancent pas le temps"
    );
    assert_eq!(world.event_log().len(), created);
    check_counts(&fx, &world, variant, T0_TDB_S);
    check_placed(&world, variant);
    check_one_year(&fx, &mut world, variant);
}

#[test]
fn the_reference_scene_has_36_massive_bodies_on_the_requested_orbits_and_runs_a_year() {
    run(E21Variant::Reference);
}

#[test]
fn the_tight_variant_adds_the_close_planet_and_runs_a_year() {
    run(E21Variant::Tight);
}

#[test]
fn a_world_that_already_has_created_bodies_is_refused() {
    let fx = Fixture::load();
    let mut world = product_world(&fx);
    e21_scene::place(&mut world, E21Variant::Reference).expect("première pose");
    assert!(e21_scene::place(&mut world, E21Variant::Reference).is_err());
}
