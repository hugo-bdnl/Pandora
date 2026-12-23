//! Lot 3b d'E1.2, CA-134 (a) de bout en bout sur l'hôte réel : Europe portée à 1,01 `v_esc` (EF-16, état saisi), simulation à
//! 1 an/s ; une notification « lune non liée » au plus 1 s réelle après le franchissement du critère.
//!
//! Méthode (revue du lot 3b) : la charge utile est calculée sur un SECOND monde identique et déterministe, avancé à `t_e`
//! (quelques dizaines de jours après T0) ; l'hôte réel, en pause à T0, reçoit l'événement planifié (aucun rejeu : le monde est
//! avant `t_e`) ; on passe à 1 an/s. Avant `t_e` la date affichée est inférieure et aucune ligne n'existe. Le chronomètre part de
//! la première lecture de la date affichée `>= t_e` et s'arrête à la ligne du bandeau, sans attente hors chronomètre. Le test
//! fait ce que `run_ui` fait à chaque image : date présentée, lecture du journal par `EventsCache` (au plus 4 fois par
//! seconde, aussitôt après une notice d'événement), vue, `rows`.
//!
//! CA-134 (b) (Charon à 0,99 `v_esc`, dix ans, aucune dissolution) est tenu au niveau du monde par
//! `crates/world/tests/e12_1e_member_events.rs::ca134_b_charon_below_the_escape_speed_keeps_its_system_for_ten_years` ; côté
//! interface, un journal sans dissolution `unbound` ne produit aucune ligne (`crates/ui/tests/e12_3b_moon_notices.rs`).
//!
//! Ce test mesure du temps réel : isolé dans `.config/nextest.toml` (seul).

mod support;

use std::path::Path;
use std::time::{Duration, Instant};

use pandora_app::dispatch::{DispatchState, TimeContext, dispatch};
use pandora_app::product_events::EventsCache;
use pandora_i18n::{Catalog, Lang};
use pandora_model::{ObjectId, PropertyKey, keys};
use pandora_sim::constants::JULIAN_YEAR_S;
use pandora_ui::UiCommand;
use pandora_ui::panels::notices::rows;
use pandora_world::{HostHandle, World};
use serde_json::json;
use support::{Fixture, Scene, T0_TDB_S};

const TIMEOUT: Duration = Duration::from_secs(60);
const BUDGET: Duration = Duration::from_secs(1);
const ESCAPE_RATIO: f64 = 1.01;
/// Date de l'événement après T0, jours.
const EVENT_DAYS: f64 = 30.0;

fn until(what: &str, mut condition: impl FnMut() -> bool) {
    let begun = Instant::now();
    while begun.elapsed() < TIMEOUT {
        if condition() {
            return;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("condition jamais atteinte : {what}");
}

fn route(host: &HostHandle, command: UiCommand) {
    let time = TimeContext {
        present_tdb_s: host.present_tdb_s().0,
        earliest_tdb_s: host.earliest_tdb_s(),
    };
    let done = dispatch(&DispatchState::default(), command, Path::new("user"), &time);
    assert!(done.notices.is_empty(), "refus local : {:?}", done.notices);
    for order in done.host {
        host.send(order).expect("ordre à l'hôte");
    }
}

fn norm(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

/// Charge utile de `modify-body` portant `moon` à `ratio` fois la vitesse de libération de `planet`, lue sur `world` à `t_e`.
fn escape_payload(
    world: &World,
    planet: ObjectId,
    moon: ObjectId,
    t_e: f64,
    ratio: f64,
) -> serde_json::Value {
    let state = |id| world.local_state_of(id, t_e).expect("état");
    let (p, m) = (state(planet), state(moon));
    let r: [f64; 3] = std::array::from_fn(|c| m.position_m[c] - p.position_m[c]);
    let v: [f64; 3] = std::array::from_fn(|c| m.velocity_m_per_s[c] - p.velocity_m_per_s[c]);
    let gm = |id| {
        world.objects().get(id).expect("objet").properties[&PropertyKey::new(keys::GM)].value_si
    };
    let v_esc = (2.0 * (gm(planet) + gm(moon)) / norm(r)).sqrt();
    let velocity: Vec<f64> = (0..3)
        .map(|c| p.velocity_m_per_s[c] + ratio * v_esc * v[c] / norm(v))
        .collect();
    json!({ "object": moon.0, "state": { "position_m": m.position_m, "velocity_m_per_s": velocity } })
}

#[test]
fn ca134_a_an_unbound_europa_is_announced_within_one_second_at_one_year_per_second() {
    let fx = Fixture::load();
    let id_of = |world: &World, name: &str| {
        world
            .objects()
            .iter()
            .find(|o| o.name == name)
            .unwrap_or_else(|| panic!("{name} absent du monde"))
            .id
    };
    // Second monde, identique et déterministe : la charge utile à `t_e`.
    let t_e = T0_TDB_S + EVENT_DAYS * 86_400.0;
    let mut probe = fx.world(false);
    let (jupiter, europa) = (id_of(&probe, "Jupiter"), id_of(&probe, "Europa"));
    probe.advance_to(t_e).expect("avance du second monde");
    let payload = escape_payload(&probe, jupiter, europa, t_e, ESCAPE_RATIO);

    // Hôte réel, mis en pause à T0 : l'événement est planifié, le monde n'a pas atteint `t_e`.
    let host = fx.host(false);
    route(&host, UiCommand::Pause(true));
    until("horloge en pause", || host.clock().is_paused());
    assert!(
        host.time_tdb_s() < t_e - 10.0 * 86_400.0,
        "le monde est loin avant t_e (aucun rejeu)"
    );
    host.notices();
    route(
        &host,
        UiCommand::Submit {
            kind: "modify-body".to_owned(),
            epoch_tdb_s: t_e,
            payload,
        },
    );
    let mut cache = EventsCache::ready(&fx.data);
    until("événement au journal", || {
        cache = std::mem::take(&mut cache).refreshed(&host, &fx.data, &host.notices());
        !cache.log.is_empty()
    });

    // 1 an/s : on passe de T0 à `t_e` en ~0,1 s réelle.
    let catalog = Catalog::new(Lang::En).expect("catalogue");
    route(&host, UiCommand::SetWarp(JULIAN_YEAR_S));
    route(&host, UiCommand::Pause(false));
    let (mut crossed, mut announced): (Option<Instant>, Option<(Instant, String)>) = (None, None);
    let begun = Instant::now();
    let mut saw_before = false;
    while announced.is_none() && begun.elapsed() < TIMEOUT {
        let (t, _) = host.present_tdb_s();
        let seen_at = Instant::now();
        saw_before |= t < t_e;
        if t >= t_e && crossed.is_none() {
            crossed = Some(seen_at);
        }
        cache = std::mem::take(&mut cache).refreshed(&host, &fx.data, &host.notices());
        let mut scene = Scene::new(&fx, host.objects(), host.regions(), t);
        scene.paused = false;
        scene.events = cache;
        let lines = rows(&scene.view(None), &[], &catalog);
        cache = std::mem::take(&mut scene.events);
        match lines.first() {
            Some(line) => {
                assert!(
                    t >= t_e,
                    "ligne avant la date de l'événement : {}",
                    line.text
                );
                announced = Some((Instant::now(), line.text.clone()));
            }
            None => std::thread::sleep(Duration::from_millis(1)),
        }
    }
    host.stop().expect("arrêt");
    assert!(saw_before, "la date affichée précédait t_e au départ");
    let (at, text) = announced.expect("aucune notification");
    let delay = at.saturating_duration_since(crossed.expect("date de t_e atteinte"));
    println!("CA134A notification : {text}");
    println!(
        "CA134A délai : {delay:?} entre la première date affichée >= t_e et la ligne du bandeau (budget {BUDGET:?})"
    );
    assert!(
        text.starts_with("Unbound moon: Europa is no longer held by Jupiter"),
        "{text}"
    );
    assert!(delay <= BUDGET, "délai {delay:?}");
}
