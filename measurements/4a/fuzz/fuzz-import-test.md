# Fuzz de l'import de scénario (CA-72, ENF-19) : profil test

- graine : 3
- durée demandée : 600 s ; mesurée : 600.1 s
- entrées : 37379240 ; acceptées : 837791
- durée maximale par entrée : 42.607 ms ; p99 (majorant) : 0.056 ms
- panique ou entrée > 1 s : aucune
- commit : 66062a7874f8a4e4da0e5b0bdf8b077e3a1a7b92 (arbre modifié)
- machine : DESKTOP-RCVTEH3
- profil : test
- variantes manquantes : []

## Refus par clé

- `ok` : 837791
- `scenario-duplicate-id` : 393140
- `scenario-epoch-out-of-range` : 575961
- `scenario-event-invalid` : 1047041
- `scenario-id-collision` : 95475
- `scenario-invalid` : 419213
- `scenario-limit-exceeded` : 1040809
- `scenario-pre-moons` : 229306
- `scenario-simulation-event` : 193367
- `scenario-syntax` : 31113327
- `scenario-too-large` : 1
- `scenario-unknown-format` : 646285
- `scenario-unknown-generator` : 95876
- `scenario-unsupported-version` : 691648
