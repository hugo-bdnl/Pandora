# Fuzz du chargement par l'hôte, scénario et partie (CA-72, ENF-19) : game-only-ten-minutes, profil test

- graine : 3
- durée demandée : 600 s ; mesurée : 600.0 s
- commit : 66062a7874f8a4e4da0e5b0bdf8b077e3a1a7b92 (arbre modifié)
- machine : DESKTOP-RCVTEH3
- attente maximale du présentateur : 38.865 ms (limite 1000 ms)
- scénarios valides non envoyés (coût) : {}
- violation (plantage, chargement > 10 s, blocage de l'hôte, état modifié, clé inconnue) : aucune

## Scénarios (`Import`)

- entrées : 0 (0 par minute) ; acceptées : 0 (dont mutées : 0)
- durée maximale d'un chargement : 0.0 ms ; p99 (majorant) : 0.0 ms

### Refus par clé


## Parties (`LoadGame`)

- entrées : 12818 (1282 par minute) ; acceptées : 1798 (dont mutées : 1797)
- durée maximale d'un chargement : 7714.4 ms ; p99 (majorant) : 114.7 ms

### Refus par clé

- `event-invalid-payload` : 8
- `event-unknown-kind` : 1
- `model-out-of-range` : 2
- `ok` : 1798
- `save-invalid` : 1525
- `save-pre-moons` : 165
- `save-section` : 2023
- `save-signature` : 229
- `save-syntax` : 5436
- `save-too-large` : 116
- `save-version-unsupported` : 728
- `scenario-epoch-out-of-range` : 13
- `sim-integration` : 35
- `sim-invalid` : 722
- `time-invalid-warp` : 1
- `world-save-mismatch` : 15
- `world-save-provenance` : 1

## Entrée la plus lente (partie)

- graine : 3 ; rang : 11569 ; étiquette : `m11569`
- durée : 7714.4 ms ; issue : `sim-invalid`
- taille : 57878 octets (partie : écrite dans `slowest-game-input.bin`)
