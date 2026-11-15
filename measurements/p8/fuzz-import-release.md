# Fuzz de l'import de scénario (CA-72, ENF-19) : profil release

- graine : 2
- durée demandée : 600 s ; mesurée : 600.0 s
- entrées : 45465400 ; acceptées : 1032154
- durée maximale par entrée : 31.253 ms ; p99 (majorant) : 0.048 ms
- panique ou entrée > 1 s : aucune
- commit : 5ecabe44069ebb1916e58c2dac7b1adbfba81dd8
- machine : DESKTOP-RCVTEH3
- profil : release
- variantes manquantes : []

## Refus par clé

- `ok` : 1032154
- `scenario-duplicate-id` : 484401
- `scenario-epoch-out-of-range` : 711862
- `scenario-event-invalid` : 1297196
- `scenario-id-collision` : 117757
- `scenario-invalid` : 518427
- `scenario-limit-exceeded` : 1287043
- `scenario-simulation-event` : 239998
- `scenario-syntax` : 38014132
- `scenario-too-large` : 1
- `scenario-unknown-format` : 791903
- `scenario-unknown-generator` : 118734
- `scenario-unsupported-version` : 851792
