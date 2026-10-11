---
name: project-adr-cadrage
description: ADR 0001-0006 written 2026-10-11 from owner framing decisions, status Proposé (web/Three.js w/ perf go-no-go, TS Worker, SI/TDB/ICRF, Horizons build-time, events, tooling)
metadata:
  type: project
---

ADR-0001..0006 written 2026-10-11 in docs/adr/, status Proposé, recording owner decisions from the framing interview (decisions considered final by owner; acceptance pending).

**Why:** owner made decisions in interview; ADRs record context/options. Owner worried web perf vs C++ — kept web under condition: first dev task = perf go/no-go prototype (~300 massive bodies + 1e4 particles + atmosphere, 60 fps 1080p GTX 1660/RTX 3050, >= 1 sim-year/s). Fallback: physics in C++/Rust->WASM behind `Integrator`, else native re-eval.

**How to apply:** check README status before relying on them. REBOUND is GPL, code is private -> REBOUND only as offline oracle, never shipped. Determinism caveat raised: ECMA-262 Math.* transcendental functions are implementation-approximated -> replay guaranteed only on same JS engine. Physics model choices (IAS15, 1PN, collisions) belong to docs/physics/ (astrophysicist), not ADRs. Related: [[reference-stack-evidence]].
