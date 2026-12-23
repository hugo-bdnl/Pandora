# Fuzz du chargement par l'hôte, scénario et partie (CA-72, ENF-19) : scenario-only-ten-minutes, profil test

- graine : 3
- durée demandée : 600 s ; mesurée : 600.0 s
- commit : 66062a7874f8a4e4da0e5b0bdf8b077e3a1a7b92 (arbre modifié)
- machine : DESKTOP-RCVTEH3
- attente maximale du présentateur : 0.271 ms (limite 1000 ms)
- scénarios valides non envoyés (coût) : {"full-set": 8}
- violation (plantage, chargement > 10 s, blocage de l'hôte, état modifié, clé inconnue) : aucune

## Scénarios (`Import`)

- entrées : 2979 (298 par minute) ; acceptées : 763 (dont mutées : 762)
- durée maximale d'un chargement : 771.4 ms ; p99 (majorant) : 786.4 ms

### Refus par clé

- `ok` : 763
- `scenario-duplicate-id` : 22
- `scenario-epoch-out-of-range` : 40
- `scenario-event-invalid` : 89
- `scenario-invalid` : 27
- `scenario-limit-exceeded` : 62
- `scenario-pre-moons` : 20
- `scenario-simulation-event` : 14
- `scenario-syntax` : 1747
- `scenario-too-large` : 1
- `scenario-unknown-format` : 84
- `scenario-unknown-generator` : 50
- `scenario-unsupported-version` : 55
- `world-scenario-mismatch` : 5

## Parties (`LoadGame`)

- entrées : 0 (0 par minute) ; acceptées : 0 (dont mutées : 0)
- durée maximale d'un chargement : 0.0 ms ; p99 (majorant) : 0.0 ms

### Refus par clé


## Entrée la plus lente (scénario)

- graine : 3 ; rang : 201 ; étiquette : `m201`
- durée : 771.4 ms ; issue : `ok`
- taille : 1926 octets (partie : écrite dans `slowest-game-input.bin`)
