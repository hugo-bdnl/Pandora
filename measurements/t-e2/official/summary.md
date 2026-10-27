# T-E2 mesure officielle CA-12 / CA-01 (machine au repos, séquentielle)
HEAD 52cdec1 (feat/e1.1-systeme-solaire), rustc/cargo 1.99.0, nextest 0.9.148, AMD64 Family 25 Model 80, 12 coeurs logiques.
Mesuré dans un clone neuf du dépôt local (arbre propre), car le dépôt de travail a docs/STATUS.md modifié (le harnais exige un arbre suivi propre).
Cache cargo ~/.cargo/registry déjà présent (648 entrées cache) : pas de téléchargement mesuré.

## CA-12 (harnais `build --reps 5 --target-dir <neuf>`), seuil 15 s
| Série | (a) commentaire | (b) instruction | arbre propre / sans -dirty |
|---|---|---|---|
| 1 | 2,8 s | 3,0 s | PASS / PASS |
| 2 | 2,9 s | 3,0 s | PASS / PASS |
| 3 | 2,8 s | 2,9 s | PASS / PASS |
Verdict : PASS (marge x5).

## CA-01 (clone neuf, cible supprimée entre chaque), seuil 5 min
| Exécution | code | durée totale (compilation incluse) | tests seuls |
|---|---|---|---|
| 1 | 0 | 140,0 s | 15,9 s |
| 2 | 0 | 140,1 s | 16,1 s |
| 3 | 0 | 140,4 s | 16,0 s |
Plus lente : 140,4 s (2 min 20). 419 passés, 1 ignoré. Verdict : PASS.
Clippy workspace all-targets -D warnings : code 0, 0 avertissement (31 s). `cargo fmt --check` : code 0.
Note : un premier jeu de 3 exécutions (durée non chronométrée, `bc` absent) a donné 16,0 s de tests, rc 0 ; non retenu pour les durées.
