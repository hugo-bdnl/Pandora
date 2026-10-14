---
name: project-native-platform-study
description: Native pivot platform study + dual prototype (D28 accepted 2026-10-15); spec 002 written; orchestrator choices (weighting A, wgpu+as_hal, determinism same binary/machine); decision grid
metadata:
  type: project
---

Study 2026-10-15: docs/architecture/etude-plateforme-native.md. Scores R-W 85, R-A 84, C-V 76, C-L 66 (agent criterion 20).
Accepted: D28 (dual prototype Rust+wgpu vs C++20+Vulkan-Hpp/VMA, language chosen on measurements), D29 (tooling installed:
Vulkan SDK 1.4.363.0, RenderDoc 1.46, Tracy 0.14.1, nextest 0.9.148, vcpkg + clang-cl in VS Build Tools 2026, Python 3.12.10, Node 25).
Orchestrator settled Q2-Q4: weighting A; Rust layer = wgpu + raw Vulkan via as_hal; determinism required same binary/same
machine, rules keep any-x86-64 possible.

Spec 002 written 2026-10-15: docs/specs/002-prototype-departage-natif.md. Key choices I made there:
P-1 elimination at TOL-20 (1 m at +1 yr, 1 km at +100 yr), 1 m at 100 yr = alert only; Hillaire 2020 atmosphere both;
WGSL (rs) vs GLSL->glslc (cpp); C++ transcendentals via vendored portable libm because MSVC x64 CRT dispatches FMA3
implementations per CPU (MS Learn _set_FMA3_enable); fixed SplitMix64 procgen for cross-variant hash check; root build files
frozen after L0, all deps declared up front, --locked; per-agent target/build dirs via logged.py; agents of one variant may not
read the other; Rust-only trap lot GT excluded from agent comparison. Decision grid: recompute study grid replacing only
C1 (index IA), C6 (IT), C7 (IP); |delta| < 5 = tie -> Rust recommendation.

**Why:** owner must choose Rust vs C++ (D23) on measurements; agents write all code so compile-time error detection weighs most.
**How to apply:** after Q4 results, apply spec 002 § 9 and write the platform ADR (replaces ADR-0001/0002/0006/0007, partially
ADR-0003: reverse-Z + i64 cells of 2^40 m + f64 offset). EF-08 snapshot policy to define in that ADR within ENF-04.
Related: [[project-adr-cadrage]], [[reference-stack-evidence]].
