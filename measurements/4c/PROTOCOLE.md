# Lot 4c d'E1.2 : protocole de la campagne de performance officielle

Auteur : qa-engineer. Statut : **harnais prêt, campagne non jouée** (contrôle à sec : § 10). Sources : spec 004 § 8.7 (CA-150 à CA-159), CA-127
(l. 291), ligne 4c (l. 173) ; `docs/00-cadrage/exigences.md` (ENF-01, 03, 04, 05, 20, 26) ; `docs/architecture/budget-performance.md` ;
`docs/SUIVIS.md` (lignes 10, 20 et 52) ; protocole de la campagne d'E1.1 `measurements/q3/PROTOCOLE.md` (conditions, refus, reprise : **repris tels
quels**, ce document ne répète que les différences).

**Choix de conception.** Le harnais est `tools/q4c/` et non une extension de `tools/q3/` : E1.2 a ses propres CA (CA-150 à CA-159), d'autres étapes
(bancs de coût des ombres, CA-96, CA-156, CA-157, CA-159, captures) et un autre verdict par critère ; mêler les deux aurait fait porter à Q3
(CA-80 à CA-85, campagnes archivées) des étapes et des seuils d'E1.2. `tools/q4c/` **réutilise le moteur de Q3** (`tools/q3/` : refus, repos,
veille, Tracy, pilotage de la souris, analyse de `frames.csv`, synthèse) et relabellise ses contrôles vers CA-150 à CA-159 ; `tools/q3/` n'a reçu
que des paramètres (nom d'étape, liste d'étapes) dont les défauts sont ceux de Q3 : ses 125 tests passent inchangés.

## 1. La commande

Une seule, depuis la racine du dépôt, dans PowerShell, **machine au repos, aucun jeu ouvert** :

```powershell
cd D:\Projects\Pandora
$env:PANDORA_MACHINE = "AMD Ryzen 5 5500, AMD Radeon RX 6700, 16 Go RAM, 1920x1080 (budget-performance.md s.1)"
python tools/q4c/run_q4c.py
```

- Sortie : `measurements/4c/official/` (`summary.md` = verdict par CA ; `steps/<étape>/measure.md` = tous les contrôles ; `raw/<étape>/` = `frames.csv`,
  `run.json`, journaux, captures, trace Tracy, sorties des bancs). Une étape déjà présente n'est **jamais écrasée** ; une campagne = un commit ;
  mêmes refus, mêmes codes de sortie (0 / 1 / 2), mêmes options (`--list`, `--rehearsal`, `--only`, `--skip`, `--allow-dirty`,
  `--ignore-processes`) et même règle de reprise que Q3 (`measurements/q3/PROTOCOLE.md` § 1 et § 10).
- `python tools/q4c/run_q4c.py --list` : étapes et durées estimées, sans rien lancer.
- Refus (code 2, avant toute mesure) : `PANDORA_MACHINE` absente ; arbre git modifié ; processus gênant (jeu, navigateur, Radeon Software, Game Bar,
  `cargo`...) ; **CPU moyen > 10 % sur 10 s**, vérifié de nouveau après le repos de 5 min ; `tracy-capture` absent du `PATH` ; étape déjà présente ;
  veille impossible à empêcher. Vérifié sur ce poste, owner en train de jouer : `REFUS ... arbre modifié ... processus à fermer : amdrsserv, gamebar,
  gamebarftserver, radeonsoftware ... machine non au repos : CPU moyen 26.9 %`, code 2, aucun dossier créé.

## 2. Durée estimée et moments sans souris

**Durée totale estimée : ≈ 1 h 30 (de 1 h 20 à 1 h 50)**, dont 15 à 25 min de compilation (`build`, `portable`) qui peuvent monter à 40 min à froid.
Chiffres de `--list` (compilation : ordre de grandeur) ; les durées des bancs `cargo` (`ca127-shadows`, `suivis-render`, `ca96-publish`,
`ca159-latency`, `ca157-rate`) viennent des sorties archivées des lots 2a, 2c, 1d, 1e et p6 et sont **à recaler à la première campagne**.

| Étape | Contenu | Souris pilotée ? | Estimation |
|---|---|---|---|
| `build` | `cargo build --release` (lab, sim), binaires des bancs (render, world, app, sans les lancer), produit avec profilage dans `target\q3-profiling` | non | 15 min |
| `portable` | `make_portable.py --version 0.0.0-4c` : **reconstruction du dossier portable `D:\Projects\Pandora-portable\Pandora-0.0.0-4c` avec le crochet `--load-scene`** (release sans profilage, jeu complet) | non | 8 min |
| repos | 5 min au repos puis contrôle de la charge CPU | non | 5 min |
| `probe` | lance le portable 3 s : commit embarqué, pilote, écran ; vérifie que les données portent 26 corps dont 12 lunes | oui | 0,5 min |
| `ca153-startup` | 5 démarrages jusqu'à `PANDORA_FIRST_FRAME` | non (fenêtre visible) | 2,3 min |
| `ca150-scene` | 3 passes de la scène de référence E1.2 à 1 an/s | **oui** | 5,7 min |
| `ca154-memory` | 2 passes avec échantillonnage RAM / VRAM | **oui** | 3,9 min |
| `ca150-tracy` | 1 passe sur le build `profiling` avec `tracy-capture` | **oui** | 2,1 min |
| `lab-path` | 3 passes `lab path` de 60 s | non (fenêtre `lab`) | 5,2 min |
| `ca152-shots` | Saturne puis Jupiter, plein écran, capture, maintien | **oui** | 2,4 min |
| `ca158-load` | scène de charge (crochet, 3 passes), bancs 300 massifs, `lab drawcalls` | **oui** (passes du produit) | 13,7 min |
| `ca127-shadows` | trois bancs de coût GPU des ombres (un à la fois) | non, **GPU exclusif** | 8 min |
| `suivis-render` | passe `atmosphere` au limbe ; coût CPU des libellés | non, GPU exclusif | 2,5 min |
| `ca96-publish` | publication de la vue, 26 corps | non | 1,5 min |
| `ca159-latency` | banc CA-45 (40 essais) | non | 5 min |
| `ca157-rate` | débit maximal du monde avec lunes (1 et 6 fils) | non | 6 min |
| `ca156-testmass` | banc du coût des masses-tests (point I-2 : absent) | non | 1 min |

**Ce que fait l'owner**

1. **Avant** (une fois, ~2 min) : faire committer `tools/q3/`, `tools/q4c/`, `measurements/4c/PROTOCOLE.md` et le produit à mesurer (arbre propre, sinon les binaires
   embarquent `-dirty` et le programme refuse) ; fermer jeux, navigateurs, Radeon Software (overlay compris), Xbox Game Bar, IDE, sessions `cargo` et agents ;
   préparer la machine comme `measurements/q3/PROTOCOLE.md` § 3 (mode « Meilleures performances », sur secteur, un moniteur 1920 × 1080 à 165 Hz, échelle 100 %,
   OneDrive en pause, pilote GPU non mis à jour, ≥ 5 Go libres).
2. **Lancer la commande** du § 1.
3. **Ne plus toucher ni souris ni clavier**, écran allumé, session déverrouillée, **du début de `probe` jusqu'à la fin de `ca158-load`** : fenêtre pilotée en
   premier plan, souris pilotée (clics, molette, glisser, frappes) pendant `probe`, `ca150-scene`, `ca154-memory`, `ca150-tracy`, `ca152-shots` et les passes du
   produit de `ca158-load` (~30 min en tout, entrecoupées de `ca153-startup` et de `lab-path`, où la souris n'est pas pilotée mais où aucun programme ne doit tourner).
   Pendant les bancs `cargo` (`ca127-shadows` et suivants, ~25 min) la souris est libre, **mais le PC doit rester inutilisé** : les bancs de coût GPU exigent un GPU libre
   (aucun jeu, aucune vidéo).
4. **Après** : lire `measurements/4c/official/summary.md` ; les CA « À TRANCHER » et « CONSIGNÉ » sont à présenter (§ 9) ; archiver par un commit de
   `measurements/4c/official/` ; l'orchestrateur écrit le rapport de validation.

## 3. Couverture des CA

| CA | Étape | Scénario | Durée | Seuil, sortie |
|---|---|---|---|---|
| **CA-150** | `ca150-scene` (+ `ca150-tracy`) | scène de référence E1.2 : 26 corps, 12 lunes, 10^4 masses-tests, ombres actives (réglage par défaut du produit) ; départ 1980-01-01, saut de date puis cran 1 an/s, zoom de 400 km à 10^5 au et retour, rotations, recherche « Saturne » ; 3 passes, fenêtre ≥ 60 s après 10 s de chauffe | 5,7 + 2,1 min | **un seul processus, les trois exigences sur les mêmes images** : fps médian ≥ 60 ; p99 ≤ 25 ms ; 0 bornage d'horloge ; débit ≥ 0,999 an/s ; frames > 25 ms : 0 (sinon ALERT, attribution dans la trace Tracy) ; temps GPU médian consigné ; scène E1.2 présente dans les données du portable (contrôle de `probe`) ; **ombres actives prouvées par `run.json` : point I-1** (sinon ALERT) |
| **CA-151** | `ca150-scene`, `lab-path` | produit : mêmes passes ; `lab path` : 3 passes de 60 s | idem, 5,2 min | produit : CPU actif du fil de rendu, médiane ≤ **2,0 ms** ; `path` ≤ 1,2 × B (B = 0,369 ms, soit 0,443 ms) sinon ALERT « hausse justifiée » (D30b) |
| **CA-152** | `lab-path`, `ca152-shots`, `ca150-scene` | `path` : décades 10^8 à 10^25 m ; plein écran sur Saturne (anneaux, ombres) et Jupiter (départ 2036-01-02 16:44 UTC, transit d'une ombre de lune catalogué par le banc D103), recherche, capture, maintien 25 s ; produit en scène de référence : décades 10^8 à 10^16 | 5,2 + 2,4 min | `path` : médiane GPU `planets` ≤ 0,05 ms dans chaque décade ≥ 10^8 m (décade non parcourue = FAIL) ; **`path` n'a pas le contenu E1.2 : ALERT permanente, point I-5** ; plein écran Saturne et Jupiter : passe planètes, GPU total, fps, p99 **consignés** (INFO) et captures `raw/ca152-shots/<planète>/capture.png` à présenter ; décades du produit consignées (INFO) |
| **CA-153** | `ca153-startup` | 5 lancements du portable jusqu'à `PANDORA_FIRST_FRAME` (données des lunes comprises : le portable les embarque), 30 s de repos entre deux | 2,3 min | médiane ≤ 5 s ; `testMassSet` = `Full` |
| **CA-154** | `ca154-memory` | scène de référence E1.2, 2 passes séparées, 1 échantillon par seconde (`typeperf`), ≥ 60 échantillons | 3,9 min | RAM (Private Bytes) ≤ 4 Go et VRAM (Dedicated Usage) ≤ 4 Go par passe ; VRAM illisible = FAIL |
| **CA-155**, **CA-127** | `ca127-shadows` | bancs `shadows_pass_cost` (2a), `e12_2b_cost`, `e12_2c_cost` : surcoût médian de `planets` + `atmosphere`, ombres actives moins coupées, 1080p, GPU saturé, 3 passes de 4 s par scène, GPU exclusif, un test à la fois (`--test-threads 1`) | 8 min | CA-127 : pire scène ≤ **2,6 ms** (D117) ; CA-155 : toutes les scènes **consignées** (suivi ligne 52 : coût des ombres au repos) ; échec d'un banc (assertion de son propre sous-budget) = FAIL |
| **CA-156** | `ca156-testmass` | banc du produit : coût des masses-tests (10^4) E1.2 contre E1.1, 1 et 6 fils, J2 terrestre actif | 1 min | rapport ≤ 1,2 (D111) ; `j2_earth=true` ; 10^4 masses-tests ; **banc absent : point I-2, ALERT** |
| **CA-157** | `ca157-rate` | banc `e12_1d_throughput` à 1 et 6 fils (débit maximal du monde du produit, lunes et 10^4 masses-tests) = mesure d'attente ; banc `ca157` à 5 ans/s par l'hôte | 6 min | consigné (m5) ; **banc à 5 ans/s absent : point I-3, ALERT** |
| **CA-158** | `ca158-load` | `pandora.exe --load-scene` (300 massifs, 10^4 masses-tests, rendu et physique simultanés), 3 passes de 1 an/s ; pour comparaison banc 300 massifs et `lab drawcalls` | 13,7 min | consigné ; fps médian ≥ 60 et débit ≥ 1 an/s sont des objectifs (écart = ALERT présenté à l'owner, non bloquant) ; 300 massifs et 10^4 masses-tests chargés puis publiés (FAIL sinon) |
| **CA-159** | `ca159-latency` | banc `p6f_ca45_latency` : `SubmitNow` à 1 an/s, 20 essais par classe, présentation à 60 Hz | 5 min | médiane ≤ 0,5 s par classe, essai sans image = infini ; **classe `Lune` (coupe du sous-système) et scène E1.2 : point I-4, ALERT** |
| CA-96 (remesure) | `ca96-publish` | `ca96_view_publish_median_with_26_bodies`, release, machine au repos | 1,5 min | médiane ≤ 0,45 ms ; vue de ≥ 26 objets et 10^4 masses-tests |
| suivi ligne 20 | `suivis-render` | `e12_3x_cost` : passe `atmosphere`, limbe à 400 km et disque, RX 6700 | 2,5 min | **consigné** ; sous-budget à inscrire au § 2.5 de `budget-performance.md` par l'orchestrateur (valeur du suivi : 2,42 à 2,63 ms) |
| suivi ligne 10 | `suivis-render` | `indicative_cpu_cost_of_labels_and_grouping_per_frame` (release) ; le coût dans le produit est dans CA-151 (`cpu_active_ms`) | idem | **consigné** ; le banc « corps plein écran, 0,09 ms » du suivi n'a pas de nom : question § 9 |
| CA-03 (volet 4c) | toutes | marqueurs `PANDORA_FIRST_FRAME` / `PANDORA_DONE`, code 0, `stderr` vide | chaque passe | tous |

Verdicts (mêmes règles que Q3, `measurements/q3/PROTOCOLE.md` § 7) : PASS ; FAIL (dont une mesure non prouvée : ligne absente, capture absente, étape plantée) ;
À TRANCHER (un ALERT : écart non éliminatoire ou **instrumentation absente**) ; CONSIGNÉ (CA-155, CA-157, CA-158, suivis : valeur sans seuil, mais un ALERT l'emporte) ;
NON MESURÉ (étape sautée ou interrompue). Un CA n'est jamais PASS faute de contrôle.

## 4. Mesures « simultanées » (CA-150, CA-158)

`ca150-scene` mesure fps, p99, bornage, débit et frames longues **dans le même processus et sur les mêmes images** (`frames.csv`) ; le débit est la pente de
`sim_t_tdb_s` contre `t_wall_s` après la dernière discontinuité de date ; la plage de simulation (1976-2076, D42) est contrôlée. `ca150-tracy` rejoue la scène sur le
build `profiling` pour attribuer les frames > 25 ms (aucune zone Tracy sur le fil de la physique : attribution à la main si ALERT). Scène de charge : `ca158-load`,
même principe sur `--load-scene`.

## 5. Captures plein écran (CA-152)

`ca152-shots` lance le portable une fois par planète : recherche de la planète par la boîte de recherche (le produit vole vers elle et la cadre), 9 s de vol, capture
PNG plein écran (`drive.ps1`, `shot:`), maintien de 25 s ; fenêtre mesurée = frames après 13 s (~20 s). Saturne : ombre des anneaux sur le globe et du globe sur les
anneaux, toujours visibles. Jupiter : saut de date vers 2036-01-02 16:44 UTC, milieu de la fenêtre `jup-2036-01-02` du banc D103
(`measurements/q4-e1.2/windows.csv`, transit d'ombre de lune galiléenne sur le disque, détecté sur Horizons) ; **la capture dit si l'ombre est visible** : sinon changer
`SHOT_START_UTC` dans `tools/q4c/shots.py` (une autre fenêtre du même fichier) et rejouer `--only probe ca152-shots` (reprise : `measurements/q3/PROTOCOLE.md` § 10).
Contrôles : capture écrite, caméra à moins de 10^10 m de la planète, fenêtre ≥ 8 s, ombres actives (I-1).

## 6. Sorties et reprise

Identiques à Q3. Une correction commitée change `HEAD` : **toute reprise après un commit du produit impose une campagne complète**. Il faut donc faire livrer et commiter
les points d'instrumentation du § 7 **avant** la campagne officielle, sinon CA-156, CA-157, CA-159 et CA-152 restent « À TRANCHER » et CA-150 aussi (preuve des ombres).

## 7. Points d'instrumentation à ajouter au produit (hors périmètre du qa-engineer)

Le harnais est prêt pour chacun : tant que le point manque, le CA concerné est « À TRANCHER » (ALERT), jamais PASS. Formats lus par `tools/q4c/parsers.py` (testés).

| N° | CA | Propriétaire | À ajouter |
|---|---|---|---|
| **I-1** | CA-150, CA-152 | render-dev / app (`crates/app/src/metrics.rs`) | `run.json` : objet `"shadows": {"enabled": true}` = valeur de `PostSettings::shadows_enabled` à la fin de la passe (et `"maxOccluders": n` facultatif). Preuve que les ombres étaient actives pendant la mesure. |
| **I-2** | CA-156 | physics-dev (`crates/world/tests/`, banc `#[ignore]`, nom contenant `ca156`) | coût **des masses-tests seules** par année simulée (phase des masses-tests de `NBodyRegion`, ou temps avec moins temps sans masses-tests, médiane d'au moins 5 rondes alternées), sur la scène d'E1.1 (14 corps) et sur le monde du produit (`e12_1d_common::product_world(true, true, n)`, 26 corps, sous-systèmes, **J2 terrestre actif sur les masses-tests**, D113), même jeu de 10^4 masses-tests, à 1 et 6 fils. Une ligne par nombre de fils : `CA156 threads=<1\|6> e11_s_per_year=<x> e12_s_per_year=<y> j2_earth=<true\|false> test_masses=10000`. Le banc B0 (`pandora-b0 tm-cost`) le fait sur le prototype sans J2 terrestre ; le monde n'expose pas de minuteur de phase. |
| **I-3** | CA-157 | physics-dev (`crates/world/tests/`, banc `#[ignore]`, nom contenant `ca157`) | monde du produit (26 corps, 12 lunes, 10^4 masses-tests) mené par l'hôte (`host::spawn`, `HostCommand::SetWarp(5.0 * JULIAN_YEAR_S)`, comme `i2_at_five_years_per_second_the_presented_instant_stays_published`), départ 1976-01-01 (100 ans de plage : 20 s à 5 ans/s), débit de l'instant présenté mesuré sur ≥ 8 s après 3 s de chauffe. Une ligne par nombre de fils (1 et 6) : `CA157 threads=<n> warp_years_per_s=5 achieved_years_per_s=<x> moons=12 test_masses=10000`. L'interface reste à 1 an/s (D73). |
| **I-4** | CA-159 | physics-dev (`crates/world/tests/p6f_ca45_latency.rs`) | jouer le banc CA-45 sur le **monde du produit à 26 corps** (aujourd'hui 14 corps) et ajouter une classe **`Lune`** : `SubmitNow` d'un événement sur un membre de sous-système (ex. `modify-body` du GM d'Io, ou `remove-body` d'une lune : coupe du sous-système), 20 essais, colonne `classe` = `Lune` dans `ca45-latency.csv` (mêmes colonnes). |
| **I-5** | CA-152 | render-dev (`crates/lab`) | `lab path` avec le contenu E1.2 : option de scène (aujourd'hui seule `r1`, 14 corps sans lunes ni ombres) portant les 26 corps, les formes aplaties et les ombres actives ; la spec (§ 8.7) exige « `path` avec le contenu E1.2 ». Variante à décider par l'owner : accepter les décades du produit (INFO dans `ca150-scene`) comme mesure de CA-152. |

## 8. Risques connus avant la mesure

1. **CA-151 produit : FAIL probable.** CPU actif du fil de rendu relevé à 4,5 à 4,7 ms (R3) pour un seuil de 2,0 ms ; l'interface, les libellés (suivi ligne 10) et les marqueurs
   de lunes s'ajoutent. À présenter.
2. **CA-150 : bornage d'horloge** et frames lentes avec 26 corps à 1 an/s : la physique des 26 corps coûte ~60 fois celle de 14 (suivi « lot 1a », ADR-0029) ; le débit tenu
   dépend du fil physique (6 fils). Un FAIL de ENF-05 est un résultat valide.
3. **CA-152** : `path` ne peut pas être PASS tant que I-5 manque ; la passe planètes du produit plein écran n'a pas de seuil (consignée).
4. Les bancs de coût GPU ne sont comparables qu'**entre eux dans la même exécution** (la ligne de base absolue d'une même scène a varié d'un facteur 2 entre sessions, 2a) :
   le verdict CA-127 n'utilise que les surcoûts appariés.
5. Durées des bancs `cargo` : estimations (§ 2), à recaler.
6. La compilation des bancs (`build`, étape « bancs ») est longue en release (~10 min à chaud) ; c'est la première raison d'un dépassement de la durée estimée.

## 9. Ce qu'il faudra montrer à l'owner

- **CA-152** : deux captures plein écran (`raw/ca152-shots/saturne/capture.png`, `raw/ca152-shots/jupiter/capture.png`) avec le tableau « passe planètes, GPU total, fps, p99 »
  par planète ; question : l'ombre des anneaux (Saturne) et l'ombre d'une lune (Jupiter) y sont-elles visibles ? les valeurs du produit sont consignées sans seuil (la spec ne
  fixe que celui de `path`) ; faut-il accepter les décades du produit à la place de `path` avec le contenu E1.2 (I-5) ?
- **CA-158** : écart de la scène de charge (fps, débit) aux objectifs d'ENF-26 (60 i/s, 1 an/s) ; non bloquant.
- **CA-155** et **suivi ligne 20** : valeurs mesurées au repos du sous-budget « ombres » (2,6 ms, D117) et de la passe `atmosphere` au limbe, avec proposition de sous-budget pour le § 2.5.
- **CA-157** : débit à 5 ans/s avec lunes, pour information.
- Question : le suivi ligne 10 cite « 0,09 ms pour un corps plein écran (build de test) » sans nommer le banc : lequel faut-il rejouer ?

## 10. Contrôle à sec (2026-12-19, owner en train de jouer : aucune mesure du produit, aucune souris, aucun GPU, aucune compilation)

- `python tools/q4c/run_q4c.py --list` : 16 étapes, total ≈ 88 min (`--rehearsal` : 36 min).
- Refus réels vérifiés sur ce poste : `python tools/q4c/run_q4c.py --only ca96-publish` → code 2 (arbre modifié, processus `amdrsserv`, `gamebar`, `gamebarftserver`, `radeonsoftware`,
  CPU 26,9 %), aucun dossier de sortie créé.
- Tests Python : `python -m unittest discover -s tools -t tools` : 644 tests, OK (2 ignorés, antérieurs) dont 84 de `tools/q4c/tests/` : lecture des sorties archivées réelles (2a, 2b, 2c), contrôles PASS / FAIL / ALERT de
  chaque CA, refus d'une machine non au repos (seuil 10 %, `main` refuse sans rien lancer), campagne simulée de bout en bout (étapes factices, `summary.md` de 4c), contrôle statique
  que chaque banc lancé par son nom existe dans les sources et lit les variables posées.
- **Non jouées, faute de pouvoir le faire sans gêner l'owner** : `ca152-shots` et les passes du produit (elles prennent la souris et le premier plan), les bancs `cargo` (compilation
  release de ~10 min de `pandora-render`, `pandora-world` et `pandora-app` : aucun binaire de test n'existe dans `target\release`, et les bancs GPU exigent un GPU libre), `portable`.
  Première exécution réelle : la campagne officielle ou une répétition `python tools/q4c/run_q4c.py --rehearsal` sur une machine libre.
