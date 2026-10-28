# Messages d'erreur français produced by `pandora-data` (`message_key` / `message_args`). Owner: lot P2.
data-root-not-found = Le dossier de données est introuvable (il doit contenir data/sources.json).
data-io = Le fichier de données « { $path } » n'a pas pu être lu : { $message }
data-schema = Le fichier de données « { $path } » est invalide : { $message }
data-out-of-range = La date ({ $t_tdb_s } s TDB) est hors de la plage des données disponibles (1976-01-01 à 2076-12-31 TDB).
data-missing-source = Le fichier de données « { $path } » ne cite aucune source, ou une source absente de data/sources.json.
data-digest-mismatch = Le fichier de données « { $path } » ne correspond pas à son index (empreinte SHA-256 { $actual } au lieu de { $expected }) : jeux mélangés ou fichier altéré.
data-testmasses-sample-fallback = Jeu complet des masses-tests absent ({ $path }) : repli sur l'échantillon réduit. Résultats non représentatifs : générer le jeu complet avec tools/data.
