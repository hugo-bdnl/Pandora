# Campagne de performance finale d'E2.1 (CA-192 à CA-194) : mesures OFFICIELLES

## Configuration

- **Date (UTC)** : 20261224T181732Z
- **Mode** : OFFICIEL
- **PANDORA_MACHINE** : AMD Ryzen 5 5500, AMD Radeon RX 6700, 16 Go RAM, 1920x1080 (budget-performance.md s.1)
- **Commit** : 410166e62168c735e6ad749195627331b7f41a58 (feat/e2.1-0)
- **Arbre** : propre (0 fichiers non suivis)
- **Dossier portable** : D:\Projects\Pandora-portable\Pandora-0.0.0-e21f
- **Commit embarqué du portable** : 410166e62168c735e6ad749195627331b7f41a58
- **OS** : Microsoft Windows 11 Professionnel 10.0.26300 (build 26300)
- **CPU** : AMD Ryzen 5 5500                                (6 c / 12 t)
- **RAM** : 15.9 Gio (libre au départ : 8.2 Gio)
- **GPU et pilote** : AMD Radeon RX 6700 (pilote Windows 32.0.21045.35002)
- **Pilote (run.json du produit)** : {'info': '26.12.1 (AMD proprietary shader compiler)', 'name': 'AMD proprietary driver'}
- **Écran** : 165.0 Hz, résolution [1920, 1080]
- **Alimentation** : {"activeScheme": "GUID du mode de gestion de l'alimentation�: 381b4222-f694-41f0-9685-ff5bb260df2e  (Utilisation normale)", "acOverlayGuid": "indisponible", "bestPerformanceOverlay": null}
- **Disque du portable** : KINGSTON SNV2S1000G / SSD / NVMe
- **Charge CPU avant mesure** : 1.0 %
- **Python** : 3.12.10
- **CARGO_BUILD_JOBS** : non posé
- **Étapes jouées** : build, portable, probe, demarrage, accueil, e21-reference, e21-tight, memoire, ca127-shadows, sources, ca194-debit, ca193-delai
- **Étapes sautées** : aucune
- **Durée de cette exécution** : 44.7 min
- **Veille système** : aucune veille (Kernel-Power 42/506) sur 2026-12-24 18:17:32 à 2026-12-24 19:02:26 UTC

## Verdict par critère

| CA | Critère | Verdict | Contrôles |
|---|---|---|---|
| 192-REF | CA-192 référence : >= 60 i/s, p99 <= 25 ms, >= 1 an/s, à chaque passe, mêmes images | **PASS** | PASS 47, INFO 5 |
| 192-SER | CA-192 variante serrée : >= 60 i/s, p99 <= 25 ms, >= 0,1 an/s, à chaque passe | **PASS** | PASS 47, INFO 5 |
| 192-OMBRES | CA-192 : ombres <= 2,6 ms (D117) | **PASS** | PASS 5, INFO 1 |
| 192-RENDU | CA-192 : fil de rendu <= 2,0 ms, les deux scènes | **PASS** | PASS 2 |
| 192-DEMARRAGE | CA-192 : démarrage <= 5 s (médiane de 5, à chaud) | **PASS** | PASS 2, INFO 2 |
| 192-MEMOIRE | CA-192 : mémoire vive et vidéo <= 4 Go chacune | **PASS** | PASS 26 |
| 192-SOURCES | CA-192 : surcoût GPU des sources secondaires contre 0,3 ms : consigné, non bloquant | **CONSIGNÉ** | PASS 1, INFO 1 |
| CA-193 | ENF-27 (2) : effet d'une création ou modification <= 0,5 s, médiane de 20 | **PASS** | PASS 4, INFO 1 |
| CA-194 | EF-50 : débit estimé à un facteur 2 du mesuré ; aucun avertissement sur la référence | **PASS** | PASS 4 |
| CA-202 | D163, variante serrée : date affichée sans recul ni arrêt de plus de 50 ms | **PASS** | PASS 1 |
| 192-FLUIDITE | hors D151 : fluidité de la date affichée (reculs, images périmées) | **PASS** | PASS 8 |
| CA-03 | aucune panique ni plantage sur les exécutions | **PASS** | PASS 15 |

FAIL = au moins un contrôle en échec. À TRANCHER = écart non éliminatoire ou attribution manuelle (ALERT). CONSIGNÉ = critère informatif (CA-83). NON MESURÉ = étape sautée ou interrompue. INVALIDE = une passe pilotée a raté son geste (cran 1 an/s non actif) : à rejouer, aucune valeur de preuve.

## Contrôles FAIL, ALERT et SKIP

Aucun.

## Notes

- processus consignés (non bloquants) : claude, steelseriesengine, steelseriesgg

Détail de chaque étape : `steps/<étape>/measure.md` ; sorties brutes : `raw/<étape>/`.
