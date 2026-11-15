# P6b : débit des masses-tests avant et après la détection de contact (b11, indicatif)

**Statut : indicatif, pas la campagne Q3.** Machine de développement partagée (bruit de 10 à 20 % d'une exécution à
l'autre ; seul le minimum de plusieurs exécutions alternées est comparable).

## Protocole

- Test : `cost_per_simulated_year` de `crates/sim/tests/p3_testmass_perf.rs` (`#[ignore]`), 10^4 masses-tests
  héliocentriques (80 % ceinture, 15 % Kuiper, 5 % croiseuses de Mars), scène R1, 1PN, ε = 1e-9, 1 an après une chauffe
  de 0,1 an.
- Commande (release) : `cargo nextest run --release -p pandora-sim --locked --run-ignored only -E 'test(cost_per_simulated_year)' --no-capture`.
- « Avant » : commit `37d5741` (étape 0, découpe de `propagator.rs`, comportement identique au dernier commit de P5) ;
  « après » : le commit de P6b. Exécutions alternées avant / après dans le même état de machine, une arborescence git
  par côté.

## Résultats

| Grandeur | Avant | Après | Écart |
|---|---|---|---|
| Sous-pas par an et par masse-test | 12,44 | 12,44 | 0 (aucune trajectoire sans contact ne change) |
| Évaluations de force par sous-pas | 26,1 | 26,1 | 0 |
| ns par évaluation, 1 fil, minimum de 6 exécutions | 141 | 145 | + 2,8 % |
| ns par évaluation, 1 fil, médiane de 6 exécutions | 147 | 150,5 | + 2,4 % |
| ns par évaluation (cumulé sur les fils), 6 fils, minimum de 5 exécutions | 253 | 264 | + 4,3 % |
| ns par évaluation (cumulé sur les fils), 6 fils, médiane de 5 exécutions | 258 | 276 | + 7 % |

Lecture : les nombres de sous-pas et d'évaluations (déterministes) sont identiques ; le surcoût est celui du test
intra-sous-pas du primaire (une évaluation de la position du primaire en fin de sous-pas et un filtre sans racine carrée
par sous-pas, plus la gestion de la liste des candidats). À 1 fil il reste dans la bande de ± 5 % du plan ; à 6 fils la
médiane dépasse la bande, mais la dispersion des exécutions d'une même version (253 à 267 avant) est du même ordre :
**à confirmer par la campagne Q3 sur machine au repos.**

Détail des exécutions successives (ns par évaluation, 10^4 masses-tests, 1 fil), avant : 141, 141, 147, 147, 149, 153 ;
après : 145, 147, 148, 153, 153, 154. À 6 fils, avant : 253, 255, 258, 261, 267 ; après : 264, 274, 276, 281, 285.
