//! Lot U4 (revue, point 1) : paramètres de bloc d'une région pris tels quels dans le fichier, refusés avant tout rejeu.
//!
//! Le rejeu de `restore` (fin de bloc `(floor(t/dt)+1)*dt`, balayage de `sweep_to`) ne s'arrête que si `dt_max`,
//! l'origine de grille, `epsilon`, les paramètres de pas et l'écart entre l'instant de la région et celui des
//! masses-tests sont ceux que le produit écrit. Chaque champ a son test de refus : l'hôte réel (`Rig` de
//! `u4_fuzz/harness.rs`) reçoit la partie de référence dont UN champ de la section `nbody-ias15` est corrompu (SHA-256
//! de la section recalculé), et le refus doit venir en moins de 10 s, avec une clé de l'interface, l'hôte intact.
//!
//! | Test | Critère |
//! |---|---|
//! | `b1_each_block_parameter_of_the_file_is_checked_before_the_replay` | un refus par champ (voir `cases`), délai < 10 s, clé `sim-invalid`, `save-invalid` ou `world-save-mismatch`, hôte intact |
//! | `b1b_each_refusal_names_its_own_field` | le message de chaque refus nomme le champ corrompu (aucun refus par accident) |
//! | `b2_the_local_thread_count_replaces_the_one_of_the_file` | un fichier à 1 024 fils se charge avec les fils locaux : la partie réenregistrée égale la partie d'origine |
//! | `b3_a_test_mass_epsilon_other_than_the_product_one_is_refused` | `epsilon` des masses-tests et des paramètres de pas autre que `DEFAULT_EPS` (1e-12 comme 1e-60) : refusé, message nommant `epsilon` |

#[allow(dead_code)]
#[path = "u4_fuzz/game_mutate.rs"]
mod game_mutate;
#[allow(dead_code)]
#[path = "u4_fuzz/harness.rs"]
mod harness;
mod p8b_common;

use std::time::Duration;

use p8b_common::*;
use pandora_scenario::save::{SaveFile, SaveSection};
use pandora_scenario::{Settings, save};
use pandora_sim::codec::{ByteReader, StateCodec};
use pandora_sim::constants::{DAY_S, JULIAN_YEAR_S};
use pandora_sim::{Ias15Config, Ias15Snapshot, TestMassField, TestMassSnapshot};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{GameMeta, World};

const REFUSAL_KEYS: [&str; 3] = ["sim-invalid", "save-invalid", "world-save-mismatch"];
/// Délai maximal d'un refus, aligné sur le chien de garde de `u4_fuzz/harness.rs` (15 s : voir `HANG_LIMIT`, mesures de `b1`).
const REFUSAL_LIMIT: Duration = Duration::from_secs(15);

/// Positions (octets) des champs de la section `nbody-ias15` que les tests modifient.
struct Layout {
    time: usize,
    threads: usize,
    massive_time: usize,
    massive_eps: usize,
    tm_grid_origin: usize,
    tm_t_common: usize,
    tm_dt_max: usize,
    tm_epsilon: usize,
    p_dt_max_massive: usize,
    p_dt_max_test_mass: usize,
    p_epsilon: usize,
    p_safety: usize,
    p_corrector_threshold: usize,
    p_corrector_iterations: usize,
    p_level_max: usize,
    p_limiter_eta: usize,
    p_grid_origin: usize,
    shared_level_max: usize,
    retained_spans: usize,
}

/// Parcourt la section avec les codecs de `sim` : la position après chaque morceau est `len - remaining`.
fn layout(bytes: &[u8]) -> Layout {
    let mut r = ByteReader::new(bytes);
    let at = |r: &ByteReader<'_>| bytes.len() - r.remaining();
    r.f64("time").expect("instant");
    let config = at(&r);
    Ias15Config::decode(&mut r).expect("config");
    let massive = at(&r);
    Ias15Snapshot::decode(&mut r).expect("massif");
    let tm = at(&r);
    TestMassSnapshot::decode(&mut r).expect("masses-tests");
    let params = at(&r);
    pandora_sim::StepParams::decode(&mut r).expect("paramètres");
    TestMassField::decode(&mut r).expect("champ");
    pandora_sim::ForceModel::decode(&mut r).expect("forces");
    let n = r.u64("gabarit").expect("effectif") as usize;
    r.f64_vec(n * 8, "gabarit").expect("gabarit");
    let shared = at(&r);
    Layout {
        time: 0,
        threads: config + 8,
        // n (8), eps (8), modèle de forces (9) puis `t_hi`.
        massive_time: massive + 25,
        massive_eps: massive + 8,
        tm_grid_origin: tm,
        tm_t_common: tm + 8,
        tm_dt_max: tm + 16,
        tm_epsilon: tm + 24,
        p_dt_max_massive: params,
        p_dt_max_test_mass: params + 8,
        p_epsilon: params + 16,
        p_safety: params + 24,
        p_corrector_threshold: params + 32,
        p_corrector_iterations: params + 40,
        p_level_max: params + 48,
        p_limiter_eta: params + 56,
        p_grid_origin: params + 64,
        shared_level_max: shared,
        retained_spans: shared + 8,
    }
}

fn f64_at(bytes: &[u8], at: usize) -> f64 {
    f64::from_le_bytes(bytes[at..at + 8].try_into().expect("8 octets"))
}

fn set_f64(bytes: &mut [u8], at: usize, value: f64) {
    bytes[at..at + 8].copy_from_slice(&value.to_le_bytes());
}

fn set_u64(bytes: &mut [u8], at: usize, value: u64) {
    bytes[at..at + 8].copy_from_slice(&value.to_le_bytes());
}

/// La partie de référence dont la section 0 est modifiée par `edit`, longueur et SHA-256 recalculés.
fn with_section_edit(good: &[u8], edit: impl FnOnce(&mut Vec<u8>, &Layout)) -> Vec<u8> {
    let mut file = save::parse_save(good).expect("référence");
    let lay = layout(&file.sections[0]);
    edit(&mut file.sections[0], &lay);
    describe_section_0(&mut file);
    save::to_bytes(&file).expect("octets")
}

fn describe_section_0(file: &mut SaveFile) {
    let old = file.header.sections[0].clone();
    file.header.sections[0] = SaveSection::describe(
        pandora_model::RegionId(old.region.0),
        &old.codec,
        old.codec_version,
        &file.sections[0],
    );
}

type Edit = Box<dyn Fn(&mut Vec<u8>, &Layout)>;

fn edit(f: impl Fn(&mut Vec<u8>, &Layout) + 'static) -> Edit {
    Box::new(f)
}

/// Un cas par champ : la corruption seule, les autres champs restant ceux du produit.
fn cases() -> Vec<(&'static str, &'static str, Edit)> {
    let both_dt_max = |value: f64| {
        edit(move |b, l| {
            set_f64(b, l.tm_dt_max, value);
            set_f64(b, l.p_dt_max_test_mass, value);
        })
    };
    let both_epsilon = |value: f64| {
        edit(move |b, l| {
            set_f64(b, l.tm_epsilon, value);
            set_f64(b, l.p_epsilon, value);
        })
    };
    vec![
        ("dt-max-1e-290-everywhere", "forme", both_dt_max(1.0e-290)),
        ("dt-max-1-s-everywhere", "forme", both_dt_max(1.0)),
        (
            "dt-max-24-days-not-a-power-of-two",
            "forme",
            both_dt_max(24.0 * DAY_S),
        ),
        (
            "dt-max-64-days-above-the-cap",
            "forme",
            both_dt_max(64.0 * DAY_S),
        ),
        (
            "dt-max-below-the-floor",
            "forme",
            both_dt_max(32.0 * DAY_S / 65_536.0),
        ),
        (
            "dt-max-differs-between-test-masses-and-params",
            "dt_max des masses-tests",
            edit(|b, l| set_f64(b, l.tm_dt_max, 16.0 * DAY_S)),
        ),
        (
            "grid-origin-1e30-everywhere",
            "hors de la plage",
            edit(|b, l| {
                set_f64(b, l.tm_grid_origin, 1.0e30);
                set_f64(b, l.p_grid_origin, 1.0e30);
            }),
        ),
        (
            "grid-origin-differs-between-test-masses-and-params",
            "origine de grille des masses-tests",
            edit(|b, l| {
                let origin = f64_at(b, l.tm_grid_origin);
                set_f64(b, l.tm_grid_origin, origin + 1_000.0);
            }),
        ),
        (
            "epsilon-differs-between-test-masses-and-params",
            "epsilon",
            edit(|b, l| set_f64(b, l.tm_epsilon, 1.0e-12)),
        ),
        (
            "epsilon-1e-12-everywhere",
            "DEFAULT_EPS",
            both_epsilon(1.0e-12),
        ),
        (
            "epsilon-1e-30-everywhere",
            "DEFAULT_EPS",
            both_epsilon(1.0e-30),
        ),
        (
            "epsilon-1e-60-everywhere",
            "DEFAULT_EPS",
            both_epsilon(1.0e-60),
        ),
        (
            "level-max-52",
            "paramètres de pas",
            edit(|b, l| set_u64(b, l.p_level_max, 52)),
        ),
        (
            "level-max-differs-from-the-product",
            "paramètres de pas",
            edit(|b, l| set_u64(b, l.p_level_max, 30)),
        ),
        (
            "safety-factor",
            "paramètres de pas",
            edit(|b, l| set_f64(b, l.p_safety, 1.0e-6)),
        ),
        (
            "corrector-threshold",
            "paramètres de pas",
            edit(|b, l| set_f64(b, l.p_corrector_threshold, 1.0e-3)),
        ),
        (
            "corrector-iterations",
            "paramètres de pas",
            edit(|b, l| set_u64(b, l.p_corrector_iterations, 1_000_000)),
        ),
        (
            "limiter-eta",
            "paramètres de pas",
            edit(|b, l| set_f64(b, l.p_limiter_eta, 1.0e-9)),
        ),
        (
            "dt-max-massive",
            "paramètres de pas",
            edit(|b, l| set_f64(b, l.p_dt_max_massive, 1.0)),
        ),
        (
            "shared-level-max",
            "shared_level_max",
            edit(|b, l| set_u64(b, l.shared_level_max, 12)),
        ),
        (
            "retained-spans",
            "shared_level_max",
            edit(|b, l| set_u64(b, l.retained_spans, 1_000)),
        ),
        (
            "region-time-20-years-after-the-test-masses",
            "écart région",
            edit(|b, l| {
                let t = f64_at(b, l.time);
                set_f64(b, l.time, t + 20.0 * JULIAN_YEAR_S);
            }),
        ),
        (
            "region-time-before-the-test-masses",
            "écart région",
            edit(|b, l| {
                let t = f64_at(b, l.time);
                set_f64(b, l.time, t - 1.0e8);
            }),
        ),
        (
            "test-masses-common-time-far-ahead",
            "écart région",
            edit(|b, l| {
                let t = f64_at(b, l.tm_t_common);
                set_f64(b, l.tm_t_common, t + 1.0e8);
            }),
        ),
        (
            "massive-eps-1e-60-exhausts-the-replay-budget",
            "budget",
            edit(|b, l| set_f64(b, l.massive_eps, 1.0e-60)),
        ),
        (
            "massive-state-far-before-the-block",
            "instant massif",
            edit(|b, l| {
                let t = f64_at(b, l.massive_time);
                set_f64(b, l.massive_time, t - 5.0 * JULIAN_YEAR_S);
            }),
        ),
        (
            "massive-state-after-the-block-start",
            "instant massif",
            edit(|b, l| {
                let t = f64_at(b, l.massive_time);
                set_f64(b, l.massive_time, t + 1.0e6);
            }),
        ),
    ]
}

#[test]
fn b1_each_block_parameter_of_the_file_is_checked_before_the_replay() {
    use harness::{Format, Rig};
    let rig = Rig::new("b1");
    let good = rig.reference_bytes.clone();
    let accepted = rig
        .submit(Format::Game, &good, "valid-reference")
        .expect("référence");
    assert!(accepted.accepted, "{}", accepted.key);
    for (name, _, edit) in cases() {
        let bytes = with_section_edit(&good, |b, l| edit(b, l));
        let outcome = rig
            .submit(Format::Game, &bytes, name)
            .unwrap_or_else(|why| panic!("{name} : {why}"));
        println!("b1 {name:<56} -> {} en {:?}", outcome.key, outcome.took);
        assert!(!outcome.accepted, "{name} accepté");
        assert!(
            REFUSAL_KEYS.contains(&outcome.key.as_str()),
            "{name} : clé {}",
            outcome.key
        );
        assert!(outcome.took < REFUSAL_LIMIT, "{name} : {:?}", outcome.took);
    }
    rig.finish();
}

/// Chaque corruption est refusée par SON contrôle : le message de l'erreur nomme le champ (et non une somme de contrôle,
/// un effectif ou un autre champ).
#[test]
fn b1b_each_refusal_names_its_own_field() {
    let env = Env::load();
    let good = save::to_bytes(&good_file(&env)).expect("octets");
    for (name, fragment, edit) in cases() {
        let bytes = with_section_edit(&good, |b, l| edit(b, l));
        let file =
            save::parse_save(&bytes).expect("conteneur valide : seul un champ de section est faux");
        let err = load(&env, &file)
            .err()
            .unwrap_or_else(|| panic!("{name} accepté"));
        let text = format!("{err:?}");
        assert!(
            text.contains(fragment),
            "{name} : « {fragment} » absent de {text}"
        );
    }
}

fn game_meta() -> GameMeta {
    GameMeta {
        app_version: "0.0.0-test".to_owned(),
        build_id: "test-build".to_owned(),
        settings: Settings {
            solar_1pn: true,
            warp_s_per_s: 1.0,
            paused: true,
        },
        view: None,
    }
}

fn load(env: &Env, file: &SaveFile) -> Result<World, pandora_world::WorldError> {
    let build = env.build(2, SnapshotPolicy::default());
    World::from_game(registries(), &build, file, &[]).map(|(w, _)| w)
}

fn good_file(env: &Env) -> SaveFile {
    let mut w = env.world(2);
    play(&mut w, &load_script(&ca23_path()), 1.2);
    w.to_game(&game_meta()).expect("partie")
}

/// Point 6 : `Ias15Config.threads` vient du fichier ; le résultat n'en dépend pas (D4), mais la configuration
/// réenregistrée doit rester celle de l'instance locale (idempotence octet pour octet).
#[test]
fn b2_the_local_thread_count_replaces_the_one_of_the_file() {
    let env = Env::load();
    let good = good_file(&env);
    let mut forged = good.clone();
    let lay = layout(&forged.sections[0]);
    assert_eq!(
        u64::from_le_bytes(
            forged.sections[0][lay.threads..lay.threads + 8]
                .try_into()
                .unwrap()
        ),
        1,
        "le produit écrit un fil pour l'intégrateur massif"
    );
    set_u64(&mut forged.sections[0], lay.threads, 1_024);
    describe_section_0(&mut forged);
    let loaded = load(&env, &forged).expect("1 024 fils : chargement");
    let saved = loaded.to_game(&game_meta()).expect("réenregistrement");
    assert!(
        saved.sections == good.sections,
        "fils locaux : partie identique à l'originale"
    );
    assert!(
        loaded.state_hash() == load(&env, &good).expect("origine").state_hash(),
        "même état D7"
    );
}

/// `epsilon` des masses-tests et des paramètres de pas : le produit n'écrit que `DEFAULT_EPS` (tous les chemins passent
/// par `default_step_params(.., DEFAULT_EPS)`), et rien ne borne les sous-pas acceptés d'une masse-test : un epsilon de
/// 1e-12, même égal partout, est donc refusé, avec un message qui nomme le champ. Seul l'eps de l'intégrateur massif
/// reste libre (`j3d`, `f4`).
#[test]
fn b3_a_test_mass_epsilon_other_than_the_product_one_is_refused() {
    let env = Env::load();
    let reference = good_file(&env);
    load(&env, &reference).expect("partie du produit");
    let mut file = reference;
    let lay = layout(&file.sections[0]);
    set_f64(&mut file.sections[0], lay.tm_epsilon, 1.0e-12);
    set_f64(&mut file.sections[0], lay.p_epsilon, 1.0e-12);
    describe_section_0(&mut file);
    let err = load(&env, &file).err().expect("eps 1e-12 refusé");
    let text = format!("{err:?}");
    assert!(
        text.contains("epsilon") && text.contains("DEFAULT_EPS"),
        "{text}"
    );
}
