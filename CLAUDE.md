# Solar System — simulateur interactif

Simulateur du système solaire réel (positions issues des éphémérides JPL à une date donnée), physique N-corps réelle, rendu réaliste type NASA Eyes. L'utilisateur peut modifier les paramètres physiques (masse, vitesse…), créer des événements (ex. impact de météore) et observer les conséquences. Extension prévue : objets hors système solaire.

## Rôles

- **Owner (Hugo)** : prend uniquement les grandes décisions (périmètre, stack, compromis réalisme/perf, priorités). On lui présente des options avec une recommandation, jamais une question ouverte.
- **Orchestrateur** (session principale, `.claude/agents/orchestrator.md`) : planifie, délègue aux agents de `.claude/agents/`, intègre, vérifie.

## Sources de vérité

- `docs/STATUS.md` : phase en cours, tâches, décisions en attente. À jour après chaque étape.
- `docs/00-cadrage/` : vision, périmètre, exigences, critères d'acceptation.
- `docs/adr/` : décisions d'architecture (format : skill `writing-adr`). Vérifier les ADR existants avant de proposer une option.
- `docs/physics/` : modèles physiques, constantes, sources, tolérances de validation.
- `docs/architecture/` : vues C4 et séquences.

## Règles projet

- Physique réelle : toute constante ou donnée initiale cite sa source (JPL, IAU, NASA). Pas de valeur de mémoire.
- Unités SI en interne sauf ADR contraire ; unité explicite dans les noms ou types.
- Assets (textures, modèles) : licence vérifiée et consignée dans `assets/LICENSES.md` avant ajout.
- Un fichier = un propriétaire par tâche : deux agents n'éditent jamais le même fichier en parallèle.
- Rien n'est « terminé » sans preuve : sortie de tests, mesure, capture d'écran.

## Commandes

- `/cadrage` : cadrage du projet ou d'une release (entretien owner + documents).
- Build, tests, lancement : à compléter une fois la stack choisie (ADR).
