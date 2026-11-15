# U2f, § 6.1 : coût de l'interface par image

Sortie de `crates/ui/tests/u2f_cost.rs` (données brutes : `ui-cost.csv`, dernière des 3 exécutions).

- **Machine** : AMD Ryzen 5 5500 (6 cœurs / 12 threads), 16 Go, Windows 11 Pro 10.0.26300, `rustc 1.99.0`, profil `release`, machine au repos (un seul cargo, `CARGO_BUILD_JOBS=6`).
- **Commit** : `94eea9a` plus `crates/ui/tests/u2f_cost.rs` (non commité).
- **Commande** : `CARGO_BUILD_JOBS=6 cargo nextest run -p pandora-ui --release --locked --run-ignored ignored-only -E 'test(u2f_cost)' --no-capture`
- **Protocole** : `egui::Context` sans fenêtre (GPU absent), 1920 x 1080, scène de référence (14 corps), Terre sélectionnée (panneau ouvert), 64 notices. Par cas : 200 images de chauffe puis 2 000 mesurées, chacune = `Ui::frame` + `Context::tessellate` (durées en microsecondes). Les cas sont cumulatifs : `search_closed` ajoute la recherche « sa » ; `credits_open` ajoute les crédits ouverts avec le vrai `assets/LICENSES.md` (14 181 octets).

| Cas | médiane (us) | p99 (us) | max (us) | Verdict (médiane <= 1 000, p99 <= 1 500) |
|---|---|---|---|---|
| `panel` (Terre, 64 notices, recherche vide, crédits fermés) | 527 | 1 013 | 1 467 | tenu |
| `search_closed` (recherche « sa », crédits fermés) | 498 | 704 | 815 | tenu |
| `credits_open` (recherche « sa », crédits ouverts) | 1 283 | 2 048 | 4 530 | hors critère de base, **consigné, non bloquant** (p99 <= 3 000 : tenu) |

Dispersion sur 3 exécutions : `panel` médiane 525 à 545 us, p99 800 à 1 013 us ; `search_closed` médiane 498 à 511 us, p99 704 à 780 us ; `credits_open` médiane 1 263 à 1 288 us, p99 1 927 à 2 094 us, max 2 815 à 4 530 us.

## Observations

- Les deux cas sans crédits tiennent le critère avec de la marge (médiane ~0,5 ms, p99 <= 1,0 ms).
- Ouvrir les crédits ajoute ~0,75 ms à la médiane (rendu Markdown de 14 Ko, remis en page à chaque image) ; p99 ~2,0 ms. C'est la fenêtre des crédits, ouverte ponctuellement, donc non bloquant selon le § 6.1.
- Le cas `panel` a des p99 et max un peu plus bruités que `search_closed` (pic de 1,0 à 1,5 ms sur une image isolée) : bruit d'ordonnanceur, non reproductible d'une exécution à l'autre.
- Le coût est mesuré CPU seul : sans soumission wgpu (rendu des maillages), donc c'est le coût `ui` du budget, pas l'image complète.

## Correctif proposé (non appliqué, aucun critère bloquant n'est dépassé)

Si l'on veut ramener `credits_open` sous 1 ms de médiane : ne dessiner que les lignes visibles du Markdown (découper `LICENSES.md` par blocs et utiliser `ScrollArea::show_rows` ou `show_viewport`) au lieu de tout mettre en page à chaque image. Gain estimé : le coût devient proportionnel à la partie visible (une fraction de 14 Ko), soit vraisemblablement ~0,2 à 0,4 ms de médiane en plus du reste. Non profilé en détail : estimation à confirmer.
