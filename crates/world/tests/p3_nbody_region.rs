//! Lot P3, CA-26 au niveau de la région N-corps du système solaire (`NBodyRegion`, branchée par `solar_nbody_region`),
//! sur les données réelles : 14 corps massifs (Horizons / DE441) et l'ÉCHANTILLON de 18 masses-tests de
//! `data/testmasses/` (`TestMassSet::Sample`, jamais `full/`).
//!
//! | Test | Critère |
//! |---|---|
//! | `ef03_massive_trajectories_are_bit_identical_with_and_without_test_masses` | EF-03 / D3 : les 14 corps massifs sont bit-identiques avec ou sans les 18 masses-tests |
//! | `the_world_is_bit_identical_for_every_thread_count_and_advance_cadence` | ENF-08 / D7 : `World::state_hash` identique pour 1, 2, 4, 7 fils et pour une avance découpée |
//! | `snapshot_then_restore_replays_bit_for_bit` | EF-08, ADR-0009 règle 7 : restaurer puis rejouer = ne pas restaurer |
//! | `adding_changing_or_removing_a_test_mass_changes_no_other_bit` | EF-03 : événements sur une masse-test sans couper le massif ni les autres masses-tests |
//! | `stored_epochs_close_forward_and_backward` | `TOL-40` (fermeture, masses-tests-donnees.md § 3.4) avec le chemin avant et le chemin arrière |
//! | `hard_synchronisation_matches_the_global_integrator` | `TOL-35` avec une synchronisation dure non alignée (ADR-0009 règle 6) |
//! | `snapshot_after_an_event_restores_the_region_and_replays_bit_for_bit` | EF-08 : snapshot après ajout, modification, retrait d'une masse-test = région à l'instant, rejeu identique |
//! | `hard_synchronisation_right_after_an_event_matches_a_plain_advance` | ADR-0009 règle 6 : coupe dure juste après un événement sur une masse-test (`TOL-35`) |
//! | `restoring_after_a_remove_then_an_add_of_the_same_count_restores_the_index_mapping` | EF-08 : la correspondance indice local -> objet fait partie du snapshot |
//! | `events_the_region_cannot_honour_yet_are_refused` | refus explicite (propriété d'une masse-test, catégorie sans rôle de masse-test) |
//! | `production_memory_does_not_grow_with_the_length_of_an_advance` | pic de l'anneau indépendant de la longueur de l'avance |
//! | `derived_start_states_do_not_depend_on_the_thread_count` | ENF-08 : états de départ dérivés identiques pour 1 et 4 fils |

mod support;
mod tol39_common;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use pandora_data::testmasses::{
    TEST_MASS_CATEGORY, TestMassIndex, TestMassSet, load_index_of, load_year,
};
// Scène d'E1.1 (`load_e11_scene`, 14 corps) : le critère (P3 : région N-corps contre la référence figée) est celui de la scène à 14 corps.
use pandora_data::{
    DataRoot, DataSet, InitialConditions, calendar, load_e11_scene as load, locate_root,
};
use pandora_events::Change;
use pandora_model::galactic::solar_system_origin;
use pandora_model::{
    Category, CategoryRegistry, DynamicsRole, Object, ObjectId, PropertyKey, RenderHint,
    StateVector,
};
use pandora_sim::constants::{AU_M, DAY_S, DEFAULT_EPS, JULIAN_YEAR_S};
use pandora_sim::{ForceKernel, ForceModel, Ias15, Ias15Config, Integrator};
use pandora_world::region::nbody::default_step_params;
use pandora_world::region::testmass_start::{
    derive_test_mass_states, propagate_test_masses, propagate_test_masses_tracked,
};
use pandora_world::region::{NBodyRegion, RegionPropagator};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::solar_initial_conditions;
use pandora_world::world::{RegionBuild, World, WorldConfig, solar_nbody_region};
use sha2::{Digest, Sha256};
use support::{TestCategory, empty_frame};

const TOL_35_M: f64 = 1000.0;
const TOL_40_M: f64 = 3000.0;

fn real() -> (DataRoot, DataSet) {
    let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = locate_root(Some(&dir), Path::new(".")).expect("racine des données");
    let ds = load(&root).expect("chargement");
    (root, ds)
}

fn sample_index(root: &DataRoot, ds: &DataSet) -> TestMassIndex {
    let index =
        load_index_of(root, &ds.sources, TestMassSet::Sample).expect("index de l'échantillon");
    assert_eq!(index.set, TestMassSet::Sample);
    assert_eq!(index.entries.len(), 18, "l'échantillon versionné");
    index
}

fn registry() -> CategoryRegistry {
    let massive = |id| {
        Arc::new(TestCategory::new(
            id,
            DynamicsRole::Massive,
            RenderHint::Sphere { texture: None },
        )) as Arc<dyn Category>
    };
    let mut r = CategoryRegistry::new();
    for id in ["star", "planet", "moon", "dwarf_planet", "asteroid"] {
        r = r.register(massive(id)).unwrap();
    }
    let r = r
        .register(Arc::new(TestCategory::new(
            TEST_MASS_CATEGORY,
            DynamicsRole::TestMass,
            RenderHint::Point,
        )))
        .unwrap();
    // Catégorie des masses-tests ajoutées par événement dans les tests de la région.
    r.register(Arc::new(TestCategory::new(
        "speck",
        DynamicsRole::TestMass,
        RenderHint::Point,
    )))
    .unwrap()
}

fn config(threads: usize) -> WorldConfig {
    WorldConfig {
        snapshot_policy: SnapshotPolicy::default(),
        threads,
    }
}

/// 00:00 TDB du 1er janvier + `days` jours.
fn tdb(year: i32, days: f64) -> f64 {
    calendar::jan_1_tdb_s(year) + days * DAY_S
}

/// Conditions initiales à `t0` : 14 corps massifs et, si `with_test_masses`, les 18 masses-tests de l'échantillon
/// dérivées à l'ancre par le constructeur de production (`solar_initial_conditions`, lot P4b : époque de départ du
/// § 3.2, propagation du lot P3). Sa correspondance bit à bit avec l'ancienne construction manuelle de ce fichier est
/// vérifiée par `p4b_testmass_world.rs`.
fn initial(root: &DataRoot, ds: &DataSet, t0: f64, with_test_masses: bool) -> InitialConditions {
    let index = with_test_masses.then(|| sample_index(root, ds));
    solar_initial_conditions(root, ds, index.as_ref(), t0, 2, &mut |_| {}).expect("conditions")
}

fn world(init: InitialConditions, threads: usize) -> World {
    World::new_with_factory(
        registry(),
        init,
        solar_system_origin(),
        config(threads),
        move |build: &RegionBuild| solar_nbody_region(build, threads),
    )
    .expect("monde")
}

/// Tout ce que `World` publie de l'état des objets massifs `0..14` : bits de la position dans l'univers, de l'état
/// héliocentrique et de la distance au Soleil.
fn massive_bits(w: &World) -> Vec<u64> {
    let mut out = Vec::new();
    for id in 0..14 {
        let s = w.state_of(ObjectId(id)).expect("état");
        out.extend(s.position.cell.map(|c| c as u64));
        out.extend(s.position.offset_m.to_array().map(f64::to_bits));
        let helio = s.heliocentric.expect("primaire");
        out.extend(helio.position_m.map(f64::to_bits));
        out.extend(helio.velocity_m_per_s.map(f64::to_bits));
        out.push(s.distance_to_sun_m.expect("primaire").to_bits());
    }
    out
}

#[test]
fn ef03_massive_trajectories_are_bit_identical_with_and_without_test_masses() {
    let (root, ds) = real();
    // 2030-03-15 12:00 TDB : ni un nœud de la grille Horizons ni une frontière de bloc.
    let t0 = tdb(2030, 73.5);
    let mut bare = world(initial(&root, &ds, t0, false), 1);
    let mut with = world(initial(&root, &ds, t0, true), 1);
    assert_eq!(bare.objects().iter().count(), 14);
    assert_eq!(with.objects().iter().count(), 14 + 18);
    assert_eq!(massive_bits(&bare), massive_bits(&with), "à T0");
    // Instants non alignés sur les blocs, dont une avance de 5 ans.
    let mut t = t0;
    for days in [3.0, 17.0, 40.5, 77.0, 120.25, 365.0, 1000.0, 1825.0] {
        t += days * DAY_S;
        bare.advance_to(t).expect("avance sans masse-test");
        with.advance_to(t).expect("avance avec masses-tests");
        assert_eq!(
            massive_bits(&bare),
            massive_bits(&with),
            "à T0 + {} j",
            (t - t0) / DAY_S
        );
    }
    // La position publiée des 18 masses-tests est bien calculée (finie, héliocentrique plausible).
    let mut frame = empty_frame();
    with.publish(t, &mut frame).expect("publication");
    assert_eq!(frame.test_mass_positions.len(), 18);
    for id in with
        .objects()
        .iter()
        .filter(|o| o.id.0 >= (1 << 20))
        .map(|o| o.id)
    {
        let s = with.state_of(id).expect("état de masse-test");
        assert!(
            s.distance_to_sun_m
                .is_some_and(|d| d.is_finite() && d > 0.0 && d < 1.0e14)
        );
    }
}

#[test]
fn the_world_is_bit_identical_for_every_thread_count_and_advance_cadence() {
    let (root, ds) = real();
    let t0 = tdb(2041, 200.0);
    let t_end = t0 + 400.0 * DAY_S;
    let run = |threads: usize, slice_days: Option<f64>| {
        let mut w = world(initial(&root, &ds, t0, true), threads);
        match slice_days {
            None => {
                w.advance_to(t_end).expect("avance");
            }
            Some(d) => {
                let mut t = t0;
                while t < t_end {
                    t = (t + d * DAY_S).min(t_end);
                    w.advance_to(t).expect("avance");
                }
            }
        }
        let mut frame = empty_frame();
        w.publish(t_end, &mut frame).expect("publication");
        (w.state_hash(), frame.test_mass_positions, massive_bits(&w))
    };
    let reference = run(1, None);
    for (threads, slice) in [
        (2, None),
        (4, None),
        (7, None),
        (1, Some(3.3)),
        (4, Some(29.0)),
    ] {
        let other = run(threads, slice);
        assert_eq!(
            other.0, reference.0,
            "state_hash, {threads} fils, tranches {slice:?}"
        );
        assert_eq!(other.1, reference.1, "positions des masses-tests");
        assert_eq!(other.2, reference.2, "corps massifs");
    }
}

fn region_hash(r: &dyn RegionPropagator) -> [u8; 32] {
    let mut h = Sha256::new();
    r.hash_into(&mut h);
    h.finalize().into()
}

fn build_of(init: &InitialConditions) -> RegionBuild {
    // Mêmes règles que `World::new_with_factory` : primaire en tête, rôles selon le registre.
    let reg = registry();
    let property = |o: &Object, key: &str| {
        o.properties
            .get(&PropertyKey::new(key))
            .map_or(0.0, |q| q.value_si)
    };
    RegionBuild {
        non_gravity: Vec::new(),
        flat_planets: Default::default(),
        zonal: None,
        systems: None,
        t0_tdb_s: init.t0_tdb_s,
        grid_epoch_tdb_s: init.grid_epoch_tdb_s,
        primary: Some(init.objects[0].0.id),
        solar_1pn: true,
        test_mass_categories: reg
            .iter()
            .filter(|c| c.dynamics_role() == DynamicsRole::TestMass)
            .map(|c| c.id())
            .collect(),
        bodies: init
            .objects
            .iter()
            .map(|(o, s)| pandora_world::world::RegionBody {
                id: o.id,
                role: reg.get(&o.category).unwrap().dynamics_role(),
                state: *s,
                gm_m3_per_s2: property(o, "gm"),
                radius_m: property(o, "radius"),
            })
            .collect(),
    }
}

#[test]
fn snapshot_then_restore_replays_bit_for_bit() {
    let (root, ds) = real();
    let t0 = tdb(2033, 10.25);
    let build = build_of(&initial(&root, &ds, t0, true));
    let mut region = solar_nbody_region(&build, 3).expect("région");
    let (t1, t2, t3) = (t0 + 100.0 * DAY_S, t0 + 300.0 * DAY_S, t0 + 500.0 * DAY_S);
    region.advance_to(t1).expect("avance");
    let h1 = region_hash(region.as_ref());
    let snapshot = region.snapshot();
    region.advance_to(t2).expect("avance");
    region.advance_to(t3).expect("avance");
    let h3 = region_hash(region.as_ref());
    let state3: Vec<_> = (0..build.bodies.len())
        .map(|i| region.state(i, t3).unwrap())
        .collect();

    // Restauration dans le même objet, puis dans une région neuve de fils différents.
    region.restore(snapshot.as_ref()).expect("restauration");
    assert_eq!(region.time_tdb_s(), t1);
    assert_eq!(
        region_hash(region.as_ref()),
        h1,
        "état restauré = état au snapshot"
    );
    region.advance_to(t2).expect("rejeu");
    region.advance_to(t3).expect("rejeu");
    assert_eq!(region_hash(region.as_ref()), h3, "rejeu après restauration");

    let mut fresh = solar_nbody_region(&build, 1).expect("région");
    fresh.restore(snapshot.as_ref()).expect("restauration");
    assert_eq!(region_hash(fresh.as_ref()), h1);
    fresh.advance_to(t3).expect("rejeu");
    assert_eq!(region_hash(fresh.as_ref()), h3);
    for (i, s) in state3.iter().enumerate() {
        assert_eq!(&fresh.state(i, t3).unwrap(), s, "objet {i}");
    }
    assert!(
        snapshot.bytes() > 18 * 400,
        "le snapshot contient les états de reprise des masses-tests"
    );
}

fn speck(id: u64) -> Object {
    support::object(id, "speck", "speck", 0, 0.0, 0.0)
}

#[test]
fn adding_changing_or_removing_a_test_mass_changes_no_other_bit() {
    let (root, ds) = real();
    let t0 = tdb(2035, 80.5);
    let build = build_of(&initial(&root, &ds, t0, true));
    let n = build.bodies.len();
    let (t1, t2) = (t0 + 45.5 * DAY_S, t0 + 400.0 * DAY_S);
    let states_at = |r: &dyn RegionPropagator, t: f64, indices: &[usize]| -> Vec<StateVector> {
        indices.iter().map(|&i| r.state(i, t).unwrap()).collect()
    };

    let mut reference = solar_nbody_region(&build, 1).unwrap();
    reference.advance_to(t1).unwrap();
    reference.advance_to(t2).unwrap();
    let all: Vec<usize> = (0..n).collect();
    let expected = states_at(reference.as_ref(), t2, &all);

    // Apparition à t1 (non alignée sur la grille) : les n objets existants ne bougent pas d'un bit.
    let mut region = solar_nbody_region(&build, 2).unwrap();
    region.advance_to(t1).unwrap();
    let newcomer = StateVector {
        position_m: [1.2e11, 3.0e10, 1.0e10],
        velocity_m_per_s: [-6.0e3, 2.8e4, 2.0e3],
    };
    region
        .apply(
            &Change::AddObject {
                object: speck(1 << 40),
                state: Some(newcomer),
            },
            None,
        )
        .expect("apparition");
    region.advance_to(t2).unwrap();
    assert_eq!(
        states_at(region.as_ref(), t2, &all),
        expected,
        "les autres objets, après l'apparition"
    );
    let added = region.state(n, t2).expect("état de la nouvelle masse-test");
    assert!(added.position_m.iter().all(|c| c.is_finite()));
    assert_ne!(added, newcomer);

    // Modification de l'état d'une masse-test existante (la 5e) : seule elle change.
    let victim = 14 + 4;
    region
        .apply(
            &Change::SetState {
                id: ObjectId(0),
                state: StateVector {
                    position_m: [2.0e11, 1.0e10, 0.0],
                    velocity_m_per_s: [0.0, 2.5e4, 0.0],
                },
            },
            Some(victim),
        )
        .expect("modification");
    // Retrait de la 3e : les suivantes se décalent d'un rang, sans changer.
    let removed = 14 + 2;
    region
        .apply(&Change::RemoveObject { id: ObjectId(0) }, Some(removed))
        .expect("retrait");
    let kept: Vec<usize> = (0..n).filter(|i| *i != removed && *i != victim).collect();
    let after: Vec<usize> = kept
        .iter()
        .map(|&i| if i > removed { i - 1 } else { i })
        .collect();
    let t3 = t2 + 100.0 * DAY_S;
    let mut reference2 = solar_nbody_region(&build, 1).unwrap();
    reference2.advance_to(t3).unwrap();
    region.advance_to(t3).unwrap();
    for (&before, &now) in kept.iter().zip(&after) {
        assert_eq!(
            region.state(now, t3).unwrap(),
            reference2.state(before, t3).unwrap(),
            "objet {before} après modification et retrait de ses voisines"
        );
    }
    // Un corps massif ne se modifie pas sans synchronisation dure (lot P5).
    assert!(
        region
            .apply(
                &Change::SetState {
                    id: ObjectId(3),
                    state: newcomer
                },
                Some(3)
            )
            .is_err()
    );
}

#[test]
fn stored_epochs_close_forward_and_backward() {
    let (root, ds) = real();
    let index = sample_index(&root, &ds);
    let mut worst_clean = (0.0_f64, String::new());
    // TOL-39 par objet : (désignation, pire rapport écart / borne, écart m, borne m, durée j, r_min au).
    let mut tol39: Vec<(String, f64, f64, f64, f64, f64)> = Vec::new();
    let mut checked = 0;
    for year in [1980, 1985, 2026, 2060, 2069] {
        let (file_a, file_b) = (
            load_year(&root, year, &index).expect("année"),
            load_year(&root, year + 1, &index).expect("année suivante"),
        );
        // Paires d'époques stockées consécutives d'au plus 366 j, hors fenêtres de rencontre.
        let mut pairs: Vec<ClosurePair> = Vec::new();
        for (k, entry) in index.entries.iter().enumerate() {
            let mut epochs: Vec<_> = file_a.objects[&entry.id]
                .iter()
                .chain(&file_b.objects[&entry.id])
                .copied()
                .collect();
            epochs.sort_by(|a, b| a.t_tdb_s.total_cmp(&b.t_tdb_s));
            epochs.dedup_by(|a, b| a.t_tdb_s == b.t_tdb_s);
            for w in epochs.windows(2) {
                let (a, b) = (w[0], w[1]);
                let (lo, hi) = (a.t_tdb_s, b.t_tdb_s);
                if hi - lo > 366.0 * DAY_S || hi - lo < 20.0 * DAY_S {
                    continue; // hors du périmètre § 3.4 (> 365 j) ou jours de fenêtre voisins
                }
                if entry.windows.iter().any(|&(w0, w1)| lo < w1 && hi > w0) {
                    continue;
                }
                match pairs.iter_mut().find(|p| p.0 == lo && p.1 == hi) {
                    Some(p) => p.2.push((k, a.state, b.state)),
                    None => pairs.push((lo, hi, vec![(k, a.state, b.state)])),
                }
            }
        }
        for (lo, hi, members) in pairs {
            let from: Vec<_> = members.iter().map(|m| m.1).collect();
            let to: Vec<_> = members.iter().map(|m| m.2).collect();
            let forward = propagate_test_masses(&root, &ds, lo, &from, hi, 1).expect("avant");
            let backward = propagate_test_masses(&root, &ds, hi, &to, lo, 1).expect("arrière");
            // `r_min` de TOL-39 : sur la sortie dense de la propagation avant (la même trajectoire, parcourue à
            // rebours par le chemin arrière).
            let tracked = members
                .iter()
                .any(|m| {
                    index.entries[m.0]
                        .non_gravitational
                        .is_some_and(|n| n.is_active())
                })
                .then(|| {
                    propagate_test_masses_tracked(&root, &ds, lo, &from, hi, 1).expect("relevé")
                });
            if let Some(t) = &tracked {
                assert_eq!(
                    t.states, forward,
                    "la propagation relevée est la même, bit à bit"
                );
            }
            for (m, ((k, ..), (f, b))) in members
                .iter()
                .zip(forward.iter().zip(&backward))
                .enumerate()
            {
                let entry = &index.entries[*k];
                let gap_f = gap(
                    f.position_m,
                    to[members.iter().position(|m| m.0 == *k).unwrap()].position_m,
                );
                let gap_b = gap(
                    b.position_m,
                    from[members.iter().position(|m| m.0 == *k).unwrap()].position_m,
                );
                if let (true, Some(n), Some(t)) =
                    (entry.nongravitational(), entry.non_gravitational, &tracked)
                {
                    // TOL-39 : 1 km + 3 x 1/2 |A| g(r_min) dt^2 (|A| en au/j^2, g(r) = ALN (r/R0)^-NM, dt en jours), `r_min`
                    // avec le retard de dégazage DT (D59, R1) : formule partagée `tol39_common`. L'échantillon n'a pas de
                    // retard ; s'il en recevait un, repli par la conique osculatrice au bord de la paire.
                    let dt_d = (hi - lo) / DAY_S;
                    let own_m = t.min_primary_distance_m[m];
                    let delayed = tol39_common::delay_d(&n).map(|delay| {
                        let (edge, state) = if delay > 0.0 {
                            (lo, members[m].1)
                        } else {
                            (hi, members[m].2)
                        };
                        tol39_common::conic_delayed_r_min_m(&root, &ds, delay, edge, state, lo, hi)
                            .expect("conique osculatrice")
                    });
                    let r_min_m = tol39_common::effective_r_min_m(own_m, delayed);
                    let bound_m = tol39_common::bound_m(&n, r_min_m, dt_d)
                        .unwrap_or_else(|e| panic!("{} : {e}", entry.designation));
                    let (g, dir) = if gap_f >= gap_b {
                        (gap_f, "avant")
                    } else {
                        (gap_b, "arrière")
                    };
                    assert!(
                        g <= bound_m,
                        "TOL-39 : {} {dir} sur {dt_d:.0} j (r_min {:.3} au) : {g} m > {bound_m} m",
                        entry.designation,
                        r_min_m / AU_M
                    );
                    match tol39.iter_mut().find(|e| e.0 == entry.designation) {
                        Some(e) if g / bound_m <= e.1 => {}
                        Some(e) => {
                            *e = (
                                entry.designation.clone(),
                                g / bound_m,
                                g,
                                bound_m,
                                dt_d,
                                r_min_m / AU_M,
                            )
                        }
                        None => tol39.push((
                            entry.designation.clone(),
                            g / bound_m,
                            g,
                            bound_m,
                            dt_d,
                            r_min_m / AU_M,
                        )),
                    }
                } else if !entry.nongravitational() {
                    for (g, dir) in [(gap_f, "avant"), (gap_b, "arrière")] {
                        if g > worst_clean.0 {
                            worst_clean = (
                                g,
                                format!("{} {dir}, {:.0} j", entry.designation, (hi - lo) / DAY_S),
                            );
                        }
                    }
                    assert!(
                        gap_f <= TOL_40_M,
                        "TOL-40 : {} avant {gap_f} m",
                        entry.designation
                    );
                    assert!(
                        gap_b <= TOL_40_M,
                        "TOL-40 : {} arrière {gap_b} m",
                        entry.designation
                    );
                }
                checked += 1;
            }
        }
    }
    assert!(checked >= 20, "{checked} fermetures vérifiées");
    eprintln!(
        "fermeture (§ 3.4) : {checked} propagations ; sans force non gravitationnelle : pire {:.1} m ({}), seuil TOL-40 {TOL_40_M} m",
        worst_clean.0, worst_clean.1,
    );
    // Les trois objets de l'échantillon qui ont des paramètres non gravitationnels doivent être exercés. `r_min` est
    // échantillonné toutes les 6 h sur la sortie dense : exact à q >~ 0,1 au (à 40 km/s, 6 h = 0,0016 au) ; plus près
    // du Soleil le minimum serait surestimé et la borne, décroissante en r, sous-estimée.
    for required in ["99942", "1P", "2P"] {
        assert!(
            tol39.iter().any(|e| e.0 == required),
            "TOL-39 : {required} n'est pas exercé ({tol39:?})"
        );
    }
    for (designation, ratio, g, bound, dt_d, r_min_au) in &tol39 {
        eprintln!(
            "TOL-39 : {designation:>6} pire paire ({dt_d:.0} j, r_min {r_min_au:.3} au) : {:.3} km, borne {:.3} km, rapport {ratio:.3}",
            g / 1000.0,
            bound / 1000.0
        );
    }
}

/// Deux époques stockées consécutives et, par masse-test (indice dans l'index), ses deux états stockés.
type ClosurePair = (f64, f64, Vec<(usize, StateVector, StateVector)>);

fn gap(a: [f64; 3], b: [f64; 3]) -> f64 {
    let (dx, dy, dz) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
    (dx * dx + dy * dy + dz * dz).sqrt()
}

#[test]
fn hard_synchronisation_matches_the_global_integrator() {
    let (root, ds) = real();
    let t0 = tdb(2050, 100.0);
    let init = initial(&root, &ds, t0, true);
    let build = build_of(&init);
    let n_massive = 14;
    let n_tm = build.bodies.len() - n_massive;
    let t_sync = t0 + 3.3 * JULIAN_YEAR_S; // non aligné sur la grille de 32 j
    let t_end = t0 + 20.0 * JULIAN_YEAR_S;

    // Référence A : IAS15 global (ε = 10⁻⁹) depuis les états de la région à T0, avec la même synchronisation dure.
    let forces = ForceModel {
        kernel: ForceKernel::Pairwise,
        solar_1pn: true,
    };
    let mut region = NBodyRegion::new(
        &build,
        Ias15::new(Ias15Config::default()).unwrap(),
        forces,
        default_step_params(build.grid_epoch_tdb_s, DEFAULT_EPS),
        1,
    )
    .expect("région");
    let state0: Vec<_> = (0..build.bodies.len())
        .map(|i| region.state(i, t0).unwrap())
        .collect();
    let bodies = |s: &[StateVector]| -> pandora_sim::State {
        pandora_sim::State {
            t_tdb_s: t0,
            bodies: build
                .bodies
                .iter()
                .zip(s)
                .map(|(b, s)| pandora_sim::BodyState {
                    position_m: s.position_m,
                    velocity_m_per_s: s.velocity_m_per_s,
                    gm_m3_per_s2: b.gm_m3_per_s2,
                    radius_m: b.radius_m,
                })
                .collect(),
        }
    };
    // Les masses-tests sont en queue de l'état global (corps sans masse) ; la région les intercale dans l'ordre de
    // `bodies` : ici massifs puis masses-tests, comme dans `initial`.
    assert!(
        build.bodies[..n_massive]
            .iter()
            .all(|b| b.role == DynamicsRole::Massive)
    );
    let mut a = Ias15::new(Ias15Config::default()).unwrap();
    a.reset(&bodies(&state0), forces).unwrap();

    let n_all = build.bodies.len();
    let (mut px, mut pv) = (vec![0.0; 3 * n_all], vec![0.0; 3 * n_all]);
    let mut min_distance = vec![f64::INFINITY; n_tm];
    let mut screen = |poly: &pandora_sim::StepPolynomial, min_distance: &mut Vec<f64>| {
        for s in 1..=8 {
            let t = poly.t0_tdb_s + (poly.t1_tdb_s - poly.t0_tdb_s) * f64::from(s) / 8.0;
            poly.evaluate_into(t, &mut px, &mut pv).unwrap();
            for p in 0..n_tm {
                let q = [
                    px[3 * (n_massive + p)],
                    px[3 * (n_massive + p) + 1],
                    px[3 * (n_massive + p) + 2],
                ];
                for j in 1..n_massive {
                    min_distance[p] =
                        min_distance[p].min(gap(q, [px[3 * j], px[3 * j + 1], px[3 * j + 2]]));
                }
            }
        }
    };
    while a.time_tdb_s() < t_sync - 10.0 * DAY_S {
        a.step().unwrap();
        screen(a.step_polynomial(), &mut min_distance);
    }
    // Synchronisation dure : coupe exacte puis prédicteur réinitialisé (A : son seul prédicteur).
    a.step_to(t_sync).unwrap();
    let s = a.state();
    a.reset(&s, forces).unwrap();
    while a.time_tdb_s() < t_end {
        a.step().unwrap();
        screen(a.step_polynomial(), &mut min_distance);
    }
    let (mut ref_x, mut ref_v) = (vec![[0.0; 3]; n_all], vec![[0.0; 3]; n_all]);
    a.dense_output_into(t_end, &mut ref_x, &mut ref_v).unwrap();

    // B : région, avec la même coupe à t_sync (le massif a déjà dépassé t_sync - 10 j de moins d'un bloc).
    region.advance_to(t_sync - 10.0 * DAY_S).unwrap();
    let massive_time_before = region.time_tdb_s();
    region.hard_sync(t_sync, true).unwrap();
    assert_eq!(region.time_tdb_s(), t_sync);
    assert!(massive_time_before < t_sync);
    region.advance_to(t_end).unwrap();

    let kept: Vec<usize> = (0..n_tm)
        .filter(|p| min_distance[*p] >= 0.03 * AU_M)
        .collect();
    assert!(
        kept.len() >= 8,
        "{} masses-tests sans rencontre sur {n_tm}",
        kept.len()
    );
    let mut worst = 0.0_f64;
    for &p in &kept {
        let b = region.state(n_massive + p, t_end).unwrap();
        worst = worst.max(gap(b.position_m, ref_x[n_massive + p]));
    }
    let worst_massive = (0..n_massive)
        .map(|i| gap(region.state(i, t_end).unwrap().position_m, ref_x[i]))
        .fold(0.0, f64::max);
    eprintln!(
        "TOL-35 avec synchronisation dure à T0 + 3,3 ans (prédicteurs réinitialisés dans A et B) : {} masses-tests sans rencontre sur {n_tm}, \
         écart max B-A à + 20 ans {worst:.3e} m ; corps massifs B-A {worst_massive:.3e} m",
        kept.len()
    );
    assert!(worst <= TOL_35_M, "TOL-35 : {worst} m > {TOL_35_M} m");
    assert!(
        worst_massive <= TOL_35_M,
        "corps massifs B-A : {worst_massive} m"
    );
}

// ----------------------------------------------------------------------------------------------------------
// Corrections de revue P3 : événements et snapshots, synchronisation dure après événement, mémoire bornée.

fn concrete_region(build: &RegionBuild, shards: usize) -> NBodyRegion<Ias15> {
    NBodyRegion::new(
        build,
        Ias15::new(Ias15Config::default()).unwrap(),
        ForceModel {
            kernel: ForceKernel::Pairwise,
            solar_1pn: true,
        },
        default_step_params(build.grid_epoch_tdb_s, DEFAULT_EPS),
        shards,
    )
    .expect("région")
}

#[derive(Debug, Clone, Copy)]
enum Kind {
    Add,
    Set,
    Remove,
}

const KINDS: [Kind; 3] = [Kind::Add, Kind::Set, Kind::Remove];
/// Indice local de la première masse-test (14 corps massifs).
const FIRST_TEST_MASS: usize = 14;

fn newcomer() -> StateVector {
    StateVector {
        position_m: [1.2e11, 3.0e10, 1.0e10],
        velocity_m_per_s: [-6.0e3, 2.8e4, 2.0e3],
    }
}

/// Le changement et l'indice local de chaque sorte d'événement sur une masse-test.
fn event(kind: Kind) -> (Change, Option<usize>) {
    match kind {
        Kind::Add => (
            Change::AddObject {
                object: speck(1 << 40),
                state: Some(newcomer()),
            },
            None,
        ),
        Kind::Set => (
            Change::SetState {
                id: ObjectId(0),
                state: StateVector {
                    position_m: [2.0e11, 1.0e10, 0.0],
                    velocity_m_per_s: [0.0, 2.5e4, 0.0],
                },
            },
            Some(FIRST_TEST_MASS + 4),
        ),
        Kind::Remove => (
            Change::RemoveObject { id: ObjectId(0) },
            Some(FIRST_TEST_MASS + 2),
        ),
    }
}

fn local_count(kind: Kind, before: usize) -> usize {
    match kind {
        Kind::Add => before + 1,
        Kind::Set => before,
        Kind::Remove => before - 1,
    }
}

fn all_states(r: &dyn RegionPropagator, locals: usize, t: f64) -> Vec<StateVector> {
    (0..locals).map(|i| r.state(i, t).unwrap()).collect()
}

#[test]
fn snapshot_after_an_event_restores_the_region_and_replays_bit_for_bit() {
    let (root, ds) = real();
    let t0 = tdb(2035, 80.5);
    let build = build_of(&initial(&root, &ds, t0, true));
    let n = build.bodies.len();
    // t1 est au milieu d'un bloc de 32 j (non aligné sur la grille).
    let (t1, t2) = (t0 + 45.5 * DAY_S, t0 + 160.0 * DAY_S);
    for kind in KINDS {
        let locals = local_count(kind, n);
        let mut region = solar_nbody_region(&build, 2).unwrap();
        region.advance_to(t1).unwrap();
        let (change, local) = event(kind);
        region.apply(&change, local).expect("événement");
        let h1 = region_hash(region.as_ref());
        let states1 = all_states(region.as_ref(), locals, t1);
        let snapshot = region.snapshot();
        region.advance_to(t2).unwrap();
        let h2 = region_hash(region.as_ref());
        let states2 = all_states(region.as_ref(), locals, t2);

        region.restore(snapshot.as_ref()).expect("restauration");
        assert_eq!(region.time_tdb_s(), t1, "{kind:?} : la région revient à t1");
        assert_eq!(region_hash(region.as_ref()), h1, "{kind:?} : état à t1");
        assert_eq!(
            all_states(region.as_ref(), locals, t1),
            states1,
            "{kind:?} : états publiés à t1"
        );
        region.advance_to(t2).unwrap();
        assert_eq!(region_hash(region.as_ref()), h2, "{kind:?} : rejeu");
        assert_eq!(all_states(region.as_ref(), locals, t2), states2);

        // Région neuve (sans l'événement) : le snapshot porte les événements du bloc.
        let mut fresh = solar_nbody_region(&build, 1).unwrap();
        fresh.restore(snapshot.as_ref()).expect("restauration");
        assert_eq!(region_hash(fresh.as_ref()), h1, "{kind:?} : région neuve");
        fresh.advance_to(t2).unwrap();
        assert_eq!(region_hash(fresh.as_ref()), h2, "{kind:?} : rejeu neuf");
    }
}

#[test]
fn hard_synchronisation_right_after_an_event_matches_a_plain_advance() {
    let (root, ds) = real();
    let t0 = tdb(2035, 80.5);
    let build = build_of(&initial(&root, &ds, t0, true));
    let n = build.bodies.len();
    let t1 = t0 + 45.5 * DAY_S;
    let t_sync = t1 + DAY_S;
    for kind in KINDS {
        let locals = local_count(kind, n);
        let (change, local) = event(kind);
        let mut plain = solar_nbody_region(&build, 1).unwrap();
        plain.advance_to(t1).unwrap();
        plain.apply(&change, local).unwrap();
        plain.advance_to(t_sync).unwrap();

        let mut region = concrete_region(&build, 2);
        region.advance_to(t1).unwrap();
        region.apply(&change, local).unwrap();
        region
            .hard_sync(t_sync, false)
            .unwrap_or_else(|e| panic!("{kind:?} : synchronisation dure après l'événement : {e}"));
        assert_eq!(region.time_tdb_s(), t_sync);
        let worst = (0..locals)
            .map(|i| {
                gap(
                    region.state(i, t_sync).unwrap().position_m,
                    plain.state(i, t_sync).unwrap().position_m,
                )
            })
            .fold(0.0, f64::max);
        assert!(worst <= TOL_35_M, "{kind:?} : écart {worst} m");
        // La région continue après la coupe.
        region.advance_to(t_sync + 40.0 * DAY_S).unwrap();
    }
}

#[test]
fn restoring_after_a_remove_then_an_add_of_the_same_count_restores_the_index_mapping() {
    let (root, ds) = real();
    let t0 = tdb(2035, 80.5);
    let build = build_of(&initial(&root, &ds, t0, true));
    let n = build.bodies.len();
    let (t1, t2) = (t0 + 45.5 * DAY_S, t0 + 130.0 * DAY_S);

    let mut reference = solar_nbody_region(&build, 1).unwrap();
    reference.advance_to(t1).unwrap();
    let states1 = all_states(reference.as_ref(), n, t1);
    reference.advance_to(t2).unwrap();
    let h2 = region_hash(reference.as_ref());

    let mut region = solar_nbody_region(&build, 2).unwrap();
    region.advance_to(t1).unwrap();
    let h1 = region_hash(region.as_ref());
    let snapshot = region.snapshot();
    let (remove, local) = event(Kind::Remove);
    region.apply(&remove, local).unwrap();
    let (add, _) = event(Kind::Add);
    region.apply(&add, None).unwrap();
    region.advance_to(t2).unwrap();
    assert_ne!(
        region_hash(region.as_ref()),
        h2,
        "les événements ont un effet"
    );

    region.restore(snapshot.as_ref()).expect("restauration");
    assert_eq!(region_hash(region.as_ref()), h1);
    assert_eq!(
        all_states(region.as_ref(), n, t1),
        states1,
        "même ordre des objets"
    );
    region.advance_to(t2).unwrap();
    assert_eq!(
        region_hash(region.as_ref()),
        h2,
        "comme si rien ne s'était passé"
    );
}

#[test]
fn events_the_region_cannot_honour_yet_are_refused() {
    let (root, ds) = real();
    let t0 = tdb(2035, 80.5);
    let build = build_of(&initial(&root, &ds, t0, true));
    let mut region = solar_nbody_region(&build, 1).unwrap();
    region.advance_to(t0 + 10.0 * DAY_S).unwrap();
    let before = region_hash(region.as_ref());
    let property = Change::SetProperty {
        id: ObjectId(0),
        key: PropertyKey::new("gm"),
        quantity: support::quantity(1.0, pandora_model::Unit::M3PerS2, support::SRC_EPHEMERIS),
    };
    // Lot P5a : la propriété d'une masse-test ne regarde que le magasin (EF-03 : aucune gravité, ADR-0022) ; le
    // propagateur l'accepte sans rien changer. Celle d'un corps massif reste refusée jusqu'au lot P5b.
    region
        .apply(&property, Some(FIRST_TEST_MASS))
        .expect("propriété d'une masse-test : magasin seul");
    assert_eq!(region_hash(region.as_ref()), before, "propagateur inchangé");
    assert!(
        region.apply(&property, Some(3)).is_err(),
        "propriété d'un corps massif : refusée jusqu'au lot P5b"
    );
    // Un objet d'une catégorie sans rôle de masse-test n'entre pas comme masse-test.
    let planet = Change::AddObject {
        object: support::object(1 << 41, "planet", "planet", 0, 0.0, 0.0),
        state: Some(newcomer()),
    };
    assert!(region.apply(&planet, None).is_err());
    assert_eq!(region_hash(region.as_ref()), before, "refus sans effet");
}

#[test]
fn production_memory_does_not_grow_with_the_length_of_an_advance() {
    let (root, ds) = real();
    let t0 = tdb(2033, 10.25);
    let build = build_of(&initial(&root, &ds, t0, true));
    let peak_after = |years: f64| -> (usize, [u8; 32]) {
        let mut region = concrete_region(&build, 1);
        region.advance_to(t0 + years * JULIAN_YEAR_S).unwrap();
        (region.propagator().peak_ring_len(), region_hash(&region))
    };
    let (short, _) = peak_after(0.5);
    let (long, _) = peak_after(6.0);
    eprintln!("anneau : pic de {short} pas après 0,5 an, {long} pas après 6 ans");
    assert!(
        long * 10 <= short * 13,
        "le pic de l'anneau croît avec l'avance : {short} -> {long}"
    );
}

#[test]
fn derived_start_states_do_not_depend_on_the_thread_count() {
    let (root, ds) = real();
    let t0 = tdb(2033, 10.25);
    let init = initial(&root, &ds, t0, false);
    let index = sample_index(&root, &ds);
    let one = derive_test_mass_states(&root, &ds, &index, &init, 1).unwrap();
    let four = derive_test_mass_states(&root, &ds, &index, &init, 4).unwrap();
    assert_eq!(one, four);
}
