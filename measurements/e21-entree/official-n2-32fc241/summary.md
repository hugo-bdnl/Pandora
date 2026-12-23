# Campagne de performance CA-169 (banc d'entrée d'E2.1) : mesures OFFICIELLES

## Configuration

- **Date (UTC)** : 20261223T131727Z
- **Mode** : OFFICIEL
- **PANDORA_MACHINE** : AMD Ryzen 5 5500, AMD Radeon RX 6700, 16 Go RAM, 1920x1080 (budget-performance.md s.1)
- **Commit** : 32fc24150553c895e614952798c8d89788fea763 (feat/e2.1-0)
- **Arbre** : propre (0 fichiers non suivis)
- **Dossier portable** : D:\Projects\Pandora-portable\Pandora-0.0.0-e21
- **Commit embarqué du portable** : 32fc24150553c895e614952798c8d89788fea763
- **OS** : Microsoft Windows 11 Professionnel 10.0.26300 (build 26300)
- **CPU** : AMD Ryzen 5 5500                                (6 c / 12 t)
- **RAM** : 15.9 Gio (libre au départ : 8 Gio)
- **GPU et pilote** : AMD Radeon RX 6700 (pilote Windows 32.0.21045.35002)
- **Pilote (run.json du produit)** : {'info': '26.12.1 (AMD proprietary shader compiler)', 'name': 'AMD proprietary driver'}
- **Écran** : 165.0 Hz, résolution [1920, 1080]
- **Alimentation** : {"activeScheme": "GUID du mode de gestion de l'alimentation�: 381b4222-f694-41f0-9685-ff5bb260df2e  (Utilisation normale)", "acOverlayGuid": "indisponible", "bestPerformanceOverlay": null}
- **Disque du portable** : KINGSTON SNV2S1000G / SSD / NVMe
- **Charge CPU avant mesure** : 4.0 %
- **Python** : 3.12.10
- **CARGO_BUILD_JOBS** : 6
- **Étapes jouées** : build, portable, probe, e21-reference, e21-tight, e21-cost
- **Étapes sautées** : aucune
- **Durée de cette exécution** : 24.3 min
- **Veille système** : aucune veille (Kernel-Power 42/506) sur 2026-12-23 13:17:27 à 2026-12-23 13:41:56 UTC

## Verdict par critère

| CA | Critère | Verdict | Contrôles |
|---|---|---|---|
| 169-REF-IMG | CA-169 référence : médiane >= 60 i/s et p99 <= 25 ms, à chaque passe | **PASS** | PASS 44, INFO 3 |
| 169-REF-DEBIT | CA-169 référence : débit >= 1 an/s, à chaque passe, mêmes images | **PASS** | PASS 41, INFO 2 |
| 169-SER-IMG | CA-169 variante serrée : médiane >= 60 i/s et p99 <= 25 ms, à chaque passe | **PASS** | PASS 44, INFO 3 |
| 169-SER-DEBIT | CA-169 variante serrée : débit >= 0,1 an/s, à chaque passe, mêmes images | **PASS** | PASS 41, INFO 2 |
| 169-FLUIDITE | hors D151 : fluidité de la date affichée (reculs, images périmées), à chaque passe des deux scènes | **À TRANCHER** | PASS 5, ALERT 3 |
| 169-COUT | CA-169 : coût d'un pas, pour calibrer le débit estimé : consigné, sans seuil | **CONSIGNÉ** | PASS 1, INFO 11 |
| CA-03 | aucune panique ni plantage sur les exécutions | **PASS** | PASS 7 |

FAIL = au moins un contrôle en échec. À TRANCHER = écart non éliminatoire ou attribution manuelle (ALERT). CONSIGNÉ = critère informatif (CA-83). NON MESURÉ = étape sautée ou interrompue. INVALIDE = une passe pilotée a raté son geste (cran 1 an/s non actif) : à rejouer, aucune valeur de preuve.

## Contrôles FAIL, ALERT et SKIP

| CA | Contrôle | Mesure | Seuil | Verdict | Détail |
|---|---|---|---|---|---|
| 169-FLUIDITE | [tight, passe 1] fluidité de la date affichée | 14.8 changements/s, arrêt le plus long 0.22 s, 210 recul(s) (le plus grand 3.58 j), sim_stale 95.7 % | 0 recul et sim_stale <= 1 % (convention du harnais, pas D151) | ALERT |  |
| 169-FLUIDITE | [tight, passe 2] fluidité de la date affichée | 14.8 changements/s, arrêt le plus long 0.22 s, 226 recul(s) (le plus grand 3.59 j), sim_stale 95.8 % | 0 recul et sim_stale <= 1 % (convention du harnais, pas D151) | ALERT |  |
| 169-FLUIDITE | [tight, passe 3] fluidité de la date affichée | 14.7 changements/s, arrêt le plus long 0.22 s, 216 recul(s) (le plus grand 3.56 j), sim_stale 95.7 % | 0 recul et sim_stale <= 1 % (convention du harnais, pas D151) | ALERT |  |

## Notes

- processus consignés (non bloquants) : claude, steelseriesengine, steelseriesgg

Détail de chaque étape : `steps/<étape>/measure.md` ; sorties brutes : `raw/<étape>/`.

## Fluidité de la date affichée, par passe (hors seuils D151)

| Scène | Passe | Changements de date par seconde | Arrêt le plus long | Reculs | Plus grand recul | Images périmées | Verdict |
|---|---|---|---|---|---|---|---|
| reference | passe 1 | 161.4 | 0.02 s | 0 | 0.00 j | 0.0 % | PASS |
| reference | passe 2 | 159.2 | 0.02 s | 0 | 0.00 j | 0.0 % | PASS |
| reference | passe 3 | 160.9 | 0.02 s | 0 | 0.00 j | 0.0 % | PASS |
| tight | passe 1 | 14.8 | 0.22 s | 210 | 3.58 j | 95.7 % | ALERT |
| tight | passe 2 | 14.8 | 0.22 s | 226 | 3.59 j | 95.8 % | ALERT |
| tight | passe 3 | 14.7 | 0.22 s | 216 | 3.56 j | 95.7 % | ALERT |
