//! D93 : le coût de `World::publish_reporting` sous le verrou (CA-84) et l'équivalence de l'état publié avant et après le
//! correctif.
//!
//! - `published_state_on_the_e11_scene_is_the_d93_reference` : la référence indépendante. Scène d'E1.1 (`load_e11_scene`,
//!   14 corps massifs, jeu COMPLET de 10 000 masses-tests, 2026-01-01 + 40 j, image à +25 j et image à l'instant du
//!   monde) : empreintes SHA-256 `GOLDEN_E11`, calculées avec ce fichier sur le code d'AVANT le correctif D93 (commit
//!   `35e665d`, arbre propre côté `crates/world/src`), puis recopiées ici (`aea07f0`) : elles ne sortent pas du code
//!   corrigé. Monde et vue.
//! - `published_state_is_unchanged_by_d93` : mêmes lectures sur le monde du produit à 26 corps (E1.2 lot 1a) :
//!   empreintes `GOLDEN`, mesurées avec le code actuel (elles changent avec le contenu du monde, pas avec le code de
//!   publication, ce que prouve le test précédent).
//! - `published_state_matches_the_per_object_reads` : même image, relue objet par objet par `state_at` (chemin public
//!   indépendant de `publish_reporting`).
//! - D94 (ADR-0028) : les trois premiers tests passent aussi par `PublishView` (`World::publication_view`) : mêmes
//!   empreintes `GOLDEN`, mêmes lectures objet par objet, même cas avec objet créé. Le monde et la vue ne partagent que
//!   le code de lecture (`publish_view.rs`), pas les données copiées.
//! - `d94_host_pipeline` (ignoré) : banc de `request_frame` / `take_frame` (amendement 1 d'ADR-0028, étape B), voir son doc.
//! - `d93_publish_cost` (ignoré) : médiane et p99 de `publish_reporting`, profil release :
//!   `cargo nextest run -p pandora-world --release --locked --run-ignored ignored-only -E 'test(d93_publish_cost)' --no-capture`

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use pandora_data::testmasses::{TestMassSet, load_index_of};
use pandora_data::{DataRoot, DataSet, load, load_e11_scene, locate_root};
use pandora_model::DynamicsRole;
use pandora_model::galactic::solar_system_origin;
use pandora_sim::constants::DAY_S;
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{FrameState, PublishView, SolarBuild, World, WorldConfig};
use sha2::{Digest, Sha256};

const T0_TDB_S: f64 = 820_497_600.0;
const ADVANCE_S: f64 = 40.0 * DAY_S;
const SAMPLE_S: f64 = 25.0 * DAY_S;

/// Empreintes : image à `T0 + 25 j`, puis image à l'instant du monde, monde à 26 corps massifs (E1.2 lot 1a).
///
/// Historique : les empreintes d'E1.1 (14 corps) sont `GOLDEN_E11`. Au lot 1a le monde publié a 26 corps (12 lunes de
/// plus, planètes au corps) : les images changent. Le code de publication est inchangé, ce que `GOLDEN_E11` encode : le
/// même code sur la scène d'E1.1 redonne bit à bit les anciennes empreintes, monde et vue. Les valeurs ci-dessous sont
/// celles de ce fichier sur ce code (monde et vue égaux), contrôlées par `published_state_matches_the_per_object_reads`
/// (chemin de lecture indépendant).
///
/// Lot 1b d'E1.2 : le terme zonal J2 / J4 des 8 corps aplatis agit dans le monde à 26 corps ; les empreintes changent à
/// cause de lui et de lui seul. Preuve indépendante : `published_state_without_the_zonal_term_is_the_lot_1a_reference`
/// (le même code, le même monde, aucun corps aplati) redonne bit à bit les empreintes du lot 1a (`GOLDEN_1A`), et
/// `GOLDEN_E11` (scène sans J2) est inchangé. Les valeurs ci-dessous sont celles de ce fichier avec le J2 actif (monde et
/// vue égaux), contrôlées par `published_state_matches_the_per_object_reads`.
///
/// Lot 4b d'E1.2 : le point B de chaque système porte le GM système de DE440 dans le global (§ 4.2) ; `GOLDEN` change par cela et
/// par cela seul, preuve : `the_old_barycentre_gm_rule_reproduces_the_golden_from_before_lot_4b` (`GOLDEN_BEFORE_4B`).
///
/// Lot 1d d'E1.2 : le monde du produit porte les lunes en sous-systèmes (ADR-0029) ; les empreintes changent à cause d'eux et
/// d'eux seuls. Preuve indépendante : `published_state_of_the_single_block_world_is_the_lot_1b_reference` (le même code, le
/// même monde construit en UN bloc de 26 corps) redonne bit à bit les empreintes du lot 1b (`GOLDEN_BLOCK`), et `GOLDEN_E11`
/// et `GOLDEN_1A` sont inchangés. Les valeurs ci-dessous sont celles de ce fichier avec les sous-systèmes (monde et vue
/// égaux), contrôlées par `published_state_matches_the_per_object_reads`.
///
/// Revue du lot 1d (Mars) : l'état initial de Mars (499) est désormais celui du barycentre DE441 `4` (Phobos et Déimos repliés,
/// `w_P' = 0`), et non plus `B + w` (le vecteur `w` de Horizons porte le reflet de Phobos, 3,3 km d'erreur à + 1 an). Les trois
/// jeux d'empreintes des mondes à 26 corps changent par cela et par cela seul. Preuve indépendante :
/// `the_old_mars_rule_reproduces_every_massive_object_from_before_the_correction` (le même code, par le constructeur public, avec
/// Mars remis à `B + w` du texte brut de Horizons de la fixture de CA-101, redonne bit à bit les positions des 26 corps massifs
/// mesurées sur le code d'avant, `BEFORE_MARS_OBJECTS`) ; `GOLDEN_E11` (barycentre 4 de la scène d'E1.1) est inchangé. Les
/// masses-tests changent aussi (leur dérivation relit Mars à chaque époque de référence). Procédure de régénération : lancer les
/// tests, recopier les lignes `EMPREINTES` affichées.
const GOLDEN: [&str; 2] = [
    "cf98127c41f9ac5698dcd90fbe1576bef37c748433b0ea087b22945d2c4fd392",
    "5891605e0619ccb590144599e5e78375c520fcd1ad81e7bfb18aade1c9ef5b24",
];

/// Empreintes du monde du produit d'avant le lot 4b (GM du point B du global = `μ_S`), reprises de `GOLDEN` au commit `18c57d2`.
const GOLDEN_BEFORE_4B: [&str; 2] = [
    "1be91167a8e9faac0d6e9aa02ae73cd4a5b93304bbb0b447cd97b5070672c4fe",
    "024f35c7e93f070c2df0025c601601c65687cc38bff841cb425c849121f58549",
];

/// Valeurs d'avant la correction de Mars (état `B + w`, commit `c986e5d`) : `GOLDEN` `ed53beed…` / `1130c979…`, `GOLDEN_BLOCK`
/// `1a21337f…` / `d83b713b…`, `GOLDEN_1A` `6d40544b…` / `9e837c41…` (complètes dans l'historique git).
/// (`full_world_block`) : preuve indépendante que `GOLDEN` ne change que par les sous-systèmes.
/// Valeur d'avant le lot 4b (`delta_B = 0`).
const GOLDEN_BLOCK_BEFORE_4B: [&str; 2] = [
    "7301c7da3770d4ed84231e728e652dd8f592049770a1a4d7a2d5455f88ae2b34",
    "849f1060264a9cb995dcc3f78c565547f29d19cdc4215725e1ed2e5122509560",
];

const GOLDEN_BLOCK: [&str; 2] = [
    "5d798842883979c0015a7410116d644fa57b7fcd724b875cb1d647d6cce6449f",
    "bfe608ba5b0c3caea9b814ec2fbe1bb5a363bb07f070fdd709e3805ad2dff4a7",
];

/// Empreintes du lot 1a (26 corps, sans terme zonal) : référence du monde sans corps aplati (valeurs d'avant la correction de
/// Mars reprises de `6662c6e`).
/// Valeur d'avant le lot 4b (`delta_B = 0`).
const GOLDEN_1A_BEFORE_4B: [&str; 2] = [
    "42019c22f2d28b5644fec7523d9fc0f8fd899f9d1cd1cb7e1cd67cfb3766b9c7",
    "2b8585eeae9229224b0dd79c73d91ddd856d2da1d56a1f46cfd3d8a10ca5165d",
];

const GOLDEN_1A: [&str; 2] = [
    "d82949e6e80e069c234bf0a39721ace725d8a42bfa4eab953184faa8130f2f95",
    "32e389026ff9484343e9612ed31f9d604873396b458a3ec8f7a843037c438945",
];

/// Empreintes d'E1.1 (14 corps), mesurées avant le correctif D93 (`35e665d`), reprises de `aea07f0` : image à `T0 + 25 j`,
/// puis image à l'instant du monde.
const GOLDEN_E11: [&str; 2] = [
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

/// Règle d'avant le lot 4b : le GM de DE440 du point B est remis à `mu_S` et `delta_B` à 0.
fn zero_residuals(ds: &mut DataSet) {
    for s in &mut ds.systems {
        s.gm_de440_m3_per_s2.value_si = s.gm_m3_per_s2.value_si;
        s.residual_gm_m3_per_s2 = 0.0;
    }
}

fn full_world() -> Scene {
    full_world_of(false)
}

/// `e11` : la scène d'E1.1 (14 corps, `load_e11_scene`) ; sinon le monde du produit (26 corps).
fn full_world_of(e11: bool) -> Scene {
    full_world_with(e11, true, true, false)
}

/// Le monde du produit en UN SEUL bloc de 26 corps (chemin d'avant le lot 1d d'E1.2) : référence indépendante des sous-systèmes.
fn full_world_block() -> Scene {
    full_world_with(false, true, false, false)
}

/// `zonal` faux : les constantes zonales sont retirées du jeu de données chargé (aucun corps aplati) ; tout le reste du monde
/// est identique, y compris les états initiaux.
///
/// `old_gm` : règle d'avant le lot 4b (§ 4.2 révisé le 2026-12-18) : `delta_B = 0` et GM du point B à `mu_S` (voir `manual_world`) ; la
/// référence à un bloc (règle 8) ne porte alors aucun résidu non plus.
fn full_world_with(e11: bool, zonal: bool, systems: bool, old_gm: bool) -> Scene {
    let (root, ds) = real();
    let mut ds = if e11 {
        load_e11_scene(&root).expect("scène d'E1.1")
    } else {
        ds
    };
    if old_gm {
        zero_residuals(&mut ds);
    }
    if !zonal {
        let subs = ds.subsystems.as_mut().expect("scène d'E1.2");
        for b in &mut subs.bodies {
            b.zonal = None;
        }
        for e in &mut subs.extras {
            (e.r_ref_m, e.j2, e.j4) = (None, None, None);
        }
    }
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
    let mut world = if systems {
        World::new_solar(Arc::clone(&registries), &build, T0_TDB_S, &mut |_| {}).expect("monde")
    } else {
        World::new_solar_single_block(Arc::clone(&registries), &build, T0_TDB_S, &mut |_| {})
            .expect("monde à un bloc")
    };
    world.advance_to(T0_TDB_S + ADVANCE_S).expect("avance");
    Scene { world, registries }
}

/// Le monde du produit par le constructeur PUBLIC (`solar_initial_conditions`, `new_with_factory`), comme `World::new_solar`, avec
/// `old_mars` : Mars remis à `B + w` (le vecteur `w` de Horizons, texte brut × 1000 de la fixture de CA-101 à 2026-01-01) : la règle
/// d'avant la correction. Sans `old_mars`, le monde est celui du code actuel (preuve que ce chemin est équivalent à `new_solar`).
///
/// `old_gm` : règle d'avant le lot 4b (§ 4.2 révisé le 2026-12-18) : le point B de chaque système porte `μ_S` dans le global et
/// `δ_B = 0` (le jeu de données chargé est modifié avant tout usage : `gm_de440` remis à `μ_S`, résidu nul).
fn manual_world(zonal: bool, systems: bool, old_mars: bool, old_gm: bool) -> Scene {
    let (root, mut ds) = real();
    if old_gm {
        zero_residuals(&mut ds);
    }
    if !zonal {
        let subs = ds.subsystems.as_mut().expect("scène d'E1.2");
        for b in &mut subs.bodies {
            b.zonal = None;
        }
        for e in &mut subs.extras {
            (e.r_ref_m, e.j2, e.j4) = (None, None, None);
        }
    }
    let index = load_index_of(&root, &ds.sources, TestMassSet::Full)
        .expect("jeu complet data/testmasses/full/ requis : jamais de repli sur l'échantillon");
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let old_w = old_mars.then(mars_w_from_the_horizons_text);
    let init = pandora_world::solar_initial_conditions_tweaked(
        &root,
        &ds,
        Some(&index),
        T0_TDB_S,
        threads,
        &mut |_| {},
        |init| {
            // La règle d'avant la correction : Mars à `B + w`, avant la dérivation des masses-tests qui lit son état.
            let Some(w) = old_w else { return };
            let mars_system = init
                .systems
                .iter_mut()
                .find(|s| s.barycentre_horizons_id == "4")
                .expect("barycentre 4");
            let b = mars_system.barycentre;
            mars_system.state_is_barycentre = false;
            mars_system.rho[0].1 = pandora_model::StateVector {
                position_m: [w[0], w[1], w[2]],
                velocity_m_per_s: [w[3], w[4], w[5]],
            };
            let mars = init
                .objects
                .iter_mut()
                .find(|(o, _)| o.name == "Mars")
                .expect("Mars");
            mars.1 = pandora_model::StateVector {
                position_m: std::array::from_fn(|c| b.position_m[c] + w[c]),
                velocity_m_per_s: std::array::from_fn(|c| b.velocity_m_per_s[c] + w[3 + c]),
            };
        },
    )
    .expect("conditions initiales");
    let ctx = if systems {
        pandora_world::solar_systems::systems_context(&ds).expect("contexte")
    } else {
        None
    };
    let build = ctx.as_ref().map(|ctx| {
        Arc::new(pandora_world::solar_systems::systems_build(ctx, &init).expect("construction"))
    });
    let registries = Arc::new(pandora_content::builtin().expect("registres livrés"));
    let world = World::new_with_factory(
        registries.categories.clone(),
        init,
        solar_system_origin(),
        WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads,
        },
        move |region| {
            let mut with_systems = region.clone();
            with_systems.systems.clone_from(&build);
            pandora_world::world::solar_nbody_region(&with_systems, threads)
        },
    )
    .expect("monde");
    let mut world = world.with_registries(Arc::clone(&registries));
    if let Some(ctx) = ctx {
        world = world.with_systems_context(ctx);
    }
    world.advance_to(T0_TDB_S + ADVANCE_S).expect("avance");
    Scene { world, registries }
}

/// `w` de Mars depuis `500@4` à 2026-01-01 (JD 2461041,5) : texte brut de Horizons de la fixture de CA-101 (km, km/s) × 1000.
fn mars_w_from_the_horizons_text() -> [f64; 6] {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../data/tests/fixtures/horizons-500b-t0.csv");
    let text = std::fs::read_to_string(&path).expect("fixture de CA-101");
    let line = text
        .lines()
        .find(|l| l.starts_with("499,500@4,2461041.5,"))
        .expect("Mars depuis 500@4 à JD 2461041,5");
    let values: Vec<f64> = line
        .split(',')
        .skip(3)
        .map(|v| v.trim().parse::<f64>().expect("nombre") * 1000.0)
        .collect();
    values.try_into().expect("six composantes")
}

#[test]
fn the_manual_constructor_path_reproduces_the_references() {
    // Un seul monde (le produit) : la charge de la barrière complète compte (le banc `u4_game_refusals_more` abandonne au-delà de 10 s
    // par entrée sur une machine saturée).
    assert_golden(&manual_world(true, true, false, false), GOLDEN);
}

/// Lot 4b : preuve indépendante que le changement de `GOLDEN` est le GM du point B du global (GM système de DE440 au lieu de
/// `μ_S`) et rien d'autre : avec la règle d'avant (`old_gm`), le même code redonne bit à bit les empreintes d'avant
/// (`GOLDEN_BEFORE_4B`, valeurs de `GOLDEN` au commit `18c57d2`).
#[test]
fn the_old_barycentre_gm_rule_reproduces_the_golden_from_before_lot_4b() {
    assert_golden(&manual_world(true, true, false, true), GOLDEN_BEFORE_4B);
}

/// Empreintes par objet (hachage `object_probe`) des 26 corps massifs à `T0 + 25 j` du monde à sous-systèmes AVANT la correction de
/// Mars, mesurées sur le code du commit `c986e5d` (arbre propre) par `World::new_solar` : référence indépendante, jamais produite
/// par le code corrigé.
const BEFORE_MARS_OBJECTS: [&str; 26] = [
    "c9fd89506fa28b6a",
    "640853a05e354af3",
    "fecdf9e61a1905b0",
    "bb0cce9e6d027039",
    "8c18da4f5d48e722",
    "62807b1b90720835",
    "a794490e5b00dfa9",
    "afe3c9b9799be91f",
    "6b94af6f16e0fc9e",
    "3062982fc2abe48d",
    "e060d0091d882224",
    "7c693eb32d18c3f5",
    "415a95c4549a678e",
    "9fab980dc26b90ed",
    "41bb467e9ccd7e28",
    "08fc5a2f5ac84426",
    "78eaf6a5f9a312b6",
    "f744007626852aa5",
    "c33220f98c194e25",
    "90a4f8d5de4fdeee",
    "ec7cd0195e2844d2",
    "f8dbf79627a37608",
    "01626f8fc84cfc62",
    "17c3187db6222f4e",
    "4eb65fb29d3b6af8",
    "fcc7b94e49e4db62",
];

/// Hachage de la position publiée d'un objet (cellule et décalage, bit à bit).
fn object_probe(o: &pandora_world::ObjectSample) -> String {
    let mut h = 0_u64;
    for c in o.position.cell {
        h = h.wrapping_mul(1_000_003).wrapping_add(c as u64);
    }
    for v in o.position.offset_m.to_array() {
        let bits = v.to_bits();
        h = h
            .wrapping_mul(1_000_003)
            .wrapping_add(u64::from(bits as u32))
            .wrapping_add(bits >> 32);
    }
    format!("{h:016x}")
}

/// Preuve indépendante du changement de `GOLDEN`, `GOLDEN_BLOCK` et `GOLDEN_1A` : avec Mars remis à `B + w` (la règle d'avant la
/// correction) et le GM du point B remis à `μ_S` (règle d'avant le lot 4b, `old_gm`), les 26 corps massifs du monde à sous-systèmes retrouvent bit à bit leurs positions d'avant, mesurées sur le code
/// d'avant. Mars est donc la seule cause du changement des corps massifs. Les masses-tests, elles, ne sont pas reproduites par
/// cette voie : leurs états de départ viennent d'une propagation depuis des époques de référence où la dérivation relit les 26 corps
/// (`massive_state_at`, qui appelle `initial_conditions` à chaque époque) et lit donc Mars comme le code corrigé, B ; seul un jeu de
/// données d'avant (Mars à `B + w` à chaque époque) les redonnerait. Le test des masses-tests est
/// `published_state_matches_the_per_object_reads` (lecture indépendante) et la stabilité d'ENF-08.
#[test]
fn the_old_mars_rule_reproduces_every_massive_object_from_before_the_correction() {
    let scene = manual_world(true, true, true, true);
    let view = scene.world.publication_view().expect("vue de publication");
    let mut frame = empty_frame();
    for (source, label) in [
        (Source::World(&scene.world), "monde"),
        (Source::View(&view), "vue"),
    ] {
        source.publish(T0_TDB_S + SAMPLE_S, &mut frame);
        let got: Vec<String> = frame.objects.iter().map(object_probe).collect();
        assert_eq!(got, BEFORE_MARS_OBJECTS, "{label}");
    }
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
        // Lot 3g (D136) : l'orientation publiée est une fonction pure du temps ajoutée à l'image (`publish_view.rs`), pas de l'état
        // physique. Les empreintes ci-dessous sont celles d'AVANT le lot : l'orientation est donc neutralisée dans l'empreinte
        // (identité, comme avant), ce qui prouve que positions, rayons, catégories et masses-tests n'ont pas bougé d'un bit. Les
        // quaternions publiés sont contrôlés à part, contre Horizons (`e12_3g_orientation.rs`, `TOL-80`).
        for v in pandora_coords::glam::DQuat::IDENTITY.to_array() {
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
fn published_state_on_the_e11_scene_is_the_d93_reference() {
    assert_golden(&full_world_of(true), GOLDEN_E11);
}

/// Lot 1d d'E1.2 : le monde à 26 corps d'un seul bloc redonne bit à bit les empreintes d'avant (`GOLDEN_BLOCK`, celles de
/// `GOLDEN` au lot 1b) : le code de publication et celui du bloc n'ont pas bougé, seul le contenu du monde du produit change.
#[test]
fn published_state_of_the_single_block_world_is_the_lot_1b_reference() {
    assert_golden(
        &full_world_with(false, true, false, true),
        GOLDEN_BLOCK_BEFORE_4B,
    );
}

/// Lot 4b (règle 8 du § 4.2) : les masses-tests du monde à un bloc dérivent de la référence à un bloc, qui porte `delta_B` sur les
/// planètes ; `GOLDEN_BLOCK` change par cela et par cela seul (preuve : le test précédent, `delta_B = 0`).
#[test]
fn published_state_of_the_single_block_world_carries_the_residual_on_its_planets() {
    assert_golden(&full_world_block(), GOLDEN_BLOCK);
}

#[test]
fn published_state_is_unchanged_by_d93() {
    assert_golden(&full_world(), GOLDEN);
}

/// Lot 1b : preuve que le changement de `GOLDEN` est le terme zonal et rien d'autre.
#[test]
fn published_state_without_the_zonal_term_is_the_lot_1a_reference() {
    assert_golden(
        &full_world_with(false, false, false, true),
        GOLDEN_1A_BEFORE_4B,
    );
}

/// Lot 4b : même monde sans terme zonal, `delta_B` porté par les planètes (règle 8) : `GOLDEN_1A` change par cela seul.
#[test]
fn published_state_without_the_zonal_term_carries_the_residual_on_its_planets() {
    assert_golden(&full_world_with(false, false, false, false), GOLDEN_1A);
}

fn assert_golden(scene: &Scene, golden: [&str; 2]) {
    let t_world = scene.world.time_tdb_s();
    let view = scene.world.publication_view().expect("vue de publication");
    let mut frame = empty_frame();
    for (source, label) in [
        (Source::World(&scene.world), "monde"),
        (Source::View(&view), "vue"),
    ] {
        let mut got = Vec::new();
        for t in [T0_TDB_S + SAMPLE_S, t_world] {
            source.publish(t, &mut frame);
            assert_eq!(frame.t_tdb_s, t);
            got.push(digest(&frame));
        }
        println!("EMPREINTES {label} {got:?}");
        assert_eq!(got, golden, "{label}");
    }
}

/// Ce que l'on lit : le monde (sous verrou) ou la vue de publication (sans verrou).
#[derive(Clone, Copy)]
enum Source<'a> {
    World(&'a World),
    View(&'a PublishView),
}

impl Source<'_> {
    fn publish(self, t: f64, frame: &mut FrameState) {
        match self {
            Source::World(w) => w.publish(t, frame),
            Source::View(v) => v.publish(t, frame),
        }
        .expect("publication");
    }

    fn publish_reporting(
        self,
        t: f64,
        frame: &mut FrameState,
    ) -> Result<Vec<(pandora_model::ObjectId, pandora_world::WorldError)>, pandora_world::WorldError>
    {
        match self {
            Source::World(w) => w.publish_reporting(t, frame),
            Source::View(v) => v.publish_reporting(t, frame),
        }
    }

    fn state_at(self, id: pandora_model::ObjectId, t: f64) -> Option<pandora_model::SelectedState> {
        match self {
            Source::World(w) => w.state_at(id, t),
            Source::View(v) => v.state_at(id, t),
        }
    }
}

#[test]
fn published_state_matches_the_per_object_reads() {
    let scene = full_world();
    let t = T0_TDB_S + SAMPLE_S;
    let view = scene.world.publication_view().expect("vue de publication");
    for source in [Source::World(&scene.world), Source::View(&view)] {
        let mut frame = empty_frame();
        source.publish(t, &mut frame);
        let mut bodies = frame.objects.iter();
        let mut points = frame.test_mass_positions.iter();
        for object in scene.world.objects().iter() {
            // Les lectures objet par objet viennent du monde : chemin public indépendant de `publish_reporting`.
            let state = scene.world.state_at(object.id, t).expect("état lisible");
            assert_eq!(source.state_at(object.id, t).as_ref(), Some(&state));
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
}

/// Médiane, p99 et minimum (ms) de `n` appels de `f`, après 20 appels de chauffe.
fn timed_ms(n: usize, mut f: impl FnMut()) -> (f64, f64, f64) {
    for _ in 0..20 {
        f();
    }
    let mut ms: Vec<f64> = (0..n)
        .map(|_| {
            let begun = Instant::now();
            f();
            begun.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    ms.sort_by(f64::total_cmp);
    (ms[ms.len() / 2], ms[ms.len() * 99 / 100], ms[0])
}

/// Coût de `publish` (D93, D94) : sous verrou (`World::publish`), par la vue (`PublishView::publish`), et construction
/// de la vue (`World::publication_view`, fil physique, sous verrou).
#[test]
#[ignore = "mesure : profil release, voir l'en-tête"]
fn d93_publish_cost() {
    let scene = full_world();
    let t = T0_TDB_S + SAMPLE_S;
    let mut frame = empty_frame();
    let (median, p99, min) = timed_ms(400, || {
        scene.world.publish(t, &mut frame).expect("publication");
    });
    println!(
        "D93_PUBLISH objets={} masses_tests={} median_ms={median:.3} p99_ms={p99:.3} min_ms={min:.3}",
        frame.objects.len(),
        frame.test_mass_positions.len(),
    );
    let view = scene.world.publication_view().expect("vue");
    let (median, p99, min) = timed_ms(400, || {
        view.publish(t, &mut frame).expect("publication");
    });
    println!("D94_VIEW_PUBLISH median_ms={median:.3} p99_ms={p99:.3} min_ms={min:.3}");
    let (median, p99, min) = timed_ms(400, || {
        std::hint::black_box(scene.world.publication_view().expect("vue"));
    });
    println!("D94_VIEW_BUILD median_ms={median:.3} p99_ms={p99:.3} min_ms={min:.3}");
    println!(
        "D94_VIEW_BYTES copiés={} plan_partagé={} sortie_dense_partagée={}",
        view.bytes(),
        view.plan_bytes(),
        view.shared_bytes()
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
    let d = host.view_diagnostics();
    println!(
        "D94_HOST_VIEWS retirées_max={} retirées_fin={} octets_copiés_par_vue={} octets_partagés_par_vue={}",
        d.retired_peak, d.retired_now, d.view_bytes, d.view_shared_bytes
    );
    host.stop().expect("arrêt");
}

/// Hôte réel avec le jeu complet (banc « en situation »).
fn full_host() -> pandora_world::HostHandle {
    let (root, ds) = real();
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
    pandora_world::host::spawn(world, root.clone(), Arc::new(ds)).expect("hôte")
}

/// Travail de calcul pur de `n` tours : modèle du travail du fil de rendu (préparation, encodage), pour mesurer ce que
/// l'échantillonnage concurrent lui prend (R4, ADR-0028 amendement 1).
fn spin_work(n: u64) -> u64 {
    let mut x = 1_u64;
    for i in 0..n {
        x = x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(i);
    }
    std::hint::black_box(x)
}

/// Nombre de tours de `spin_work` qui durent `target_ms` sur une machine au repos.
fn calibrate_spin(target_ms: f64) -> u64 {
    let probe = 2_000_000_u64;
    let (median, _, _) = timed_ms(50, || {
        spin_work(probe);
    });
    ((probe as f64) * target_ms / median) as u64
}

fn env_f64(name: &str, default: f64) -> f64 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn percentile(sorted: &[f64], p: usize) -> f64 {
    sorted[(sorted.len().saturating_sub(1) * p / 100).min(sorted.len() - 1)]
}

/// Banc du pipeline d'une image (ADR-0028 amendement 1, option 4a, étape B) : hôte réel, jeu complet, présentation à
/// 165 Hz. Chaque image : `take_frame` (chronométré) ; travail de préparation jusqu'à `PANDORA_D94_REQUEST_AFTER_MS`
/// après le début de l'image (défaut 2,06 ms, soit une demande environ 4 ms avant la récupération) ; lecture de
/// l'horloge et `request_frame` ; travail d'encodage de `PANDORA_D94_ENCODE_MS` (défaut 1,0 ms) pendant que le fil
/// d'échantillonnage travaille (mesure de R4 : durée de ce travail, comparée à celle sans échantillonnage) ; attente du
/// prochain top. Réglages : `PANDORA_D93_YEARS_PER_S`, `PANDORA_D94_WARMUP_S`, `PANDORA_D94_WINDOW_S`,
/// `PANDORA_D94_BASELINE_S` (0 : sans référence R4). Seuils (ADR) : `take_frame` <= 0,05 ms en médiane, <= 2 % d'images en retard à 1 an/s.
#[test]
#[ignore = "mesure : profil release, voir l'en-tête"]
fn d94_host_pipeline() {
    use pandora_sim::constants::JULIAN_YEAR_S;
    use pandora_world::host::HostCommand;
    let host = full_host();
    let years_per_s = env_f64("PANDORA_D93_YEARS_PER_S", 1.0);
    let request_after =
        std::time::Duration::from_secs_f64(env_f64("PANDORA_D94_REQUEST_AFTER_MS", 2.06) / 1000.0);
    let encode_ms = env_f64("PANDORA_D94_ENCODE_MS", 1.0);
    let spin = calibrate_spin(encode_ms.max(0.01));
    // La plage de l'horloge finit en 2076 (50 ans après T0) : à 5 ans/s, fenêtre courte et sans référence R4.
    let warmup_s = env_f64("PANDORA_D94_WARMUP_S", HOST_WARMUP_S);
    let window_s = env_f64("PANDORA_D94_WINDOW_S", HOST_WINDOW_S);
    let baseline_s = env_f64("PANDORA_D94_BASELINE_S", 3.0);
    host.send(HostCommand::SetWarp(years_per_s * JULIAN_YEAR_S))
        .expect("facteur");
    let period = std::time::Duration::from_secs_f64(1.0 / PRESENT_HZ);
    // Référence de R4 : le même travail à la même cadence, physique en marche (facteur réglé), sans échantillonnage.
    let mut baseline_ms = Vec::new();
    let baseline_started = Instant::now();
    let mut baseline_tick = baseline_started;
    while baseline_started.elapsed().as_secs_f64() < warmup_s + baseline_s {
        while Instant::now() < baseline_tick {
            std::thread::sleep(std::time::Duration::from_micros(100));
        }
        baseline_tick += period;
        let enc = Instant::now();
        spin_work(spin);
        if baseline_started.elapsed().as_secs_f64() >= warmup_s {
            baseline_ms.push(enc.elapsed().as_secs_f64() * 1000.0);
        }
    }
    baseline_ms.sort_by(f64::total_cmp);
    let spin_alone_ms = if baseline_ms.is_empty() {
        f64::NAN
    } else {
        percentile(&baseline_ms, 50)
    };
    let mut frame = empty_frame();
    let started = Instant::now();
    let mut next_tick = started;
    let (mut take_ms, mut compute_ms, mut encode_loaded_ms) = (Vec::new(), Vec::new(), Vec::new());
    let (mut late_take_ms, mut stale, mut late, mut frames) =
        (Vec::new(), 0_usize, 0_usize, 0_usize);
    let mut t_begin = None;
    let mut shown: Vec<f64> = Vec::new();
    let mut requested = false;
    while started.elapsed().as_secs_f64() < warmup_s + window_s {
        while Instant::now() < next_tick {
            std::thread::sleep(std::time::Duration::from_micros(100));
        }
        let tick = Instant::now();
        next_tick += period;
        let begun = Instant::now();
        let info = host.take_frame(&mut frame);
        let spent_ms = begun.elapsed().as_secs_f64() * 1000.0;
        let measuring = started.elapsed().as_secs_f64() >= warmup_s;
        if measuring {
            t_begin.get_or_insert((Instant::now(), info.wanted_tdb_s));
            frames += 1;
            take_ms.push(spent_ms);
            if info.late {
                late += 1;
                late_take_ms.push(spent_ms);
            }
            stale += usize::from(!info.exact || frame.t_tdb_s != info.wanted_tdb_s);
            shown.push(frame.t_tdb_s);
            if requested {
                compute_ms.push(host.sampler_last_compute_us() as f64 / 1000.0);
            }
        }
        // Préparation (fil de rendu actif), puis la demande de l'image suivante.
        while tick.elapsed() < request_after {
            std::hint::spin_loop();
        }
        let (t_wanted, clamped) = host.present_tdb_s();
        host.request_frame(t_wanted, clamped);
        requested = true;
        // Encodage pendant que le fil d'échantillonnage travaille.
        let enc = Instant::now();
        spin_work(spin);
        if measuring {
            encode_loaded_ms.push(enc.elapsed().as_secs_f64() * 1000.0);
        }
    }
    let (t0_wall, t0_sim) = t_begin.expect("fenêtre");
    let wall_s = t0_wall.elapsed().as_secs_f64();
    let t1_sim = host.present_tdb_s().0;
    take_ms.sort_by(f64::total_cmp);
    compute_ms.sort_by(f64::total_cmp);
    encode_loaded_ms.sort_by(f64::total_cmp);
    late_take_ms.sort_by(f64::total_cmp);
    println!(
        "D94_PIPELINE warp_an_par_s={years_per_s} images={frames} take_median_ms={:.4} take_p90_ms={:.4} take_p99_ms={:.4} retard={} ({:.2} %) retard_attente_median_ms={:.3} perimees={} ({:.2} %) debit_an_par_s={:.3}",
        percentile(&take_ms, 50),
        percentile(&take_ms, 90),
        percentile(&take_ms, 99),
        late,
        100.0 * late as f64 / frames as f64,
        late_take_ms
            .get(late_take_ms.len() / 2)
            .copied()
            .unwrap_or(0.0),
        stale,
        100.0 * stale as f64 / frames as f64,
        (t1_sim - t0_sim) / JULIAN_YEAR_S / wall_s
    );
    println!(
        "D94_PIPELINE_SAMPLER calcul_median_ms={:.3} calcul_p90_ms={:.3} calcul_p99_ms={:.3} calcul_max_ms={:.3}",
        percentile(&compute_ms, 50),
        percentile(&compute_ms, 90),
        percentile(&compute_ms, 99),
        percentile(&compute_ms, 100)
    );
    println!(
        "D94_PIPELINE_R4 encodage_cadence_sans_echantillonnage_median_ms={spin_alone_ms:.3} p99_ms={:.3} encodage_avec_echantillonnage_median_ms={:.3} p99_ms={:.3} rapport_median={:.3}",
        if baseline_ms.is_empty() {
            f64::NAN
        } else {
            percentile(&baseline_ms, 99)
        },
        percentile(&encode_loaded_ms, 50),
        percentile(&encode_loaded_ms, 99),
        percentile(&encode_loaded_ms, 50) / spin_alone_ms
    );
    let recoils = shown.windows(2).filter(|w| w[1] < w[0]).count();
    println!(
        "D94_PIPELINE_SMOOTH reculs={recoils} calculs={}",
        host.sampler_computations()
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
    let view = scene.world.publication_view().expect("vue de publication");
    for source in [Source::World(&scene.world), Source::View(&view)] {
        for (t, expect_created) in [
            (T0_TDB_S + 30.0 * DAY_S, false),
            (T0_TDB_S + 55.0 * DAY_S, true),
        ] {
            let omitted = source
                .publish_reporting(t, &mut frame)
                .expect("publication");
            assert!(omitted.is_empty(), "{omitted:?}");
            check_created_frame(&scene, &frame, t, expect_created);
        }
    }
}

fn check_created_frame(scene: &Scene, frame: &FrameState, t: f64, expect_created: bool) {
    {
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
