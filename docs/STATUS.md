# Statut du projet

_Mis à jour : 2026-10-11_

## Phase

**0 — Mise en place de l'environnement** : terminée. Prochaine phase : **Cadrage** (`/cadrage`).

## Fait

- Équipe d'agents (`.claude/agents/`) : orchestrator, product-owner, astrophysicist, solution-architect,
  physics-dev, render-dev, ui-dev, qa-engineer, reviewer, tech-writer.
- Skills (`.claude/skills/`) : cadrage, feature-pipeline, decision-request, writing-adr,
  physics-validation, celestial-data-sources.
- Dépôt GitHub privé `Pandora`.

## Décisions de l'owner

| Date | Décision |
|---|---|
| 2026-10-11 | Sous-agents plutôt qu'agent teams pour l'instant ; réévaluer au démarrage du dev parallèle |
| 2026-10-11 | Pas de mod de routage de modèle ; faire un mod « panneau de conso tokens par agent » au démarrage du dev |
| 2026-10-11 | Dépôt GitHub `Pandora`, privé |
| 2026-10-11 | Réutiliser d'abord les textures de `Projet-POO` (Solar System Scope, CC BY 4.0) |

## En attente

- Cadrage : lancer `/cadrage`.

## Prochaines étapes

1. `/cadrage` → documents dans `docs/00-cadrage/`.
2. ADR de stack et d'architecture.
3. Au démarrage du dev : mod de suivi de consommation par agent.
