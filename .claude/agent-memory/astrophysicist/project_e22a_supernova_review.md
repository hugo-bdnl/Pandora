---
name: e22a-supernova-review
description: 2026-12-29 A4a supernova code review - code matches EVA 1, contact with a remnant rule (EVA 1.9), region missing from record, survivor rule trap
metadata:
  type: project
---

A4a (forced supernova) recomputed separately in Python: 45/45 table rows equal, thresholds, balance, orbits, kick law all within TOL-89/90/91/99.

- Trap: the merge survivor is the region PRIMARY first, heaviest only after (`impacts.md`). A 1 Msun primary Sun could absorb a black hole and stay an ordinary star.
- Rule written in `evenements-astres.md` 1.9: remnant + anything = remnant; black hole if one was or total > 2.5 Msun; all mass kept (upper bound).
- Unit: nominal (GM)sun everywhere; 3.11e-10 relative against DE440.
- Pluto GM in the store is the system GM: received-energy ratio 1.26 too low, not an upper bound.
- A destroyed star leaves no object, so `Record` must carry its region.

**Why:** 1.9 rests on abstracts only (arXiv:2604.23503, 2311.06741, 2510.16129); ejected fraction unknown.
**How to apply:** check these in A4b/A4r and E2.2b reviews (white dwarfs will need their own contact rule). See [[e22a-events-model]], [[e22a-open-points]].
