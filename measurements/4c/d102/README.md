# D102 : mesures des optimisations du débit physique (lot 4c d'E1.2)

Mesures de développement (non officielles : pas la campagne `tools/q4c`), PC au repos, build `release`, mêmes binaires de banc
(`crates/world/tests/e12_4c_bench.rs`, 4 états compilés puis lancés en rondes alternées). Aucun réglage système changé.

## États comparés

| État | Commit | Contenu |
|---|---|---|
| `base` | `9c87b46` (HEAD du lot 4c avant D102) | référence |
| `new` | `37784c2` | + sortie de la bissection de l'ellipsoïde au point fixe |
| `s1` | `890b644` | + pré-filtre rigoureux des recherches de contact et de Roche des membres |
| `s2` | `19895dc` | + masses-tests en 4 fragments par fil (équilibrage) |

## Méthode

- **CA-157** (`ca157_rate_at_5_years_per_s_*`, hôte réel, 5 ans/s demandés, 26 corps dont 12 lunes, 10^4 masses-tests) : 3 rondes ;
  dans chaque ronde les 4 états se suivent. Le débit est quantifié par la cadence des lectures de l'hôte (pas de 0,01 an/s environ).
- **CA-156** (`ca156_test_mass_cost_e11_against_product`, le banc complet : 4 mondes entrelacés, 10 rondes, 1 et 6 fils) : 2 passes,
  les états dans l'ordre `base, new, s1, s2` puis `s2, s1, new, base`. Le monde avance en `s/an` ; `e12 avec` est le temps total du
  produit avec masses-tests (inverse du débit du monde seul).
- Charge CPU relevée avant chaque lancement (5 échantillons à 1 s, `load_before` dans `raw/`), plan d'alimentation et processus dans
  `raw/environment.txt`. Plan actif : « Utilisation normale » ; les services SteelSeries (Engine, Prism, Sonar) tournent en fond
  (3 % d'un cœur à eux trois). La base de la machine a baissé : B0 rejoué à 2,33 an/s à 6 fils le 2026-12-21 contre 3,18 le 2026-11-25
  (même résultat sur le code de l'époque, `505303a`, reconstruit).

## CA-157 : débit atteint (an/s, médiane des 3 rondes)

| État | 1 fil | 6 fils |
|---|---|---|
| `base` | 0,505 | 0,845 |
| `new` (ellipsoïde) | 0,536 | 0,907 |
| `s1` (+ pré-filtre) | 0,732 | 1,371 |
| `s2` (+ équilibrage) | **0,742** | **1,690** |

Rondes brutes : `raw/ca157-one_thread.log`, `raw/ca157-six_threads.log`.

## CA-156 : coût du monde et des masses-tests (s par an simulé, médianes)

Monde du produit avec masses-tests (`e12 avec`), puis sans (`e12 sans`, massifs et sous-systèmes), 1 fil / 6 fils, passe 1 :

| État | e12 avec | e12 sans |
|---|---|---|
| `base` | 1,955 / 1,173 | 1,164 / 0,766 |
| `new` | 1,863 / 1,109 | 1,059 / 0,696 |
| `s1` | 1,332 / 0,720 | 0,515 / 0,322 |
| `s2` | 1,337 / 0,587 | 0,517 / 0,323 |

Coût des masses-tests (CA-156, `avec - sans`), 1 fil / 6 fils, E1.1 puis E1.2, et rapport E1.2 / E1.1 des médianes (passes 1 et 2) :

| État | E1.1 | E1.2 | Rapport E1.2 / E1.1 |
|---|---|---|---|
| `base` | 0,633 / 0,308 | 0,792 / 0,409 | 1,25 / 1,33 (passe 2 : 1,26 / 1,33) |
| `s2` | 0,646 / 0,198 | 0,821 / 0,264 | 1,27 / 1,33 (passe 2 : 1,27 / 1,33) |

**CA-156 reste en échec** : le rapport appariés par ronde va de 1,17 à 1,38 selon l'état (seuil 1,2), avant comme après. Aucune des trois
optimisations ne touche le rapport des coûts des masses-tests à 1 fil (le terme zonal de la Terre et de Mars, D113, coûte 0,06 s/an,
le reste vient de la règle P-B) ; l'équilibrage baisse les deux coûts à 6 fils dans la même proportion (E1.1 0,308 -> 0,198,
E1.2 0,409 -> 0,264). Sorties brutes : `raw/ca156-*.log` (passe 1) et `raw/ca156-pass2-*.log` (passe 2). La passe 1 de `s2` a été
recopiée à la main depuis la sortie de la console (le fichier d'origine avait été écrasé par un lancement arrêté aussitôt).

## Mémoire

Pic de l'ensemble de travail du banc CA-157 à 6 fils (`PeakWorkingSet64`, 2 mesures chacune) : `s1` 229 et 236 Mio, `s2` 241 et 244 Mio
(+5 à +15 Mio pour 24 fragments au lieu de 6).

## Identité bit à bit

- Tests : `crates/sim` (ellipsoïde, contact et Roche des membres avec et sans filtre), `crates/world/tests/d102_prefilter.rs` (Io-Europe,
  Titan en chute radiale, entrée de Roche de Titan, deux frôlements de Saturne, une année calme : journal et hachage identiques avec et
  sans filtre), `crates/world/tests/d102_fragments.rs` (hachage et journal identiques à 1, 2, 3, 6 et 24 fils).
- GOLDEN (`d93_publish_state.rs`) inchangées ; `cargo nextest run --workspace --locked` : 2656 passés ; niveau lent
  (`-p pandora-sim -p pandora-world -p pandora-sim-cli --ignore-default-filter -E "not default()"`) : 33 passés.
