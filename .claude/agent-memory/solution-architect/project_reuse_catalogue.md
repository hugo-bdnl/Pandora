---
name: project-reuse-catalogue
description: Reuse catalogue for the native engine (2026-10-16), D30b quality-first rule, key verified facts (FSR4 no Vulkan, Gaia BY-NC, WGSL fusion), owner questions O1-O4 pending
metadata:
  type: project
---

Catalogue written 2026-10-16: docs/architecture/catalogue-reutilisation.md (input to platform ADR, not an ADR).

Owner rule D30b (2026-10-16): quality non-negotiable (physics fidelity, numeric precision, rendering, fluidity,
latency) FIRST, then minimal CPU/GPU. A perf gain with any degradation is not recommendable; costly-but-exact is OK.
Upscaling only in native-AA mode (1.0x) and only if no measurable degradation.

**Why:** owner wants best supported/optimized libs but never at quality cost.
**How to apply:** tag every brick Q0/Q+/Qc/Q-; rank Q0/Q+ first; approximations (Barnes-Hut, FMM, lossy textures,
temporal AA) need a bounded, tested threshold and a fidelity label (ENF-22/EF-44).

Surprising verified facts (2026-10-16): FidelityFX SDK 2.x has no Vulkan ("currently not supported"), FSR 3.1 Vulkan
+ MIT only in SDK 1.1.4; FSR 4 for RDNA2 announced early 2027; Gaia data = CC BY-NC 3.0 IGO; WGSL spec allows
reassociation and fusion (no way to forbid) while SPIR-V NoContraction does; rayon reduce order unspecified vs oneTBB
parallel_deterministic_reduce; Rust crate `highway` is HighwayHash, not Google Highway; Rapier enhanced-determinism
and Jolt CROSS_PLATFORM_DETERMINISTIC (~8% slower) give cross-platform determinism.

C5 note proposed unchanged (Rust 4 / C++ 5): gap concentrated in rendering/asset libs, closable by FFI.
Pending owner: O1 Gaia (rec A accept NC), O2 closed binaries as options (rec B), O3 FFI in Rust (rec A), O4 BCn with
perceptual threshold (rec A). Related: [[project-native-platform-study]].
