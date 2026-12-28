---
name: e22a-hosts-pair-moons
description: 2026-12-28 "who orbits what" rule fixed (Hill radius compared for bodies AND pairs, hostless bodies get an instantaneous Hill), cases J1-J5
metadata:
  type: project
---

`creation-astres.md` § 6 rules 2-3 rewritten; check script `tools/physics-lab/e22_hosts.py` (ports old and new rules).

- A moon's binding to a star pair is random with orbital phase: identify the epoch by reproducing Io's fake a/e. Game start is 2026-01-01 00:00 TDB = 2025-12-31 23:58:51 UTC (index 0 of 2026.json, not the last row of 2025.json).
- "Hill first, pair second" alone is not enough: an unbound planet had an infinite Hill sphere, the Moon went to the star (stronger pull), and Pluto-Charon lost to the widest pair.
- Known limit left open: near-equal companion's Hill sphere reaches past the midpoint (L1), 1.533-2.5 au from the heavier star at 5 au separation.

**Why:** the system report showed Io orbiting "Sun and Star".
**How to apply:** any host inference must be tested over orbital phases, unbound planets and nested pairs. See [[e22a-system-report]].
