# Parties livrées (`data/saves/`)

Dossier en lecture seule pour l'application (l'enregistrement sous `data/` est refusé, W-11). Il ne contient que des
parties **générées**, hors git comme le jeu complet de masses-tests (ADR-0019, ADR-0027 point 11) ; seul ce fichier est
versionné.

## `demo-meteor-moon.pandora-save`

Partie de démo EF-30 (D83) : le système solaire à `DEMO_DATE` (instant d'impact du scénario de démo moins 6 h), en
pause, facteur 3 600, sans événement, sans vue, `build_id` vide. Le tir du météore est fait en direct par le directeur de
démo ; la partie ne le contient pas. Chemin attendu par `app` : `DEMO_GAME_PATH`.

Génération, depuis la racine du dépôt (jeu complet de masses-tests requis, `data/testmasses/full/`) :

```
cargo run --release --locked -p pandora-sim-cli -- game demo --set full --out data/saves/demo-meteor-moon.pandora-save
```

- Source : `data/scenarios/demo-meteor-moon.pandora.json` (`--scenario` pour un autre fichier ; `--data` pour la racine).
- Sortie standard : résumé JSON `pandora-game-demo/1` (taille, SHA-256 du fichier, date, hachage D7).
- La commande relit la partie, la recharge et compare les hachages D7 ; code de sortie 1 en cas de différence.
- Les empreintes de `data/` de la partie sont celles des fichiers **LF** (`.gitattributes`, `eol=lf`) ; la commande
  refuse un fichier JSON de `data/` en CRLF (code 1).
- Variante de test, sur l'échantillon versionné de 18 masses-tests : `--set sample` (les tests la génèrent dans un
  dossier temporaire).
- Déterministe à binaire égal : deux exécutions, mêmes octets, quel que soit le nombre de fils (`--threads`).
- Le packaging (`tools/package/make_portable.py`) appelle cette commande (étape 2c, U4k) puis vérifie le rechargement.
