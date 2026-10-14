# Variante rs — Rust + wgpu (spec 002)

Prototype jetable de départage. Squelette du lot L0 : fichiers racine **gelés** (toute modification passe par
l'orchestrateur, exécutée par le propriétaire, hors parallèle).

Toutes les commandes se lancent depuis `proto/rs/`, via `python proto/tools/logged.py --variant rs ...`, avec `--locked`.

| Action | Commande |
|---|---|
| Test (commande unique) | `cargo nextest run --workspace --locked` |
| Lint | `cargo clippy --workspace --all-targets --locked -- -D warnings` puis `cargo fmt --check` |
| Licences | `cargo deny --locked check licenses bans sources` |
| Release | `cargo build --workspace --release --locked` |

## Versions figées (`Cargo.lock`)

Chaîne : Rust 1.99.0 (`rust-toolchain.toml`), edition 2024, cargo-nextest 0.9.148, cargo-deny 0.20.2.

| Crate | Version | Usage |
|---|---|---|
| wgpu | 30.0.1 (wgpu-hal 30.0.1, naga 30.0.1) | Graphique, validation WGSL (test) |
| ash | 0.38.0+1.3.281 (version de wgpu-hal) | Trappe Vulkan (GT) |
| winit | 0.30.13 | Fenêtre |
| egui / egui-wgpu / egui-winit | 0.36.2 | UI de mesure |
| glam | 0.34.1 | Maths (coords, app, render uniquement ; interdit dans sim, procgen : voir clippy.toml) |
| log | 0.4.x | Messages de validation wgpu-hal |
| rayon | 1.12.0 | Parallélisme (noyau `per-target`) |
| libm | 0.2.16 | `sim::det_math` (D3) |
| sha2 | 0.10.9 | Hachages (D7, procgen) |
| serde / serde_json | 1.x / 1.0.154 | JSON |
| clap | 4.6.7 | CLI |
| image | 0.25.10 (png seul) | Textures, captures |
| bytemuck 1.25.2, pollster 0.4.0 | | Tampons GPU, exécution async |

## Arborescence

- `crates/sim` (physics-dev) : `ias15`, `coefficients`, `compensated_sum`, `constants`, `forces`, `det_math`, `scene`, `state_hash`, `runner`.
- `crates/procgen` (physics-dev) : `generator`, `hash`, `order`.
- `crates/sim-cli` (physics-dev) : binaire `pandora-sim` (`args`, `run_cmd`, `procgen_cmd`).
- `crates/coords` (render-dev) : `universe_pos`.
- `crates/app` (render-dev) : binaire `pandora-proto` ; `cli`, `body_source`, `camera`, `metrics`, `ui`, `window`, `scenario/*`.
- `crates/render` (render-dev) : `device`, `depth`, `timestamps`, `validation`, `frame_graph`, `hal_trap` (seul `unsafe`),
  `planet/`, `atmosphere/`, `tonemap/` (G3), `stars/`, `galaxy/` (G4) ; shaders WGSL dans `shaders/<passe>/`
  (tout `*.wgsl` est validé automatiquement par `tests/shaders_valid.rs`).

## Déterminisme (§ 2.4)

- D1/D2 : aucun `rustflags`, `target-cpu` ni `target-feature` dans `.cargo/config.toml` ; test `sim/tests/fma_guard.rs`.
- D3 : `clippy.toml` interdit les transcendantes `f64` et `mul_add` ; `sim::det_math` (libm) est le seul accès.
  `coords`, `app`, `render` lèvent l'interdiction (`#![allow(clippy::disallowed_methods)]` en tête de `lib.rs`) : hors chemin déterministe.
- Profils : `dev` et `test` en opt-level 2 / 3 (tests numériques) ; ne change pas la sémantique flottante.
