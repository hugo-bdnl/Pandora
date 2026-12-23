# Campagne de performance 4c d'E1.2 : mesures OFFICIELLES

## Configuration

- **Date (UTC)** : 20261223T010647Z
- **Mode** : OFFICIEL
- **PANDORA_MACHINE** : AMD Ryzen 5 5500, AMD Radeon RX 6700, 16 Go RAM, 1920x1080 (budget-performance.md s.1)
- **Commit** : 56056d48df0f75c64f73a877bef8d82c656d3ee0 (main)
- **Arbre** : propre (0 fichiers non suivis)
- **Dossier portable** : D:\Projects\Pandora-portable\Pandora-0.0.0-4c
- **Commit embarqué du portable** : 56056d48df0f75c64f73a877bef8d82c656d3ee0
- **OS** : Microsoft Windows 11 Professionnel 10.0.26300 (build 26300)
- **CPU** : AMD Ryzen 5 5500                                (6 c / 12 t)
- **RAM** : 15.9 Gio (libre au départ : 8 Gio)
- **GPU et pilote** : AMD Radeon RX 6700 (pilote Windows 32.0.21045.35002)
- **Pilote (run.json du produit)** : {'info': '26.12.1 (AMD proprietary shader compiler)', 'name': 'AMD proprietary driver'}
- **Écran** : 165.0 Hz, résolution [1920, 1080]
- **Alimentation** : {"activeScheme": "GUID du mode de gestion de l'alimentation�: 381b4222-f694-41f0-9685-ff5bb260df2e  (Utilisation normale)", "acOverlayGuid": "indisponible", "bestPerformanceOverlay": null}
- **Disque du portable** : KINGSTON SNV2S1000G / SSD / NVMe
- **Charge CPU avant mesure** : 2.5 %
- **Python** : 3.12.10
- **CARGO_BUILD_JOBS** : non posé
- **Étapes jouées** : build, portable, probe, ca153-startup, ca150-scene, ca154-memory, ca150-tracy, lab-path, ca152-shots, ca158-load, ca127-shadows, suivis-render, ca96-publish, ca159-latency, ca157-rate, ca156-testmass
- **Étapes sautées** : aucune
- **Durée de cette exécution** : 96.8 min
- **Veille système** : aucune veille (Kernel-Power 42/506) sur 2026-12-23 01:06:47 à 2026-12-23 02:43:47 UTC

## Verdict par critère

| CA | Critère | Verdict | Contrôles |
|---|---|---|---|
| CA-150 | ENF-01 + ENF-05 + ENF-20 simultanés, scène de référence E1.2 (26 corps, 12 lunes), ombres actives, 1 an/s, 60 s | **À TRANCHER** | PASS 47, ALERT 1, INFO 3 |
| CA-151 | CPU actif du fil de rendu <= 2,0 ms ; path <= 1,2 x B | **PASS** | PASS 3, INFO 2 |
| CA-152 | path : passe planètes <= 0,05 ms par décade >= 10^8 m, contenu E1.2 ; plein écran Saturne et Jupiter consigné | **PASS** | PASS 66, INFO 37 |
| CA-153 | ENF-03 démarrage <= 5 s (médiane de 5), lunes comprises | **PASS** | PASS 2, INFO 1 |
| CA-154 | ENF-04 pics RAM et VRAM <= 4 Go sur 60 s, scène E1.2 | **PASS** | PASS 11 |
| CA-155 | sous-budget GPU « ombres » remesuré : consigné | **CONSIGNÉ** | INFO 1 |
| CA-156 | D111 : coût des masses-tests <= 1,2 x E1.1, J2 terrestre compris | **FAIL** | PASS 7, FAIL 1, ALERT 1 |
| CA-157 | m5 : débit à 5 ans/s avec lunes : consigné | **CONSIGNÉ** | PASS 8, INFO 4 |
| CA-158 | ENF-26 scène de charge par le crochet du produit : consigné, non bloquant | **À TRANCHER** | PASS 25, ALERT 1, INFO 6 |
| CA-159 | latence d'un événement immédiat <= 0,5 s (médiane de 20), lune comprise | **PASS** | PASS 7 |
| CA-127 | sous-budget GPU « ombres » <= 2,6 ms (D117) | **PASS** | PASS 5 |
| CA-96 | publication de la vue <= 0,45 ms en médiane, 26 corps | **PASS** | PASS 3 |
| SUIVI-10 | suivi : coût CPU des libellés : consigné | **CONSIGNÉ** | PASS 1, INFO 1 |
| SUIVI-20 | suivi : passe atmosphere au limbe : consigné, sous-budget à inscrire | **CONSIGNÉ** | PASS 1, INFO 3 |
| CA-03 | volet 4c : aucune panique ni plantage sur les exécutions | **PASS** | PASS 19 |

FAIL = au moins un contrôle en échec. À TRANCHER = écart non éliminatoire ou attribution manuelle (ALERT). CONSIGNÉ = critère informatif (CA-83). NON MESURÉ = étape sautée ou interrompue. INVALIDE = une passe pilotée a raté son geste (cran 1 an/s non actif) : à rejouer, aucune valeur de preuve.

## Contrôles FAIL, ALERT et SKIP

| CA | Contrôle | Mesure | Seuil | Verdict | Détail |
|---|---|---|---|---|---|
| CA-150 | frames > 25 ms (toutes les passes) | 0, 2, 0 | 0 imputable à la physique | ALERT | attribution à faire : trace Tracy de l'étape ca80-tracy (aucune zone Tracy sur le fil de la physique : à examiner à la main, décision de l'orchestrateur) |
| CA-156 | [1 fil(s)] coût des masses-tests E1.2 / E1.1 (rapports appariés par ronde) | min x1.257, médiane x1.290, max x1.305 | ratio_max <= x1.2 | FAIL | 10 rondes ; coût des médianes E1.1 0.6420 s/an, E1.2 0.8280 s/an |
| CA-156 | [6 fil(s)] coût des masses-tests E1.2 / E1.1 (rapports appariés par ronde) | min x1.168, médiane x1.213, max x1.268 | ratio_max <= x1.2 | ALERT | 10 rondes ; coût des médianes E1.1 0.1526 s/an, E1.2 0.1850 s/an ; l'intervalle [x1.168 ; x1.268] chevauche x1.2 : écart non tranché, à présenter à l'owner |
| CA-158 | débit physique, scène de charge complète (médiane des passes) | 0.164 an/s | >= 1 an/s (objectif ENF-26, non bloquant) | ALERT | scène de charge complète, un seul processus produit : rendu et physique simultanés ; 0.162, 0.164, 0.171 ; un clic manqué sur le cran 1 an/s donne ~0 ici |

## Notes

- processus consignés (non bloquants) : claude, steelseriesengine, steelseriesgg

Détail de chaque étape : `steps/<étape>/measure.md` ; sorties brutes : `raw/<étape>/`.
