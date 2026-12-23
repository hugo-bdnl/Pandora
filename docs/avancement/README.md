# Carte d'avancement

Page en lecture seule pour l'owner, consultable sur téléphone : <https://claude.ai/artifact/LKiQhbrMtjgVQuAiigSeXN>
(artefact privé, slug `9c7a8a97-2b50-4ffc-9c0e-4c12cf021fcd`). Elle résume `STATUS.md` et `perimetre.md`, qui font foi.

- `avancement.json` : les données, seul fichier à modifier en temps normal.
- `index.html` : la page, qui lit ce fichier et les images de `img/`.
- `images.py` : calcule `img/` à partir des textures du dépôt (numpy, Pillow, environ 4 minutes). À relancer seulement si on change un astre.
- `sauvegarde/da-2-futuriste.html` : direction artistique précédente. Pour y revenir, la copier sur `index.html` et republier.

## Mettre à jour, à chaque changement de `docs/STATUS.md`

1. Dans `avancement.json`, reprendre `maj`, `maintenant`, `prochain`, `attente` et `journal` (cinq entrées au plus, la plus
   récente en tête). Écrire pour l'owner : une phrase courte, sans numéro de critère ni de commit.
2. Mettre à jour l'`etat` des étapes, livrables, lots et tâches touchés : `fait`, `encours`, `prochain` ou `prevu` (défaut).
   Une tâche écrite en simple texte est `fait` si son lot l'est, sinon `prevu`.
3. `ici` donne la position du vaisseau : `id` de l'étape, `id` du livrable, `nom` du lot.
4. Au cadrage d'un livrable, remplacer son `contenu` par des `lots` avec leurs `taches`.
5. Republier : `get_artifact` (serveur `claude-artifacts`) pour la version en ligne, puis `publish_files` avec `slug`,
   `base_version` et le seul fichier `avancement.json`. Outil absent de la session : le dire à l'owner, la page garde l'ancien état.
6. Commiter `avancement.json` avec `STATUS.md`.

Le hook `.claude/hooks/avancement.js` rappelle l'étape oubliée en fin de tour. Il ne voit que le dépôt, pas la publication.

Voir la page en local : `python -m http.server 8765 --bind 127.0.0.1 --directory docs/avancement`.
