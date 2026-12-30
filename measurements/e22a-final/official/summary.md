# Campagne de performance finale d'E2.2a (CA-254) : mesures OFFICIELLES

## Configuration

- **Date (UTC)** : 20261230T145958Z
- **Mode** : OFFICIEL
- **PANDORA_MACHINE** : AMD Ryzen 5 5500, AMD Radeon RX 6700, 16 Go RAM, 1920x1080 (budget-performance.md s.1)
- **Commit** : 628e60addf68a6ce607f2ef33b2378c96fb7006d (feat/e2.2a)
- **Arbre** : propre (0 fichiers non suivis)
- **Dossier portable** : D:\Projects\Pandora-portable\Pandora-0.0.0-e22f
- **Commit embarqué du portable** : 628e60addf68a6ce607f2ef33b2378c96fb7006d
- **OS** : Microsoft Windows 11 Professionnel 10.0.26300 (build 26300)
- **CPU** : AMD Ryzen 5 5500                                (6 c / 12 t)
- **RAM** : 15.9 Gio (libre au départ : 6.4 Gio)
- **GPU et pilote** : AMD Radeon RX 6700 (pilote Windows 32.0.21045.35002)
- **Pilote (run.json du produit)** : {'info': '26.12.1 (AMD proprietary shader compiler)', 'name': 'AMD proprietary driver'}
- **Écran** : 165.0 Hz, résolution [1920, 1080]
- **Alimentation** : {"activeScheme": "GUID du mode de gestion de l'alimentation�: 381b4222-f694-41f0-9685-ff5bb260df2e  (Utilisation normale)", "acOverlayGuid": "indisponible", "bestPerformanceOverlay": null}
- **Disque du portable** : KINGSTON SNV2S1000G / SSD / NVMe
- **Charge CPU avant mesure** : 4.3 %
- **Python** : 3.12.10
- **CARGO_BUILD_JOBS** : 4
- **Étapes jouées** : build, portable, probe, accueil, e21-reference, e21-tight, e22-avance, ca193-delai, e22-restes
- **Étapes sautées** : aucune
- **Durée de cette exécution** : 37.1 min
- **Veille système** : aucune veille (Kernel-Power 42/506) sur 2026-12-30 14:59:58 à 2026-12-30 15:37:15 UTC

## Verdict par critère

| CA | Critère | Verdict | Contrôles |
|---|---|---|---|
| 192-REF | ENF-27 référence : >= 60 i/s, p99 <= 25 ms, >= 1 an/s, à chaque passe | **FAIL** | PASS 46, FAIL 1, INFO 5 |
| 192-SER | ENF-27 variante serrée : >= 60 i/s, p99 <= 25 ms, >= 0,1 an/s, à chaque passe | **PASS** | PASS 47, INFO 5 |
| 192-RENDU | fil de rendu <= 2,0 ms, les deux scènes | **PASS** | PASS 2 |
| CA-193 | ENF-27 (2) : effet d'une création ou modification <= 0,5 s, médiane de 20 | **PASS** | PASS 4, INFO 1 |
| CA-202 | D163, variante serrée : date affichée sans recul ni arrêt de plus de 50 ms | **PASS** | PASS 1 |
| 192-FLUIDITE | fluidité de la date affichée | **PASS** | PASS 8 |
| 254-AVANCE | CA-254 pendant une avance : >= 60 i/s en médiane, aucune image > 25 ms due à la physique | **À TRANCHER** | PASS 9, ALERT 3 |
| 254-RESTES | CA-254 débits autour d'un reste : consignés | **CONSIGNÉ** | PASS 1, INFO 4 |
| CA-03 | aucune panique ni plantage sur les exécutions | **PASS** | PASS 20 |

FAIL = au moins un contrôle en échec. À TRANCHER = écart non éliminatoire ou attribution manuelle (ALERT). CONSIGNÉ = critère informatif (CA-83). NON MESURÉ = étape sautée ou interrompue. INVALIDE = une passe pilotée a raté son geste (cran 1 an/s non actif) : à rejouer, aucune valeur de preuve.

## Contrôles FAIL, ALERT et SKIP

| CA | Contrôle | Mesure | Seuil | Verdict | Détail |
|---|---|---|---|---|---|
| 192-REF | [passe 1] débit, sur les mêmes images | 0.999 an/s | >= 0.999 an/s | FAIL | pente du temps simulé affiché contre le temps mural |
| 254-AVANCE | [passe 1] images > 25 ms pendant l'avance | 2 sur 35575, pire 27.6 ms | aucune due à la physique | ALERT | à attribuer à la main |
| 254-AVANCE | [passe 2] images > 25 ms pendant l'avance | 2 sur 35358, pire 34.7 ms | aucune due à la physique | ALERT | à attribuer à la main |
| 254-AVANCE | [passe 3] images > 25 ms pendant l'avance | 3 sur 35635, pire 44.9 ms | aucune due à la physique | ALERT | à attribuer à la main |

## Notes

- processus consignés (non bloquants) : claude, steelseriesengine, steelseriesgg

Détail de chaque étape : `steps/<étape>/measure.md` ; sorties brutes : `raw/<étape>/`.
