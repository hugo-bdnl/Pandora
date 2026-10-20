---
name: adr0010-rust-wgpu
description: ADR-0010 accepted 2026-10-20 (D36) - native engine = Rust + wgpu + as_hal trap; which old web ADRs it replaces; E1.1 entry items
metadata:
  type: project
---

ADR-0010 (docs/adr/0010-plateforme-native-rust-wgpu.md) accepted 2026-10-20 by owner decision D36: Rust + wgpu, raw
Vulkan via `as_hal` only in one trap module; fallback = Rust + ash for the render crate only.

**Why:** prototype tie-break (spec 002 § 9) gave rs 80 / cpp 84, gap < 5 = tie, so study recommendation (Rust) applied.
Verdict only indicative: CA-40 failed (agent metrics incomplete); 2 more rs major defects would have flipped to C++.
Perf gap (GPU 0.97 vs 0.16 ms, submit 3.42 vs 1.39 ms) attributed to rs planet pass (lot G3), not platform (not proven).

**How to apply:**
- Replaced: ADR-0001, 0007 fully; 0002 (keep GPU-free core, integrator iface, REBOUND oracle), 0003 (keep SI/f64/TDB/ICRF;
  log depth -> reverse-Z infinite D32F; i64 cell 2^40 m + f64 offset), 0006 (keep i18n FR/EN, credits, visual tests).
  0004, 0005 unchanged; 0008/0009 unchanged in substance, Worker/shards read as native threads.
- E1.1 must start with: per-body planet pass (target <= 0.05 ms/decade above 1e7 m, my proposal), incremental build
  <= 15 s, watchdog stop cause (0 on >= 50 runs), drawcalls capped at 165 fps.
- Open risk: CA-29 trap proven only on a private wgpu device; test in-frame raw Vulkan + negative control before first use.
- Related: [[native-platform-study]], [[reuse-catalogue]].
