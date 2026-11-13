# Fuzz de l'import de scénario (CA-72, ENF-19) : profil test

- graine : 1
- durée demandée : 600 s ; mesurée : 600.0 s
- entrées : 40533559 ; acceptées : 920314
- durée maximale par entrée : 34.434 ms ; p99 (majorant) : 0.048 ms
- panique ou entrée > 1 s : aucune
- commit : 4d69c26d52662d583efa5347a32763df23348a67
- machine : DESKTOP-RCVTEH3
- profil : test
- variantes manquantes : []

## Refus par clé

- `ok` : 920314
- `scenario-duplicate-id` : 430564
- `scenario-epoch-out-of-range` : 634753
- `scenario-event-invalid` : 1154367
- `scenario-id-collision` : 105187
- `scenario-invalid` : 461323
- `scenario-limit-exceeded` : 1148045
- `scenario-simulation-event` : 214293
- `scenario-syntax` : 33894065
- `scenario-too-large` : 1
- `scenario-unknown-format` : 704792
- `scenario-unknown-generator` : 105530
- `scenario-unsupported-version` : 760325
