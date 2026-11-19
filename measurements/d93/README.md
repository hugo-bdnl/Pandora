# D93 : coût de la publication sous le verrou du monde

Commit de base : `35e665d` (arbre de travail modifié : correctif D93 non commité). Date des mesures finales : 2026-11-19.
Machine : poste de développement (Windows 11, 12 fils logiques), profil `release`, aucune autre charge lancée pendant les
bancs finaux. Banc : `crates/world/tests/d93_publish_state.rs` (jeu complet : 14 corps et 10 000 masses-tests, 2026-01-01
+ 40 j).

## Commandes

```
cargo nextest run -p pandora-world --release --locked --run-ignored ignored-only -E 'test(d93_publish_cost)' --test-threads 1 --no-capture
cargo nextest run -p pandora-world --release --locked --run-ignored ignored-only -E 'test(d93_host_presenter)' --test-threads 1 --no-capture
```

- `d93_publish_cost` : 20 appels de chauffe puis 400 appels de `World::publish` à T0 + 25 j ; médiane et p99.
- `d93_host_presenter` : hôte réel (fil `pandora-host`), facteur 1 an/s, présentation à 165 Hz comme le produit, 3 s de
  chauffe puis 20 s mesurées ; durée de `latest_into` (attente du verrou comprise), part d'images dont l'instant diffère
  de l'instant voulu (`sim_stale`, définition de `metrics::is_stale`) et débit présenté en an/s.

## Avant (commit de base, correctif retiré)

Obtenu en exécutant les mêmes bancs sur le code d'avant : `publish` 3 runs, `host_presenter` 2 runs ; les fichiers
`crates/world/src` du correctif ont été restaurés à l'état du commit de base (`git checkout`) le temps des runs, le fichier
de banc étant non suivi donc inchangé. Ces chiffres viennent de la session de développement, pas d'un run propre
supplémentaire.

| Grandeur | Valeur |
|---|---|
| `publish_reporting`, médiane | 3,86 / 3,84 / 3,88 ms |
| `publish_reporting`, p99 | 5,74 / 4,66 / 5,04 ms |
| `latest_into`, médiane | 4,63 / 4,46 ms |
| `latest_into`, p99 | 11,25 / 9,99 ms |
| images périmées | 28,8 % / 27,0 % |
| débit présenté | 1,000 / 1,000 an/s |

## Après (code final : lecture par lot parallèle, `refresh` échantillonné hors du verrou du cache)

`publish_reporting` : mesures du run précédent sans autre charge (le code de `publish` n'a pas changé depuis).
`latest_into` : 3 runs sur le code final, 1 an/s.

| Grandeur | Valeur |
|---|---|
| `publish_reporting`, médiane | 0,577 / 0,459 / 0,482 ms |
| `publish_reporting`, p99 | 1,075 / 0,775 / 1,090 ms |
| `latest_into`, médiane | 0,730 / 0,729 / 0,759 ms |
| `latest_into`, p99 | 4,83 / 4,65 / 4,73 ms |
| images périmées | 16,3 / 16,2 / 16,0 % |
| débit présenté | 1,000 / 1,000 / 1,000 an/s |
| reculs de l'instant affiché | 226 / 227 / 227 |
| recul max (p99) | 18,0 (17,8) / 17,9 (17,8) / 18,0 (17,9) j |
| retard max sur l'instant voulu | 22,6 / 24,5 / 24,6 j |

## Lecture

- La réduction de `publish_reporting` vient de la lecture par lot et de sa parallélisation sur le pool rayon global
  (lecture polynomiale, conversion en position d'univers, résolution des masses-tests), pas d'un échantillonnage hors du
  verrou du monde : la publication se fait toujours sous ce verrou, plus courte. Le temps de calcul cumulé sur tous les
  fils n'a pas baissé autant que le temps mural du fil de rendu.
- Les images périmées restantes (16 %) viennent des tranches de physique de 32 jours (25 à 50 ms) pendant lesquelles
  le monde est tenu : la présentation n'attend que 4 ms (`PRESENTER_PATIENCE`) et se replie sur le cache.
- Variabilité : des runs faits pendant d'autres compilations donnaient 0,8 à 1,0 ms pour `publish` ; les chiffres
  ci-dessus sont ceux du run sans autre charge.
- Banc hors produit : pas de GPU, pas d'interface. Le CPU actif du produit (CA-84) se mesure par la campagne Q3.

## Borne de report (mécanisme retiré)

Un report de l'échantillonnage de l'image de secours quand la présentation attend le verrou avait été essayé, avec un
facteur `MAX_SAMPLE_AGE_FACTOR` de 1, 2 ou 3 x `CACHE_REFRESH`. Conclusion : il ne rapporte rien de mesurable et le
facteur 3 dégrade la fluidité ; le mécanisme est retiré, `produce` rafraîchit comme avant D93 (chaque `CACHE_REFRESH`,
image comprise). Mesures qui l'ont justifié (release, 165 Hz, 3301 images ; reculs : instant affiché inférieur à celui
de l'image précédente ; retard : max de instant voulu - instant affiché) :

| Facteur | Warp | `latest_into` méd. (ms) | p99 (ms) | périmées | reculs | recul max (j) | retard max (j) |
|---|---|---|---|---|---|---|---|
| 1 | 1 an/s, 3 runs | 0,769 à 0,782 | 4,55 à 4,79 | 16,3 à 16,5 % | 225 à 228 | 17,9 à 18,0 | 22,7 à 24,4 |
| 2 | 1 an/s, 3 runs | 0,750 à 0,779 | 4,65 à 4,81 | 15,8 à 16,1 % | 225 à 228 | 17,8 à 17,9 | 22,7 à 24,3 |
| 3 | 1 an/s, 3 runs | 0,782 à 0,797 | 4,56 à 4,64 | 15,7 à 16,0 % | 226 à 227 | 18,1 / 26,6 / 26,7 | 22,8 / 31,0 / 31,5 |
| 1 | 5 ans/s, 1 run | 0,842 | 5,40 | 40,1 % | 162 | 64 | 1459 |
| 3 | 5 ans/s, 1 run | 0,804 | 4,86 | 39,1 % | 247 | 256 | 1319 |

À 5 ans/s le débit physique est de 1,8 an/s ; le retard max y est dominé par la physique.

## Question ouverte

Environ 225 reculs de l'instant affiché par run (un par tranche de production), de 17,8 j chacun, quel que soit le
réglage du cache : plancher dû aux tranches de 32 j pendant lesquelles le monde est tenu et la présentation se replie sur
l'image de secours. Correctif structurel : lire les polynômes hors du verrou du monde (partager les blocs du propagateur
de masses-tests par `Arc` dans `sim`, vue de publication prise en microsecondes).
