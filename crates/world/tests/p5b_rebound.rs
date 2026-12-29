//! Lot P5b, T9 (ENF-15, `TOL-20`) : après un événement massif, Pandora contre l'oracle REBOUND.
//!
//! Fixture : `tests/fixtures/rebound/p5b_events.txt` (paramètres en en-tête). Les SORTIES de REBOUND y sont figées par
//! `tools/oracle/make_p5b_fixture.py` ; elles ne sont jamais régénérées par le simulateur. Les ÉTATS DE DÉPART (état massif
//! juste après l'événement, 1PN coupé) viennent d'une seule exécution du test ignoré `t9_dump_inputs` et sont figés dans la
//! fixture : le test vérifie que Pandora retrouve ce départ, puis compare les positions à + 1 an et + 100 ans.
//!
//! | Cas | Événement (`content::builtin()`) | Horizons comparés | Seuil |
//! |---|---|---|---|
//! | `rmjup` | `remove-body` Jupiter | + 1 an, + 100 ans | `TOL-20` : 1 m, 1 km |
//! | `rmsun` | `remove-body` Soleil | + 1 an, + 100 ans | idem |
//! | `jupx2` | `modify-body` GM de Jupiter x 2 | + 1 an, + 100 ans | idem |
//! | `sunx15` | `modify-body` GM du Soleil x 1,5 | + 1 an seulement (chaotique au-delà de ~20 ans) | 1 m |

// Scène d'E1.1 (`Fixture::load_e11`, 14 corps) : le critère est une référence figée à 14 corps (REBOUND, tables T16, `region_build` à 14 corps).
mod p5a_common;
mod support;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use p5a_common::{Fixture, config, default_policy, kind, registries, t0};
use pandora_model::ObjectId;
use pandora_model::galactic::solar_system_origin;
use pandora_sim::constants::{DAY_S, DEFAULT_EPS, JULIAN_YEAR_S};
use pandora_sim::{ForceKernel, ForceModel, Ias15, Ias15Config};
use pandora_world::region::nbody::{NBodyRegion, default_step_params};
use pandora_world::{EventStatus, World, solar_initial_conditions};
use serde_json::{Value, json};

const T_E_DAYS: f64 = 137.3;

fn t_e() -> f64 {
    t0() + T_E_DAYS * DAY_S
}

/// Monde de 14 corps sans masse-test, SANS terme 1PN (l'oracle REBOUND est newtonien), événements livrés.
fn newton_world(fx: &Fixture) -> World {
    let init = solar_initial_conditions(&fx.root, &fx.ds, None, t0(), 1, &mut |_| {}).unwrap();
    let reg = Arc::new(registries());
    World::new_with_factory(
        reg.categories.clone(),
        init,
        solar_system_origin(),
        config(1, default_policy()),
        |build| {
            let b = pandora_world::world::RegionBuild {
                non_gravity: Vec::new(),
                flat_planets: Default::default(),
                zonal: None,
                systems: None,
                solar_1pn: false,
                ..build.clone()
            };
            let region = NBodyRegion::new(
                &b,
                Ias15::new(Ias15Config::default()).unwrap(),
                ForceModel {
                    kernel: ForceKernel::Pairwise,
                    solar_1pn: false,
                },
                default_step_params(b.grid_epoch_tdb_s, DEFAULT_EPS),
                1,
            )?;
            Ok(Box::new(region) as Box<dyn pandora_world::RegionPropagator>)
        },
    )
    .unwrap()
    .with_registries(reg)
}

fn gm_event(w: &World, id: u64, factor: f64) -> Value {
    let gm = w.objects().get(ObjectId(id)).unwrap().properties
        [&pandora_model::PropertyKey::new("gm")]
        .value_si;
    json!({ "object": id, "properties": [{ "key": "gm", "value_si": factor * gm, "unit": "M3PerS2" }] })
}

/// `(nom du cas, type, charge utile)` des quatre cas de T9.
fn cases(w: &World) -> Vec<(&'static str, &'static str, Value)> {
    vec![
        ("rmjup", "remove-body", json!({ "object": 6 })),
        ("rmsun", "remove-body", json!({ "object": 0 })),
        ("jupx2", "modify-body", gm_event(w, 6, 2.0)),
        ("sunx15", "modify-body", gm_event(w, 0, 1.5)),
    ]
}

/// Lignes `id m x y z vx vy vz` des corps restants à `t`, dans l'ordre de leurs identifiants.
fn rows_at(w: &World, t: f64) -> Vec<[f64; 8]> {
    w.objects()
        .iter()
        .map(|o| {
            let s = w.local_state_of(o.id, t).expect("état");
            let gm = o.properties[&pandora_model::PropertyKey::new("gm")].value_si;
            [
                o.id.0 as f64,
                gm,
                s.position_m[0],
                s.position_m[1],
                s.position_m[2],
                s.velocity_m_per_s[0],
                s.velocity_m_per_s[1],
                s.velocity_m_per_s[2],
            ]
        })
        .collect()
}

fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/rebound")
}

/// Écrit les états de départ (juste après l'événement) : entrée de `tools/oracle/make_p5b_fixture.py`.
/// `P5B_T9_DUMP=<fichier> cargo test --test p5b_rebound -- --ignored t9_dump_inputs`.
#[test]
#[ignore = "génère l'entrée de la fixture, une fois (voir tools/oracle/make_p5b_fixture.py)"]
fn t9_dump_inputs() {
    let out = std::env::var("P5B_T9_DUMP").expect("P5B_T9_DUMP=<fichier de sortie>");
    let fx = Fixture::load_e11();
    let mut text = String::new();
    for (name, event_kind, payload) in cases(&newton_world(&fx)) {
        let mut w = newton_world(&fx);
        w.submit(kind(event_kind), t_e(), payload).unwrap();
        w.advance_to(t_e()).unwrap();
        let rows = rows_at(&w, t_e());
        text.push_str(&format!("CASE {name} {} {:?}\n", rows.len(), t_e()));
        for r in rows {
            text.push_str(&format!(
                "{} {:?} {:?} {:?} {:?} {:?} {:?} {:?}\n",
                r[0] as u64, r[1], r[2], r[3], r[4], r[5], r[6], r[7]
            ));
        }
    }
    std::fs::write(out, text).unwrap();
}

struct Case {
    name: String,
    t_e: f64,
    initial: Vec<[f64; 8]>,
    after: Vec<(f64, Vec<[f64; 8]>)>,
}

fn parse_fixture(text: &str) -> (Vec<(String, String)>, Vec<Case>) {
    let mut header = Vec::new();
    let mut cases: Vec<Case> = Vec::new();
    let mut lines = text.lines().peekable();
    let row = |l: &str| -> [f64; 8] {
        let v: Vec<f64> = l.split_whitespace().map(|x| x.parse().unwrap()).collect();
        v.try_into().expect("8 colonnes")
    };
    while let Some(line) = lines.next() {
        if let Some(h) = line.strip_prefix("# ") {
            if let Some((k, v)) = h.split_once(": ") {
                header.push((k.to_owned(), v.to_owned()));
            }
        } else if let Some(rest) = line.strip_prefix("CASE ") {
            let f: Vec<&str> = rest.split_whitespace().collect();
            let n: usize = f[1].parse().unwrap();
            let mut case = Case {
                name: f[0].to_owned(),
                t_e: f[2].parse().unwrap(),
                initial: Vec::new(),
                after: Vec::new(),
            };
            assert_eq!(lines.next(), Some("INIT"));
            for _ in 0..n {
                case.initial.push(row(lines.next().unwrap()));
            }
            while let Some(l) = lines.peek() {
                let Some(t) = l.strip_prefix("AT ") else {
                    break;
                };
                let t: f64 = t.parse().unwrap();
                lines.next();
                let rows = (0..n).map(|_| row(lines.next().unwrap())).collect();
                case.after.push((t, rows));
            }
            assert_eq!(lines.next(), Some("END"));
            cases.push(case);
        }
    }
    (header, cases)
}

fn max_position_gap(w: &World, t: f64, reference: &[[f64; 8]]) -> f64 {
    reference
        .iter()
        .map(|r| {
            let s = w
                .local_state_of(ObjectId(r[0] as u64), t)
                .expect("corps restant");
            (0..3)
                .map(|k| (s.position_m[k] - r[2 + k]) * (s.position_m[k] - r[2 + k]))
                .sum::<f64>()
                .sqrt()
        })
        .fold(0.0, f64::max)
}

#[test]
fn t9_pandora_agrees_with_rebound_after_a_massive_event() {
    let text = std::fs::read_to_string(fixture_dir().join("p5b_events.txt")).expect("fixture");
    let (header, fixture_cases) = parse_fixture(&text);
    let get = |k: &str| {
        header
            .iter()
            .find(|(key, _)| key == k)
            .unwrap_or_else(|| panic!("en-tête {k}"))
            .1
            .clone()
    };
    // Paramètres de l'oracle, lus dans la fixture (jamais supposés).
    assert!(get("rebound_version").starts_with("5.2.2"));
    assert_eq!(get("integrator"), "ias15");
    assert_eq!(get("epsilon"), "1e-09");
    assert_eq!(get("adaptive_mode"), "PRS23");
    let fx = Fixture::load_e11();
    let template = newton_world(&fx);
    let planned = cases(&template);
    assert_eq!(fixture_cases.len(), planned.len());
    let mut report = Vec::new();
    for (case, (name, event_kind, payload)) in fixture_cases.iter().zip(planned) {
        assert_eq!(case.name, name);
        let mut w = newton_world(&fx);
        let e = w.submit(kind(event_kind), t_e(), payload).unwrap();
        w.advance_to(t_e()).unwrap();
        assert_eq!(w.event_status(e), Some(EventStatus::Applied), "{name}");
        // Départ : l'état juste après l'événement est celui de la fixture.
        assert_eq!(case.t_e, t_e());
        let start_gap = max_position_gap(&w, t_e(), &case.initial);
        assert!(
            start_gap <= 1.0e-6,
            "{name} : départ différent de la fixture ({start_gap} m)"
        );
        let gms: Vec<f64> = rows_at(&w, t_e()).iter().map(|r| r[1]).collect();
        assert_eq!(
            gms,
            case.initial.iter().map(|r| r[1]).collect::<Vec<_>>(),
            "{name} : GM"
        );
        for (t, rows) in &case.after {
            let years = (t - case.t_e) / JULIAN_YEAR_S;
            // Soleil x 1,5 : orbites croisées, chaotique au-delà de ~20 ans (spec § 9) : seul + 1 an est comparé.
            if name == "sunx15" && years > 1.5 {
                continue;
            }
            let tol = if years < 2.0 { 1.0 } else { 1000.0 }; // TOL-20 : 1 m à + 1 an, 1 km à + 100 ans
            w.advance_to(*t).unwrap();
            let gap = max_position_gap(&w, *t, rows);
            eprintln!(
                "T9 {name} + {years:.0} an : pire écart à REBOUND {gap:.3e} m (TOL-20 : {tol} m)"
            );
            report.push((name, years, gap));
            assert!(gap <= tol, "{name} + {years} ans : {gap} m > {tol} m");
        }
    }
    assert!(report.len() >= 7);
}
