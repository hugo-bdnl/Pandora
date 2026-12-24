# Pandora

*Documentation en français : [docs/](docs/README.md) (guide utilisateur : [docs/guide-utilisateur.md](docs/guide-utilisateur.md)).*

A native, photorealistic universe simulator that starts from the **real** sky, and in which physics computes everything.

![Earth limb at 400 km, rendered by Pandora](measurements/r2/1_earth_limb_400km.png)
![Saturn and its rings](measurements/r2/3_saturn_rings.png)

*Reference captures of the E1.1 renderer (1920x1080, validated by the owner and used as image-diff references).*

## What it is, and why

Pandora is a desktop simulator written in Rust with wgpu. It loads the real solar system (JPL Horizons ephemerides),
integrates it as a true N-body system, and lets you change it: edit the mass, radius, position or velocity of any body,
remove or create one, fire a meteor at the Moon, and read a quantified impact report.

Existing tools each cover part of this: NASA Eyes has real data but no action on the physics, SpaceEngine has a
procedural universe but analytic orbits, Universe Sandbox has N-body but no explorable universe
([comparison and sources](docs/00-cadrage/vision.md#différenciation)). Pandora aims at all of it.

Principles (from [the vision](docs/00-cadrage/vision.md)):

- **Real first.** Every physical constant or initial value cites its source (JPL, IAU, NASA). No value from memory.
- **Honest.** Each value carries its provenance: real, derived, generated, created, modified, estimated, speculative.
- **Consequences you can read.** An event produces an observable, quantified result, even a tiny one.
- **Reproducible.** Same seed, same event log, same version: same result. Replay reads the log; it never calls an AI.
- **You create and provoke, you do not govern.** The long-term goal (E5 to E10, not built yet) is life and
  civilizations whose decisions come from an AI choosing among actions the physics engine has checked as feasible
  (energy, distance, delta-v, light time). The AI never produces a physical quantity
  ([place of the AI](docs/00-cadrage/perimetre.md#place-de-lia-e5-à-e10)).

## Current status

Phase: **E1 and E2.1 closed**; next is E2.2 (living stars), being scoped. Live status: [docs/STATUS.md](docs/STATUS.md).

Working today (E1.1, see the [validation report](docs/specs/003-e1.1-systeme-solaire-natif.validation.md)):

- Real solar-system bodies from JPL ephemerides (2026-01-01 start; range 1976-01-01 to 2076-12-31), Newton + 1PN
  gravity, IAS15 integrator, real star background (Gaia DR3 and Hipparcos), textured planets, atmosphere, rings.
- Four events (modify, remove, spawn, impact) with an impact report, save and load, English and French UI.
- Validation against JPL Horizons: barycentric position error for Mercury to Mars measured at 0.23 km after 1 year,
  2.6 km after 10 years, 42 km after 100 years, against thresholds of 1, 10 and 100 km (`TOL-01` in
  [tolerances.md](docs/physics/tolerances.md)). Thresholds are marked provisional there.
- E1.1 acceptance: 56 criteria, 54 PASS, 1 accepted deviation (CA-07), 1 recorded (CA-83); full test gate 1921/1921
  ([STATUS](docs/STATUS.md)).

Added by E1.2 (see the [validation report](docs/specs/004-e1.2-lunes-ombres-eclipses.validation.md)):

- 12 moons in real N-body (Io, Europa, Ganymede, Callisto, Titan, Triton, Charon, Miranda, Ariel, Umbriel, Titania,
  Oberon), oblate planets (J2/J4), body axes and rotation, shadows and eclipses.
- 10 years after the start date, against JPL Horizons: Earth-Moon eclipse times within 44.1 s (target 60 s) and Galilean
  shadow transits within 12.8 s (target 120 s).
- E1.2 acceptance: 70 criteria, 64 PASS, 3 recorded, 3 accepted deviations; full test gate 2719/2719.
- [Acceptance video](https://github.com/hugo-bdnl/Pandora/releases/tag/e1.2-video-0.1.1).

Added by E2.1 (see the [validation report](docs/specs/005-e2.1-createur.validation.md)):

- Create stars and planets from a form with presets, a size comparison and a 3D orbit preview, near the Sun or in an
  isolated system; several stars light the scene, and created planets get a generated surface.
- E2.1 acceptance: 44 criteria PASS, 1 of them without its planned video (owner decision); full test gate 3051/3051.

### Roadmap

One deliverable at a time, in strict order; each ends on a measured milestone
([details](docs/00-cadrage/perimetre.md#feuille-de-route)). E1 and E2.1 exist.

| Stage | Goal |
|---|---|
| E1 | Native solar system and events (closed) |
| E2 | Create planets and stars, with physical consequences |
| E3 | Procedural galaxy and exploration at all scales |
| E4 | Surfaces and environments |
| E5 | Habitability, primitive biosphere, placed beings, AI foundation |
| E6 | Evolution of life |
| E7 | Civilizations decided by an AI |
| E8 | Geopolitics |
| E9 | Space expansion |
| E10 | Speculative physics (optional) |

## How it is built

A Cargo workspace of 17 crates ([layout](docs/architecture/workspace-e1.1.md)):

| Crate | Role |
|---|---|
| `coords` | Multi-scale coordinates and camera views |
| `sim` | IAS15 integrator, forces, collisions, test masses |
| `procgen` | Deterministic procedural generation by seed |
| `model` | Objects, quantities, provenance |
| `events` | Event envelope, registry, scheduler, log |
| `content` | Object categories, event types, impact model |
| `data` | Loaders for ephemerides, bodies, test masses, star catalogue |
| `scenario` | Versioned JSON scenario format |
| `world` | Regions by fidelity level, time, snapshots |
| `render`, `navigation`, `ui`, `i18n`, `win-dialog` | wgpu renderer, camera, egui interface, Fluent translations, native file dialog |
| `app` | The `pandora` executable |
| `sim-cli`, `lab` | Headless simulation CLI; measurement and static-rule tests |

Determinism is enforced, not hoped for: static rules D1 to D7, a guard against fused multiply-add, and a build
without fast-math are checked by the test suite (see `cargo nextest` below). Architecture decisions are recorded as
ADRs: [index](docs/adr/README.md), for example [ADR-0010](docs/adr/0010-plateforme-native-rust-wgpu.md) (Rust and
wgpu) and [ADR-0021](docs/adr/0021-journal-evenements-monde-annulation.md) (state = anchor + event log).

## AI-assisted engineering

Pandora is built by one developer working with a team of Claude Code agents defined in
[`.claude/agents/`](.claude/agents): an orchestrator plus specialists (product-owner, solution-architect,
astrophysicist, physics-dev, render-dev, ui-dev, qa-engineer, reviewer, tech-writer). The process is written down:

- The owner makes only the big decisions; each is traced in
  [decisions-owner.md](docs/00-cadrage/decisions-owner.md) (D01 to D134).
- One independent `reviewer` pass per work lot; the astrophysicist reviews any change to a constant or tolerance.
- The full test gate runs before every commit; nothing is "done" without test output or a measurement.
- Agent activity is measured: `python tools/agent_metrics/cli.py update` writes
  [measurements/agent-metrics-e1.2.csv](measurements/agent-metrics-e1.2.csv) (usage in [tools/README.md](tools/README.md)).

## Build and run

Target platform: Windows 11 x64. Rust 1.99 or later (edition 2024). Commands run from the repository root, always
with `--locked`.

```
cargo install cargo-nextest cargo-deny --locked
cargo build --workspace --locked
cargo run --locked -p pandora-app --bin pandora
```

Tests (tests, dependency graph, static rules, FMA guard, `cargo deny`):

```
cargo nextest run --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo fmt --check
```

The lint step also runs a stricter clippy pass on the deterministic crates; the exact command is in
[CLAUDE.md](CLAUDE.md). Measurement harness (Python 3.12, standard library only):
`python -m unittest discover -s tools -t tools`.

### Heavy data not in git

A fresh clone lacks two generated sets (see `.gitignore`):

- **Native textures** (`assets/textures/*.ktx2`): downloaded and built by `tools/textures/build_textures.py`
  ([instructions](tools/textures/README.md)).
- **Full test-mass set** (`data/testmasses/full/`): about 14 hours of Horizons requests
  ([tools/data/README.md](tools/data/README.md), [ADR-0019](docs/adr/0019-masses-tests-binaire-f64-hors-git.md)).
  A smaller sample set is versioned.

## Documentation

- [Vision](docs/00-cadrage/vision.md) and [scope and roadmap](docs/00-cadrage/perimetre.md)
- [Physics models, constants, tolerances](docs/physics/README.md) and [validation protocols](docs/physics/validation.md)
- [Architecture decision records](docs/adr/README.md)
- [User guide (French)](docs/guide-utilisateur.md)
- [Full index](docs/README.md)

## License

Code: MIT OR Apache-2.0, at your option ([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)).

Data and assets are **not** covered by the code licence; they keep their own, listed file by file in
[assets/LICENSES.md](assets/LICENSES.md) and summarised in [NOTICE](NOTICE). In particular the star catalogue
(Gaia DR3 and Hipparcos, ESA) is CC BY-NC 3.0 IGO: non-commercial use only, and any product embedding it inherits
that restriction. Solar System Scope textures are CC BY 4.0. NASA, USGS and JPL imagery and data have no formal
licence (public domain in the US). This project is not endorsed by NASA.
