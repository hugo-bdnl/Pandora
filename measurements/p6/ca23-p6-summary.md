# CA-23, volet P6 : 10 ans avec un événement de chaque type, bit-identique (ENF-08)

**Verdict : TENU** (jeu complet de 10 000 masses-tests, 5 processus distincts, un seul hachage D7).

- Machine : AMD Ryzen 5 5500 (6 coeurs, 12 fils logiques), 16 Go de RAM, Windows 11 Pro 10.0.26300. Machine de
  développement non mise au repos (le chronométrage n'est qu'indicatif ; le critère porte sur les bits).
- Commit : `b31616d906ec2ae23f35143e0dfd5f7f31657472-dirty` (champ `commit` des sorties JSON : HEAD de la compilation,
  arbre avec modifications non commitées). Binaire : `cargo build --release --locked -p pandora-sim-cli`.
- Script : `crates/sim-cli/tests/fixtures/ca23-p6-script.json` (11 entrées), départ 2026-01-01 00:00 TDB (`--t0` par
  défaut, 820 497 600 s), 10 années juliennes.
- Commande (une par exécution, processus distinct, depuis la racine du dépôt) :
  `target/release/pandora-sim events --data . --script crates/sim-cli/tests/fixtures/ca23-p6-script.json --years 10
  --threads <n> --testmasses full`
- Sorties JSON brutes : `ca23-p6-runs.txt` (une ligne `###` de commande et de durée, puis la sortie complète).

## Résultats

| Exécution | Fils | Durée murale (s) | `state_hash` |
|---|---|---|---|
| 1 | 6 | 5,06 | `d98cf477e2fd732183fdd3e143516acc45c95583396f17667948def821f4b10d` |
| 2 | 6 | 4,88 | identique |
| 3 | 1 | 10,52 | identique |
| 4 | 3 | 6,45 | identique |
| 5 | 2 | 7,88 | identique |

Compteurs identiques aux cinq exécutions : 13 événements au journal, 13 appliqués, 0 ignoré, 1 impact, 1 avertissement
de Roche. Instant final 1 136 073 600 s TDB.

Journal (identique hors `id` et `seq` des événements de simulation, qui sont propres à chaque exécution et non
reproductibles par construction, ADR-0023 point 4) :

| Jour | Type | Origine | Contenu |
|---|---|---|---|
| 5 | `modify-body` | utilisateur | GM de Pallas (corps massif) × 2 |
| 8 | `modify-body` | utilisateur | masse de la masse-test 1048576 : 5e9 kg (sans gravité, EF-03) |
| 20 | `spawn-body` | utilisateur | roc de 1 km, repère relatif à la Terre (survol à ~0,52 `a_fluide`) |
| 20 + 2,3 h | `tidal-warning` | simulation | issu du survol ci-dessus |
| 40 | `spawn-body` | utilisateur | météore visé sur la Lune (R = 10 m, 20 km/s, b = 0,7071), impact visé au jour 50 |
| 50 + 0,12 s | `impact` | simulation | issu du tir visé (`t_c` = `t_i` + 0,123 s) |
| 60 | `spawn-body` | utilisateur | astéroïde massif de 1e17 kg, repère barycentrique, 3 au |
| 70 | `spawn-body` | utilisateur | météore (masse-test) de 1e7 kg, repère barycentrique |
| 120 | `remove-body` | utilisateur | retrait de l'astéroïde massif |
| 125 | `remove-body` | utilisateur | retrait de la masse-test 1048577 du jeu |
| 200 | `set-fidelity` | utilisateur | région 0 vers `Frozen` |
| 260 | `set-fidelity` | utilisateur | région 0 de retour en `NBody` |
| 400 | `modify-body` | utilisateur | GM de Jupiter × 1,01 |

Les trois trajectoires de `spawn-body` (barycentrique, relative, visée) y figurent, pour des masses-tests et un corps
massif.

## Preuves au niveau du monde (mêmes fichiers, `Rewind` et `Cancel` compris)

Test `ca23_p6_ten_years_rewind_and_cancel_is_bit_identical_on_the_full_set` de
`crates/world/tests/p6f_determinism.rs` (`#[ignore]`, 75 s) : monde construit avec `solar_system_origin()`, script joué,
puis `Rewind` à T0 + 15 j (avant le survol du jour 20 et l'impact du jour 50) et ré-avance, puis `Cancel` du premier événement. Configurations 6, 6, 1 et 3 fils :

- direct : `d98cf477e2fd732183fdd3e143516acc45c95583396f17667948def821f4b10d` ;
- après `Rewind` puis ré-avance : même hachage (ADR-0021 preuve 1) ;
- après `Cancel` du premier événement : `3c0903113ddc7f54e8dbd540f32c1dbdabccffcc0e56774a017dfadb2a3ca817`, égal au hachage du
  script joué directement SANS cette entrée ; identique aux 4 configurations.

Depuis le correctif de l'origine (la CLI construit la région avec `solar_system_origin()`, comme le monde), le hachage de la
CLI ÉGALE celui du monde (`d98cf477…`) : mêmes bits par deux chemins indépendants (CLI en 5 processus, test du monde en
6/6/1/3 fils). Test rouge puis vert : `the_cli_hash_equals_the_hash_of_a_production_built_world`.

La même preuve sur l'échantillon de 18 masses-tests est dans la suite normale (`p6f_events_cli.rs`,
`p6f_determinism.rs`, quelques secondes).
