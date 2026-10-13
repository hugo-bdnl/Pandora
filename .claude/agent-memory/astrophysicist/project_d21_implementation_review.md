---
name: d21-implementation-review
description: 2026-10-13 review of the D21 decoupled test-particle scheme implementation; verdicts on re-anchoring, trial step, resets, cost; CA-21 reference flaw
metadata:
  type: project
---

Review 2026-10-13 (branch feat/perf-prototype, uncommitted tree). Verdict: physically valid for the campaign.

- Grid origin: re-anchoring t_g at every whole-population hard sync (ADR-0009 rule 6) accepted; doc § 2.3 revised.
  Never re-anchor on a single test-particle event (D5).
- Test-particle trial step 0.05/n_local accepted (natural step >= 0.124/n_local for any bound orbit); asked r heliocentric.
- hardSync(resetPredictor) in B/C resets only particles; mode A resets the whole integrator -> must also reset massive
  integrator when real events land (Majeur, non-blocking for prototype).
- **CA-21 encounter reference is flawed**: A at eps 1e-9 under-resolves weak-perturber flybys (Vesta 0.001 au alone:
  A 3.48 km off vs A(1e-11); B 0.72 m). Script tools/physics-lab/ca21-encounter-attribution.ts (runs in ~2 s).
- Measured cost ~295 ns/eval (not 224): B ~1.0 s/sim-yr (fails CA-23), C k=2 ~0.48 s/shard. Recommendation unchanged:
  C k=2; d1/d3 only if C also fails.
- CA-16/CA-17 normalise counts by 1 yr while blocks run to 384 d (+5% bias).

**Why:** orchestrator decides campaign go based on this; the CA-21 flaw could produce a false FAIL on reseeding.
**How to apply:** when CA-21 is regenerated (A10), check the encounter reference was moved to eps 1e-11.
See [[ias15-kepler-review]], [[physics-reference-r1]].
