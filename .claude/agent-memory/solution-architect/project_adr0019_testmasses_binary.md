---
name: adr0019-testmasses-binary
description: ADR-0019 (Proposé 2026-10-28, owner decision D47) - test-mass states binary f64 out of git, versioned sample, fallback rule, .bin layout
metadata:
  type: project
---

ADR-0019 written 2026-10-28 for owner decision D47; status Proposé (orchestrator will mark Accepté). Partially replaces ADR-0004 for test-mass states only; massive-body ephemerides stay versioned JSON.

Key choices:
- Full set in `data/testmasses/full/` (gitignored), raw Horizons responses in `/.cache/horizons/`; sample (18 objects) versioned in same binary format; frozen list + manifest (SHA-256 per .bin) versioned under tools/data.
- `.bin`: 128-byte LE header (magic PANDTMSY, version, 0x01020304, year, counts, recipe version, SHA-256 of payload), table 16 o/object (id u64, count u32, SourceId u32), states 56 o (t_tdb_s + pos m + vel m/s). Bound ≤ 117 Mo (D43 said 86 at 48 o; t and table added).
- index.json stays JSON, gains set/recipe_version/horizons_api_version/E_sol/files hashes (index→files direction, no circular hash).
- Missing full set → fallback to sample + visible warning; present-but-invalid → hard error; make_portable fails without valid full set; official measurements refuse Sample.
- Generation cost 6-21 h NOT VERIFIED (20k-40k requests).

**Why:** JSON 266 Mo vs binary; git history growth per regeneration; fresh clones must still run.
**How to apply:** check docs/adr/README.md for acceptance; on acceptance, ADR-0004 row gets "remplacé en partie par ADR-0019". Related: [[a0-e1-1-workspace-adrs]].
