//! Lot 3h d'E1.2 (D137, CA-147, EF-45 étendue) : notification « lune non liée » pour la Lune terrestre (hors sous-système), pour
//! chaque lune libérée au même instant, et pour une lune libérée après la dissolution de son système.
//!
//! Critère : `lunes-et-aplatissement.md` § 6 (`Unbound` : `eps >= 0`, un `eps` NaN rompt ; `HillExit` : `|rho_i - rho_P| > 0,5 R_H`),
//! évalué sur le couple planète–lune. La notification est un événement `dissolve-subsystem` de simulation à `notice = true` (rien
//! n'est replié), de charge `system` = planète, `member` = lune, `motif` : celui que lit l'interface (3b).
//!
//! | Test | Contrôle |
//! |---|---|
//! | `the_watched_couples_come_from_the_data` | couples des données : membres des systèmes et Lune–Terre |
//! | `a_moon_above_the_escape_speed_is_notified_at_the_event` | CA-147 (a), chemin événement : Lune à 1,01 `v_esc`, une notification à `t_e` |
//! | `an_unperturbed_moon_is_never_notified_in_ten_years` | CA-147 (a), négatif : aucune notification en 10 ans |
//! | `a_moon_leaving_the_hill_sphere_is_notified_by_the_step_watch` | chemin pas : lune liée qui sort de `0,5 R_H` |
//! | `two_moons_freed_by_one_planet_edit_are_notified_each` | CA-147 (b), événement : GM de Jupiter divisé, quatre lunes |
//! | `two_moons_freed_at_the_same_step_are_notified_each` | CA-147 (b), pas : Io et Europe non liées dès le premier pas |
//! | `a_former_member_freed_after_the_dissolution_is_notified` | CA-147 (c), événement et pas |
//! | `repeated_crossings_rearm_and_notify_again` | réarmement : lié, libéré, lié, libéré |
//! | `the_notice_journal_survives_a_rewind_and_a_reload_bit_for_bit` | CA-106, ADR-0027 : retour, rejeu, rechargement |

mod e12_1d_common;

use std::sync::Arc;

use e12_1d_common::shifted::world_with_tweaked_systems;
use e12_1d_common::{JUPITER, T0_TDB_S, hash_hex, product_world, real};
use pandora_events::{EventKind, EventOrigin};
use pandora_model::galactic::solar_system_origin;
use pandora_model::{ObjectId, PropertyKey};
use pandora_scenario::Settings;
use pandora_sim::constants::{DAY_S, JULIAN_YEAR_S};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::solar_systems::systems_context;
use pandora_world::{EventStatus, GameMeta, SolarBuild, World, WorldConfig};
use serde_json::{Value, json};

const EARTH: ObjectId = ObjectId(3);
const MOON: ObjectId = ObjectId(4);
const IO: ObjectId = ObjectId(14);
const EUROPA: ObjectId = ObjectId(15);
const GANYMEDE: ObjectId = ObjectId(16);
const CALLISTO: ObjectId = ObjectId(17);

fn t(days: f64) -> f64 {
    T0_TDB_S + days * DAY_S
}

fn norm(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

fn gm_of(world: &World, id: ObjectId) -> f64 {
    world.objects().get(id).expect("objet").properties[&PropertyKey::new("gm")].value_si
}

/// Événements `dissolve-subsystem` de simulation du journal : `(instant, charge)`.
fn all_dissolve(world: &World) -> Vec<(f64, Value)> {
    world
        .event_log()
        .iter()
        .filter(|e| e.kind.0 == "dissolve-subsystem" && e.origin == EventOrigin::Simulation)
        .map(|e| (e.epoch_tdb_s, e.payload.clone()))
        .collect()
}

/// Ce que l'interface lit comme « lune non liée » : motif `unbound` ou `hill-exit` portant une lune, qu'il y ait eu repli ou non.
fn moon_events(world: &World) -> Vec<(f64, Value)> {
    all_dissolve(world)
        .into_iter()
        .filter(|(_, p)| {
            matches!(p["motif"].as_str(), Some("unbound" | "hill-exit")) && !p["member"].is_null()
        })
        .collect()
}

/// Les notifications sans repli (`notice = true`) de la lune `moon`.
fn notices_of(world: &World, moon: ObjectId) -> Vec<(f64, Value)> {
    moon_events(world)
        .into_iter()
        .filter(|(_, p)| p["notice"] == json!(true) && p["member"] == json!(moon.0))
        .collect()
}

/// Charge de `modify-body` portant `moon` à `k` fois la vitesse de libération de `planet` (vitesse planétocentrique, direction de
/// la vitesse courante), lue à `t_e`.
fn escape_payload(world: &World, planet: ObjectId, moon: ObjectId, t_e: f64, k: f64) -> Value {
    let p = world.local_state_of(planet, t_e).expect("planète");
    let m = world.local_state_of(moon, t_e).expect("lune");
    let r: [f64; 3] = std::array::from_fn(|c| m.position_m[c] - p.position_m[c]);
    let v: [f64; 3] = std::array::from_fn(|c| m.velocity_m_per_s[c] - p.velocity_m_per_s[c]);
    let mu = gm_of(world, planet) + gm_of(world, moon);
    let v_esc = (2.0 * mu / norm(r)).sqrt();
    let velocity: Vec<f64> = (0..3)
        .map(|c| p.velocity_m_per_s[c] + k * v_esc * v[c] / norm(v))
        .collect();
    json!({ "object": moon.0, "state": { "position_m": m.position_m, "velocity_m_per_s": velocity } })
}

fn submit_modify(world: &mut World, t_e: f64, payload: Value) -> pandora_model::EventId {
    world
        .submit(EventKind("modify-body".to_owned()), t_e, payload)
        .expect("événement")
}

/// Pousse `moon` à `k` fois la vitesse de libération de `planet` à `t_e` (le monde est avancé jusque-là).
fn push_moon(world: &mut World, planet: ObjectId, moon: ObjectId, t_e: f64, k: f64) {
    world.advance_to(t_e).expect("avance jusqu'à t_e");
    let payload = escape_payload(world, planet, moon, t_e, k);
    let id = submit_modify(world, t_e, payload);
    world.advance_to(t_e).expect("jusqu'à t_e inclus");
    assert_eq!(world.event_status(id), Some(EventStatus::Applied));
}

#[test]
fn the_watched_couples_come_from_the_data() {
    let (_, ds) = real();
    let ctx = systems_context(&ds).expect("contexte").expect("systèmes");
    assert_eq!(
        ctx.free_moons,
        vec![(EARTH, MOON)],
        "Lune et Terre : NAIF 301 et 399"
    );
    let pairs = ctx.moon_pairs();
    for moon in [IO, EUROPA, GANYMEDE, CALLISTO] {
        assert!(
            pairs.contains(&(JUPITER, moon)),
            "{moon:?} autour de Jupiter"
        );
    }
    assert!(pairs.contains(&(EARTH, MOON)));
}

#[test]
fn a_moon_above_the_escape_speed_is_notified_at_the_event() {
    let mut world = product_world(true, false, 1);
    push_moon(&mut world, EARTH, MOON, t(5.0), 1.01);
    world.advance_to(t(8.0)).expect("avance après l'événement");
    let found = moon_events(&world);
    assert_eq!(found.len(), 1, "une notification : {found:?}");
    assert_eq!(found[0].0, t(5.0), "datée de t_e, pas du pas suivant");
    assert_eq!(found[0].1["system"], json!(EARTH.0));
    assert_eq!(found[0].1["member"], json!(MOON.0));
    assert_eq!(found[0].1["motif"], json!("unbound"));
    assert_eq!(
        found[0].1["notice"],
        json!(true),
        "aucun repli : la Terre n'a pas de système"
    );
    // Rien n'est replié : Jupiter garde son système, et la Lune se lit.
    assert_eq!(world.live_subsystems(pandora_model::RegionId(0)), Some(5));
    assert!(
        world
            .local_state_of(MOON, t(8.0))
            .expect("Lune")
            .position_m
            .iter()
            .all(|c| c.is_finite())
    );
}

#[test]
fn the_notification_without_the_systems_context_does_not_exist() {
    // Contrôle négatif : le monde d'un seul bloc n'a pas de contexte de systèmes, donc pas de couple observé ; la même édition ne
    // donne aucune notification. Elle vient bien de la surveillance de D137.
    let mut world = product_world(false, false, 1);
    push_moon(&mut world, EARTH, MOON, t(5.0), 1.01);
    world.advance_to(t(8.0)).expect("avance");
    assert!(moon_events(&world).is_empty(), "{:?}", moon_events(&world));
}

#[test]
fn an_unperturbed_moon_is_never_notified_in_ten_years() {
    let mut world = product_world(true, false, 1);
    world
        .advance_to(T0_TDB_S + 10.0 * JULIAN_YEAR_S)
        .expect("dix ans");
    assert!(
        all_dissolve(&world).is_empty(),
        "{:?}",
        all_dissolve(&world)
    );
}

#[test]
fn a_moon_leaving_the_hill_sphere_is_notified_by_the_step_watch() {
    // 0,99 `v_esc` : liée (eps < 0), donc rien à `t_e` ; l'apocentre (49 r) est bien au-delà de 0,5 R_H (7,5e8 m) : la Lune franchit
    // `HillExit` quelques jours plus tard, sur un pas du global (chemin du polynôme, pas de l'événement).
    let mut world = product_world(true, false, 1);
    push_moon(&mut world, EARTH, MOON, t(5.0), 0.99);
    assert!(
        moon_events(&world).is_empty(),
        "rien à t_e : la lune est liée"
    );
    world.advance_to(t(60.0)).expect("avance");
    let found = notices_of(&world, MOON);
    assert_eq!(found.len(), 1, "une sortie de Hill : {found:?}");
    assert_eq!(found[0].1["motif"], json!("hill-exit"));
    assert_eq!(found[0].1["system"], json!(EARTH.0));
    let after_s = found[0].0 - t(5.0);
    assert!(
        after_s > DAY_S && after_s < 30.0 * DAY_S,
        "franchissement {} j après l'événement",
        after_s / DAY_S
    );
}

#[test]
fn two_moons_freed_by_one_planet_edit_are_notified_each() {
    // Le GM de Jupiter est réduit à 0,4 de sa valeur : pour une orbite quasi circulaire eps = (1/2 - 0,4) mu / r > 0, les
    // quatre lunes sont libérées par le MÊME événement ; le système est replié, une notification par lune.
    let mut world = product_world(true, false, 1);
    world.advance_to(t(5.0)).expect("avance");
    let gm = gm_of(&world, JUPITER);
    let id = submit_modify(
        &mut world,
        t(5.0),
        json!({ "object": JUPITER.0, "properties": [{ "key": "gm", "value_si": 0.4 * gm, "unit": "M3PerS2" }] }),
    );
    world.advance_to(t(8.0)).expect("avance après l'événement");
    assert_eq!(world.event_status(id), Some(EventStatus::Applied));
    let found = moon_events(&world);
    let mut moons: Vec<u64> = found
        .iter()
        .map(|(_, p)| p["member"].as_u64().unwrap())
        .collect();
    moons.sort_unstable();
    assert_eq!(
        moons,
        vec![IO.0, EUROPA.0, GANYMEDE.0, CALLISTO.0],
        "une notification par lune : {found:?}"
    );
    assert!(
        found
            .iter()
            .all(|(epoch, p)| *epoch == t(5.0) && p["system"] == json!(JUPITER.0))
    );
    // Un seul repli : la première lune porte la dissolution, les trois autres sont des notifications.
    let folds = found
        .iter()
        .filter(|(_, p)| p["notice"] != json!(true))
        .count();
    assert_eq!(folds, 1, "{found:?}");
    assert_eq!(world.live_subsystems(pandora_model::RegionId(0)), Some(4));
}

#[test]
fn two_moons_freed_at_the_same_step_are_notified_each() {
    // Io et Europe à `2 v` (non liées) dès les conditions initiales : le premier pas du sous-système les libère toutes deux.
    let mut world = world_with_tweaked_systems(
        |build, ctx| {
            let jupiter = ctx.system_of_planet(JUPITER).expect("Jupiter");
            let ranks: Vec<usize> = [IO, EUROPA]
                .iter()
                .map(|m| {
                    1 + ctx.defs[jupiter]
                        .members
                        .iter()
                        .position(|x| x == m)
                        .unwrap()
                })
                .collect();
            for sb in build.systems.iter_mut().filter(|s| s.system == jupiter) {
                for rank in &ranks {
                    for c in &mut sb.rho[*rank].velocity_m_per_s {
                        *c *= 2.0;
                    }
                }
            }
        },
        1,
    );
    world.advance_to(t(10.0)).expect("avance");
    let found = moon_events(&world);
    let mut moons: Vec<u64> = found
        .iter()
        .map(|(_, p)| p["member"].as_u64().unwrap())
        .collect();
    moons.sort_unstable();
    assert_eq!(
        moons,
        vec![IO.0, EUROPA.0],
        "une notification par lune : {found:?}"
    );
    assert_eq!(found[0].0, found[1].0, "même instant");
    assert!(found.iter().all(|(_, p)| p["motif"] == json!("unbound")));
    assert!(
        found[0].0 < t(1.0),
        "au premier pas : {}",
        found[0].0 - T0_TDB_S
    );
}

/// Monde dont le système de Jupiter est replié dès le premier pas (Io à `2 v`) : Io est déjà notifiée, Jupiter et ses lunes sont
/// des corps du global.
fn dissolved_jupiter() -> World {
    e12_1d_common::shifted::world_with_fast_io(2.0, 1)
}

#[test]
fn a_former_member_freed_after_the_dissolution_is_notified() {
    let mut world = dissolved_jupiter();
    world.advance_to(t(1.0)).expect("avance");
    assert_eq!(world.live_subsystems(pandora_model::RegionId(0)), Some(4));
    let first = moon_events(&world);
    assert_eq!(first.len(), 1, "Io, par la dissolution : {first:?}");
    assert_eq!(first[0].1["member"], json!(IO.0));
    assert_ne!(first[0].1["notice"], json!(true));
    // Chemin de l'événement : Ganymède à 1,01 `v_esc`, une fois le système replié.
    push_moon(&mut world, JUPITER, GANYMEDE, t(5.0), 1.01);
    let ganymede = notices_of(&world, GANYMEDE);
    assert_eq!(ganymede.len(), 1, "{ganymede:?}");
    assert_eq!(ganymede[0].0, t(5.0));
    assert_eq!(ganymede[0].1["motif"], json!("unbound"));
    // Chemin du pas : Callisto à 0,99 `v_esc` sort de la sphère de Hill de Jupiter (0,5 R_H = 2,7e10 m).
    push_moon(&mut world, JUPITER, CALLISTO, t(6.0), 0.99);
    assert!(notices_of(&world, CALLISTO).is_empty(), "liée à t_e");
    world.advance_to(t(300.0)).expect("avance");
    let callisto = notices_of(&world, CALLISTO);
    assert_eq!(callisto.len(), 1, "{callisto:?}");
    assert_eq!(callisto[0].1["motif"], json!("hill-exit"));
    assert!(callisto[0].0 > t(6.0));
    // Les autres lunes ne notifient rien de plus.
    assert!(notices_of(&world, EUROPA).is_empty());
    assert!(notices_of(&world, IO).is_empty());
}

#[test]
fn repeated_crossings_rearm_and_notify_again() {
    let mut world = product_world(true, false, 1);
    push_moon(&mut world, EARTH, MOON, t(5.0), 1.01);
    // Redevenue liée (0,5 `v_esc`) : le critère est faux, la surveillance est réarmée sans rien notifier.
    push_moon(&mut world, EARTH, MOON, t(6.0), 0.5);
    assert_eq!(notices_of(&world, MOON).len(), 1);
    push_moon(&mut world, EARTH, MOON, t(7.0), 1.02);
    // Encore non liée à l'événement suivant, sans être redevenue liée : pas de nouvelle notification.
    push_moon(&mut world, EARTH, MOON, t(8.0), 1.5);
    world.advance_to(t(10.0)).expect("avance");
    let found = notices_of(&world, MOON);
    let epochs: Vec<f64> = found.iter().map(|(e, _)| *e).collect();
    assert_eq!(
        epochs,
        vec![t(5.0), t(7.0)],
        "deux franchissements : {found:?}"
    );
}

fn game_meta() -> GameMeta {
    GameMeta {
        app_version: "0.0.0-test".to_owned(),
        build_id: "test-build".to_owned(),
        settings: Settings {
            solar_1pn: true,
            warp_s_per_s: 86_400.0,
            paused: true,
        },
        view: None,
    }
}

fn reload(world: &World) -> World {
    let (root, ds) = real();
    let build = SolarBuild {
        root: &root,
        ds: &ds,
        test_masses: None,
        origin: solar_system_origin(),
        cfg: WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads: 1,
        },
    };
    let file = world.to_game(&game_meta()).expect("partie");
    let registries = Arc::new(pandora_content::builtin().expect("registres livrés"));
    World::from_game(registries, &build, &file, &[])
        .expect("chargement")
        .0
}

#[test]
fn the_notice_journal_survives_a_rewind_and_a_reload_bit_for_bit() {
    // Lune à 0,99 `v_esc` : notification de Hill sur un pas, après l'événement. Aucun drapeau de réarmement n'est sauvegardé : la
    // partie rechargée, avant ou après la notification, retrouve les mêmes notifications aux mêmes bits.
    let mut world = product_world(true, false, 1);
    push_moon(&mut world, EARTH, MOON, t(5.0), 0.99);
    let mut early = reload(&world); // avant la notification
    world.advance_to(t(40.0)).expect("avance");
    let direct = (hash_hex(&world), moon_events(&world));
    assert_eq!(direct.1.len(), 1, "{:?}", direct.1);
    // Retour avant l'événement puis rejeu.
    let mut back = product_world(true, false, 1);
    back.advance_to(t(5.0)).expect("avance");
    let payload = escape_payload(&back, EARTH, MOON, t(5.0), 0.99);
    submit_modify(&mut back, t(5.0), payload);
    back.advance_to(t(40.0)).expect("d'un seul tenant");
    assert_eq!(
        (hash_hex(&back), moon_events(&back)),
        direct,
        "d'un seul tenant"
    );
    world.rewind_to(t(2.0)).expect("retour");
    assert!(
        moon_events(&world).is_empty(),
        "le retour retire la conséquence"
    );
    world.advance_to(t(40.0)).expect("rejeu");
    assert_eq!((hash_hex(&world), moon_events(&world)), direct, "rejeu");
    // Rechargement avant la notification, puis avance.
    early.advance_to(t(40.0)).expect("avance du monde rechargé");
    assert_eq!(
        (hash_hex(&early), moon_events(&early)),
        direct,
        "rechargé avant"
    );
    // Rechargement après la notification : elle est déjà au journal, le monde ne la double pas.
    let mut late = reload(&world);
    late.advance_to(t(60.0)).expect("avance");
    assert_eq!(moon_events(&late), direct.1, "rechargé après");
}

// ---- Coupes dures dans le pas d'un franchissement (revue du lot 3h, M1) ----------------------------------------------------

const SUN: ObjectId = ObjectId(0);
const MARS: ObjectId = ObjectId(5);

/// Critère de § 6 du couple Terre–Lune à `at`, lu sur l'état du monde (sortie dense).
fn moon_motif_at(world: &World, at: f64) -> Option<pandora_sim::subsystem::BreakMotif> {
    let state = |id| {
        world
            .local_state_of(id, at)
            .unwrap_or_else(|| panic!("état illisible à {at}"))
    };
    let (sun, earth, moon) = (state(SUN), state(EARTH), state(MOON));
    pandora_sim::subsystem::couple_break(
        pandora_sim::subsystem::HILL_FRACTION,
        Some((sun.position_m, gm_of(world, SUN))),
        (
            earth.position_m,
            earth.velocity_m_per_s,
            gm_of(world, EARTH),
        ),
        (moon.position_m, moon.velocity_m_per_s, gm_of(world, MOON)),
    )
}

/// Monde de la Lune à 0,99 `v_esc` (événement à `t(5)`), avancé jusqu'à `t(40)` : instant `t_n` de la notification de sortie de
/// Hill, vue au pas ; puis l'instant `x` où le critère devient vrai (dichotomie sur la sortie dense, 1 ms).
fn hill_crossing() -> (f64, f64) {
    let mut world = moon_world();
    world.advance_to(t(40.0)).expect("avance");
    let found = notices_of(&world, MOON);
    assert_eq!(found.len(), 1, "{found:?}");
    let t_n = found[0].0;
    // Second monde amené à `t_n` : la sortie dense ne se relit que près de l'instant courant.
    let mut world = moon_world();
    world.advance_to(t_n).expect("jusqu'au franchissement");
    let (mut lo, mut hi) = (t_n - 3600.0, t_n);
    while moon_motif_at(&world, lo).is_some() {
        hi = lo;
        lo -= 3600.0;
    }
    println!("pas du franchissement : x dans [{lo}, {hi}], t_n = {t_n}");
    while hi - lo > 1.0e-3 {
        let mid = 0.5 * (lo + hi);
        if moon_motif_at(&world, mid).is_some() {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    (t_n, hi)
}

fn mars_radius_event(world: &mut World, at: f64) -> pandora_model::EventId {
    let radius =
        world.objects().get(MARS).expect("Mars").properties[&PropertyKey::new("radius")].value_si;
    submit_modify(
        world,
        at,
        json!({ "object": MARS.0, "properties": [{ "key": "radius", "value_si": 1.001 * radius, "unit": "M" }] }),
    )
}

/// Monde de la Lune à 0,99 `v_esc` avancé jusqu'à `t(5)` inclus, sans avoir atteint la sortie de Hill.
fn moon_world() -> World {
    let mut world = product_world(true, false, 1);
    push_moon(&mut world, EARTH, MOON, t(5.0), 0.99);
    world
}

#[test]
fn a_crossing_inside_the_step_cut_by_an_event_is_notified_at_the_cut() {
    let (t_n, x) = hill_crossing();
    // L'événement sans rapport tombe entre le franchissement `x` et la fin du pas `t_n` : la coupe vide l'anneau.
    let t_e = t_n - 1.0;
    assert!(
        x < t_e,
        "le franchissement ({x}) précède la coupe ({t_e}), pas {t_n}"
    );
    let mut world = moon_world();
    let id = mars_radius_event(&mut world, t_e);
    world.advance_to(t(40.0)).expect("avance");
    assert_eq!(world.event_status(id), Some(EventStatus::Applied));
    let found = notices_of(&world, MOON);
    assert_eq!(found.len(), 1, "une seule notification : {found:?}");
    assert_eq!(found[0].0, t_e, "datée de la coupe");
    assert_eq!(found[0].1["motif"], json!("hill-exit"));
}

#[test]
fn a_crossing_at_the_instant_of_an_event_is_notified_once() {
    let (t_n, _) = hill_crossing();
    // L'événement tombe exactement à la fin du pas du franchissement : il passe d'abord (balayage strictement avant).
    let mut world = moon_world();
    let id = mars_radius_event(&mut world, t_n);
    world.advance_to(t(40.0)).expect("avance");
    assert_eq!(world.event_status(id), Some(EventStatus::Applied));
    let found = notices_of(&world, MOON);
    assert_eq!(found.len(), 1, "une seule notification : {found:?}");
    assert_eq!(found[0].0, t_n);
}

#[test]
fn a_crossing_inside_the_step_cut_by_an_impact_is_notified_at_the_impact() {
    let (_, x) = hill_crossing();
    // Un météore visé sur Mars touche 10 min après le franchissement : la résolution du contact coupe le global au milieu du pas (de
    // plusieurs jours) qui contient le franchissement. Les masses-tests ne changent pas les pas du massif.
    let t_i = x + 600.0;
    let mut world = moon_world();
    let payload = json!({
        "object": 1_u64 << 32, "kind": "meteor", "name": "Tir", "region": 0,
        "mass_kg": 1.0e6, "radius_m": 10.0,
        "trajectory": { "frame": "aimed", "target": MARS.0, "impact_epoch_tdb_s": t_i,
            "impact_speed_m_per_s": 20.0e3, "arrival_direction": [0.0, 0.0, 1.0],
            "impact_parameter": 0.0, "azimuth_rad": 0.0 },
    });
    let spawn = world
        .submit(EventKind("spawn-body".to_owned()), t(6.0), payload)
        .expect("saisie du tir");
    world.advance_to(t(40.0)).expect("avance");
    assert_eq!(world.event_status(spawn), Some(EventStatus::Applied));
    let impacts: Vec<f64> = world
        .event_log()
        .iter()
        .filter(|e| e.kind.0 == "impact" && e.origin == EventOrigin::Simulation)
        .map(|e| e.epoch_tdb_s)
        .collect();
    assert_eq!(impacts.len(), 1, "un impact : {impacts:?}");
    assert!(
        impacts[0] > x && impacts[0] < x + 1800.0,
        "l'impact ({}) suit le franchissement ({x})",
        impacts[0]
    );
    let found = notices_of(&world, MOON);
    assert_eq!(found.len(), 1, "une seule notification : {found:?}");
    assert_eq!(found[0].0, impacts[0], "datée de la coupe de l'impact");
}

#[test]
fn removing_the_earth_gives_no_unbound_notice_and_no_panic() {
    // Décision du lot : planète retirée, aucune notification pour ses lunes du global (comme `planet-removed` des systèmes vivants).
    let mut world = product_world(true, false, 1);
    world.advance_to(t(5.0)).expect("avance");
    let id = world
        .submit(
            EventKind("remove-body".to_owned()),
            t(5.0),
            json!({ "object": EARTH.0 }),
        )
        .expect("événement");
    world.advance_to(t(60.0)).expect("avance après le retrait");
    assert_eq!(world.event_status(id), Some(EventStatus::Applied));
    assert!(moon_events(&world).is_empty(), "{:?}", moon_events(&world));
    assert!(world.local_state_of(MOON, t(60.0)).is_some());
}
