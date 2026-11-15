//! Lot P5a, corrections de revue (suite de `p5a_boundaries.rs`) : régions figées, classification, hôte, bornes des compteurs.

mod p5a_boundaries_common;
mod p5a_common;
mod support;

use p5a_boundaries_common::*;

/// Monde à une région figée (id 1) : un massif `100` (primaire), une masse-test `101`, un objet statique `102`.
fn frozen_world() -> World {
    frozen_world_with(&[], &Arc::default())
}

/// Propagateur figé dont les `bad` locaux deviennent illisibles quand `broken` est levé (panne d'un seul objet).
struct Flaky {
    inner: FrozenRegion,
    bad: Vec<usize>,
    broken: Arc<std::sync::atomic::AtomicBool>,
}

impl pandora_world::RegionPropagator for Flaky {
    fn fidelity(&self) -> Fidelity {
        self.inner.fidelity()
    }
    fn model(&self) -> pandora_model::ModelId {
        self.inner.model()
    }
    fn time_tdb_s(&self) -> f64 {
        self.inner.time_tdb_s()
    }
    fn advance_to(&mut self, t: f64) -> Result<Vec<pandora_sim::Contact>, WorldError> {
        self.inner.advance_to(t)
    }
    fn state(&self, local: usize, t: f64) -> Result<StateVector, WorldError> {
        if self.broken.load(std::sync::atomic::Ordering::SeqCst) && self.bad.contains(&local) {
            return Err(WorldError::Sim(pandora_sim::SimError::Invalid(format!(
                "panne simulée du local {local}"
            ))));
        }
        self.inner.state(local, t)
    }
    fn apply(&mut self, c: &Change, local: Option<usize>) -> Result<(), WorldError> {
        self.inner.apply(c, local)
    }
    fn snapshot(&self) -> Box<dyn pandora_world::PropagatorSnapshot> {
        self.inner.snapshot()
    }
    fn restore(&mut self, s: &dyn pandora_world::PropagatorSnapshot) -> Result<(), WorldError> {
        self.inner.restore(s)
    }
    fn can_restore(&self, s: &dyn pandora_world::PropagatorSnapshot) -> Result<(), WorldError> {
        self.inner.can_restore(s)
    }
    fn hash_into(&self, h: &mut sha2::Sha256) {
        self.inner.hash_into(h);
    }
}

/// Monde figé de trois objets dont les locaux `bad` deviendront illisibles quand `broken` sera levé.
fn frozen_world_with(bad: &[usize], broken: &Arc<std::sync::atomic::AtomicBool>) -> World {
    use p5a_common::config;
    use pandora_world::world::World as W;
    let rock = Arc::new(support::TestCategory::new(
        "rock",
        DynamicsRole::Massive,
        RenderHint::Point,
    ));
    let dust = Arc::new(support::TestCategory::new(
        "dust",
        DynamicsRole::TestMass,
        RenderHint::Point,
    ));
    let fixed = Arc::new(support::TestCategory::new(
        "fixed",
        DynamicsRole::Static,
        RenderHint::Point,
    ));
    let categories = CategoryRegistry::new()
        .register(rock)
        .and_then(|r| r.register(dust))
        .and_then(|r| r.register(fixed))
        .unwrap();
    let store = ObjectStore::empty()
        .with_objects(
            [
                support::object(100, "rock", "a", 1, 1.0e10, 0.0),
                support::object(101, "dust", "b", 1, 0.0, 0.0),
                support::object(102, "fixed", "c", 1, 0.0, 0.0),
            ],
            &categories,
        )
        .unwrap();
    let states = (0..3)
        .map(|k| StateVector {
            position_m: [1.0e9 * f64::from(k), 0.0, 0.0],
            velocity_m_per_s: [0.0; 3],
        })
        .collect();
    let slot = RegionSlot {
        region: Region {
            id: RegionId(1),
            name: "frozen".to_owned(),
            origin: solar_system_origin(),
            fidelity: Fidelity::Frozen,
            primary: Some(ObjectId(100)),
        },
        propagator: Box::new(Flaky {
            inner: FrozenRegion::new(0.0, states).unwrap(),
            bad: bad.to_vec(),
            broken: Arc::clone(broken),
        }),
        locals: vec![ObjectId(100), ObjectId(101), ObjectId(102)],
    };
    W::from_parts(
        categories.clone(),
        store,
        vec![slot],
        0.0,
        config(1, default_policy()),
    )
    .unwrap()
    .with_registries(Arc::new(registries_with(categories)))
}

fn run_frozen(list: &[&str]) -> (World, EventId) {
    let mut w = frozen_world();
    let e = w
        .submit(
            kind("fake-changes"),
            10.0,
            json!({ "tm": 101, "massive": 100, "state": state_json(0.0), "list": list }),
        )
        .unwrap();
    w.advance_to(20.0).unwrap();
    (w, e)
}

#[test]
fn classification_outside_an_nbody_region_and_for_a_static_role() {
    // Région figée : aucune coupe ni blocs, chaque changement est une application « telle quelle » (classe locale),
    // même sur un corps massif ; comportement conservé en P5a, l'arbitrage de la classe `Region` est en P5d.
    let w = frozen_world();
    let state = StateVector {
        position_m: [1.0, 2.0, 3.0],
        velocity_m_per_s: [0.0; 3],
    };
    for change in [
        Change::SetState {
            id: ObjectId(100),
            state,
        },
        Change::SetState {
            id: ObjectId(101),
            state,
        },
        Change::SetState {
            id: ObjectId(102),
            state,
        },
        Change::RemoveObject { id: ObjectId(101) },
    ] {
        assert_eq!(
            w.classify_changes(std::slice::from_ref(&change)).unwrap(),
            EventClass::TestMass,
            "{change:?}"
        );
    }
    for (list, applied) in [
        (&["massive_set_state"][..], true),
        (&["massive_set_gm"], true),
        (&["tm_set_state"], true),
        (&["tm_remove"], true),
        (&[], true),
    ] {
        let (w, e) = run_frozen(list);
        assert_eq!(
            w.event_status(e) == Some(EventStatus::Applied),
            applied,
            "{list:?} : {:?}",
            w.event_status(e)
        );
    }
    // Rôle `Static` dans une région N-corps : traité comme un changement du massif.
    let fx = Fixture::load();
    let categories = pandora_content::builtin()
        .unwrap()
        .categories
        .register(Arc::new(support::TestCategory::new(
            "fixed",
            DynamicsRole::Static,
            RenderHint::Point,
        )))
        .unwrap();
    let solar = new_world_registries(&fx, registries_with(categories));
    let add = Change::AddObject {
        object: support::object(1 << 42, "fixed", "f", 0, 0.0, 0.0),
        state: Some(state),
    };
    assert_eq!(solar.classify_changes(&[add]).unwrap(), EventClass::Massive);
}

#[test]
fn removing_the_primary_is_refused_outside_nbody_regions_and_valid_in_them() {
    // Région figée : le primaire (100) ne se retire pas ; une autre cible oui.
    let (w, e) = run_frozen(&["massive_remove"]);
    let Some(EventStatus::Skipped(reason)) = w.event_status(e) else {
        panic!("ignoré attendu : {:?}", w.event_status(e));
    };
    assert_eq!(reason.key, "world-event-removes-primary");
    assert!(w.objects().get(ObjectId(100)).is_some());
    // Région N-corps (lot P5b, spec § 5.3) : le retrait du Soleil est VALIDE, la région n'a plus de primaire.
    let fx = Fixture::load();
    let mut solar = new_world(&fx, 2, default_policy());
    let tm = tm_ids(&solar);
    let e = solar
        .submit(
            kind("fake-changes"),
            t(5.0),
            json!({ "tm": tm[0].0, "massive": 0, "state": state_json(0.0), "list": ["massive_remove"] }),
        )
        .unwrap();
    solar.advance_to(t(10.0)).unwrap();
    assert_eq!(solar.event_status(e), Some(EventStatus::Applied));
    assert!(solar.objects().get(ObjectId(0)).is_none());
    assert_eq!(solar.regions()[0].primary, None);
    let _ = registries;
}

#[test]
fn the_host_reports_an_omitted_object_once_and_a_total_failure_once() {
    use pandora_world::HostNotice;
    use pandora_world::host::{
        HostCommand, NOTICE_PUBLISH_FAILED, NOTICE_PUBLISH_OBJECT_OMITTED, spawn,
    };
    use std::sync::atomic::{AtomicBool, Ordering};

    let fx = Fixture::load();
    // Un objet (102) sans état dans sa région : illisible seul, les deux autres sont publiés.
    let broken = Arc::new(AtomicBool::new(false));
    let host = spawn(frozen_world_with(&[2], &broken), fx.root, Arc::new(fx.ds)).unwrap();
    broken.store(true, Ordering::SeqCst);
    let mut frame = support::empty_frame();
    for _ in 0..5 {
        host.latest_into(0.0, &mut frame);
    }
    assert_eq!(frame.objects.len() + frame.test_mass_positions.len(), 2);
    assert!(frame.test_mass_positions.len() <= 1);
    let notices = host.notices();
    let omitted: Vec<_> = notices
        .iter()
        .filter_map(|n| match n {
            HostNotice::Notice { key, args } if key.0 == NOTICE_PUBLISH_OBJECT_OMITTED => {
                Some(args.clone())
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        omitted.len(),
        1,
        "une seule fois pour l'objet : {notices:?}"
    );
    assert!(omitted[0].contains(&("object".to_owned(), "102".to_owned())));
    assert!(omitted[0].iter().any(|(k, _)| k == "cause"));
    for _ in 0..5 {
        host.latest_into(0.0, &mut frame);
    }
    assert!(
        host.notices().is_empty(),
        "pas de répétition à chaque image"
    );
    host.send(HostCommand::SetWarp(1.0)).unwrap();
    host.stop().unwrap();

    // Aucun état du tout : l'image est vide, l'échec est signalé (une fois), jamais avalé.
    let fx = Fixture::load();
    let broken = Arc::new(AtomicBool::new(false));
    let host = spawn(
        frozen_world_with(&[0, 1, 2], &broken),
        fx.root,
        Arc::new(fx.ds),
    )
    .unwrap();
    broken.store(true, Ordering::SeqCst);
    for _ in 0..5 {
        host.latest_into(0.0, &mut frame);
    }
    assert!(frame.objects.is_empty() && frame.test_mass_positions.is_empty());
    let failed = host
        .notices()
        .iter()
        .filter(|n| matches!(n, HostNotice::Notice { key, .. } if key.0 == NOTICE_PUBLISH_FAILED))
        .count();
    assert_eq!(failed, 1);
    host.stop().unwrap();
}

/// Revue P8 (M1) : l'ancien test attendait ici la saturation des compteurs pour un identifiant à `u64::MAX` ; un tel
/// journal est maintenant REFUSÉ (`with_event_log` applique `MAX_USER_IDENTIFIER`), parce que la saturation faisait
/// échouer le premier impact du monde importé. Un identifiant juste sous la borne passe les compteurs au-delà, sans
/// saturer.
#[test]
fn an_imported_object_id_at_u64_max_is_refused_and_one_below_the_bound_is_counted() {
    let fx = Fixture::load();
    let envelope = |id: u64| EventEnvelope {
        id: EventId(id),
        seq: id,
        epoch_tdb_s: t(30.0),
        kind: kind("fake-add"),
        schema_version: 1,
        origin: EventOrigin::User,
        payload: json!({ "object": id, "state": state_json(0.0) }),
    };
    let log = |id: u64| EventLog::empty().with(envelope(id)).unwrap();
    let refused = new_world(&fx, 1, default_policy()).with_event_log(log(u64::MAX));
    assert!(
        matches!(
            refused,
            Err(pandora_world::WorldError::Scenario(
                pandora_scenario::ImportError::LimitExceeded {
                    what: "event-id",
                    ..
                }
            ))
        ),
        "refus attendu"
    );
    let below = pandora_scenario::MAX_USER_IDENTIFIER - 1;
    let w = new_world(&fx, 1, default_policy())
        .with_event_log(log(below))
        .unwrap();
    assert_eq!(w.next_runtime_object_id(), below + 1);
}
// ---------------------------------------------------------------------------------------------------------
// Remise en état après un VRAI échec numérique (lot P6b : la chute au Soleil n'en est plus un, c'est un contact).
// Déclencheur encore atteignable depuis l'API du monde : une vitesse démesurée (1e308 m/s), valide à la saisie, qui
// fait déborder la position au premier sous-pas (« valeur non finie dans le pas d'une masse-test »).

/// Vitesse qui fait déborder la position en un sous-pas.
const OVERFLOW_SPEED_M_PER_S: f64 = 1.0e308;

#[test]
fn c4r_a_failed_propagation_leaves_the_other_particles_exact() {
    use pandora_world::RegionPropagator;
    let fx = Fixture::load();
    let build = region_build(&fx, p5a_common::t0());
    let tm_locals = 14..32;
    let states =
        |r: &pandora_world::NBodyRegion<pandora_sim::Ias15>, at: f64| -> Vec<StateVector> {
            tm_locals.clone().map(|i| r.state(i, at).unwrap()).collect()
        };
    let mut region = concrete_region(&build);
    region.advance_to(t(5.0)).unwrap();
    let before = states(&region, t(5.0));
    assert_eq!(before.len(), 18);
    let sun = region.state(0, t(5.0)).unwrap();
    let bad = Change::AddObject {
        object: support::object(1 << 40, "test_mass", "overflow", 0, 0.0, 0.0),
        state: Some(shifted(
            sun,
            [1.0e11, 0.0, 0.0],
            [OVERFLOW_SPEED_M_PER_S, 0.0, 0.0],
        )),
    };
    // L'ajout rejoint le bloc par un rattrapage qui déborde : échec réel de `apply`, rien n'est modifié.
    region
        .apply(&bad, None)
        .expect_err("une masse-test déborde numériquement");
    // Instant de la région inchangé, et les 18 autres relues exactes (retour à l'état commun de départ).
    assert_eq!(region.time_tdb_s().to_bits(), t(5.0).to_bits());
    assert_eq!(states(&region, t(5.0)), before);
    // La région reprend, sans la fautive (annulée par l'échec) : mêmes bits qu'une région qui ne l'a jamais eue.
    region.advance_to(t(120.0)).unwrap();
    let mut control = concrete_region(&build);
    control.advance_to(t(5.0)).unwrap();
    control.advance_to(t(120.0)).unwrap();
    assert_eq!(states(&region, t(120.0)), states(&control, t(120.0)));
}

#[test]
fn p9br_a_real_numerical_failure_during_a_rebuild_skips_the_event_and_restores_the_world() {
    let fx = Fixture::load();
    let sun = body_at(&fx, ObjectId(0), 5.0);
    let bad = shifted(sun, [1.0e11, 0.0, 0.0], [OVERFLOW_SPEED_M_PER_S, 0.0, 0.0]);
    let mut w = new_world(&fx, 2, default_policy());
    let tm = tm_ids(&w);
    advance_sliced(&mut w, t(100.0), 10.0, 1.0);
    let (hash, log, objects, statuses, time) = (
        w.state_hash(),
        w.event_log().clone(),
        all_objects(&w),
        w.event_statuses(),
        w.time_tdb_s(),
    );
    // Saisie rétroactive : le rejeu déborde pour de bon. Aucun événement validé n'atteint ce débordement (bornes de
    // vitesse), `fake-two` le contourne ; le monde ne rend pas d'erreur mais ignore l'événement (clé `sim-`) et revient
    // exactement à l'état d'avant : objets, instant, statuts des autres événements, état de simulation.
    let (id, _) = w
        .submit_with_progress(
            kind("fake-two"),
            t(5.0),
            json!({ "a": tm[0].0, "b": tm[1].0, "state": state_json(0.0), "state_b": json_state(bad) }),
            &mut |_| ReplaySlice::default(),
        )
        .expect("événement accepté puis ignoré");
    let Some(EventStatus::Skipped(reason)) = w.event_status(id) else {
        panic!("ignoré attendu : {:?}", w.event_status(id));
    };
    assert!(reason.key.starts_with("sim-"), "{}", reason.key);
    assert_eq!(w.event_log().iter().count(), log.iter().count() + 1);
    assert_eq!(all_objects(&w), objects);
    assert_eq!(w.time_tdb_s().to_bits(), time.to_bits());
    let after = w.event_statuses();
    for (event, status) in &statuses {
        assert_eq!(after.get(event), Some(status));
    }
    assert_eq!(w.state_hash(), hash, "état de simulation d'avant la saisie");
    // Le monde reste utilisable et juste.
    let mut control = new_world(&fx, 2, default_policy());
    control.advance_to(t(100.0)).unwrap();
    w.advance_to(t(110.0)).unwrap();
    control.advance_to(t(110.0)).unwrap();
    assert_eq!(w.state_hash(), control.state_hash());
}

#[test]
fn p9cr_a_numerical_failure_of_the_second_change_restores_the_first() {
    let fx = Fixture::load();
    let sun = body_at(&fx, ObjectId(0), 10.0);
    let bad = shifted(sun, [1.0e11, 0.0, 0.0], [OVERFLOW_SPEED_M_PER_S, 0.0, 0.0]);
    let mut w = new_world(&fx, 2, default_policy());
    let tm = tm_ids(&w);
    let e = w
        .submit(
            kind("fake-two"),
            t(10.0),
            json!({ "a": tm[0].0, "b": tm[1].0, "state": state_json(0.0), "state_b": json_state(bad) }),
        )
        .unwrap();
    let mut control = new_world(&fx, 2, default_policy());
    for days in [10.0, 33.0] {
        w.advance_to(t(days)).unwrap();
        control.advance_to(t(days)).unwrap();
        assert_eq!(w.state_hash(), control.state_hash(), "à +{days} j");
        assert_eq!(all_objects(&w), all_objects(&control));
    }
    let Some(EventStatus::Skipped(reason)) = w.event_status(e) else {
        panic!("ignoré attendu : {:?}", w.event_status(e));
    };
    assert!(reason.key.starts_with("sim-"), "{}", reason.key);
    assert_ne!(reason.key, "world-event-overlap");
}
