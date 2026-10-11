# Validation 001 — Prototype de performance

Date : … | Commit : … | Opérateur : qa-engineer | Données brutes : tests/perf/results/<dossier>/

Statut : modèle (lot L2), aucune valeur mesurée. Rempli aux lots L4 (porte physique) et L5 (campagne).

## Configuration (CA-30)
| CPU | GPU | Pilote | RAM | OS | Chrome | Cœurs logiques | Timer query GPU | Écart vs relevé 2026-10-11 |
|---|---|---|---|---|---|---|---|---|
| … | … | … | … | … | … | … | … | … |

Écran principal de l'owner : 165 Hz (déclaré le 2026-10-12) ; passé au harnais par `--display-hz` (défaut 165) pour la détection du verrouillage vsync.

Accélération matérielle (obligatoire, vérifiée par le harnais à chaque run) :
- Chrome stable installé (`channel: "chrome"`), mode headed, 1920×1080, DPR 1, drapeaux `--disable-gpu-vsync --disable-frame-rate-limit` (sauf CA-35), `--force-device-scale-factor=1`, `--window-size=1920,1080`, `--remote-debugging-port=9333` (lecture seule : tas des Workers, pid du processus GPU).
- Aucun drapeau GPU supplémentaire n'est nécessaire (`--use-angle=d3d11`, `--enable-gpu`, `--ignore-gpu-blocklist` testés le 2026-10-11 : même rendu, `ANGLE (AMD, AMD Radeon RX 6700 (0x000073DF) Direct3D11 vs_5_0 ps_5_0, D3D11)`). Le Chromium embarqué de Playwright n'est pas utilisé.
- Chaque JSON brut consigne `gpu.unmaskedRenderer` (`WEBGL_debug_renderer_info`), `gpu.featureStatus` et `gpu.devices` (CDP `SystemInfo.getInfo`, équivalent de `chrome://gpu`). **Un run dont le renderer ne contient pas « RX 6700 » (ou contient SwiftShader / llvmpipe / Basic Render) est INVALIDE : fichier `*.INVALID.json`, exclu des tableaux, listé par `summarize`.**
- Disponibilité de `EXT_disjoint_timer_query_webgl2` : relevée au 2026-10-11 (dry run) : oui ; à reconfirmer dans `config.json` de la campagne.

Runs invalides : …

## Micro-banc (CA-31)
| Cas | Node (interactions/s) | Worker (interactions/s) | Hypothèse 1–3 × 10⁸ |
|---|---|---|---|
| … | … | … | … |

## Porte physique
| CA | Contrôle | Configuration | Mesuré | Seuil (TOL-xx) | PASS/FAIL |
|---|---|---|---|---|---|
| CA-10 | Kepler e = 0, 1000 périodes | … | … | TOL-16 | … |
| CA-11 | Kepler e = 0,9, 10,37 P et 1000 P | … | … | TOL-17 | … |
| CA-12 | Réversibilité e = 0,9, 10 périodes | … | … | TOL-18 | … |
| CA-13 | Énergie / moment cinétique, 10 ans, Newton | … | … | TOL-15 | … |
| CA-14 | Position vs Horizons à T0 + 365,25 j (par corps) | … | … | TOL-01 à TOL-06 | … |
| CA-15 | Indépendance au découpage (1 / 60 / 3600) | … | … | égalité bit à bit | … |
| CA-16 | Pas IAS15 / an, itérations moyennes (alerte) | … | … | [229 ; 358] pas/an | … |

## ADR-0008
| CA | Mesure | Option | Mesuré | Seuil | PASS/FAIL |
|---|---|---|---|---|---|
| CA-20 (D3) / CA-21 (D4) / CA-22 (D5) / CA-23 (D1) / CA-24 (D2) | … | A, B, C | … | … | … |

## Performance — une ligne par (scène, option, run)
| Scène | Option | Run | Frame méd. (ms) | p99 (ms) | GPU méd. (ms) | Ans sim./s | Bornages | Occupation max Worker | Tâche longue max (ms) | onmessage max (ms) | Latence p99 (ms) | VRAM pic (Go) | Tas principal / Worker (Mo) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| … | … | … | … | … | … | … | … | … | … | … | … | … | … |

## CA-33 (P2) : interprétation retenue
Décision de l'orchestrateur du 2026-10-12 (revue du harnais, constat B1). L'horloge de présentation (`src/bridge/presentation-clock.ts`) avance d'exactement warp x dt et ne dépasse jamais la dernière frame : le débit présenté vaut au plus warp, au bruit flottant près. Le test littéral « >= 1,0 an/s » échouerait à tort sur des runs parfaits. P2 est donc **tenu si et seulement si**, sur la fenêtre de mesure (phase 1) :
1. 0 bornage d'horloge (`summary.clockClampsInWindow`, jamais le compteur cumulé qui inclut la chauffe) ;
2. 0 perte de temps sur trou > 250 ms (`summary.clockGapLossesInWindow`) ;
3. débit présenté >= warp x (1 - 1e-9) (warp = `&warp=` en ans/s, 1 par défaut ; plancher 1,0 an/s de la spec).

Un champ absent (ancien export) donne « non mesuré », jamais PASS. Point à arbitrer côté spec : le texte de CA-33 (§ 5.4) devrait citer cette formulation (le seuil « >= 1,0 an/s » seul est inatteignable en pratique).

## Règles appliquées par `summarize` (§ 7 en code, `tests/perf/lib/run-record.ts`)
- Groupement par (scène, option) ; valeur retenue = pire des runs comptés de l'option retenue ; une relance ne remplace pas un run (fichier horodaté unique), tous les runs comptés sont listés et le pire s'applique.
- CA-32 bloquant sur `bench` seulement (r1 informatif) ; CA-33 jugé séparément sur `r1` et `bench` ; CA-23 (r1) / CA-24 (bench) = P2 tenu ET occupation <= 80 % de chaque Worker.
- Option retenue : A, B, C dans l'ordre, éligible (CA-20 pour A ; CA-21 pour B ; CA-21 et CA-22 pour C), CA-23 et CA-24 passés ; à défaut CA-23 seul.
- Non comptés (listés avec la cause) : `dry-run`, `probeDone = false`, `sim=fake`, arbre modifié (`src`, `public`, `package*.json`), export tronqué, run perturbé par les captures, GPU invalide, rAF verrouillé vsync sans temps GPU.
- rAF verrouillé sur le vsync (intervalles groupés sur les multiples de la période d'affichage, fps <= Hz + 1 ; Hz = 60 par défaut) : temps de frame P1/P1+ = max(CPU, GPU) inféré et signalé dans la colonne « Mesuré ».
- Latence CA-39 : p99 sur la fenêtre de mesure (`summary.latencyMsInWindow`).
- **Bloquants (verdict « non concluant »)** : porte physique CA-10 à CA-15 absente, en échec, sans commit, sur arbre modifié ou sur un autre commit que la campagne ; CA-30 (`config.json`) absent ; runs de commits différents ; moins de 3 runs comptés pour un couple (scène, option).

## Synthèse par CA (pire des 3 runs, option retenue)
| CA | Critère | Seuil | Mesuré | PASS/FAIL/non mesuré | JSON |
|---|---|---|---|---|---|
| CA-32 … CA-44 | … | … | … | … | … |

CA-43 : non mesuré (compte Cloudflare reporté, arbitrage Q3).

## Coût du log depth (CA-40) ; sections CPU (CA-41)
…

## Verdict (CA-51)
Option ADR-0008 retenue : … | Verdict : Go / Go conditionnel / No-go physique / No-go rendu / Non concluant | Suite : …
