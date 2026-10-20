# ADR-0002 : Runtime physique en TypeScript dans un Web Worker, derrière une interface `Integrator`

- Statut : Accepté (2026-10-11) ; remplacé en partie par ADR-0010 (2026-10-20) : TypeScript et Web Worker
  remplacés par Rust et un fil natif ; cœur sans GPU, interface d'intégrateur et REBOUND oracle hors ligne conservés
- Décideurs : owner (Hugo), orchestrateur, solution-architect

## Contexte
La simulation N-corps doit tourner à un rythme différent du rendu (jusqu'à ≥ 1 an simulé/s) sans bloquer
l'interface, être testable sans GPU et viser le déterminisme (rejeu, partage). Le code du projet est privé
alors que REBOUND, la référence du domaine, est sous GPL. Lié : ADR-0001 (repli WASM), ADR-0003, ADR-0005.

## Options considérées
| Option | Pour | Contre | Sources |
|---|---|---|---|
| TypeScript dans un Web Worker | Une seule langue ; thread dédié, UI fluide ; testable en Node (Vitest) ; float64 natif | Plus lent qu'un code natif compilé (écart **NON VÉRIFIÉ**) ; copie ou transfert des états vers le thread principal | https://developer.mozilla.org/en-US/docs/Web/API/Web_Workers_API |
| REBOUND compilé en WASM, embarqué | Intégrateurs de référence (IAS15, WHFast), validés par la littérature | Licence GPL : l'embarquer dans un site public impose de distribuer le code sous GPL, incompatible avec un code privé | https://rebound.hanno-rein.de/c_examples/simplest/ ; https://www.gnu.org/licenses/gpl-3.0.html |
| Physique sur le thread principal | Simple | Bloque le rendu à haute vitesse de temps | — |

## Décision
Physique écrite en TypeScript, exécutée dans un Web Worker, accessible uniquement via une interface
`Integrator` (pas, état, réinitialisation) ; REBOUND n'est **jamais embarqué** et sert d'**oracle de
validation hors ligne** (scripts de test locaux comparant nos trajectoires aux siennes).

- Le noyau (`sim-core`) ne dépend d'aucune API DOM ni WebGL ; le Worker n'est qu'un adaptateur.
- L'interface `Integrator` permet de remplacer l'implémentation par un module WASM (repli ADR-0001) ou
  d'ajouter un intégrateur sans toucher au reste.
- Choix des modèles physiques (IAS15 par défaut, correction 1PN, détection de collision continue) : à
  détailler dans `docs/physics/` par l'astrophysicien.

## Conséquences
- Plus facile : tests unitaires déterministes en Node, remplacement de l'intégrateur, conformité licence.
- Plus difficile : réimplémenter et valider IAS15 nous-mêmes ; protocole de messages Worker ↔ rendu.
- Risque : déterminisme inter-navigateurs non garanti si l'on utilise `Math.sin`, `Math.exp`, etc.,
  dont la précision est laissée à l'implémentation par ECMA-262. Suivi : rejeu garanti sur un même
  moteur JS ; usage des fonctions transcendantes dans la boucle d'intégration audité.
- Risque : REBOUND utilisé seulement en local ; aucun binaire ni code GPL dans le dépôt publié.
