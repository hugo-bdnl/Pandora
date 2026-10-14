---
name: project-native-platform-study
description: Native pivot (D22-D27) platform study 2026-10-15 - Rust+wgpu recommended (85) vs C++/Vulkan (76); dual prototype plan; owner PC toolchain/GPU facts; nothing accepted yet
metadata:
  type: project
---

Study written 2026-10-15: docs/architecture/etude-plateforme-native.md (status: étude, owner decision pending; no ADR yet).
Recommendation: Rust + wgpu 30 with wgpu-hal/ash escape hatch; scores R-W 85, R-A 84, C-V 76, C-L(Diligent) 66;
agent criterion weight 20. Proposed dual time-boxed prototype (P-R Rust+wgpu, P-C C++/Vulkan-Hpp+VMA), ~9.5 agent-days each.
Architecture proposals: i64 cells of 2^40 m + f64 offset; reverse-Z infinite D32 replaces log depth (=> new ADR must
partially replace ADR-0003); physics on CPU; determinism rules (no FMA contraction, libm, fixed-order sums).
EF-08 snapshot policy to be redefined in the platform ADR within ENF-04 (4 GB VRAM / 4 GB RAM).

Owner PC facts (measured 2026-10-15): RX 6700 driver 26.8.1 has mesh shader, RT pipeline, ray query, sparse, shaderFloat64;
Rust 1.99 msvc, VS Build Tools 2026 (MSVC 14.50, CMake 4.1.2, Ninja, ASan) already installed; no Vulkan SDK.
Owner decisions D26 (60 fps default quality all stages, ultra >= 30) and D27 (out-of-domain creation allowed, flagged).

**Why:** owner must choose Rust vs C++ (D23); agents write all code so compile-time error detection weighs most.
**How to apply:** check docs/adr/README.md and decisions-owner.md for the owner's choice (Q1-Q4 of the study) before
writing the platform ADR. Related: [[project-adr-cadrage]], [[reference-stack-evidence]].
