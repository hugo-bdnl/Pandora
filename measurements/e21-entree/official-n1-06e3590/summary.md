# Campagne de performance CA-169 (banc d'entrée d'E2.1) : mesures OFFICIELLES

## Configuration

- **Date (UTC)** : 20261223T124804Z
- **Mode** : OFFICIEL
- **PANDORA_MACHINE** : AMD Ryzen 5 5500, AMD Radeon RX 6700, 16 Go RAM, 1920x1080 (budget-performance.md s.1)
- **Commit** : 06e35909af05667bf7b88edd3be02e11077c7faf (feat/e2.1-0)
- **Arbre** : propre (0 fichiers non suivis)
- **Dossier portable** : D:\Projects\Pandora-portable\Pandora-0.0.0-e21
- **Commit embarqué du portable** : 06e35909af05667bf7b88edd3be02e11077c7faf
- **OS** : Microsoft Windows 11 Professionnel 10.0.26300 (build 26300)
- **CPU** : AMD Ryzen 5 5500                                (6 c / 12 t)
- **RAM** : 15.9 Gio (libre au départ : 8 Gio)
- **GPU et pilote** : AMD Radeon RX 6700 (pilote Windows 32.0.21045.35002)
- **Pilote (run.json du produit)** : {'info': '26.12.1 (AMD proprietary shader compiler)', 'name': 'AMD proprietary driver'}
- **Écran** : 165.0 Hz, résolution [1920, 1080]
- **Alimentation** : {"activeScheme": "GUID du mode de gestion de l'alimentation�: 381b4222-f694-41f0-9685-ff5bb260df2e  (Utilisation normale)", "acOverlayGuid": "indisponible", "bestPerformanceOverlay": null}
- **Disque du portable** : KINGSTON SNV2S1000G / SSD / NVMe
- **Charge CPU avant mesure** : 2.7 %
- **Python** : 3.12.10
- **CARGO_BUILD_JOBS** : 6
- **Étapes jouées** : build, portable, probe, e21-reference, e21-tight, e21-cost
- **Étapes sautées** : aucune
- **Durée de cette exécution** : 24.8 min
- **Veille système** : aucune veille (Kernel-Power 42/506) sur 2026-12-23 12:48:04 à 2026-12-23 13:13:04 UTC

## Verdict par critère

| CA | Critère | Verdict | Contrôles |
|---|---|---|---|
| 169-REF-IMG | CA-169 référence : médiane >= 60 i/s et p99 <= 25 ms, à chaque passe | **PASS** | PASS 44, INFO 3 |
| 169-REF-DEBIT | CA-169 référence : débit >= 1 an/s, à chaque passe, mêmes images | **PASS** | PASS 41, INFO 2 |
| 169-SER-IMG | CA-169 variante serrée : médiane >= 60 i/s et p99 <= 25 ms, à chaque passe | **FAIL** | FAIL 5, ALERT 3 |
| 169-SER-DEBIT | CA-169 variante serrée : débit >= 0,1 an/s, à chaque passe, mêmes images | **FAIL** | FAIL 5, ALERT 3 |
| 169-FLUIDITE | hors D151 : fluidité de la date affichée (reculs, images périmées), à chaque passe des deux scènes | **FAIL** | PASS 4, FAIL 1 |
| 169-COUT | CA-169 : coût d'un pas, pour calibrer le débit estimé : consigné, sans seuil | **CONSIGNÉ** | PASS 1, INFO 11 |
| CA-03 | aucune panique ni plantage sur les exécutions | **PASS** | PASS 4 |

FAIL = au moins un contrôle en échec. À TRANCHER = écart non éliminatoire ou attribution manuelle (ALERT). CONSIGNÉ = critère informatif (CA-83). NON MESURÉ = étape sautée ou interrompue. INVALIDE = une passe pilotée a raté son geste (cran 1 an/s non actif) : à rejouer, aucune valeur de preuve.

## Contrôles FAIL, ALERT et SKIP

| CA | Contrôle | Mesure | Seuil | Verdict | Détail |
|---|---|---|---|---|---|
| 169-SER-IMG | [passe 1] exécution |  |  | FAIL | pilotage (during) en échec : drive.ps1 a rendu le code 4 (voir D:\Projects\Pandora\measurements\e21-entree\official\raw\e21-tight\pass-1\drive.log) : pid=25248 client=1920x1080 origin=0,0 shot D:\Projects\Pandora\measurements\e21-entree\official\raw\e21-tight\pass-1\warmup.png no clean exit |
| 169-SER-IMG | [passe 2] exécution |  |  | FAIL | pilotage (during) en échec : drive.ps1 a rendu le code 4 (voir D:\Projects\Pandora\measurements\e21-entree\official\raw\e21-tight\pass-2\drive.log) : pid=10344 client=1920x1080 origin=0,0 shot D:\Projects\Pandora\measurements\e21-entree\official\raw\e21-tight\pass-2\warmup.png no clean exit |
| 169-SER-IMG | [passe 3] exécution |  |  | FAIL | pilotage (during) en échec : drive.ps1 a rendu le code 4 (voir D:\Projects\Pandora\measurements\e21-entree\official\raw\e21-tight\pass-3\drive.log) : pid=41280 client=1920x1080 origin=0,0 shot D:\Projects\Pandora\measurements\e21-entree\official\raw\e21-tight\pass-3\warmup.png no clean exit |
| 169-SER-DEBIT | [passe 1] exécution |  |  | FAIL | pilotage (during) en échec : drive.ps1 a rendu le code 4 (voir D:\Projects\Pandora\measurements\e21-entree\official\raw\e21-tight\pass-1\drive.log) : pid=25248 client=1920x1080 origin=0,0 shot D:\Projects\Pandora\measurements\e21-entree\official\raw\e21-tight\pass-1\warmup.png no clean exit |
| 169-SER-DEBIT | [passe 2] exécution |  |  | FAIL | pilotage (during) en échec : drive.ps1 a rendu le code 4 (voir D:\Projects\Pandora\measurements\e21-entree\official\raw\e21-tight\pass-2\drive.log) : pid=10344 client=1920x1080 origin=0,0 shot D:\Projects\Pandora\measurements\e21-entree\official\raw\e21-tight\pass-2\warmup.png no clean exit |
| 169-SER-DEBIT | [passe 3] exécution |  |  | FAIL | pilotage (during) en échec : drive.ps1 a rendu le code 4 (voir D:\Projects\Pandora\measurements\e21-entree\official\raw\e21-tight\pass-3\drive.log) : pid=41280 client=1920x1080 origin=0,0 shot D:\Projects\Pandora\measurements\e21-entree\official\raw\e21-tight\pass-3\warmup.png no clean exit |
| 169-FLUIDITE | [tight] nombre de passes relevées | 0 | >= 3 | FAIL |  |
| 169-SER-IMG | nombre de passes analysées | 0 | >= 3 | FAIL |  |
| 169-SER-IMG | fenêtre mesurée par passe (après chauffe) | aucune | >= 60 s | FAIL |  |
| 169-SER-DEBIT | nombre de passes analysées | 0 | >= 3 | FAIL |  |
| 169-SER-DEBIT | fenêtre mesurée par passe (après chauffe) | aucune | >= 60 s | FAIL |  |
| 169-SER-IMG | [pass-1] ombres actives (run.json) | champ `shadows` absent de run.json | shadows.enabled = true et participants > 0 | ALERT | preuve absente : `run.json` d'un binaire antérieur au lot 4c (PROTOCOLE.md § 7) ; le réglage par défaut du produit est « ombres actives » (PostSettings), à confirmer par les captures |
| 169-SER-IMG | [pass-2] ombres actives (run.json) | champ `shadows` absent de run.json | shadows.enabled = true et participants > 0 | ALERT | preuve absente : `run.json` d'un binaire antérieur au lot 4c (PROTOCOLE.md § 7) ; le réglage par défaut du produit est « ombres actives » (PostSettings), à confirmer par les captures |
| 169-SER-IMG | [pass-3] ombres actives (run.json) | champ `shadows` absent de run.json | shadows.enabled = true et participants > 0 | ALERT | preuve absente : `run.json` d'un binaire antérieur au lot 4c (PROTOCOLE.md § 7) ; le réglage par défaut du produit est « ombres actives » (PostSettings), à confirmer par les captures |
| 169-SER-DEBIT | [pass-1] ombres actives (run.json) | champ `shadows` absent de run.json | shadows.enabled = true et participants > 0 | ALERT | preuve absente : `run.json` d'un binaire antérieur au lot 4c (PROTOCOLE.md § 7) ; le réglage par défaut du produit est « ombres actives » (PostSettings), à confirmer par les captures |
| 169-SER-DEBIT | [pass-2] ombres actives (run.json) | champ `shadows` absent de run.json | shadows.enabled = true et participants > 0 | ALERT | preuve absente : `run.json` d'un binaire antérieur au lot 4c (PROTOCOLE.md § 7) ; le réglage par défaut du produit est « ombres actives » (PostSettings), à confirmer par les captures |
| 169-SER-DEBIT | [pass-3] ombres actives (run.json) | champ `shadows` absent de run.json | shadows.enabled = true et participants > 0 | ALERT | preuve absente : `run.json` d'un binaire antérieur au lot 4c (PROTOCOLE.md § 7) ; le réglage par défaut du produit est « ombres actives » (PostSettings), à confirmer par les captures |

## Notes

- processus consignés (non bloquants) : claude, steelseriesengine, steelseriesgg

Détail de chaque étape : `steps/<étape>/measure.md` ; sorties brutes : `raw/<étape>/`.

## Fluidité de la date affichée, par passe (hors seuils D151)

| Scène | Passe | Changements de date par seconde | Arrêt le plus long | Reculs | Plus grand recul | Images périmées | Verdict |
|---|---|---|---|---|---|---|---|
| reference | passe 1 | 160.7 | 0.02 s | 0 | 0.00 j | 0.0 % | PASS |
| reference | passe 2 | 161.4 | 0.02 s | 0 | 0.00 j | 0.0 % | PASS |
| reference | passe 3 | 161.0 | 0.02 s | 0 | 0.00 j | 0.0 % | PASS |
