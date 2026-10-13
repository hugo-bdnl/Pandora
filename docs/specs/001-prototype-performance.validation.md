# Validation 001 — Prototype de performance

Date : 2026-10-13 (campagne 23:11–23:43 heure locale) | Commit : aea5077 (code identique à 558b305 et à 6be20eb : `git diff 6be20eb aea5077` ne touche que `tests/physics/results/` et `docs/`) | Opérateur : qa-engineer | Données brutes : `tests/perf/results/2026-10-13_aea5077/` (+ `info-k2/`, `info-eps1e-7/`, `summary.md`, `config.json`, `microbench.json`)

Statut : porte physique et ADR-0008 D3-D5 remplis (lot L4, 2026-10-13, commit 6be20eb). Campagne de performance L5 exécutée le 2026-10-13 : tous les runs du protocole (options B et C, arbitrage A3) ont tourné, 0 run invalide, 0 erreur console, `probeDone = true` partout, arbre propre (`dirtyWorkingTree: false`), build de production (`npm run build` puis `vite preview`, port 4173).

## Configuration (CA-30)
| CPU | GPU | Pilote | RAM | OS | Chrome | Cœurs logiques | Timer query GPU | Écart vs relevé 2026-10-11 |
|---|---|---|---|---|---|---|---|---|
| AMD Ryzen 5 5500 | AMD Radeon RX 6700 (renderer WebGL : `ANGLE (AMD, AMD Radeon RX 6700 (0x000073DF) Direct3D11 vs_5_0 ps_5_0, D3D11)`) | 32.0.21045.5002 | 17 042 100 224 octets (15,9 Gio) | Windows 11 Professionnel 10.0.26300 | 155.0.8059.40 (stable, `channel: "chrome"`, headed) ; Node v25.6.1 | 12 | `EXT_disjoint_timer_query_webgl2` : oui | Aucun (`diffsWithReference2026_10_11: []`) |

Conditions non conformes à § 5 « aucune autre application » et « mode d'alimentation performances » (à lire avec les mesures) : Discord (6 processus), SteelSeries (GG, Engine, Prism, Sonar), Wallpaper Engine (`wallpaper32`) et 12 processus `msedgewebview2` tournaient pendant la campagne (applications de l'owner, non fermées par QA) ; le plan d'alimentation n'a pas pu être relevé (`powercfg` / CIM refusés dans cette session) : « performances » **non vérifié**. Écran 165 Hz, `--display-hz=165`.

Écran principal de l'owner : 165 Hz (déclaré le 2026-10-12) ; passé au harnais par `--display-hz` (défaut 165) pour la détection du verrouillage vsync.

Accélération matérielle (obligatoire, vérifiée par le harnais à chaque run) :
- Chrome stable installé (`channel: "chrome"`), mode headed, 1920×1080, DPR 1, drapeaux `--disable-gpu-vsync --disable-frame-rate-limit` (sauf CA-35), `--force-device-scale-factor=1`, `--window-size=1920,1080`, `--remote-debugging-port=9333` (lecture seule : tas des Workers, pid du processus GPU).
- Aucun drapeau GPU supplémentaire n'est nécessaire (`--use-angle=d3d11`, `--enable-gpu`, `--ignore-gpu-blocklist` testés le 2026-10-11 : même rendu, `ANGLE (AMD, AMD Radeon RX 6700 (0x000073DF) Direct3D11 vs_5_0 ps_5_0, D3D11)`). Le Chromium embarqué de Playwright n'est pas utilisé.
- Chaque JSON brut consigne `gpu.unmaskedRenderer` (`WEBGL_debug_renderer_info`), `gpu.featureStatus` et `gpu.devices` (CDP `SystemInfo.getInfo`, équivalent de `chrome://gpu`). **Un run dont le renderer ne contient pas « RX 6700 » (ou contient SwiftShader / llvmpipe / Basic Render) est INVALIDE : fichier `*.INVALID.json`, exclu des tableaux, listé par `summarize`.**
- Disponibilité de `EXT_disjoint_timer_query_webgl2` : relevée au 2026-10-11 (dry run) : oui ; à reconfirmer dans `config.json` de la campagne.

Runs invalides : aucun (0 fichier `*.INVALID.json` ; renderer RX 6700 confirmé à chaque run, `gpu.valid = true`).

## Micro-banc (CA-31)
Médiane de 5 runs, exécuté avant le reste (`node tests/perf/microbench/run-microbench.ts`, 25 s), brut : `microbench.json`. Le Worker Chrome est le contexte d'exécution de production.

| Cas | Node (interactions/s) | Worker Node | Worker Chrome (interactions/s) | Hypothèse 1–3 × 10⁸ |
|---|---|---|---|---|
| massive N = 14 (Newton + 1PN) | 126,3 M | 131,3 M | 106,6 M | dans la fourchette |
| massive N = 300 (Newton + 1PN) | 187,1 M | 195,2 M | 161,3 M | dans la fourchette |
| masses-tests 10⁴ × 14 (Newton + 1PN) | 213,6 M | 213,6 M | 202,0 M | dans la fourchette |
| masses-tests 10⁴ × 300 (Newton + 1PN) | 273,4 M | 271,2 M | 249,6 M | dans la fourchette |
| masses-tests 10⁴ × 300 (Newton seul) | 275,8 M | 265,5 M | 249,7 M | dans la fourchette |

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
| CA-23 (D1), `r1` | P2 (CA-33) tenu et occupation de chaque Worker <= 80 %, pire des 3 runs | B | P2 : 0,8287 à 1,0000 an/s, 0 / 86 / 17 211 bornages ; occupation 90 / 100 / 95 % | 0 bornage, >= 0,999999999 an/s, <= 80 % | **FAIL** | `r1_B_run{1,2,3}_*.json` |
| CA-23 (D1), `r1` | idem | C (k = 9) | P2 : 0,9993 à 0,9995 an/s, 36 / 48 / 51 bornages ; occupation max 22 % | idem | **FAIL** (P2) ; occupation PASS | `r1_Ck9_run{1,2,3}_*.json` |
| CA-24 (D2), `bench` | idem | B | 0,0992 an/s, 48 438 à 49 774 bornages ; occupation 100 % | idem | **FAIL** | `bench_B_run{1,2,3}_*.json` |
| CA-24 (D2), `bench` | idem | C (k = 9) | 0,2511 an/s, 37 677 à 37 848 bornages ; occupation max 68 % | idem | **FAIL** (P2) ; occupation PASS | `bench_Ck9_run{1,2,3}_*.json` |

Éligibilité (§ 7) : B éligible (CA-20, CA-21), C éligible (CA-20, CA-21, CA-22). A hors mesure (arbitrage A3).

## Performance — une ligne par (scène, option, run)
Fenêtre de mesure : 60 s après 10 s de chauffe (phase 1 de la sonde). « Bornages » = bornages d'horloge dans la fenêtre. VRAM : pic absolu (Δ pic − `about:blank`, seuil CA-37). Tas : principal / Worker le plus gros. Ans sim./s = débit présenté. Les fichiers JSON sont dans `tests/perf/results/2026-10-13_aea5077/` (nom : `<scène>_<option>_run<n>_<horodatage>.json`, voir `summary.md`). Tableau regénéré par `summarize` (copie de contrôle : `summary.md`) et recoupé par un script indépendant de lecture des JSON.

| Scène | Option | Run | Frame méd. (ms) | p99 (ms) | GPU méd. (ms) | Ans sim./s | Bornages | Occupation max Worker | Tâche longue max (ms) | onmessage max (ms) | Latence p99 (ms) | VRAM pic (Go) (Δ) | Tas principal / Worker (Mo) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| r1 | B | 1 | 0,30 | 2,40 | 0,55 | 1,0000 | 0 | 90 % | 0 | 0,1 | 2,30 | 0,858 (0,809) | 11 / 15 |
| r1 | B | 2 | 0,40 | 2,20 | 0,55 | 0,8287 | 17 211 | 100 % | 0 | 0,1 | 2,10 | 0,861 (0,815) | 11 / 12 |
| r1 | B | 3 | 0,30 | 2,40 | 0,55 | 0,9993 | 86 | 95 % | 0 | 0,1 | 2,30 | 0,858 (0,812) | 9 / 15 |
| r1 | C k = 9 | 1 | 0,40 | 2,40 | 0,55 | 0,9995 | 36 | 22 % | 0 | 0,2 | 2,00 | 0,858 (0,811) | 10 / 8 |
| r1 | C k = 9 | 2 | 0,40 | 2,40 | 0,55 | 0,9993 | 48 | 22 % | 0 | 0,2 | 1,80 | 0,858 (0,812) | 12 / 7 |
| r1 | C k = 9 | 3 | 0,40 | 2,40 | 0,55 | 0,9994 | 51 | 22 % | 0 | 0,1 | 2,00 | 0,858 (0,812) | 12 / 8 |
| bench | B | 1 | 1,00 | 3,00 | 0,82 | 0,0992 | 48 438 | 100 % | 146 | 0,1 | 3,84 | 0,845 (0,799) | 9 / 9 |
| bench | B | 2 | 1,00 | 2,20 | 0,80 | 0,0992 | 49 774 | 100 % | 146 | 0,1 | 2,30 | 0,844 (0,798) | 9 / 8 |
| bench | B | 3 | 1,00 | 2,90 | 0,83 | 0,0992 | 48 544 | 100 % | 163 | 0,1 | 2,64 | 0,844 (0,798) | 9 / 9 |
| bench | C k = 9 | 1 | 1,10 | 4,20 | 0,85 | 0,2511 | 37 848 | 64 % | 0 | 0,2 | 5,00 | 0,844 (0,798) | 10 / 4 |
| bench | C k = 9 | 2 | 1,10 | 4,30 | 0,86 | 0,2511 | 37 677 | 68 % | 0 | 0,2 | 4,80 | 0,844 (0,798) | 11 / 4 |
| bench | C k = 9 | 3 | 1,10 | 4,70 | 0,85 | 0,2511 | 37 819 | 64 % | 0 | 0,1 | 4,40 | 0,845 (0,799) | 10 / 5 |

### Information seulement : C k = 2 sur `r1` (réglage de k, ADR-0009 règle 10c), hors verdict
Dossier `info-k2/` (séparé pour ne pas entrer dans le groupe `r1`/C de `summarize`).

| Scène | Option | Run | Frame méd. (ms) | p99 (ms) | GPU méd. (ms) | Ans sim./s | Bornages | Occupation max Worker | Tâche longue max (ms) | onmessage max (ms) | Latence p99 (ms) | VRAM pic (Go) (Δ) | Tas principal / Worker (Mo) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| r1 | C k = 2 | 1 | 0,30 | 2,40 | 0,55 | 1,0000 | 0 | 56 % | 0 | 0,1 | 2,20 | 0,849 (0,803) | 10 / 8 |
| r1 | C k = 2 | 2 | 0,30 | 2,40 | 0,55 | 0,9997 | 26 | 57 % | 0 | 0,7 | 2,20 | 0,849 (0,803) | 10 / 7 |
| r1 | C k = 2 | 3 | 0,30 | 2,40 | 0,55 | 0,9990 | 2 | 51 % | 0 | 0,2 | 2,20 | 0,855 (0,809) | 9 / 7 |

Pire des 3 : 26 bornages, 0,9990 an/s : CA-33 FAIL au pire des 3 (run 1 seul tient P2).

### Attribution des bornages (`framesDelayedByBlocks`, A12), fenêtre de 60 s
| Scène / option | Bornages (3 runs) | `framesDelayedByBlocks` dans la fenêtre (3 runs) | Lecture |
|---|---|---|---|
| r1 B | 0 / 17 211 / 86 | 5 / 516 / 12 | Le Worker unique (massif + masses-tests en série) sature (90–100 %) : bornages dus à l'attente des blocs de masses-tests (limite d'un fil, A11), proportionnels aux frames retardées |
| r1 C k = 9 | 36 / 48 / 51 | 0 / 0 / 0 | **Non attribuables aux blocs** : aucune frame n'a attendu un bloc ; occupation <= 22 % ; 0 perte sur trou > 250 ms. Cause non établie (hypothèse non testée : contention d'ordonnancement, 10 Workers + principal + processus GPU sur 6 cœurs / 12 fils, avec Discord / SteelSeries / Wallpaper Engine actifs) |
| r1 C k = 2 (info) | 0 / 26 / 2 | 0 / 1 / 0 | idem, bornages isolés |
| bench B | 48 438 / 49 774 / 48 544 | 67 / 68 / 68 | Débit 0,099 an/s : bornage à presque chaque frame ; le massif à 300 corps (IAS15) sature le fil |
| bench C k = 9 | 37 848 / 37 677 / 37 819 | 172 / 175 / 175 | Débit 0,251 an/s ; **le Worker massif n'est occupé qu'à 64–68 %** alors que le débit est 4 fois sous le temps réel : l'occupation ne suffit pas à expliquer le déficit (attente non comptée comme occupation, p. ex. synchronisation avec les blocs ou la file) ; non diagnostiqué ici |

### Autres runs de la campagne
| Run | Option | Frame méd. (ms) | GPU méd. (ms) | Ans sim./s | Bornages | Latence p99 (ms) | Remarque |
|---|---|---|---|---|---|---|---|
| CA-35 : `bench`, vsync actif, sans les drapeaux | C k = 9 | 6,10 (p99 6,20) | 3,57 | 0,2659 | 7 393 | 1,20 | rAF à 165 Hz (écran de l'owner), pas à 60 Hz ; frames manquées 0,00 % |
| CA-44 : `bench`, `&eps=1e-7` | C k = 9 | 1,10 | 0,85 | 0,3081 | 35 800 | 3,28 | 1 run, dossier `info-eps1e-7/` |

(Les 6 runs `path=b` de CA-40 sont dans la section dédiée ci-dessous.)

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
**Aucune option n'est retenue** (§ 7) : ni B ni C ne passe CA-23. La synthèse donne donc la valeur de chaque option mesurée (pire des 3 runs), C k = 9 étant l'option la plus proche du seuil. Tous les JSON : `tests/perf/results/2026-10-13_aea5077/{r1,bench}_{B,Ck9}_run{1,2,3}_*.json`.

| CA | Critère | Seuil | Mesuré, pire des 3 : B | Mesuré, pire des 3 : C k = 9 | PASS/FAIL (B ; C) |
|---|---|---|---|---|---|
| CA-23 `r1` (D1) | P2 tenu et occupation <= 80 % | voir CA-33 | P2 0,8287 an/s, 17 211 bornages ; occ. 100 % | P2 0,9993 an/s, 51 bornages ; occ. 22 % | **FAIL ; FAIL** |
| CA-24 `bench` (D2) | idem | idem | 0,0992 an/s, 49 774 bornages ; occ. 100 % | 0,2511 an/s, 37 848 bornages ; occ. 68 % | **FAIL ; FAIL** |
| CA-30 | Configuration | relevé complet | voir ci-dessus | voir ci-dessus | PASS (aucun écart) |
| CA-31 | Micro-banc | consigné | voir section Micro-banc | idem | PASS (calibration) |
| CA-32 (P1, `bench`) | frame méd. <= 16,67 ms et GPU méd. <= 10,1 ms | | frame 1,00 ms ; GPU 0,83 ms | frame 1,10 ms ; GPU 0,86 ms | PASS ; PASS (`r1` : 0,40 ms / 0,55 ms, informatif) |
| CA-33 (P2) `r1` | 0 bornage, 0 perte, >= 0,999999999 an/s | | 17 211 bornages, 0,8287 an/s | 51 bornages, 0,9993 an/s | **FAIL ; FAIL** |
| CA-33 (P2) `bench` | idem | | 49 774 bornages, 0,0992 an/s | 37 848 bornages, 0,2511 an/s | **FAIL ; FAIL** |
| CA-34 | p99 <= 25 ms | | 3,00 ms (`r1` 2,40) | 4,70 ms (`r1` 2,40) | PASS ; PASS (non bloquant) |
| CA-35 | 60 Hz plafonné, frames manquées <= 1 % | | non mesuré | 0,00 % (écran 165 Hz, voir note) | non mesuré ; **PASS non représentatif** |
| CA-36 (P3) | tâche longue <= 50 ms, onmessage <= 2 ms | | `bench` : tâche longue 163 ms (2 tâches) ; `r1` 0 ; onmessage 0,1 ms | 0 tâche longue ; onmessage 0,2 ms | **FAIL `bench` ; PASS** |
| CA-37 (P4) | Δ VRAM < 1,5 Go | | 0,815 Go (`r1`), 0,799 Go (`bench`) | 0,812 Go (`r1`), 0,799 Go (`bench`) | PASS ; PASS |
| CA-38 (P5) | iGPU | | non applicable : pas d'iGPU | | non mesuré |
| CA-39 (M1) | latence p99 <= 2 ms | | `r1` 2,30 ms ; `bench` 3,84 ms | `r1` 2,00 ms (limite) ; `bench` 5,00 ms | **FAIL ; PASS `r1` (marge nulle, résolution 0,1 ms), FAIL `bench`** |
| CA-40 (M2) | Δ GPU méd. log depth | consigné | — | +0,02 ms (0,82 -> 0,84 ms) | consigné |
| CA-41 | sections CPU | bridge 0,5 / update 1,0 / render 4,0 / total 10 ms ; allocs = 0 | `bench` : render 0,90, total 1,00 ms ; allocs 0 | idem (`r1` : render 0,20, total 0,30 ms) ; allocs 0 | PASS ; PASS |
| CA-42 | tas JS | principal <= 300, Worker sim <= 300, masses-tests <= 50 Mo | 11 Mo ; 15 Mo | 12 Mo ; 8 Mo (Worker masses-tests le plus gros) | PASS ; PASS |
| CA-43 | `crossOriginIsolated` | | `false` sur `localhost:4173` sans `_headers` (non significatif) | | **non mesuré** (compte Cloudflare reporté, arbitrage Q3) |
| CA-44 | ε = 1e-7 (CA-24 échoue), 1 run | information | | 0,3081 an/s, 35 800 bornages (contre 0,2511 à ε = 1e-9, +23 %) | consigné ; P2 non tenu |

CA-35, note : l'écran de l'owner est à 165 Hz et la fréquence n'a pas été modifiée (réglage système de l'owner). Avec vsync actif, rAF tourne à 165 Hz (frame 6,10 ms) : le critère « écart rAF > 1,5 × 16,67 ms » est donc sans objet pour un 60 Hz. À refaire avec l'écran réglé à 60 Hz pour valoir CA-35. Le temps GPU en vsync (3,57 ms) est plus élevé qu'en mode libre (0,85 ms) : probable effet de l'état d'horloge du GPU, non investigué.

CA-32, réserve de mesure : sans vsync (`--disable-gpu-vsync --disable-frame-rate-limit`), rAF se déclenche à 800–3 300 Hz (frame médiane 0,3–1,1 ms, p. ex. 100 779 frames en 60 s sur `r1`) : cet écart rAF mesure la cadence de soumission CPU, pas des images affichées. Le temps GPU vient de la requête de timer (`gpuSource: probe`), échantillonnée sur ~3 000 à 5 300 frames sur 46 000 à 101 000. Marge : x12 à x19 sous le seuil GPU de 10,1 ms, donc la conclusion P1 n'en dépend pas.

CA-39 : la latence p99 est mesurée à la résolution de 0,1 ms des horloges de Chrome ; « 2,00 ms » sur `r1` C est exactement au seuil.

## Coût du log depth (CA-40) ; sections CPU (CA-41)
CA-40, `bench`, C k = 9, `path=b`, 3 + 3 runs (sans impact sur le verdict ; l'option retenue n'existant pas, C k = 9 sert de support de mesure) :

| `logdepth` | GPU méd. run 1 / 2 / 3 (ms) | Pire des 3 | Frame méd. (ms) |
|---|---|---|---|
| 0 | 0,82 / 0,82 / 0,82 | 0,82 | 1,2 / 1,1 / 1,2 |
| 1 | 0,84 / 0,84 / 0,84 | 0,84 | 1,2 / 1,2 / 1,2 |

Δ (log depth actif − inactif) = **+0,02 ms** (+2,4 %), reproductible sur 3 runs mais proche de la résolution du timer ; négligeable devant le budget de 10,1 ms.

CA-41 (médianes de section CPU, ms) : `r1` : bridge 0,00 (B run 2 : 0,10), render.update 0,00, render.render 0,20, total 0,30. `bench` : bridge 0,00, render.update 0,00, render.render 0,90, total 1,00. Compteur d'allocations de tampons après chauffe : 0 sur tous les runs. Tous sous le budget § 2.1.

## Anomalies et points douteux
1. **Bornages en C sur `r1`** : 36 à 51 bornages par fenêtre de 60 s, 0,9993 à 0,9995 an/s (écart 0,05 à 0,07 % du seuil), alors que les Workers sont occupés <= 22 % et que `framesDelayedByBlocks` = 0 dans la fenêtre. Ce n'est ni la saturation de calcul ni l'attente des blocs. Hypothèse non vérifiée : contention d'ordonnancement avec k = 9 (voir C k = 2 : 0, 26, 2 bornages).
2. **B sur `r1`** : très variable (0 / 86 / 17 211 bornages) ; échec attendu (limite d'un fil, A11), occupation du Worker 90 à 100 %.
3. **Tâches longues de 146 et 163 ms** en B sur `bench` (2 par run, 3 runs sur 3) ; aucune en C ni en B sur `r1`. Origine non établie.
4. **`bench` en C** : 0,25 an/s avec le Worker massif à 64–68 % : déficit non expliqué par l'occupation.
5. Applications tierces actives pendant la campagne et plan d'alimentation non vérifié (voir Configuration) : les bornages de C sur `r1` pourraient en être influencés ; non testé faute de pouvoir fermer ces applications.
6. **Défauts du harnais (non corrigés, pas de correctif en cours de campagne)** : (a) `summarize <dossier de résultats>` plante (`TypeError ... reading 'valid'`) parce que `microbench.json` est dans le même dossier ; contournement : `summarize` sur une copie sans `microbench.json`, runs principaux seulement, résultat copié dans `summary.md`. (b) `summarize` déclare un blocage « porte physique sur le commit 6be20eb ≠ campagne aea5077 » et écarte le verdict (« Non concluant ») alors que le code est identique (aucun fichier hors `tests/physics/results/` et `docs/` ne diffère) ; le contrôle compare des identifiants de commit, pas le code. (c) l'option `campaign` inclut A, contraire à l'arbitrage A3 : non utilisée, runs lancés un par un (`run`). (d) l'étiquette de fichier n'inclut pas ε : le run CA-44 est dans `info-eps1e-7/`.
7. Volume : 289 Mo de JSON brut dans `tests/perf/results/2026-10-13_aea5077/` (spec § 6 : versionnés) ; décision de versionnement (Git LFS ou sous-ensemble) à l'orchestrateur. Non commité.
8. Captures d'écran des trois segments (§ 6) : non produites (l'option `--screenshots` perturbe le run et le marque non compté) ; la preuve visuelle n'est pas fournie par cette campagne.

## Verdict (CA-51)

> **Décision orchestrateur (2026-10-14) : campagne 1 non concluante.** Conditions § 5 non conformes (applications tierces actives, plan d'alimentation non relevé) et échec de C sur `r1` non attribué à la simulation (22 % d'occupation, `framesDelayedByBlocks` = 0, rAF non plafonné). Diagnostics en cours (bornages : render-dev ; débit `bench` : physics-dev) ; campagne de reprise en conditions conformes avant tout verdict présenté à l'owner. Le texte ci-dessous est conservé comme trace de la campagne 1.
Option ADR-0008 retenue : **aucune** (ni B ni C ne passe CA-23) | Verdict (§ 7 appliqué littéralement) : **No-go physique** | Suite (§ 7 et budget § 6.4) : repli 1 d'ADR-0001 (noyau puis `Integrator` / `TestParticlePropagator` en C++ ou Rust -> WASM, re-mesure P1–P2) ; décision owner par l'orchestrateur.

Justification : CA-32 passe sur `bench` (GPU 0,86 ms, frame 1,10 ms au pire). CA-33 échoue sur `r1` pour B (17 211 bornages, 0,8287 an/s, Worker saturé à 100 %) et pour C k = 9 (51 bornages, 0,9993 an/s). Aucune option n'est donc retenable et la ligne « CA-33 échoue sur `r1` » de § 7 s'applique. La porte physique est valide (CA-10 à CA-15 PASS, CA-30 présent, code identique à celui de la porte).

Réserve à transmettre à l'orchestrateur et à l'owner : l'échec de C sur `r1` est marginal (écart de 0,05 à 0,07 % en débit, 36 à 51 bornages, Workers à 22 % d'occupation, zéro frame retardée par un bloc), donc pas de limite de calcul établie. Le seuil de § 5.4 exige 0 bornage. C k = 2 (information, hors verdict) donne 0 / 26 / 2 bornages : le réglage de k ou la contention machine sont des pistes, non démontrées ; une nouvelle campagne après fermeture des applications tierces et réglage de k relèverait d'une décision de l'orchestrateur (elle exigerait de remesurer les 12 runs). QA ne requalifie pas le verdict sans cette décision. Sur `bench`, C échoue (0,2511 an/s) : conforme à D19 (test de charge hors objectif), qui n'influe pas sur la règle « CA-33 `r1` » mais conduirait, si `r1` passait, à « Go conditionnel ».
