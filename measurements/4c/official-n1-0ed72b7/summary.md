# Campagne de performance 4c d'E1.2 : mesures OFFICIELLES

## Configuration

- **Date (UTC)** : 20261221T195113Z
- **Mode** : OFFICIEL
- **PANDORA_MACHINE** : AMD Ryzen 5 5500, AMD Radeon RX 6700, 16 Go RAM, 1920x1080 (budget-performance.md s.1)
- **Commit** : 0ed72b74da27555144b840f5140c6bb0bd0d242c (feat/e1.2-4c)
- **Arbre** : propre (0 fichiers non suivis)
- **Dossier portable** : D:\Projects\Pandora-portable\Pandora-0.0.0-4c
- **Commit embarqué du portable** : 0ed72b74da27555144b840f5140c6bb0bd0d242c
- **OS** : Microsoft Windows 11 Professionnel 10.0.26300 (build 26300)
- **CPU** : AMD Ryzen 5 5500                                (6 c / 12 t)
- **RAM** : 15.9 Gio (libre au départ : 8.2 Gio)
- **GPU et pilote** : AMD Radeon RX 6700 (pilote Windows 32.0.21045.35002)
- **Pilote (run.json du produit)** : {'info': '26.12.1 (AMD proprietary shader compiler)', 'name': 'AMD proprietary driver'}
- **Écran** : 165.0 Hz, résolution [1920, 1080]
- **Alimentation** : {"activeScheme": "GUID du mode de gestion de l'alimentation�: 381b4222-f694-41f0-9685-ff5bb260df2e  (Utilisation normale)", "acOverlayGuid": "indisponible", "bestPerformanceOverlay": null}
- **Disque du portable** : KINGSTON SNV2S1000G / SSD / NVMe
- **Charge CPU avant mesure** : 3.0 %
- **Python** : 3.12.10
- **CARGO_BUILD_JOBS** : non posé
- **Étapes jouées** : build, portable, probe, ca153-startup, ca150-scene, ca154-memory, ca150-tracy, lab-path, ca152-shots, ca158-load, ca127-shadows, suivis-render, ca96-publish, ca159-latency, ca157-rate, ca156-testmass
- **Étapes sautées** : aucune
- **Durée de cette exécution** : 83.4 min
- **Veille système** : aucune veille (Kernel-Power 42/506) sur 2026-12-21 19:51:13 à 2026-12-21 21:14:52 UTC

## Verdict par critère

| CA | Critère | Verdict | Contrôles |
|---|---|---|---|
| CA-150 | ENF-01 + ENF-05 + ENF-20 simultanés, scène de référence E1.2 (26 corps, 12 lunes), ombres actives, 1 an/s, 60 s | **FAIL** | PASS 44, FAIL 1, ALERT 1, INFO 3 |
| CA-151 | CPU actif du fil de rendu <= 2,0 ms ; path <= 1,2 x B | **PASS** | PASS 2, INFO 2 |
| CA-152 | path : passe planètes <= 0,05 ms par décade >= 10^8 m, contenu E1.2 ; plein écran Saturne et Jupiter consigné | **PASS** | PASS 66, INFO 37 |
| CA-153 | ENF-03 démarrage <= 5 s (médiane de 5), lunes comprises | **PASS** | PASS 2, INFO 1 |
| CA-154 | ENF-04 pics RAM et VRAM <= 4 Go sur 60 s, scène E1.2 | **PASS** | PASS 10 |
| CA-155 | sous-budget GPU « ombres » remesuré : consigné | **CONSIGNÉ** | INFO 1 |
| CA-156 | D111 : coût des masses-tests <= 1,2 x E1.1, J2 terrestre compris | **FAIL** | PASS 7, FAIL 2 |
| CA-157 | m5 : débit à 5 ans/s avec lunes : consigné | **CONSIGNÉ** | PASS 8, INFO 4 |
| CA-158 | ENF-26 scène de charge par le crochet du produit : consigné, non bloquant | **À TRANCHER** | PASS 24, ALERT 1, INFO 6 |
| CA-159 | latence d'un événement immédiat <= 0,5 s (médiane de 20), lune comprise | **FAIL** | PASS 4, FAIL 3 |
| CA-127 | sous-budget GPU « ombres » <= 2,6 ms (D117) | **PASS** | PASS 5 |
| CA-96 | publication de la vue <= 0,45 ms en médiane, 26 corps | **PASS** | PASS 3 |
| SUIVI-10 | suivi : coût CPU des libellés : consigné | **CONSIGNÉ** | PASS 1, INFO 1 |
| SUIVI-20 | suivi : passe atmosphere au limbe : consigné, sous-budget à inscrire | **CONSIGNÉ** | PASS 1, INFO 3 |
| CA-03 | volet 4c : aucune panique ni plantage sur les exécutions | **PASS** | PASS 19 |

FAIL = au moins un contrôle en échec. À TRANCHER = écart non éliminatoire ou attribution manuelle (ALERT). CONSIGNÉ = critère informatif (CA-83). NON MESURÉ = étape sautée ou interrompue.

## Contrôles FAIL, ALERT et SKIP

| CA | Contrôle | Mesure | Seuil | Verdict | Détail |
|---|---|---|---|---|---|
| CA-150 | débit physique (médiane des passes) | 0.000 an/s | >= 0.999 an/s | FAIL | 0.000, 0.000, 0.000 ; un clic manqué sur le cran 1 an/s échoue ici |
| CA-150 | frames > 25 ms (toutes les passes) | 0, 0, 1 | 0 imputable à la physique | ALERT | attribution à faire : trace Tracy de l'étape ca80-tracy (aucune zone Tracy sur le fil de la physique : à examiner à la main, décision de l'orchestrateur) |
| CA-156 | [1 fil(s)] coût des masses-tests E1.2 / E1.1 (rapports appariés par ronde) | min x1.231, médiane x1.258, max x1.350 | ratio_max <= x1.2 | FAIL | 10 rondes ; coût des médianes E1.1 0.6378 s/an, E1.2 0.8021 s/an |
| CA-156 | [6 fil(s)] coût des masses-tests E1.2 / E1.1 (rapports appariés par ronde) | min x1.206, médiane x1.317, max x1.349 | ratio_max <= x1.2 | FAIL | 10 rondes ; coût des médianes E1.1 0.3094 s/an, E1.2 0.4075 s/an |
| CA-158 | débit physique, scène de charge complète (médiane des passes) | 0.177 an/s | >= 1 an/s (objectif ENF-26, non bloquant) | ALERT | scène de charge complète, un seul processus produit : rendu et physique simultanés ; 0.178, 0.174, 0.177 ; un clic manqué sur le cran 1 an/s donne ~0 ici |
| CA-159 | [Lune] latence (image exacte), médiane | infinie | <= 0.5 s | FAIL | min inf s, max inf s, 20 essai(s) sans image |
| CA-159 | [MasseTest] latence (image exacte), médiane | infinie | <= 0.5 s | FAIL | min inf s, max inf s, 20 essai(s) sans image |
| CA-159 | [Massif] latence (image exacte), médiane | infinie | <= 0.5 s | FAIL | min inf s, max inf s, 20 essai(s) sans image |

## Notes

- processus consignés (non bloquants) : claude, steelseriesengine, steelseriesgg

Détail de chaque étape : `steps/<étape>/measure.md` ; sorties brutes : `raw/<étape>/`.
