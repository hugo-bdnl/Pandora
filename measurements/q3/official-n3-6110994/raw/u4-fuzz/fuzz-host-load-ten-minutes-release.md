# Fuzz du chargement par l'hôte, scénario et partie (CA-72, ENF-19) : ten-minutes, profil release

- graine : 3
- durée demandée : 600 s ; mesurée : 600.0 s
- commit : 6110994ca52b4b41cd172912912aa81185af010e
- machine : hugo-desktop
- attente maximale du présentateur : 0.265 ms (limite 1000 ms)
- scénarios valides non envoyés (coût) : {"full-set": 15, "replay-over-one-year": 1}
- violation (plantage, chargement > 10 s, blocage de l'hôte, état modifié, clé inconnue) : aucune

## Scénarios (`Import`)

- entrées : 12789 (1279 par minute) ; acceptées : 3350 (dont mutées : 3349)
- durée maximale d'un chargement : 283.4 ms ; p99 (majorant) : 28.7 ms

### Refus par clé

- `ok` : 3350
- `scenario-duplicate-id` : 62
- `scenario-epoch-out-of-range` : 136
- `scenario-event-invalid` : 390
- `scenario-invalid` : 92
- `scenario-limit-exceeded` : 251
- `scenario-simulation-event` : 45
- `scenario-syntax` : 7730
- `scenario-too-large` : 1
- `scenario-unknown-format` : 278
- `scenario-unknown-generator` : 176
- `scenario-unsupported-version` : 244
- `world-scenario-mismatch` : 34

## Parties (`LoadGame`)

- entrées : 12804 (1280 par minute) ; acceptées : 1782 (dont mutées : 1781)
- durée maximale d'un chargement : 3301.8 ms ; p99 (majorant) : 12.3 ms

### Refus par clé

- `event-invalid-payload` : 15
- `event-unknown-kind` : 2
- `model-unknown-category` : 2
- `ok` : 1782
- `save-invalid` : 1467
- `save-section` : 1956
- `save-signature` : 212
- `save-syntax` : 5647
- `save-too-large` : 109
- `save-version-unsupported` : 910
- `scenario-epoch-out-of-range` : 14
- `scenario-limit-exceeded` : 1
- `sim-integration` : 10
- `sim-invalid` : 676
- `time-invalid-warp` : 1
