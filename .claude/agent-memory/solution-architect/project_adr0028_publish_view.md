---
name: adr0028-publish-view
description: ADR-0028 (D94, 2026-11-19, Proposé) vue de publication immuable Arc hors verrou du monde ; finding that fresh frames alone are 2.14-2.23 ms so a precomputed read plan is required for CA-84
metadata:
  type: project
---

ADR-0028 `docs/adr/0028-vue-publication-hors-verrou-monde.md`, written 2026-11-19 for owner decision D94, status Proposé.
Option A retained: `PublishView` (crate world) built under the world lock at slice/command end, stored in
`Mutex<Option<Arc<_>>>`, read by presenter without the world lock; sim side `TestMassReadView`, `Span.records` in `Arc`
with `make_mut` copy-on-write; `RegionPropagator::read_view` default `None` (test doubles keep the legacy path).

Key fact found: in Q3 n° 2 frames.csv, fresh (non-stale) frames already have median cpu_active 2.14-2.23 ms, stale frames
9.4 ms. Removing stale frames alone does NOT meet CA-84 (≤ 2.0 ms); the ADR adds a per-view precomputed read plan to
cut `latest_into` from 0.73 to ≤ 0.40 ms, with a stop gate at 0.45 ms before Q3.

**Why:** owner D94 demands structural fix, bit-identical output, no quality loss (D30b).
**How to apply:** if CA-84 still fails after ADR-0028, look at the rest of the fresh-frame cost (not the lock); README
table row for 0028 was left to the orchestrator (boundary). Related: [[q3-perf-diagnosis]], [[adr0009-decoupled-particles]].
