//! D93 : le coût de `World::publish_reporting` sous le verrou (CA-84) et l'équivalence de l'état publié avant et après le
//! correctif.
//!
//! - `published_state_is_unchanged_by_d93` : empreinte SHA-256 de l'image publiée (jeu COMPLET de 10 000 masses-tests,
//!   14 corps massifs, 2026-01-01 + 40 j, image à +25 j et image à l'instant du monde). Les empreintes ont été calculées
//!   avec CE fichier sur le code d'AVANT le correctif (commit `35e665d`, arbre propre côté `crates/world/src`), puis
//!   recopiées ici : elles ne sortent pas du code corrigé.
//! - `published_state_matches_the_per_object_reads` : même image, relue objet par objet par `state_at` (chemin public
//!   indépendant de `publish_reporting`).
//! - `d93_publish_cost` (ignoré) : médiane et p99 de `publish_reporting`, profil release :
//!   `cargo nextest run -p pandora-world --release --locked --run-ignored ignored-only -E 'test(d93_publish_cost)' --no-capture`

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use pandora_data::testmasses::{TestMassSet, load_index_of};
use pandora_data::{DataRoot, DataSet, load, locate_root};
use pandora_model::DynamicsRole;
use pandora_model::galactic::solar_system_origin;
use pandora_sim::constants::DAY_S;
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{FrameState, SolarBuild, World, WorldConfig};
use sha2::{Digest, Sha256};

const T0_TDB_S: f64 = 820_497_600.0;
const ADVANCE_S: f64 = 40.0 * DAY_S;
const SAMPLE_S: f64 = 25.0 * DAY_S;

/// Empreintes mesurées avant le correctif : image à `T0 + 25 j`, puis image à l'instant du monde.
const GOLDEN: [&str; 2] = [
    "e79d039bd867c55b8ff03fc158f3b9074055b4f8f8df564cb9b85776f963b3ce",
    "8a48d7c833a2816d55475d4c5c8ba0f6226430777f5174e7d88e6918c8665b0e",
];

fn real() -> (DataRoot, DataSet) {
    let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = locate_root(Some(&dir), Path::new(".")).expect("racine des données");
    let ds = load(&root).expect("chargement");
    (root, ds)
}

struct Scene {
    world: World,
    registries: Arc<pandora_events::Registries>,
}

fn full_world() -> Scene {
    let (root, ds) = real();
    let index = load_index_of(&root, &ds.sources, TestMassSet::Full)
        .expect("jeu complet data/testmasses/full/ requis : jamais de repli sur l'échantillon");
    assert_eq!(index.entries.len(), 10_000);
    let build = SolarBuild {
        root: &root,
        ds: &ds,
        test_masses: Some(Arc::new(index)),
        origin: solar_system_origin(),
        cfg: WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads: std::thread::available_parallelism().map_or(1, usize::from),
        },
    };
    let registries = Arc::new(pandora_content::builtin().expect("registres livrés"));
    let mut world =
        World::new_solar(Arc::clone(&registries), &build, T0_TDB_S, &mut |_| {}).expect("monde");
    world.advance_to(T0_TDB_S + ADVANCE_S).expect("avance");
    Scene { world, registries }
}

fn digest(frame: &FrameState) -> String {
    let mut h = Sha256::new();
    h.update(frame.t_tdb_s.to_bits().to_le_bytes());
    let pos = |h: &mut Sha256, p: &pandora_coords::UniversePos| {
        for c in p.cell {
            h.update(c.to_le_bytes());
        }
        for v in p.offset_m.to_array() {
            h.update(v.to_bits().to_le_bytes());
        }
    };
    h.update((frame.objects.len() as u64).to_le_bytes());
    for o in &frame.objects {
        h.update(o.id.0.to_le_bytes());
        pos(&mut h, &o.position);
        h.update(o.radius_m.to_bits().to_le_bytes());
        for v in o.orientation.to_array() {
            h.update(v.to_bits().to_le_bytes());
        }
        h.update(o.category.0.as_bytes());
        h.update(format!("{:?}|{:?}", o.horizons_id, o.hint).as_bytes());
    }
    h.update((frame.test_mass_positions.len() as u64).to_le_bytes());
    for p in &frame.test_mass_positions {
        pos(&mut h, p);
    }
    for (id, fidelity) in &frame.fidelity_by_region {
        h.update(id.0.to_le_bytes());
        h.update(format!("{fidelity:?}").as_bytes());
    }
    format!("{:x}", h.finalize())
}

fn empty_frame() -> FrameState {
    FrameState {
        t_tdb_s: 0.0,
        objects: Vec::new(),
        test_mass_positions: Vec::new(),
        fidelity_by_region: Vec::new(),
    }
}

#[test]
fn published_state_is_unchanged_by_d93() {
    let scene = full_world();
    let t_world = scene.world.time_tdb_s();
    let mut frame = empty_frame();
    let mut got = Vec::new();
    for t in [T0_TDB_S + SAMPLE_S, t_world] {
        scene.world.publish(t, &mut frame).expect("publication");
        assert_eq!(frame.t_tdb_s, t);
        got.push(digest(&frame));
    }
    println!("EMPREINTES {got:?}");
    assert_eq!(got, GOLDEN);
}

#[test]
fn published_state_matches_the_per_object_reads() {
    let scene = full_world();
    let t = T0_TDB_S + SAMPLE_S;
    let mut frame = empty_frame();
    scene.world.publish(t, &mut frame).expect("publication");
    let mut bodies = frame.objects.iter();
    let mut points = frame.test_mass_positions.iter();
    for object in scene.world.objects().iter() {
        let state = scene.world.state_at(object.id, t).expect("état lisible");
        let category = scene
            .registries
            .categories
            .get(&object.category)
            .expect("catégorie");
        if category.dynamics_role() == DynamicsRole::TestMass {
            assert_eq!(points.next(), Some(&state.position), "{:?}", object.id);
        } else {
            let sample = bodies.next().expect("corps publié");
            assert_eq!(sample.id, object.id);
            assert_eq!(sample.position, state.position);
        }
    }
    assert!(bodies.next().is_none() && points.next().is_none());
}

#[test]
#[ignore = "mesure : profil release, voir l'en-tête"]
fn d93_publish_cost() {
    let scene = full_world();
    let t = T0_TDB_S + SAMPLE_S;
    let mut frame = empty_frame();
    for _ in 0..20 {
        scene.world.publish(t, &mut frame).expect("chauffe");
    }
    let mut ms: Vec<f64> = (0..400)
        .map(|_| {
            let begun = Instant::now();
            scene.world.publish(t, &mut frame).expect("publication");
            begun.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    ms.sort_by(f64::total_cmp);
    println!(
        "D93_PUBLISH objets={} masses_tests={} median_ms={:.3} p99_ms={:.3} min_ms={:.3}",
        frame.objects.len(),
        frame.test_mass_positions.len(),
        ms[ms.len() / 2],
        ms[ms.len() * 99 / 100],
        ms[0]
    );
}

/// Fréquence de présentation du produit mesuré (écran 165 Hz).
const PRESENT_HZ: f64 = 165.0;
const HOST_WARMUP_S: f64 = 3.0;
const HOST_WINDOW_S: f64 = 20.0;

/// Banc « en situation » : hôte réel (fil de simulation), jeu complet, facteur 1 an/s, présentation à 165 Hz comme le
/// produit. Mesure, par image, la durée de `latest_into` (ce que le fil de rendu y passe, attente du verrou comprise),
/// la part d'images qui n'affichent pas l'instant voulu (`sim_stale`) et le débit de la physique.
#[test]
#[ignore = "mesure : profil release, voir l'en-tête"]
fn d93_host_presenter() {
    use pandora_sim::constants::JULIAN_YEAR_S;
    use pandora_world::host::{HostCommand, spawn};
    let (root, ds) = real();
    let scene = full_world();
    drop(scene);
    let index = load_index_of(&root, &ds.sources, TestMassSet::Full).expect("jeu complet");
    let build = SolarBuild {
        root: &root,
        ds: &ds,
        test_masses: Some(Arc::new(index)),
        origin: solar_system_origin(),
        cfg: WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads: std::thread::available_parallelism().map_or(1, usize::from),
        },
    };
    let registries = Arc::new(pandora_content::builtin().expect("registres livrés"));
    let world = World::new_solar(registries, &build, T0_TDB_S, &mut |_| {}).expect("monde");
    let host = spawn(world, root.clone(), Arc::new(ds)).expect("hôte");
    let years_per_s: f64 = std::env::var("PANDORA_D93_YEARS_PER_S")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1.0);
    host.send(HostCommand::SetWarp(years_per_s * JULIAN_YEAR_S))
        .expect("facteur");
    let period = std::time::Duration::from_secs_f64(1.0 / PRESENT_HZ);
    let mut frame = empty_frame();
    let started = Instant::now();
    let mut next_tick = started;
    let (mut ms, mut ms_exact, mut stale, mut frames) = (Vec::new(), Vec::new(), 0_usize, 0_usize);
    let mut t_begin = None;
    // Suite des instants (voulu, affiché) de la fenêtre mesurée.
    let mut shown_series: Vec<(f64, f64)> = Vec::new();
    while started.elapsed().as_secs_f64() < HOST_WARMUP_S + HOST_WINDOW_S {
        while Instant::now() < next_tick {
            std::thread::sleep(std::time::Duration::from_micros(100));
        }
        next_tick += period;
        let begun = Instant::now();
        let (t_present, _) = host.present_tdb_s();
        let exact = host.latest_into(t_present, &mut frame);
        let spent_ms = begun.elapsed().as_secs_f64() * 1000.0;
        if started.elapsed().as_secs_f64() >= HOST_WARMUP_S {
            t_begin.get_or_insert((Instant::now(), t_present));
            ms.push(spent_ms);
            frames += 1;
            shown_series.push((t_present, frame.t_tdb_s));
            stale += usize::from(!exact || frame.t_tdb_s != t_present);
            if exact {
                ms_exact.push(spent_ms);
            }
        }
    }
    let (t0_wall, t0_sim) = t_begin.expect("fenêtre");
    let wall_s = t0_wall.elapsed().as_secs_f64();
    let t1_sim = host.present_tdb_s().0;
    ms.sort_by(f64::total_cmp);
    ms_exact.sort_by(f64::total_cmp);
    println!(
        "D93_HOST_DETAIL p25_ms={:.3} p75_ms={:.3} p90_ms={:.3} exact_only_median_ms={:.3} exact_only_p90_ms={:.3}",
        ms[ms.len() / 4],
        ms[ms.len() * 3 / 4],
        ms[ms.len() * 9 / 10],
        ms_exact[ms_exact.len() / 2],
        ms_exact[ms_exact.len() * 9 / 10]
    );
    println!(
        "D93_HOST frames={frames} latest_into_median_ms={:.3} p99_ms={:.3} stale={} ({:.1} %) debit_an_par_s={:.3}",
        ms[ms.len() / 2],
        ms[ms.len() * 99 / 100],
        stale,
        100.0 * stale as f64 / frames as f64,
        (t1_sim - t0_sim) / JULIAN_YEAR_S / wall_s
    );
    // Fluidité : reculs de l'instant affiché d'une image à la suivante, et plus long retard sur l'instant voulu.
    let mut recoils_days: Vec<f64> = shown_series
        .windows(2)
        .filter(|w| w[1].1 < w[0].1)
        .map(|w| (w[0].1 - w[1].1) / DAY_S)
        .collect();
    recoils_days.sort_by(f64::total_cmp);
    let max_lag_days = shown_series
        .iter()
        .map(|(wanted, shown)| (wanted - shown) / DAY_S)
        .fold(0.0_f64, f64::max);
    println!(
        "D93_HOST_SMOOTH warp_an_par_s={years_per_s} reculs={} recul_max_j={:.3} recul_p99_j={:.3} retard_max_j={:.3}",
        recoils_days.len(),
        recoils_days.last().copied().unwrap_or(0.0),
        recoils_days
            .get(recoils_days.len().saturating_sub(1) * 99 / 100)
            .copied()
            .unwrap_or(0.0),
        max_lag_days
    );
    host.stop().expect("arrêt");
}

/// Chemin `plain == false` (un objet créé par un événement) avec 10 015 objets, dont un illisible dans le lot : la
/// météore créée à `T0 + 45 j`, lue à `T0 + 30 j`, n'existe pas encore et son indice local est illisible dans le lot
/// (la région retombe sur la lecture seule de cet objet) ; à `T0 + 55 j` elle existe. Dans les deux cas l'image est
/// celle des lectures objet par objet.
#[test]
fn published_state_with_a_created_object_matches_the_per_object_reads() {
    use pandora_events::EventKind;
    use pandora_sim::constants::{AU_M, GM_SUN_M3_PER_S2};
    let mut scene = full_world();
    let r = 3.0 * AU_M;
    let v = (GM_SUN_M3_PER_S2 / r).sqrt();
    let payload = serde_json::json!({
        "object": 4_294_967_296_u64, "kind": "meteor", "name": "D93 météore", "region": 0,
        "mass_kg": 1.0e7, "radius_m": 9.27,
        "trajectory": { "frame": "barycentric", "state": {
            "position_m": [r, 0.0, 0.4 * AU_M], "velocity_m_per_s": [0.0, v, 0.0] } },
    });
    let t_created = T0_TDB_S + 45.0 * DAY_S;
    scene
        .world
        .submit(EventKind("spawn-body".to_owned()), t_created, payload)
        .expect("événement");
    scene
        .world
        .advance_to(T0_TDB_S + 60.0 * DAY_S)
        .expect("avance");
    let mut frame = empty_frame();
    for (t, expect_created) in [
        (T0_TDB_S + 30.0 * DAY_S, false),
        (T0_TDB_S + 55.0 * DAY_S, true),
    ] {
        let omitted = scene
            .world
            .publish_reporting(t, &mut frame)
            .expect("publication");
        assert!(omitted.is_empty(), "{omitted:?}");
        let (mut bodies, mut points, mut created_seen) = (0_usize, Vec::new(), false);
        for object in scene.world.objects().iter() {
            let Some(state) = scene.world.state_at(object.id, t) else {
                assert!(
                    !expect_created || object.id.0 < 4_294_967_296,
                    "{:?}",
                    object.id
                );
                continue;
            };
            let role = scene
                .registries
                .categories
                .get(&object.category)
                .expect("catégorie")
                .dynamics_role();
            if role == DynamicsRole::TestMass {
                points.push(state.position);
            } else {
                bodies += 1;
            }
            if object.id.0 >= 4_294_967_296 {
                created_seen = true;
                let sample = frame
                    .objects
                    .iter()
                    .find(|o| o.id == object.id)
                    .expect("échantillon");
                assert_eq!(sample.position, state.position);
            }
        }
        assert_eq!(created_seen, expect_created);
        assert_eq!(frame.test_mass_positions, points);
        assert_eq!(frame.objects.len(), bodies + usize::from(expect_created));
        assert!(frame.test_mass_positions.len() >= 10_000);
    }
}
