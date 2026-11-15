---
name: r3-u3-decisions
description: 2026-11-15 R3 star catalogue physics (A-1 0.745", PM13 colour table, Kang validated, Y=1 > unorm8, Hipparcos distance bias) and U3 label review
metadata:
  type: project
---

Written to docs/physics/catalogue-etoiles.md (§ 4 r.4 note, § 4 bis red end, § 5/5.1, § 6 rewritten, § 9) and impacts.md (préréglages U3).

- A-1: vector (v_r=0) vs linear (α,δ): max 0.745" (Gaia 4810594479418041856 = Kapteyn?, +60 yr); test bound 1". Real neglected
  term larger: perspective max 2.3" (Barnard 1.28 mas/yr², Gaia DR3 v_r TAP query 2026-11-15).
- Colour: Pecaut & Mamajek table v2022.04.16 (sha 1de2edee...) for BOTH BP-RP (B9V..M8.5V, -0.120..5.10) and B-V (O3V..M9V);
  Ballesteros 2012 has NO stated domain; vs PM13 within 6 % only for -0.11<=B-V<=1.42. Mucciarelli 2021 BP-RP 0.39-1.50/0.33-1.81, needs dereddening+[Fe/H].
- Kang 2002 coefficients (from Wikipedia) validated vs Planck x CIE 1931 2° (CIE CSV at files.cie.co.at/Publications-datasets/, CC BY-SA 4.0): max Δuv 3.9e-4.
  sRGB at Y=1 has components up to 2.13 (2420 K) / 1.93 (25 kK) -> unorm8 needs rgb/max + shader renorm; criterion |Y-1|<=1e-3.
- Gaia doc § 5.5.1: G-V red extension valid for M giants only, not M dwarfs. Kept to BP-RP 5 (V-G 3.56), no cap.
- Distances: "estimated" = own-bin median (neighbour-bin count 0). Hipparcos bins biased 2-6x near (truncation); fixed to V bins on
  union Gaia+Hip. Deneb 42 pc, Betelgeuse 32 pc, Antares 42 pc remain (~20 px at 1e5 au).
- U3: event-not-a-test-mass actually fires for Static objects (wrong text); test-mass-accuracy compares to DE440 GM, not nominal.

- Code review 2026-11-15: PM13 arrays in crates/data/src/stars/colour.rs identical to source file (re-downloaded, same SHA);
  Kang/sRGB matrix/E0/G-V coeffs match doc. CA-63 test uses VERTICAL 60° on 1080 px: 1 px = 220.5" centre, 92.4" corner
  (doc's 112.5" = 60°/1920 is not the minimum; added note § 5). Added § 6.4 (E0, (d_cat/d)², pre-exposure not physical).

**Why:** R3/U3 open points closed for orchestrator; owner items: Hipparcos 2007 parallaxes (licence) and V>10 perf lever.
**How to apply:** rerun tools/physics-lab/r3_star_checks.py / r3_star_colour.py if stars.bin is rebuilt. See [[a1-sources-e11]].
