# Banc d'entrée B0 (ADR-0029 § 8, lot 0d de la spec 004)

Prototype `pandora-b0` (`crates/lab/src/b0/`), hors du chemin déterministe : il chronomètre et écrit des rapports ;
l'état physique vient de `pandora-sim` (`subsystem`, `testmass`). Données : `data/horizons-500b.json` (script
`extract_horizons.py`, Horizons `500@b`), scène E1.1 de `data/`.

**État : campagne officielle faite le 2026-11-25 au commit `505303a`** (`runs/official/`, machine de référence « PC owner :
Ryzen 5 5500, RX 6700, Windows 11 Pro », au repos, arbre propre, build `release`). Toutes les lignes mesurées sont PASS
(tableau ci-dessous). **Verdict B0 global (CA-97) : PASS, prononcé par l'owner le 2026-11-25 (D120).**

`runs/dev/` garde les mesures de développement (non officielles : machine non déclarée ou non au repos, arbre modifié), dont
celles qui ne font pas partie de la campagne : piste (b) (`runs/dev/far/`, `b0-5-tmcost-raccord-far.md`) et contrôle moyen
d'accélération (`b0-far-accel.md`, commande `far-check`). Elles ne valent pas verdict.

## Campagne officielle

Conditions : machine au repos (aucun autre processus lourd, pas de rendu GPU), arbre git propre (`git status` sans fichier
suivi modifié), build `release`, `PANDORA_MACHINE` renseignée (sinon l'en-tête du rapport porte « mesure non officielle »).

```
$env:PANDORA_MACHINE = "<nom de la machine de référence>"
cargo run --release --locked -p pandora-lab --bin pandora-b0 -- all --out measurements/b0/runs/official
```

**La campagne se lance avec `all`, et seulement ainsi.** `all` relève une seule fois l'identité du run (machine, commit, arbre
propre) avant la première commande, puis enchaîne les neuf commandes avec leurs paramètres officiels : `steps`, `scheme`,
`ablation`, `throughput`, `det`, `read`, `tm-cost`, `dissolve`, `tol53` (le rejeu de TOL-53 dure environ 30 min à 6 fils). Les
rapports sont écrits dans `measurements/b0/runs/`, fichiers suivis par git : des commandes lancées une par une trouvent, dès la
deuxième, un arbre modifié par les rapports de la précédente, et leurs rapports sortent « non officiels ». Valider ensuite les
rapports par un commit `chore(measurements): ...`.

Les lignes sans mesure de temps (B0-1, B0-3, B0-4, rejeu TOL-53) sont déterministes et ne dépendent pas de la charge ; B0-2,
B0-5, B0-6 (débit) et B0-7 (lecture) en dépendent.

## Lignes de B0 (CA-90 à CA-97) : résultats officiels (2026-11-25, commit `505303a`)

| Ligne | Commande | Résultat officiel | Rapport (`runs/official/`) | Verdict |
|---|---|---|---|---|
| B0-1 pas par an (CA-90) | `steps`, `ablation` | Global 291 (oracle 290, + 0,3 %) ; Jupiter 7 880 (7 411, + 6,3 %) ; Saturne 826 (825) ; Uranus 9 478 (9 275, + 2,2 %) ; Neptune 2 233 (2 491, − 10,4 %) ; Pluton 2 055 (2 058) ; bloc à 26 corps 9 276 contre 9 271 (avec Miranda, D112), + 0,05 %. Écarts de Jupiter, Uranus, Neptune expliqués par le repère (critère PRS23 sans l'accélération solaire de la planète) : [tolerances.md, « B0-1 »](../../docs/physics/tolerances.md#lunes-sous-systèmes-et-aplatissement-e12) | `b0-1-steps.md` l. 10 à 17 ; `b0-1-ablation.md` | PASS : accepté par l'astrophysicist le 2026-11-25 |
| B0-2 débit (CA-91) | `throughput` | E1.2 (12 lunes, P-B, 10 000 masses-tests) : **1,205 an/s à 1 fil** (min 1,198), **3,180 an/s à 6 fils** (min 3,177) ; référence E1.1 : 2,177 et 8,239. J2 de la Terre et de Mars sur les masses-tests (D113) non porté par le prototype : coût final prouvé par CA-150 | `b0-2-throughput.md` l. 8, 12 à 15 | PASS (ENF-05 ≥ 1 an/s, médiane) |
| B0-3 écart bloc (CA-92) | `scheme` | TOL-66 : pire barycentre 3,628 km à + 10 ans (Jupiter, seuil 10) ; pire lune 0,162 km (Miranda, seuil 10) ; autres corps 0,023 km (Cérès, seuil 2). Écart à Horizons (alerte TOL-63) : toutes les lunes sous l'alerte sauf Obéron, 5,84 / 59,09 km contre 2 / 15 (hypothèse Puck, test au lot 1 : [TOL-63](../../docs/physics/tolerances.md#lunes-sous-systèmes-et-aplatissement-e12)) | `b0-3-scheme.md` l. 10 à 35 ; l. 41 à 52 | PASS (TOL-66) ; alerte TOL-63 d'Obéron présentée (C7), pas un échec |
| B0-4 déterminisme (CA-93) | `det` | Hachages identiques à 1, 2, 3 et 6 fils (2 000 masses-tests, 1 an) ; global d'E1.2 identique avec et sans sous-systèmes | `b0-4-det.md` l. 10 à 17 | PASS |
| B0-5 masses-tests (CA-94) | `tm-cost` | Jeu d'E1.1 (D111) : rapport des minima **×1,078 à 1 fil**, **×1,123 à 6 fils** ; médianes appariées 1,078 et 1,105 ; dispersion des rapports appariés 1,071 à 1,088 (1 fil) et **0,987 à 1,187** (6 fils, marge faible) ; sous-pas 1,0000 / 1,0025, évaluations de force 0,9999 / 1,0019. Population de contrainte (moitié autour de Jupiter, borne haute, hors jeu d'E1.1) : ×1,746 et ×1,951, information | `b0-5-tmcost.md` l. 12 à 15 | PASS (seuil D111 ×1,2) |
| Rejeu de TOL-53 (D110, D118, raccord C²) | `tol53` | Cas 1, 2, 4 : pire 5,080 m (Lune × 30) ; Soleil × 1,5 / × 1,75 / × 2 : 0,637 / 1,334 / 1,727 m ; retrait du Soleil 0,140 m ; dissolution 0,006 m ; `dt_max` égal à l'attendu partout. Cas 3 : 0,192 / 0,091 m (Jupiter 0,5 / 1,5 `R_PB`), 0,052 / 0,000 m (Saturne). Détail : [evenements-corps-massifs.md § 6.3](../../docs/physics/evenements-corps-massifs.md#63-dt_max-après-un-événement) | `b0-5-tol53.md` l. 10 à 49 | PASS (seuil 40 m) |
| B0-6 dissolution (CA-95) | `dissolve` | Jupiter, 6 fils, 10 000 masses-tests : débit 3,511 an/s avant, 0,162 an/s après (consigné) ; pas du global 258 → 7 398 par an ; `dt_max` des masses-tests 0,5 j après ; saut 0,500 ulp, `Σ GM` = 0 | `b0-6-dissolve.md` l. 12 à 22 | PASS (TOL-69) ; débit consigné |
| B0-7 lecture, snapshot (CA-96) | `read` | Projection de `latest_into`, boucle serrée : 0,261 ms (seuil 0,45) ; 81 places : 405,0 Mio (plafond 512). À la cadence de l'hôte : 0,552 ms, au-dessus de 0,45 ms ; le point de départ de l'ADR-0028 (0,55 ms) dépassait déjà 0,45 ms avant les lunes, le surcoût des 12 membres est de 0,0016 ms. **Décision owner** | `b0-7-read.md` l. 10 à 19 | PASS sur la référence en boucle serrée ; cadence de l'hôte : information, à l'owner |
| Verdict B0 (CA-97) | — | — | — | **PASS, prononcé par l'owner le 2026-11-25 (D120 ; Miranda gardée, D121)** |

## Rejeu de TOL-53 (D110, D118, raccord C²) : modèle et lecture

Modèle du produit : raccord quintique C² des membres sur [`R_PB`, 1,25 `R_PB`] (poids `w` par nœud,
[lunes-et-aplatissement.md § 5.1](../../docs/physics/lunes-et-aplatissement.md#51-r_pb)), plafond de pas `dt_in` avec
anticipation (boucle sur `delta`, `d_min` en ligne droite, plancher `0,1 R_H`), limiteur de rencontre sur les membres des
systèmes retenus. TOL-53 est une erreur de pas : règle et référence ont la **même loi de force** (référence : chaque sous-pas
plafonné à 1 j ou au quart du plafond de la règle). Les événements sur le GM d'un système changent aussi le GM de ses membres
vus par les masses-tests (`Region::scale_pb_gm`). Soleil × 10 (hors domaine) n'est pas rejoué.

### Produit contre vérité (D119 : information publiée, sans seuil)

Écart du produit à la « vérité » (membres toujours vus, `R_PB` infini) au pas de la référence, pire masse-test, + 20 ans
(`b0-5-tol53.md` l. 10, 19 à 21, 42 à 45) :

| Cas | Écart |
|---|---|
| Témoin | 27,3 m |
| Soleil × 1,5 / × 1,75 / × 2 | 367,4 / 793,9 / 806,1 m |
| Cas 3, Jupiter 0,5 / 1,5 `R_PB` | 160,8 / 42,4 m |
| Cas 3, Saturne 0,5 / 1,5 `R_PB` | 198,1 / 104,5 m |

Publié en [precision-annoncee.md § 8](../../docs/physics/precision-annoncee.md#8-lunes-et-planètes-au-corps-e12). La piste (b)
(quadripôle moyen au-delà de `R_PB`), qui réduisait cet écart, est mesurée en développement et non retenue (D119) :
[lunes-et-aplatissement.md § 5.3](../../docs/physics/lunes-et-aplatissement.md#53-piste-b--champ-lointain-quadripolaire-moyen-mesurée-non-retenue-d119).
