---
name: a0-e1-1-workspace-adrs
description: A0 of spec 003 (2026-10-20) - native workspace layout, API contract, ADR-0011..0018 all Proposé; key design choices and pending owner points
metadata:
  type: project
---

A0 delivered 2026-10-20 (not committed): docs/architecture/workspace-e1.1.md, contrat-api-e1.1.md; ADR-0011..0018 Proposé.

Key choices (why in each ADR):
- Crates: coords, sim, procgen, model, events, content, data, scenario, world, sim-cli, render, navigation, i18n, ui, app (+bin pandora), lab (bin pandora-lab).
  Core/content split: mechanism in model/events/world, built-in categories + event types in `content` with single `builtin()` registration (ENF-09/25 diff proof).
  render depends only on coords (E2: integrator edit never recompiles render/ui). CameraView lives in coords.
- 0011 object model = Category trait registry + BTreeMap property bag of Quantity, immutable Arc store (ECS rejected: needs reflection).
- 0012 provenance enum inside every Quantity; sources interned (data/sources.json). Speculative covers D27 "hors domaine" (to confirm).
- 0013 fidelity = independent regions (origin UniversePos + local f64), no inter-region forces in E1.1; switch via `set-fidelity` event.
- 0014 scenario JSON serde strict; neither initial state nor created objects embedded (rebuilt from data + replay); MAX_BYTES = 5e6, take(MAX+1).
- 0015 snapshots: same classes as web, 4.3 MB each (52 f64/test mass), 81 places ~350 MB, hard cap 512 MiB.
- 0016 i18n fluent-bundle 0.16.0; 0017 `pandora-lab` bin via app::Driver; with a Driver, run() starts no World/host (E1-E4 after R0 only); Tracy behind `profiling` feature, never enabled in a Cargo.toml.
- Rev 2 (adversarial review, same day): per-file ownership in workspace § 3 (no 'gelé'); win-dialog crate (MessageBoxW via windows-sys 0.52 already pulled by winit) = new unsafe exception needing reviewer; stars = static data::StarCatalog not ObjectStore; Object.state_provenance; errors carry MessageKey.
- 0018 P-1: keep ADR-0004; ANISE deferred (Ceres/Pallas/Vesta need sb441-n16.bsp 615.8 MB; ANISE 1.0.0-beta 2026-10-19 API churn).

**How to apply:** check docs/adr/README.md for acceptance before relying on these; update this memory when owner accepts.
Open: W-1 packaging lot owner, W-2 large KTX2 in git, W-3 single writer of assets/LICENSES.md. Related: [[adr0010-rust-wgpu]].
