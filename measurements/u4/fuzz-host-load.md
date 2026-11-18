# Fuzz du chargement par l'hôte, scénario et partie (CA-72, ENF-19) : ten-minutes, profil release

- graine : 3
- durée demandée : 600 s ; mesurée : 600.0 s
- commit : 20c5ed1fb6b06442dec60a9d030dabbe9d684eb5 (arbre modifié)
- machine : DESKTOP-RCVTEH3
- attente maximale du présentateur : 0.273 ms (limite 1000 ms)
- scénarios valides non envoyés (coût) : {"full-set": 15, "replay-over-one-year": 1}
- violation (plantage, chargement > 10 s, blocage de l'hôte, état modifié, clé inconnue) : aucune

## Scénarios (`Import`)

- entrées : 13130 (1313 par minute) ; acceptées : 3443 (dont mutées : 3442)
- durée maximale d'un chargement : 54.2 ms ; p99 (majorant) : 28.7 ms

### Refus par clé

- `ok` : 3443
- `scenario-duplicate-id` : 65
- `scenario-epoch-out-of-range` : 138
- `scenario-event-invalid` : 401
- `scenario-invalid` : 92
- `scenario-limit-exceeded` : 258
- `scenario-simulation-event` : 45
- `scenario-syntax` : 7932
- `scenario-too-large` : 1
- `scenario-unknown-format` : 290
- `scenario-unknown-generator` : 178
- `scenario-unsupported-version` : 251
- `world-scenario-mismatch` : 36

## Parties (`LoadGame`)

- entrées : 13145 (1314 par minute) ; acceptées : 1838 (dont mutées : 1837)
- durée maximale d'un chargement : 1428.4 ms ; p99 (majorant) : 12.3 ms

### Refus par clé

- `event-invalid-payload` : 15
- `event-unknown-kind` : 2
- `model-unknown-category` : 2
- `ok` : 1838
- `save-invalid` : 1503
- `save-section` : 2000
- `save-signature` : 214
- `save-syntax` : 5808
- `save-too-large` : 111
- `save-version-unsupported` : 941
- `scenario-epoch-out-of-range` : 14
- `scenario-limit-exceeded` : 1
- `sim-integration` : 10
- `sim-invalid` : 685
- `time-invalid-warp` : 1
