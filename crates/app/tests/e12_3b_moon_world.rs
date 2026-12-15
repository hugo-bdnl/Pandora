//! Lot 3b d'E1.2, revue : une lune absorbée par un impact est retirée de la table d'objets du monde (`Change::RemoveObject`) ;
//! la notification de collision doit pourtant la reconnaître et la nommer. Monde réel, journal et `objects()` réels, puis
//! `rows` (fusion Io–Europe, `crates/world/tests/e12_1f_moon_moon.rs`) ; journal et lignes en FR et EN, sans « #id ».

mod support;

use pandora_events::EventKind;
use pandora_i18n::{Catalog, Lang};
use pandora_model::ObjectId;
use pandora_sim::constants::DAY_S;
use pandora_ui::panels::events::journal::{Entry, JournalIndex};
use pandora_ui::panels::notices::rows;
use serde_json::json;
use support::{Fixture, Scene, T0_TDB_S};

fn t(days: f64) -> f64 {
    T0_TDB_S + days * DAY_S
}

fn id_of(world: &pandora_world::World, name: &str) -> ObjectId {
    world
        .objects()
        .iter()
        .find(|o| o.name == name)
        .unwrap_or_else(|| panic!("{name}"))
        .id
}

fn norm(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

#[test]
fn an_absorbed_moon_is_announced_and_named_from_the_real_world() {
    let fx = Fixture::load();
    let mut world = fx.world(false);
    let (io, europa, jupiter) = (
        id_of(&world, "Io"),
        id_of(&world, "Europa"),
        id_of(&world, "Jupiter"),
    );
    world.advance_to(t(5.0)).expect("avance");
    let (e, j) = (
        world.local_state_of(europa, t(5.0)).expect("Europe"),
        world.local_state_of(jupiter, t(5.0)).expect("Jupiter"),
    );
    let radial: [f64; 3] = std::array::from_fn(|k| e.position_m[k] - j.position_m[k]);
    let out: [f64; 3] = radial.map(|x| x / norm(radial));
    let position: Vec<f64> = (0..3).map(|k| e.position_m[k] + 1.0e7 * out[k]).collect();
    let velocity: Vec<f64> = (0..3)
        .map(|k| e.velocity_m_per_s[k] - 2.0e3 * out[k])
        .collect();
    world
        .submit(
            EventKind("modify-body".to_owned()),
            t(5.0),
            json!({ "object": io.0, "state": { "position_m": position, "velocity_m_per_s": velocity } }),
        )
        .expect("événement");
    world.advance_to(t(7.0)).expect("avance");
    assert!(world.objects().get(europa).is_none(), "Europe est absorbée");

    let mut scene = Scene::new(
        &fx,
        world.objects().clone(),
        world.regions().to_vec(),
        t(7.0),
    );
    scene.events.log = world.event_log().clone();
    let view = scene.view(None);
    for (lang, expected) in [(Lang::En, "Europa"), (Lang::Fr, "Europe")] {
        let catalog = Catalog::new(lang).expect("catalogue").with_lang(lang);
        let lines: Vec<String> = rows(&view, &[], &catalog)
            .into_iter()
            .map(|r| r.text)
            .collect();
        println!("{lang:?} : {lines:?}");
        assert!(
            lines
                .iter()
                .any(|l| l.contains(expected) && l.contains('1')),
            "{lang:?} : {lines:?}"
        );
        assert!(lines.iter().all(|l| !l.contains('#')), "{lines:?}");
        let index = JournalIndex::default().refreshed(&view, &catalog);
        assert!(index.entries().iter().all(|e| match e {
            Entry::Single(r) => !r.object.contains('#'),
            Entry::Group(_) => true,
        }));
    }
}
