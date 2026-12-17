//! Lot 3h d'E1.2 (D137, CA-147) : les notifications « lune non liée » d'un monde réel arrivent à l'interface par le journal, sans
//! changement de la ligne (libellés FR et EN de 3b, regroupement D75).
//!
//! | Test | Contrôle |
//! |---|---|
//! | `the_earth_moon_is_announced_and_named_in_both_languages` | CA-147 (a) : une ligne nommant la Lune et la Terre, FR et EN |
//! | `a_planet_edit_that_frees_four_moons_gives_one_line_per_moon` | CA-147 (b) : une ligne par lune, chacune nommée |
//! | `repeated_crossings_make_one_line_with_a_counter_and_the_last_date` | D75 : une ligne, compteur et date du dernier cas |

mod support;

use pandora_events::EventKind;
use pandora_i18n::{Catalog, Lang};
use pandora_model::{ObjectId, PropertyKey, keys};
use pandora_sim::constants::DAY_S;
use pandora_ui::panels::notices::rows;
use pandora_world::World;
use serde_json::{Value, json};
use support::{Fixture, Scene, T0_TDB_S};

fn t(days: f64) -> f64 {
    T0_TDB_S + days * DAY_S
}

fn id_of(world: &World, name: &str) -> ObjectId {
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

fn gm_of(world: &World, id: ObjectId) -> f64 {
    world.objects().get(id).expect("objet").properties[&PropertyKey::new(keys::GM)].value_si
}

/// Charge de `modify-body` portant `moon` à `ratio` fois la vitesse de libération de `planet`, lue à `t_e`.
fn escape_payload(world: &World, planet: ObjectId, moon: ObjectId, t_e: f64, ratio: f64) -> Value {
    let (p, m) = (
        world.local_state_of(planet, t_e).expect("planète"),
        world.local_state_of(moon, t_e).expect("lune"),
    );
    let r: [f64; 3] = std::array::from_fn(|c| m.position_m[c] - p.position_m[c]);
    let v: [f64; 3] = std::array::from_fn(|c| m.velocity_m_per_s[c] - p.velocity_m_per_s[c]);
    let v_esc = (2.0 * (gm_of(world, planet) + gm_of(world, moon)) / norm(r)).sqrt();
    let velocity: Vec<f64> = (0..3)
        .map(|c| p.velocity_m_per_s[c] + ratio * v_esc * v[c] / norm(v))
        .collect();
    json!({ "object": moon.0, "state": { "position_m": m.position_m, "velocity_m_per_s": velocity } })
}

fn push(world: &mut World, planet: ObjectId, moon: ObjectId, at: f64, ratio: f64) {
    world.advance_to(at).expect("avance");
    let payload = escape_payload(world, planet, moon, at, ratio);
    world
        .submit(EventKind("modify-body".to_owned()), at, payload)
        .expect("événement");
    world.advance_to(at).expect("jusqu'à t_e inclus");
}

/// Lignes du bandeau pour le journal de `world` lu à `shown_tdb_s`.
fn lines(fx: &Fixture, world: &World, shown_tdb_s: f64, lang: Lang) -> Vec<String> {
    let mut scene = Scene::new(
        fx,
        world.objects().clone(),
        world.regions().to_vec(),
        shown_tdb_s,
    );
    scene.events.log = world.event_log().clone();
    let catalog = Catalog::new(lang).expect("catalogue").with_lang(lang);
    rows(&scene.view(None), &[], &catalog)
        .into_iter()
        .map(|r| r.text)
        .collect()
}

fn unbound(lines: &[String]) -> Vec<&String> {
    lines
        .iter()
        .filter(|l| l.starts_with("Unbound moon") || l.starts_with("Lune non liée"))
        .collect()
}

#[test]
fn the_earth_moon_is_announced_and_named_in_both_languages() {
    let fx = Fixture::load();
    let mut world = fx.world(false);
    let (earth, moon) = (id_of(&world, "Earth"), id_of(&world, "Moon"));
    push(&mut world, earth, moon, t(5.0), 1.01);
    world.advance_to(t(7.0)).expect("avance");
    // Avant la date de l'événement : rien. Après : une ligne.
    assert!(unbound(&lines(&fx, &world, t(4.0), Lang::En)).is_empty());
    for (lang, expected) in [
        (Lang::En, "Unbound moon: Moon is no longer held by Earth"),
        (
            Lang::Fr,
            "Lune non liée : Lune n'est plus retenue par Terre",
        ),
    ] {
        let all = lines(&fx, &world, t(7.0), lang);
        let found = unbound(&all);
        println!("{lang:?} : {found:?}");
        assert_eq!(found.len(), 1, "{lang:?} : {all:?}");
        assert!(found[0].starts_with(expected), "{lang:?} : {}", found[0]);
        assert!(all.iter().all(|l| !l.contains('#')), "{all:?}");
    }
}

#[test]
fn a_planet_edit_that_frees_four_moons_gives_one_line_per_moon() {
    let fx = Fixture::load();
    let mut world = fx.world(false);
    let jupiter = id_of(&world, "Jupiter");
    world.advance_to(t(5.0)).expect("avance");
    let gm = gm_of(&world, jupiter);
    world
        .submit(
            EventKind("modify-body".to_owned()),
            t(5.0),
            json!({ "object": jupiter.0, "properties": [{ "key": "gm", "value_si": 0.4 * gm, "unit": "M3PerS2" }] }),
        )
        .expect("événement");
    world.advance_to(t(7.0)).expect("avance");
    for (lang, names) in [
        (Lang::En, ["Io", "Europa", "Ganymede", "Callisto"]),
        (Lang::Fr, ["Io", "Europe", "Ganymède", "Callisto"]),
    ] {
        let all = lines(&fx, &world, t(7.0), lang);
        let found = unbound(&all);
        println!("{lang:?} : {found:?}");
        assert_eq!(found.len(), 4, "{lang:?} : {all:?}");
        for name in names {
            assert!(
                found.iter().any(|l| l.contains(name)),
                "{lang:?} : {name} absente de {found:?}"
            );
        }
    }
}

#[test]
fn repeated_crossings_make_one_line_with_a_counter_and_the_last_date() {
    let fx = Fixture::load();
    let mut world = fx.world(false);
    let (earth, moon) = (id_of(&world, "Earth"), id_of(&world, "Moon"));
    push(&mut world, earth, moon, t(5.0), 1.01);
    push(&mut world, earth, moon, t(6.0), 0.5);
    push(&mut world, earth, moon, t(9.0), 1.02);
    world.advance_to(t(12.0)).expect("avance");
    let after_first = lines(&fx, &world, t(7.0), Lang::En);
    let first = unbound(&after_first);
    assert_eq!(first.len(), 1, "{after_first:?}");
    assert!(first[0].contains("count: 1"), "{}", first[0]);
    let after_second = lines(&fx, &world, t(12.0), Lang::En);
    let second = unbound(&after_second);
    assert_eq!(
        second.len(),
        1,
        "une seule ligne pour la Lune : {after_second:?}"
    );
    assert!(second[0].contains("count: 2"), "{}", second[0]);
    assert_ne!(first[0], second[0], "la date du dernier cas change");
    println!("{}\n{}", first[0], second[0]);
    // Le réarmement n'a rien notifié entre les deux : une ligne à `t(7)`, pas deux.
    let in_french = lines(&fx, &world, t(12.0), Lang::Fr);
    assert!(
        unbound(&in_french)[0].contains("nombre : 2"),
        "{in_french:?}"
    );
}
