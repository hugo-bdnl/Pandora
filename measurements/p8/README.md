# Mesures du lot P8 (export / import de scénario), sous-lot P8f

_Mesures de fuzz et d'EF-31 refaites à la revue du lot P8 sur le code corrigé (commits `4d69c26` et suivants, arbre propre) ; les mesures de l'import de 10 000 événements (`import-size.md`) et de CA-54 (`3154338`) sont celles du lot._

Machine : AMD64 Family 25 Model 80 (12 processeurs logiques), Windows 11 Pro 10.0.26300, rustc 1.99.0. Aucune autre
commande ne tournait pendant les campagnes et les mesures chronométrées.

| Critère | Verdict | Fichiers |
|---|---|---|
| EF-31 sur le jeu complet (10 000 masses-tests), script CA-23 sur 10 ans : export, puis rejeu à 1, 2, 6 et 12 fils, hachage = celui de `events` (`d98cf477...b4b10d`) | **TENU** | `ef31-summary.md`, `ef31-cli-runs.txt`, `ef31-compare.py`, `ef31-run.sh` |
| EF-30 / EF-31 sur la démo (`data/scenarios/demo-meteor-moon.pandora.json`) : régénération identique, trois hachages égaux (`c81377f9...ba31`), un impact | **TENU** | `ef31-summary.md`, `ef31-cli-runs.txt` |
| CA-54 volet P8 : catégorie factice sauvegardée, rechargée, 0 ligne de `crates/*/src/` dans le commit `3154338` ; retouche de revue (contre-épreuve réelle par l'hôte, `from_scenario` refuse le type inconnu) dans le commit `0a7fbbd`, lui aussi sans fichier de `crates/*/src/` | **TENU** | `ca54-diff.txt` |
| CA-72 : fuzz de l'import, profil `test`, graine 1, 600,0 s : 40 533 559 entrées (67 555/s), 0 panique, maximum 34,434 ms (minute 1, les autres minutes ≤ 3,717 ms) ; chaque minute à 4,02 à 4,07 millions d'entrées | **TENU** | `fuzz-import-test.md`, `fuzz-import-test.csv` |
| CA-72 : fuzz de l'import, `--release`, graine 2, 600,0 s : 45 465 400 entrées (75 772/s), 0 panique, maximum 31,253 ms (minute 1, les autres minutes ≤ 4,735 ms) ; chaque minute à 4,50 à 4,58 millions d'entrées | **TENU** | `fuzz-import-release.md`, `fuzz-import-release.csv` |
| Indicatives § 6.4 : parse 5 Mo, parse 10 000 événements, `from_envelopes`, `with_event_log`, import complet, tous < 1 s | **TENU** | `import-size.md` |

Aucun fichier `fuzz-failure-*`. Les deux campagnes atteignent chaque variante d'`ImportError` accessible depuis des octets
(`variantes manquantes : []`).

`fuzz-import-test-run1-clock-jump.{md,csv,log}` : première exécution du profil `test` du lot, **non retenue**. Mise en
veille probable de la machine (le nom des fichiers, « clock-jump », est resté) : 6 minutes de calcul réel avec des
entrées, puis plus rien (minute 7 à 0 entrée dans le CSV), 24 118 s mesurées par l'horloge et aussi par nextest ;
22 718 518 entrées, 0 panique, maximum 40,909 ms. Conservée pour traçabilité. La campagne du profil `test` retenue
alors portait la mention « arbre modifié » (fichier produit avec des fichiers non commités) ; la campagne actuelle est
faite sur un arbre propre.

Revue du lot P8, nouveaux contrôles de la campagne : la colonne `max_ms` du CSV est le maximum des entrées de la minute
(et non le maximum global), et le test échoue si une minute complète tombe sous 10 % de la médiane des entrées par minute
ou s'il manque des minutes complètes (une mise en veille ne fait plus « réussir » la campagne). Les deux campagnes
ci-dessus ont passé ces contrôles (11e ligne du CSV : minute partielle, 0 entrée).

Note de clôture (orchestrateur, 2026-11-13) : les commits `wip:` cités dans ces fichiers (`3154338`, `0a7fbbd`, `7ba1497`,
`5ecabe4`, `5604a88`…) ont été regroupés à la clôture du lot. Le test CA-54 est désormais le commit `f51c97d`, qui ne
contient que `crates/world/tests/p8f_ca54_scenario.rs` ; le code mesuré est inchangé (barrière 1293/1293 après
regroupement non rejouée : mêmes fichiers, vérifié par `git diff a9a7bf9 HEAD -- crates data` vide).
