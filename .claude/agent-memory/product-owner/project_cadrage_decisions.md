---
name: project-cadrage-decisions
description: Owner decisions from 2026-10-11 framing interview (platform, R1 bodies, 4 events order, releases R1/R1.1/R2/R3+, perf targets, i18n) and where they are recorded
metadata:
  type: project
---

Framing closed 2026-10-11. Owner decisions D01–D14 are logged in `docs/00-cadrage/decisions-owner.md`; requirements EF-01..EF-42 / ENF-01..ENF-20 in `docs/00-cadrage/exigences.md`.

Key points: web/Three.js conditional on a perf go/no-go prototype as first dev task (fallback physics C++/Rust→WASM, then native); R1 = 4 events in order modify → remove → spawn → impacts; closed parameter list R1 = mass, radius, position, velocity; stellar model simple in R1, advanced in R2; moons R1.1; interstellar R2; stars/exoplanets R3+; UI EN default + FR; 0 €, CC BY 4.0 credits screen.

**Why:** owner wants "tout ce qu'on peut imaginer" — scope control relies on closed per-release lists and an extensible event system (ENF-09).
**How to apply:** new parameter/event requests go to backlog for a later release, never into current one; don't reopen D01–D14. Open questions Q1–Q7 listed in `docs/00-cadrage/perimetre.md` (pending as of 2026-10-11).
