//! Lot A2a d'E2.2a, part moteur de CA-230 et CA-229 sur le monde du produit : déclencheurs, rapport à la demande, notices
//! de l'hôte, rechargement, et lecture seule (hachages inchangés, mêmes rapports à 1 et 6 fils).
//!
//! La supernova et la rupture sont des événements d'ESSAI (`test-supernova`, `test-disruption`) : les vrais arrivent aux
//! lots A3 et A4.

mod p8b_common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use p8b_common::{Env, kind, t0};
use pandora_content::system_report::expected_cause;
use pandora_data::load;
use pandora_events::{
    BodyFate, Change, EventContext, EventError, EventKind, EventOutcome, EventRegistry, EventType,
    Motion, Registries, Remnant, Report, SystemCause, SystemMarks, SystemReport, Verdict,
    VerdictNote,
};
use pandora_model::{ObjectId, PropertyKey, Provenance, Quantity, Unit};
use pandora_sim::constants::DAY_S;
use pandora_world::host::{HostCommand, HostHandle, HostNotice, spawn};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{AdvanceReport, World};
use serde_json::{Value, json};

const SUN: ObjectId = ObjectId(0);
const MERCURY: ObjectId = ObjectId(1);
const EARTH: ObjectId = ObjectId(3);
const MOON: ObjectId = ObjectId(4);
const TIMEOUT: Duration = Duration::from_secs(120);

/// `test-supernova` : `{ "gm_m3_per_s2": x }` (le Soleil perd sa masse) ou `{}` (détruit sans reste).
struct TestSupernova;
/// `test-disruption` : `{ "object": id, "radius_m": r }`.
struct TestDisruption;

fn change_of(id: ObjectId, key: &str, value_si: f64, unit: Unit, ctx: &EventContext<'_>) -> Change {
    Change::SetProperty {
        id,
        key: PropertyKey::new(key),
        quantity: Quantity {
            value_si,
            unit,
            provenance: Provenance::Created { event: ctx.event },
        },
    }
}

macro_rules! test_event {
    ($ty:ty, $kind:literal, $apply:expr, $marks:expr) => {
        impl EventType for $ty {
            fn kind(&self) -> EventKind {
                EventKind($kind.to_owned())
            }
            fn schema_version(&self) -> u32 {
                1
            }
            fn validate(&self, _: &Value, _: &EventContext<'_>) -> Result<(), EventError> {
                Ok(())
            }
            fn apply(
                &self,
                payload: &Value,
                ctx: &EventContext<'_>,
            ) -> Result<EventOutcome, EventError> {
                #[allow(clippy::redundant_closure_call)]
                let changes = $apply(payload, ctx);
                Ok(EventOutcome {
                    changes,
                    report: None,
                })
            }
            fn migrate(&self, _: u32, payload: Value) -> Result<Value, EventError> {
                Ok(payload)
            }
            fn created_object_ids(&self, _: &Value) -> Vec<u64> {
                Vec::new()
            }
            fn system_marks(&self, payload: &Value, _: &EventContext<'_>) -> SystemMarks {
                #[allow(clippy::redundant_closure_call)]
                $marks(payload)
            }
        }
    };
}

test_event!(
    TestSupernova,
    "test-supernova",
    |p: &Value, ctx: &EventContext<'_>| match p["gm_m3_per_s2"].as_f64() {
        Some(gm) => vec![change_of(SUN, "gm", gm, Unit::M3PerS2, ctx)],
        None => vec![Change::RemoveObject { id: SUN }],
    },
    |p: &Value| SystemMarks {
        cause: Some(SystemCause::Supernova),
        fates: vec![(
            SUN,
            if p["gm_m3_per_s2"].is_f64() {
                BodyFate::Remnant(Remnant::NeutronStar)
            } else {
                BodyFate::Destroyed
            },
        )],
    }
);

test_event!(
    TestDisruption,
    "test-disruption",
    |p: &Value, ctx: &EventContext<'_>| vec![change_of(
        ObjectId(p["object"].as_u64().expect("cible")),
        "radius",
        p["radius_m"].as_f64().expect("rayon"),
        Unit::M,
        ctx
    )],
    |p: &Value| SystemMarks {
        cause: Some(SystemCause::Disruption),
        fates: vec![(
            ObjectId(p["object"].as_u64().expect("cible")),
            BodyFate::Disrupted
        )],
    }
);

fn with_tests(events: EventRegistry) -> EventRegistry {
    events
        .register(Arc::new(TestSupernova))
        .and_then(|r| r.register(Arc::new(TestDisruption)))
        .expect("registre")
}

fn registries() -> Arc<Registries> {
    let mut reg = pandora_content::builtin().expect("registres");
    reg.events = with_tests(reg.events);
    Arc::new(reg)
}

/// Les mêmes types d'essai sans calcul de rapport.
fn silent_registries() -> Arc<Registries> {
    let categories = pandora_content::builtin().expect("registres").categories;
    Arc::new(Registries {
        categories,
        events: with_tests(EventRegistry::new()),
    })
}

fn world(env: &Env, reg: Arc<Registries>, threads: usize) -> World {
    World::new_solar(
        reg,
        &env.build(threads, SnapshotPolicy::default()),
        t0(),
        &mut |_| {},
    )
    .expect("monde")
}

fn te() -> f64 {
    t0() + DAY_S
}

/// Saisit à `te()` et avance de deux jours ; rend le rapport d'avance.
fn run(w: &mut World, events: &[(&str, Value)]) -> AdvanceReport {
    for (name, payload) in events {
        w.submit(kind(name), te(), payload.clone())
            .unwrap_or_else(|e| panic!("saisie {name} : {e:?}"));
    }
    let out = w.advance_to(t0() + 2.0 * DAY_S).expect("avance");
    assert!(out.skipped.is_empty(), "{:?}", out.skipped);
    out
}

fn tables(reports: &[(pandora_model::EventId, Report)]) -> Vec<Arc<SystemReport>> {
    reports
        .iter()
        .filter_map(|(_, r)| r.system.clone())
        .collect()
}

fn verdict_of(report: &SystemReport, id: ObjectId) -> (Verdict, Option<VerdictNote>) {
    let row = report
        .bodies
        .iter()
        .find(|b| b.body.id == id)
        .unwrap_or_else(|| panic!("ligne {id:?}"));
    (row.verdict, row.note)
}

fn sun_gm(w: &World) -> f64 {
    w.objects().get(SUN).expect("Soleil").properties[&PropertyKey::new("gm")].value_si
}

#[test]
fn ca230_a_supernova_gives_one_report_read_from_the_states_at_both_instants() {
    let env = Env::load();
    let probe = {
        let mut w = world(&env, registries(), 1);
        w.advance_to(te()).expect("avance");
        w
    };
    let payload = json!({ "gm_m3_per_s2": 0.3 * sun_gm(&probe) });
    let events = [("test-supernova", payload)];

    let mut silent = world(&env, silent_registries(), 1);
    assert!(
        run(&mut silent, &events)
            .reports
            .iter()
            .all(|(_, r)| r.system.is_none())
    );

    let mut produced = Vec::new();
    for threads in [1, 6] {
        let mut w = world(&env, registries(), threads);
        let out = run(&mut w, &events);
        assert_eq!(
            w.state_hash(),
            silent.state_hash(),
            "lecture seule, {threads} fils"
        );
        assert_eq!(out.reports.len(), 1, "un événement, un rapport");
        produced.push(tables(&out.reports).remove(0));
    }
    assert_eq!(produced[0], produced[1], "1 et 6 fils");

    let report = &produced[0];
    assert_eq!(report.cause, SystemCause::Supernova);
    assert_eq!((report.from_tdb_s, report.to_tdb_s), (te(), te()));
    assert_eq!(report.subjects[0].id, SUN);
    assert_eq!(verdict_of(report, SUN), (Verdict::Present, None));
    assert_eq!(verdict_of(report, EARTH), (Verdict::Released, None));
    assert_eq!(
        verdict_of(report, MOON),
        (Verdict::Released, Some(VerdictNote::ReleasedWithPlanet))
    );
    // 18 astéroïdes de l'échantillon, Pallas et Vesta (catégorie astéroïde) : comptés, jamais listés.
    assert_eq!(
        report.counted.values().sum::<u32>(),
        20,
        "{:?}",
        report.counted
    );

    // CA-229 : depuis les états du monde à t_e, masse d'avant puis d'après.
    let at = |id| probe.local_state_of(id, te()).expect("état");
    let (p, s) = (at(MERCURY), at(SUN));
    let square = |a: [f64; 3], b: [f64; 3]| {
        let d: [f64; 3] = std::array::from_fn(|k| a[k] - b[k]);
        d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
    };
    let distance = square(p.position_m, s.position_m).sqrt();
    let v2 = square(p.velocity_m_per_s, s.velocity_m_per_s);
    let mercury =
        probe.objects().get(MERCURY).expect("Mercure").properties[&PropertyKey::new("gm")].value_si;
    let row = report
        .bodies
        .iter()
        .find(|b| b.body.id == MERCURY)
        .expect("Mercure");
    let close = |got: f64, want: f64| {
        assert!(
            ((got - want) / want).abs() <= 1.0e-12,
            "{got} / {want} (TOL-96 (b))"
        );
    };
    let before = row.before.as_ref().expect("avant");
    close(before.distance_m.expect("distance"), distance);
    let mu = sun_gm(&probe) + mercury;
    match &before.motion {
        Motion::Bound(e) => close(e.semi_major_axis_m, 1.0 / (2.0 / distance - v2 / mu)),
        other => panic!("{other:?}"),
    }
    let after = row.after.as_ref().expect("après");
    close(after.distance_m.expect("distance"), distance);
    let mu = 0.3 * sun_gm(&probe) + mercury;
    match &after.motion {
        Motion::Unbound { v_inf_m_per_s } => {
            close(*v_inf_m_per_s, (v2 - 2.0 * mu / distance).sqrt())
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn ca230_disruption_star_added_and_star_removed_each_give_one_report() {
    let env = Env::load();
    let mut w = world(&env, registries(), 2);
    let out = run(
        &mut w,
        &[("test-disruption", json!({ "object": 5, "radius_m": 2.0e6 }))],
    );
    let got = tables(&out.reports);
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].cause, SystemCause::Disruption);
    assert_eq!(verdict_of(&got[0], ObjectId(5)).0, Verdict::Disrupted);

    // Un astre retiré qui n'est pas une étoile : aucun rapport.
    let mut w = world(&env, registries(), 2);
    let out = run(&mut w, &[("remove-body", json!({ "object": MERCURY.0 }))]);
    assert!(tables(&out.reports).is_empty());

    // Étoile créée autour du Soleil, puis système isolé : un rapport chacun, avec le rapport d'apparition.
    let star = json!({ "object": 4294967296_u64, "region": 0, "name": "B", "body": "star", "mass_solar": 0.5,
        "trajectory": { "frame": "barycentric",
            "state": { "position_m": [3.0e14, 0.0, 0.0], "velocity_m_per_s": [0.0, 500.0, 0.0] } } });
    let mut w = world(&env, registries(), 2);
    let out = run(&mut w, &[("create-body", star)]);
    assert_eq!(out.reports.len(), 1);
    let report = &out.reports[0].1;
    assert_eq!(
        report.title.0, "event-report-spawn",
        "le titre d'apparition reste"
    );
    let table = report.system.as_ref().expect("tableau");
    assert_eq!(table.cause, SystemCause::StarAdded);
    assert_eq!(table.subjects.len(), 1);
    let new = table
        .bodies
        .iter()
        .find(|b| b.body.name == "B")
        .expect("ligne B");
    assert!(new.before.is_none() && new.after.is_some());

    let mut w = world(&env, registries(), 2);
    let out = run(
        &mut w,
        &[(
            "create-system",
            json!({ "name": "Ailleurs", "mass_solar": 1.0 }),
        )],
    );
    let got = tables(&out.reports);
    assert_eq!(got.len(), 1, "{:?}", out.reports);
    assert_eq!(got[0].cause, SystemCause::StarAdded);
    assert!(
        got[0].bodies.iter().all(|b| b.region.0 != 0),
        "seule la région neuve"
    );

    let mut w = world(&env, registries(), 2);
    let out = run(&mut w, &[("remove-body", json!({ "object": SUN.0 }))]);
    let got = tables(&out.reports);
    assert_eq!(out.reports.len(), 1);
    assert_eq!(out.reports[0].1.title.0, "event-report-system");
    assert_eq!(got[0].cause, SystemCause::StarRemoved);
    assert_eq!(verdict_of(&got[0], SUN).0, Verdict::Removed);
    assert_eq!(verdict_of(&got[0], EARTH).0, Verdict::Released);

    // Destruction sans reste.
    let mut w = world(&env, registries(), 2);
    let out = run(&mut w, &[("test-supernova", json!({}))]);
    assert_eq!(
        verdict_of(&tables(&out.reports)[0], SUN).0,
        Verdict::Destroyed
    );
}

#[test]
fn ca230_the_report_on_demand_compares_the_start_to_the_displayed_instant() {
    let env = Env::load();
    let mut w = world(&env, registries(), 2);
    let start = w.system_report(t0()).expect("rapport au départ");
    assert_eq!(start.cause, SystemCause::OnDemand);
    assert!(
        start
            .bodies
            .iter()
            .all(|b| b.verdict == Verdict::Present && b.before == b.after)
    );
    // Règle « autour de quoi tourne un corps » sur le vrai ciel : planètes autour du Soleil, lunes autour de leur
    // planète.
    for row in &start.bodies {
        let host = &row.after.as_ref().expect("valeurs").host;
        match row.category.0.as_str() {
            "star" => assert!(host.is_empty()),
            "moon" => assert!(host.len() == 1 && host[0].id != SUN, "{}", row.body.name),
            _ => assert!(host.len() == 1 && host[0].id == SUN, "{}", row.body.name),
        }
    }
    run(&mut w, &[("remove-body", json!({ "object": MERCURY.0 }))]);
    let hash = w.state_hash();
    let t = w.time_tdb_s();
    let report = w.system_report(t).expect("rapport");
    assert_eq!(w.state_hash(), hash);
    assert_eq!((report.from_tdb_s, report.to_tdb_s), (t0(), t));
    assert_eq!(verdict_of(&report, MERCURY).0, Verdict::Removed);
    assert_eq!(verdict_of(&report, EARTH), (Verdict::Present, None));
    assert!(report.subjects.is_empty());
    // Instant affiché avant l'événement déjà appliqué : le rapport va jusqu'à l'événement et le dit.
    let early = w.system_report(t0()).expect("rapport");
    assert_eq!(early.to_tdb_s, te());
}

fn wait_for(host: &HostHandle, seen: &mut Vec<HostNotice>, pred: impl Fn(&[HostNotice]) -> bool) {
    let begun = Instant::now();
    loop {
        seen.extend(host.notices());
        if pred(seen) {
            return;
        }
        assert!(begun.elapsed() < TIMEOUT, "attente : {seen:?}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn on_demand(host: &HostHandle) -> Arc<SystemReport> {
    host.send(HostCommand::SystemReport).unwrap();
    let mut seen = Vec::new();
    wait_for(host, &mut seen, |n| {
        n.iter().any(|x| matches!(x, HostNotice::SystemReport(_)))
    });
    seen.into_iter()
        .find_map(|n| match n {
            HostNotice::SystemReport(r) => Some(r),
            _ => None,
        })
        .expect("notice")
}

#[test]
fn ca230_the_host_announces_the_report_without_pausing_and_says_nothing_after_a_reload() {
    let env = Env::load();
    let data = Arc::new(load(&env.root).expect("données"));
    let host = spawn(world(&env, registries(), 2), env.root.clone(), data).expect("hôte");
    host.send(HostCommand::SetWarp(3600.0)).unwrap();
    host.send(HostCommand::SubmitNow {
        kind: kind("remove-body"),
        payload: json!({ "object": SUN.0 }),
    })
    .unwrap();
    let mut seen = Vec::new();
    let has_table = |n: &[HostNotice]| {
        n.iter()
            .any(|x| matches!(x, HostNotice::Report(_, r) if r.system.is_some()))
    };
    wait_for(&host, &mut seen, has_table);
    assert!(!host.clock().is_paused(), "ni pause");
    assert_eq!(
        seen.iter()
            .filter(|n| matches!(n, HostNotice::Report(..)))
            .count(),
        1,
        "{seen:?}"
    );
    let asked = on_demand(&host);
    assert_eq!(verdict_of(&asked, SUN).0, Verdict::Removed);

    let file =
        std::env::temp_dir().join(format!("pandora-a2a-{}.pandora-save", std::process::id()));
    host.send(HostCommand::Pause(true)).unwrap();
    host.send(HostCommand::SaveGame {
        path: file.clone(),
        view: None,
    })
    .unwrap();
    host.send(HostCommand::LoadGame(file.clone())).unwrap();
    seen.clear();
    wait_for(&host, &mut seen, |n| {
        n.iter().any(|x| matches!(x, HostNotice::GameLoaded(_)))
    });
    let _ = std::fs::remove_file(&file);
    assert!(!has_table(&seen), "aucun rapport inventé : {seen:?}");
    let log = host.event_log();
    let causes: Vec<_> = log.iter().filter_map(|e| expected_cause(e, &log)).collect();
    assert_eq!(
        causes,
        [SystemCause::StarRemoved],
        "rapport absent, dit comme tel"
    );
    let after = on_demand(&host);
    assert!(after.from_tdb_s > t0(), "depuis le dernier chargement");
    assert!(after.bodies.iter().all(|b| b.body.id != SUN));
    host.stop().expect("arrêt");
}

#[test]
fn ca230_no_report_on_demand_while_a_long_advance_is_suspended() {
    let env = Env::load();
    let mut w = world(&env, registries(), 2);
    w.advance_to(te()).expect("avance");
    let until = te() + 5.0 * 365.25 * DAY_S;
    w.submit(
        kind("long-advance"),
        te(),
        json!({ "until_tdb_s": until, "follow_moons": false }),
    )
    .expect("saisie");
    w.advance_to(te() + 100.0 * DAY_S).expect("avance");
    let report = w.system_report(w.time_tdb_s());
    assert!(report.is_none(), "astéroïdes mis de côté : {report:?}");
    while w.time_tdb_s() < until {
        w.advance_to(until.min(w.time_tdb_s() + 32.0 * DAY_S))
            .expect("avance");
    }
    let report = w.system_report(until).expect("rapport après l'avance");
    assert_eq!(
        report.counted.get(&Verdict::Present),
        Some(&20),
        "{report:?}"
    );
}

#[test]
fn ca230_an_event_at_the_departure_instant_is_compared_to_the_start() {
    let env = Env::load();
    let mut w = world(&env, registries(), 2);
    w.submit(kind("remove-body"), t0(), json!({ "object": SUN.0 }))
        .expect("saisie");
    let out = w.advance_to(te()).expect("avance");
    let event = &tables(&out.reports)[0];
    assert_eq!(event.from_tdb_s, t0());
    assert_eq!(verdict_of(event, SUN).0, Verdict::Removed);
    let asked = w.system_report(te()).expect("rapport");
    assert_eq!(asked.from_tdb_s, t0());
    assert_eq!(
        verdict_of(&asked, SUN).0,
        Verdict::Removed,
        "départ lu avant"
    );
}

#[test]
fn ca230_rewind_replay_and_cancel_keep_the_reports_exact() {
    let env = Env::load();
    let mut w = world(&env, registries(), 2);
    let id = w
        .submit(kind("remove-body"), te(), json!({ "object": SUN.0 }))
        .expect("saisie");
    let first = tables(&w.advance_to(te() + DAY_S).expect("avance").reports);
    let asked = w.system_report(te() + DAY_S).expect("rapport");
    w.rewind_to(t0()).expect("retour");
    let back = w.system_report(t0()).expect("rapport");
    assert!(back.bodies.iter().all(|b| b.verdict == Verdict::Present));
    let again = tables(&w.advance_to(te() + DAY_S).expect("rejeu").reports);
    assert_eq!(again, first, "le rejeu redonne le même rapport");
    assert_eq!(w.system_report(te() + DAY_S), Some(asked));
    w.cancel(id).expect("annulation");
    let cancelled = w.system_report(w.time_tdb_s()).expect("rapport");
    assert_eq!(cancelled.released_count(), 0);
    assert!(
        cancelled
            .bodies
            .iter()
            .all(|b| b.verdict == Verdict::Present)
    );
}

/// Corps lancé à 40 km/s sur `target` depuis `distance` m, saisi à `te()`.
fn aimed(env: &Env, target: ObjectId, distance: f64, body: Value) -> Value {
    let mut probe = world(env, registries(), 1);
    probe.advance_to(te()).expect("avance");
    let at = probe.local_state_of(target, te()).expect("état");
    let mut body = body;
    body["region"] = json!(0);
    body["trajectory"] = json!({ "frame": "barycentric", "state": {
        "position_m": [at.position_m[0], at.position_m[1] + distance, at.position_m[2]],
        "velocity_m_per_s": [at.velocity_m_per_s[0], at.velocity_m_per_s[1] - 4.0e4, at.velocity_m_per_s[2]],
    } });
    body
}

#[test]
fn ca228_a_real_impact_gives_the_absorbed_verdict() {
    let env = Env::load();
    // Planète plus lourde que Mercure : elle survit, Mercure est absorbée. Pas d'étoile : aucun rapport d'événement.
    let rammer = json!({ "object": 4294967296_u64, "kind": "planet", "name": "Bélier",
        "mass_kg": 1.0e24, "radius_m": 5.0e6 });
    let mut w = world(&env, registries(), 2);
    let out = run(
        &mut w,
        &[("spawn-body", aimed(&env, MERCURY, 2.0e7, rammer))],
    );
    assert_eq!(out.contacts.len(), 1, "{out:?}");
    assert!(tables(&out.reports).is_empty());
    let asked = w.system_report(w.time_tdb_s()).expect("rapport");
    assert_eq!(verdict_of(&asked, MERCURY).0, Verdict::Absorbed);

    // Étoile lancée sur le Soleil, qui survit : la fusion donne un rapport, l'étoile perdue est absorbée.
    let star = json!({ "object": 4294967296_u64, "kind": "star", "name": "Intruse",
        "mass_kg": 4.0e29, "radius_m": 2.0e8 });
    let mut w = world(&env, registries(), 2);
    let out = run(&mut w, &[("spawn-body", aimed(&env, SUN, 2.0e9, star))]);
    assert_eq!(out.contacts.len(), 1, "{out:?}");
    let got = tables(&out.reports);
    let merge = got.last().expect("rapport de la fusion");
    assert_eq!(merge.cause, SystemCause::StarRemoved);
    assert_eq!(merge.subjects[0].name, "Intruse");
    assert_eq!(verdict_of(merge, merge.subjects[0].id).0, Verdict::Absorbed);
    assert_eq!(
        verdict_of(merge, SUN),
        (Verdict::Present, Some(VerdictNote::NoCompanionLeft))
    );
}
