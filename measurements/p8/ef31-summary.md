# EF-31 en CLI sur le jeu complet (10 000 masses-tests) et fichier de démo (plan-p8.md § 6.2)

_Mesure refaite à la revue du lot P8 (code corrigé : bornes d'identifiants, export symétrique) ; hachages inchangés._

- Commit : `5604a88` (code corrigé de la revue P8, arbre propre, binaire `target/release/pandora-sim.exe` construit par `cargo build --release --locked -p pandora-sim-cli`).
- Machine : AMD64 Family 25 Model 80 Stepping 0, AuthenticAMD (12 processeurs logiques), Windows 11 Pro 10.0.26300, rustc 1.99.0.
- Jeu de masses-tests : `full` (`data/testmasses/full/`, 10 000 masses-tests). Aucune autre commande n'a tourné pendant les mesures.
- Sortie brute (JSON des commandes, code de sortie, durée en ms) : `ef31-cli-runs.txt`. Script exécuté : `ef31-run.sh`
  (chemins de sortie temporaires de la session) ; comparaison : `ef31-compare.py` (sortie reproduite plus bas).

## Commandes (extraits ; chaque ligne exacte est dans `ef31-cli-runs.txt`)

```text
pandora-sim events --script crates/sim-cli/tests/fixtures/ca23-p6-script.json --years 10 --testmasses full --threads 6     (H_A)
pandora-sim events ... --threads 1                                                                                          (contrôle)
pandora-sim scenario export --script crates/sim-cli/tests/fixtures/ca23-p6-script.json --testmasses full --out ca23.pandora.json
pandora-sim scenario run --file ca23.pandora.json --years 10 --threads 6 | 1 | 2 | 12                                      (H_B, H_C, +2)
pandora-sim scenario export --script crates/world/tests/fixtures/demo-meteor-moon.json --testmasses full --neutral-build --out <régénération>
cmp <régénération> data/scenarios/demo-meteor-moon.pandora.json                                                            (identique)
pandora-sim events --script crates/world/tests/fixtures/demo-meteor-moon.json --years 0.1 --testmasses full --threads 6 | 1
pandora-sim scenario run --file data/scenarios/demo-meteor-moon.pandora.json --years 0.1 --threads 6 | 1 | 2 | 12
pandora-sim scenario check --file data/scenarios/demo-meteor-moon.pandora.json                                             (exit 0)
```

## Résultats

| Série | Commande | Fils | Hachage D7 (état) | Durée (ms) |
|---|---|---|---|---|
| CA-23 | events (H_A) | 6 | d98cf477e2fd732183fdd3e143516acc45c95583396f17667948def821f4b10d | 4055 |
| CA-23 | events | 1 | d98cf477e2fd732183fdd3e143516acc45c95583396f17667948def821f4b10d | 8677 |
| CA-23 | scenario run (H_B) | 6 | d98cf477e2fd732183fdd3e143516acc45c95583396f17667948def821f4b10d | 3932 |
| CA-23 | scenario run (H_C) | 1 | d98cf477e2fd732183fdd3e143516acc45c95583396f17667948def821f4b10d | 9042 |
| CA-23 | scenario run | 2 | d98cf477e2fd732183fdd3e143516acc45c95583396f17667948def821f4b10d | 5790 |
| CA-23 | scenario run | 12 | d98cf477e2fd732183fdd3e143516acc45c95583396f17667948def821f4b10d | 2745 |
| démo | events | 6 | c81377f9347b494ceb6b448f516fcd577fffbfaf38e99362700f3165a379ba31 | 612 |
| démo | events | 1 | c81377f9347b494ceb6b448f516fcd577fffbfaf38e99362700f3165a379ba31 | 1284 |
| démo | scenario run (fichier versionné) | 6 | c81377f9347b494ceb6b448f516fcd577fffbfaf38e99362700f3165a379ba31 | 613 |
| démo | scenario run | 1 | c81377f9347b494ceb6b448f516fcd577fffbfaf38e99362700f3165a379ba31 | 1210 |
| démo | scenario run | 2 | c81377f9347b494ceb6b448f516fcd577fffbfaf38e99362700f3165a379ba31 | 863 |
| démo | scenario run | 12 | c81377f9347b494ceb6b448f516fcd577fffbfaf38e99362700f3165a379ba31 | 489 |

- Le hachage attendu de CA-23 par `events` (fixture de P6, `d98cf477...b4b10d`) est retrouvé octet pour octet.
- Compteurs (CA-23) : 13 événements, 13 appliqués, 1 impact, 1 `tidal-warning`, 0 ignoré ; identiques pour les 6 rejeux.
  Compteurs (démo) : 2 événements (spawn + impact détecté), 1 impact, 0 ignoré ; identiques.
- Avertissements de `scenario run` : `[]` pour les 8 rejeux (fichiers sans empreinte divergente, `build_id` vide pour la démo).
- La régénération de la démo par la commande est identique au fichier versionné (`cmp`), et `scenario check` rend `ok`.

Comparaison (`ef31-compare.py`, journaux comparés hors `id` de toute enveloppe et hors `seq` de simulation) :

```text
keys: ['commit', 'counters', 'journal', 'profile', 'reports', 'schema', 'state_hash', 'submitted', 't0_tdb_s', 't_end_tdb_s', 'testmasses', 'threads']
CA-23 ca23_events_t6 d98cf477e2fd732183fdd3e143516acc45c95583396f17667948def821f4b10d {'applied': 13, 'events': 13, 'impacts': 1, 'skipped': 0, 'tidal_warnings': 1}
   ca23_events_t1 d98cf477e2fd732183fdd3e143516acc45c95583396f17667948def821f4b10d hash_eq True counters_eq True journal_eq True warnings None
   ca23_run_t6 d98cf477e2fd732183fdd3e143516acc45c95583396f17667948def821f4b10d hash_eq True counters_eq True journal_eq True warnings []
   ca23_run_t1 d98cf477e2fd732183fdd3e143516acc45c95583396f17667948def821f4b10d hash_eq True counters_eq True journal_eq True warnings []
   ca23_run_t2 d98cf477e2fd732183fdd3e143516acc45c95583396f17667948def821f4b10d hash_eq True counters_eq True journal_eq True warnings []
   ca23_run_t12 d98cf477e2fd732183fdd3e143516acc45c95583396f17667948def821f4b10d hash_eq True counters_eq True journal_eq True warnings []
demo demo_events_t6 c81377f9347b494ceb6b448f516fcd577fffbfaf38e99362700f3165a379ba31 {'applied': 2, 'events': 2, 'impacts': 1, 'skipped': 0, 'tidal_warnings': 0}
   demo_events_file_script c81377f9347b494ceb6b448f516fcd577fffbfaf38e99362700f3165a379ba31 hash_eq True counters_eq True journal_eq True warnings None
   demo_run_t6 c81377f9347b494ceb6b448f516fcd577fffbfaf38e99362700f3165a379ba31 hash_eq True counters_eq True journal_eq True warnings []
   demo_run_t1 c81377f9347b494ceb6b448f516fcd577fffbfaf38e99362700f3165a379ba31 hash_eq True counters_eq True journal_eq True warnings []
   demo_run_t2 c81377f9347b494ceb6b448f516fcd577fffbfaf38e99362700f3165a379ba31 hash_eq True counters_eq True journal_eq True warnings []
   demo_run_t12 c81377f9347b494ceb6b448f516fcd577fffbfaf38e99362700f3165a379ba31 hash_eq True counters_eq True journal_eq True warnings []
```

Note : les `EventId` diffèrent entre `events` (qui intercale les événements de simulation entre les saisies) et
`scenario run` (qui rejoue un journal saisi tout entier à T0, les événements de simulation étant redétectés avec des
identifiants postérieurs) ; le critère du plan exclut ces identifiants. L'ordre, les époques, les types, les statuts et
les `seq` de l'utilisateur sont égaux.

## Verdict

| Critère | Résultat |
|---|---|
| CA-23 : H_A = H_B = H_C (et 1, 2, 6, 12 fils) | **TENU** |
| Démo : trois hachages égaux (events 6 et 1 fils, run 1, 2, 6, 12 fils), un impact | **TENU** |
| Compteurs égaux, journaux égaux hors EventId et seq de simulation | **TENU** |
| Fichier de démo = régénération par la commande | **TENU** |
