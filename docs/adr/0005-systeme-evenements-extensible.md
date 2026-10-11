# ADR-0005 : Système d'événements extensible — commandes typées, horodatées et sérialisables

- Statut : Accepté (2026-10-11)
- Décideurs : owner (Hugo), orchestrateur, solution-architect

## Contexte
L'owner veut pouvoir modifier la masse des corps, faire apparaître des objets, provoquer des impacts « et
tout ce qu'on peut imaginer d'autre » : l'ouverture du système d'événements est une exigence
d'architecture. Il faut aussi annuler un événement, revenir en arrière dans le temps, rejouer et partager
un scénario (export/import JSON). Certains événements sont irréversibles (fusion lors d'un impact). Lié :
ADR-0002 (Worker, déterminisme).

## Options considérées
| Option | Pour | Contre | Sources |
|---|---|---|---|
| Événements = commandes typées, horodatées (TDB), sérialisables, appliquées entre deux pas d'intégration ; snapshots pour annuler | Ajout d'un type = nouveau module sans toucher l'intégrateur ; scénario = état initial + liste d'événements, rejouable ; annulation simple même pour les événements irréversibles | Mémoire des snapshots à borner ; découpage du pas à l'instant exact de l'événement | Patron Command / Event Sourcing : https://martinfowler.com/eaaDev/EventSourcing.html |
| Mutation directe de l'état par l'UI | Immédiat à coder | Pas de rejeu ni d'annulation ; couplage UI ↔ simulation ; non déterministe | — |
| Commandes inverses (undo par opération inverse) | Peu de mémoire | Impossible pour les événements irréversibles (fusion, suppression avec effets) | — |

## Décision
Tout changement de l'état simulé passe par un événement : une commande typée, horodatée en TDB,
sérialisable en JSON, appliquée par le noyau entre deux pas d'intégration (le pas est coupé à l'instant de
l'événement) ; l'annulation et le retour arrière reposent sur des snapshots d'état, et le rejeu
déterministe sur « état initial + journal d'événements ».

- Types R1, dans l'ordre : modifier un corps, supprimer un corps, faire apparaître un corps, impact.
- Un registre de types d'événements : chaque type fournit son schéma de validation et sa fonction
  d'application (état → nouvel état, sans mutation). Les événements produits par la simulation
  (collision détectée) suivent le même format.
- Le format JSON du journal porte une version, pour migrer les scénarios sauvegardés.
- Les modèles physiques des conséquences (fusion, cratère, débris) : à détailler dans `docs/physics/`.

## Conséquences
- Plus facile : nouveaux événements et corps hors système (R2+) sans réécriture du noyau ; sauvegarde
  et partage de scénarios ; tests de rejeu.
- Plus difficile : politique de snapshots (fréquence, budget mémoire) à fixer après mesure.
- Risque : rejeu identique seulement sur un même moteur JS (voir ADR-0002).
