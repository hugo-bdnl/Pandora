//! Revue U4, budget de rejeu UNIQUE par chargement de fichier (`region/nbody_replay.rs`) : un fichier hostile au SHA-256
//! recalculé ne bloque pas le fil de l'hôte plus de 10 s (ADR-0027, EF-31b), quelle que soit la combinaison de régions,
//! de corps massifs et de masses-tests ; un fichier légitime n'est jamais refusé.
//!
//! | Test | Critère |
//! |---|---|
//! | `n3a_three_regions_at_sixty_percent_each_are_refused_fast` | contournement A : 3 régions N-corps dont chacune consomme environ 60 % du budget (un budget par région acceptait chacune, 64 régions donnaient 2,5 à 4,5 min) : refus `budget` en moins de 10 s |
//! | `n3b_a_few_hundred_particles_in_a_tight_orbit_are_refused_fast` | contournement B : quelques centaines de particules sur une orbite de 560 s autour d'un corps massif léger, `epsilon` et `dt_max` du produit (les sous-pas des masses-tests n'étaient pas comptés) : refus `budget` en moins de 10 s |
//! | `n3c_the_reference_game_and_the_full_demo_game_are_still_accepted` | la partie de référence et la partie de démo livrée (jeu complet, 10 000 masses-tests) se chargent |
//! | `n4a_tens_of_thousands_of_armed_checks_are_refused_by_the_budget` | passe 3, C : 65 000 examens armés `None` sur 10 000 masses-tests : refus `budget` |
//! | `n4a2_more_armed_checks_than_the_product_can_arm_are_refused_at_decode` | 300 000 examens armés : refus au décodage |
//! | `n4b_tens_of_thousands_of_remove_events_are_refused_fast` | passe 3 : 19 500 paires retrait/ajout sur 40 000 masses-tests : refus `budget` |
//! | `n4c_many_retroactive_property_events_on_a_dense_particle_are_refused_fast` | passe 3 : 100 000 changements de propriétés rétroactifs sur une particule à 262 000 sous-pas : refus `budget` |
//! | `n3d_the_legitimate_sixteen_day_block_variant_is_accepted` | témoin positif : `dt_max` de 16 j (forme du produit, `32 j / 2^k`) accepté, partie réenregistrée identique à une relecture directe |
//!
//! Même motif que les `n2_*` de `nbody_load_check.rs` : un fil et `recv_timeout`, aucune horloge (règle D5).

#[allow(dead_code)]
#[path = "u4_fuzz/game_mutate.rs"]
mod game_mutate;
#[allow(dead_code)]
#[path = "u4_fuzz/harness.rs"]
mod harness;
mod p8b_common;

use std::sync::mpsc;
use std::time::Duration;

use p8b_common::*;
use pandora_data::testmasses::{TestMassSet, load_index_of};
use pandora_model::{DynamicsRole, ObjectId, RegionId, StateVector};
use pandora_scenario::save::{self, SaveFile, SaveSection};
use pandora_scenario::{Settings, TestMassSetName};
use pandora_sim::constants::{AU_M, DAY_S, DEFAULT_EPS, GM_SUN_M3_PER_S2};
use pandora_sim::det_math::{cos, sin};
use pandora_sim::{ForceKernel, ForceModel, Ias15, Ias15Config};
use pandora_world::region::nbody::default_step_params;
use pandora_world::region::{NBodyRegion, RegionPropagator};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::world::{RegionBody, RegionBuild};
use pandora_world::{GameMeta, World, WorldError};

/// Délai de refus exigé (ADR-0027, EF-31b).
const REFUSAL_LIMIT: Duration = Duration::from_secs(10);

/// `epsilon` de l'intégrateur massif de la région de `n3a` : celui où le rejeu de la partie de référence (14 corps massifs au
/// global, comme le produit à systèmes vivants) consomme environ 60 % du budget. Lot 1g (R29, budget de 25 millions d'unités
/// au lieu de 17) : 1e-31 ne donne plus que 41 % ou moins (trois régions tenaient dans le budget) ; 3e-34 donne de 13 à 19 millions
/// d'unités (52 à 76 % ; bornes déduites des refus : une région tient, trois dépassent 25 millions, la consommation croît comme
/// `eps^(-1/7)`, voir le calibrage de `nbody_replay.rs`).
const EPS_SIXTY_PERCENT: f64 = 3.0e-34;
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

fn good_file(env: &Env) -> SaveFile {
    let mut w = env.world(2);
    play(&mut w, &load_script(&ca23_path()), 1.2);
    w.to_game(&game_meta()).expect("partie")
}

fn load(env: &Env, file: &SaveFile) -> Result<World, WorldError> {
    let build = env.build(2, SnapshotPolicy::default());
    World::from_game(registries(), &build, file, &[]).map(|(w, _)| w)
}

/// Remplace la section `k` (région `k`) par `bytes`, en-tête recalculé (longueur et SHA-256).
fn set_section(file: &mut SaveFile, k: usize, bytes: Vec<u8>) {
    let old = file.header.sections[k].clone();
    file.header.sections[k] = SaveSection::describe(
        RegionId(old.region.0),
        &old.codec,
        old.codec_version,
        &bytes,
    );
    file.sections[k] = bytes;
}

/// Charge `file` sur un fil : `Some(message)` du refus, `None` si la partie est acceptée ; panique si l'appel ne rend pas
/// la main en [`REFUSAL_LIMIT`] (le fil abandonné s'arrête avec le processus de test).
fn refusal_in_time(file: SaveFile, what: &'static str) -> Option<String> {
    refusal_in_time_on(Env::load, file, what)
}

/// Comme [`refusal_in_time`], sur la scène que construit `scene` : celle dont le fichier est tiré (le champ zonal du fichier est
/// confronté à la scène chargée, revue du lot 1g, m1).
fn refusal_in_time_on(scene: fn() -> Env, file: SaveFile, what: &'static str) -> Option<String> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let env = scene();
        let outcome = load(&env, &file).err().map(|e| format!("{e:?}"));
        let _ = tx.send(outcome);
    });
    rx.recv_timeout(REFUSAL_LIMIT).unwrap_or_else(|_| {
        panic!("{what} : World::from_game ne rend pas la main en {REFUSAL_LIMIT:?}")
    })
}

// ------------------------------------------------------------------------------------------------------------ n3a

/// Position (octets) de `eps` du snapshot de l'intégrateur massif dans une section `nbody-ias15` (voir
/// `u4_game_refusals_more.rs`) : instant (8), `Ias15Config`, puis effectif (8), `eps`.
fn massive_eps_at(section: &[u8]) -> usize {
    use pandora_sim::codec::{ByteReader, StateCodec};
    let mut r = ByteReader::new(section);
    r.f64("t").expect("instant");
    Ias15Config::decode(&mut r).expect("config");
    section.len() - r.remaining() + 8
}

/// La partie de référence à `regions` régions N-corps identiques : la région 0 est la vraie, les suivantes portent la
/// même section (même `eps` massif) et AUCUN objet (`locals` vide) : leur rejeu est complet, le désaccord avec les
/// objets n'est vu qu'après (le contrôle de `locals` suit `instantiate`), donc ce que le budget ne refuserait pas serait
/// refusé par `world-save-mismatch`, pas par le budget.
fn file_of_identical_regions(good: &SaveFile, regions: usize, eps: f64) -> SaveFile {
    let mut file = good.clone();
    let mut section = file.sections[0].clone();
    let at = massive_eps_at(&section);
    section[at..at + 8].copy_from_slice(&eps.to_le_bytes());
    set_section(&mut file, 0, section.clone());
    let first = file.header.regions[0].clone();
    let last_id = file.header.regions.last().expect("région").id.0;
    for k in 1..regions {
        let mut region = first.clone();
        region.id = RegionId(last_id + k as u32);
        file.header.regions.push(region.clone());
        file.header.locals.push(Vec::new());
        let entry = file.header.sections[0].clone();
        file.header.sections.push(SaveSection::describe(
            region.id,
            &entry.codec,
            entry.codec_version,
            &section,
        ));
        file.sections.push(section.clone());
    }
    file
}

#[test]
fn n3a_three_regions_at_sixty_percent_each_are_refused_fast() {
    let env = Env::load_e11();
    let good = good_file(&env);
    // Chaque région seule tient dans le budget : le fichier à une région est accepté (ce que faisait déjà le budget par
    // région, sans que 64 régions soient jamais refusées).
    let single = file_of_identical_regions(&good, 1, EPS_SIXTY_PERCENT);
    load(&env, &single).expect("une région à 60 % du budget : acceptée");
    let three = file_of_identical_regions(&good, 3, EPS_SIXTY_PERCENT);
    let message =
        refusal_in_time_on(Env::load_e11, three, "3 régions à 60 %").expect("refus attendu");
    assert!(message.contains("budget"), "{message}");
}

// ------------------------------------------------------------------------------------------------------------ n3b

fn circular(gm: f64, a_m: f64, phase: f64) -> StateVector {
    let v = (gm / a_m).sqrt();
    StateVector {
        position_m: [a_m * cos(phase), a_m * sin(phase), 0.0],
        velocity_m_per_s: [-v * sin(phase), v * cos(phase), 0.0],
    }
}

/// GM du corps léger (de l'ordre de Cérès) et rayon d'orbite des particules : période `2 pi sqrt(r^3 / GM)` = 560 s.
const LIGHT_GM_M3_PER_S2: f64 = 1.0e10;
const ORBIT_M: f64 = 4.3e4;

/// Soleil, un corps léger à 1 au et `particles` masses-tests sur des orbites de 560 s autour de lui (rayons étalés de
/// 10 %, phases distinctes).
fn tight_orbit_region(particles: usize) -> NBodyRegion<Ias15> {
    region_with(particles, true)
}

/// Comme [`tight_orbit_region`] ; `tight` faux : les masses-tests sont sur des orbites solaires circulaires de 2,5 au
/// et plus (quelques sous-pas par bloc : le travail n'est pas dans la propagation).
fn region_with(particles: usize, tight: bool) -> NBodyRegion<Ias15> {
    let body = |id: u64, role, state, gm, radius_m| RegionBody {
        id: ObjectId(id),
        role,
        state,
        gm_m3_per_s2: gm,
        radius_m,
    };
    let rest = StateVector {
        position_m: [0.0; 3],
        velocity_m_per_s: [0.0; 3],
    };
    let host = circular(GM_SUN_M3_PER_S2, AU_M, 0.5);
    let mut bodies = vec![
        body(0, DynamicsRole::Massive, rest, GM_SUN_M3_PER_S2, 7.0e8),
        body(1, DynamicsRole::Massive, host, LIGHT_GM_M3_PER_S2, 1.0e3),
    ];
    for k in 0..particles {
        let a = ORBIT_M * (1.0 + 0.1 * (k % 10) as f64 / 10.0);
        let rel = circular(LIGHT_GM_M3_PER_S2, a, 0.37 * k as f64);
        let state = if tight {
            StateVector {
                position_m: std::array::from_fn(|i| host.position_m[i] + rel.position_m[i]),
                velocity_m_per_s: std::array::from_fn(|i| {
                    host.velocity_m_per_s[i] + rel.velocity_m_per_s[i]
                }),
            }
        } else {
            circular(
                GM_SUN_M3_PER_S2,
                (2.5 + 1.0e-4 * k as f64) * AU_M,
                0.37 * k as f64,
            )
        };
        bodies.push(body(
            100 + k as u64,
            DynamicsRole::TestMass,
            state,
            0.0,
            0.0,
        ));
    }
    let build = RegionBuild {
        non_gravity: Vec::new(),
        flat_planets: Default::default(),
        zonal: None,
        systems: None,
        t0_tdb_s: 0.0,
        grid_epoch_tdb_s: 0.0,
        primary: Some(ObjectId(0)),
        solar_1pn: true,
        test_mass_categories: Vec::new(),
        bodies,
    };
    NBodyRegion::new(
        &build,
        Ias15::new(Ias15Config::default()).expect("intégrateur"),
        ForceModel {
            kernel: ForceKernel::Pairwise,
            solar_1pn: true,
        },
        default_step_params(0.0, DEFAULT_EPS),
        1,
    )
    .expect("région")
}

/// La section d'une région à l'instant de sa construction (aucun bloc n'est propagé : la fabriquer est immédiat), dont
/// l'instant de la région est avancé de 10 j : le rejeu valide le bloc entier de 32 j, `0 <= t_r - t_c <= dt_max`
/// (contrôle de `nbody_load_check.rs`). Tout est donc légitime, `epsilon` et `dt_max` compris, sauf le travail.
fn hostile_section(particles: usize) -> Vec<u8> {
    section_ten_days_ahead(&tight_orbit_region(particles))
}

fn section_ten_days_ahead(region: &NBodyRegion<Ias15>) -> Vec<u8> {
    let snapshot = RegionPropagator::snapshot(region);
    let mut bytes = Vec::new();
    snapshot.encode(&mut bytes);
    bytes[0..8].copy_from_slice(&(10.0 * DAY_S).to_le_bytes());
    bytes
}

#[test]
fn n3b_a_few_hundred_particles_in_a_tight_orbit_are_refused_fast() {
    let env = Env::load();
    let mut file = good_file(&env);
    set_section(&mut file, 0, hostile_section(300));
    let message = refusal_in_time(file, "300 particules à 560 s").expect("refus attendu");
    assert!(message.contains("budget"), "{message}");
}

// ------------------------------------------------------------------------------------------------------------ n4

// Revue U4, passe 3 : le rejeu ne se réduit pas aux pas. Un fichier au SHA-256 recalculé peut aussi porter des examens
// armés, des événements de bloc, des listes... dont le rejeu n'est ni un pas massif ni un sous-pas. Les tests qui suivent
// partent d'une vraie région (légitime à tout point de vue : `epsilon`, `dt_max`, instants) et remplacent, dans la partie
// `TestMassSnapshot` de la section, une collection par une collection hostile. Aucune ne tient dans le budget.

/// Positions (octets) des morceaux d'une section `nbody-ias15` d'une région fraîche (ni événement ni examen armé).
struct TmLayout {
    particles: usize,
    events_count: usize,
    armed_count: usize,
    end: usize,
}

const PARTICLE_BYTES: usize = 56 * 8 + 1 + 2 * 8 + 1 + 8;
/// Position du rayon et du GM de la masse-test dans une particule : après 56 `f64` et `first_step`.
const PROPS_AT: usize = 56 * 8 + 1;

fn tm_layout(section: &[u8]) -> TmLayout {
    use pandora_sim::codec::{ByteReader, StateCodec};
    use pandora_sim::{Ias15Snapshot, TestMassSnapshot};
    let mut r = ByteReader::new(section);
    let at = |r: &ByteReader<'_>| section.len() - r.remaining();
    r.f64("t").unwrap();
    Ias15Config::decode(&mut r).unwrap();
    Ias15Snapshot::decode(&mut r).unwrap();
    let start = at(&r);
    TestMassSnapshot::decode(&mut r).unwrap();
    let end = at(&r);
    let layout = TmLayout {
        particles: start + 4 * 8 + 8,
        events_count: end - 16,
        armed_count: end - 8,
        end,
    };
    let count = |at: usize| u64::from_le_bytes(section[at..at + 8].try_into().unwrap());
    assert_eq!(
        count(layout.events_count),
        0,
        "région fraîche : aucun événement"
    );
    assert_eq!(
        count(layout.armed_count),
        0,
        "région fraîche : aucun examen armé"
    );
    layout
}

/// La section avec `events` (`n_events` événements) et `armed` (`n_armed` examens armés) à la place des listes vides.
fn splice_lists(
    section: &[u8],
    (events, n_events): (&[u8], u64),
    (armed, n_armed): (&[u8], u64),
) -> Vec<u8> {
    let l = tm_layout(section);
    let mut out = section[..l.events_count].to_vec();
    out.extend_from_slice(&n_events.to_le_bytes());
    out.extend_from_slice(events);
    out.extend_from_slice(&n_armed.to_le_bytes());
    out.extend_from_slice(armed);
    out.extend_from_slice(&section[l.end..]);
    out
}

/// Rayon et GM de chaque masse-test : l'examen de Roche (`tidal_entries_at`) n'est pas un retour immédiat.
fn with_particle_props(mut section: Vec<u8>, particles: usize, radius_m: f64, gm: f64) -> Vec<u8> {
    let l = tm_layout(&section);
    for k in 0..particles {
        let at = l.particles + k * PARTICLE_BYTES + PROPS_AT;
        section[at..at + 8].copy_from_slice(&radius_m.to_le_bytes());
        section[at + 8..at + 16].copy_from_slice(&gm.to_le_bytes());
    }
    section
}

fn refused_by_the_budget(section: Vec<u8>, what: &'static str) {
    let env = Env::load();
    let mut file = good_file(&env);
    set_section(&mut file, 0, section);
    let message = refusal_in_time(file, what).expect("refus attendu");
    assert!(message.contains("budget"), "{what} : {message}");
}

/// Un examen armé : instant commun (0 s), particules `None`, corps `None` : 10 octets.
fn armed_all_particles(count: usize) -> Vec<u8> {
    (0..count)
        .flat_map(|_| {
            let mut one = 0.0_f64.to_le_bytes().to_vec();
            one.extend_from_slice(&[0, 0]);
            one
        })
        .collect()
}

/// C (revue de `6e75064`) : des dizaines de milliers d'examens armés « toutes les particules » à l'instant commun, le
/// plus que le décodeur admet. `run_armed_checks` les exécutait tous, sans rien prélever : 65 000 examens x 10 000
/// masses-tests = 6,5 x 10^8 évaluations de Roche (une minute ; vu rouge à 300 000 examens, 3 x 10^9 : minutes, à
/// 32 Mo des heures). Le produit n'en arme qu'un par événement.
#[test]
fn n4a_tens_of_thousands_of_armed_checks_are_refused_by_the_budget() {
    let particles = 10_000;
    let section = with_particle_props(
        section_ten_days_ahead(&region_with(particles, false)),
        particles,
        1.0e3,
        1.0e10,
    );
    let hostile = splice_lists(&section, (&[], 0), (&armed_all_particles(65_000), 65_000));
    refused_by_the_budget(hostile, "65 000 examens armés");
}

/// Au-delà de ce que le produit arme (65 536), le décodeur refuse sans rejeu : le nombre d'examens est borné par une
/// constante, pas par la longueur du fichier (300 000 examens tiennent dans 3 Mo).
#[test]
fn n4a2_more_armed_checks_than_the_product_can_arm_are_refused_at_decode() {
    let section = section_ten_days_ahead(&region_with(100, false));
    let hostile = splice_lists(&section, (&[], 0), (&armed_all_particles(300_000), 300_000));
    let env = Env::load();
    let mut file = good_file(&env);
    set_section(&mut file, 0, hostile);
    let message = refusal_in_time(file, "300 000 examens armés").expect("refus attendu");
    assert!(message.contains("examens armés"), "{message}");
}

/// Retraits en série : chaque `Event::Remove` déplace les tableaux de la taille du jeu (`particles.remove`, une copie de
/// 474 octets par particule suivante). 19 500 paires retrait de la particule 0 et ajout à l'état commun (le nombre de
/// masses-tests reste celui des `locals`) sur 40 000 masses-tests : des dizaines de secondes.
#[test]
fn n4b_tens_of_thousands_of_remove_events_are_refused_fast() {
    let particles = 40_000;
    let section = section_ten_days_ahead(&region_with(particles, false));
    // Le bloc validé finit à 32 j : un ajout à cet instant n'a pas de propagation à faire.
    let block_end_s = 32.0 * DAY_S;
    let pair: Vec<u8> = {
        let mut one = 2_u64.to_le_bytes().to_vec();
        one.extend_from_slice(&0_u64.to_le_bytes());
        one.extend_from_slice(&0_u64.to_le_bytes());
        for value in [block_end_s, 4.0e11, 0.0, 0.0, 0.0, 1.0e4, 0.0, 0.0, 0.0] {
            one.extend_from_slice(&f64::to_le_bytes(value));
        }
        one
    };
    let events: Vec<u8> = (0..19_500).flat_map(|_| pair.clone()).collect();
    let hostile = splice_lists(&section, (&events, 39_000), (&[], 0));
    refused_by_the_budget(hostile, "19 500 paires retrait et ajout");
}

/// Changements de propriétés rétroactifs : chacun refait la détection sur CHAQUE enregistrement dense de la particule
/// (`scan_records`), sans rien prélever. Une particule à 262 000 sous-pas par bloc et 100 000 événements : des heures.
#[test]
fn n4c_many_retroactive_property_events_on_a_dense_particle_are_refused_fast() {
    let section = section_ten_days_ahead(&tight_orbit_region(1));
    let events: Vec<u8> = (0..100_000)
        .flat_map(|_| {
            let mut one = 3_u64.to_le_bytes().to_vec();
            one.extend_from_slice(&0_u64.to_le_bytes());
            one.extend_from_slice(&100.0_f64.to_le_bytes());
            one.extend_from_slice(&10.0_f64.to_le_bytes());
            one.extend_from_slice(&1.0_f64.to_le_bytes());
            one
        })
        .collect();
    let hostile = splice_lists(&section, (&events, 100_000), (&[], 0));
    refused_by_the_budget(hostile, "100 000 changements de propriétés");
}

// ------------------------------------------------------------------------------------------------------------ n3c

#[test]
fn n3c_the_reference_game_and_the_full_demo_game_are_still_accepted() {
    let env = Env::load();
    let good = good_file(&env);
    let reference = load(&env, &good).expect("partie de référence");
    assert_eq!(
        reference
            .to_game(&game_meta())
            .expect("réenregistrement")
            .sections,
        good.sections,
        "la partie de référence se recharge à l'identique"
    );
    // Partie de démo livrée : jeu complet de masses-tests (hors git : un clone neuf ne l'a pas).
    let demo = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../data/saves/demo-meteor-moon.pandora-save");
    let full = load_index_of(&env.root, &env.ds.sources, TestMassSet::Full);
    let (Ok(index), true) = (full, demo.exists()) else {
        eprintln!("n3c : jeu complet ou partie de démo absents, volet démo non joué");
        return;
    };
    let file = save::read_save(&demo).expect("partie de démo");
    assert_eq!(file.header.test_mass_set, Some(TestMassSetName::Full));
    let mut build = env.build(2, SnapshotPolicy::default());
    build.test_masses = Some(std::sync::Arc::new(index));
    World::from_game(registries(), &build, &file, &[]).expect("partie de démo complète");
}

// ------------------------------------------------------------------------------------------------------------ n3d

/// Position de `dt_max` des masses-tests et des paramètres de pas (voir `u4_game_refusals_more.rs`) : l'ancien `b3` jouait
/// le rôle de témoin positif avant d'être inversé en refus de `epsilon`.
#[test]
fn n3d_the_legitimate_sixteen_day_block_variant_is_accepted() {
    use pandora_sim::codec::{ByteReader, StateCodec};
    use pandora_sim::{Ias15Snapshot, StepParams, TestMassSnapshot};
    let env = Env::load();
    let good = good_file(&env);
    let mut file = good.clone();
    let section = &mut file.sections[0];
    let mut r = ByteReader::new(section);
    let at = |r: &ByteReader<'_>, len: usize| len - r.remaining();
    r.f64("t").unwrap();
    Ias15Config::decode(&mut r).unwrap();
    Ias15Snapshot::decode(&mut r).unwrap();
    let tm = at(&r, section.len());
    TestMassSnapshot::decode(&mut r).unwrap();
    let params = at(&r, section.len());
    StepParams::decode(&mut r).unwrap();
    let sixteen_days = (16.0 * DAY_S).to_le_bytes();
    section[tm + 16..tm + 24].copy_from_slice(&sixteen_days);
    section[params + 8..params + 16].copy_from_slice(&sixteen_days);
    let bytes = section.clone();
    set_section(&mut file, 0, bytes);
    let loaded = load(&env, &file).expect("dt_max de 16 j : variante légitime acceptée");
    let direct = load(&env, &file).expect("seconde lecture");
    assert_eq!(
        loaded.state_hash(),
        direct.state_hash(),
        "chargement déterministe"
    );
    assert!(
        loaded.to_game(&game_meta()).is_ok(),
        "la partie chargée se réenregistre"
    );
}

/// Mesure manuelle (CA-143, lot 1g) : charge seule l'entrée de partie la plus lente d'une campagne de fuzz
/// (`PANDORA_FUZZ_REPLAY_INPUT`) directement par `World::from_game` et écrit le refus complet et la durée.
#[test]
#[ignore = "mesure manuelle : PANDORA_FUZZ_REPLAY_INPUT=<fichier>"]
fn n9_the_slowest_fuzz_input_loaded_alone() {
    let Some(path) = std::env::var_os("PANDORA_FUZZ_REPLAY_INPUT") else {
        eprintln!("PANDORA_FUZZ_REPLAY_INPUT absente : rien à charger");
        return;
    };
    let file = match save::read_save(std::path::Path::new(&path)) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("SLOWEST lecture : {e:?}");
            return;
        }
    };
    let env = Env::load();
    let begin = std::time::Instant::now();
    let outcome = load(&env, &file);
    eprintln!(
        "SLOWEST {:.1} ms : {:?}",
        begin.elapsed().as_secs_f64() * 1000.0,
        outcome.err()
    );
}
