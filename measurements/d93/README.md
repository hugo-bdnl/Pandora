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

# D94 : vue de publication immuable (ADR-0028, étapes 3 et 4)

Arbre de travail non commité au-dessus de `4ca8578`. Date des mesures : 2026-11-19. Même machine et même méthode que
D93 (profil `release`, jeu complet de 14 corps et 10 000 masses-tests, présentation à 165 Hz, 3 s de chauffe puis 20 s).

## Commandes

```
cargo nextest run -p pandora-world --release --locked --run-ignored ignored-only -E 'test(d93_publish_cost)' --test-threads 1 --no-capture
cargo nextest run -p pandora-world --release --locked --run-ignored ignored-only -E 'test(d93_host_presenter)' --test-threads 1 --no-capture
PANDORA_D93_YEARS_PER_S=5 cargo nextest run ... -E 'test(d93_host_presenter)' ...   # 5 ans/s
```

`d93_publish_cost` mesure maintenant trois choses : `World::publish` (sous verrou), `PublishView::publish` et la
construction de la vue (`World::publication_view`, sur le fil physique). `d93_host_presenter` imprime en plus
`D94_HOST_VIEWS` (vues retirées tenues, octets copiés par vue, octets partagés avec le propagateur).

## Coût de la publication et de la construction de la vue (hors hôte, machine au repos, boucle serrée)

| Grandeur | Avant D93 | D93 | D94 |
|---|---|---|---|
| `World::publish`, médiane | 3,86 ms | 0,46 à 0,58 ms | 0,27 / 0,29 ms |
| `World::publish`, p99 | 4,66 à 5,74 ms | 0,78 à 1,09 ms | 0,40 / 0,48 ms |
| `PublishView::publish`, médiane (p99) | sans objet | sans objet | 0,257 / 0,259 ms (0,45 / 0,42) |
| Construction d'une vue, médiane (p99) | sans objet | sans objet | 0,059 / 0,060 ms (0,08 / 0,10) |

La construction (0,06 ms, cible 0,3 ms) comprend la copie de l'anneau et des indices locaux : pas besoin de partager
`locals` par `Arc` (point b de l'étape 2), ni de mesurer l'anneau à part (point c : son clone est dans les 0,06 ms).

## Hôte, `d93_host_presenter`, 1 an/s (3 runs) et 5 ans/s (1 run)

| Grandeur | Avant D93 | D93 | D94, 1 an/s | D94, 5 ans/s |
|---|---|---|---|---|
| `latest_into`, médiane | 4,63 / 4,46 ms | 0,730 / 0,729 / 0,759 ms | **0,507 / 0,536 / 0,552 ms** | 0,381 ms |
| `latest_into`, p99 | 11,25 / 9,99 ms | 4,83 / 4,65 / 4,73 ms | 1,77 / 1,97 / 1,80 ms | 2,61 ms |
| images périmées | 28,8 / 27,0 % | 16,3 / 16,2 / 16,0 % | **0 / 0 / 0 %** | 41,2 % (physique trop lente) |
| reculs de l'instant affiché | | 226 / 227 / 227 | **0 / 0 / 0** | 0 |
| retard max sur l'instant voulu | | 22,6 / 24,5 / 24,6 j | 0 / 0 / 0 j | 1731 j (physique : 1,8 an/s) |
| débit présenté | 1,000 an/s | 1,000 an/s | 1,000 / 1,000 / 1,000 an/s | 1,800 an/s |
| vues retirées tenues (max) | | | 1 / 1 / 1 | 1 |
| octets copiés par vue | | | 444 152 | 451 592 |
| sortie dense partagée avec le propagateur | | | 12,2 Mo | 12,2 Mo |

Cible de l'ADR : `latest_into` médiane <= 0,40 ms, p99 <= 1,0 ms. Seuil d'arrêt : 0,45 ms. **Non atteint** : 0,51 à
0,55 ms et p99 de 1,8 à 2,0 ms à 1 an/s ; images périmées, reculs, retard et débit atteignent leur cible.

## Ventilation du coût de `latest_into` (seuil d'arrêt dépassé)

Mesurée par un chronométrage temporaire des trois phases de `Reading::publish_reporting` (retiré ensuite), hôte à
1 an/s, 3797 appels, moyenne par appel :

| Phase | Moyenne par appel |
|---|---|
| lot de région (`positions_into` : lecture des polynômes des 10 000 masses-tests, pool rayon global) | 391 µs |
| conversion en position d'univers (parallèle, par entrée du plan) | 153 µs |
| rassemblement dans l'image (série, 10 000 entrées) | 79 µs |
| total des trois phases (la médiane de `latest_into` du même run est 0,543 ms) | 623 µs |

Autres mesures qui situent la cause :

| Condition | `latest_into` médiane | p99 |
|---|---|---|
| boucle serrée sans pause, machine au repos (`d93_publish_cost`, `PublishView::publish`) | 0,257 ms | 0,45 ms |
| hôte, 1 an/s (physique par rafales de 25 à 50 ms) | 0,51 à 0,55 ms | 1,8 à 2,0 ms |
| hôte, physique quasi arrêtée (`PANDORA_D93_YEARS_PER_S=0.001`) | 0,645 ms | 0,89 ms |
| hôte, 5 ans/s (physique continue, cœurs occupés) | 0,381 ms | 2,61 ms |

Lecture : la concurrence avec la physique (R1) n'est pas la cause, puisque le cas où la physique est arrêtée est le plus
lent et celui où elle tourne sans relâche le plus rapide. Le travail utile est de 0,26 ms ; le reste (0,25 à 0,4 ms) vient
de la présentation cadencée à 165 Hz : à chaque image les fils du pool rayon global ont dormi 6 ms et doivent être
réveillés (et leurs cœurs relancés), ce que la boucle serrée et le cas à 5 ans/s n'ont pas. Pistes non essayées, pour
l'architecte : lecture en série à partir du plan (R1, aucun réveil de fil, mais environ 12 fois plus de travail sur le fil
de rendu) ; ou écriture parallèle directe dans `test_mass_positions` (retire la phase de conversion séparée et le
rassemblement série, au plus 230 µs sur 620) ; ou pool dédié maintenu éveillé.

## Équivalence de bits et invariants

- `published_state_is_unchanged_by_d93` : les empreintes `GOLDEN` (T0 + 25 j et instant du monde) sont rendues par
  `World::publish` ET par `PublishView::publish`.
- `published_state_matches_the_per_object_reads`, `published_state_with_a_created_object_matches_the_per_object_reads` :
  même cas par le monde et par la vue.
- `d94_publish_view` (I1, I2, I4, I5), `d94_host_view` (publication par l'hôte, libération des vues par le `Worker`,
  aucune attente pendant un rejeu de 10 ans sous le verrou).

## Étape A de l'amendement 1 (une passe, sans lot, position seule)

Mesures `d93_publish_cost` (release, boucle serrée, 400 appels, tampon `FrameState` réutilisé) et `d93_host_presenter`
(1 an/s, 3 runs), même machine.

| Grandeur | Avant | Après |
|---|---|---|
| `PublishView::publish` médiane / p99 | 0,257 / 0,408 ms | **0,144 / 0,232 ms** (seuil 0,20) |
| `World::publish` médiane | 0,267 ms | 0,281 ms (chemin du lot, inchangé) |
| `latest_into` hôte, médiane | 0,51 à 0,55 ms | 0,331 / 0,313 / 0,319 ms |
| `latest_into` hôte, p99 | environ 1,4 à 1,6 ms | 1,456 / 1,519 / 1,533 ms |
| Images périmées, débit, reculs | 0 %, 1,000, 0 | 0 %, 1,000, 0 |
| Plan de lecture partagé | 560 840 o | 692 344 o (plan direct : +131 504 o) |

Bits : `GOLDEN` de `d93_publish_state.rs` inchangées (monde et vue), `d94_publish_view` vert,
`eval_record_position` testé contre `eval_record` (2000 enregistrements, bits égaux). Le chemin direct ne sert que sans
objet créé, tout localisé et lisible, sur les vues N-corps ; sinon le lot garde l'ordre des erreurs et les objets omis.

## Étape B de l'amendement 1 (pipeline d'une image : `request_frame` / `take_frame`, fil `pandora-sampler`)

Date : 2026-11-20. Banc `d94_host_pipeline` (`crates/world/tests/d93_publish_state.rs`), release, jeu complet, hôte réel,
présentation à 165 Hz (6,06 ms), 3 s de chauffe puis 20 s (3301 images). Par image : `take_frame` (chronométré), travail
de préparation jusqu'à 2,06 ms après le début de l'image, lecture de l'horloge et `request_frame` (soit environ 4 ms
avant la récupération suivante), travail d'encodage de 1,0 ms (calcul pur) pendant que le fil d'échantillonnage travaille.

```
cargo nextest run -p pandora-world --release --locked --run-ignored ignored-only -E 'test(d94_host_pipeline)' --no-capture
PANDORA_D93_YEARS_PER_S=5 PANDORA_D94_WARMUP_S=1 PANDORA_D94_WINDOW_S=7 PANDORA_D94_BASELINE_S=0 cargo nextest run ... # 5 ans/s
```

| Grandeur | Seuil | 1 an/s, 3 runs | 5 ans/s (fenêtre de 7 s) |
|---|---|---|---|
| `take_frame`, médiane | <= 0,05 ms | **0,0006 / 0,0006 / 0,0006 ms** | 0,0003 ms |
| `take_frame`, p99 | | 0,0015 / 0,0015 / 0,0014 ms | 0,32 ms (images en retard) |
| images en retard (le fil de rendu a attendu) | <= 2 % | **0,39 / 0,39 / 0,61 %** (13 / 13 / 20 images) | 2,34 % |
| attente médiane des images en retard | | 0,18 / 0,21 / 0,21 ms | 0,32 ms |
| calcul du fil d'échantillonnage, médiane / p90 / p99 / max | | 0,335 / 0,42 / 1,52 à 1,59 / 5,2 à 5,6 ms | 0,36 / 1,07 / 4,5 / 5,6 ms |
| images périmées (`sim_stale`) | 0 % | 0 / 0 / 0 % | 100 % (physique limitée à 1,8 ans/s, comme avant : l'horloge devance le monde) |
| reculs de l'instant affiché | 0 | 0 / 0 / 0 | 0 |
| débit présenté | >= 0,999 an/s | 1,000 / 1,000 / 1,000 an/s | 5,001 an/s |

R4 (le fil d'échantillonnage préempte-t-il le fil de rendu ?) : durée du travail de 1,0 ms du fil de rendu à la cadence,
avec et sans échantillonnage concurrent (physique en marche dans les deux cas), à 1 an/s : médiane 0,797 / 0,794 / 0,776
ms sans, 0,763 / 0,746 / 0,738 ms avec (rapport 0,94 à 0,96) ; p99 0,89 à 0,98 ms sans, 1,11 à 1,13 ms avec. Aucune
inflation de la médiane ; une queue un peu plus épaisse (+0,15 ms au p99, non attribuable avec ce banc : il n'y a pas de
GPU ni de pilote). À 5 ans/s : médiane 0,73 ms avec (référence 0,70 ms mesurée dans un run antérieur), p99 1,73 ms.
Pas de pool borné adopté : la décision revient à la trace Tracy du produit (`ca80-tracy`, étape D).

Comparaison : coût du fil de rendu avant (`latest_into`, médiane 0,31 à 0,33 ms, p99 1,5 ms) et après (`take_frame`,
0,0006 ms, p99 0,0015 ms) ; l'échantillonnage (0,335 ms) se fait pendant l'attente de synchronisation.

## Revue D94/D95, cinq constats mineurs corrigés (2026-11-20)

- `d93_publish_cost` (release) : `World::publish` 0,265 ms (p99 0,410), `PublishView::publish` 0,130 ms (p99 0,237), construction d'une vue 0,060 ms ; le tampon des points n'est plus vidé avant la passe directe (aucune réécriture série de 10^4 valeurs), bits inchangés.
- `d94_host_pipeline` à 1 an/s (1 run) : `take_frame` médiane 0,0008 ms (p99 0,0017), images en retard 20 / 3301 (0,61 %), périmées 0 %, reculs 0, débit 1,000 an/s ; calcul du fil d'échantillonnage médiane 0,313 ms (p99 1,57). Sans régression par rapport à l'étape B.
