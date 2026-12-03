# Fuzz du chargement par l'hôte, scénario et partie (CA-72, ENF-19) : game-only-ten-minutes, profil test

- graine : 3
- durée demandée : 600 s ; mesurée : 600.2 s
- commit : aec9fb193990bcf3b17d0156581b71453f736dab (arbre modifié)
- machine : DESKTOP-RCVTEH3
- attente maximale du présentateur : 42.526 ms (limite 1000 ms)
- scénarios valides non envoyés (coût) : {}
- violation (plantage, chargement > 10 s, blocage de l'hôte, état modifié, clé inconnue) : aucune

## Scénarios (`Import`)

- entrées : 0 (0 par minute) ; acceptées : 0 (dont mutées : 0)
- durée maximale d'un chargement : 0.0 ms ; p99 (majorant) : 0.0 ms

### Refus par clé


## Parties (`LoadGame`)

- entrées : 14362 (1436 par minute) ; acceptées : 2002 (dont mutées : 2001)
- durée maximale d'un chargement : 6711.7 ms ; p99 (majorant) : 98.3 ms

### Refus par clé

- `event-invalid-payload` : 9
- `event-unknown-kind` : 2
- `model-out-of-range` : 2
- `ok` : 2002
- `save-invalid` : 1716
- `save-pre-moons` : 193
- `save-section` : 2235
- `save-signature` : 255
- `save-syntax` : 6112
- `save-too-large` : 131
- `save-version-unsupported` : 825
- `scenario-epoch-out-of-range` : 14
- `sim-integration` : 41
- `sim-invalid` : 806
- `time-invalid-warp` : 1
- `world-save-mismatch` : 17
- `world-save-provenance` : 1

## Entrée la plus lente (partie)

- graine : 3 ; rang : 11569 ; étiquette : `m11569`
- durée : 6711.7 ms ; issue : `sim-invalid`
- taille : 57877 octets (partie : écrite dans `slowest-game-input.bin`)
