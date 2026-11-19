# Fuzz du chargement par l'hôte, scénario et partie (CA-72, ENF-19) : ten-minutes, profil release

- graine : 3
- durée demandée : 600 s ; mesurée : 600.0 s
- commit : f4a984d3c38ff38c1e9f28a78bae44e4bae28f48
- machine : hugo-desktop
- attente maximale du présentateur : 0.237 ms (limite 1000 ms)
- scénarios valides non envoyés (coût) : {"full-set": 15, "replay-over-one-year": 1}
- violation (plantage, chargement > 10 s, blocage de l'hôte, état modifié, clé inconnue) : aucune

## Scénarios (`Import`)

- entrées : 12705 (1270 par minute) ; acceptées : 3323 (dont mutées : 3322)
- durée maximale d'un chargement : 48.7 ms ; p99 (majorant) : 28.7 ms

### Refus par clé

- `ok` : 3323
- `scenario-duplicate-id` : 62
- `scenario-epoch-out-of-range` : 136
- `scenario-event-invalid` : 389
- `scenario-invalid` : 92
- `scenario-limit-exceeded` : 249
- `scenario-simulation-event` : 44
- `scenario-syntax` : 7682
- `scenario-too-large` : 1
- `scenario-unknown-format` : 277
- `scenario-unknown-generator` : 172
- `scenario-unsupported-version` : 244
- `world-scenario-mismatch` : 34

## Parties (`LoadGame`)

- entrées : 12720 (1272 par minute) ; acceptées : 1772 (dont mutées : 1771)
- durée maximale d'un chargement : 3296.6 ms ; p99 (majorant) : 20.5 ms

### Refus par clé

- `event-invalid-payload` : 16
- `event-unknown-kind` : 2
- `ok` : 1772
- `save-invalid` : 1441
- `save-section` : 1957
- `save-signature` : 207
- `save-syntax` : 5618
- `save-too-large` : 109
- `save-version-unsupported` : 900
- `scenario-epoch-out-of-range` : 14
- `scenario-limit-exceeded` : 1
- `sim-integration` : 10
- `sim-invalid` : 672
- `time-invalid-warp` : 1
