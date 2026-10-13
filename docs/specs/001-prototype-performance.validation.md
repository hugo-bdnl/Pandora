# Validation 001 — Prototype de performance

Date : … | Commit : … | Opérateur : qa-engineer | Données brutes : tests/perf/results/<dossier>/

Statut : porte physique et ADR-0008 D3-D5 remplis (lot L4, 2026-10-13, commit 6be20eb). Reste à remplir au lot L5 (campagne).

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
Date : 2026-10-13 | Commit : 6be20eb (code D21 au commit 558b305), arbre propre (`dirtyWorkingTree: false` dans les 54 JSON) | Commande : `npx vitest run tests/physics` | Sortie : 13 fichiers, 90 tests passés, 0 échec, 199,9 s.

Mode A n est plus mesuré pour CA-20 (arbitrage A3). Les modes B et C(k = 2) de CA-10 à CA-12 passent par le chemin masse-test découplé (pas naturels en blocs).

| CA | Contrôle | Configuration | Mesuré | Seuil (TOL-xx) | PASS/FAIL | Résultat |
|---|---|---|---|---|---|---|
| CA-10 | Kepler e = 0, 1000 périodes, `|Δr|/a` | sonde massive IAS15 | 1,14e-11 (35 898 pas) | 1e-10 (TOL-16) | PASS | `CA-10_massive-probe-IAS15-.json` |
| CA-10 | idem | masse-test mode A (réf.) | 1,40e-11 | 1e-10 | PASS | `CA-10_particle-mode-A.json` |
| CA-10 | idem | masse-test mode B | 1,73e-11 (1 008 pas) | 1e-10 | PASS | `CA-10_particle-mode-B.json` |
| CA-10 | idem | masse-test mode C k = 2 | 1,73e-11 (1 008 pas) | 1e-10 | PASS | `CA-10_particle-mode-C-k-2.json` |
| CA-11 | Kepler e = 0,9, 10,37 P / 1000 P (apo ; péri) | sonde massive | 1,1e-13 ; 3,9e-13 / 7,8e-10 ; 4,0e-9 | 1e-8 (TOL-17) | PASS | `CA-11_massive-probe-IAS15-_{apoapsis,periapsis}.json` |
| CA-11 | idem | mode A | 1,6e-13 ; 3,0e-13 / 3,0e-11 ; 5,1e-10 | 1e-8 | PASS | `CA-11_particle-mode-A_*.json` |
| CA-11 | idem | mode B | 1,1e-13 ; 3,6e-13 / 5,3e-12 ; 2,1e-10 | 1e-8 | PASS | `CA-11_particle-mode-B_*.json` |
| CA-11 | idem | mode C k = 2 (identique à B) | 1,1e-13 ; 3,6e-13 / 5,3e-12 ; 2,1e-10 | 1e-8 | PASS | `CA-11_particle-mode-C-k-2_*.json` |
| CA-12 | Réversibilité e = 0,9, 10 périodes, `|r−r0|/a` | sonde massive | 5,1e-13 (vitesse 2,7e-12) | 1e-10 (TOL-18) | PASS | `CA-12_massive-probe-IAS15-.json` |
| CA-12 | idem | mode A | 2,4e-13 (1,2e-12) | 1e-10 | PASS | `CA-12_particle-mode-A.json` |
| CA-12 | idem | mode B (18 pas aller et retour) | 1,9e-13 (1,0e-12) | 1e-10 | PASS | `CA-12_particle-mode-B.json` |
| CA-12 | idem | mode C k = 2 (identique à B) | 1,9e-13 (1,0e-12) | 1e-10 | PASS | `CA-12_particle-mode-C-k-2.json` |
| CA-13 | Énergie / moment cinétique, 10 ans, Newton, 14 corps, 100 échantillons | 2 889 pas | max `|ΔE/E0|` 6,50e-16 ; max `|ΔL|/|L0|` 2,88e-16 (impulsion 1,05e-16) | 1e-13 (TOL-15) | PASS | `CA-13.json` |
| CA-14 | Position vs Horizons à T0 + 365,25 j | 14 corps, Newton + 1PN | Mercure 0,059 ; Vénus 0,048 ; Terre 0,189 ; Lune 13,42 ; Mars 0,069 ; Jupiter 0,122 ; Saturne 0,005 ; Uranus 0,029 ; Neptune 0,072 ; Pluton 0,126 ; Soleil 0,041 ; Cérès 0,201 ; Pallas 0,022 ; Vesta 0,077 (km) | 1 km (TOL-01/02/03/06), 60 km Lune (TOL-04), 3 km astéroïdes (TOL-05) | PASS (14/14) | `CA-14_*.json` |
| CA-15 | Indépendance au découpage 1 / 60 / 3600 | scène r1, mode B ; idem mode C k = 2 ; avec et sans rendu | hachage `0905cd71…29dc` identique, 304 pas massifs, 140 471 sous-pas, 3 573 131 évaluations | égalité bit à bit | PASS | `CA-15_B.json`, `CA-15_B_render.json`, `CA-15_C2.json`, `CA-15_C2_render.json` |
| CA-16 | Pas IAS15 / an (alerte) | scène r1, 1 an | 289,1 pas/an, 3,51 itérations/pas, aucune alerte | [229 ; 358] | PASS (pas d alerte) | `CA-16.json` |
| CA-17 | Sous-pas / an / masse-test ; évaluations / sous-pas (alerte) | r1 mode B, 1 an | r1 : 13,36 (différentiel 12,59), 25,4 éval. ; ceinture : 13,92 / 27,1 ; Kuiper : 11,41 / 17,4 | [10 ; 16] et <= 30 | PASS (pas d alerte) | `CA-17.json` |
| CA-18 | Sortie dense vs Kepler (a = 2,5 au, e = 0,2, 100 ans) | modes B et C k = 2 | 0,0337 m (1 547 sous-pas) | 1 m (TOL-37) | PASS | `CA-18_B.json`, `CA-18_C2.json` |
| CA-19 | Indépendance d une masse-test (ajout, modification, ajout en dernier) | B, C k = 2, C k = 3 ; ceinture et rencontre | tous identiques, corps massifs identiques | bit à bit | PASS | `CA-19_{B,C2,C3}_{belt,encounter}.json` |

Extras (hors CA, informatifs) : EXTRA-C1 (Newton, 1000 échantillons, 28 643 pas) énergie 9,75e-16, moment cinétique 2,88e-16, barycentre 0,94 mm, PASS ; EXTRA-C2 (1PN) énergie 1,56e-9, moment cinétique 3,0e-10 pour seuil 1e-8 (TOL-14), PASS (`EXTRA-C1.json`, `EXTRA-C2.json`).

## ADR-0008
Mêmes commit, arbre et exécution que la porte physique. Options mesurées : B et C seulement ; A sert de référence de test de CA-21 (arbitrage A3, ADR-0009). CA-23 (D1) et CA-24 (D2) relèvent de la campagne de performance (lot L5), non mesurés ici.

| CA | Mesure | Option | Mesuré | Seuil | PASS/FAIL | Résultat |
|---|---|---|---|---|---|---|
| CA-20 (D3) | 14 corps identiques à chaque fin d année sur 10 ans avec / sans masse-test en rencontre (Terre, périastre 0,00252 au, vérifié par RK4 indépendant) | B | identique, 2 889 pas dans les deux cas | bit-identique | PASS | `CA-20_B.json` |
| CA-20 (D3) | idem | C (k = 2) | identique, 2 889 pas | bit-identique | PASS | `CA-20_C2.json` |
| CA-20 (D3) | idem | A | non mesuré (arbitrage A3) | — | sans objet | — |
| CA-21 (D4) | écart de position sans rencontre, 90 masses-tests, +100 ans, vs A (ε = 1e-9) | B | pire 5,78 m (ceinture) ; Mars-croiseuses 0,92 m ; près de Mars 4,41 m ; Kuiper 2,9 mm | 1 000 m (TOL-35) | PASS | `CA-21_B.json` |
| CA-21 (D4) | écart avec 10 rencontres, 1 an après périastre, vs A (ε = 1e-11) | B | pire rapport mesuré/seuil 0,0024 (soit 2,4e-3 x (1e-6 x q + 1 km)) | 1e-6 x q + 1 km (TOL-35b) | PASS | `CA-21_B.json` |
| CA-21 (D4) | idem, sans et avec rencontre | C | résultats identiques à B (pas massifs 27 689 contre 27 684 pour A) | TOL-35 / TOL-35b | PASS | `CA-21_C.json` |
| CA-21 | convergence de la référence A (informatif) | A ε 1e-9 vs 1e-11 | pire rapport 0,53 (rencontre Vesta) : justifie la référence ε = 1e-11 | informatif | — | `CA-21_A-reference-convergence.json` |
| CA-22 (D5) | hachage états masses-tests et corps, 1 an | C k = 1, 2, 9 | hachage identique `0905cd71…29dc`, 304 pas, 140 471 sous-pas | bit-identique | PASS | `CA-22.json` |
| CA-22 (D5) | B vs C k = 1 | B, C | hachage identique | bit-identique | PASS | `CA-22_B-vs-C1.json` |
| CA-23 (D1) / CA-24 (D2) | performance | B, C | non mesuré (lot L5) | — | non mesuré | — |

Éligibilité (§ 7) : B éligible (CA-20, CA-21), C éligible (CA-20, CA-21, CA-22). A non retenable (non mesuré).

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
