# Campagne de performance Q3 : mesures OFFICIELLES

## Configuration

- **Date (UTC)** : 20261119T174543Z
- **Mode** : OFFICIEL
- **PANDORA_MACHINE** : hugo-desktop
- **Commit** : f4a984d3c38ff38c1e9f28a78bae44e4bae28f48 (feat/e1.1-suite)
- **Arbre** : propre (0 fichiers non suivis)
- **Dossier portable** : D:\Projects\Pandora-portable\Pandora-0.0.0-q3
- **Commit embarqué du portable** : f4a984d3c38ff38c1e9f28a78bae44e4bae28f48
- **OS** : Microsoft Windows 11 Professionnel 10.0.26300 (build 26300)
- **CPU** : AMD Ryzen 5 5500                                (6 c / 12 t)
- **RAM** : 15.9 Gio (libre au départ : 8.7 Gio)
- **GPU et pilote** : AMD Radeon RX 6700 (pilote Windows 32.0.21045.29003)
- **Pilote (run.json du produit)** : {'info': '26.11.2 (AMD proprietary shader compiler)', 'name': 'AMD proprietary driver'}
- **Écran** : 165.0 Hz, résolution [1920, 1080]
- **Alimentation** : {"activeScheme": "GUID du mode de gestion de l'alimentation�: 381b4222-f694-41f0-9685-ff5bb260df2e  (Utilisation normale)", "acOverlayGuid": "indisponible", "bestPerformanceOverlay": null}
- **Disque du portable** : KINGSTON SNV2S1000G / SSD / NVMe
- **Charge CPU avant mesure** : 2.7 %
- **Python** : 3.12.10
- **CARGO_BUILD_JOBS** : non posé
- **Étapes jouées** : build, portable, probe, ca81-startup, ca80-scene, ca82-memory, ca80-tracy, ca85-lab-path, ca83-load, u4-game, u4-fuzz
- **Étapes sautées** : aucune
- **Durée de cette exécution** : 38.6 min
- **Veille système** : aucune veille (Kernel-Power 42/506) sur 2026-11-19 17:45:43 à 2026-11-19 18:24:35 UTC

## Verdict par critère

| CA | Critère | Verdict | Contrôles |
|---|---|---|---|
| CA-80 | ENF-01 + ENF-05 + ENF-20, scène de référence, 1 an/s, 60 s | **PASS** | PASS 38, INFO 3 |
| CA-81 | ENF-03 démarrage <= 5 s (médiane de 5), dossier portable | **PASS** | PASS 2, INFO 1 |
| CA-82 | ENF-04 pics RAM et VRAM <= 4 Go sur 60 s | **PASS** | PASS 10 |
| CA-83 | ENF-26 scène de charge : consigné, non bloquant | **CONSIGNÉ** | PASS 2, INFO 3, SKIP 1 |
| CA-84 | CPU actif du fil de rendu <= 2,0 ms ; path <= 1,2 x B | **FAIL** | FAIL 1, ALERT 1, INFO 1 |
| CA-85 | path : passe planètes <= 0,05 ms par décade >= 10^8 m | **PASS** | PASS 39, INFO 11 |
| CA-76 | EF-31b (3) partie <= 32 Mo, chargement <= 2 s (U4, officiel) | **FAIL** | FAIL 2 |
| CA-72 | ENF-19 hôte : fuzz 10 min, entrée hostile refusée en temps borné (U4, officiel) | **PASS** | PASS 5 |
| CA-03 | volet Q3 : aucune panique ni plantage sur les exécutions | **PASS** | PASS 11 |

FAIL = au moins un contrôle en échec. À TRANCHER = écart non éliminatoire ou attribution manuelle (ALERT). CONSIGNÉ = critère informatif (CA-83). NON MESURÉ = étape sautée ou interrompue.

## Contrôles FAIL, ALERT et SKIP

| CA | Contrôle | Mesure | Seuil | Verdict | Détail |
|---|---|---|---|---|---|
| CA-84 | [produit] temps CPU actif, médiane (médiane des passes) | 2.275 ms | <= 2 ms | FAIL | 2.275, 2.292, 2.166 ms par passe |
| CA-83 | scène de charge complète (300 massifs + 10^4 masses-tests, rendu et physique simultanés) | non mesurable | consigné | SKIP | crochet produit manquant : ni le produit ni lab ne chargent cette scène ; mesure partielle ci-dessus, non simultanée |
| CA-84 | [lab path] CPU actif, médiane contre 1,2 x B | 0.422 ms | <= 0.187 ms (B = 0.156 ms) | ALERT | hausse à justifier (D30b) ; B mise à jour par l'orchestrateur |
| CA-76 | j12 (taille et chargement du jeu complet, release) | code 100 | code 0 | FAIL | d::u4_game_resume_more j12_full_set_game_size_and_load_time   Cancelling due to test failure ────────────      Summary [   1.160s] 1 test run: 0 passed, 1 failed, 513 skipped         FAIL [   1.157s] (1/1) pandora-world::u4_game_resume_more j12_full_set_game_size_and_load_time error: test run failed |
| CA-76 | sortie de j12 |  |  | FAIL | ligne de synthèse introuvable (voir j12.log) |

## Notes

- processus consignés (non bloquants) : claude

Détail de chaque étape : `steps/<étape>/measure.md` ; sorties brutes : `raw/<étape>/`.
