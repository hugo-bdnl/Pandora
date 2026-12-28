//! Mesure et garde du budget de rejeu sur la scène d'E1.2 (lot 1g, R29, ADR-0027 point 7, EF-31b (3)) : 26 corps massifs, le jeu
//! complet de 10 000 masses-tests, des corps ajoutés. `#[ignore]` : mesure (`replay_units_measure`), pas contrôle.
//!
//! ```text
//! CARGO_BUILD_JOBS=6 cargo nextest run -p pandora-world --locked --run-ignored ignored-only \
//!   -E 'test(replay_units_measure)' --no-capture
//! ```
//!
//! Le nombre d'unités d'un chargement est ce que `restore` prélève sur un budget neuf et large : décodage des sections, puis
//! `instantiate` par région, comme `world_save::slots_of`.

use std::path::Path;
use std::sync::Arc;

use pandora_data::testmasses::{TestMassSet, load_index_of};
use pandora_data::{DataRoot, DataSet, FIRST_RUNTIME_OBJECT_ID, load, locate_root};
use pandora_events::EventKind;
use pandora_model::DynamicsRole;
use pandora_model::galactic::solar_system_origin;
use pandora_scenario::Settings;
use pandora_scenario::save::SaveFile;
use pandora_sim::constants::{AU_M, DAY_S, GM_SUN_M3_PER_S2};
use pandora_sim::det_math::{cos, sin};
use serde_json::json;

use super::replay::ReplayBudget;
use crate::region::RebuildContext;
use crate::region::codec::decode_snapshot;
use crate::snapshots::SnapshotPolicy;
use crate::solar_systems::systems_context;
use crate::{GameMeta, SolarBuild, World, WorldConfig};

const T0_TDB_S: f64 = 820_497_600.0;
/// Budget de mesure : assez large pour ne jamais refuser.
const MEASURE_UNITS: u64 = 1 << 50;

struct Env {
    root: DataRoot,
    ds: DataSet,
    index: Arc<pandora_data::testmasses::TestMassIndex>,
}

impl Env {
    fn load(set: TestMassSet) -> Self {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let root = locate_root(Some(&dir), Path::new(".")).expect("racine des données");
        let ds = load(&root).expect("chargement");
        let index = Arc::new(load_index_of(&root, &ds.sources, set).expect("jeu de masses-tests"));
        Self { root, ds, index }
    }

    fn build(&self, threads: usize) -> SolarBuild<'_> {
        SolarBuild {
            root: &self.root,
            ds: &self.ds,
            test_masses: Some(Arc::clone(&self.index)),
            origin: solar_system_origin(),
            cfg: WorldConfig {
                snapshot_policy: SnapshotPolicy::default(),
                threads,
            },
        }
    }

    /// Monde à 26 corps : `single_block` faux, sous-systèmes vivants (produit) ; vrai, un seul bloc (26 corps massifs dans le
    /// global, le pire cas d'une partie dont tous les systèmes sont dissous).
    fn world(&self, single_block: bool, threads: usize) -> World {
        let registries = Arc::new(pandora_content::builtin().expect("registres livrés"));
        let build = self.build(threads);
        if single_block {
            World::new_solar_single_block(registries, &build, T0_TDB_S, &mut |_| {}).expect("monde")
        } else {
            World::new_solar(registries, &build, T0_TDB_S, &mut |_| {}).expect("monde")
        }
    }
}

/// `n` corps ajoutés du type de Vesta (massifs, 2e16 kg) sur des orbites solaires circulaires de 2 à 4,5 au, phases distinctes,
/// créés à `t_s`. La catégorie est lue sur Vesta : le noyau ne cite aucune catégorie (ENF-25, `p7_ca54_extensible`).
fn add_asteroids(world: &mut World, n: usize, t_s: f64) {
    let kind = world
        .objects()
        .iter()
        .find(|o| o.name == "Vesta")
        .expect("Vesta")
        .category
        .0
        .clone();
    let sun = world
        .local_state_of(pandora_model::ObjectId(0), t_s)
        .expect("Soleil");
    for k in 0..n {
        let a = (2.0 + 2.5 * k as f64 / n.max(1) as f64) * AU_M;
        let phase = 0.9 * k as f64;
        let v = (GM_SUN_M3_PER_S2 / a).sqrt();
        let position: Vec<f64> = vec![
            sun.position_m[0] + a * cos(phase),
            sun.position_m[1] + a * sin(phase),
            sun.position_m[2],
        ];
        let velocity: Vec<f64> = vec![
            sun.velocity_m_per_s[0] - v * sin(phase),
            sun.velocity_m_per_s[1] + v * cos(phase),
            sun.velocity_m_per_s[2],
        ];
        world
            .submit(
                EventKind("spawn-body".to_owned()),
                t_s,
                json!({
                    "object": FIRST_RUNTIME_OBJECT_ID + k as u64, "kind": kind,
                    "name": format!("Ajout {k}"), "region": 0, "mass_kg": 2.0e16, "radius_m": 1.0e4,
                    "trajectory": { "frame": "barycentric", "state": {
                        "position_m": position, "velocity_m_per_s": velocity } },
                }),
            )
            .expect("saisie");
    }
}

fn game_meta() -> GameMeta {
    GameMeta {
        app_version: "0.0.0-test".to_owned(),
        build_id: String::new(),
        settings: Settings {
            solar_1pn: true,
            warp_s_per_s: 1.0,
            paused: true,
        },
        view: None,
    }
}

/// Unités de rejeu qu'un chargement de `file` prélève (budget de mesure : jamais de refus).
fn replay_units(env: &Env, file: &SaveFile) -> u64 {
    let ctx = RebuildContext {
        flat_planets: Default::default(),
        shards: 1,
        test_mass_categories: pandora_content::builtin()
            .expect("registres livrés")
            .categories
            .iter()
            .filter(|c| c.dynamics_role() == DynamicsRole::TestMass)
            .map(|c| c.id())
            .collect(),
        oblate: Arc::default(),
        local_ids: Vec::new(),
        debris: std::collections::BTreeSet::new(),
        systems: systems_context(&env.ds).expect("contexte"),
    };
    let budget = Arc::new(ReplayBudget::new(MEASURE_UNITS));
    for (entry, bytes) in file.header.sections.iter().zip(&file.sections) {
        let snapshot =
            decode_snapshot(&entry.codec, entry.codec_version, bytes, &budget).expect("section");
        snapshot.instantiate(&ctx).expect("rejeu");
    }
    MEASURE_UNITS - budget.remaining_units()
}

/// R29, CA-142 : une partie à 26 corps (sous-systèmes vivants, ou un seul bloc comme quand tous les systèmes sont dissous) avec
/// 10 corps ajoutés, jeu complet de 10 000 masses-tests, n'est pas refusée pour cause de budget de rejeu : elle en consomme moins
/// du dixième, à plusieurs dates (dans le bloc, à la frontière, après).
#[test]
fn r29_a_game_with_ten_added_bodies_on_the_26_body_scene_is_not_refused() {
    let env = Env::load(TestMassSet::Full);
    for single_block in [false, true] {
        let mut world = env.world(single_block, 2);
        world.advance_to(T0_TDB_S + DAY_S).expect("avance");
        add_asteroids(&mut world, 10, T0_TDB_S + DAY_S);
        for day in [9.0, 33.0, 41.0, 105.0] {
            world.advance_to(T0_TDB_S + day * DAY_S).expect("avance");
            let file = world.to_game(&game_meta()).expect("partie");
            let units = replay_units(&env, &file);
            assert!(
                units * 10 <= super::replay::RESTORE_REPLAY_MAX_PAIR_EVALS,
                "{units} unités de rejeu à +{day} j (bloc unique : {single_block}) pour un budget de {}",
                super::replay::RESTORE_REPLAY_MAX_PAIR_EVALS
            );
            let registries = Arc::new(pandora_content::builtin().expect("registres livrés"));
            let (loaded, _) = World::from_game(registries, &env.build(2), &file, &[])
                .unwrap_or_else(|e| {
                    panic!("refus à +{day} j (bloc unique : {single_block}) : {e:?}")
                });
            assert_eq!(
                loaded.objects().len(),
                world.objects().len(),
                "même nombre d'objets"
            );
        }
    }
}

#[test]
#[ignore = "mesure du lot 1g (R29), pas un contrôle"]
fn replay_units_measure() {
    let env = Env::load(TestMassSet::Full);
    println!("scène ; ajoutés ; jour ; unités de rejeu");
    for (single_block, added) in [(false, 0), (true, 0), (false, 10), (true, 10)] {
        let mut world = env.world(single_block, 2);
        if added > 0 {
            world.advance_to(T0_TDB_S + DAY_S).expect("avance");
            add_asteroids(&mut world, added, T0_TDB_S + DAY_S);
        }
        for day in (1..=13).map(|k| 8.0 * f64::from(k)) {
            world.advance_to(T0_TDB_S + day * DAY_S).expect("avance");
            let file = world.to_game(&game_meta()).expect("partie");
            let units = replay_units(&env, &file);
            println!(
                "{} ; {added} ; {day} ; {units}",
                if single_block {
                    "un bloc (26)"
                } else {
                    "systèmes"
                }
            );
        }
    }
}

// ------------------------------------------------------------------------------------------------ pas des sous-systèmes

/// Position de `needle` dans `haystack`.
fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// Un `eps` de 1e-100 dans le sous-système `system` de la section de la partie, SHA-256 recalculé.
fn with_tiny_subsystem_eps(file: &SaveFile, eps: f64, all_systems: bool) -> SaveFile {
    use pandora_scenario::save::SaveSection;
    use pandora_sim::codec::StateCodec;
    let mut file = file.clone();
    let snapshot = decode_snapshot(
        &file.header.sections[0].codec,
        file.header.sections[0].codec_version,
        &file.sections[0],
        &Arc::new(ReplayBudget::new(MEASURE_UNITS)),
    )
    .expect("section");
    let nbody = snapshot
        .as_any()
        .downcast_ref::<super::NBodySnapshot<pandora_sim::Ias15>>()
        .expect("snapshot N-corps");
    let systems = &nbody.systems.as_ref().expect("sous-systèmes").live;
    let touched = if all_systems { systems.len() } else { 1 };
    for live in &systems[..touched] {
        // `Ias15Snapshot` : effectif (8 octets) puis `eps` (8 octets).
        let encoded = live.state.to_ias15_snapshot().to_bytes();
        let at = find(&file.sections[0], &encoded)
            .expect("snapshot du sous-système dans la section")
            + 8;
        file.sections[0][at..at + 8].copy_from_slice(&eps.to_le_bytes());
    }
    let old = file.header.sections[0].clone();
    file.header.sections[0] =
        SaveSection::describe(old.region, &old.codec, old.codec_version, &file.sections[0]);
    file
}

/// Chargement dans un fil : `Some(refusé ?)`, ou `None` si l'appel ne rend pas la main en `limit_s` secondes.
fn refusal_within(env: Env, file: SaveFile, limit_s: u64, threads: usize) -> Option<bool> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let registries = Arc::new(pandora_content::builtin().expect("registres livrés"));
        let refused = World::from_game(registries, &env.build(threads), &file, &[]).is_err();
        let _ = tx.send(refused);
    });
    rx.recv_timeout(std::time::Duration::from_secs(limit_s))
        .ok()
}

/// Un pas de sous-système n'était compté par aucun budget : un `eps` de 1e-100 dans un sous-système (SHA-256 recalculé) ne rendait
/// pas la main au chargement. Attendu : refus en moins de 10 s (EF-31b, ENF-19).
#[test]
fn a_tiny_subsystem_eps_does_not_hang_the_load() {
    let env = Env::load(TestMassSet::Sample);
    let mut world = env.world(false, 2);
    world.advance_to(T0_TDB_S + 20.0 * DAY_S).expect("avance");
    let file = world.to_game(&game_meta()).expect("partie");
    let hostile = with_tiny_subsystem_eps(&file, 1.0e-100, false);
    match refusal_within(env, hostile, 10, 2) {
        Some(refused) => assert!(refused, "un eps de sous-système de 1e-100 doit être refusé"),
        None => {
            panic!("World::from_game ne rend pas la main en 10 s (eps de sous-système = 1e-100)")
        }
    }
}

/// Revue du lot 1g (M1) : la borne de pas était la même pour chaque système, le refus durait donc autant de fois plus que de
/// systèmes vivants (9 ici). Tous les systèmes à 1e-100, un seul fil : refus en moins de 10 s.
#[test]
fn a_tiny_eps_in_every_subsystem_does_not_hang_the_load_on_one_thread() {
    let env = Env::load(TestMassSet::Sample);
    let mut world = env.world(false, 1);
    world.advance_to(T0_TDB_S + 20.0 * DAY_S).expect("avance");
    let file = world.to_game(&game_meta()).expect("partie");
    let hostile = with_tiny_subsystem_eps(&file, 1.0e-100, true);
    match refusal_within(env, hostile, 10, 1) {
        Some(refused) => assert!(
            refused,
            "tous les eps de sous-système à 1e-100 doivent être refusés"
        ),
        None => {
            panic!("World::from_game ne rend pas la main en 10 s (tous les sous-systèmes à 1e-100)")
        }
    }
}

// ------------------------------------------------------------------------------------------------ champ zonal du fichier

use pandora_sim::{ZonalBody, ZonalBodySpec, ZonalField};

fn zonal_body_like(b: &ZonalBody, index: usize) -> ZonalBody {
    ZonalBody::new(ZonalBodySpec {
        index,
        mu_alone_m3_per_s2: b.construction_mu_alone_m3_per_s2(),
        folded_gm_m3_per_s2: b.folded_gm_m3_per_s2(),
        r_ref_m: b.r_ref_m(),
        j2: b.j2(),
        j4: b.j4(),
        members: b.members().to_vec(),
        delta_j2: b.delta_j2(),
        delta_j4: b.delta_j4(),
        pole: b.pole().clone(),
    })
    .expect("corps")
}

/// La partie dont la section porte le champ zonal produit par `edit` à partir de celui du fichier.
fn with_zonal(file: &SaveFile, edit: impl FnOnce(&ZonalField) -> ZonalField) -> SaveFile {
    use pandora_scenario::save::SaveSection;
    use pandora_sim::codec::ByteReader;
    let mut file = file.clone();
    let mut snapshot = super::NBodySnapshot::<pandora_sim::Ias15>::decode_ias15(
        &mut ByteReader::new(&file.sections[0]),
        &Arc::new(ReplayBudget::new(MEASURE_UNITS)),
    )
    .expect("section");
    let field = edit(snapshot.zonal.as_deref().expect("champ zonal"));
    snapshot.zonal = Some(Arc::new(field));
    let mut bytes = Vec::new();
    snapshot.encode_ias15(&mut bytes);
    let old = file.header.sections[0].clone();
    file.header.sections[0] =
        SaveSection::describe(old.region, &old.codec, old.codec_version, &bytes);
    file.sections[0] = bytes;
    file
}

fn loads(env: &Env, file: &SaveFile) -> Result<World, crate::WorldError> {
    let registries = Arc::new(pandora_content::builtin().expect("registres livrés"));
    World::from_game(registries, &env.build(1), file, &[]).map(|(w, _)| w)
}

/// Revue du lot 1g (m1) : le champ zonal d'un fichier n'est cru que pour J2, J4 et leurs écarts courants ; ses corps, leurs indices
/// et leurs membres doivent être ceux de la scène chargée.
#[test]
fn a_zonal_field_that_does_not_match_the_scene_is_refused() {
    let env = Env::load(TestMassSet::Sample);
    let mut world = env.world(false, 1);
    world.advance_to(T0_TDB_S + 3.0 * DAY_S).expect("avance");
    let file = world.to_game(&game_meta()).expect("partie");
    let same = with_zonal(&file, ZonalField::clone);
    loads(&env, &same).expect("le champ de la scène est accepté");
    // J2 courant différent : accepté.
    let edited = with_zonal(&file, |z| {
        ZonalField::new(
            z.bodies()
                .iter()
                .map(|b| {
                    ZonalBody::new(ZonalBodySpec {
                        j2: b.j2() * 1.01,
                        j4: b.j4() * 1.01,
                        index: b.index(),
                        mu_alone_m3_per_s2: b.construction_mu_alone_m3_per_s2(),
                        folded_gm_m3_per_s2: b.folded_gm_m3_per_s2(),
                        r_ref_m: b.r_ref_m(),
                        members: b.members().to_vec(),
                        delta_j2: b.delta_j2(),
                        delta_j4: b.delta_j4(),
                        pole: b.pole().clone(),
                    })
                    .expect("corps")
                })
                .collect(),
        )
        .expect("champ")
    });
    loads(&env, &edited).expect("un J2 courant différent est accepté");
    let free_index = |z: &ZonalField| {
        (0..64)
            .find(|i| z.bodies().iter().all(|b| b.index() != *i))
            .expect("indice libre")
    };
    // Un corps aplati de trop.
    let extra = with_zonal(&file, |z| {
        let mut bodies = z.bodies().to_vec();
        bodies.push(zonal_body_like(&bodies[0], free_index(z)));
        ZonalField::new(bodies).expect("champ")
    });
    assert!(loads(&env, &extra).is_err(), "corps de trop");
    // Un corps aplati à un mauvais indice.
    let moved = with_zonal(&file, |z| {
        let mut bodies = z.bodies().to_vec();
        bodies[0] = zonal_body_like(&bodies[0], free_index(z));
        ZonalField::new(bodies).expect("champ")
    });
    assert!(loads(&env, &moved).is_err(), "mauvais indice");
    // Un corps aplati de moins.
    let missing = with_zonal(&file, |z| {
        ZonalField::new(z.bodies()[1..].to_vec()).expect("champ")
    });
    assert!(loads(&env, &missing).is_err(), "corps manquant");
}

/// Revue du lot 1g (m2) : le hachage D7 couvre le champ zonal. Deux mondes qui ne diffèrent que par J2 n'ont pas le même hachage.
#[test]
fn two_worlds_that_differ_only_by_j2_hash_differently() {
    let env = Env::load(TestMassSet::Sample);
    let world = env.world(false, 1);
    // Sans avance : aucun rejeu au chargement, donc seul le champ zonal distingue les deux mondes.
    let file = world.to_game(&game_meta()).expect("partie");
    let scaled = |factor: f64| {
        with_zonal(&file, |z| {
            ZonalField::new(
                z.bodies()
                    .iter()
                    .map(|b| {
                        ZonalBody::new(ZonalBodySpec {
                            j2: b.j2() * factor,
                            j4: b.j4(),
                            index: b.index(),
                            mu_alone_m3_per_s2: b.construction_mu_alone_m3_per_s2(),
                            folded_gm_m3_per_s2: b.folded_gm_m3_per_s2(),
                            r_ref_m: b.r_ref_m(),
                            members: b.members().to_vec(),
                            delta_j2: b.delta_j2(),
                            delta_j4: b.delta_j4(),
                            pole: b.pole().clone(),
                        })
                        .expect("corps")
                    })
                    .collect(),
            )
            .expect("champ")
        })
    };
    let hash = |f: &SaveFile| loads(&env, f).expect("charge").state_hash();
    assert_eq!(
        hash(&scaled(1.0)),
        hash(&scaled(1.0)),
        "même fichier, même hachage"
    );
    assert_ne!(
        hash(&scaled(1.0)),
        hash(&scaled(1.01)),
        "J2 hors du hachage D7"
    );
}
