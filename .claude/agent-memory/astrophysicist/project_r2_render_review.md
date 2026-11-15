---
name: project-r2-render-review
description: 2026-11-04 R2 render physics — B6 Monte-Carlo reference verdict, TOL-43/44/45, Saturn ring photometry (Salo & French 2010), V zero point 2.54e-6 lx
metadata:
  type: project
---

R2 review (2026-11-04), docs in docs/physics/rendu-photometrie.md, TOL-43..45 in tolerances.md.

- B6 MC reference (`render/src/atmosphere/reference.rs`) is a valid all-orders, unbiased ground truth (Woodcock + NEE);
  only numerical bias = 48-pt sun transmittance <= 0.35 %. Noise at 60k paths: Y 0.2-0.8 % except limb at 55 km
  tangent: 3.5 % Y / 7.7 % R (Woodcock global majorant -> rare real collisions) -> needs >= 1e6 paths.
- B6 gotchas: FOV 90 caps site at 45 deg ("site 60" row saturates to 0 via `as u32`, evaluates 44.9 deg); limb rows
  give tangent heights 8.9/24.5/55.0 km, not 10/30/60.
- Hillaire render errors all negative: Y -1.6..-4.6 %, blue up to -12.4 % at sunset (MS approximation).
- Render lacks sky irradiance on ground (coupling 13-24 % of Y from orbit) -> TOL-45 option A (add LUT) vs B (wide band).
- Saturn rings: Lambert mu0 law is wrong (8-60x too dark at B'=3.58 deg, 2026-01-01). Use classical layer law
  (Cuzzi+2018 eq 3.5/3.6). Fit to Salo & French 2010 Table 5 F555W alpha=6 deg: wP C 0.96 (tau 0.090, resid 2 %),
  B 2.93, A 2.71. Hedman 2013 "A1" is a Shkuratov regolith parameter, NOT I/F (render-dev misquoted it).
- Crumey 2014 sec 2: Z_V = 2.54e-6 lx (Cox 1999) verified; m_V = -2.5 log J - 13.99.


Second pass (2026-11-04, same day): B6 reproduced (TOL-43 Y -1.6..-4.7, TOL-44 55 km at 2e6 paths -3.4 %, TOL-45 with
ground LUT -0.1..-3.2 % Y); ground LUT has no double counting (view transmittance applied in atmosphere.part.wgsl:143).
LESSON: ring test used a UNIFORM strip, hiding texture effects. With the real strip, alpha-weighted luma normalisation +
Jensen (I/F nonlinear in tau) make C -24..-30 % vs SF10. Always validate texture-modulated photometry with the shipped
texture, area-averaged on the source's region. Refit (unweighted region means): C wP 0.972 tau 0.082, B 2.93/2,
A 2.676/0.438 (tools/physics-lab/r2_rings_texture_fit.py). SF10 sec 4 p.17: A "nominal tau ~0.5", B sims tau_dyn=2, C 0.1.
TOL-46 (real strip vs Table 5) and TOL-47 (render vs formula <= 1 %) added. Ring phase law > 6 deg still unsourced
(candidate Dones+1993 Icarus 105:184). Local salo.txt extraction: pdftotext is in /mingw64/bin.

**Why:** R2 rendering must have sourced photometry (CA-62 d, project rule).
**How to apply:** reuse these numbers for R3 (stars/rings shadows); PDFs from WebFetch can be text-extracted with a
small zlib/TJ parser (pdftext in scratchpad) when the fetch model says "compressed stream". Related: [[project-p4-time-review]].
