# Fuzz du chargement par l'hôte, scénario et partie (CA-72, ENF-19) : ten-minutes, profil test

- graine : 3
- durée demandée : 600 s ; mesurée : 600.1 s
- commit : 66062a7874f8a4e4da0e5b0bdf8b077e3a1a7b92 (arbre modifié)
- machine : DESKTOP-RCVTEH3
- attente maximale du présentateur : 2.867 ms (limite 1000 ms)
- scénarios valides non envoyés (coût) : {"full-set": 5}
- violation (plantage, chargement > 10 s, blocage de l'hôte, état modifié, clé inconnue) : aucune

## Scénarios (`Import`)

- entrées : 2519 (252 par minute) ; acceptées : 629 (dont mutées : 628)
- durée maximale d'un chargement : 835.3 ms ; p99 (majorant) : 786.4 ms

### Refus par clé

- `ok` : 629
- `scenario-duplicate-id` : 19
- `scenario-epoch-out-of-range` : 36
- `scenario-event-invalid` : 79
- `scenario-invalid` : 25
- `scenario-limit-exceeded` : 56
- `scenario-pre-moons` : 20
- `scenario-simulation-event` : 10
- `scenario-syntax` : 1499
- `scenario-too-large` : 1
- `scenario-unknown-format` : 60
- `scenario-unknown-generator` : 40
- `scenario-unsupported-version` : 40
- `world-scenario-mismatch` : 5

## Parties (`LoadGame`)

- entrées : 2524 (252 par minute) ; acceptées : 324 (dont mutées : 323)
- durée maximale d'un chargement : 7366.8 ms ; p99 (majorant) : 114.7 ms

### Refus par clé

- `event-invalid-payload` : 3
- `ok` : 324
- `save-invalid` : 293
- `save-pre-moons` : 35
- `save-section` : 421
- `save-signature` : 51
- `save-syntax` : 1094
- `save-too-large` : 16
- `save-version-unsupported` : 150
- `sim-integration` : 3
- `sim-invalid` : 132
- `time-invalid-warp` : 1
- `world-save-mismatch` : 1

## Entrée la plus lente (scénario)

- graine : 3 ; rang : 895 ; étiquette : `m895`
- durée : 835.3 ms ; issue : `ok`
- taille : 1926 octets (partie : écrite dans `slowest-game-input.bin`)

## Entrée la plus lente (partie)

- graine : 3 ; rang : 4258 ; étiquette : `m4258`
- durée : 7366.8 ms ; issue : `sim-invalid`
- taille : 57877 octets (partie : écrite dans `slowest-game-input.bin`)
