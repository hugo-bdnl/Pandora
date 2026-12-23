---
name: e12-2d-triton-globalfill
description: 2026-12-09 lot 2d Triton USGS GlobalFill TIFF audited by Range reads: only fill = 30 deg graticule seams; no large-area fill; Bland fallback facts
metadata:
  type: project
---

Verdict (b) given 2026-12-09 on `Triton_Voyager2_ClrMosaic_GlobalFill_600m.tif` (PIA18668, Schenk/LPI).

- Astropedia "Process Description: Grid lines were filled by neighboring pixels" = the meaning of "GlobalFill". Measured: seams/residual 1-px lines at every 30 deg meridian (incl. +-180) and parallels +30, 0, -30, -60; none at 15/45. Source cols x_c=(lon+180)*39.2699-0.5 (affected x_c-2..+2), rows r_c=(90-lat)*39.2699-0.5 (affected r_c-2..+3). Mask +-0.08 deg lon / +-0.1 deg lat, ~1 % of sphere.
- No large-area fill: nodata 33.1 % area (cos-weighted), north edge follows limb/terminator arcs (+44 N CA hemisphere, +4..+12 N approach side), not extrapolated. South pole region = real approach data, blocky (runs 8-16 px), 8-47 km/px (Schenk 2021 rs13173476).
- TIFF: uncompressed, planar=2, 1 row/strip, offsets table at byte 85052 (21207 x u32), GDAL nodata "0". S3 mirror asc-pds-services.s3.us-west-2.amazonaws.com/mosaic/ allows Range.
- Bland 2023 doi:10.5066/P9MGH7FB: 41 images <2 km/px, orthographic 18N/15W, monochrome, "fully processed" also interpolated (reseaux); only "partially processed" is interpolation-free (reseaux kept).

**Why:** D105 forbids filled zones; owner/orchestrator needed a reproducible pixel criterion.
**How to apply:** if Triton texture is rebuilt or another Schenk/LPI "GlobalFill" map appears, reuse the seam test (|diff| ratio at grid column vs local, >2x) before trusting nonzero pixels. Related [[e12-2b-review]].
