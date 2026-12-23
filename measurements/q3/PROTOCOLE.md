# Lot Q3 : protocole de la campagne de performance officielle

Auteur : qa-engineer. Statut : **campagne n° 1 jouée (commit `5d4568a`) puis jugée partiellement invalide** (§ 10 : scène hors plage
de temps, mise en veille pendant le fuzz) ; protocole corrigé (§ 10), campagne n° 2 à jouer après la correction de CA-84 dans le produit.
Une répétition non officielle a précédé (§ 9). Sources : spec 003 § 8.8 (CA-80 à CA-85) et lot Q3 (§ 6.1), spec 002 § 7.1 (conditions),
ADR-0017 point 6, `docs/architecture/budget-performance.md`, `measurements/q2/README.md` (CA-80 à CA-85 : « Q3 »),
`measurements/u4/README.md` (mesures officielles d'U4 reportées en Q3), `measurements/r3/README.md` (méthode 1080p).

> **Lot 4c d'E1.2** : la campagne de performance d'E1.2 (CA-150 à CA-159, CA-127, CA-96) a son protocole, `measurements/4c/PROTOCOLE.md`, et sa commande
> `python tools/q4c/run_q4c.py`. Elle réutilise le moteur de ce protocole (refus, repos, veille, reprise : § 1, § 3, § 7, § 10) ; ce document-ci reste celui de la campagne d'E1.1 (CA-80 à CA-85).

## 1. La commande

Une seule, depuis la racine du dépôt, dans PowerShell (le résultat de chaque ligne `set` ne vaut que pour la session) :

```powershell
cd D:\Projects\Pandora
$env:PANDORA_MACHINE = "AMD Ryzen 5 5500, AMD Radeon RX 6700, 16 Go RAM, 1920x1080 (budget-performance.md s.1)"
python tools/q3/run_q3.py
```

- `PANDORA_MACHINE` : valeur des campagnes précédentes (`measurements/r3/run_1080p.sh`, `budget-performance.md` § 1). Sans elle,
  le programme refuse (code 2) et ne lance rien.
- Sortie : `measurements/q3/official/` (`summary.md` = verdict par CA ; `steps/<étape>/measure.md` = tous les contrôles ;
  `raw/<étape>/` = `frames.csv`, `run.json`, journaux, capture `warmup.png`, trace Tracy). Une étape déjà présente n'est
  **jamais écrasée** : pour refaire une campagne, déplacer le dossier `official/` (ex. `official-invalide-AAAA-MM-JJ`) ; règle de
  reprise d'une étape invalidée : § 10.
- `python tools/q3/run_q3.py --list` affiche les étapes et la durée estimée sans rien lancer.
- Code de sortie : 0 aucun FAIL ni critère non mesuré ; 1 au moins un FAIL ou un critère non mesuré ; 2 refus.
- Le programme **refuse** (code 2, avant toute mesure) si : `PANDORA_MACHINE` absente ; arbre git modifié (fichiers suivis) ;
  un processus de la liste § 3 tourne ; charge CPU moyenne > 10 % sur 10 s (`GetSystemTimes`, sans requête WMI pendant la fenêtre) (et de nouveau après le repos de 5 min) ;
  `tracy-capture` absent du `PATH` ; une étape à jouer existe déjà dans `official/` ; `official/` porte le marqueur
  `NON-OFFICIELLE.txt` (§ 10) ; la veille ne peut pas être empêchée (§ 10).
- `--rehearsal` : répétition courte (§ 9), sorties hors `official/`, marquées « NON OFFICIELLE ». `--allow-dirty` et
  `--ignore-processes` contournent les refus mais rendent la campagne non officielle (sortie dans `rehearsal/`).

## 2. Ce que fait l'owner, à la main

| # | Moment | Action | Durée |
|---|---|---|---|
| 1 | Avant | Faire committer `tools/q3/`, `tools/harness/apprun.py`, `tools/README.md` et `measurements/q3/PROTOCOLE.md` (l'arbre doit être propre : les binaires embarquent `-dirty` sinon, contrôle D5, et le programme refuse) | 2 min |
| 2 | Avant | Préparer la machine (§ 3) | 10 min |
| 3 | Lancement | Lancer la commande du § 1 dans un terminal, puis **ne plus toucher ni souris ni clavier** : le produit prend le premier plan, la souris est pilotée (clics, molette, glisser) pendant les étapes `probe`, `ca80-scene`, `ca82-memory`, `ca80-tracy` (~15 min en tout, non consécutives) | 1 min |
| 4 | Pendant | Rien. Écran allumé, session déverrouillée, PC non éteint. Ne pas lancer d'autre programme | ~1 h 05 à 1 h 25 |
| 5 | Après | Lire `measurements/q3/official/summary.md` ; archiver (commit de `measurements/q3/official/`, l'orchestrateur écrit le rapport de validation) | 10 min |
| 6 | Facultatif | **Démarrage à froid** (informatif, non exigé par CA-81) : redémarrer Windows, attendre 5 min après l'ouverture de session sans rien ouvrir, puis `python tools/q3/run_q3.py --only probe ca81-startup --out measurements/q3/official-demarrage-a-froid` ; le premier des 5 essais est le seul à froid (consigné dans « essais ») | 10 min |

Tout le reste est automatique. Le démarrage à froid est la seule mesure qui exige un redémarrage ; il est facultatif.

## 3. Préparation de la machine (liste à cocher)

À faire avant la commande ; rien n'est modifié par le programme (réglages système : à votre charge).

- [ ] **Mode d'alimentation « Meilleures performances »** (Paramètres, Système, Alimentation et batterie, Mode d'alimentation). Le
      PC était en « Utilisation normale » lors du relevé de cette préparation : à changer. Le relevé est consigné dans
      `environment-*.json` (`power`) mais n'est pas bloquant.
- [ ] Windows Update : aucune installation en cours ni redémarrage en attente ; Assistant de concentration (notifications) activé.
- [ ] Fermer : navigateurs (Chrome, Edge, Firefox), Discord, Steam et autres lanceurs de jeux, surcouches AMD Software (Adrenalin :
      désactiver aussi l'overlay de métriques), Xbox Game Bar, rust-analyzer / IDE, toute session `cargo` ou agent Claude Code
      active (le programme détecte : discord, steam, steamwebhelper, epicgameslauncher, galaxyclient, battle.net, chrome, msedge,
      firefox, brave, opera, radeonsoftware, amdrsserv, gamebar, gamebarftserver, cargo, rustc, rust-analyzer, pandora,
      pandora-lab, tracy-profiler ; il consigne sans refuser : onedrive, steelseriesgg…, code, claude, node).
- [ ] OneDrive et SteelSeries : mettre en pause la synchronisation (ils étaient actifs lors de Q2).
- [ ] Écran : un seul moniteur, 1920 × 1080 à 165 Hz, mise à l'échelle Windows 100 % (le produit est lancé avec
      `PANDORA_MEASURE_SIZE` : zone client 1920 × 1080 ; le pilote vérifie `client=1920x1080`, sinon la passe est refusée).
- [ ] Veille et écran de verrouillage désactivés pour ~1 h 30 ; PC sur secteur, ventilation dégagée. Le programme empêche en plus la
      veille (`SetThreadExecutionState`, § 10) et contrôle le journal système après coup, mais ne modifie aucun réglage : ceinture et bretelles.
- [ ] Pilote GPU : **ne pas le mettre à jour**. Version à consigner dans le rapport : Windows indique `32.0.21045.16010`
      (Win32_VideoController), le produit consigne `26.10.1 (AMD proprietary shader compiler)` dans `run.json` ; les deux
      sont relevés automatiquement (`summary.md`, rubrique « GPU et pilote »).
- [ ] Machine au repos 5 min avant : **le programme attend lui-même 5 min** entre la fin des compilations et la première mesure
      (spec 002 § 7.1) puis vérifie la charge CPU.
- [ ] Refroidissement : 30 s de repos entre deux exécutions (automatique) ; 5 min après les compilations (automatique).
- [ ] Disque : ≥ 5 Go libres sur `D:` (dossier portable ≈ 1 Go, `target\q3-profiling`, traces).
- [ ] Données : `data/testmasses/full/` présent dans l'arbre (jeu complet, ADR-0019) ; `data/saves/demo-meteor-moon.pandora-save`
      est régénéré par `make_portable.py` (non suivi par git).

## 4. Critères mesurés

Toutes les passes du produit tournent sur **le dossier portable reconstruit par la campagne** (étape `portable` :
`make_portable.py --version 0.0.0-q3`, release sans profilage, jeu complet) : le dossier `Pandora-0.0.0` existant embarque
`d70f358…-dirty` (construit sur un arbre modifié), donc inutilisable comme mesure officielle ; il n'est pas touché (le
nouveau dossier est `D:\Projects\Pandora-portable\Pandora-0.0.0-q3`). Le commit embarqué est vérifié contre `HEAD` (FAIL sinon).

**Scène de référence** (CA-80, 82, 84, 85) : le produit n'a pas de scénario de mesure (ADR-0017 : réservé à `lab`). Elle est
jouée par des gestes (`tools/q3/gestures.py`, `tools/q3/drive.ps1`, gestes de R3 `run_1080p.sh manoeuvre`) : fenêtre client
1920 × 1080 en (0, 0) ; **saut de date vers 1980-01-01 00:00:00 UTC** (clic dans le champ « Aller à la date (UTC) » de la barre du
temps en (860, 1055), Ctrl+A, saisie, clic sur « Go » en (973, 1055), attente 1 s) ; clic sur le cran **1 an/s** de la barre du temps ;
chauffe 12 s ; molette : zoom de 400 km à 10^5 au
et retour (2 × 15 s) ; deux rotations ; recherche « Saturne » ; maintien 27 s. Fenêtre mesurée = frames après les **10 s de
chauffe** (≈ 69 s utiles ≥ 60 s). Une capture `warmup.png` par passe montre le cran « 1 yr/s » actif et la date (1980). Un clic manqué est détecté
par le débit physique mesuré (contrôle ENF-05) et par le contrôle « fenêtre dans la plage de simulation ».

**Pourquoi le saut de date** : le produit démarre le 2026-01-01 (`crates/app/src/product.rs`) et la plage de simulation s'arrête au
2076-12-31 (`crates/world/src/time.rs`, D42, EF-07) : à 1 an/s l'horloge atteint la borne à ~52,85 s et reste figée (campagne n° 1 : débit
0,605 an/s, 41 % d'images bornées, alors que le débit est de 1,000 an/s entre 5 et 50 s). La scène dure ~78 s à 1 an/s ; partie de
1980-01-01 elle finit vers 2058 (marge de ~18 ans avant 2076, de 4 ans après 1976-01-01 ; les masses-tests couvrent 1976-2076). Le contrôle
« fenêtre mesurée dans la plage de simulation » (par passe) échoue si la fenêtre sort de [1976 ; 2077[.

**Fenêtre et discontinuité de date** : le saut tombe vers 4,6 s et le cran 1 an/s vers 6,0 s après la première image (répétition
q3-jump) ; la chauffe officielle de 10 s les dépasse tous deux (marge de 4 s sur le cran). Par sécurité, le débit et la plage sont de
toute façon calculés après la **dernière discontinuité** de `sim_t_tdb_s` de la fenêtre (écart d'image à image > 0,25 an, dans les deux sens ;
la gigue observée reste sous ~0,08 an) ; une discontinuité dans la fenêtre donne une **ALERT** « discontinuité de date dans la fenêtre »
(jamais silencieuse), et la durée de fenêtre restante reste contrôlée. Un clic manqué sur le cran reste un FAIL du débit. La répétition
utilise une chauffe de 8 s (au lieu de 3 s : fenêtre avec saut et débit de -1,593 an/s).

| CA | Mesure | Build | Scénario | Durée et échantillons | Seuil | Sortie |
|---|---|---|---|---|---|---|
| CA-80 | ENF-01 + ENF-05 + ENF-20 simultanés | portable (release, sans profilage, `fifo` par défaut) | scène de référence (départ 1980-01-01), 1 an/s | 3 passes de ~78 s, 30 s de repos ; fenêtre ≥ 60 s ; ~10 000 frames par passe | fps médian ≥ 60 (médiane des 3 passes) ; p99 du temps de frame ≤ 25 ms (médiane) ; **0 bornage d'horloge** (aucune passe) ; débit physique ≥ 0,999 an/s ; fenêtre dans la plage 1976-2077 ; frames > 25 ms : 0 (sinon À TRANCHER) ; temps GPU médian consigné ; part des images `sim_stale` **consignée (INFO, sans seuil : l'owner le décidera)** ; 1080p, jeu `Full`, arbre propre | `raw/ca80-scene/pass-N/`, `steps/ca80-scene/` |
| CA-80 (Tracy) | attribution des frames longues, fps avec / sans profilage (ADR-0017 pt 6) | `target\q3-profiling` (`--features profiling`) | même scène, 1 passe, `tracy-capture` | ~2 min | trace conservée ; fps avec profilage consigné contre fps sans | `raw/ca80-tracy/scene.tracy`, `steps/ca80-tracy/` |
| CA-81 | ENF-03 démarrage | portable | lancement jusqu'à `PANDORA_FIRST_FRAME`, processus tué ensuite | 5 essais, 30 s de repos, médiane | médiane ≤ 5 s ; `testMassSet` = `Full` | `steps/ca81-startup/` |
| CA-82 | ENF-04 pics RAM et VRAM | portable | même scène, **passes séparées** de CA-80 (l'échantillonneur lance `typeperf` chaque seconde) | 2 passes de ~85 s, 1 échantillon par seconde (≥ 60 échantillons ou ≥ 60 s) | RAM (Private Bytes) ≤ 4 Go et VRAM (Dedicated Usage) ≤ 4 Go, par passe ; VRAM illisible = FAIL | `steps/ca82-memory/` |
| CA-83 | ENF-26 scène de charge | **portable** (`pandora.exe --load-scene`, lot 4c d'E1.2) ; puis `target\release` : `pandora-sim bench`, `pandora-lab drawcalls` | **scène complète : 300 massifs + 10^4 masses-tests, rendu ET physique simultanés** (mêmes gestes que CA-80 sans le saut de date, départ 1980-01-01 ; `scene_passes` passes, 1 an/s) ; pour comparaison, débit : 300 massifs (`bench-massive.json`), 10 ans, 6 fils ×3 puis 1 fil ; rendu : `drawcalls` (10^4 corps), `immediate` | ~8 min | **consigné**, non bloquant : débit ≥ 1 an/s et fps ≥ 60 sont des objectifs (écart = À TRANCHER pour l'owner) | `steps/ca83-load/` |
| CA-84 | CPU actif du fil de rendu | portable (produit) ; `target\release` (`lab path`) | produit : mêmes passes que CA-80 ; `path` : 3 passes de 60 s + 10 s de chauffe, `immediate` | idem | produit : médiane ≤ **2,0 ms** ; `path` ≤ 1,2 × B (B = 0,369 ms depuis le 2026-11-20, campagne n° 3 ; T-E1 : 0,156 ms) sinon À TRANCHER (« hausse justifiée consignée ») | `steps/ca80-scene/`, `steps/ca85-lab-path/` |
| CA-85 | passe planètes par décade | `target\release` (`lab path`) ; produit : consigné seulement | **verdict : `lab path`**, décades 10^8 à 10^25 m (contenu du prototype). Produit : décades 10^8 à 10^16 m (la manœuvre s'arrête à 10^5 au = 1,5·10^16 m, EF-09b), **INFO** | idem | `path` : médiane GPU `planets` ≤ 0,05 ms par décade (médiane des passes) ; décade non parcourue ou < 2 frames = FAIL. Produit : valeurs consignées (INFO), jamais un FAIL ni un ALERT | `steps/ca85-lab-path/` (verdict) ; `steps/ca80-scene/` (INFO) |
| CA-76 | EF-31b (3), mesure officielle d'U4 | `pandora-world`, test `j12_…`, release | jeu complet, 3 dates × (0 et 100 événements) | ~2 min | partie ≤ 32 000 000 o ; chargement (médiane de 5) ≤ 2 s | `raw/u4-game/j12.log` |
| CA-72 | ENF-19, mesure officielle d'U4 | `pandora-world`, test `u4_host_load_fuzz_ten_minutes`, release | fuzz hostile du chargement (scénario et partie), graine 3, 600 s | 12 min | 0 violation ; attente du présentateur ≤ 1 000 ms ; chargement ≤ 10 s | `raw/u4-fuzz/*.md`, `*.csv` |
| CA-03 | volet Q3 : 0 plantage, 0 panique | toutes les exécutions ci-dessus | marqueurs `PANDORA_FIRST_FRAME` / `PANDORA_DONE`, code 0, `stderr` vide | chaque passe | tous | dans chaque étape |

## 5. Déroulé et durée murale estimée

| Étape | Contenu | Estimation |
|---|---|---|
| `build` | `cargo build --release` (`pandora-lab`, `pandora-sim-cli`), binaires de test d'U4 (`nextest --no-run`), produit avec `profiling` dans `target\q3-profiling` | 12 min mesurés en répétition (1,0 + 8,3 + 2,8 min) ; jusqu'à 25 min à froid |
| `portable` | `make_portable.py` : release, jeu complet, démo, copie ~1 Go | 1 min mesuré (cache chaud), jusqu'à 8 min |
| repos | 5 min au repos, puis contrôle de la charge CPU | 5 min |
| `probe` | lance le portable 3 s : commit embarqué, pilote, écran, `testMassSet` | 0,5 min |
| `ca81-startup` | 5 démarrages | 2,3 min |
| `ca80-scene` | 3 passes | 5,5 min |
| `ca82-memory` | 2 passes avec échantillonnage | 3,8 min |
| `ca80-tracy` | 1 passe avec Tracy | 2 min |
| `ca85-lab-path` | 3 passes `lab path` | 5,2 min |
| `ca83-load` | `bench` ×4, `drawcalls` | 7,7 min |
| `u4-game` | j12 | 2 min |
| `u4-fuzz` | fuzz de 10 min | 12 min |
| **Total** | | **≈ 1 h 05 à 1 h 25**, dont 15 à 30 min de compilation |

Les mesures sensibles à l'activité de la machine (démarrage, scène, mémoire, `lab`) viennent **avant** les tests d'U4 (CPU saturé
pendant 12 min). Les gestes de souris n'ont lieu que pendant `probe`, `ca80-scene`, `ca82-memory` et `ca80-tracy`.

## 6. Ce que le programme consigne

`environment-<horodatage>.json` et la tête de `summary.md` : date UTC, `PANDORA_MACHINE`, commit et branche, état de l'arbre
(fichiers suivis modifiés, nombre de fichiers non suivis), commit embarqué du portable, OS et build, CPU, RAM totale et libre,
GPU et pilote (CIM et `run.json`), fréquence et résolution de l'écran, mode d'alimentation (schéma et surcouche), disque du portable,
version de Python, `CARGO_BUILD_JOBS`, charge CPU avant mesure, étapes jouées et sautées, durée.

## 7. Interprétation des verdicts

- **PASS** : tous les contrôles du CA sont PASS (INFO ignorés). **FAIL** : au moins un contrôle en échec (dont une mesure non
  prouvée : décade non parcourue, compteur VRAM illisible, `run.json` absent). **À TRANCHER** : un ALERT (écart non éliminatoire,
  ou frames > 25 ms à attribuer à la main dans la trace Tracy) ou un contrôle non exécutable. **CONSIGNÉ** : CA-83. **NON MESURÉ** :
  aucune donnée (étape sautée ou interrompue). Un CA n'est jamais PASS faute de contrôle.
- Une étape qui plante n'interrompt pas la campagne : contrôle FAIL, traceback dans `raw/<étape>/exception.txt`.

## 8. Risques connus avant la mesure (d'après les mesures existantes)

1. **CA-80 : bornage d'horloge probable** (levé pour la partie « fin de plage » par le saut de date, § 4 ; reste celui de R3). R3 (`budget-performance.md` § 2.5) : horloge bridée sur 21 % des images à 1 an/s avec le
   jeu complet ; `docs/SUIVIS.md` « CA-80 » (13 perturbateurs manquants, `time.rs:377`). Le critère « 0 bornage » est donc
   susceptible de FAIL ; le fps et le p99 étaient tenus (166 i/s, p99 11 ms).
2. **CA-84 produit : FAIL probable.** `cpu_active_ms` de la scène produit relevé en R3 au repos : médiane **4,5 à 4,7 ms**
   (`measurements/r3/1080p/{manoeuvre,static}/frames.csv`, fenêtre après 10 s) pour un seuil de 2,0 ms. Le seuil de 2,0 ms
   (spec 003 § 5.2, `[proposition PO]`) a été dérivé du `path` du `lab` (0,15 ms) ; le produit ajoute l'interface, le ciel et le
   pont du monde. À présenter à l'owner si confirmé.
3. **CA-85 produit** : tranché après la campagne n° 1. La spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul. Le
   contrôle produit mesurait en réalité 27 s de maintien sur Saturne (anneaux plein écran) à ~2,5·10^8 m d'altitude : non comparable.
   Il reste consigné (INFO, note renvoyant à la spec) ; le verdict de CA-85 ne dépend plus que de `ca85-lab-path`.
4. **CA-83** : depuis le lot 4c d'E1.2 la scène de charge complète (300 massifs + 10^4 masses-tests, rendu et physique simultanés) a un
   point d'entrée, `pandora --load-scene` (`crates/app/src/load_scene.rs`, mode de mesure, non une fonction utilisateur). Commande :
   `pandora.exe --load-scene --root <racine> --metrics <dossier>` ; l'étape `ca83-load` la joue sur le dossier portable et vérifie dans
   `run.json` (`loadScene`) que 300 massifs et 10^4 masses-tests sont chargés puis publiés (FAIL sinon). Composition : la scène d'E1.1
   (14 corps réels) + 286 corps de la ceinture + 10^4 masses-tests synthétiques (8 000 ceinture, 2 000 Kuiper), graine du prototype, UN
   bloc N-corps sans lunes (le schéma P-B des masses-tests refuse > 64 corps massifs). Départ 1980-01-01 (pas de saut de date : il
   reconstruirait le monde sans la scène). Les deux moitiés restent mesurées séparément, pour comparaison.
5. **ENF-20** : aucune zone Tracy sur le fil de la physique ; si des frames > 25 ms existent, l'imputation est manuelle.

## 9. Répétition du 2026-11-18 (non officielle)

`python tools/q3/run_q3.py --rehearsal --out <dossier de travail hors dépôt>` (`PANDORA_MACHINE` posée, `CARGO_BUILD_JOBS=4`), machine **non
au repos** (Discord, Brave, Radeon Software actifs ; les refus officiels sont tolérés en mode répétition), arbre modifié.

- Durée murale totale : **16,7 min**, dont 13,2 min de compilation (`build` 12,1 min : 1,0 + 8,3 + 2,8 ; `portable` 1,1 min) et ~3,5 min de
  mesures raccourcies (1 passe, fenêtre de 8 s, fuzz de 60 s). Aucun plantage de la chaîne : 11 étapes jouées, `summary.md` écrit.
- Chaîne vérifiée de bout en bout : construction du dossier portable, sonde (commit embarqué, pilote, 165 Hz, 1920 × 1080,
  `testMassSet` = `Full`), fenêtre au premier plan et zone client 1920 × 1080 contrôlée, clic sur le cran « 1 yr/s » (capture
  `warmup.png` relue : cran actif), scène jouée, fermeture propre (marqueurs, code 0, `stderr` vide), échantillonnage RAM / VRAM
  (pic 1 827 Mo / 1 250 Mo), `tracy-capture` (trace de 0,6 Mo, 140 000 zones), `lab path` sur 60 s (décades 10^8 à 10^25 toutes
  parcourues, 800 à 3 800 frames chacune), `bench` 300 corps (1,56 an/s à 6 fils sur 1 an simulé, 0,47 an/s à 1 fil), `drawcalls`
  (167 fps), j12 (7,94 Mo, chargement 0,089 s), fuzz de 60 s (0 violation, présentateur 0,37 ms).
- Refus vérifiés : sans `PANDORA_MACHINE` (code 2, rien lancé) ; en mode officiel sur ce poste : arbre modifié, processus
  `amdrsserv, brave, discord, radeonsoftware`, CPU 16 % (code 2, aucun dossier de sortie créé).
- Verdicts de la répétition **sans valeur de preuve** : les FAIL restants sont ceux qui doivent échouer hors campagne officielle
  (`-dirty` des binaires : arbre modifié) et un débit physique de 0,998 an/s mesuré sur une fenêtre de 8 s qui contient la montée
  en vitesse (la fenêtre officielle commence 10 s après la première frame, le clic a lieu vers 3 s). CA-84 produit : 4,7 ms (§ 8,
  risque 2) ; `lab path` : 0,39 à 0,55 ms contre 0,187 ms (1,2 × B), sur une machine occupée.
- Sorties : dossier de travail du lot (non versionné, hors dépôt).
- Le dossier `D:\Projects\Pandora-portable\Pandora-0.0.0-q3` a été créé par la répétition (build sur arbre modifié) ; la campagne
  officielle le reconstruit. Le dossier `Pandora-0.0.0` n'a pas été touché.

## 10. Corrections après la campagne n° 1 et règle de reprise

Campagne n° 1 : commit `5d4568a`, `measurements/q3/official/`. Trois points de protocole ont faussé des verdicts ; quatre corrections
du harnais (`tools/q3/`), aucun seuil n'a changé.

1. **Fin de plage (CA-80)** : saut de date vers 1980-01-01 avant le cran 1 an/s (§ 4), contrôle « fenêtre dans la plage de simulation ».
2. **Images en retard (CA-80)** : le produit écrit une colonne `sim_stale` dans `frames.csv` (1 : l'image affiche un instant différent de
   l'instant voulu). Le programme consigne (INFO) la part d'images `sim_stale` de la fenêtre mesurée, par passe ; « colonne absente » pour
   une sortie plus ancienne. Aucun seuil : décision de l'owner.
3. **CA-85, contrôle produit** : INFO, avec note (§ 8, risque 3).
4. **Mise en veille** : le fuzz de la campagne n° 1 a été invalidé par une veille de Windows (Kernel-Power 42 à 06:27:41).
   - Pendant toute la campagne (pré-vérifications comprises), `run_q3.py` appelle `SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED |
     ES_DISPLAY_REQUIRED)` puis rétablit `ES_CONTINUOUS` en sortie, y compris sur exception. Si l'appel échoue : refus (code 2), rien n'est mesuré.
   - Après coup, le programme interroge le journal `System` (fournisseur Microsoft-Windows-Kernel-Power, événement 42) sur l'intervalle
     de l'exécution. Une veille y figurant, **ou un journal illisible** (absence de veille non prouvée), donne : contrôle FAIL
     « aucune mise en veille pendant la campagne », `summary.md` et `summary.json` marqués NON OFFICIELLE, fichier `NON-OFFICIELLE.txt`
     dans le dossier de sortie, code de sortie 1. Le marqueur n'est jamais effacé par le programme : une reprise dans ce dossier est refusée
     (code 2) et ne peut pas le « blanchir ». Le résultat est consigné dans la rubrique « Veille système » de `summary.md`.

### Règle de reprise d'une étape invalidée

La règle codée dans le programme (`preflight`, inchangée) : une étape déjà présente n'est jamais écrasée, et **une campagne = un commit**
(le commit enregistré par chaque étape présente doit être égal à `HEAD`). Conséquences :

- **Toute correction commitée change `HEAD`** : les étapes restantes de l'ancien commit sont alors refusées. Une étape invalidée par une
  correction du produit ou du harnais impose donc une **nouvelle campagne complète** : déplacer l'ancien `official/` entier vers
  `measurements/q3/official-invalide-AAAA-MM-JJ/` (il garde sa valeur d'historique, aucune valeur de preuve), puis relancer la commande du § 1.
- **Reprise partielle (`--only`)** : possible seulement si `HEAD` n'a pas changé depuis les étapes conservées (invalidation sans correction,
  ex. étape plantée ou interrompue). Procédure : déplacer `steps/<étape>/` et `raw/<étape>/` vers `official-invalide-AAAA-MM-JJ/` (même
  arborescence), puis `python tools/q3/run_q3.py --only <étapes>`. Une étape qui lance le portable exige la sonde dans la même exécution :
  ajouter `probe` (et déplacer aussi `steps/probe` et `raw/probe`) ; `ca80-tracy` et `ca85-lab-path` exigent des binaires construits à `HEAD`.
  `summary.md` est régénéré sur l'ensemble des étapes présentes.
- Jamais de reprise dans un dossier portant `NON-OFFICIELLE.txt` : déplacer le dossier entier.
- `--skip`, `--allow-dirty`, `--ignore-processes` et `--rehearsal` rendent la campagne non officielle (§ 1) et n'écrivent jamais sous `official/`.
