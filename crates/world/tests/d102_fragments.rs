//! D102 : le découpage des masses-tests en fragments (4 par fil, `TestMassPropagator`) ne change aucun bit. Le monde du produit
//! (26 corps, sous-systèmes, jeu complet de 10^4 masses-tests, un événement en cours de route) est avancé à 1, 2, 3, 6 et 24 fils,
//! soit 1, 8, 12, 24 et 96 fragments : le hachage D7 et le journal doivent être identiques.

mod e12_1d_common;

use e12_1d_common::{T0_TDB_S, product_world};
use pandora_events::EventKind;
use pandora_model::ObjectId;
use pandora_sim::constants::DAY_S;
use serde_json::json;

const JUPITER: ObjectId = ObjectId(6);

#[test]
fn the_world_hash_is_identical_for_1_2_3_6_and_24_threads() {
    let mut prints: Vec<(usize, String, usize)> = Vec::new();
    for threads in [1, 2, 3, 6, 24] {
        let mut world = product_world(true, true, threads);
        world.advance_to(T0_TDB_S + 40.0 * DAY_S).expect("avance");
        // Un événement sur le global en cours de route : les masses-tests repartent d'un état coupé (rebuild).
        let gm = world.objects().get(JUPITER).expect("Jupiter").properties
            [&pandora_model::PropertyKey::new("gm")]
            .value_si;
        world
            .submit(
                EventKind("modify-body".to_owned()),
                T0_TDB_S + 50.0 * DAY_S,
                json!({ "object": JUPITER.0, "properties": [
                    { "key": "gm", "value_si": 1.5 * gm, "unit": "M3PerS2" }] }),
            )
            .expect("événement");
        world.advance_to(T0_TDB_S + 120.0 * DAY_S).expect("avance");
        let hash = world
            .state_hash()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        prints.push((threads, hash, world.event_log().len()));
    }
    for p in &prints[1..] {
        assert_eq!(
            (&prints[0].1, prints[0].2),
            (&p.1, p.2),
            "{} fils contre 1 fil",
            p.0
        );
    }
}
