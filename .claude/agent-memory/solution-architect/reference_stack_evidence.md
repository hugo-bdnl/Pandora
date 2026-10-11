---
name: reference-stack-evidence
description: Verified facts (2026-10-11) for the stack ADR - NASA Eyes engine, Horizons CORS, REBOUND WASM, WebGPU support, Babylon floating origin
metadata:
  type: reference
---

Checked 2026-10-11 during stack framing (no ADR yet, nothing accepted by owner):

- NASA Eyes web (eyes.nasa.gov/apps/solar-system/): JPL in-house engine "Pioneer" on top of three.js (bundle sets `data-engine="three.js r..."`, uses logarithmicDepth, Float64, "DynamoController" = pre-baked streamed trajectory data). Old 2013 Eyes was Unity plugin.
- JPL Horizons API (ssd.jpl.nasa.gov/api/horizons.api): no Access-Control-Allow-Origin header -> not callable from browser directly; needs build-time bake or proxy.
- REBOUND: official emscripten/WASM builds of C examples run on rebound.hanno-rein.de.
- WebGPU: Chrome/Edge 113+, Firefox 141 on Windows, Safari 26 (web.dev, nov 2025).
- Three.js WebGPURenderer: reversed depth not ported (forum, late 2025); log depth disables early-Z.
- Babylon.js 9.0: experimental LargeWorldRendering (useHighPrecisionMatrix + useFloatingOrigin).
- Headless WebGPU screenshots unreliable (black canvas); use headed + GPU or WebGL fallback for visual tests.

Re-verify before citing in an ADR if months have passed. Related: [[stack-decision]] (pending owner).
