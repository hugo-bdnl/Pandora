---
name: project-adr-cadrage
description: ADR 0001-0006 ACCEPTED by owner 2026-10-11 (web/Three.js w/ perf go-no-go, TS Worker, SI/TDB/ICRF, Horizons build-time, events, tooling); key caveats
metadata:
  type: project
---

ADR-0001..0006 in docs/adr/ were accepted by the owner on 2026-10-11 (framing interview decisions).

**Why:** owner worried web perf vs C++ — kept web under condition: first dev task = perf go/no-go prototype (~300 massive bodies + 1e4 particles + atmosphere, 60 fps 1080p GTX 1660/RTX 3050, >= 1 sim-year/s). Fallback: physics in C++/Rust->WASM behind `Integrator`, else native re-eval by new ADR.

**How to apply:** never contradict them without saying so; replace via new ADR, never rewrite. REBOUND is GPL; code was private until D128 (2026-12-08, now public, MIT OR Apache-2.0) -> REBOUND only as offline oracle, never shipped. Determinism: ECMA-262 Math.* transcendental functions are implementation-approximated -> replay guaranteed only on same machine + same browser (Q6). Hosting (GitHub Pages vs Cloudflare Pages) left open by ADR-0006. Physics model choices (IAS15, 1PN, collisions, particle scheme) belong to docs/physics/ (astrophysicist), not ADRs. Related: [[reference-stack-evidence]], [[project-architecture-views]].
