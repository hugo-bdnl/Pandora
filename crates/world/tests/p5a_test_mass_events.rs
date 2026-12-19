//! Lot P5a, ADR-0022 : événements sur masses-tests sans synchronisation globale, et suivis P5a (CA-53, `Derived`, registre
//! livré). Monde : système solaire à `t0()`, 14 corps massifs et 18 masses-tests de l'échantillon.
//!
//! | Test | Preuve d'ADR-0022 / exigence |
//! |---|---|
//! | `q1_q2_events_on_test_masses_change_no_massive_bit_and_no_other_test_mass` | 1 et 2 (au niveau `World`) |
//! | `q3_the_hash_is_identical_for_every_thread_count_events_included` | 3 |
//! | `q4_the_cadence_of_the_advance_changes_nothing` | 4 (1 / 60 / 3 600 tranches) |
//! | `q5_every_row_of_the_classification_table_and_the_mixed_event` | 5 |
//! | `q6_refusals_and_conditions_skip_the_event_and_leave_the_world_intact` | 6 (le GM > 0 est admis depuis la revue P6c1 : `p6c_test_mass_gm.rs`) |
//! | `q7_events_at_the_same_instant_apply_in_seq_order_and_replay_the_same_bits` | 7 (partie P5a) |
//! | `q8_the_state_read_at_te_matches_an_exact_cut_and_the_written_state_is_exact` | 8 (EF-14, `TOL-37`) |
//! | `q9_publish_and_state_at_omit_an_object_added_after_t` | 9 |
//! | `q10_the_region_snapshot_instant_is_the_region_instant` | 10 |
//! | `ca53_set_state_on_a_derived_test_mass_keeps_the_epoch_and_undo_restores_it` | CA-53, ADR-0020 |
//! | `a_derived_provenance_without_inputs_stays_complete` | ADR-0020 point 3 : `Derived` à `inputs` vides |
//! | `the_builtin_registry_builds_the_world_and_applies_a_shipped_event` | `content::builtin()` avec le vrai registre |
//! | `the_test_mass_category_matches_the_production_constructor` | `TestMass.id() == TEST_MASS_CATEGORY` |
//! | `a_property_of_a_test_mass_is_store_only_for_the_region` | `NBodyRegion::apply` : `SetProperty` autorisé |
//!
//! La preuve 11 (CA-45, latence) relève de P6. Le compteur de pas et `t_g` du massif ne sont pas exposés par `World` :
//! ils sont comparés au niveau de la région par `p3_nbody_region::adding_changing_or_removing_a_test_mass_...` ; ici le
//! massif est comparé bit à bit par ses états publiés.

mod p5a_common;
mod support;

use std::sync::Arc;

use p5a_common::{
    Fixture, MASSIVE, MASSIVE_BODIES, advance_sliced, all_objects, concrete_region, config,
    default_policy, kind, modify_mass, modify_state, new_world, region_build, state_bits,
    state_json, t, t0, tm_ids,
};
use pandora_data::testmasses::TEST_MASS_CATEGORY;
use pandora_events::Change;
use pandora_model::galactic::solar_system_origin;
use pandora_model::{
    DerivedInput, DynamicsRole, ModelId, ObjectId, Original, PropertyKey, Provenance, SourceId,
    SourceTable, StateVector, Unit,
};
use pandora_sim::Ias15;
use pandora_sim::constants::DAY_S;
use pandora_world::region::RegionPropagator;
use pandora_world::region::nbody::{NBodyRegion, NBodySnapshot};
use pandora_world::{EventClass, EventStatus, SolarBuild, World};
use serde_json::json;
use sha2::{Digest, Sha256};

fn massive_bits(w: &World) -> Vec<u64> {
    (0..MASSIVE_BODIES as u64)
        .flat_map(|i| state_bits(w, ObjectId(i)))
        .collect()
}

/// Les événements `MasseTest` de la preuve 1 : ajout en milieu de bloc (+16 j), état à la borne (+32 j), retrait, propriété
/// à une autre borne (+64 j).
fn submit_all_kinds(w: &mut World) {
    let tm = tm_ids(w);
    w.submit(
        kind("fake-add"),
        t(16.0),
        json!({ "state": state_json(0.0) }),
    )
    .unwrap();
    w.submit(kind("modify-body"), t(32.0), modify_state(tm[0], 1.0))
        .unwrap();
    w.submit(kind("remove-body"), t(40.0), json!({ "object": tm[1].0 }))
        .unwrap();
    w.submit(kind("modify-body"), t(64.0), modify_mass(tm[2], 3.0e12))
        .unwrap();
    // GM d'une masse-test : stocké, sans effet sur les forces (EF-03).
    w.submit(
        kind("modify-body"),
        t(48.0),
        json!({ "object": tm[3].0, "properties": [{ "key": "gm", "value_si": 5.0e5, "unit": "M3PerS2" }] }),
    )
    .unwrap();
}

#[test]
fn q1_q2_events_on_test_masses_change_no_massive_bit_and_no_other_test_mass() {
    let fx = Fixture::load();
    let mut with = new_world(&fx, 2, default_policy());
    submit_all_kinds(&mut with);
    let mut without = new_world(&fx, 2, default_policy());
    let tm = tm_ids(&without);
    for days in [20.0, 50.0, 90.0] {
        with.advance_to(t(days)).unwrap();
        without.advance_to(t(days)).unwrap();
        assert_eq!(
            massive_bits(&with),
            massive_bits(&without),
            "massif à +{days} j"
        );
        // Aucune autre masse-test que les trois visées n'a bougé d'un bit.
        for id in &tm[3..] {
            assert_eq!(
                state_bits(&with, *id),
                state_bits(&without, *id),
                "{id:?} à +{days} j"
            );
        }
    }
    // Les événements ont bien eu lieu : l'état de tm0 a changé ; celui de tm2 non (une masse ne donne aucune gravité,
    // EF-03, D55) mais sa grandeur est au magasin ; tm1 est retirée.
    assert_ne!(state_bits(&with, tm[0]), state_bits(&without, tm[0]));
    assert_eq!(state_bits(&with, tm[2]), state_bits(&without, tm[2]));
    assert_eq!(
        with.objects().get(tm[2]).unwrap().properties[&PropertyKey::new("mass")].value_si,
        3.0e12
    );
    assert!(with.objects().get(tm[1]).is_none());
    // `gm` d'une masse-test : au magasin, sans gravité (les états de tm3 restent ceux du monde sans événement, vérifiés
    // ci-dessus pour `tm[3..]`).
    assert_eq!(
        with.objects().get(tm[3]).unwrap().properties[&PropertyKey::new("gm")].value_si,
        5.0e5
    );
    assert_eq!(with.objects().len(), without.objects().len());
}

#[test]
fn q3_the_hash_is_identical_for_every_thread_count_events_included() {
    let fx = Fixture::load();
    let run = |threads| {
        let mut w = new_world(&fx, threads, default_policy());
        submit_all_kinds(&mut w);
        w.advance_to(t(90.0)).unwrap();
        w.state_hash()
    };
    let base = run(1);
    for threads in [2, 3, 6] {
        assert_eq!(run(threads), base, "{threads} fils");
    }
}

#[test]
fn q4_the_cadence_of_the_advance_changes_nothing() {
    let fx = Fixture::load();
    let run = |slices: u32| {
        let mut w = new_world(&fx, 2, default_policy());
        submit_all_kinds(&mut w);
        advance_sliced(&mut w, t(100.0), 100.0 / f64::from(slices), 0.0);
        (w.state_hash(), all_objects(&w), w.event_log().clone())
    };
    let base = run(1);
    for slices in [60, 3600] {
        assert_eq!(run(slices), base, "{slices} tranches");
    }
}

/// Un événement `fake-changes` à +1 j dans un monde neuf, avancé à +3 j : statut et hachage face au monde sans événement.
fn run_changes(fx: &Fixture, list: &[&str]) -> (EventStatus, bool) {
    let mut w = new_world(fx, 2, default_policy());
    let tm = tm_ids(&w);
    let e = w
        .submit(
            kind("fake-changes"),
            t(1.0),
            json!({ "tm": tm[0].0, "state": state_json(0.0), "list": list }),
        )
        .unwrap();
    w.advance_to(t(3.0)).unwrap();
    let mut plain = new_world(fx, 2, default_policy());
    plain.advance_to(t(3.0)).unwrap();
    (
        w.event_status(e).unwrap(),
        w.state_hash() == plain.state_hash(),
    )
}

/// Un événement `fake-changes` à +1 j dans un monde neuf, avancé à +3 j : statut, hachage et objets.
fn run_hash(fx: &Fixture, list: &[&str]) -> (EventStatus, [u8; 32], Vec<pandora_model::Object>) {
    let mut w = new_world(fx, 2, default_policy());
    let tm = tm_ids(&w);
    let e = w
        .submit(
            kind("fake-changes"),
            t(1.0),
            json!({ "tm": tm[0].0, "state": state_json(0.0), "list": list }),
        )
        .unwrap();
    w.advance_to(t(3.0)).unwrap();
    w.check_field_consistency().unwrap();
    (w.event_status(e).unwrap(), w.state_hash(), all_objects(&w))
}

/// Suivi de revue P5b (lot P6c2) : un `RemoveObject` en double d'un même corps massif est un seul retrait (plan
/// dédoublonné), au lieu d'une erreur d'écriture tardive qui ignorerait l'événement.
#[test]
fn q7_a_duplicated_massive_removal_is_one_removal() {
    let fx = Fixture::load();
    let single = run_hash(&fx, &["massive_remove"]);
    let twice = run_hash(&fx, &["massive_remove", "massive_remove"]);
    assert_eq!(single.0, EventStatus::Applied);
    assert_eq!(twice, single, "même statut, même hachage, mêmes objets");
    let plain = run_hash(&fx, &[]);
    assert_ne!(twice.1, plain.1, "le corps est bien retiré");
}

#[test]
fn q5_every_row_of_the_classification_table_and_the_mixed_event() {
    // 26 corps (lot 1d d'E1.2) : la ligne `set-fidelity` `Analytic` est acceptée (le primaire d'une lune est sa planète).
    let fx = Fixture::load();
    let w = new_world(&fx, 2, default_policy());
    let tm = tm_ids(&w);
    let quantity = |value, unit| support::quantity(value, unit, support::SRC_EPHEMERIS);
    let state = StateVector {
        position_m: [2.0e11, 1.0e11, 6.0e10],
        velocity_m_per_s: [0.0, 2.5e4, 0.0],
    };
    let set_property = |id, key: &str, unit| Change::SetProperty {
        id,
        key: PropertyKey::new(key),
        quantity: quantity(1.0, unit),
    };
    // Table du point 1, ligne par ligne.
    let rows: Vec<(&str, Change, EventClass)> = vec![
        (
            "AddObject masse-test",
            Change::AddObject {
                object: support::object(1 << 40, "test_mass", "n", 0, 0.0, 0.0),
                state: Some(state),
            },
            EventClass::TestMass,
        ),
        (
            "RemoveObject masse-test",
            Change::RemoveObject { id: tm[0] },
            EventClass::TestMass,
        ),
        (
            "SetState masse-test",
            Change::SetState { id: tm[0], state },
            EventClass::TestMass,
        ),
        (
            "SetProperty masse-test",
            set_property(tm[0], "mass", Unit::Kg),
            EventClass::TestMass,
        ),
        (
            "SetProperty rayon massif",
            set_property(MASSIVE, "radius", Unit::M),
            EventClass::Massive,
        ),
        (
            "SetProperty GM massif",
            set_property(MASSIVE, "gm", Unit::M3PerS2),
            EventClass::Massive,
        ),
        (
            "SetState massif",
            Change::SetState { id: MASSIVE, state },
            EventClass::Massive,
        ),
        (
            "AddObject massif",
            Change::AddObject {
                object: support::object(1 << 41, "planet", "n", 0, 1.0e12, 0.0),
                state: Some(state),
            },
            EventClass::Massive,
        ),
        (
            "RemoveObject massif",
            Change::RemoveObject { id: MASSIVE },
            EventClass::Massive,
        ),
        (
            "SetFidelity",
            Change::SetFidelity {
                region: pandora_model::RegionId(0),
                level: pandora_model::Fidelity::Analytic,
            },
            EventClass::Massive,
        ),
    ];
    for (name, change, expected) in &rows {
        assert_eq!(
            w.classify_changes(std::slice::from_ref(change)).unwrap(),
            *expected,
            "{name}"
        );
    }
    assert_eq!(w.classify_changes(&[]).unwrap(), EventClass::None);
    // Type factice mêlant masse-test et massif : Massif, sans ligne modifiée dans le noyau (ENF-09).
    let mixed = [
        Change::SetState { id: tm[0], state },
        set_property(MASSIVE, "gm", Unit::M3PerS2),
    ];
    assert_eq!(w.classify_changes(&mixed).unwrap(), EventClass::Massive);
    let reversed = [mixed[1].clone(), mixed[0].clone()];
    assert_eq!(w.classify_changes(&reversed).unwrap(), EventClass::Massive);

    // Même table à l'exécution : une masse-test s'applique, un massif est ignoré (P5a) et le monde reste intact.
    for list in [
        &["tm_set_state"][..],
        &["tm_set_property"],
        &["tm_remove"],
        &["tm_add"],
        &[],
    ] {
        let (status, same_as_plain) = run_changes(&fx, list);
        assert_eq!(status, EventStatus::Applied, "{list:?}");
        assert_eq!(same_as_plain, list.is_empty(), "{list:?}");
    }
    // Depuis le lot P5b, GM, rayon, état et retrait d'un corps massif sont appliqués (coupe exacte, chemin unique) ;
    // l'événement mêlant masse-test et massif aussi. Le monde change.
    for list in [
        &["massive_set_gm"][..],
        &["massive_set_radius"],
        &["massive_set_state"],
        &["massive_remove"],
        &["tm_set_state", "massive_set_gm"],
    ] {
        let (status, same_as_plain) = run_changes(&fx, list);
        assert_eq!(status, EventStatus::Applied, "{list:?}");
        assert!(!same_as_plain, "{list:?} : le monde a changé");
    }
    // Lot P6c2 : l'apparition d'un corps massif est appliquée (`MassiveEdit::Add`, EF-21) ; le monde change.
    let (status, same_as_plain) = run_changes(&fx, &["massive_add"]);
    assert_eq!(status, EventStatus::Applied, "massive_add");
    assert!(!same_as_plain, "massive_add : le monde a changé");
    // Depuis le lot P5d, un `SetFidelity` seul est appliqué (changement de niveau, `p5d_fidelity.rs`) : le monde change.
    // Mêlé à un autre changement, il est refusé en entier (`world-fidelity-not-alone`) : monde intact.
    let (status, same_as_plain) = run_changes(&fx, &["set_fidelity"]);
    assert_eq!(status, EventStatus::Applied);
    assert!(!same_as_plain, "set_fidelity : le monde a changé de niveau");
    let (status, same_as_plain) = run_changes(&fx, &["set_fidelity", "tm_set_state"]);
    let EventStatus::Skipped(reason) = status else {
        panic!("set_fidelity mêlé à un autre changement : ignoré attendu");
    };
    assert_eq!(reason.key, "world-fidelity-not-alone");
    assert!(same_as_plain, "monde intact");
}

#[test]
fn q6_refusals_and_conditions_skip_the_event_and_leave_the_world_intact() {
    let fx = Fixture::load();
    let mut plain = new_world(&fx, 2, default_policy());
    plain.advance_to(t(40.0)).unwrap();
    let tm = tm_ids(&plain);
    let cases: Vec<(&str, &str, serde_json::Value, &str)> = vec![(
        "cible inconnue",
        "modify-body",
        modify_state(ObjectId(987_654_321), 0.0),
        "model-unknown-object",
    )];
    for (name, event_kind, payload, key) in cases {
        let mut w = new_world(&fx, 2, default_policy());
        let e = w.submit(kind(event_kind), t(10.0), payload).unwrap();
        w.advance_to(t(40.0)).unwrap();
        let Some(EventStatus::Skipped(reason)) = w.event_status(e) else {
            panic!("{name} : ignoré attendu, {:?}", w.event_status(e));
        };
        assert_eq!(reason.key, key, "{name}");
        assert_eq!(w.state_hash(), plain.state_hash(), "{name} : monde intact");
        assert_eq!(all_objects(&w), all_objects(&plain), "{name}");
        assert!(w.event_log().contains(e), "{name} : reste au journal");
    }
    // Masse d'un corps massif sous 1 kg (O-1) et GM nul : refusés dès `submit` (bornes), journal et hachage inchangés.
    let mut w = new_world(&fx, 2, default_policy());
    w.advance_to(t(40.0)).unwrap();
    let before = w.state_hash();
    let zero_gm = json!({ "object": MASSIVE.0, "properties": [{ "key": "gm", "value_si": 0.0, "unit": "M3PerS2" }] });
    for payload in [modify_mass(MASSIVE, 0.5), zero_gm] {
        let err = w.submit(kind("modify-body"), t(50.0), payload.clone());
        assert!(
            matches!(
                err,
                Err(pandora_world::WorldError::Event(
                    pandora_events::EventError::OutOfBounds { .. }
                ))
            ),
            "{payload} : {err:?}"
        );
    }
    assert!(w.event_log().is_empty());
    assert_eq!(w.state_hash(), before);
    // Bornes physiques (EF-16, ENF-19) : refusées à la saisie, le journal n'y entre pas.
    let c = 299_792_458.0;
    let prop = |key: &str, value: f64, unit: &str| json!({ "object": tm[0].0, "properties": [{ "key": key, "value_si": value, "unit": unit }] });
    let state = |p: [f64; 3], v: [f64; 3]| json!({ "object": tm[0].0, "state": { "position_m": p, "velocity_m_per_s": v } });
    let refused = [
        prop("mass", f64::MAX, "Kg"),
        prop("mass", 0.0, "Kg"),
        prop("radius", -5.0, "M"),
        prop("gm", -1.0, "M3PerS2"),
        prop("radius", 5.0, "Kg"),
        prop("state", 5.0, "Kg"),
        state([1.0e300, 0.0, 0.0], [0.0; 3]),
        state([1.0e11, 0.0, 0.0], [0.1 * c, 0.0, 0.0]),
    ];
    let mut w = new_world(&fx, 2, default_policy());
    for payload in refused {
        let err = w.submit(kind("modify-body"), t(10.0), payload.clone());
        assert!(
            matches!(err, Err(pandora_world::WorldError::Event(_))),
            "{payload} : {err:?}"
        );
    }
    assert!(w.event_log().is_empty());
    // Une masse de 1e20 kg (> 1e16 kg) est acceptée : aucune gravité (D55), sous la borne de 1e33 kg.
    w.submit(kind("modify-body"), t(10.0), prop("mass", 1.0e20, "Kg"))
        .unwrap();
}

#[test]
fn q7_events_at_the_same_instant_apply_in_seq_order_and_replay_the_same_bits() {
    let fx = Fixture::load();
    let tm = tm_ids(&new_world(&fx, 2, default_policy()));
    let hash_of = |events: &[f64]| {
        let mut w = new_world(&fx, 2, default_policy());
        for k in events {
            w.submit(kind("modify-body"), t(10.0), modify_state(tm[0], *k))
                .unwrap();
        }
        w.advance_to(t(30.0)).unwrap();
        w.state_hash()
    };
    // Dans l'ordre de `seq`, le dernier gagne : [1, 2] donne le résultat de 2 seul, [2, 1] celui de 1 seul.
    assert_eq!(hash_of(&[1.0, 2.0]), hash_of(&[2.0]));
    assert_eq!(hash_of(&[2.0, 1.0]), hash_of(&[1.0]));
    assert_ne!(hash_of(&[1.0, 2.0]), hash_of(&[2.0, 1.0]));
    // Plusieurs événements dans le même bloc (0 à 32 j), restauration puis rejeu : mêmes bits.
    let mut w = new_world(&fx, 2, default_policy());
    w.submit(kind("modify-body"), t(10.0), modify_state(tm[0], 1.0))
        .unwrap();
    w.submit(kind("modify-body"), t(10.0), modify_state(tm[1], 2.0))
        .unwrap();
    w.submit(
        kind("fake-add"),
        t(14.0),
        json!({ "state": state_json(3.0) }),
    )
    .unwrap();
    w.submit(kind("remove-body"), t(20.0), json!({ "object": tm[2].0 }))
        .unwrap();
    w.advance_to(t(25.0)).unwrap();
    let hash = w.state_hash();
    for back in [0.0, 10.0, 12.0, 14.0, 21.0] {
        w.rewind_to(t(back)).unwrap();
        w.advance_to(t(25.0)).unwrap();
        assert_eq!(w.state_hash(), hash, "restauration à +{back} j puis rejeu");
    }
}

/// `TOL-37` (tolerances.md) : 1 m.
const TOL_37_M: f64 = 1.0;

#[test]
fn q8_the_state_read_at_te_matches_an_exact_cut_and_the_written_state_is_exact() {
    let fx = Fixture::load();
    let mut w = new_world(&fx, 2, default_policy());
    let tm = tm_ids(&w);
    // Plusieurs `t_e` (milieu de bloc, juste avant la borne, borne, bloc suivant) et plusieurs particules.
    let cases: [(f64, usize); 5] = [(10.0, 0), (31.9, 5), (32.0, 9), (45.5, 17), (70.0, 3)];
    let mut events = Vec::new();
    for (days, k) in cases {
        let payload = modify_state(tm[k], days / 10.0);
        let e = w
            .submit(kind("modify-body"), t(days), payload.clone())
            .unwrap();
        events.push((e, days, tm[k], payload));
    }
    w.advance_to(t(80.0)).unwrap();
    let mut build = region_build(&fx, t0());
    // Le monde du produit porte `δ_B` au point B de chaque système (`lunes-et-aplatissement.md` § 4.2, lot 4b) ; la copie à un
    // bloc n'a pas de point B : son résidu est porté par la planète (à quelques 10^5 m de B, effet sur une masse-test lointaine
    // < 1 mm à + 70 j), faute de quoi la référence diffère du monde de `δ_B` (écart de 1,01 m à + 70 j mesuré sans cela).
    for system in &fx.ds.systems {
        if let Some(planet) = build.bodies.iter_mut().find(|b| b.id == system.planet) {
            planet.gm_m3_per_s2 += system.residual_gm_m3_per_s2;
        }
    }
    for (e, days, id, payload) in &events {
        let t_e = t(*days);
        // État lu avant l'événement : dans la provenance, lu dans la sortie dense à `t_e`.
        let Provenance::Modified {
            event, original, ..
        } = &w.objects().get(*id).unwrap().state_provenance
        else {
            panic!("Modified attendu");
        };
        assert_eq!(event, e);
        let Original::State {
            state: read,
            epoch_tdb_s,
            ..
        } = original.as_ref()
        else {
            panic!("Original::State attendu");
        };
        assert_eq!(epoch_tdb_s.to_bits(), t_e.to_bits());
        // Coupe exacte sur une copie : même région, synchronisation dure à `t_e` sans événement.
        let local = build.bodies.iter().position(|b| b.id == *id).unwrap();
        let mut copy = concrete_region(&build);
        copy.advance_to(t_e).unwrap();
        copy.hard_sync(t_e, false).unwrap();
        let exact = copy.state(local, t_e).unwrap();
        let gap = (0..3)
            .map(|k| {
                let d = read.position_m[k] - exact.position_m[k];
                d * d
            })
            .sum::<f64>()
            .sqrt();
        assert!(
            gap <= TOL_37_M,
            "TOL-37 : {gap} m > {TOL_37_M} m à +{days} j"
        );
        // État écrit exact : le monde à `t_e` porte exactement l'état de la charge utile.
        let written: StateVector = serde_json::from_value(payload["state"].clone()).unwrap();
        let mut at_event = new_world(&fx, 2, default_policy());
        at_event
            .submit(kind("modify-body"), t_e, payload.clone())
            .unwrap();
        at_event.advance_to(t_e).unwrap();
        assert_eq!(
            at_event.local_state_of(*id, t_e).unwrap(),
            written,
            "état écrit exact à +{days} j"
        );
    }
}

#[test]
fn q9_publish_and_state_at_omit_an_object_added_after_t() {
    let fx = Fixture::load();
    let mut w = new_world(&fx, 2, default_policy());
    let e = w
        .submit(
            kind("fake-add"),
            t(10.0),
            json!({ "state": state_json(0.0) }),
        )
        .unwrap();
    let added = ObjectId(p5a_common::id_of(&w, e));
    w.advance_to(t(20.0)).unwrap();
    let mut frame = support::empty_frame();
    // Avant l'apparition : objet absent, pas d'erreur.
    w.publish(t(5.0), &mut frame).expect("pas d'erreur");
    assert_eq!(frame.test_mass_positions.len(), 18);
    assert!(frame.objects.iter().all(|o| o.category.0 != "test_mass"));
    assert!(w.state_at(added, t(5.0)).is_none());
    // Après : présent.
    w.publish(t(15.0), &mut frame).unwrap();
    assert_eq!(frame.test_mass_positions.len(), 19);
    // La masse créée par l'événement (et elle seule) est aussi un objet de l'image : marqueur et sélection (U4).
    let created: Vec<_> = frame
        .objects
        .iter()
        .filter(|o| o.category.0 == "test_mass")
        .map(|o| o.id)
        .collect();
    assert_eq!(created, vec![added]);
    assert!(w.state_at(added, t(15.0)).is_some());
    assert!(w.state_of(added).is_some());
}

#[test]
fn q10_the_region_snapshot_instant_is_the_region_instant() {
    let fx = Fixture::load();
    let build = region_build(&fx, t0());
    let mut region = concrete_region(&build);
    let check = |region: &NBodyRegion<Ias15>, what: &str| {
        let snapshot = region.snapshot();
        let s = snapshot
            .as_any()
            .downcast_ref::<NBodySnapshot<Ias15>>()
            .expect("snapshot N-corps");
        assert_eq!(
            s.time_tdb_s.to_bits(),
            region.time_tdb_s().to_bits(),
            "{what}"
        );
    };
    check(&region, "à l'ancre");
    // Milieu de bloc, borne de bloc (32 j), puis milieu de bloc, avec des événements entre les deux.
    for (days, add) in [
        (10.0, false),
        (10.0, true),
        (32.0, false),
        (45.0, false),
        (45.0, true),
    ] {
        if region.time_tdb_s() < t(days) {
            region.advance_to(t(days)).unwrap();
        }
        if add {
            region
                .apply(
                    &Change::AddObject {
                        object: support::object(
                            (1 << 40) + days as u64,
                            "test_mass",
                            "n",
                            0,
                            0.0,
                            0.0,
                        ),
                        state: Some(StateVector {
                            position_m: [2.0e11, 1.0e11, 6.0e10],
                            velocity_m_per_s: [0.0, 2.5e4, 0.0],
                        }),
                    },
                    None,
                )
                .expect("ajout d'une masse-test");
        }
        check(&region, &format!("+{days} j, ajout {add}"));
    }
    // Restaurer ce snapshot ramène la région à l'instant du monde.
    let snapshot = region.snapshot();
    let time = region.time_tdb_s();
    region.restore(snapshot.as_ref()).unwrap();
    assert_eq!(region.time_tdb_s().to_bits(), time.to_bits());
}

#[test]
fn ca53_set_state_on_a_derived_test_mass_keeps_the_epoch_and_undo_restores_it() {
    let fx = Fixture::load();
    let mut w = new_world(&fx, 2, default_policy());
    let derived = |o: &pandora_model::Object| match &o.state_provenance {
        Provenance::Derived { inputs, .. } => inputs.iter().find_map(|i| match i {
            DerivedInput::SourceState { epoch_tdb_s, .. } => Some(*epoch_tdb_s),
            _ => None,
        }),
        _ => None,
    };
    let target = w
        .objects()
        .iter()
        .find(|o| o.category.0 == TEST_MASS_CATEGORY && derived(o).is_some())
        .expect("une masse-test à état dérivé dans l'échantillon")
        .clone();
    let epoch = derived(&target).unwrap();
    let untouched = all_objects(&w);
    let e = w
        .submit(kind("modify-body"), t(10.0), modify_state(target.id, 0.0))
        .unwrap();
    w.advance_to(t(30.0)).unwrap();
    let after = w.objects().get(target.id).unwrap().clone();
    let Provenance::Modified { event, .. } = &after.state_provenance else {
        panic!("Modified attendu");
    };
    assert_eq!(*event, e);
    // L'époque E de la dérivation survit dans la valeur d'origine (ADR-0020).
    let Some(Original::State {
        provenance,
        epoch_tdb_s,
        ..
    }) = after.state_provenance.origin()
    else {
        panic!("Original::State attendu");
    };
    assert_eq!(**provenance, target.state_provenance);
    assert_eq!(epoch_tdb_s.to_bits(), t(10.0).to_bits());
    let Provenance::Derived { inputs, .. } = provenance.as_ref() else {
        panic!("Derived attendu");
    };
    assert!(matches!(
        inputs.as_slice(),
        [DerivedInput::SourceState { epoch_tdb_s, .. }] if epoch_tdb_s.to_bits() == epoch.to_bits()
    ));
    // `SelectedState` : l'époque d'ancre de l'état reste le nœud de la grille, pas T0 ni l'événement.
    let selected = w.state_of(target.id).unwrap();
    assert!(matches!(selected.provenance, Provenance::Modified { .. }));
    // Annuler rétablit la provenance et l'état d'origine.
    w.cancel(e).unwrap();
    assert_eq!(all_objects(&w), untouched);
    assert_eq!(
        w.objects().get(target.id).unwrap().state_provenance,
        target.state_provenance
    );
}

#[test]
fn a_derived_provenance_without_inputs_stays_complete() {
    // ADR-0020 point 3 : un `Derived` sans entrée reste accepté (figé ici) ; une entrée `SourceState` doit être complète.
    let sources = SourceTable::default();
    let without_inputs = Provenance::Derived {
        model: ModelId("ias15-nbody".to_owned()),
        inputs: Vec::new(),
    };
    assert!(without_inputs.is_complete(&sources));
    let unnamed = Provenance::Derived {
        model: ModelId(String::new()),
        inputs: Vec::new(),
    };
    assert!(!unnamed.is_complete(&sources), "le modèle doit être nommé");
    let unknown_source = Provenance::Derived {
        model: ModelId("ias15-nbody".to_owned()),
        inputs: vec![DerivedInput::SourceState {
            object: ObjectId(1),
            epoch_tdb_s: 0.0,
            source: SourceId(99),
        }],
    };
    assert!(!unknown_source.is_complete(&sources));
}

#[test]
fn the_builtin_registry_builds_the_world_and_applies_a_shipped_event() {
    let fx = Fixture::load();
    let registries = Arc::new(pandora_content::builtin().expect("registres livrés"));
    let build = SolarBuild {
        root: &fx.root,
        ds: &fx.ds,
        test_masses: Some(Arc::clone(&fx.index)),
        origin: solar_system_origin(),
        cfg: config(2, default_policy()),
    };
    let mut w = World::new_solar(registries, &build, t0(), &mut |_| {})
        .expect("monde avec le vrai registre");
    assert_eq!(w.objects().len(), MASSIVE_BODIES + 18);
    let tm = tm_ids(&w);
    let e = w
        .submit(kind("modify-body"), t(10.0), modify_state(tm[0], 0.0))
        .unwrap();
    let after_remove = w
        .submit(kind("remove-body"), t(12.0), json!({ "object": tm[1].0 }))
        .unwrap();
    let report = w.advance_to(t(40.0)).unwrap();
    assert_eq!(report.applied, vec![e, after_remove]);
    assert!(report.skipped.is_empty());
    assert!(w.objects().get(tm[1]).is_none());
    let mut frame = support::empty_frame();
    w.publish(t(40.0), &mut frame).unwrap();
    assert_eq!(frame.objects.len(), MASSIVE_BODIES);
    assert_eq!(frame.test_mass_positions.len(), 17);
    // Les sphères massives portent leur nom en minuscules comme clé de matériau.
    assert!(frame.objects.iter().any(|o| matches!(
        &o.hint,
        pandora_model::RenderHint::Sphere { texture: Some(name) } if name == "earth"
    )));
}

#[test]
fn the_test_mass_category_matches_the_production_constructor() {
    let registries = pandora_content::builtin().unwrap();
    let category = registries
        .categories
        .get(&pandora_model::CategoryId::new(TEST_MASS_CATEGORY))
        .expect("catégorie des masses-tests");
    assert_eq!(category.id().0, TEST_MASS_CATEGORY);
    assert_eq!(category.dynamics_role(), DynamicsRole::TestMass);
    assert!(
        category.properties().iter().all(|p| !p.required),
        "aucune grandeur requise"
    );
    // Un objet du constructeur de production (sans grandeur) passe la validation de la catégorie.
    let fx = Fixture::load();
    let w = new_world(&fx, 1, default_policy());
    let object = w.objects().get(tm_ids(&w)[0]).unwrap();
    assert!(object.properties.is_empty());
    category
        .validate(object)
        .expect("objet de production valide");
    assert_eq!(
        pandora_content::categories::test_mass::TEST_MASS_ID,
        TEST_MASS_CATEGORY
    );
}

#[test]
fn a_property_of_a_test_mass_is_store_only_for_the_region() {
    let fx = Fixture::load();
    let build = region_build(&fx, t0());
    let mut region = concrete_region(&build);
    region.advance_to(t(10.0)).unwrap();
    let hash = |r: &NBodyRegion<Ias15>| {
        let mut h = Sha256::new();
        r.hash_into(&mut h);
        h.finalize()
    };
    let before = hash(&region);
    let property = Change::SetProperty {
        id: ObjectId(0),
        key: PropertyKey::new("mass"),
        quantity: support::quantity(1.0e12, Unit::Kg, support::SRC_EPHEMERIS),
    };
    let first_test_mass = MASSIVE_BODIES;
    region
        .apply(&property, Some(first_test_mass))
        .expect("propriété d'une masse-test : magasin seul");
    assert_eq!(hash(&region), before, "le propagateur ne change pas");
    // Un corps massif ou un indice absent restent refusés.
    assert!(region.apply(&property, Some(3)).is_err());
    assert!(region.apply(&property, Some(10_000)).is_err());
    assert!(region.apply(&property, None).is_err());
    assert_eq!(hash(&region), before);
    let _ = DAY_S;
}
