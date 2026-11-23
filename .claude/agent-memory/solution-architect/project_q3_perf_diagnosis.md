---
name: q3-perf-diagnosis
description: Q3 official perf campaign (2026-11-19, e56d510) diagnosis of CA-80/84/85 FAILs; root causes, not yet owner-decided
metadata:
  type: project
---

Q3 official campaign (commit e56d510, 2026-11-19) failed CA-80, CA-84, CA-85. Diagnosis (read-only, no owner decision yet):

- CA-80: not a physics lag. Product starts 2026-01-01 (`DEFAULT_T0_TDB_S`), clock range ends 2076-12-31 (D42,
  `time.rs:82`, `bounded_target_tdb_s`); at 1 yr/s the clock hits the end ~52.8 s wall, then `sim_clamped`=1 forever.
  Before that, rate = 1.000 yr/s. Display rate irrelevant (wall-clock driven). The CSV flag cannot see real lag;
  stale frames (presenter gives up after `PRESENTER_PATIENCE` 4 ms, cache fallback) are ~13 % of unclamped frames.
- CA-84: product ~4.2 ms median even with physics idle; Tracy render zones cover only ~0.9 ms/frame; rest is
  uninstrumented `ProductSource::next`, likely `World::publish_reporting` of 10^4 test masses under the world lock
  (SUIVIS P6f: ~4.6 ms). Lab path rise 0.156 -> 0.38 ms dates from R1/R2 (B never rebased after T-E1).
- CA-85: product 10^8 decade = Saturn hold at 2.5e8 m (planet + rings fill screen, 0.297 ms); spec CA-85 is a `path`
  criterion (lab passes). Altitude decade is a poor proxy for screen coverage for large bodies.

**Why:** these explain three FAILs with one common thread (per-frame sampling on render thread under world lock).
**How to apply:** check whether owner chose protocol fix (start ~1990) vs product fix before proposing again; see
[[q3-perf-plan]] if written later.
