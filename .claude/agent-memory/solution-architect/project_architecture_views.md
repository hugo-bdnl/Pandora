---
name: project-architecture-views
description: docs/architecture views + ADR-0007/0008 (Proposé, 2026-10-11); owner decisions on reference machine (RX 6700, F=1.65) and partial go; snapshot policy numbers; EF-03 vs global IAS15 finding
metadata:
  type: project
---

Architecture views (C4 L1-L3, sequences, perf budget) in docs/architecture/; ADR-0007 and ADR-0008 written 2026-10-11, accepted by owner (D20); ADR-0008 B/C rules replaced by ADR-0009.

Owner decisions ACCEPTED 2026-10-11 (via orchestrator):
- Reference measurement machine = owner PC: Ryzen 5 5500, Radeon RX 6700, 16 GB, 1080p. CPU budgets as is; GPU-time thresholds divided by F=1.65 (PassMark G3D: RX 6700 18866 vs GTX 1660 11609; transfer to WebGL NOT VERIFIED). AMD => no nvidia-smi, use Windows "GPU Process Memory" counter. No iGPU => P5 informative.
- Partial go: R1 scene passes, 300-body bench fails => R1 in TypeScript, WASM port mandatory before R1.1.
- Physics P4 -> decided by prototype (ADR-0008); P5 -> ephemeris one JSON file per year.

Proposed (pending owner):
- ADR-0007: transferable ArrayBuffers; hosting Cloudflare Pages. Why: repo hugo-bdnl/Pandora was PRIVATE at the time (public since D128, 2026-12-08); GitHub Free only gives Pages on public repos; Cloudflare Pages free supports private repos + `_headers` (keeps SAB / threaded WASM possible).
- ADR-0008: simplest of A (global IAS15) / B (separate on dense output) / C (B over k Workers) passing D1-D5; expected B/C. Key finding: in A, PRS23 step min and encounter limiter include test particles => EF-03 bit-identity fails; flagged to astrophysicist.
- Snapshot policy: anchor + 10 event + 40 recent (per 1 s of integration compute) + 30 history (per 10 s, halving thinning), ~1.2 MB each (B/C) => ~97 MB <= 100 MB. Snapshots are a cache over anchor + log; must include full integrator internal state.

**How to apply:** check docs/adr/README.md statuses before relying on Proposé items; update when owner accepts. Related: [[project-adr-cadrage]], [[reference-stack-evidence]].
