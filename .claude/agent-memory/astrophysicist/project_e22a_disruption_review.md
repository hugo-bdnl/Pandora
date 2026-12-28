---
name: e22a-disruption-review
description: 2026-12-28 review of lot A3a (tidal disruption) - formulas OK, members list only selects dJ_n not J2, dJ_n false under a_fluide (Titan), rules for stars and Pluto
metadata:
  type: project
---

Lot A3a (`sim/disruption.rs`, `content/events/disruption.rs`): § 2.2/2.3 formulas recomputed by quadrature, all match. No cargo run by me.

- `ZonalBody::members` only selects who feels `ΔJ_n`; any body inside `R_app` feels J2/J4. Removing a cluster from it does NOT remove the planet's J2.
- `ΔJ_n` is wrong at `a_fluide` (inside the folded moons): +53 % node rate for Titan, 1.1 % Triton, ~0 Jupiter. Rule written: a live system with non-zero `ΔJ_n` dissolves even for one cluster. Code did not do it on that date.
- Rules written: `dwarf_planet` with R >= 500 km (Pluto) is disrupted; stars get their own warning text; neutron stars and black holes nothing; white dwarf left to E2.2b.

**Why:** Pluto's central pressure (678 MPa) exceeds Charon's (149), and Charon breaks as a moon; Ceres (144) is excluded by scope, not physics.
**How to apply:** check the code was changed before relying on these rules; EF-65/H-10 wording belongs to the orchestrator. See [[e22a-events-model]], [[ca113-titan-oracle]].
