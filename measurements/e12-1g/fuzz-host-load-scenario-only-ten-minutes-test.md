# Fuzz du chargement par l'hôte, scénario et partie (CA-72, ENF-19) : scenario-only-ten-minutes, profil test

- graine : 3
- durée demandée : 600 s ; mesurée : 600.5 s
- commit : 89ba96c9e7b2e6598a47fb1b07fa7923af651c63 (arbre modifié)
- machine : DESKTOP-RCVTEH3
- attente maximale du présentateur : 2.353 ms (limite 1000 ms)
- scénarios valides non envoyés (coût) : {}
- violation (plantage, chargement > 10 s, blocage de l'hôte, état modifié, clé inconnue) : aucune

## Scénarios (`Import`)

- entrées : 3314 (331 par minute) ; acceptées : 858 (dont mutées : 857)
- durée maximale d'un chargement : 584.9 ms ; p99 (majorant) : 655.4 ms

### Refus par clé

- `ok` : 858
- `scenario-duplicate-id` : 26
- `scenario-epoch-out-of-range` : 44
- `scenario-event-invalid` : 99
- `scenario-invalid` : 32
- `scenario-limit-exceeded` : 63
- `scenario-pre-moons` : 33
- `scenario-simulation-event` : 16
- `scenario-syntax` : 1937
- `scenario-too-large` : 1
- `scenario-unknown-format` : 87
- `scenario-unknown-generator` : 53
- `scenario-unsupported-version` : 60
- `world-scenario-mismatch` : 5

## Parties (`LoadGame`)

- entrées : 0 (0 par minute) ; acceptées : 0 (dont mutées : 0)
- durée maximale d'un chargement : 0.0 ms ; p99 (majorant) : 0.0 ms

### Refus par clé

