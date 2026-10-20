---
name: project-spec003-e11
description: Spec 003 (E1.1 native solar system, Rust + wgpu) drafted 2026-10-20 — PO arbitrations (E1 0.05 ms, CPU 1.0 ms rule, D35 visual defects) and owner questions OD-1..OD-5
metadata:
  type: project
---

Spec `docs/specs/003-e1.1-systeme-solaire-natif.md` written 2026-10-20 after D36 (Rust + wgpu, ADR-0010). ~55 j-agent estimate (NON VÉRIFIÉ), lots A0/A1/L0/Q0/T-E1..T-E4/P1-P8/R0-R3/U1-U4/W1/Q2-Q4/D1.

PO arbitrations made in the spec (revisable, not owner decisions):
- E1 threshold confirmed: planet pass ≤ 0.05 ms median per decade ≥ 10^7 m on `path` (cpp 0.011–0.025); below 10^7 consigned only (D30b: no shader-quality cap); at E1.1 closing applies ≥ 10^8 m.
- CPU frame = active render-thread CPU time, sync waits excluded; ≤ 1.0 ms median after T-E1 (0.31 cpp × 2.46 wgpu submit ratio); regression base B, alert > 1.2×B; reference scene ≤ 2.0 ms [proposition PO].
- D35 defects: Sun-as-point fixed photometrically (single chain, Sun/Sirius flux ratio test); fake galaxy removed, real Milky Way in E3; textures ≥ 4096 px (π/θ_px rule at 2 R altitude).

Owner questions raised: OD-1 distribution (rec B portable folder), OD-2 exposure (rec A physical auto-exposure + manual EV), OD-3 min camera altitude (rec B Earth 400 km, ≥ 21600 px texture; D17 vs EF-09b gap), OD-4 diffuse Milky Way in E1.1 (rec A none), OD-5 prototype branch closure (rec A as spec 002 § 1).

**Why:** spec launches production code; owner must answer OD-1..5 before découpage.
**How to apply:** check decisions-owner.md for D37+ answering these before updating spec 003; OD-3 answer changes EF-09b criterion in exigences.md (PO may edit). See [[project-cadrage-decisions]].
