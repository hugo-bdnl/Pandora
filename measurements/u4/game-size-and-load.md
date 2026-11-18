# Partie : taille, durées, reprise (EF-31b, ADR-0027, plan U4 § 6.5)

- Commit : `dfd325f` (arbre : fichiers de `measurements/u4/` et `crates/ui/tests/u3g_cost.rs` en plus). Profil `release`.
- Machine : Ryzen 5 5500 (6 c / 12 t), 15,9 Go, Windows 11 Pro. **Mesure non officielle** : poste de dev avec ses outils ouverts
  (environ 5,8 Go libres au départ), `PANDORA_MACHINE` non posée.
- **j12 `full_set_game_size_and_load_time` existe désormais** (`crates/world/tests/u4_game_resume_more.rs`) : sa sortie est en
  fin de fichier (§ « j12 »). Au moment d'U4g il manquait ; la mesure ci-dessous, faite alors au niveau de l'application, est conservée.
  Mesure équivalente au niveau de l'application, **hôte réel**, jeu complet (`data/testmasses/full`), sans toucher `world` :
  source `sources/game_size_load.rs.txt` (test temporaire de `crates/app/tests`, retiré après la mesure).
  Commande : `cargo nextest run -p pandora-app --release --locked --run-ignored ignored-only -E 'test(zz_game_size_and_load)' --no-capture`.
- Méthode : monde construit à `t0` = la date, en pause, 0 ou 100 événements `modify-body` (masse de la Lune, planifiés
  à partir de t0 + 40 j, journal vérifié à 100) ; `SaveGame` (de l'ordre à `GameSaved`) ; puis `LoadGame` cinq fois (de l'ordre
  à `GameLoaded`) ; médiane de 5.

| Date (TDB minuit) | Événements | Taille totale (o) | Hors section (o) | Section (o) | Enregistrement (s) | Chargement, médiane de 5 (s) | min–max (s) | `read_save` seul (s) |
|---|---|---|---|---|---|---|---|---|
| 2000-01-01 | 0 | 7 899 875 | 2 988 538 | 4 911 337 | 0,102 | 0,100 | 0,099–0,101 | 0,021 |
| 2000-01-01 | 100 | 7 919 144 | 3 007 807 | 4 911 337 | 0,095 | 0,098 | 0,092–0,117 | 0,018 |
| 2026-01-01 | 0 | 7 909 882 | 2 998 545 | 4 911 337 | 0,100 | 0,093 | 0,090–0,099 | 0,020 |
| 2026-01-01 | 100 | 7 929 328 | 3 017 991 | 4 911 337 | 0,090 | 0,093 | 0,090–0,098 | 0,017 |
| 2070-01-01 | 0 | 7 919 885 | 3 008 548 | 4 911 337 | 0,094 | 0,096 | 0,094–0,110 | 0,020 |
| 2070-01-01 | 100 | 7 939 430 | 3 028 093 | 4 911 337 | 0,093 | 0,097 | 0,091–0,102 | 0,017 |

- Une seule section dans chaque fichier (4,9 Mo, constante : le jeu complet domine). « Hors section » = taille du fichier
  moins les sections (en-tête fixe, JSON, journal, magasin) : environ 3,0 Mo, dont 193 o par événement (100 événements :
  + 19,3 ko).
- Détail du chargement : `load_index` (index des masses-tests) 22 ms, `read_save` (lecture et analyse du conteneur) 17 à 21 ms ;
  le reste (décodage, `instantiate`, remplacement du monde) fait environ 55 à 60 ms. Les sous-durées de décodage et d'`instantiate`
  ne sont pas exposées par l'hôte : non relevées séparément.
- Enregistrement : mesuré **en pause** seulement (environ 0,09 à 0,10 s). L'enregistrement en marche à 1 j/s et le rejeu depuis
  `S` ne sont pas mesurés (indicatif).
- Démo livrée : 7 909 839 o (`data/saves/demo-meteor-moon.pandora-save`).

## Verdicts

| Critère | Valeur mesurée | Verdict |
|---|---|---|
| Taille <= 32 Mo (max de six) | 7,94 Mo | TENU |
| Taille > 16 Mo : ligne SUIVIS « compression v2 » | 7,94 Mo, non déclenchée | sans objet |
| Chargement <= 2 s (EF-31b (3), médiane de 5, jeu complet) | 0,093 à 0,100 s | TENU (facteur 20 de marge) |

## Reprise (j1, j2, j9, j10)

`cargo nextest run -p pandora-world --release --locked -E 'binary(u4_game_resume) | binary(u4_game_refusals)'` :
`Summary [ 5.392s] 18 tests run: 18 passed, 0 skipped` (j1 à j7, j3b/j3c/j3d, j6b, r1 à r7).

**Écart** : la numérotation du plan (j1 à j12) ne correspond pas à celle du code. Absents sous la forme décrite au plan :
j9 (`analytic_and_frozen_regions_round_trip`), j10 (`the_full_resume_state_survives` : bloc avec `Add` en attente, examen de Roche
armé, particule en contact), j8 (provenance) et j12. Voir README § 10.

## j12 `full_set_game_size_and_load_time` (`pandora-world`, release, hôte réel)

Test `#[ignore]` de `crates/world/tests/u4_game_resume_more.rs`, lancé avec
`cargo nextest run -p pandora-world --release --locked --run-ignored ignored-only -E 'test(j12_)' --no-capture`
(`CARGO_BUILD_JOBS=4`, 2026-11-16, même poste que ci-dessus, `PANDORA_MACHINE` non posée : mesure non officielle).
Même méthode que la mesure de l'application : jeu complet (`data/testmasses/full`), monde construit à la date, en pause, 0 ou 100
événements `modify-body` (masse de la Lune, planifiés à partir de t0 + 40 j, journal vérifié), `SaveGame`, puis `LoadGame` cinq fois
(médiane) ; l'état D7 après chargement est comparé à celui d'avant l'enregistrement. Le test échoue au-delà de 32 Mo, au-delà de
16 Mo (ligne SUIVIS « compression v2 ») et au-delà de 2 s de chargement.

| Date | Événements | Taille totale (o) | Hors section (o) | Section (o) | Enregistrement (s) | Chargement, médiane de 5 (s) | min-max (s) | `read_save` seul (s) |
|---|---|---|---|---|---|---|---|---|
| 2000-01-01 | 0 | 7 899 850 | 2 988 513 | 4 911 337 | 0,086 | 0,084 | 0,084-0,085 | 0,017 |
| 2000-01-01 | 100 | 7 919 118 | 3 007 781 | 4 911 337 | 0,085 | 0,083 | 0,083-0,085 | 0,016 |
| 2026-01-01 | 0 | 7 909 857 | 2 998 520 | 4 911 337 | 0,086 | 0,085 | 0,083-0,088 | 0,016 |
| 2026-01-01 | 100 | 7 929 303 | 3 017 966 | 4 911 337 | 0,085 | 0,086 | 0,085-0,088 | 0,016 |
| 2070-01-01 | 0 | 7 919 860 | 3 008 523 | 4 911 337 | 0,084 | 0,084 | 0,083-0,087 | 0,017 |
| 2070-01-01 | 100 | 7 939 405 | 3 028 068 | 4 911 337 | 0,091 | 0,085 | 0,084-0,089 | 0,016 |

Verdict : taille maximale 7 939 405 o (limite 32 Mo ; seuil « compression v2 » 16 Mo, non atteint) ; chargement maximal (médiane)
0,086 s (limite 2 s). Concordance avec la mesure de l'application : 7,90 à 7,94 Mo et 0,093 à 0,100 s ; les tailles diffèrent de 25 o
(champs `app_version` et `build_id` de l'en-tête) et le chargement est un peu plus court (pas de `product_file::scenario_config`).

## Reprise : tests du plan désormais présents

`j8` à `j10` (`u4_game_resume_more.rs`) et `j11` (`u4_game_refusals.rs`) : voir le compte rendu de la livraison et la section ci-dessus
pour j12. Le test j9 a révélé un défaut du codec de la région analytique (effectif minimal d'un emplacement surestimé, partie
illisible pour toute région analytique), corrigé dans `crates/world/src/region/analytic.rs`.
