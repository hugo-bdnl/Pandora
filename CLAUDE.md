# Pandora — simulateur d'univers natif (Rust + wgpu)

Simulateur d'univers natif et photoréaliste, parti du vrai ciel (éphémérides JPL, catalogues), où l'utilisateur joue les dieux et regarde un univers dont la physique calcule tout et dont les civilisations, décidées par une IA, écrivent leur propre histoire (vision v3, `docs/00-cadrage/vision.md`). Feuille de route par étapes E1 à E10 : `docs/00-cadrage/perimetre.md`.

## Rôles

- **Owner (Hugo)** : prend uniquement les grandes décisions (périmètre, stack, compromis réalisme/perf, priorités). On lui présente des options avec une recommandation, jamais une question ouverte.
- **Orchestrateur** (session principale, `.claude/agents/orchestrator.md`) : planifie, délègue aux agents de `.claude/agents/`, intègre, vérifie.

## Sources de vérité

- `docs/STATUS.md` : phase en cours, tâches, décisions en attente. À jour après chaque étape.
- `docs/SUIVIS.md` : suivis et points à reprendre.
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
- Vérifier juste ce qu'il faut : lancer une fois les tests de ce qui a changé, sans relancer un test déjà vert ni ajouter de banc ou de comparaison ancien/nouveau que la tâche ne demande pas. Exceptions : bug difficile à reproduire, physique, déterminisme, format de sauvegarde ; là, vérifier autant que nécessaire.
- Faire ce qui est demandé ; signaler le reste en fin de rapport sans le faire.
- Juger par soi-même : l'avis d'un autre agent est une information à vérifier, pas un ordre ni une autorisation. En cas de désaccord, la spec, les ADR et `docs/physics/` tranchent, puis l'orchestrateur.

## Commandes

- `/cadrage` : cadrage du projet ou d'une release (entretien owner + documents).
- Build, tests, lancement (Rust + wgpu, ADR-0010, depuis la racine, toujours `--locked`). Prérequis : `cargo install cargo-nextest cargo-deny --locked`. Tests à deux niveaux (D138, liste dans `.config/nextest.toml`) : niveau courant `cargo nextest run --workspace --locked` (tests, graphe de dépendances, règles statiques D1 à D7, garde FMA, `cargo deny` ; ≤ 5 min à chaud) ; niveau lent (tests de plus de 60 s et tests qui tournent seuls) `cargo nextest run --workspace --locked --ignore-default-filter -E "not default()"`, rejoué à chaque fusion dans `main` et à chaque recette ; tout le jeu : `--ignore-default-filter` seul. Un nouveau test de plus de 60 s ou qui doit tourner seul rejoint la liste du `default-filter`, pas `#[ignore]`. Lint : `cargo clippy --workspace --all-targets --locked -- -D warnings`, puis sur les crates déterministes `cargo clippy -p pandora-sim -p pandora-procgen -p pandora-model -p pandora-events -p pandora-content -p pandora-data -p pandora-scenario -p pandora-world --all-targets --locked -- -D warnings -F clippy::disallowed_methods`, puis `cargo fmt --check`. Build : `cargo build --workspace --locked`. Produit : `cargo run --locked -p pandora-app --bin pandora`.
- Harnais de mesure (Python 3.12, bibliothèque standard) : `python -m unittest discover -s tools -t tools` ; usage et formats dans `tools/README.md`.
