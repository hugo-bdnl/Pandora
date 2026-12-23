---
name: e12-4d-captures
description: Lot 4d (2026-12-22) T_aer = 0.12 calibration sources, Tholen 1987 AJ 94:1681 cross-check of the 1988-01-07 Charon shadow, framing traps for the five D106 captures
metadata:
  type: project
---

- T_aer = 0.12 (single RGB factor, Danjon L 2.5-3, admissible 0.07-0.15). Two anchors: integrated photometry (Hernitschek 2008, Schmude 2004) and Mallama 2021 clear model; Danjon via Stothers 2004 AOD + Keen 2019 (0.5 mag per 0.01 AOD). Clear profile e_R(0) 8.8e-4 matches Ugolnikov 2011 theory at 677 nm.
- Pluto event: Tholen, Buie & Swift Table I gives C1 03:02, C4 07:43 UT; Horizons 03:01 / 07:45 with 250.1 min light time.
- Framing traps: (a) camera on the Sun-Earth line = Moon hides the whole umbra spot; (d) camera under 15-20 deg from ring plane = rings hide their own shadow; (e) camera on the Sun axis = Charon hides its shadow.

**Why:** captures become frozen references, so a wrong framing or uncalibrated brightness would be locked in.
**How to apply:** reuse scripts tools/physics-lab/e12_4d_*.py. Garcia-Munoz 2011 and Keen 1983 texts still unread. ADS scans: use articles.adsabs.harvard.edu/pdf/<bibcode> (adsabs.harvard.edu/pdf redirects to a web page) and render pages to images, the table OCR is garbage.
Related: [[ca99-review-closure]], [[e12-2b-review]], [[orientation-d136]].
