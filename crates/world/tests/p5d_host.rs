//! Lot P5d, étape S4 : commandes d'événement de l'hôte (`Submit`, `SubmitNow`, `Cancel`), rejeu par tranches
//! (ADR-0021 point 10 et preuve 9, ADR-0022 point 5).
//!
//! | Test | Critère du plan (§ S4) |
//! |---|---|
//! | `submit_now_while_running_adds_without_replay` | `SubmitNow` en marche : aucun rejeu, `t_e - t_présenté <= 32 j` |
//! | `submit_now_while_paused_lands_on_the_presented_date_and_equals_the_direct_call` | en pause : `t_e` = date présentée ; hachage = appel direct |
//! | `a_massive_event_brings_the_clock_back_to_te_within_32_days` | événement massif : horloge à `t_e`, saut <= 32 j |
//! | `a_retroactive_submit_and_a_cancel_equal_the_direct_calls` | état final par l'hôte = appels directs |
//! | `the_clock_stays_frozen_during_a_long_cancel` | `present_tdb_s()` constant pendant un `Cancel` long |
//! | `stop_during_a_ten_year_cancel_returns_within_two_slices_with_the_world_of_before` | `stop` entre deux tranches (preuve 9) |
//! | `a_submit_before_the_presented_date_is_rejected_and_the_log_is_unchanged` | `Submit` antérieur : `Rejected` |
//!
//! L'hôte est observé de l'extérieur : notices, `present_tdb_s`, `time_tdb_s`, `state_hash`, `event_log`.

mod p5a_common;
mod support;

use std::sync::Arc;
use std::time::{Duration, Instant};

use p5a_common::{
    Fixture, anchor_only, config, default_policy, kind, modify_state, new_world, t, t0, tm_ids,
};
use pandora_events::EventEnvelope;
use pandora_model::galactic::solar_system_origin;
use pandora_model::{EventId, Fidelity, ObjectId, PropertyKey};
use pandora_sim::constants::DAY_S;
use pandora_world::host::{HostCommand, HostHandle, HostNotice, spawn};
use pandora_world::{SolarBuild, World};
use serde_json::{Value, json};

const JUPITER: ObjectId = ObjectId(6);
/// 128 j par seconde réelle : l'avance de production atteint le plafond de 32 j.
const WARP_S_PER_S: f64 = 128.0 * DAY_S;
const MAX_LEAD_S: f64 = 32.0 * DAY_S;
const TIMEOUT: Duration = Duration::from_secs(120);

fn start(world: World) -> HostHandle {
    let fx = Fixture::load();
    spawn(world, fx.root, Arc::new(fx.ds)).expect("hôte")
}

/// Accumule les notices jusqu'à ce que `pred` soit vraie ; panique après `TIMEOUT`.
fn wait_for(host: &HostHandle, seen: &mut Vec<HostNotice>, pred: &dyn Fn(&HostNotice) -> bool) {
    let begun = Instant::now();
    while begun.elapsed() < TIMEOUT {
        seen.extend(host.notices());
        if seen.iter().any(pred) {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("notice attendue absente : {seen:?}");
}

fn is_progress_end(n: &HostNotice) -> bool {
    matches!(n, HostNotice::Progress { replay_fraction } if *replay_fraction == 1.0)
}

fn rejected_key(seen: &[HostNotice]) -> Option<String> {
    seen.iter().find_map(|n| match n {
        HostNotice::Rejected { key, .. } => Some(key.0.to_string()),
        _ => None,
    })
}

fn lead_s(host: &HostHandle) -> f64 {
    host.time_tdb_s() - host.present_tdb_s().0
}

/// Fait courir l'horloge jusqu'à ce que le monde ait au moins `wait_gap_s` d'avance sur la date présentée.
fn run_until_ahead(host: &HostHandle, wait_gap_s: f64) {
    host.send(HostCommand::SetWarp(WARP_S_PER_S)).unwrap();
    let begun = Instant::now();
    while lead_s(host) < wait_gap_s {
        assert!(begun.elapsed() < TIMEOUT, "le monde n'avance pas");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Met en pause et attend que l'horloge et le monde soient stables ; rend (date présentée, instant du monde).
fn settled_pause(host: &HostHandle) -> (f64, f64) {
    host.send(HostCommand::Pause(true)).unwrap();
    let mut last = (f64::NAN, f64::NAN);
    loop {
        std::thread::sleep(Duration::from_millis(40));
        let now = (host.present_tdb_s().0, host.time_tdb_s());
        if now == last {
            return now;
        }
        last = now;
    }
}

/// Pause avec un monde en avance d'au moins `min_gap_s` sur l'image figée (réessaie si la pause tombe trop tard).
fn paused_ahead(host: &HostHandle, min_gap_s: f64) -> (f64, f64) {
    for _ in 0..10 {
        run_until_ahead(host, 4.0 * min_gap_s);
        let (present, world) = settled_pause(host);
        if world - present >= min_gap_s {
            return (present, world);
        }
        host.send(HostCommand::Pause(false)).unwrap();
    }
    panic!("impossible d'obtenir un monde en avance sur l'image figée");
}

fn log_of(host: &HostHandle) -> Vec<EventEnvelope> {
    host.event_log().iter().cloned().collect()
}

fn set_gm_payload(w: &World, id: ObjectId, factor: f64) -> Value {
    let gm = w.objects().get(id).unwrap().properties[&PropertyKey::new("gm")].value_si;
    json!({ "object": id.0, "properties": [{ "key": "gm", "value_si": factor * gm, "unit": "M3PerS2" }] })
}

fn world_for_host() -> World {
    new_world(&Fixture::load(), 2, default_policy())
}

#[test]
fn submit_now_while_running_adds_without_replay() {
    let w = world_for_host();
    let tm = tm_ids(&w);
    let host = start(w);
    run_until_ahead(&host, 8.0 * DAY_S);
    let before = host.snapshot_stats();
    host.send(HostCommand::SubmitNow {
        kind: kind("modify-body"),
        payload: modify_state(tm[0], 0.0),
    })
    .unwrap();
    let mut seen = Vec::new();
    wait_for(&host, &mut seen, &|n| {
        matches!(n, HostNotice::EventApplied(_))
    });
    let (present_after, _) = host.present_tdb_s();
    let log = log_of(&host);
    assert_eq!(log.len(), 1, "un événement au journal");
    let t_e = log[0].epoch_tdb_s;
    assert!(
        t_e - present_after <= MAX_LEAD_S,
        "t_e - présenté = {} j",
        (t_e - present_after) / DAY_S
    );
    assert!(
        t_e >= t(0.0) + 8.0 * DAY_S - 1.0,
        "t_e = instant du monde, en avance"
    );
    assert!(rejected_key(&seen).is_none(), "{seen:?}");
    assert!(
        !seen
            .iter()
            .any(|n| matches!(n, HostNotice::Progress { .. })),
        "aucun rejeu annoncé : {seen:?}"
    );
    let after = host.snapshot_stats();
    assert_eq!(before.last_replay_wall_s, 0.0);
    assert_eq!(after.last_replay_wall_s, 0.0, "aucun rejeu mesuré");
    assert_eq!(
        after.count_by_class[0], before.count_by_class[0],
        "ancre intacte"
    );
    host.stop().unwrap();
}

#[test]
fn submit_now_while_paused_lands_on_the_presented_date_and_equals_the_direct_call() {
    let fx = Fixture::load();
    let w = new_world(&fx, 2, default_policy());
    let tm = tm_ids(&w);
    let payload = modify_state(tm[0], 1.0);
    let host = start(w);
    let (present, world_time) = paused_ahead(&host, 3.0 * DAY_S);
    assert!(world_time > present);
    host.send(HostCommand::SubmitNow {
        kind: kind("modify-body"),
        payload: payload.clone(),
    })
    .unwrap();
    let mut seen = Vec::new();
    wait_for(&host, &mut seen, &is_progress_end);
    assert!(rejected_key(&seen).is_none(), "{seen:?}");
    let log = log_of(&host);
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].epoch_tdb_s, present, "t_e = date présentée exacte");
    assert_eq!(host.present_tdb_s().0, present, "image figée à la reprise");
    assert_eq!(
        host.time_tdb_s(),
        world_time,
        "le monde retrouve son instant"
    );
    assert!(
        seen.iter()
            .any(|n| matches!(n, HostNotice::EventApplied(_))),
        "{seen:?}"
    );
    let mut direct = new_world(&fx, 2, default_policy());
    direct
        .submit(kind("modify-body"), present, payload)
        .unwrap();
    direct.advance_to(world_time).unwrap();
    assert_eq!(
        host.state_hash(),
        direct.state_hash(),
        "hôte = appel direct"
    );
    host.stop().unwrap();
}

/// Partie neuve, sautée ou chargée puis laissée en pause : le monde est exactement à la date présentée, sans avance.
/// L'événement s'applique quand même tout de suite (E2.1 : créer un astre en pause, le voir).
#[test]
fn submit_now_while_paused_without_lead_is_applied_at_once() {
    let fx = Fixture::load();
    let w = new_world(&fx, 2, default_policy());
    let tm = tm_ids(&w);
    let payload = modify_state(tm[0], 1.0);
    let host = start(w);
    host.send(HostCommand::Pause(true)).unwrap();
    host.send(HostCommand::Jump(t(1.0))).unwrap();
    let begun = Instant::now();
    while host.time_tdb_s() != t(1.0) || host.present_tdb_s().0 != t(1.0) {
        assert!(begun.elapsed() < TIMEOUT, "saut");
        std::thread::sleep(Duration::from_millis(5));
    }
    host.send(HostCommand::SubmitNow {
        kind: kind("modify-body"),
        payload: payload.clone(),
    })
    .unwrap();
    let mut seen = Vec::new();
    wait_for(&host, &mut seen, &|n| {
        matches!(n, HostNotice::EventApplied(_))
    });
    assert!(rejected_key(&seen).is_none(), "{seen:?}");
    assert_eq!(host.present_tdb_s().0, t(1.0), "date figée");
    assert_eq!(host.time_tdb_s(), t(1.0), "le monde n'avance pas");
    assert!(host.clock().is_paused());
    let mut direct = new_world(&fx, 2, default_policy());
    direct.jump_to(&fx.root, &fx.ds, t(1.0)).unwrap();
    direct.submit(kind("modify-body"), t(1.0), payload).unwrap();
    direct.advance_to(t(1.0)).unwrap();
    assert_eq!(host.state_hash(), direct.state_hash());
    host.stop().unwrap();
}

#[test]
fn a_massive_event_brings_the_clock_back_to_te_within_32_days() {
    // Scène d'E1.1 (14 corps) : l'horloge revient exactement à `t_e` (premier instant lisible = `t_e`).
    massive_event_clock(&Fixture::load_e11(), true);
}

/// Les 26 corps (lot 1a d'E1.2) : l'horloge revient à `t_e` ou, si le premier instant lisible après l'événement massif
/// est plus tard (`resume_clock`), à cet instant, jamais au-delà du monde ni à plus de 32 j de la date présentée.
/// Le premier instant lisible est le début du plus ancien bloc de masses-tests gardé : à 26 corps la grille de `dt_max`
/// varie d'un jour à l'autre (D61, suivi M2), il tombe de 0 à 8 j après `t_e` selon la date (balayage déterministe, aucune
/// course de l'hôte : même date, même résultat) ; à 14 corps `dt_max` = 32 j et l'écart est toujours nul.
#[test]
fn a_massive_event_at_26_bodies_resumes_the_clock_within_the_adr_0022_bound() {
    massive_event_clock(&Fixture::load(), false);
}

fn massive_event_clock(fx: &Fixture, exactly_te: bool) {
    let w = new_world(fx, 2, default_policy());
    let payload = set_gm_payload(&w, JUPITER, 0.9);
    let host = start(w);
    let (present, world_time) = paused_ahead(&host, 4.0 * DAY_S);
    let t_e = present + 0.75 * (world_time - present);
    host.send(HostCommand::Submit {
        kind: kind("modify-body"),
        epoch_tdb_s: t_e,
        payload,
    })
    .unwrap();
    let mut seen = Vec::new();
    wait_for(&host, &mut seen, &is_progress_end);
    assert!(rejected_key(&seen).is_none(), "{seen:?}");
    let (after, _) = host.present_tdb_s();
    if exactly_te {
        assert!(
            (after - t_e).abs() < 1.0e-6,
            "horloge à t_e : {after} / {t_e}"
        );
    } else {
        assert!(
            after >= t_e - 1.0e-6 && after <= world_time,
            "horloge entre t_e et le monde : {after} / {t_e} / {world_time}"
        );
    }
    assert!(
        after - present <= MAX_LEAD_S,
        "saut {} j",
        (after - present) / DAY_S
    );
    assert!(
        after > present,
        "saut vers l'avant, vers le premier instant lisible"
    );
    assert_eq!(host.time_tdb_s(), world_time);
    host.stop().unwrap();
}

/// Monde du produit (registres livrés : `set-fidelity` y est connu).
/// Les 26 corps (lot 1d d'E1.2) : le niveau analytique d'un membre est celui de § 8.
fn real_world_for_host() -> World {
    let fx = Fixture::load();
    let build = SolarBuild {
        root: &fx.root,
        ds: &fx.ds,
        test_masses: Some(Arc::clone(&fx.index)),
        origin: solar_system_origin(),
        cfg: config(2, default_policy()),
    };
    World::new_solar(
        Arc::new(pandora_content::builtin().expect("registres")),
        &build,
        t0(),
        &mut |_| {},
    )
    .expect("monde")
}

#[test]
fn a_level_change_to_analytic_or_frozen_is_not_read_before_te_by_the_host_paths() {
    for level in [Fidelity::Analytic, Fidelity::Frozen] {
        let host = start(real_world_for_host());
        let (present, world_time) = paused_ahead(&host, 4.0 * DAY_S);
        let t_e = present + 0.75 * (world_time - present);
        host.send(HostCommand::Submit {
            kind: kind("set-fidelity"),
            epoch_tdb_s: t_e,
            payload: json!({ "region": 0, "level": serde_json::to_value(level).unwrap() }),
        })
        .unwrap();
        let mut seen = Vec::new();
        wait_for(&host, &mut seen, &is_progress_end);
        assert!(rejected_key(&seen).is_none(), "{level:?} : {seen:?}");
        let (after, _) = host.present_tdb_s();
        assert!(
            (after - t_e).abs() < 1.0e-6,
            "{level:?} : horloge à t_e : {after} / {t_e}"
        );
        // Présentateur et cache de secours à une date antérieure à `t_e` : image non exacte, pas d'extrapolation.
        let mut frame = pandora_world::FrameState {
            t_tdb_s: 0.0,
            objects: Vec::new(),
            test_mass_positions: Vec::new(),
            fidelity_by_region: Vec::new(),
        };
        let exact = host.latest_into(t_e - DAY_S, &mut frame);
        assert!(!exact, "{level:?} : image avant t_e déclarée exacte");
        assert_eq!(
            frame.t_tdb_s,
            host.time_tdb_s(),
            "{level:?} : image de repli"
        );
        assert!(
            host.latest_into(t_e, &mut frame),
            "{level:?} : lisible dès t_e"
        );
        assert_eq!(frame.t_tdb_s, t_e);
        std::thread::sleep(Duration::from_millis(250)); // laisse passer un rafraîchissement du cache de secours
        seen.extend(host.notices());
        assert!(
            !seen.iter().any(|n| matches!(n, HostNotice::Fatal { .. })),
            "{level:?} : {seen:?}"
        );
        host.stop().unwrap();
    }
}

#[test]
fn a_retroactive_submit_and_a_cancel_equal_the_direct_calls() {
    let fx = Fixture::load();
    let w = new_world(&fx, 2, default_policy());
    let tm = tm_ids(&w);
    let host = start(w);
    let (present, world_time) = paused_ahead(&host, 4.0 * DAY_S);
    let t_e = present + 0.5 * (world_time - present);
    let payload = modify_state(tm[1], 0.5);
    host.send(HostCommand::Submit {
        kind: kind("modify-body"),
        epoch_tdb_s: t_e,
        payload: payload.clone(),
    })
    .unwrap();
    let mut seen = Vec::new();
    wait_for(&host, &mut seen, &is_progress_end);
    assert!(rejected_key(&seen).is_none(), "{seen:?}");
    let mut direct = new_world(&fx, 2, default_policy());
    let id = direct.submit(kind("modify-body"), t_e, payload).unwrap();
    direct.advance_to(world_time).unwrap();
    assert_eq!(
        host.state_hash(),
        direct.state_hash(),
        "Submit : hôte = direct"
    );
    assert_eq!(
        log_of(&host).iter().map(|e| e.id).collect::<Vec<_>>(),
        vec![id]
    );

    host.send(HostCommand::Cancel(id)).unwrap();
    let mut seen = Vec::new();
    wait_for(&host, &mut seen, &is_progress_end);
    assert!(rejected_key(&seen).is_none(), "{seen:?}");
    direct.cancel(id).unwrap();
    assert_eq!(
        host.state_hash(),
        direct.state_hash(),
        "Cancel : hôte = direct"
    );
    assert!(host.event_log().is_empty());
    host.stop().unwrap();
}

/// Monde de `days` jours avec un événement à +1 j, politique « ancre seule » : un `Cancel` rejoue tout depuis l'ancre.
fn world_with_one_event(days: f64) -> (World, EventId) {
    let fx = Fixture::load();
    let mut w = new_world(&fx, 2, anchor_only());
    let tm = tm_ids(&w);
    let id = w
        .submit(kind("modify-body"), t(1.0), modify_state(tm[0], 0.0))
        .unwrap();
    w.advance_to(t(days)).unwrap();
    (w, id)
}

#[test]
fn the_clock_stays_frozen_during_a_long_cancel() {
    // Rejeu long (dix ans) : assez de tranches pour que plusieurs échantillons tombent dedans, même sous charge.
    let (w, id) = world_with_one_event(3_650.0);
    let host = start(w);
    // Environ 0,12 j simulés par seconde murale : une horloge non figée bougerait de plusieurs milliers de secondes.
    host.send(HostCommand::SetWarp(1.0e4)).unwrap();
    host.send(HostCommand::Cancel(id)).unwrap();
    let mut seen = Vec::new();
    let mut samples: Vec<f64> = Vec::new();
    let begun = Instant::now();
    loop {
        assert!(begun.elapsed() < TIMEOUT, "rejeu sans fin : {seen:?}");
        seen.extend(host.notices());
        if seen.iter().any(is_progress_end) {
            break;
        }
        if seen.iter().any(
            |n| matches!(n, HostNotice::Progress { replay_fraction } if *replay_fraction == 0.0),
        ) {
            samples.push(host.present_tdb_s().0);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    // L'échantillon de la dernière itération peut suivre la reprise de l'horloge : on l'écarte. On échantillonne
    // jusqu'à la fin du rejeu (pas de durée ni de nombre fixés) ; il en faut au moins deux pendant le rejeu, sinon
    // l'égalité ci-dessous serait vraie d'office.
    samples.pop();
    assert!(
        samples.len() >= 2,
        "moins de deux échantillons pendant le rejeu : {seen:?}"
    );
    assert!(
        samples.iter().all(|s| *s == samples[0]),
        "date présentée mouvante pendant le rejeu : {samples:?}"
    );
    assert!(rejected_key(&seen).is_none(), "{seen:?}");
    assert!(host.event_log().is_empty());
    host.stop().unwrap();
}

/// Durée murale la plus longue d'une tranche de 32 j sur un monde neuf (dix tranches). Mesure indicative : la borne du
/// test d'arrêt est large et le test s'exécute seul (`.config/nextest.toml`).
fn slowest_slice_s() -> f64 {
    let mut w = new_world(&Fixture::load(), 2, anchor_only());
    let mut worst = 0.0_f64;
    for k in 1..=10 {
        let begun = Instant::now();
        w.advance_to(t(32.0 * f64::from(k))).unwrap();
        worst = worst.max(begun.elapsed().as_secs_f64());
    }
    worst
}

#[test]
fn stop_during_a_ten_year_cancel_returns_within_two_slices_with_the_world_of_before() {
    let slice_s = slowest_slice_s();
    let (w, id) = world_with_one_event(3_650.0);
    let mut host = start(w);
    // L'hôte démarre à 1 s/s : le monde peut avancer avant que la pause soit traitée (0,25 s vue au lot 4f, machine chargée).
    // « Le monde d'avant » se lit donc une fois la pause posée.
    settled_pause(&host);
    let hash = host.state_hash();
    let time = host.time_tdb_s();
    let log = host.event_log();
    host.send(HostCommand::Cancel(id)).unwrap();
    let mut seen = Vec::new();
    wait_for(
        &host,
        &mut seen,
        &|n| matches!(n, HostNotice::Progress { replay_fraction } if *replay_fraction > 0.0 && *replay_fraction < 1.0),
    );
    let begun = Instant::now();
    host.shutdown().unwrap();
    let elapsed_s = begun.elapsed().as_secs_f64();
    // Borne large : l'arrêt se joue entre deux tranches (3 tranches et 250 ms de marge d'ordonnancement), alors qu'un
    // rejeu complet de dix ans en dure plus de cent. La preuve de l'arrêt est la notice `world-replay-stopped` et le
    // monde et le journal d'avant, ci-dessous.
    assert!(
        elapsed_s <= 3.0 * slice_s + 0.25,
        "stop a mis {elapsed_s} s, tranche {slice_s} s"
    );
    seen.extend(host.notices());
    assert!(
        !seen.iter().any(is_progress_end) || rejected_key(&seen).is_some(),
        "{seen:?}"
    );
    assert_eq!(
        rejected_key(&seen).as_deref(),
        Some("world-replay-stopped"),
        "{seen:?}"
    );
    assert_eq!(host.time_tdb_s(), time, "instant du monde d'avant");
    assert_eq!(host.state_hash(), hash, "monde d'avant (ADR-0021 preuve 9)");
    assert_eq!(host.event_log(), log, "journal d'avant");
}

#[test]
fn a_submit_before_the_presented_date_is_rejected_and_the_log_is_unchanged() {
    let fx = Fixture::load();
    let mut w = new_world(&fx, 2, default_policy());
    let tm = tm_ids(&w);
    w.advance_to(t(20.0)).unwrap();
    let host = start(w);
    host.send(HostCommand::Pause(true)).unwrap();
    let (present, _) = settled_pause(&host);
    let hash = host.state_hash();
    host.send(HostCommand::Submit {
        kind: kind("modify-body"),
        epoch_tdb_s: present - DAY_S,
        payload: modify_state(tm[0], 0.0),
    })
    .unwrap();
    let mut seen = Vec::new();
    wait_for(&host, &mut seen, &|n| {
        matches!(n, HostNotice::Rejected { .. })
    });
    assert_eq!(
        rejected_key(&seen).as_deref(),
        Some("world-event-before-present")
    );
    assert!(host.event_log().is_empty(), "journal inchangé");
    assert_eq!(host.state_hash(), hash, "monde inchangé");
    assert!(
        !seen
            .iter()
            .any(|n| matches!(n, HostNotice::Progress { .. })),
        "un refus n'annonce aucune progression"
    );
    host.stop().unwrap();
}
