//! Lot U4j, suite de `u4_game_resume.rs` (le fichier atteindrait 800 lignes) : tests j8, j9, j10 et j12 du plan U4.
//!
//! | Test | Critère du plan |
//! |---|---|
//! | `j8_every_object_keeps_its_serialized_provenance` | valeurs sérialisées de chaque objet égales avant et après (CA-53) ; badge `Modified { event }` présent ; `state_anchor_tdb_s` inchangé (ADR-0020) |
//! | `j9_analytic_and_frozen_regions_round_trip` | après `set-fidelity` analytique, puis figé : enregistrer, charger, avancer ; hachage égal à W |
//! | `j10_the_full_resume_state_survives` | enregistrement pendant un bloc qui porte un `Add` en attente (scène 1) ou une entrée de Roche à rendre après une coupe (scène 2) : j1 tenu |
//! | `j12_full_set_game_size_and_load_time` | `#[ignore]` : taille et durée de chargement du jeu complet (§ 6.5) |
//!
//! j10, ce qui est vérifié et ce qui ne l'est pas : la section de la partie est décodée avec les codecs publics de `sim`
//! et son `Debug` contrôle que l'état de reprise porte bien ce que la scène vise (un `Add` en attente ; une entrée de
//! Roche). Un examen de Roche ARMÉ et une particule GELÉE en contact ne se sont présentés dans aucune capture du monde
//! (le monde résout le contact par une coupe exacte avant de rendre la main, l'examen se fait sur un anneau déjà
//! produit, et `snapshot_at` rend l'état de DÉBUT de bloc, sans examen armé ni contact) : ils restent couverts par
//! `sim/tests/u4_codec.rs` h1 et h2, au niveau du propagateur.
//!
//! Commande de j12 (release) :
//! `cargo nextest run -p pandora-world --release --locked --run-ignored ignored-only -E 'test(j12_)' --no-capture`

mod p8b_common;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use p8b_common::*;
use pandora_data::testmasses::{TestMassSet, load_index_of};
use pandora_model::galactic::solar_system_origin;
use pandora_model::{ObjectId, Provenance};
use pandora_scenario::Settings;
use pandora_scenario::save::{SaveFile, read_save, write_save};
use pandora_sim::codec::{ByteReader, StateCodec};
use pandora_sim::constants::{DAY_S, JULIAN_YEAR_S};
use pandora_sim::{Ias15Config, Ias15Snapshot, TestMassSnapshot};
use pandora_world::host::{HostCommand, HostHandle, HostNotice, ScenarioConfig, spawn};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{GameMeta, SolarBuild, World, WorldConfig};
use serde_json::json;

const TIMEOUT: Duration = Duration::from_secs(600);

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

fn load(env: &Env, file: &SaveFile, threads: usize) -> World {
    let build = env.build(threads, SnapshotPolicy::default());
    World::from_game(registries(), &build, file, &[])
        .expect("chargement")
        .0
}

fn through_disk(file: &SaveFile, name: &str) -> SaveFile {
    let path = std::env::temp_dir().join(format!(
        "pandora-u4j-more-{}-{name}.pandora-save",
        std::process::id()
    ));
    write_save(&path, file).expect("écriture");
    let back = read_save(&path).expect("relecture");
    let _ = std::fs::remove_file(&path);
    back
}

fn id_of(w: &World, name: &str) -> ObjectId {
    w.objects()
        .iter()
        .find(|o| o.name == name)
        .unwrap_or_else(|| panic!("objet {name}"))
        .id
}

/// Forme du `Debug` du snapshot des masses-tests de la région 0 de la partie (section "nbody-ias15", voir
/// `world/src/region/nbody_codec.rs` : instant, configuration, état massif, puis masses-tests), avec ses effectifs.
fn resume_state(file: &SaveFile) -> (usize, usize, String) {
    assert_eq!(file.header.sections[0].codec, "nbody-ias15");
    let mut r = ByteReader::new(&file.sections[0]);
    r.f64("instant").expect("instant");
    Ias15Config::decode(&mut r).expect("configuration");
    Ias15Snapshot::decode(&mut r).expect("état massif");
    let s = TestMassSnapshot::decode(&mut r).expect("masses-tests");
    (s.len(), s.final_len(), format!("{s:?}"))
}

// ---------------------------------------------------------------------------------------------------------- j8

#[test]
fn j8_every_object_keeps_its_serialized_provenance() {
    let env = Env::load();
    let mut live = env.world(2);
    play(&mut live, &load_script(&ca23_path()), 1.2);
    // Une modification de la masse de la Terre : provenance `Modified { event }` sur une propriété.
    let earth = id_of(&live, "Earth");
    let epoch = live.time_tdb_s();
    let event = live
        .submit(
            kind("modify-body"),
            epoch,
            json!({ "object": earth.0, "properties": [{ "key": "mass", "value_si": 6.0e24, "unit": "Kg" }] }),
        )
        .expect("modification");
    advance(&mut live, epoch + 2.0 * DAY_S);
    let file = through_disk(&live.to_game(&game_meta()).expect("partie"), "j8");
    let resumed = load(&env, &file, 2);

    assert_eq!(live.objects().len(), resumed.objects().len());
    let mut modified = 0_usize;
    for before in live.objects().iter() {
        let after = resumed.objects().get(before.id).expect("objet conservé");
        assert_eq!(before, after, "{:?} : valeurs égales", before.id);
        let (a, b) = (
            serde_json::to_string(before).expect("JSON"),
            serde_json::to_string(after).expect("JSON"),
        );
        assert_eq!(a, b, "{:?} : forme sérialisée égale", before.id);
        modified += usize::from(a.contains("\"Modified\""));
        let (sa, sb) = (
            live.state_of(before.id).expect("état avant"),
            resumed.state_of(before.id).expect("état après"),
        );
        assert_eq!(
            sa.state_anchor_tdb_s.to_bits(),
            sb.state_anchor_tdb_s.to_bits(),
            "{:?} : ancre de l'état (ADR-0020)",
            before.id
        );
        assert_eq!(
            sb.state_anchor_tdb_s.to_bits(),
            file.header.grid_epoch_tdb_s.to_bits(),
            "{:?} : l'ancre est le nœud de la grille, pas T0",
            before.id
        );
    }
    assert!(modified >= 1, "un badge `Modified` au moins");
    // La masse de la Terre est portée par `gm` : c'est la propriété modifiée qui cite l'événement.
    let cited: Vec<_> = resumed
        .objects()
        .get(earth)
        .unwrap()
        .properties
        .values()
        .filter_map(|q| match &q.provenance {
            Provenance::Modified { event: cited, .. } => Some(*cited),
            _ => None,
        })
        .collect();
    assert!(
        !cited.is_empty() && cited.iter().all(|c| *c == event),
        "la Terre cite l'événement de masse : {cited:?}"
    );
    assert!(resumed.event_log().get(event).is_some(), "événement cité");
    println!(
        "j8 : {} objets égaux, {modified} provenances `Modified`, ancre {} s TDB",
        resumed.objects().len(),
        file.header.grid_epoch_tdb_s
    );
}

// ---------------------------------------------------------------------------------------------------------- j9

#[test]
fn j9_analytic_and_frozen_regions_round_trip() {
    use pandora_model::Fidelity;
    let env = Env::load_e11();
    let mut live = env.world(2);
    for (day, level) in [(10.0, "Analytic"), (20.0, "Frozen"), (30.0, "NBody")] {
        live.submit(
            kind("set-fidelity"),
            t0() + day * DAY_S,
            json!({ "region": 0, "level": level }),
        )
        .expect("set-fidelity");
    }
    // Pour chaque niveau : enregistrer au milieu de la phase, charger, avancer ensemble jusqu'à un point fixe.
    let phases = [
        (15.0, 18.0, Fidelity::Analytic, "analytic"),
        (25.0, 28.0, Fidelity::Frozen, "frozen"),
        (35.0, 60.0, Fidelity::NBody, "nbody"),
    ];
    for (save_day, then_day, level, codec_hint) in phases {
        advance(&mut live, t0() + save_day * DAY_S);
        assert_eq!(live.regions()[0].fidelity, level);
        let file = through_disk(&live.to_game(&game_meta()).expect("partie"), codec_hint);
        let codec = file.header.sections[0].codec.clone();
        println!("j9 {codec_hint} : section {codec}");
        let saved_hash = live.state_hash();
        let mut resumed = load(&env, &file, 2);
        assert_eq!(resumed.regions()[0].fidelity, level, "{codec_hint}");
        assert_eq!(
            resumed.state_hash(),
            saved_hash,
            "{codec_hint} : à la charge"
        );
        advance(&mut live, t0() + then_day * DAY_S);
        advance(&mut resumed, t0() + then_day * DAY_S);
        assert_eq!(
            resumed.state_hash(),
            live.state_hash(),
            "{codec_hint} : après reprise"
        );
        assert_same_world(&live, &resumed, codec_hint);
    }
}

// --------------------------------------------------------------------------------------------------------- j10

/// j1 sur `live`, enregistré à son instant présent : hachage égal à la charge (1, 2 et 6 fils), puis à trois coupes
/// jusqu'à `years_after` ans plus loin.
fn assert_resumes(env: &Env, live: &mut World, years_after: f64, label: &str) -> SaveFile {
    let file = through_disk(&live.to_game(&game_meta()).expect("partie"), label);
    let saved_hash = live.state_hash();
    let t = live.time_tdb_s();
    let cuts = [0.1, 0.5, 1.0].map(|f| t + f * years_after * JULIAN_YEAR_S);
    let reference: Vec<_> = cuts
        .iter()
        .map(|&c| {
            advance(live, c);
            live.state_hash()
        })
        .collect();
    for threads in [1, 2, 6] {
        let mut resumed = load(env, &file, threads);
        assert_eq!(
            resumed.state_hash(),
            saved_hash,
            "{label}, {threads} fils : à la charge"
        );
        for (cut, expected) in cuts.iter().zip(&reference) {
            advance(&mut resumed, *cut);
            assert_eq!(
                resumed.state_hash(),
                *expected,
                "{label}, {threads} fils : à {cut}"
            );
        }
        assert_same_world(live, &resumed, &format!("{label}, {threads} fils"));
    }
    file
}

/// Composante radiale sortante de la roche, m/s. Tangentielle pure, la roche est à l'apocentre d'une orbite qui coupe la Terre : `r.v`
/// vaut alors 0 à l'arrondi près (4e-8 m/s d'écart entre la lecture dense de la Terre et son état coupé), et R-3 (contact prévu si
/// `r.v < 0` et périastre <= R_P + R_S) supprime l'entrée de Roche ou non selon le signe de ce bruit. Mesuré : `r.v = -0,64 m^2/s`
/// avec le GM de B de DE440, entrée supprimée. 1 m/s donne `r.v` = +1,5e7 m^2/s, sans rapport avec le bruit.
const RADIAL_OUT_M_PER_S: f64 = 1.0;

fn rock_payload(w: &World, around: ObjectId, t_e: f64, distance_m: f64) -> serde_json::Value {
    let radius_m = 1.0e3_f64;
    let mass_kg = 4.0 / 3.0 * std::f64::consts::PI * radius_m * radius_m * radius_m * 3000.0;
    let s = w.local_state_of(around, t_e).expect("état");
    json!({
        "object": 4_294_967_296_u64, "kind": "asteroid", "name": "Roche rock", "region": 0,
        "mass_kg": mass_kg, "radius_m": radius_m,
        "trajectory": { "frame": "barycentric", "state": {
            "position_m": [s.position_m[0] + distance_m, s.position_m[1], s.position_m[2]],
            "velocity_m_per_s": [s.velocity_m_per_s[0] + RADIAL_OUT_M_PER_S, s.velocity_m_per_s[1] + 3000.0, s.velocity_m_per_s[2]] } },
    })
}

#[test]
fn j10_the_full_resume_state_survives() {
    let env = Env::load();
    let t_e = t0() + 10.0 * DAY_S;

    // Scène 1 : le tir de la démo (impact sur la Lune 10 j plus tard), enregistré une heure après son apparition, au
    // milieu d'un bloc : l'état de reprise porte un `Add` en attente, rejoué après le bloc.
    let mut w = env.world(2);
    let demo = load_script(&demo_path());
    w.advance_to(t_e).expect("avance");
    w.submit(kind(&demo[0].kind), t_e, demo[0].payload.clone())
        .expect("tir");
    advance(&mut w, t_e + 3600.0);
    let (len, final_len, text) = resume_state(&w.to_game(&game_meta()).expect("partie"));
    println!("j10 scène 1 : {len} masses-tests, {final_len} après les événements du bloc");
    assert!(
        final_len > len && text.contains("Add {"),
        "un Add en attente dans le bloc"
    );
    assert_resumes(&env, &mut w, 0.1, "j10-add");

    // Scène 2 : un événement massif puis une apparition sous la limite de Roche à la même époque (la coupe de la
    // région a lieu avant l'apparition) : l'état de reprise porte une entrée de Roche de la masse-test créée.
    let mut w = env.world(2);
    w.advance_to(t_e).expect("avance");
    let moon = id_of(&w, "Moon");
    let earth = id_of(&w, "Earth");
    w.submit(
        kind("modify-body"),
        t_e,
        json!({ "object": moon.0, "properties": [{ "key": "radius", "value_si": 1.7374e6, "unit": "M" }] }),
    )
    .expect("événement massif");
    w.submit(kind("spawn-body"), t_e, rock_payload(&w, earth, t_e, 1.5e7))
        .expect("apparition");
    advance(&mut w, t_e + 300.0);
    let (len, final_len, text) = resume_state(&w.to_game(&game_meta()).expect("partie"));
    println!("j10 scène 2 : {len} masses-tests, {final_len} après les événements du bloc");
    assert!(
        text.contains("ParticleTidalEntry"),
        "une entrée de Roche dans l'état de reprise"
    );
    assert_resumes(&env, &mut w, 0.1, "j10-roche");
}

// --------------------------------------------------------------------------------------------------------- j12

fn settle(host: &HostHandle) {
    let (begun, mut last) = (Instant::now(), f64::NAN);
    loop {
        assert!(begun.elapsed() < TIMEOUT, "l'hôte ne se stabilise pas");
        std::thread::sleep(Duration::from_millis(50));
        let time = host.time_tdb_s();
        if host.clock().is_paused() && time == last {
            return;
        }
        last = time;
    }
}

/// Attend que le fil de l'hôte ait traité les `Submit` envoyés. `send` ne fait que mettre l'ordre en file : `settle`
/// ne voit que l'horloge (en pause, instant stable) et peut rendre la main pendant que la file se vide (47 événements
/// sur 100 vus à la première mesure de 4a). Le journal est la seule preuve que les ordres sont traités.
fn wait_journal(host: &HostHandle, expected: usize) {
    let begun = Instant::now();
    while host.event_log().len() < expected {
        assert!(
            begun.elapsed() < TIMEOUT,
            "le journal n'atteint pas {expected} événements"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Envoie `command` et rend la durée jusqu'à la notice de fin `done` ; tout refus fait échouer le test.
fn timed(host: &HostHandle, command: HostCommand, done: fn(&HostNotice) -> bool) -> Duration {
    let _ = host.notices();
    let begun = Instant::now();
    host.send(command).expect("envoi");
    loop {
        assert!(begun.elapsed() < TIMEOUT, "aucune notice");
        for notice in host.notices() {
            assert!(
                !matches!(
                    notice,
                    HostNotice::Rejected { .. } | HostNotice::Fatal { .. }
                ),
                "{notice:?}"
            );
            if done(&notice) {
                return begun.elapsed();
            }
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Ramène le monde à la date présentée s'il est en avance sur l'horloge en pause (`SaveGame` puis `LoadGame`, qui
/// reprend exactement à cette date) : sans cela, l'empreinte D7 du monde vivant est celle d'un instant postérieur à la
/// partie (`d93_save_load_hash.rs`).
fn bring_world_to_present(host: &HostHandle, path: &std::path::Path) {
    if host.time_tdb_s() == host.present_tdb_s().0 {
        return;
    }
    let path = path.to_path_buf();
    timed(
        host,
        HostCommand::SaveGame {
            path: path.clone(),
            view: None,
        },
        |n| matches!(n, HostNotice::GameSaved(_)),
    );
    timed(host, HostCommand::LoadGame(path), |n| {
        matches!(n, HostNotice::GameLoaded(_))
    });
    settle(host);
    assert_eq!(
        host.time_tdb_s(),
        host.present_tdb_s().0,
        "monde à la date présentée"
    );
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

/// Limites de § 6.5 (EF-31b (3)) : taille <= 32 Mo (`MAX_SAVE_BYTES`), chargement <= 2 s ; au-delà de 16 Mo, une ligne
/// SUIVIS « compression v2 ».
const SIZE_LIMIT_BYTES: u64 = 32_000_000;
const COMPRESSION_V2_BYTES: u64 = 16_000_000;
const LOAD_LIMIT_S: f64 = 2.0;
const LOADS: usize = 5;
/// Dates de § 6.5 : 2000-01-01 00:00 TDB approchée, 2026-01-01, 2070-01-01 (mêmes constantes que la mesure de l'application).
const DATES: [(&str, f64); 3] = [
    ("2000-01-01", -43_200.0),
    ("2026-01-01", 820_497_600.0),
    ("2070-01-01", 2_209_032_000.0),
];

#[test]
#[ignore = "mesure U4g (§ 6.5) en release : voir la commande en tête du fichier"]
fn j12_full_set_game_size_and_load_time() {
    let profile = if cfg!(debug_assertions) {
        "test"
    } else {
        "release"
    };
    println!("j12 ({profile}) : jeu complet, hôte réel, médiane de {LOADS} chargements");
    println!(
        "| date | événements | taille (o) | hors section (o) | sections (o) | enregistrement (s) | chargement médiane (s) | min-max (s) | read_save (s) |"
    );
    println!("|---|---|---|---|---|---|---|---|---|");
    let dir = std::env::temp_dir().join(format!("pandora-u4j-j12-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dossier");
    let (mut max_size, mut max_median) = (0_u64, 0.0_f64);
    for (label, date) in DATES {
        for events in [0_usize, 100] {
            let env = Env::load();
            let index = Arc::new(
                load_index_of(&env.root, &env.ds.sources, TestMassSet::Full).expect("index full/"),
            );
            let world = {
                let build = SolarBuild {
                    root: &env.root,
                    ds: &env.ds,
                    test_masses: Some(index),
                    origin: solar_system_origin(),
                    cfg: WorldConfig {
                        snapshot_policy: SnapshotPolicy::default(),
                        threads: std::thread::available_parallelism().map_or(1, usize::from),
                    },
                };
                World::new_solar(registries(), &build, date, &mut |_| {}).expect("monde")
            };
            let moon = id_of(&world, "Moon");
            let host = spawn(world, env.root, Arc::new(env.ds)).expect("hôte");
            host.set_scenario_config(ScenarioConfig {
                app_version: "0.0.0-test".to_owned(),
                build_id: "test-build".to_owned(),
                ..ScenarioConfig::default()
            });
            host.send(HostCommand::Pause(true)).expect("pause");
            settle(&host);
            let sent_at = Instant::now();
            for k in 0..events {
                host.send(HostCommand::Submit {
                    kind: kind("modify-body"),
                    epoch_tdb_s: date + (40.0 + k as f64) * DAY_S,
                    payload: json!({ "object": moon.0, "properties": [
                        { "key": "mass", "value_si": 7.0e22 * (1.0 + 1e-6 * k as f64), "unit": "Kg" }] }),
                })
                .expect("événement");
            }
            // Les ordres sont traités dans l'ordre d'envoi par le fil de l'hôte : on attend le journal AVANT `settle`.
            let queued_for = {
                let sent = Instant::now();
                wait_journal(&host, events);
                sent.elapsed()
            };
            println!(
                "j12 : {events} événements au journal {:.0} ms après la fin des envois (envois : {:.0} ms)",
                queued_for.as_secs_f64() * 1e3,
                sent_at.elapsed().as_secs_f64() * 1e3 - queued_for.as_secs_f64() * 1e3
            );
            settle(&host);
            assert_eq!(host.event_log().len(), events, "journal");
            let path: PathBuf = dir.join(format!("{label}-{events}.pandora-save"));
            // Q3 n° 2 : l'hôte démarre en marche, le monde peut avoir pris l'avance de `LEAD_S` avant la pause ; une
            // partie reprend à la date PRÉSENTÉE (ADR-0027), donc l'empreinte de référence est prise à cette date.
            bring_world_to_present(
                &host,
                &dir.join(format!("{label}-{events}-present.pandora-save")),
            );
            let hash = host.state_hash();
            let save_s = timed(
                &host,
                HostCommand::SaveGame {
                    path: path.clone(),
                    view: None,
                },
                |n| matches!(n, HostNotice::GameSaved(_)),
            )
            .as_secs_f64();
            let total = std::fs::metadata(&path).expect("fichier").len();
            let read_begun = Instant::now();
            let file = read_save(&path).expect("lecture");
            let read_s = read_begun.elapsed().as_secs_f64();
            let sections: usize = file.sections.iter().map(Vec::len).sum();
            let loads: Vec<f64> = (0..LOADS)
                .map(|_| {
                    timed(&host, HostCommand::LoadGame(path.clone()), |n| {
                        matches!(n, HostNotice::GameLoaded(_))
                    })
                    .as_secs_f64()
                })
                .collect();
            settle(&host);
            assert_eq!(host.state_hash(), hash, "D7 identique après chargement");
            let (min, max) = (
                loads.iter().copied().fold(f64::MAX, f64::min),
                loads.iter().copied().fold(0.0, f64::max),
            );
            let med = median(loads);
            println!(
                "| {label} | {events} | {total} | {} | {sections} | {save_s:.3} | {med:.3} | {min:.3}-{max:.3} | {read_s:.3} |",
                total as usize - sections
            );
            (max_size, max_median) = (max_size.max(total), max_median.max(med));
            host.stop().expect("arrêt");
            let _ = std::fs::remove_file(&path);
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    println!(
        "j12 : taille maximale {max_size} o (limite {SIZE_LIMIT_BYTES} ; seuil compression v2 {COMPRESSION_V2_BYTES}), chargement maximal (médiane) {max_median:.3} s (limite {LOAD_LIMIT_S} s)"
    );
    assert!(max_size <= SIZE_LIMIT_BYTES, "{max_size} o");
    assert!(
        max_size <= COMPRESSION_V2_BYTES,
        "plus de 16 Mo : ouvrir la ligne SUIVIS « compression v2 »"
    );
    assert!(max_median <= LOAD_LIMIT_S, "{max_median} s");
}
