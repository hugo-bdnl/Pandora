//! Lot P4b : constructeur de production unique des masses-tests dans le monde du produit (`SolarBuild`,
//! `World::new_solar`, `solar_initial_conditions`), partagé par `ProductSource::new` et `World::jump_to`.
//! Données réelles : 26 corps massifs (E1.2, un seul bloc) et l'ÉCHANTILLON de 18 masses-tests (`TestMassSet::Sample`, jamais `full/`).
//!
//! | Test | Critère |
//! |---|---|
//! | `production_construction_equals_the_manual_p3_construction_bit_for_bit` | conditions initiales, `state_hash`, avance : égaux à la construction manuelle du test P3 (ADR-0009, EF-03) |
//! | `the_constructed_world_is_bit_identical_for_1_2_3_and_6_threads` | ENF-08 : états dérivés, `state_hash` à T0 et après 40 j |
//! | `a_jump_rebuilds_the_test_masses_and_equals_a_direct_construction` | EF-07 / I5 : `jump_to` = construction directe à la date cible, bit pour bit |
//! | `a_world_without_a_test_mass_index_still_refuses_to_jump_with_test_masses` | I5 : des masses-tests non reconstructibles refusent le saut |
//! | `progress_is_monotone_from_zero_to_one` | progression de la construction |
//! | `a_missing_or_corrupt_set_is_an_explicit_error_never_an_empty_world` | ADR-0019 point 4 : absence, empreinte, index illisible |
//! | `the_host_jump_rebuilds_the_test_masses_and_reports_progress` | l'hôte accepte `Jump` avec masses-tests et annonce la progression |
//! | `the_catalogue_provenance_survives_a_jump_and_the_derived_state_names_its_input` | `provenance` réelle et source atteignable avant et après `Jump` ; `state_provenance` dérivée avec entrée |
//! | `a_failed_jump_changes_nothing` | saut qui échoue : hash, temps, ancre, snapshots, objets inchangés |
//! | `a_rewind_after_a_jump_is_bit_identical_and_a_second_jump_restarts_the_timeline` | EF-08 après EF-07 avec masses-tests ; second saut après un retour |
//! | `the_jump_bounds_work_with_test_masses` | `T0_MIN` et `T0_MAX` avec masses-tests |
//! | `a_failed_host_jump_reports_zero_rejected_one` | hôte sur erreur de reconstruction : 0,0, `Rejected`, 1,0 |
//! | `the_derived_state_names_the_stored_epoch_it_starts_from` | ADR-0020 : `SourceState` porte l'époque stockée E et la source ; état exact : `Real` |
//! | `the_derived_provenance_does_not_depend_on_threads_or_on_a_jump_round_trip` | ADR-0020 : valeurs sérialisées égales pour 1, 2, 3, 6 fils et après un saut A, B, A |
//! | `the_state_hash_ignores_the_derivation_epoch` | ADR-0020 point 4 : E hors de `state_hash` |
//! | `the_selected_state_gives_the_grid_anchor_not_t0` | ADR-0020 point 2 : `state_anchor_tdb_s` est le nœud de grille, pas T0 |

mod support;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use pandora_data::testmasses::{
    TEST_MASS_CATEGORY, TestMassIndex, TestMassSet, load_index, load_index_of, load_year,
    start_epoch,
};
use pandora_data::{
    DataError, DataRoot, DataSet, InitialConditions, T0_MAX_TDB_S, T0_MIN_TDB_S, calendar,
    initial_conditions, load, locate_root,
};
use pandora_model::galactic::solar_system_origin;
use pandora_model::{
    CategoryRegistry, DerivedInput, ModelId, Object, ObjectId, Provenance, RegionId, StateVector,
};
use pandora_sim::constants::DAY_S;
use pandora_world::SolarBuild;
use pandora_world::host::{HostCommand, HostNotice, spawn};
use pandora_world::region::testmass_start::propagate_test_masses;
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::world::{RegionBuild, World, WorldConfig, solar_nbody_region};
use pandora_world::{WorldError, solar_initial_conditions};

fn real() -> (DataRoot, DataSet) {
    let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = locate_root(Some(&dir), Path::new(".")).expect("racine des données");
    let ds = load(&root).expect("chargement");
    (root, ds)
}

fn sample(root: &DataRoot, ds: &DataSet) -> Arc<TestMassIndex> {
    let index =
        load_index_of(root, &ds.sources, TestMassSet::Sample).expect("index de l'échantillon");
    assert_eq!(index.entries.len(), 18, "l'échantillon versionné");
    Arc::new(index)
}

fn registry() -> CategoryRegistry {
    support::product_registry()
}

fn config(threads: usize) -> WorldConfig {
    WorldConfig {
        snapshot_policy: SnapshotPolicy::default(),
        threads,
    }
}

fn tdb(year: i32, days: f64) -> f64 {
    calendar::jan_1_tdb_s(year) + days * DAY_S
}

fn solar<'a>(
    root: &'a DataRoot,
    ds: &'a DataSet,
    index: Option<&Arc<TestMassIndex>>,
    threads: usize,
) -> SolarBuild<'a> {
    SolarBuild {
        root,
        ds,
        test_masses: index.cloned(),
        origin: solar_system_origin(),
        cfg: config(threads),
    }
}

fn built(root: &DataRoot, ds: &DataSet, index: &Arc<TestMassIndex>, t0: f64, th: usize) -> World {
    World::new_solar_with_categories(
        registry(),
        &solar(root, ds, Some(index), th),
        t0,
        &mut |_| {},
    )
    .expect("monde de production")
}

/// Lot 1d d'E1.2 : le constructeur de production porte les lunes en sous-systèmes ; l'égalité à la construction manuelle (un
/// seul bloc de 26 corps) est celle du chemin d'un bloc, conservé comme référence (`new_solar_single_block`). Le chemin à
/// sous-systèmes a ses propres contrôles (`e12_1d_*`).
fn built_single_block(
    root: &DataRoot,
    ds: &DataSet,
    index: &Arc<TestMassIndex>,
    t0: f64,
    th: usize,
) -> World {
    World::new_solar_single_block_with_categories(
        registry(),
        &solar(root, ds, Some(index), th),
        t0,
        &mut |_| {},
    )
    .expect("monde à un bloc")
}

/// Référence INDÉPENDANTE du constructeur de production : la construction manuelle du test P3 d'origine, mais avec les
/// états recalculés ici par `start_epoch` (époque de départ du § 3.2) et `propagate_test_masses`, groupés à la main par
/// époque de départ, sans passer par `derive_test_mass_states` ni `derive_from_year`.
fn manual_initial(
    root: &DataRoot,
    ds: &DataSet,
    index: &TestMassIndex,
    t0: f64,
    threads: usize,
) -> InitialConditions {
    let mut init = initial_conditions(root, ds, t0).expect("conditions initiales");
    let anchor = init.grid_epoch_tdb_s;
    let year = load_year(root, calendar::year_of_tdb_s(t0), index).expect("année de T0");
    let mut states: Vec<Option<(StateVector, bool, f64)>> = vec![None; index.entries.len()];
    // Groupes (époque de départ, indices, états stockés), dans l'ordre d'apparition.
    let mut groups: Vec<(f64, Vec<usize>, Vec<StateVector>)> = Vec::new();
    for (k, entry) in index.entries.iter().enumerate() {
        let start = start_epoch(entry, &year.objects[&entry.id], anchor).expect("époque de départ");
        let (e, stored) = (start.epoch.t_tdb_s, start.epoch.state);
        if e == anchor {
            states[k] = Some((stored, true, e));
        } else if let Some(g) = groups.iter_mut().find(|g| g.0 == e) {
            g.1.push(k);
            g.2.push(stored);
        } else {
            groups.push((e, vec![k], vec![stored]));
        }
    }
    for (e, members, stored) in groups {
        let derived =
            propagate_test_masses(root, ds, e, &stored, anchor, threads).expect("propagation");
        for (k, state) in members.into_iter().zip(derived) {
            states[k] = Some((state, false, e));
        }
    }
    for (entry, state) in index.entries.iter().zip(states) {
        let (state, exact, epoch_tdb_s) = state.expect("état");
        let real = Provenance::Real {
            source: entry.source,
        };
        let state_provenance = if exact {
            real.clone()
        } else {
            Provenance::Derived {
                model: ModelId("ias15-nbody".into()),
                inputs: vec![DerivedInput::SourceState {
                    object: entry.id,
                    epoch_tdb_s,
                    source: entry.source,
                }],
            }
        };
        let object = Object {
            id: entry.id,
            category: pandora_model::CategoryId::new(TEST_MASS_CATEGORY),
            name: entry.name.clone(),
            horizons_id: Some(entry.horizons_command.clone()),
            region: RegionId(0),
            provenance: real,
            state_provenance,
            properties: Default::default(),
        };
        init.objects.push((object, state));
    }
    init
}

fn manual_world(init: InitialConditions, threads: usize) -> World {
    World::new_with_factory(
        registry(),
        init,
        solar_system_origin(),
        config(threads),
        move |build: &RegionBuild| solar_nbody_region(build, threads),
    )
    .expect("monde manuel")
}

fn state_bits(init: &InitialConditions) -> Vec<u64> {
    init.objects
        .iter()
        .flat_map(|(_, s)| s.position_m.into_iter().chain(s.velocity_m_per_s))
        .map(f64::to_bits)
        .collect()
}

#[test]
fn production_construction_equals_the_manual_p3_construction_bit_for_bit() {
    let (root, ds) = real();
    let index = sample(&root, &ds);
    // Une date qui n'est pas un nœud (propagation), un nœud (états exacts possibles), une date des années 1990.
    for t0 in [tdb(2030, 73.5), tdb(2026, 0.0), tdb(1990, 200.25)] {
        let manual = manual_initial(&root, &ds, &index, t0, 2);
        let production = solar_initial_conditions(&root, &ds, Some(&index), t0, 2, &mut |_| {})
            .expect("conditions de production");
        assert_eq!(production.objects.len(), 26 + 18);
        assert_eq!(production.t0_tdb_s.to_bits(), manual.t0_tdb_s.to_bits());
        assert_eq!(
            production.grid_epoch_tdb_s.to_bits(),
            manual.grid_epoch_tdb_s.to_bits()
        );
        assert_eq!(state_bits(&production), state_bits(&manual), "états, {t0}");
        let objects =
            |i: &InitialConditions| i.objects.iter().map(|(o, _)| o.clone()).collect::<Vec<_>>();
        assert_eq!(objects(&production), objects(&manual), "objets, {t0}");
        // La provenance des fichiers lus s'ajoute aux empreintes (ADR-0019 : scénario rejoué sur une autre génération).
        // Empreintes EXACTES : celles de la construction massive, puis l'index et le `.bin` de l'année de T0.
        let year = calendar::year_of_tdb_s(t0);
        let year_digest = load_year(&root, year, &index).expect("année").digest;
        assert_eq!(year_digest.path, format!("data/testmasses/{year}.bin"));
        assert_eq!(year_digest.sha256, index.files[&year], "empreinte de files");
        assert_eq!(index.digest.path, "data/testmasses/index.json");
        let mut expected = manual.digests.clone();
        expected.push(index.digest.clone());
        expected.push(year_digest);
        // P8b0 : puis les éphémérides lues par la dérivation (un fichier par groupe d'époque de départ, celui de l'année
        // du nœud le plus ancien de min(E, ancre)), dans l'ordre des groupes (époques croissantes), sans doublon de chemin.
        let stored = load_year(&root, year, &index).expect("année");
        let anchor = production.grid_epoch_tdb_s;
        let mut epochs: Vec<f64> = index
            .entries
            .iter()
            .map(|e| {
                start_epoch(e, &stored.objects[&e.id], anchor)
                    .expect("époque")
                    .epoch
                    .t_tdb_s
            })
            .filter(|&e| e != anchor)
            .collect();
        epochs.sort_by(f64::total_cmp);
        for e in epochs {
            let lo = initial_conditions(&root, &ds, e.min(anchor)).expect("nœud de départ");
            // Les deux fichiers d'année lus : sous-systèmes d'E1.2, puis éphémérides d'E1.1 (le dernier).
            for digest in &lo.digests[lo.digests.len() - 2..] {
                if !expected.iter().any(|d| d.path == digest.path) {
                    expected.push(digest.clone());
                }
            }
        }
        assert_eq!(production.digests, expected, "empreintes, {t0}");

        let mut a = manual_world(manual, 2);
        let mut b = built_single_block(&root, &ds, &index, t0, 2);
        assert_eq!(a.state_hash(), b.state_hash(), "à T0 = {t0}");
        a.advance_to(t0 + 400.0 * DAY_S).unwrap();
        b.advance_to(t0 + 400.0 * DAY_S).unwrap();
        assert_eq!(a.state_hash(), b.state_hash(), "après 400 j, T0 = {t0}");
    }
}

#[test]
fn the_constructed_world_is_bit_identical_for_1_2_3_and_6_threads() {
    let (root, ds) = real();
    let index = sample(&root, &ds);
    let t0 = tdb(2041, 200.0);
    let run = |threads: usize| {
        let init = solar_initial_conditions(&root, &ds, Some(&index), t0, threads, &mut |_| {})
            .expect("conditions");
        let mut w = built(&root, &ds, &index, t0, threads);
        let at_t0 = w.state_hash();
        w.advance_to(t0 + 40.0 * DAY_S).unwrap();
        (state_bits(&init), at_t0, w.state_hash())
    };
    let reference = run(1);
    for threads in [2, 3, 6] {
        assert_eq!(run(threads), reference, "{threads} fils");
    }
}

#[test]
fn a_jump_rebuilds_the_test_masses_and_equals_a_direct_construction() {
    let (root, ds) = real();
    let index = sample(&root, &ds);
    let t_from = tdb(2026, 0.0);
    // Vers l'avant, vers l'arrière de l'ancre d'origine, et vers une date hors nœud.
    for t_to in [tdb(2050, 10.5), tdb(1990, 3.0), tdb(2030, 73.5)] {
        let mut jumped = built(&root, &ds, &index, t_from, 2);
        jumped.advance_to(t_from + 20.0 * DAY_S).unwrap();
        let mut stages = Vec::new();
        jumped
            .jump_to_with_progress(&root, &ds, t_to, &mut |f| stages.push(f))
            .expect("saut avec masses-tests");
        assert_eq!(jumped.objects().iter().count(), 26 + 18);
        assert_eq!(jumped.time_tdb_s().to_bits(), t_to.to_bits());
        assert_eq!(jumped.anchor_tdb_s().to_bits(), t_to.to_bits());
        let mut direct = built(&root, &ds, &index, t_to, 2);
        // Écart mesuré : nul (même chemin de construction, mêmes bits).
        assert_eq!(jumped.state_hash(), direct.state_hash(), "à {t_to}");
        jumped.advance_to(t_to + 90.0 * DAY_S).unwrap();
        direct.advance_to(t_to + 90.0 * DAY_S).unwrap();
        assert_eq!(jumped.state_hash(), direct.state_hash(), "+90 j, {t_to}");
        assert_eq!(stages.first(), Some(&0.0));
        assert_eq!(stages.last(), Some(&1.0));
    }
}

#[test]
fn a_world_without_a_test_mass_index_still_refuses_to_jump_with_test_masses() {
    let (root, ds) = real();
    let index = sample(&root, &ds);
    let t0 = tdb(2035, 0.0);
    // Monde construit à la main : masses-tests présentes, aucun index pour les recréer.
    let mut world = manual_world(manual_initial(&root, &ds, &index, t0, 2), 2);
    let hash = world.state_hash();
    let err = world
        .jump_to(&root, &ds, tdb(2040, 0.0))
        .expect_err("masses-tests non reconstructibles");
    assert!(matches!(err, WorldError::JumpWithTestMasses));
    assert_eq!(world.state_hash(), hash, "un refus ne change rien");
    // Monde du produit sans index (aucune masse-test) : le saut reste permis.
    let mut bare =
        World::new_solar_with_categories(registry(), &solar(&root, &ds, None, 2), t0, &mut |_| {})
            .expect("monde nu");
    assert_eq!(bare.objects().iter().count(), 26);
    bare.jump_to(&root, &ds, tdb(2040, 0.0)).expect("saut nu");
    assert_eq!(bare.objects().iter().count(), 26);
}

#[test]
fn progress_is_monotone_from_zero_to_one() {
    let (root, ds) = real();
    let index = sample(&root, &ds);
    let mut seen = Vec::new();
    solar_initial_conditions(&root, &ds, Some(&index), tdb(2030, 73.5), 2, &mut |f| {
        seen.push(f);
    })
    .expect("conditions");
    assert!(
        seen.len() >= 3,
        "au moins un groupe de propagation : {seen:?}"
    );
    assert_eq!(seen[0], 0.0);
    assert_eq!(*seen.last().unwrap(), 1.0);
    assert!(seen.windows(2).all(|w| w[0] <= w[1]), "{seen:?}");
    assert!(seen.iter().all(|f| (0.0..=1.0).contains(f)));
    // Sans masse-test : début et fin, sans erreur.
    let mut bare = Vec::new();
    solar_initial_conditions(&root, &ds, None, tdb(2030, 73.5), 2, &mut |f| bare.push(f))
        .expect("conditions nues");
    assert_eq!((bare.first(), bare.last()), (Some(&0.0), Some(&1.0)));
}

/// Racine temporaire minimale : sources, corps, éphémérides 2029 à 2031 et masses-tests de l'échantillon.
struct TempRoot(PathBuf);

impl TempRoot {
    fn new(name: &str) -> Self {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = std::env::temp_dir().join(format!("pandora-p4b-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let data = dir.join("data");
        std::fs::create_dir_all(data.join("ephemeris")).unwrap();
        std::fs::create_dir_all(data.join("ephemeris-subsystems")).unwrap();
        std::fs::copy(repo.join("data/sources.json"), data.join("sources.json")).unwrap();
        copy_dir(&repo.join("data/bodies"), &data.join("bodies"));
        for year in 2029..=2031 {
            for folder in ["ephemeris", "ephemeris-subsystems"] {
                let file = format!("{folder}/{year}.json");
                std::fs::copy(repo.join("data").join(&file), data.join(&file)).unwrap();
            }
        }
        let tm = data.join("testmasses");
        std::fs::create_dir_all(&tm).unwrap();
        for entry in std::fs::read_dir(repo.join("data/testmasses")).unwrap() {
            let path = entry.unwrap().path();
            if path.is_file() {
                std::fs::copy(&path, tm.join(path.file_name().unwrap())).unwrap();
            }
        }
        Self(dir)
    }

    fn root(&self) -> DataRoot {
        locate_root(Some(&self.0), Path::new(".")).expect("racine temporaire")
    }

    fn file(&self, rel: &str) -> PathBuf {
        self.0.join(rel)
    }
}

impl Drop for TempRoot {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() {
            std::fs::copy(&path, to.join(path.file_name().unwrap())).unwrap();
        }
    }
}

fn build_in(root: &DataRoot, ds: &DataSet, t0: f64) -> Result<World, WorldError> {
    let index = Arc::new(load_index(root, &ds.sources).map_err(WorldError::Data)?);
    World::new_solar_with_categories(
        registry(),
        &solar(root, ds, Some(&index), 1),
        t0,
        &mut |_| {},
    )
}

#[test]
fn a_missing_or_corrupt_set_is_an_explicit_error_never_an_empty_world() {
    let t0 = tdb(2030, 73.5);
    // Témoin : la racine temporaire minimale construit un monde de 26 + 18 objets.
    let ok = TempRoot::new("ok");
    let (root, ds) = (ok.root(), load(&ok.root()).unwrap());
    let world = build_in(&root, &ds, t0).expect("racine témoin");
    assert_eq!(world.objects().iter().count(), 26 + 18);
    // Jeu complet absent : `load_index` se replie sur l'échantillon AVEC avertissement (ADR-0019 point 4)...
    let fallback = load_index(&root, &ds.sources).expect("repli");
    assert_eq!(fallback.set, TestMassSet::Sample);
    assert!(fallback.fallback.is_some());
    // ... et demander explicitement le jeu complet absent est une erreur, pas un monde vide.
    assert!(matches!(
        load_index_of(&root, &ds.sources, TestMassSet::Full),
        Err(DataError::Io { .. })
    ));

    // Fichier de l'année absent.
    let missing = TempRoot::new("missing");
    std::fs::remove_file(missing.file("data/testmasses/2030.bin")).unwrap();
    let (root, ds) = (missing.root(), load(&missing.root()).unwrap());
    let err = build_in(&root, &ds, t0).err().expect("année absente");
    assert!(
        matches!(err, WorldError::Data(DataError::Io { .. })),
        "{err:?}"
    );

    // Fichier de l'année altéré : empreinte différente de `files`.
    let corrupt = TempRoot::new("corrupt");
    let path = corrupt.file("data/testmasses/2030.bin");
    let mut bytes = std::fs::read(&path).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 0x01;
    std::fs::write(&path, bytes).unwrap();
    let (root, ds) = (corrupt.root(), load(&corrupt.root()).unwrap());
    let err = build_in(&root, &ds, t0).err().expect("fichier altéré");
    assert!(
        matches!(err, WorldError::Data(DataError::DigestMismatch { .. })),
        "{err:?}"
    );

    // Index illisible.
    let broken = TempRoot::new("broken");
    std::fs::write(broken.file("data/testmasses/index.json"), b"{ pas du json").unwrap();
    let (root, ds) = (broken.root(), load(&broken.root()).unwrap());
    let err = build_in(&root, &ds, t0).err().expect("index illisible");
    assert!(
        matches!(err, WorldError::Data(DataError::Schema { .. })),
        "{err:?}"
    );
}

fn wait_until(what: &str, limit: Duration, mut ready: impl FnMut() -> bool) {
    let begun = Instant::now();
    while !ready() {
        assert!(begun.elapsed() < limit, "délai dépassé : {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn the_host_jump_rebuilds_the_test_masses_and_reports_progress() {
    let (root, ds) = real();
    let index = sample(&root, &ds);
    let t0 = tdb(2026, 0.0);
    let t_jump = tdb(2050, 10.5);
    let world = built(&root, &ds, &index, t0, 2);
    let host = spawn(world, root.clone(), Arc::new(ds)).expect("hôte");
    host.send(HostCommand::Pause(true)).unwrap();
    host.send(HostCommand::Jump(t_jump)).unwrap();
    let mut all = Vec::new();
    wait_until("progression close", Duration::from_secs(60), || {
        all.extend(host.notices());
        all.iter().any(
            |n| matches!(n, HostNotice::Progress { replay_fraction } if *replay_fraction == 1.0),
        )
    });
    assert!(
        !all.iter().any(|n| matches!(n, HostNotice::Rejected { .. })),
        "{all:?}"
    );
    let fractions: Vec<f64> = all
        .iter()
        .filter_map(|n| match n {
            HostNotice::Progress { replay_fraction } => Some(*replay_fraction),
            _ => None,
        })
        .collect();
    assert_eq!(fractions.first(), Some(&0.0));
    assert!(fractions.windows(2).all(|w| w[0] <= w[1]), "{fractions:?}");
    assert_eq!(host.objects().iter().count(), 26 + 18);
    assert_eq!(host.earliest_tdb_s().to_bits(), t_jump.to_bits());
    assert!(host.objects().get(ObjectId(1 << 20)).is_some());
    host.stop().unwrap();
}

fn provenances_of(world: &World) -> Vec<(ObjectId, Provenance, Provenance)> {
    world
        .objects()
        .iter()
        .map(|o| (o.id, o.provenance.clone(), o.state_provenance.clone()))
        .collect()
}

#[test]
fn the_catalogue_provenance_survives_a_jump_and_the_derived_state_names_its_input() {
    let (root, ds) = real();
    let index = sample(&root, &ds);
    let mut world = built(&root, &ds, &index, tdb(2026, 0.0), 2);
    let catalogue = |w: &World| {
        index
            .entries
            .iter()
            .map(|e| {
                let o = w.objects().get(e.id).expect("masse-test");
                // La provenance de l'objet est la source du catalogue, quelle que soit la date.
                assert_eq!(o.provenance, Provenance::Real { source: e.source });
                assert!(ds.sources.get(e.source).is_some(), "source consultable");
                o.provenance.clone()
            })
            .collect::<Vec<_>>()
    };
    let before = catalogue(&world);
    // Après un saut à une date hors nœud, des états sont dérivés : la provenance de l'objet ne bouge pas.
    world.jump_to(&root, &ds, tdb(2030, 73.5)).expect("saut");
    assert_eq!(catalogue(&world), before);
    let mut derived = 0;
    for e in &index.entries {
        match &world.objects().get(e.id).unwrap().state_provenance {
            Provenance::Derived { model, inputs } => {
                assert_eq!(model.0, "ias15-nbody");
                // Une seule entrée : l'état de l'objet à une époque, dans la source du catalogue (ADR-0020).
                assert_eq!(inputs.len(), 1);
                assert!(
                    matches!(&inputs[0], DerivedInput::SourceState { object, source, .. }
                        if *object == e.id && *source == e.source),
                    "{inputs:?}"
                );
                derived += 1;
            }
            other => assert_eq!(other, &Provenance::Real { source: e.source }),
        }
    }
    assert!(derived > 0, "des états dérivés à cette date");
    // Le saut suivant à un nœud où l'état stocké est celui de l'ancre : ces états redeviennent `Real`.
    let t_exact = tdb(2030, 0.0);
    let year = load_year(&root, 2030, &index).unwrap();
    let stored_here = index
        .entries
        .iter()
        .filter(|e| year.objects[&e.id].iter().any(|s| s.t_tdb_s == t_exact))
        .count();
    world.jump_to(&root, &ds, t_exact).expect("saut au nœud");
    assert_eq!(catalogue(&world), before);
    let real_states = provenances_of(&world)
        .iter()
        .filter(|(id, _, st)| id.0 >= 1 << 20 && matches!(st, Provenance::Real { .. }))
        .count();
    assert!(real_states >= stored_here, "{real_states} < {stored_here}");
}

#[test]
fn a_failed_jump_changes_nothing() {
    let (root, ds) = real();
    let index = sample(&root, &ds);
    let t0 = tdb(2026, 0.0);
    let mut world = built(&root, &ds, &index, t0, 2);
    world.advance_to(t0 + 50.0 * DAY_S).unwrap();
    world.snapshot_event_boundary();
    world.advance_to(t0 + 80.0 * DAY_S).unwrap();
    let observe = |w: &World| {
        (
            w.state_hash(),
            w.time_tdb_s().to_bits(),
            w.anchor_tdb_s().to_bits(),
            w.snapshot_times_tdb_s(),
            w.snapshot_stats(),
            provenances_of(w),
        )
    };
    let before = observe(&world);
    // Le fichier de l'année cible manque : la reconstruction échoue après avoir commencé.
    let broken = TempRoot::new("failed-jump");
    std::fs::remove_file(broken.file("data/testmasses/2030.bin")).unwrap();
    let (broken_root, broken_ds) = (broken.root(), load(&broken.root()).unwrap());
    let err = world
        .jump_to(&broken_root, &broken_ds, tdb(2030, 73.5))
        .expect_err("fichier absent");
    assert!(
        matches!(err, WorldError::Data(DataError::Io { .. })),
        "{err:?}"
    );
    assert_eq!(observe(&world), before);
    // Le monde reste utilisable : retour au snapshot puis rejeu.
    world.rewind_to(t0 + 50.0 * DAY_S).expect("retour");
    world.advance_to(t0 + 80.0 * DAY_S).unwrap();
    assert_eq!(world.state_hash(), before.0);
    // Date hors plage avec masses-tests : même chose.
    assert!(matches!(
        world.jump_to(&root, &ds, T0_MAX_TDB_S + 1.0),
        Err(WorldError::OutOfRange(_))
    ));
    assert_eq!(world.state_hash(), before.0);
}

#[test]
fn a_rewind_after_a_jump_is_bit_identical_and_a_second_jump_restarts_the_timeline() {
    let (root, ds) = real();
    let index = sample(&root, &ds);
    let mut world = built(&root, &ds, &index, tdb(2026, 0.0), 2);
    let t_j = tdb(2037, 20.5);
    world.jump_to(&root, &ds, t_j).expect("saut");
    let mut recorded = vec![(t_j, world.state_hash())];
    for k in 1..=4 {
        world.advance_to(t_j + 37.3 * f64::from(k) * DAY_S).unwrap();
        world.snapshot_event_boundary();
        recorded.push((world.time_tdb_s(), world.state_hash()));
    }
    let end = t_j + 300.0 * DAY_S;
    world.advance_to(end).unwrap();
    let end_hash = world.state_hash();
    for &(t, hash) in recorded.iter().rev() {
        world.rewind_to(t).expect("retour");
        assert_eq!(world.state_hash(), hash, "retour à {t}");
        world.advance_to(end).unwrap();
        assert_eq!(world.state_hash(), end_hash, "rejeu depuis {t}");
    }
    // Retour hors snapshot, au milieu d'un bloc : égal à une avance directe d'un monde construit au saut.
    let mut straight = built(&root, &ds, &index, t_j, 2);
    let t_mid = t_j + 111.111 * DAY_S;
    straight.advance_to(t_mid).unwrap();
    world.rewind_to(t_mid).unwrap();
    assert_eq!(world.state_hash(), straight.state_hash());
    // Avant l'ancre du saut : refusé.
    assert!(matches!(
        world.rewind_to(t_j - 1.0),
        Err(WorldError::RewindBeforeAnchor { .. })
    ));
    // Second saut après un retour : nouvelle ancre, égal à une construction directe.
    let t_k = tdb(2061, 3.25);
    world.jump_to(&root, &ds, t_k).expect("second saut");
    assert_eq!(world.anchor_tdb_s().to_bits(), t_k.to_bits());
    let mut direct = built(&root, &ds, &index, t_k, 2);
    assert_eq!(world.state_hash(), direct.state_hash());
    world.advance_to(t_k + 60.0 * DAY_S).unwrap();
    direct.advance_to(t_k + 60.0 * DAY_S).unwrap();
    assert_eq!(world.state_hash(), direct.state_hash());
    assert!(matches!(
        world.rewind_to(t_j),
        Err(WorldError::RewindBeforeAnchor { .. })
    ));
    assert_eq!(world.objects().iter().count(), 26 + 18);
}

#[test]
fn the_jump_bounds_work_with_test_masses() {
    let (root, ds) = real();
    let index = sample(&root, &ds);
    for bound in [T0_MIN_TDB_S, T0_MAX_TDB_S] {
        let mut world = built(&root, &ds, &index, tdb(2026, 0.0), 2);
        world.jump_to(&root, &ds, bound).expect("saut à la borne");
        let mut direct = built(&root, &ds, &index, bound, 2);
        assert_eq!(world.objects().iter().count(), 26 + 18);
        assert_eq!(world.state_hash(), direct.state_hash(), "borne {bound}");
        if bound == T0_MIN_TDB_S {
            // Vers l'intérieur de la plage depuis la borne basse : avance sans erreur.
            world.advance_to(bound + 40.0 * DAY_S).unwrap();
            direct.advance_to(bound + 40.0 * DAY_S).unwrap();
            assert_eq!(world.state_hash(), direct.state_hash());
        }
    }
    // Un instant juste hors de la plage, ou non fini, est refusé, masses-tests comprises.
    let mut world = built(&root, &ds, &index, tdb(2026, 0.0), 2);
    for bad in [T0_MIN_TDB_S - 1.0, T0_MAX_TDB_S + 1.0, f64::NAN] {
        assert!(matches!(
            world.jump_to(&root, &ds, bad),
            Err(WorldError::OutOfRange(_))
        ));
    }
}

#[test]
fn a_failed_host_jump_reports_zero_rejected_one() {
    let (root, ds) = real();
    let index = sample(&root, &ds);
    let t0 = tdb(2026, 0.0);
    let world = built(&root, &ds, &index, t0, 2);
    // L'hôte reconstruit depuis une racine où le fichier de l'année cible manque.
    let broken = TempRoot::new("host-failed-jump");
    std::fs::remove_file(broken.file("data/testmasses/2030.bin")).unwrap();
    let broken_ds = Arc::new(load(&broken.root()).unwrap());
    let host = spawn(world, broken.root(), broken_ds).expect("hôte");
    host.send(HostCommand::Pause(true)).unwrap();
    host.send(HostCommand::Jump(tdb(2030, 73.5))).unwrap();
    let mut all = Vec::new();
    wait_until("progression close", Duration::from_secs(60), || {
        all.extend(host.notices());
        all.iter().any(
            |n| matches!(n, HostNotice::Progress { replay_fraction } if *replay_fraction == 1.0),
        )
    });
    let kinds: Vec<String> = all
        .iter()
        .filter_map(|n| match n {
            HostNotice::Progress { replay_fraction } => Some(format!("progress {replay_fraction}")),
            HostNotice::Rejected { key, .. } => Some(format!("rejected {}", key.0)),
            _ => None,
        })
        .collect();
    assert_eq!(
        kinds.first().map(String::as_str),
        Some("progress 0"),
        "{kinds:?}"
    );
    assert_eq!(
        kinds.last().map(String::as_str),
        Some("progress 1"),
        "{kinds:?}"
    );
    let rejected = kinds
        .iter()
        .position(|k| k.starts_with("rejected"))
        .expect("refus");
    assert!(rejected > 0 && rejected < kinds.len() - 1, "{kinds:?}");
    // L'ancre n'a pas bougé, le monde garde ses masses-tests.
    assert_eq!(host.earliest_tdb_s().to_bits(), t0.to_bits());
    assert_eq!(host.objects().iter().count(), 26 + 18);
    host.stop().unwrap();
}

/// Époque de départ E de chaque masse-test, recalculée ici par `start_epoch` (§ 3.2), indépendamment du constructeur.
fn expected_epochs(
    root: &DataRoot,
    index: &TestMassIndex,
    anchor_tdb_s: f64,
    t0: f64,
) -> Vec<(ObjectId, f64)> {
    let year = load_year(root, calendar::year_of_tdb_s(t0), index).expect("année de T0");
    index
        .entries
        .iter()
        .map(|e| {
            let start = start_epoch(e, &year.objects[&e.id], anchor_tdb_s).expect("époque");
            (e.id, start.epoch.t_tdb_s)
        })
        .collect()
}

fn serialized_states(world: &World) -> Vec<String> {
    world
        .objects()
        .iter()
        .map(|o| serde_json::to_string(&(o.id, &o.provenance, &o.state_provenance)).unwrap())
        .collect()
}

#[test]
fn the_derived_state_names_the_stored_epoch_it_starts_from() {
    let (root, ds) = real();
    let index = sample(&root, &ds);
    // Date hors nœud : des états dérivés, dont l'ancre n'est pas T0.
    let t0 = tdb(2030, 73.5);
    let world = built(&root, &ds, &index, t0, 2);
    let anchor = initial_conditions(&root, &ds, t0).unwrap().grid_epoch_tdb_s;
    let year = load_year(&root, calendar::year_of_tdb_s(t0), &index).unwrap();
    let (mut derived, mut exact) = (0, 0);
    for (e, (id, epoch)) in index
        .entries
        .iter()
        .zip(expected_epochs(&root, &index, anchor, t0))
    {
        assert_eq!(e.id, id);
        let state_provenance = &world.objects().get(id).unwrap().state_provenance;
        if epoch == anchor {
            assert_eq!(state_provenance, &Provenance::Real { source: e.source });
            exact += 1;
            continue;
        }
        let Provenance::Derived { inputs, .. } = state_provenance else {
            panic!("{id:?} : {state_provenance:?}");
        };
        let [
            DerivedInput::SourceState {
                object,
                epoch_tdb_s,
                source,
            },
        ] = inputs.as_slice()
        else {
            panic!("{id:?} : {inputs:?}");
        };
        assert_eq!(*object, id);
        assert_eq!(*source, e.source);
        assert_eq!(epoch_tdb_s.to_bits(), epoch.to_bits(), "E de {id:?}");
        assert!(
            year.objects[&id]
                .iter()
                .any(|s| s.t_tdb_s.to_bits() == epoch.to_bits()),
            "E est une époque stockée de {id:?}"
        );
        assert_ne!(
            epoch_tdb_s.to_bits(),
            anchor.to_bits(),
            "E diffère de l'ancre"
        );
        assert!(ds.sources.get(*source).is_some());
        // Le panneau d'objet donne la même provenance.
        assert_eq!(&world.state_of(id).unwrap().provenance, state_provenance);
        derived += 1;
    }
    assert!(
        derived > 0,
        "des états dérivés à cette date ({exact} exacts)"
    );
    // À un nœud, l'état stocké est celui de l'ancre : `Real` (E = ancre).
    let t_node = tdb(2030, 0.0);
    let at_node = built(&root, &ds, &index, t_node, 2);
    let anchor_node = initial_conditions(&root, &ds, t_node)
        .unwrap()
        .grid_epoch_tdb_s;
    for (e, (id, epoch)) in
        index
            .entries
            .iter()
            .zip(expected_epochs(&root, &index, anchor_node, t_node))
    {
        if epoch == anchor_node {
            let sp = &at_node.objects().get(id).unwrap().state_provenance;
            assert_eq!(sp, &Provenance::Real { source: e.source });
        }
    }
}

#[test]
fn the_derived_provenance_does_not_depend_on_threads_or_on_a_jump_round_trip() {
    let (root, ds) = real();
    let index = sample(&root, &ds);
    let (a, b) = (tdb(2030, 73.5), tdb(2041, 200.0));
    let reference = serialized_states(&built(&root, &ds, &index, a, 1));
    assert!(reference.iter().any(|t| t.contains("SourceState")));
    for threads in [2, 3, 6] {
        let w = built(&root, &ds, &index, a, threads);
        assert_eq!(serialized_states(&w), reference, "{threads} fils");
    }
    let mut world = built(&root, &ds, &index, a, 2);
    world.jump_to(&root, &ds, b).expect("saut A vers B");
    assert_ne!(serialized_states(&world), reference, "B diffère de A");
    world.jump_to(&root, &ds, a).expect("saut B vers A");
    assert_eq!(serialized_states(&world), reference, "après A, B, A");
}

#[test]
fn the_state_hash_ignores_the_derivation_epoch() {
    let (root, ds) = real();
    let index = sample(&root, &ds);
    let t0 = tdb(2030, 73.5);
    let first = manual_initial(&root, &ds, &index, t0, 2);
    let mut second = first.clone();
    let mut changed = 0;
    for (object, _) in &mut second.objects {
        if let Provenance::Derived { inputs, .. } = &mut object.state_provenance {
            for input in inputs {
                if let DerivedInput::SourceState { epoch_tdb_s, .. } = input {
                    *epoch_tdb_s += DAY_S;
                    changed += 1;
                }
            }
        }
    }
    assert!(changed > 0, "des états dérivés à modifier");
    let (w1, w2) = (manual_world(first, 2), manual_world(second, 2));
    assert_ne!(serialized_states(&w1), serialized_states(&w2), "E diffère");
    assert_eq!(w1.state_hash(), w2.state_hash());
}

#[test]
fn the_selected_state_gives_the_grid_anchor_not_t0() {
    let (root, ds) = real();
    let index = sample(&root, &ds);
    let t0 = tdb(2030, 73.5);
    let grid = initial_conditions(&root, &ds, t0).unwrap().grid_epoch_tdb_s;
    assert!(grid < t0, "T0 hors nœud");
    let mut world = built(&root, &ds, &index, t0, 2);
    assert_eq!(world.anchor_tdb_s().to_bits(), t0.to_bits());
    let ids = [ObjectId(1 << 20), world.objects().iter().next().unwrap().id];
    let anchors = |w: &World| ids.map(|id| w.state_of(id).unwrap().state_anchor_tdb_s.to_bits());
    assert_eq!(anchors(&world), [grid.to_bits(); 2]);
    world.advance_to(t0 + 30.0 * DAY_S).unwrap();
    assert_eq!(anchors(&world), [grid.to_bits(); 2], "après avance");
    world.rewind_to(t0 + 10.0 * DAY_S).unwrap();
    assert_eq!(anchors(&world), [grid.to_bits(); 2], "après retour arrière");
    // Un saut reconstruit le monde : l'ancre est celle de la nouvelle date.
    let t1 = tdb(2041, 200.0);
    world.jump_to(&root, &ds, t1).unwrap();
    let grid1 = initial_conditions(&root, &ds, t1).unwrap().grid_epoch_tdb_s;
    assert_eq!(anchors(&world), [grid1.to_bits(); 2], "après saut");
}
