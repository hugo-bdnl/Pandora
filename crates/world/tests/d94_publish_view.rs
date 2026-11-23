//! D94, ADR-0028 étape 3 : `PublishView`, la vue de publication immuable lue sans le verrou du monde.
//!
//! | Test | Invariant |
//! |---|---|
//! | `the_view_reads_exactly_what_the_world_reads` | I1 : images (instants intérieurs, au bord, hors fenêtre) et panneaux égaux à ceux du monde |
//! | `a_created_object_and_a_removed_object_follow_the_plan` | I1/I2 : plan de lecture suivi sur `AddObject` et `RemoveObject`, vue ancienne intacte |
//! | `a_view_is_isolated_from_advance_events_rewind_and_jump` | I2 : tranche, événement sur masse-test, retour arrière et saut ne changent aucune lecture d'une vue prise avant |
//! | `a_view_is_readable_from_another_thread_while_the_world_advances` | I2 : lecture concurrente d'une tranche en cours |
//! | `a_view_copies_the_instants_of_the_world` | point (a) de l'étape 2 : instant du monde et premier instant lisible copiés à la prise |
//! | `analytic_and_frozen_regions_are_read_through_their_views` | I1 : régions analytique et figée |
//! | `a_world_with_a_region_without_a_view_has_no_publication_view` | doublures de test : `None` |
//! | `a_view_reports_its_memory` | I5 |
//! | `views_are_send_and_sync` | I4 |
//! | `a_steady_state_frame_reuses_its_buffer_and_keeps_the_bits` | D94 : tampon des points non réalloué ni redimensionné au régime établi, bits égaux au monde |

mod p5a_common;
mod support;

use std::sync::Arc;

use p5a_common::{Fixture, default_policy, kind, new_world, state_json, t, tm_ids};
use pandora_coords::glam::DVec3;
use pandora_model::galactic::solar_system_origin;
use pandora_model::{Fidelity, ObjectId, ObjectStore, Region, RegionId, StateVector};
use pandora_sim::constants::{AU_M, DAY_S, GM_SUN_M3_PER_S2};
use pandora_world::region::{AnalyticRegion, FrozenRegion, RegionPropagator};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::world::{RegionSlot, World, WorldConfig};
use pandora_world::{FrameState, PublishView};
use serde_json::json;
use support::{DriftNBody, empty_frame, object, registry, state};

/// Image et omissions lues par `read` à `t`, comparables.
type Read = (Result<(), String>, Vec<String>, FrameState);

fn frame_of(
    read: impl Fn(
        f64,
        &mut FrameState,
    ) -> Result<Vec<(ObjectId, pandora_world::WorldError)>, pandora_world::WorldError>,
    t_tdb_s: f64,
) -> Read {
    let mut frame = empty_frame();
    match read(t_tdb_s, &mut frame) {
        Ok(omitted) => (
            Ok(()),
            omitted
                .iter()
                .map(|(id, e)| format!("{} {e}", id.0))
                .collect(),
            frame,
        ),
        Err(e) => (Err(e.to_string()), Vec::new(), frame),
    }
}

fn world_frame(w: &World, t_tdb_s: f64) -> Read {
    frame_of(|t, f| w.publish_reporting(t, f), t_tdb_s)
}

fn view_frame(v: &PublishView, t_tdb_s: f64) -> Read {
    frame_of(|t, f| v.publish_reporting(t, f), t_tdb_s)
}

/// Panneaux de tous les objets du magasin à `t_tdb_s`.
fn panels(
    objects: &ObjectStore,
    read: impl Fn(ObjectId, f64) -> Option<pandora_model::SelectedState>,
    t_tdb_s: f64,
) -> Vec<Option<pandora_model::SelectedState>> {
    objects.iter().map(|o| read(o.id, t_tdb_s)).collect()
}

fn assert_view_is_world(w: &World, v: &PublishView, instants: &[f64], what: &str) {
    for &t_tdb_s in instants {
        assert_eq!(
            world_frame(w, t_tdb_s),
            view_frame(v, t_tdb_s),
            "{what} : image à {t_tdb_s}"
        );
        assert_eq!(
            panels(w.objects(), |id, t| w.state_at(id, t), t_tdb_s),
            panels(v.objects(), |id, t| v.state_at(id, t), t_tdb_s),
            "{what} : panneaux à {t_tdb_s}"
        );
    }
    assert_eq!(
        w.objects().iter().map(|o| o.id).collect::<Vec<_>>(),
        v.objects().iter().map(|o| o.id).collect::<Vec<_>>(),
        "{what} : magasin"
    );
}

#[test]
fn the_view_reads_exactly_what_the_world_reads() {
    let fx = Fixture::load();
    let mut w = new_world(&fx, 2, default_policy());
    w.advance_to(t(40.0)).unwrap();
    let v = w.publication_view().expect("vue");
    // Intérieur, premier instant, instant du monde, avance de la physique (hors de la fenêtre validée) et avant T0
    // (illisible) : les lectures qui échouent échouent de la même façon.
    let instants = [
        t(0.0),
        t(5.0),
        t(25.0),
        t(39.5),
        t(40.0),
        t(41.0),
        t(200.0),
        t(-10.0),
    ];
    assert_view_is_world(&w, &v, &instants, "monde avancé");
    assert_eq!(v.time_tdb_s(), w.time_tdb_s());
    assert_eq!(v.snapshot_stats(), w.snapshot_stats());
    assert_eq!(v.regions(), w.regions());
    let id = tm_ids(&w)[0];
    assert_eq!(v.state_of(id), w.state_of(id));
}

fn spawn_payload() -> serde_json::Value {
    json!({ "state": state_json(0.0) })
}

#[test]
fn a_created_object_and_a_removed_object_follow_the_plan() {
    let fx = Fixture::load();
    let mut w = new_world(&fx, 2, default_policy());
    let tm = tm_ids(&w);
    w.advance_to(t(8.0)).unwrap();
    let before = w.publication_view().expect("vue");
    w.submit(kind("fake-add"), t(10.0), spawn_payload())
        .unwrap();
    w.advance_to(t(20.0)).unwrap();
    let with_created = w.publication_view().expect("vue");
    assert_view_is_world(&w, &with_created, &[t(5.0), t(15.0), t(20.0)], "objet créé");
    let (_, _, frame) = view_frame(&with_created, t(15.0));
    assert_eq!(frame.test_mass_positions.len(), 19);
    let (_, _, frame) = view_frame(&with_created, t(5.0));
    assert_eq!(
        frame.test_mass_positions.len(),
        18,
        "pas encore créé à +5 j"
    );
    // Retrait : la vue suivante ne montre plus l'objet ; la précédente le montre encore.
    w.submit(kind("remove-body"), t(25.0), json!({ "object": tm[1].0 }))
        .unwrap();
    w.advance_to(t(30.0)).unwrap();
    let removed = w.publication_view().expect("vue");
    assert_view_is_world(&w, &removed, &[t(15.0), t(30.0)], "objet retiré");
    assert_eq!(removed.objects().len() + 1, with_created.objects().len());
    assert!(removed.state_at(tm[1], t(30.0)).is_none());
    assert!(with_created.state_at(tm[1], t(20.0)).is_some());
    // La vue d'avant la création ne l'a jamais connue.
    let (_, _, frame) = view_frame(&before, t(5.0));
    assert_eq!(frame.test_mass_positions.len(), 18);
}

#[test]
fn a_view_is_isolated_from_advance_events_rewind_and_jump() {
    let fx = Fixture::load();
    let mut w = new_world(&fx, 2, default_policy());
    let tm = tm_ids(&w);
    w.advance_to(t(40.0)).unwrap();
    let v = w.publication_view().expect("vue");
    let instants = [t(0.0), t(10.0), t(30.0), t(40.0)];
    let recorded: Vec<(Read, _)> = instants
        .iter()
        .map(|&i| {
            (
                view_frame(&v, i),
                panels(v.objects(), |id, t| v.state_at(id, t), i),
            )
        })
        .collect();
    let same = |what: &str| {
        for (&i, (frame, panel)) in instants.iter().zip(&recorded) {
            assert_eq!(&view_frame(&v, i), frame, "{what} : image à {i}");
            assert_eq!(
                &panels(v.objects(), |id, t| v.state_at(id, t), i),
                panel,
                "{what} : panneaux à {i}"
            );
        }
    };
    // 1. Tranches de physique (le bloc validé suivant, des blocs élagués).
    w.advance_to(t(140.0)).unwrap();
    same("après 100 j de physique");
    // 2. Événements sur masses-tests : changement d'état, retrait, ajout (copie sur écriture des enregistrements).
    w.submit(
        kind("modify-body"),
        t(150.0),
        json!({ "object": tm[0].0, "state": state_json(1.0) }),
    )
    .unwrap();
    w.submit(kind("remove-body"), t(155.0), json!({ "object": tm[1].0 }))
        .unwrap();
    w.submit(kind("fake-add"), t(160.0), spawn_payload())
        .unwrap();
    w.advance_to(t(200.0)).unwrap();
    same("après événements sur masses-tests");
    // Le monde, lui, a changé.
    let now = w.publication_view().expect("vue");
    assert_ne!(view_frame(&now, t(190.0)).2, view_frame(&v, t(40.0)).2);
    // 3. Retour arrière sous l'instant de la vue.
    w.rewind_to(t(20.0)).unwrap();
    same("après retour arrière");
    // 4. Saut de date (confirmé : les événements sont abandonnés).
    w.jump_to_confirmed(&fx.root, &fx.ds, t(400.0)).unwrap();
    same("après saut");
}

#[test]
fn a_view_is_readable_from_another_thread_while_the_world_advances() {
    let fx = Fixture::load();
    let mut w = new_world(&fx, 2, default_policy());
    w.advance_to(t(40.0)).unwrap();
    let v = w.publication_view().expect("vue");
    let expected = view_frame(&v, t(30.0));
    let reader = {
        let (v, expected) = (Arc::clone(&v), expected.clone());
        std::thread::spawn(move || {
            let mut checked = 0_u32;
            for _ in 0..200 {
                assert_eq!(view_frame(&v, t(30.0)), expected);
                checked += 1;
            }
            checked
        })
    };
    // Pendant ce temps, le fil principal fait avancer le monde (tranches de 32 j) et change des masses-tests.
    let tm = tm_ids(&w);
    w.submit(
        kind("modify-body"),
        t(60.0),
        json!({ "object": tm[2].0, "state": state_json(2.0) }),
    )
    .unwrap();
    for days in [72.0, 104.0, 136.0, 168.0] {
        w.advance_to(t(days)).unwrap();
    }
    assert_eq!(reader.join().expect("lecteur"), 200);
    assert_eq!(view_frame(&v, t(30.0)), expected);
}

#[test]
fn a_view_copies_the_instants_of_the_world() {
    let fx = Fixture::load();
    let mut w = new_world(&fx, 2, default_policy());
    w.advance_to(t(40.0)).unwrap();
    let v = w.publication_view().expect("vue");
    let (time, earliest) = (w.time_tdb_s(), w.earliest_readable_tdb_s());
    assert!(earliest.is_some_and(|e| e <= t(0.0)), "{earliest:?}");
    assert_eq!(v.time_tdb_s().to_bits(), time.to_bits());
    assert_eq!(v.earliest_readable_tdb_s(), earliest);
    w.advance_to(t(100.0)).unwrap();
    assert_ne!(w.time_tdb_s(), time);
    assert_eq!(v.time_tdb_s().to_bits(), time.to_bits());
    assert_eq!(v.earliest_readable_tdb_s(), earliest);
    // Le premier instant lisible avance avec l'élagage, et la nouvelle vue le copie.
    let later = w.publication_view().expect("vue");
    assert_eq!(later.earliest_readable_tdb_s(), w.earliest_readable_tdb_s());
    assert!(later.earliest_readable_tdb_s() > v.earliest_readable_tdb_s());
}

// --------------------------------------------------------------------------------------- régions multiples

const PARSEC_M: f64 = 3.085_677_581e16;
const GM_STAR: f64 = 1.2e20;

fn cfg() -> WorldConfig {
    WorldConfig {
        snapshot_policy: SnapshotPolicy::default(),
        threads: 1,
    }
}

fn solar_states() -> Vec<StateVector> {
    let v = |r: f64| (GM_SUN_M3_PER_S2 / r).sqrt();
    vec![
        state([0.0; 3], [0.0; 3]),
        state([AU_M, 0.0, 0.0], [0.0, v(AU_M) * 1.01, 0.0]),
        state([0.0, 1.52 * AU_M, 0.0], [-v(1.52 * AU_M), 0.0, 0.0]),
    ]
}

fn fictitious_states() -> Vec<StateVector> {
    let r = 1.2e11;
    vec![
        state([0.0; 3], [0.0; 3]),
        state([r, 0.0, 0.0], [0.0, (GM_STAR / r).sqrt(), 0.0]),
    ]
}

fn slot(
    region: u32,
    level: Fidelity,
    origin_offset_m: f64,
    primary: u64,
    locals: Vec<u64>,
    propagator: Box<dyn RegionPropagator>,
) -> RegionSlot {
    RegionSlot {
        region: Region {
            id: RegionId(region),
            name: format!("region-{region}"),
            origin: solar_system_origin()
                .try_add(DVec3::new(origin_offset_m, 0.0, 0.0))
                .unwrap(),
            fidelity: level,
            primary: Some(ObjectId(primary)),
        },
        propagator,
        locals: locals.into_iter().map(ObjectId).collect(),
    }
}

fn two_region_world(solar: Box<dyn RegionPropagator>, fictive: Box<dyn RegionPropagator>) -> World {
    let reg = registry();
    let objects = [
        object(0, "star", "Sun", 0, GM_SUN_M3_PER_S2, 6.957e8),
        object(1, "planet", "Earth", 0, 3.986_004_418e14, 6.371e6),
        object(2, "planet", "Mars", 0, 4.282_837e13, 3.3895e6),
        object(100, "star", "Fictive A", 1, GM_STAR, 7.0e8),
        object(101, "planet", "Fictive A b", 1, 3.0e14, 6.0e6),
    ];
    let store = objects
        .into_iter()
        .fold(ObjectStore::empty(), |s, o| s.with_object(o, &reg).unwrap());
    let fictive_level = fictive.fidelity();
    let solar_level = solar.fidelity();
    World::from_parts(
        reg,
        store,
        vec![
            slot(0, solar_level, 0.0, 0, vec![0, 1, 2], solar),
            slot(1, fictive_level, PARSEC_M, 100, vec![100, 101], fictive),
        ],
        0.0,
        cfg(),
    )
    .unwrap()
}

#[test]
fn analytic_and_frozen_regions_are_read_through_their_views() {
    let solar = AnalyticRegion::new(0.0, 0, GM_SUN_M3_PER_S2, solar_states()).unwrap();
    let fictive = FrozenRegion::new(0.0, fictitious_states()).unwrap();
    let mut w = two_region_world(Box::new(solar), Box::new(fictive));
    w.advance_to(40.0 * DAY_S).unwrap();
    let v = w.publication_view().expect("vue");
    assert_view_is_world(
        &w,
        &v,
        &[0.0, 10.0 * DAY_S, 40.0 * DAY_S, 50.0 * DAY_S],
        "régions analytique et figée",
    );
    // Isolation : le monde avance, la vue garde ses valeurs.
    let before = view_frame(&v, 20.0 * DAY_S);
    w.advance_to(90.0 * DAY_S).unwrap();
    assert_eq!(view_frame(&v, 20.0 * DAY_S), before);
}

#[test]
fn a_world_with_a_region_without_a_view_has_no_publication_view() {
    let solar = DriftNBody::new(0.0, solar_states());
    let fictive = FrozenRegion::new(0.0, fictitious_states()).unwrap();
    let w = two_region_world(Box::new(solar), Box::new(fictive));
    assert!(w.publication_view().is_none());
    // Le chemin sous verrou reste celui d'avant.
    let mut frame = empty_frame();
    w.publish(0.0, &mut frame).expect("publication");
    assert_eq!(frame.objects.len(), 5);
}

#[test]
fn a_view_reports_its_memory() {
    let fx = Fixture::load();
    let mut w = new_world(&fx, 2, default_policy());
    w.advance_to(t(40.0)).unwrap();
    let v = w.publication_view().expect("vue");
    println!(
        "D94_BYTES copiés={} partagés_avec_le_propagateur={}",
        v.bytes(),
        v.shared_bytes()
    );
    assert!(v.bytes() > 0);
    assert!(v.shared_bytes() > 0);
}

#[test]
fn views_are_send_and_sync() {
    fn is<T: Send + Sync + 'static>() {}
    is::<PublishView>();
    is::<Arc<PublishView>>();
}

#[test]
fn a_steady_state_frame_reuses_its_buffer_and_keeps_the_bits() {
    let fx = Fixture::load();
    let mut w = new_world(&fx, 2, default_policy());
    w.advance_to(t(40.0)).unwrap();
    let v = w.publication_view().expect("vue");
    let mut frame = empty_frame();
    v.publish(t(10.0), &mut frame).unwrap();
    let (ptr, cap, len) = (
        frame.test_mass_positions.as_ptr(),
        frame.test_mass_positions.capacity(),
        frame.test_mass_positions.len(),
    );
    assert!(len > 0);
    for instant in [t(11.0), t(25.0), t(10.0)] {
        v.publish(instant, &mut frame).unwrap();
        assert_eq!(frame.test_mass_positions.as_ptr(), ptr, "tampon réutilisé");
        assert_eq!(frame.test_mass_positions.capacity(), cap);
        assert_eq!(frame.test_mass_positions.len(), len);
        let mut expected = empty_frame();
        w.publish(instant, &mut expected).unwrap();
        assert_eq!(frame, expected, "bits du monde");
    }
}
