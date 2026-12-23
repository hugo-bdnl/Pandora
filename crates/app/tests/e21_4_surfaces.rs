//! Lot 4 d'E2.1, côté application : la chaîne `create-body` -> monde -> pont -> générateur.
//!
//! | Test | Critère |
//! |---|---|
//! | `ca197_the_surface_is_bit_identical_after_save_and_reload_and_no_pixel_is_saved` | CA-197, ENF-23 |
//! | `ca197_the_area_weighted_reflectance_is_the_bond_albedo` | CA-197 |
//! | `payload_seed_and_frozen_temperature` | ADR-0032 point 5 |
//! | `twenty_planets_stay_within_the_memory_budget` | budget vidéo |
//! | `a_new_planet_has_its_surface_within_half_a_second` (`#[ignore]`, mesure) | D151 |
//! | `dump_capture_maps` (`#[ignore]`, `PANDORA_E21_4_MAPS`) | cartes des captures de CA-198 |

#![allow(clippy::disallowed_methods)]

mod support;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pandora_app::bridge::{ShapeTable, bridge};
use pandora_app::surfaces::{
    MEMORY_BUDGET_BYTES, SurfaceBody, SurfaceManager, SurfaceSink, image_of, memory_bytes,
    plan_faces,
};
use pandora_content::creator::{SURFACE_GENERATOR_ID, SURFACE_VERSION, default_surface_seed};
use pandora_coords::glam::DVec3;
use pandora_coords::{CameraView, UniversePos};
use pandora_events::EventKind;
use pandora_model::{PropertyKey, Provenance, RenderHint};
use pandora_procgen::surface::{
    self as generator, SurfaceClass, SurfaceParams, decode, generate_surface,
    texel_solid_angle_weight,
};
use pandora_render::markers::apparent_diameter_px;
use pandora_render::planet::surface::{SurfaceImage, albedo_terms};
use pandora_scenario::Settings;
use pandora_world::{GameMeta, World};
use support::{Fixture, SUN};

const AU_M: f64 = 149_597_870_700.0;
const EARTH_KG: f64 = 5.9722e24;

#[test]
fn the_content_and_the_generator_agree_on_the_identifier_and_version() {
    assert_eq!(SURFACE_GENERATOR_ID, generator::SURFACE_GENERATOR_ID);
    assert_eq!(SURFACE_VERSION, generator::SURFACE_VERSION_CURRENT);
    assert!(generator::is_supported(
        SURFACE_GENERATOR_ID,
        SURFACE_VERSION
    ));
}

/// Planète de `create-body` sur une orbite circulaire autour du Soleil.
fn planet(
    name: &str,
    ice: f64,
    gas: f64,
    distance_au: f64,
    seed: Option<u64>,
) -> serde_json::Value {
    let mut payload = serde_json::json!({
        "object": 0, "region": 0, "name": name, "body": "planet", "mass_kg": EARTH_KG,
        "ice_fraction": ice, "gas_fraction": gas,
        "trajectory": { "frame": "orbital", "center": { "body": SUN.0 }, "plane": "ecliptic_j2000",
            "elements": { "semi_major_axis_m": distance_au * AU_M, "eccentricity": 0.0, "inclination_rad": 0.0,
                "ascending_node_rad": 0.0, "arg_periapsis_rad": 0.0, "mean_anomaly_rad": 1.0 } }
    });
    if let Some(seed) = seed {
        payload["surface_seed"] = seed.into();
    }
    payload
}

fn create(world: &mut World, payload: serde_json::Value) {
    let at = world.time_tdb_s();
    world
        .submit(EventKind("create-body".to_owned()), at, payload)
        .expect("create-body");
    world.advance_to(at + 60.0).expect("avance");
}

fn surfaces_of(fx: &Fixture, world: &World) -> Vec<SurfaceBody> {
    let frame = fx.frame_of(world, world.time_tdb_s());
    bridge(&frame, &ShapeTable::default()).surfaces
}

fn game_meta() -> GameMeta {
    GameMeta {
        app_version: "0.0.0-test".to_owned(),
        build_id: "test-build".to_owned(),
        settings: Settings {
            solar_1pn: true,
            warp_s_per_s: 86_400.0,
            paused: true,
        },
        view: None,
    }
}

#[test]
fn ca197_the_surface_is_bit_identical_after_save_and_reload_and_no_pixel_is_saved() {
    let fx = Fixture::load();
    let mut world = fx.world(false);
    let size_before =
        pandora_scenario::save::to_bytes(&world.to_game(&game_meta()).expect("partie"))
            .expect("octets")
            .len();
    create(&mut world, planet("Roc", 0.02, 0.0, 1.3, Some(11)));
    create(&mut world, planet("Glace", 0.5, 0.0, 3.0, Some(u64::MAX)));
    create(&mut world, planet("Gaz", 0.2, 0.7, 5.0, None));
    let before = surfaces_of(&fx, &world);
    assert_eq!(before.len(), 3);
    let first: Vec<_> = before
        .iter()
        .map(|b| generate_surface(&b.params(), 128, 1).expect("surface"))
        .collect();

    let file = world.to_game(&game_meta()).expect("partie");
    let bytes = pandora_scenario::save::to_bytes(&file).expect("octets");
    println!(
        "CA-197 : partie de {size_before} puis {} octets avec trois planètes ; une face de 128 px en pèse {}",
        bytes.len(),
        128 * 128 * 4
    );
    assert!(
        bytes.len() - size_before < 30_000,
        "des pixels dans la partie ?"
    );

    let root = fx.root.clone();
    for threads in [1_usize, 6] {
        let build = pandora_world::SolarBuild {
            root: &root,
            ds: &fx.data,
            test_masses: None,
            origin: pandora_model::galactic::solar_system_origin(),
            cfg: pandora_world::WorldConfig {
                snapshot_policy: pandora_world::SnapshotPolicy::default(),
                threads,
            },
        };
        let read = pandora_scenario::save::parse_save(&bytes).expect("lecture");
        let (loaded, warnings) = World::from_game(
            Arc::clone(&fx.registries),
            &build,
            &read,
            pandora_i18n::keys::ALL,
        )
        .expect("rechargement");
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(loaded.state_hash(), world.state_hash(), "{threads} fils");
        let after = surfaces_of(&fx, &loaded);
        assert_eq!(after.len(), 3);
        for (i, body) in after.iter().enumerate() {
            assert_eq!(body.params(), before[i].params());
            let again = generate_surface(&body.params(), 128, threads).expect("surface");
            assert_eq!(again, first[i], "{:?} {threads} fils", body.class);
        }
    }
}

#[test]
fn payload_seed_and_frozen_temperature() {
    let fx = Fixture::load();
    let mut world = fx.world(false);
    create(&mut world, planet("Proche", 0.0, 0.0, 1.0, None));
    create(&mut world, planet("Loin", 0.0, 0.0, 4.0, Some(42)));
    let by_name = |world: &World, name: &str| {
        world
            .objects()
            .iter()
            .find(|o| o.name == name)
            .expect("corps")
            .clone()
    };
    let near = by_name(&world, "Proche");
    let surface = &near.properties[&PropertyKey::new("surface")];
    let Provenance::Generated {
        generator,
        version,
        seed,
    } = &surface.provenance
    else {
        panic!("provenance générée attendue : {:?}", surface.provenance);
    };
    assert_eq!((generator.as_str(), *version), (SURFACE_GENERATOR_ID, 1));
    assert_eq!(*seed, default_surface_seed(near.id.0));
    // Albédo de Bond 0,25 à 1 au du Soleil : corps noir moyen de l'ordre de 255 K.
    assert!(
        (surface.value_si - 259.0).abs() < 6.0,
        "{}",
        surface.value_si
    );
    let far = by_name(&world, "Loin");
    let far_surface = &far.properties[&PropertyKey::new("surface")];
    assert!(matches!(
        far_surface.provenance,
        Provenance::Generated { seed: 42, .. }
    ));
    assert!((far_surface.value_si - surface.value_si / 2.0).abs() < 2.0);

    // La température reste celle de la création quand l'albédo change.
    let frozen = surface.value_si;
    let at = world.time_tdb_s();
    world
        .submit(
            EventKind("modify-body".to_owned()),
            at,
            serde_json::json!({ "object": near.id.0, "properties": [
                { "key": "bond_albedo", "value_si": 0.6, "unit": "Dimensionless" } ] }),
        )
        .expect("modify-body");
    world.advance_to(at + 60.0).expect("avance");
    let after = by_name(&world, "Proche");
    assert_eq!(
        after.properties[&PropertyKey::new("surface")].value_si,
        frozen
    );
    let frame = fx.frame_of(&world, world.time_tdb_s());
    let sample = frame
        .objects
        .iter()
        .find(|o| o.id == near.id)
        .expect("image");
    assert!(matches!(sample.hint, RenderHint::GeneratedSurface { .. }));
    assert_eq!(sample.tint.expect("teinte").bond_albedo, 0.6);

    // Une graine sur une étoile est refusée.
    let star = serde_json::json!({
        "object": 0, "region": 0, "name": "S", "body": "star", "mass_solar": 1.0, "surface_seed": 3,
        "trajectory": { "frame": "barycentric", "state": { "position_m": [1.0e14, 0.0, 0.0],
            "velocity_m_per_s": [0.0, 0.0, 0.0] } }
    });
    let at = world.time_tdb_s();
    assert!(
        world
            .submit(EventKind("create-body".to_owned()), at, star)
            .is_err()
    );
}

/// Moyenne pondérée par l'aire de la luminance réfléchie, calculée comme le shader (`texel² x mul + add`), et plus
/// grand canal.
fn reflectance(image: &SurfaceImage, albedo: f32) -> (f64, f64) {
    let (mul, add) = albedo_terms(
        albedo,
        image.encoding_max,
        image.reflectance_scale,
        image.reflectance_peak,
    );
    let n = image.face_size as usize;
    let (mut sum, mut weights, mut peak) = (0.0, 0.0, 0.0_f64);
    for (i, texel) in image.albedo[0].as_chunks::<4>().0.iter().enumerate() {
        let (x, y) = (i % n, (i / n) % n);
        let w = texel_solid_angle_weight(image.face_size, x as u32, y as u32);
        let rgb: [f64; 3] = std::array::from_fn(|c| {
            let t = f64::from(texel[c]) / 255.0;
            t * t * f64::from(mul) + f64::from(add)
        });
        sum += w * (0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]);
        weights += w;
        peak = rgb.iter().fold(peak, |m, &v| m.max(v));
    }
    (sum / weights, peak)
}

#[test]
fn ca197_the_area_weighted_reflectance_is_the_bond_albedo() {
    let classes = [
        (SurfaceClass::Rock, 0.02, 0.0),
        (SurfaceClass::Ice, 0.5, 0.0),
        (SurfaceClass::Gas, 0.2, 0.7),
    ];
    let (mut worst, mut couples) = (0.0_f64, 0);
    for (class, ice_fraction, gas_fraction) in classes {
        for seed in 0..5_u64 {
            for temperature_k in [40.0, 130.0, 260.0, 1200.0] {
                let params = SurfaceParams {
                    version: 1,
                    seed: seed * 977 + 3,
                    class,
                    ice_fraction,
                    gas_fraction,
                    temperature_k,
                };
                let image = image_of(generate_surface(&params, 64, 4).expect("surface"));
                assert_eq!(decode(255), f64::from(image.encoding_max));
                couples += 1;
                for albedo in [0.05_f32, 0.25, 0.503, 0.72, 0.95] {
                    let (mean, peak) = reflectance(&image, albedo);
                    let error = (mean / f64::from(albedo) - 1.0).abs();
                    worst = worst.max(error);
                    assert!(error < 0.01, "{params:?} A={albedo} : {mean}");
                    assert!(peak <= 1.0 + 1e-5, "{params:?} A={albedo} : pic {peak}");
                }
            }
        }
    }
    println!(
        "CA-197 : {couples} couples graine / composition, 5 albédos, pire écart {worst:.2e} (tolérance 1e-2)"
    );
    assert!(couples >= 30);
}

#[test]
fn twenty_planets_stay_within_the_memory_budget() {
    // Pire cas : vingt planètes en plein écran en 1080p.
    for diameter in [2000.0, 600.0, 200.0] {
        let bodies = vec![(diameter, true); 20];
        let faces = plan_faces(&bodies, MEMORY_BUDGET_BYTES);
        let total: u64 = faces.iter().map(|&f| memory_bytes(f, true)).sum();
        println!(
            "20 planètes de {diameter} px : faces {faces:?}, {:.0} Mio (budget {} Mio)",
            total as f64 / 1_048_576.0,
            MEMORY_BUDGET_BYTES / 1_048_576
        );
        assert!(total <= MEMORY_BUDGET_BYTES);
        assert!(faces.iter().all(|&f| f >= 128));
    }
    // Une seule planète en gros plan a la finesse maximale ; une planète d'un pixel n'en a aucune.
    let faces = plan_faces(&[(1500.0, true), (2.0, true)], MEMORY_BUDGET_BYTES);
    assert_eq!(faces, vec![2048, 0]);
}

/// Destination factice : retient les tailles reçues ; refuse à partir de la finesse `.1` (0 : rien n'est refusé).
#[derive(Clone, Default)]
struct Sink(Arc<Mutex<Vec<(u64, u32)>>>, u32);

impl SurfaceSink for Sink {
    fn stage(&self, key: u64, image: &SurfaceImage) -> Result<(), String> {
        self.0.lock().expect("verrou").push((key, image.face_size));
        if self.1 != 0 && image.face_size >= self.1 {
            return Err("mémoire vidéo épuisée".to_owned());
        }
        Ok(())
    }

    fn remove(&self, key: u64) {
        self.0.lock().expect("verrou").push((key, 0));
    }
}

fn camera(distance_m: f64) -> CameraView {
    CameraView::looking_along(
        UniversePos::try_from_meters(DVec3::Z * distance_m).expect("finie"),
        DVec3::NEG_Z,
        DVec3::Y,
        std::f64::consts::FRAC_PI_3,
    )
}

fn body(key: u64, class: SurfaceClass, version: u32) -> SurfaceBody {
    SurfaceBody {
        key,
        position: UniversePos::ORIGIN,
        radius_m: 6.4e6,
        generator: SURFACE_GENERATOR_ID.to_owned(),
        version,
        seed: key,
        class,
        ice_fraction: 0.0,
        gas_fraction: 0.0,
        temperature_k: 200.0,
    }
}

/// Une planète paraît à `camera(1.1e7)` (plus large que l'écran en 1080p, donc 1024) : délai de la première surface,
/// délai de la fine, coût médian d'un appel.
fn appear(class: SurfaceClass) -> (Duration, Duration, Duration) {
    let sink = Sink::default();
    let mut manager = SurfaceManager::new(sink.clone(), MEMORY_BUDGET_BYTES);
    let (bodies, view) = ([body(1, class, 1)], camera(1.1e7));
    let begun = Instant::now();
    let mut costs = Vec::new();
    let mut first = None;
    while manager.ready_face(1) < 1024 && begun.elapsed() < Duration::from_secs(120) {
        let step = Instant::now();
        manager.update(&bodies, &view, 1080, 1.0);
        costs.push(step.elapsed());
        if first.is_none() && manager.ready_face(1) > 0 {
            first = Some(begun.elapsed());
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    let done = begun.elapsed();
    assert_eq!(manager.ready_face(1), 1024, "{class:?}");
    // La grossière d'abord, puis le palier, puis la fine.
    let faces: Vec<u32> = sink.0.lock().expect("verrou").iter().map(|s| s.1).collect();
    assert_eq!(faces, [128, 512, 1024], "{class:?}");
    // Corps retiré : la surface est libérée.
    manager.update(&[], &view, 1080, 1.0);
    assert_eq!(sink.0.lock().expect("verrou").last(), Some(&(1, 0)));
    costs.sort();
    (first.expect("surface"), done, costs[costs.len() / 2])
}

#[test]
fn a_new_planet_gets_a_coarse_surface_first_then_finer_ones_and_frees_them() {
    let _ = appear(SurfaceClass::Gas);
}

#[test]
#[ignore = "mesure de délai, à lancer seule : une machine chargée la fausse"]
fn a_new_planet_has_its_surface_within_half_a_second() {
    for class in [SurfaceClass::Rock, SurfaceClass::Ice, SurfaceClass::Gas] {
        let (first, fine, median) = appear(class);
        println!(
            "{class:?} : première surface en {first:?}, 1024 en {fine:?} ; appel par image médian {median:?}"
        );
        assert!(first < Duration::from_millis(500), "{first:?}");
        assert!(median < Duration::from_micros(150), "{median:?}");
    }
}

#[test]
fn an_unknown_version_keeps_the_uniform_tint_and_the_albedo_recomputes_nothing() {
    let sink = Sink::default();
    let mut manager = SurfaceManager::new(sink.clone(), MEMORY_BUDGET_BYTES);
    let view = camera(1.0e9);
    let bodies = [
        body(1, SurfaceClass::Rock, 7),
        body(2, SurfaceClass::Rock, 1),
    ];
    let begun = Instant::now();
    while manager.ready_face(2) == 0 && begun.elapsed() < Duration::from_secs(30) {
        manager.update(&bodies, &view, 1080, 1.0);
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(manager.ready_face(1), 0);
    assert!(manager.ready_face(2) > 0);
    let staged = sink.0.lock().expect("verrou").clone();
    assert!(staged.iter().all(|(key, _)| *key == 2), "{staged:?}");
    // L'albédo n'entre pas dans `SurfaceBody` : rien n'est recalculé par une modification d'albédo.
    for _ in 0..20 {
        manager.update(&bodies, &view, 1080, 1.0);
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(sink.0.lock().expect("verrou").len(), staged.len());
}

/// Corps (sans relief, génération rapide) dont le diamètre apparent depuis `camera(1.1e7)` vaut `px` en 1080p.
fn sized(key: u64, px: f64) -> SurfaceBody {
    let view = camera(1.1e7);
    let (mut low, mut high) = (1.0_f64, 1.09e7);
    for _ in 0..100 {
        let mid = 0.5 * (low + high);
        if apparent_diameter_px(&view, UniversePos::ORIGIN, mid, 1080) < px {
            low = mid;
        } else {
            high = mid;
        }
    }
    SurfaceBody {
        radius_m: low,
        ..body(key, SurfaceClass::Gas, 1)
    }
}

/// Appelle le gestionnaire jusqu'aux finesses `want` (corps 1, 2, ...), puis laisse les calculs en cours finir.
fn settle(manager: &mut SurfaceManager<Sink>, bodies: &[SurfaceBody], want: &[u32]) {
    let view = camera(1.1e7);
    let begun = Instant::now();
    loop {
        manager.update(bodies, &view, 1080, 1.0);
        let faces: Vec<u32> = bodies.iter().map(|b| manager.ready_face(b.key)).collect();
        if faces == want && !manager.busy() {
            return;
        }
        assert!(
            begun.elapsed() < Duration::from_secs(60),
            "finesses {faces:?}, attendues {want:?}"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Images supplémentaires : plus rien ne doit être calculé.
fn stays(manager: &mut SurfaceManager<Sink>, sink: &Sink, bodies: &[SurfaceBody]) {
    let count = sink.0.lock().expect("verrou").len();
    let view = camera(1.1e7);
    for _ in 0..50 {
        manager.update(bodies, &view, 1080, 1.0);
        assert!(!manager.busy(), "calcul relancé");
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(sink.0.lock().expect("verrou").len(), count);
}

#[test]
fn a_refused_rise_makes_the_bodies_above_their_plan_step_down() {
    let sink = Sink::default();
    // Place pour une face de 1024 et une de 512.
    let budget = memory_bytes(1024, false) + memory_bytes(512, false);
    let mut manager = SurfaceManager::new(sink.clone(), budget);
    let first = [sized(1, 1200.0), sized(2, 500.0)];
    settle(&mut manager, &first, &[1024, 512]);
    // Le corps 1 recule d'un cran à peine : rien n'est refusé, l'hystérésis le garde.
    let nearer = [sized(1, 600.0), sized(2, 500.0)];
    stays(&mut manager, &sink, &nearer);
    // Le corps 2 passe devant : sa montée n'a pas la place, le corps 1 rend la sienne.
    let swapped = [sized(1, 900.0), sized(2, 1200.0)];
    settle(&mut manager, &swapped, &[512, 1024]);
    stays(&mut manager, &sink, &swapped);
    // Deux corps de tailles voisines qui échangent leur rang à chaque image : rien n'est recalculé.
    for i in 0..10 {
        let (a, b) = if i % 2 == 0 {
            (1010.0, 1000.0)
        } else {
            (1000.0, 1010.0)
        };
        stays(&mut manager, &sink, &[sized(1, a), sized(2, b)]);
    }
}

#[test]
fn a_refused_fineness_keeps_the_map_and_still_allows_stepping_down() {
    let sink = Sink(Arc::default(), 1024);
    let mut manager = SurfaceManager::new(sink.clone(), MEMORY_BUDGET_BYTES);
    let near = [sized(1, 1200.0)];
    settle(&mut manager, &near, &[512]);
    let refused = |sink: &Sink| {
        let staged = sink.0.lock().expect("verrou");
        staged.iter().filter(|s| s.1 == 1024).count()
    };
    let begun = Instant::now();
    while refused(&sink) == 0 && begun.elapsed() < Duration::from_secs(60) {
        manager.update(&near, &camera(1.1e7), 1080, 1.0);
        std::thread::sleep(Duration::from_millis(2));
    }
    settle(&mut manager, &near, &[512]);
    // La finesse refusée n'est pas retentée.
    stays(&mut manager, &sink, &near);
    // Le corps s'éloigne : sa carte descend toujours ; il revient : elle remonte sous la finesse refusée.
    settle(&mut manager, &[sized(1, 100.0)], &[128]);
    settle(&mut manager, &near, &[512]);
    stays(&mut manager, &sink, &near);
    assert_eq!(refused(&sink), 1);
}

#[test]
#[ignore = "mesure des temps de génération"]
fn generation_times() {
    for (class, ice_fraction, gas_fraction) in [
        (SurfaceClass::Rock, 0.02, 0.0),
        (SurfaceClass::Ice, 0.5, 0.0),
        (SurfaceClass::Gas, 0.2, 0.7),
    ] {
        for face in [128, 256, 512, 1024, 2048] {
            let params = SurfaceParams {
                version: 1,
                seed: 3,
                class,
                ice_fraction,
                gas_fraction,
                temperature_k: 110.0,
            };
            let cores = std::thread::available_parallelism().map_or(1, usize::from);
            let threads = (cores / 2).clamp(1, 6);
            let begun = Instant::now();
            let maps = generate_surface(&params, face, threads).expect("surface");
            println!(
                "génération {class:?} {face} : {:?} sur {threads} fils, {:.1} Mio",
                begun.elapsed(),
                image_of(maps).gpu_bytes() as f64 / 1_048_576.0
            );
        }
    }
}

/// Planètes des captures : `(nom, glace, gaz, distance au Soleil en au, graine)`.
const CAPTURES: [(&str, f64, f64, f64, u64); 12] = [
    ("roche_a", 0.0, 0.0, 1.2, 11),
    ("roche_b", 0.0, 0.0, 0.8, 23),
    ("roche_c_givre", 0.04, 0.0, 2.4, 5),
    ("glace_a_europe", 0.5, 0.0, 2.9, 8),
    ("glace_b_europe", 0.5, 0.0, 2.2, 21),
    ("glace_c_pluton", 0.5, 0.0, 30.0, 3),
    ("glace_d_chaude", 0.5, 0.0, 0.9, 4),
    ("gaz_a_jovien", 0.05, 0.9, 5.2, 2),
    ("gaz_b_jovien", 0.05, 0.9, 6.4, 9),
    ("gaz_c_neptune", 0.6, 0.15, 36.0, 6),
    ("gaz_d_chaud", 0.05, 0.9, 0.05, 12),
    ("gaz_e_saturne", 0.05, 0.9, 9.5, 15),
];

#[test]
#[ignore = "cartes des captures de CA-198 ; PANDORA_E21_4_MAPS = dossier de sortie"]
fn dump_capture_maps() {
    let dir = std::path::PathBuf::from(
        std::env::var_os("PANDORA_E21_4_MAPS").expect("PANDORA_E21_4_MAPS : dossier requis"),
    );
    std::fs::create_dir_all(&dir).expect("dossier");
    let fx = Fixture::load();
    let mut world = fx.world(false);
    for (name, ice, gas, au, seed) in CAPTURES {
        create(&mut world, planet(name, ice, gas, au, Some(seed)));
    }
    let frame = fx.frame_of(&world, world.time_tdb_s());
    let bridged = bridge(&frame, &ShapeTable::default());
    assert_eq!(
        bridged.surfaces.len(),
        CAPTURES.len(),
        "deux planètes se sont heurtées"
    );
    for body in &bridged.surfaces {
        let object = world
            .objects()
            .iter()
            .find(|o| o.id.0 == body.key)
            .expect("corps")
            .clone();
        let albedo = object.properties[&PropertyKey::new("bond_albedo")].value_si as f32;
        let image = image_of(generate_surface(&body.params(), 2048, 6).expect("surface"));
        let mut bytes = Vec::new();
        bytes.extend(image.face_size.to_le_bytes());
        bytes.extend(u32::from(!image.relief.is_empty()).to_le_bytes());
        for value in [
            image.encoding_max,
            image.reflectance_scale,
            image.reflectance_peak,
            albedo,
        ] {
            bytes.extend(value.to_le_bytes());
        }
        bytes.extend(body.radius_m.to_le_bytes());
        for level in image.albedo.iter().chain(&image.relief) {
            bytes.extend_from_slice(level);
        }
        println!(
            "{} : {:?}, T = {:.0} K, A = {albedo}, R = {:.0} km",
            object.name,
            body.class,
            body.temperature_k,
            body.radius_m / 1.0e3
        );
        std::fs::write(dir.join(format!("{}.surf", object.name)), bytes).expect("écriture");
    }
}
