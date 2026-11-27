//! Lot P6c2, test d14 du plan (tableau P6c2, ligne d14) : T14 de bout en bout au niveau monde (suivi de revue P5b).
//!
//! | Test | Preuve |
//! |---|---|
//! | `d14_t14_refusals_skips_and_a_duplicated_removal_leave_the_state_hash_alone` | masses 0, -1, `NaN` (`null`), 2e33 kg refusées à `submit`, `state_hash` et journal inchangés ; retrait du dernier massif `Skipped` (`world-event-removes-last-massive`), hachage et objets d'un témoin sans cet événement ; `RemoveObject` en double dédoublonné (même statut, hachage et objets qu'un seul) |
//!
//! Les pièces existaient séparément (`p5b_world::t14_*`, `p5a_test_mass_events::q7_*`) ; d14 les réunit sous le numéro du
//! plan et ajoute l'égalité de hachage avec un témoin pour le `Skipped`.

mod p5a_common;
mod support;

use p5a_common::{
    Fixture, MASSIVE_BODIES, all_objects, default_policy, kind, new_world, state_json, t, tm_ids,
};
use pandora_model::ObjectId;
use pandora_world::{EventStatus, World, WorldError};
use serde_json::{Value, json};

const SUN: ObjectId = ObjectId(0);
const MOON: ObjectId = ObjectId(4);

fn remove(id: ObjectId) -> Value {
    json!({ "object": id.0 })
}

/// Monde dont les 13 corps massifs autres que le Soleil sont retirés à `t(20)`, plus, si `with_sun`, le retrait du Soleil
/// à la même époque (après les autres, ordre des `seq`). Rend le monde avancé à `t(60)` et l'événement du Soleil.
fn world_without_planets(fx: &Fixture, with_sun: bool) -> (World, Option<pandora_model::EventId>) {
    let mut w = new_world(fx, 2, default_policy());
    for id in (1..MASSIVE_BODIES as u64).map(ObjectId) {
        w.submit(kind("remove-body"), t(20.0), remove(id)).unwrap();
    }
    let last = with_sun.then(|| w.submit(kind("remove-body"), t(20.0), remove(SUN)).unwrap());
    w.advance_to(t(60.0)).unwrap();
    (w, last)
}

/// Un événement `fake-changes` à +1 j, avancé à +3 j : statut, hachage et objets.
fn run_changes(fx: &Fixture, list: &[&str]) -> (EventStatus, [u8; 32], Vec<pandora_model::Object>) {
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

#[test]
fn d14_t14_refusals_skips_and_a_duplicated_removal_leave_the_state_hash_alone() {
    let fx = Fixture::load();

    // 1. Masses invalides : refus dès `submit`, journal et hachage inchangés.
    let mut w = new_world(&fx, 2, default_policy());
    w.advance_to(t(60.0)).unwrap();
    let before = w.state_hash();
    let set_mass = |v: Value| json!({ "object": MOON.0, "properties": [{ "key": "mass", "value_si": v, "unit": "Kg" }] });
    for (name, value) in [
        ("0", json!(0.0)),
        ("-1", json!(-1.0)),
        ("NaN (null)", Value::Null),
        ("2e33", json!(2.0e33)),
    ] {
        let err = w.submit(kind("modify-body"), t(70.0), set_mass(value));
        assert!(matches!(err, Err(WorldError::Event(_))), "{name} : {err:?}");
        assert!(w.event_log().is_empty(), "{name} : journal inchangé");
        assert_eq!(w.state_hash(), before, "{name} : hachage inchangé");
    }

    // 2. Dernier corps massif : retrait ignoré, état de celui d'un témoin qui n'a jamais reçu l'événement.
    let (with_sun, last) = world_without_planets(&fx, true);
    let (witness, _) = world_without_planets(&fx, false);
    let Some(EventStatus::Skipped(reason)) = with_sun.event_status(last.unwrap()) else {
        panic!("ignoré attendu");
    };
    assert_eq!(reason.key, "world-event-removes-last-massive");
    assert!(with_sun.objects().get(SUN).is_some(), "le Soleil reste");
    assert_eq!(
        with_sun.state_hash(),
        witness.state_hash(),
        "hachage du témoin"
    );
    assert_eq!(all_objects(&with_sun), all_objects(&witness));
    with_sun.check_field_consistency().unwrap();

    // 3. `RemoveObject` en double du même corps massif : un seul retrait.
    let single = run_changes(&fx, &["massive_remove"]);
    let twice = run_changes(&fx, &["massive_remove", "massive_remove"]);
    assert_eq!(single.0, EventStatus::Applied);
    assert_eq!(twice, single, "même statut, même hachage, mêmes objets");
    let plain = run_changes(&fx, &[]);
    assert_ne!(twice.1, plain.1, "le corps est bien retiré");
}
