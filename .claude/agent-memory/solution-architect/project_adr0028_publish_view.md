---
name: adr0028-publish-view
description: ADR-0028 (D94) publish view Arc outside world lock, accepted 2026-11-19; Amendment 1 (2026-11-20, Proposé) pipelines frame sampling onto a pandora-sampler thread, owner decision A1-4 on +1 frame clock latency
metadata:
  type: project
---

ADR-0028 `docs/adr/0028-vue-publication-hors-verrou-monde.md`, D94, Accepté 2026-11-19 (orchestrator). Option A:
`PublishView` built under world lock, `Mutex<Option<Arc<_>>>`, presenter reads without world lock.

Steps 1-4 delivered (821ce96): stale 0 %, throughput 1.000, but CA-84 product median still 2.241 ms. Tracy: latest_into
0.746 ms median; bench tight loop 0.26 vs host cadence 0.51-0.55 (pool wake-ups / cold cores, cause NOT VERIFIED).

Amendment 1 (2026-11-20, Proposé): step A = single parallel pass writing directly into test_mass_positions, no temp
batches, reused FrameState, position-only eval (same bits); then option 4a = one-frame pipeline: product requests frame
N+1 at end of `next`, `pandora-sampler` thread samples during vsync wait, `take_frame` swaps buffers. Expected median
1.53-1.76 ms. Rejected: serial read (worse), spinning pool (D30b/ENF-05), GPU sampling (I1 bits). Fallback 4b intra-frame
overlap (needs render crate change, thin margin). Owner decision A1-4: clock read one frame earlier (+6.1 ms at 165 Hz).

**Why:** cpu_active = wall minus sync waits (metrics.rs), so waiting on a worker counts as active; only moving work
into the ~3.8 ms idle sync window gives robust margin. Lesson: check per-frame allocations in app glue (read_host_frame
allocated fresh FrameState each frame).
**How to apply:** if CA-84 still fails after the amendment, look at R4 (rayon preempting render thread) first.
Related: [[q3-perf-diagnosis]], [[adr0009-decoupled-particles]].
