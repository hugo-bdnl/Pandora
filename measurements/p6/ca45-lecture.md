# CA-45 : lecture des mesures (P6f)

Fichiers de mesure : `ca45-summary.md` et `ca45-latency.csv` (CANONIQUES : protocole § 6.1 révisé, présentation à 60 Hz,
exécution 2), `ca45-summary-60hz-run1.md` / `ca45-latency-60hz-run1.csv` (60 Hz, exécution 1),
`ca45-summary-1ms.md` / `ca45-latency-1ms.csv` (variante à 1 ms, protocole d'origine), `ca45-decomposition.md` (monde
seul). Les lignes « Commande » des fichiers citent les suffixes d'origine (`-60hz`, `-60hz-run2`, vide pour la variante à
1 ms), renommés depuis. Tous : machine de développement NON mise au repos,
jeu complet, 6 fils, 1 an/s, 20 essais par classe, départ au 1er janvier 1976 (voir l'en-tête de
`crates/world/tests/p6f_ca45_latency.rs` : 40 essais de ~2 s à 1 an/s ne tiennent pas dans la plage du monde, 1976 à 2077,
depuis 2026 ; le coût du monde ne dépend pas de la date).

## Verdict

**TENU.** Mesure de référence du 2026-11-12 (owner, machine au repos, arbre propre, commit `d95c262`) : médianes 0,103 s (MasseTest) et 0,137 s (Massif), marge de 3,6 à 4,8, 40 essais sur 40 avec image exacte. Les lignes ci-dessous sont les exécutions provisoires (machine non au repos) qui ont motivé le passage à 60 Hz.

| Variante | MasseTest (médiane / max) | Massif (médiane / max) | Critère médiane <= 0,5 s |
|---|---|---|---|
| Variante à 1 ms (protocole d'origine, `-1ms`) | aucune image exacte pour 14 essais sur 20 : médiane infinie | aucune image exacte pour 19 essais sur 20 | **NON TENU** (non mesurable : voir ci-dessous) |
| Présentation à 60 Hz, exécution 1 (`-60hz-run1`) | 0,098 s / 0,155 s | 0,172 s / 1 essai sur 20 sans image exacte (image quelconque : 0,396 s) | tenu, marge de 2,9 à 5 |
| Présentation à 60 Hz, exécution 2 (provisoire, fichiers dans le commit `d95c262`) | 0,105 s / 0,155 s | 0,172 s / 0,222 s | tenu, marge de 2,9 à 4,8 |
| **Présentation à 60 Hz, mesure de référence (`ca45-summary.md`)** | 0,103 s / 0,104 s | 0,137 s / 0,140 s | **tenu**, marge de 3,6 à 4,8 |

Le plan § 6.1 est révisé à 60 Hz (la cadence de 1 ms n'est pas mesurable). Le critère est tenu avec une marge d'un facteur 3
à 5 à la cadence réelle du produit, où l'image est plus grossière : elle peut ajouter jusqu'à
17 ms à la latence relevée (U3 refait la mesure avec l'interface).

## Pourquoi la présentation à 1 ms ne se mesure pas

Une image (`publish_reporting`, 14 corps et 10 000 masses-tests) coûte 3,5 à 5,7 ms (médiane 4,6 ms) sous le verrou du
monde (`ca45-decomposition.md`). À 1 ms le fil de présentation appelle `latest_into` sans pause : il tient le verrou presque
tout le temps, le fil de simulation est affamé et le monde prend des centaines de jours de retard sur l'horloge
(colonne « avance du monde à l'envoi » du CSV : jusqu'à -1311 j). Aucune image n'est alors exacte (`latest_into` faux :
l'instant présenté dépasse celui du monde), et le protocole exige une image exacte. Le monde seul fait 2,408 à 2,541 an/s
(`ca45-decomposition.md`), donc la cause n'est pas le débit de production mais l'occupation du verrou par la présentation.
Sur la variante à 1 ms, l'image quelconque d'instant >= `t_e` (celle que verrait l'utilisateur) arrive en médiane 0,106 s
(MasseTest) et 0,169 s (Massif) : le résultat n'est pas mauvais, c'est la condition « image exacte » qui ne peut pas se
vérifier.

## Où part la latence (présentation à 60 Hz)

| Terme | MasseTest | Massif |
|---|---|---|
| Notice `EventApplied` reçue (médiane) | 0,017 s (une image) | 0,133 s |
| Première image exacte d'instant >= `t_e` (médiane) | 0,098 à 0,105 s | 0,172 s |
| Avance du monde sur la date présentée à l'envoi | de 17 à 32 j | de -7,6 à 32 j |
| Saut d'horloge à l'application | 0 | de 0 à 19,9 j (anneau vidé, horloge ramenée au premier instant lisible) |

- MasseTest : l'événement est appliqué à la tranche suivante du monde (17 ms, une image de présentation) ; l'essentiel du
  reste est l'attente de la date présentée, qui doit rattraper `t_e` : le monde a au plus 32 j d'avance (`MAX_LEAD_S`), soit
  32 j / (365,25 j/s) = 88 ms à 1 an/s. Latence ~ avance / facteur + une image : c'est la conception d'ADR-0009 (avance bornée
  à un bloc de 32 j), pas un défaut.
- Massif : la notice vient à 0,133 s (coût d'application d'un événement massif, mesuré à 56 à 100 ms contre 5 à 43 ms pour une
  masse-test, `ca45-decomposition.md`) ; l'horloge est ramenée jusqu'à 19,9 j en arrière (ADR-0022 « Effets »), ce qui
  retarde la première image exacte d'autant (jusqu'à 55 ms de plus à 1 an/s).
- Un essai Massif sur 20 (exécution 1, essai 21, avance du monde à l'envoi de -7,6 j : le monde était derrière l'horloge)
  n'a pas eu d'image exacte dans la fenêtre ; l'image quelconque est venue à 0,396 s.

## Constat pour la suite

La lecture d'une image coûte ~4,6 ms de verrou du monde avec le jeu complet, soit ~28 % du temps à 60 Hz. C'est un terme à
suivre pour CA-80 (débit à 1 an/s avec la présentation) ; il explique que le monde rattrape l'horloge de justesse après un
événement massif (essai 21).
