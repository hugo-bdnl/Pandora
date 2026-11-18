//! U3g, indicatif du § 6.1 du plan U3 : coût d'`EventsCache::refreshed` (copie de la vue du journal, conversion des
//! événements ignorés) avec 10^4 événements. Critère indicatif : médiane <= 0,5 ms. La lecture de l'hôte est remplacée par
//! le clonage d'un `EventsView` de 10^4 événements dont 1 000 ignorés (ce que `HostHandle::events` rend). `#[ignore]` :
//! mesure en release. Écrit sur la sortie standard ; le résultat est consigné dans `measurements/u3/README.md`.
//!
//! `cargo nextest run -p pandora-app --release --locked --run-ignored ignored-only -E 'test(u3g_events_cache)' --no-capture`
#![allow(clippy::disallowed_methods)] // D3 concerne la physique ; ce test chronomètre

mod support;

use std::collections::BTreeMap;
use std::time::Instant;

use pandora_app::product_events::EventsCache;
use pandora_events::{EventEnvelope, EventKind, EventLog, EventOrigin};
use pandora_model::EventId;
use pandora_world::{EventsView, SkipReason};
use serde_json::json;
use support::Fixture;

const EVENTS: u64 = 10_000;
const SKIPPED: u64 = 1_000;
const RUNS: usize = 500;
const LIMIT_MS: f64 = 0.5;

#[test]
#[ignore = "mesure en release (plan U3 § 6.1, indicatif)"]
fn u3g_events_cache_refresh_cost_with_ten_thousand_events() {
    let fx = Fixture::load();
    let envelopes = (0..EVENTS)
        .map(|i| EventEnvelope {
            id: EventId(i),
            seq: i,
            epoch_tdb_s: i as f64,
            kind: EventKind("tidal-warning".to_owned()),
            schema_version: 1,
            origin: EventOrigin::Simulation,
            payload: json!({"primary": 3, "secondary": 4}),
        })
        .collect();
    let log = EventLog::from_envelopes(envelopes).expect("journal");
    let skipped: BTreeMap<EventId, SkipReason> = (0..SKIPPED)
        .map(|i| {
            (
                EventId(i),
                SkipReason {
                    key: "world-event-massive-unsupported",
                    args: vec![("object".to_owned(), i.to_string())],
                },
            )
        })
        .collect();
    let mut samples_ms: Vec<f64> = (0..RUNS)
        .map(|_| {
            let cache = EventsCache::ready(&fx.data);
            let begun = Instant::now();
            let cache = cache.refreshed_with(Instant::now(), &fx.data, &[], None, || EventsView {
                log: log.clone(),
                applied: None,
                skipped: skipped.clone(),
            });
            let elapsed = begun.elapsed().as_secs_f64() * 1.0e3;
            assert_eq!(cache.log.len(), EVENTS as usize);
            elapsed
        })
        .collect();
    samples_ms.sort_by(f64::total_cmp);
    let median = samples_ms[RUNS / 2];
    let p99 = samples_ms[(RUNS * 99).div_ceil(100) - 1];
    println!(
        "u3g EventsCache::refreshed, {EVENTS} événements dont {SKIPPED} ignorés : médiane {median:.3} ms, p99 {p99:.3} ms, max {:.3} ms (indicatif <= {LIMIT_MS} ms)",
        samples_ms[RUNS - 1]
    );
    assert!(median <= LIMIT_MS, "médiane {median:.3} ms");
}
