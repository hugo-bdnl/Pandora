---
name: physics-validation
description: Standard battery of checks that prove the simulation core is physically correct - analytic two-body cases, conservation laws, comparison with JPL Horizons, collision invariants, determinism. Use when writing, changing or reviewing simulation code or physics tests.
user-invocable: false
---

# Physics validation

Numeric tolerances live in `docs/physics/tolerances.md` (owned by `astrophysicist`). Never hard-code a
tolerance in a test without citing that file; if the file lacks the value you need, ask for it.

## Mandatory checks for any integrator or force change

| Check | How | Pass |
|---|---|---|
| Kepler two-body | Circular and e=0.9 orbits, compare with the analytic solution after N periods | Position error within tolerance |
| Energy | Relative drift of total energy over the reference span | Bounded (symplectic) or within tolerance |
| Angular momentum | Relative drift of total angular momentum | Within tolerance |
| Linear momentum | Barycentre drift in a barycentric frame | Within tolerance |
| Ephemeris | Start from Horizons state vectors at epoch T0, compare with Horizons at T0 + span for each body | Per-body error within tolerance |
| Time reversal | Integrate forward then backward (time-reversible schemes) | Returns to the initial state within tolerance |
| Determinism | Same inputs, two runs, bit-identical outputs on the same platform | Identical |

## Collisions and events

- Total mass and total linear momentum are conserved across a merge (to rounding).
- Energy lost in an inelastic collision is accounted for and reported, never silently dropped.
- A user event (mass change, spawn, impact) is applied at an exact simulation time, and the state just
  before it is reproducible.

## Reference data

- Store Horizons exports under `crates/sim/tests/fixtures/horizons/` with the query parameters in the file header
  (target, centre, frame, epoch, step, units, date fetched).
- Never regenerate reference data from the simulator itself.

## Reporting

Report each check as a row: check, configuration, measured value, tolerance, PASS/FAIL.
