---
name: project-cadrage-decisions
description: Pandora framing state after the 2026-10-15 universe pivot (D22-D25), stages E1-E5, requirement ID rules, open owner questions Q-A..Q-D; plus still-valid 2026-10-11 decisions
metadata:
  type: project
---

2026-10-15 pivot (D22-D25): Pandora = native universe simulator (SpaceEngine-like) + events/consequences, creation of planets/stars, environments, life/civilisations. Web abandoned (D01/D02/D03 replaced, D19 void). Language decided 2026-10-20: Rust + wgpu (D36, ADR-0010) — never reopen it; vision.md / perimetre.md / risques.md R21 still say "en étude" (stale). Releases R1/R1.1/R2/R3+ replaced by stages E1..E5 (E1.1 = native R1 parity + transverse arch reqs; E1.2 = moons/J2/eclipses ex-R1.1; E2 creation + ex-R2 stellar/interstellar; E3 galaxy + ex-R3+ nearby stars/exoplanets; E4 surfaces; E5 life). Single user = owner (public no longer a target); personas = his usage modes.

ID rules (Q14): conserved/adapted reqs keep their ID, void ones stay listed as "Caduque", never reuse; next free IDs EF-45, ENF-27. Transverse arch reqs due in E1: ENF-21 coords 10^27 m, ENF-22 fidelity levels, ENF-23 deterministic procedural, ENF-24 provenance, ENF-25 extensible object model, ENF-09 adapted; EF-44 shows provenance in UI.

Open owner questions logged in perimetre.md: Q-A freedom vs physics (rec. B: allow + "hors domaine"), Q-B fps target heavy stages (rec. C: 60 default / 30 ultra), Q-C disk budget (rec. ≤50 Go), Q-D life simulation level (rec. aggregated, before E5).

**Why:** owner wants "ultra complet" with no deadline; scope control relies on closed per-stage lists and stage gates (risk R17).
**How to apply:** new requests go to the backlog of the right stage; nothing of stage N+1 before gate N except transverse reqs. Still valid from 2026-10-11: D04-D18 (4 events order modify→remove→spawn→impacts, EF-16 closed list mass/radius/position/velocity, D15 visual list, D17 search+flight, D18 reference PC), physics points P1-P6, Q1/Q3/Q4/Q7. Criteria cite `TOL-xx` from docs/physics/tolerances.md, never raw numbers. Spec CA numbering by tens (from spec 001).
