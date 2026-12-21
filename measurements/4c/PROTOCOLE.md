# Lot 4c d'E1.2 : protocole de la campagne de performance officielle

Auteur : qa-engineer. Statut : **harnais prêt, points d'instrumentation I-1 à I-5 livrés ; campagne n° 1 jouée le 2026-12-21 et NON RECEVABLE (geste du cran 1 an/s, § 11) ; à rejouer** (contrôle à sec : § 10). Sources : spec 004 § 8.7 (CA-150 à CA-159), CA-127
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
  `--ignore-processes`) et mêmes règles d'invalidation que Q3 (`measurements/q3/PROTOCOLE.md` § 1 et § 10) ; **pas de reprise partielle d'une campagne officielle** : une étape à refaire impose une campagne complète sur un arbre propre (§ 5, § 6).
- `python tools/q4c/run_q4c.py --list` : étapes et durées estimées, sans rien lancer.
- **Fermer Radeon Software avant la commande.** Tuer le processus (`Stop-Process`, `taskkill`) ne suffit pas : il se relance aussitôt. La commande qui le ferme proprement
  (vérifiée le 2026-12-21) est `& "C:\Program Files\AMD\CNext\CNext\cncmd.exe" exit` ; elle a suffi sans droits administrateur. Vérifier ensuite
  `Get-Process radeonsoftware, amdrsserv -ErrorAction SilentlyContinue` (aucune ligne attendue) ; le programme refuse (code 2) tant que l'un des deux tourne.
- Refus (code 2, avant toute mesure) : `PANDORA_MACHINE` absente ; arbre git modifié ; processus gênant (jeu, navigateur, Radeon Software, Game Bar,
  `cargo`...) ; **CPU moyen > 10 % sur 10 s**, vérifié de nouveau après le repos de 5 min ; `tracy-capture` absent du `PATH` ; étape déjà présente ;
  veille impossible à empêcher. Vérifié sur ce poste, owner en train de jouer : `REFUS ... arbre modifié ... processus à fermer : amdrsserv, gamebar,
  gamebarftserver, radeonsoftware ... machine non au repos : CPU moyen 26.9 %`, code 2, aucun dossier créé.

## 2. Durée estimée et moments sans souris

**Durée totale estimée : ≈ 1 h 40 (99 min selon `--list` ; de 1 h 30 à 2 h 00)**, dont 15 à 25 min de compilation (`build`, `portable`) qui peuvent monter à 40 min à
froid. Pire cas de `ca159-latency` : si le monde du produit à 26 corps ne tient pas 1 an/s, chaque essai attend son délai de 10 s (60 essais plus trois hôtes, ~12 min au lieu de 7) : +5 min.
Chiffres de `--list` (compilation : ordre de grandeur) ; les durées des bancs `cargo` (`ca127-shadows`, `suivis-render`, `ca96-publish`,
`ca159-latency`, `ca157-rate`) viennent des sorties archivées des lots 2a, 2c, 1d, 1e et p6 et sont **à recaler à la première campagne**.

| Étape | Contenu | Souris pilotée ? | Estimation |
|---|---|---|---|
| `build` | `cargo build --release` (lab, sim), binaires des bancs (render, world, app, sans les lancer), produit avec profilage dans `target\q3-profiling` | non | 15 min |
| `portable` | `make_portable.py --version 0.0.0-4c` : **reconstruction du dossier portable `D:\Projects\Pandora-portable\Pandora-0.0.0-4c` avec le crochet `--load-scene`** (release sans profilage, jeu complet) | non | 8 min |
| repos | 5 min au repos puis contrôle de la charge CPU | non | 5 min |
| `probe` | lance le portable 3 s : commit embarqué, pilote, écran ; vérifie que les données portent 26 corps dont 12 lunes et que les 13 textures de `MOON_TEXTURES` sont sous `assets/textures` (SHA-256 consignés ; une absente = FAIL) | oui | 0,5 min |
| `ca153-startup` | 5 démarrages jusqu'à `PANDORA_FIRST_FRAME` | non (fenêtre visible) | 2,3 min |
| `ca150-scene` | 3 passes de la scène de référence E1.2 à 1 an/s (attente de 4 s après le saut de date, § 11) ; **s'arrête après la passe 1 si le cran 1 an/s n'est pas actif** | **oui** | 5,9 min (2,2 si arrêt) |
| `ca154-memory` | 2 passes avec échantillonnage RAM / VRAM | **oui** | 3,9 min |
| `ca150-tracy` | 1 passe sur le build `profiling` avec `tracy-capture` | **oui** | 2,1 min |
| `lab-path` | 3 passes `lab path` (r1, référence B de CA-151) puis 3 passes `lab path --scene e12` (CA-152), de 60 s | non (fenêtre `lab`) | 11,0 min |
| `ca152-shots` | Saturne puis Jupiter, plein écran, capture, maintien | **oui** | 2,4 min |
| `ca158-load` | scène de charge (crochet, 3 passes), bancs 300 massifs, `lab drawcalls` | **oui** (passes du produit) | 13,7 min |
| `ca127-shadows` | trois bancs de coût GPU des ombres (un à la fois) | non, **GPU exclusif** | 8 min |
| `suivis-render` | passe `atmosphere` au limbe ; coût CPU des libellés | non, GPU exclusif | 2,5 min |
| `ca96-publish` | publication de la vue, 26 corps | non | 1,5 min |
| `ca159-latency` | banc CA-45 sur le monde du produit (3 classes `MasseTest`, `Massif`, `Lune`, **un hôte neuf par classe**, 20 essais chacune), seul le test de mesure (pas la décomposition) | non | 7 min (jusqu'à 12) |
| `ca157-rate` | débit maximal du monde avec lunes (1 et 6 fils) puis banc à 5 ans/s (1 et 6 fils) | non | 7 min |
| `ca156-testmass` | banc du coût des masses-tests, E1.1 contre produit, 1 et 6 fils | non | 3 min |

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
| **CA-150** | `ca150-scene` (+ `ca150-tracy`) | scène de référence E1.2 : 26 corps, 12 lunes, 10^4 masses-tests, ombres actives (réglage par défaut du produit) ; départ 1980-01-01, saut de date puis cran 1 an/s, zoom de 400 km à 10^5 au et retour, rotations, recherche « Saturne » ; 3 passes, fenêtre ≥ 60 s après 10 s de chauffe | 5,7 + 2,1 min | **un seul processus, les trois exigences sur les mêmes images** : fps médian ≥ 60 ; p99 ≤ 25 ms ; 0 bornage d'horloge ; débit ≥ 0,999 an/s ; frames > 25 ms : 0 (sinon ALERT, attribution dans la trace Tracy) ; temps GPU médian consigné ; scène E1.2 présente dans les données du portable (contrôle de `probe`) ; **ombres actives prouvées par le `run.json` de chaque passe (3 passes de `ca150-scene`, passe Tracy, sonde) : `shadows.enabled` vrai et `shadows.participants` > 0** (coupées ou 0 participant : FAIL ; champ absent : ALERT, binaire antérieur au lot 4c) |
| **CA-151** | `ca150-scene`, `lab-path` | produit : mêmes passes ; `lab path` r1 : 3 passes de 60 s, puis `lab path --scene e12` : 3 passes | idem, 11,0 min | produit : CPU actif du fil de rendu, médiane ≤ **2,0 ms** ; `path` r1 ≤ 1,2 × B (B = 0,369 ms, soit 0,443 ms ; même scène que B) sinon ALERT « hausse justifiée » (D30b) |
| **CA-152** | `lab-path`, `ca152-shots`, `ca150-scene` | `path --scene e12` (26 corps, 12 lunes, aplatissements, ombres ; `scene.json` : `shadowParticipants` > 0 ; `run.json` : `shadows.enabled` et `shadows.participants` > 0 ; 0 = FAIL) : décades 10^8 à 10^25 m ; plein écran sur Saturne (anneaux, ombres) et Jupiter (départ 2036-01-02 16:44 UTC, transit d'une ombre de lune catalogué par le banc D103), recherche, capture, maintien 25 s ; produit en scène de référence : décades 10^8 à 10^16 | 11,0 + 2,4 min | `path` : médiane GPU `planets` ≤ 0,05 ms dans chaque décade ≥ 10^8 m (décade non parcourue = FAIL) ; `path` r1 (E1.1) rejoué pour CA-151 : ses décades sont consignées (INFO) ; plein écran Saturne et Jupiter : passe planètes, GPU total, fps, p99 **consignés** (INFO) et captures `raw/ca152-shots/<planète>/capture.png` à présenter ; décades du produit consignées (INFO) |
| **CA-153** | `ca153-startup` | 5 lancements du portable jusqu'à `PANDORA_FIRST_FRAME` (données des lunes comprises : le portable les embarque), 30 s de repos entre deux | 2,3 min | médiane ≤ 5 s ; `testMassSet` = `Full` |
| **CA-154** | `ca154-memory` | scène de référence E1.2, 2 passes séparées, 1 échantillon par seconde (`typeperf`), ≥ 60 échantillons | 3,9 min | RAM (Private Bytes) ≤ 4 Go et VRAM (Dedicated Usage) ≤ 4 Go par passe ; VRAM illisible = FAIL |
| **CA-155**, **CA-127** | `ca127-shadows` | bancs `shadows_pass_cost` (2a), `e12_2b_cost`, `e12_2c_cost` : surcoût médian de `planets` + `atmosphere`, ombres actives moins coupées, 1080p, GPU saturé, 3 passes de 4 s par scène, GPU exclusif, un test à la fois (`--test-threads 1`) | 8 min | CA-127 : pire scène ≤ **2,6 ms** (D117) ; CA-155 : toutes les scènes **consignées** (suivi ligne 52 : coût des ombres au repos) ; échec d'un banc (assertion de son propre sous-budget) = FAIL |
| **CA-156** | `ca156-testmass` | banc du produit : coût des masses-tests (10^4) E1.2 contre E1.1, 1 et 6 fils, J2 terrestre actif | 3 min | rapport E1.2 / E1.1 jugé sur les rapports appariés ronde par ronde : **PASS si `ratio_max` ≤ 1,2 ; FAIL si `ratio_min` > 1,2 ; ALERT (« À TRANCHER ») si l'intervalle chevauche 1,2** (D111) ; min, médiane et max rapportés ; `j2_earth=true` ; 10^4 masses-tests ; coût ≤ 0 (bruit) ou bornes absentes = FAIL ; **aucune ligne `CA156` lue : FAIL** (banc `ca156_test_mass_cost_e11_against_product`, point I-2 livré) |
| **CA-157** | `ca157-rate` | banc `e12_1d_throughput` à 1 et 6 fils (débit maximal du monde du produit, lunes et 10^4 masses-tests) = mesure d'attente ; bancs `ca157_rate_at_5_years_per_s_*` à 5 ans/s par l'hôte (point I-3 livré) | 7 min | consigné (m5) ; 12 lunes et 10^4 masses-tests contrôlés ; **aucune ligne `CA157` lue : FAIL** |
| **CA-158** | `ca158-load` | `pandora.exe --load-scene` (300 massifs, 10^4 masses-tests, rendu et physique simultanés), 3 passes de 1 an/s ; pour comparaison banc 300 massifs et `lab drawcalls` | 13,7 min | consigné ; fps médian ≥ 60 et débit ≥ 1 an/s sont des objectifs (écart = ALERT présenté à l'owner, non bloquant) ; 300 massifs et 10^4 masses-tests chargés puis publiés (FAIL sinon) |
| **CA-159** | `ca159-latency` | test `ca45_immediate_event_latency_at_one_year_per_second` de `p6f_ca45_latency` : monde du produit à 26 corps, `SubmitNow` à 1 an/s, 20 essais par classe sur un hôte neuf par classe (`MasseTest`, `Massif`, `Lune` = `modify-body` du GM d'Io, qui coupe le sous-système), présentation à 60 Hz | 7 min (jusqu'à 12) | médiane ≤ 0,5 s par classe, essai sans image = infini ; **une classe (`MasseTest`, `Massif` ou `Lune`) absente du CSV : FAIL ; seuls les essais joués comptent, un essai `non-joue-plage-epuisee` ou `invalide-presentation-bloquee` : FAIL** (point I-4 livré) |
| CA-96 (remesure) | `ca96-publish` | `ca96_view_publish_median_with_26_bodies`, release, machine au repos | 1,5 min | médiane ≤ 0,45 ms ; vue de ≥ 26 objets et 10^4 masses-tests |
| suivi ligne 20 | `suivis-render` | `e12_3x_cost` : passe `atmosphere`, limbe à 400 km et disque, RX 6700 | 2,5 min | **consigné** ; sous-budget à inscrire au § 2.5 de `budget-performance.md` par l'orchestrateur (valeur du suivi : 2,42 à 2,63 ms) |
| suivi ligne 10 | `suivis-render` | `indicative_cpu_cost_of_labels_and_grouping_per_frame` (release) ; le coût dans le produit est dans CA-151 (`cpu_active_ms`) | idem | **consigné** ; le banc « corps plein écran, 0,09 ms » du suivi n'a pas de nom : question § 9 |
| CA-03 (volet 4c) | toutes | marqueurs `PANDORA_FIRST_FRAME` / `PANDORA_DONE`, code 0, `stderr` vide | chaque passe | tous |

Verdicts (mêmes règles que Q3, `measurements/q3/PROTOCOLE.md` § 7) : PASS ; FAIL (dont une mesure non prouvée : ligne absente, capture absente, étape plantée) ;
À TRANCHER (un ALERT : écart non éliminatoire ou preuve de contenu absente) ; CONSIGNÉ (CA-155, CA-157, CA-158, suivis : valeur sans seuil, mais un ALERT l'emporte) ;
NON MESURÉ (étape sautée ou interrompue). Un CA n'est jamais PASS faute de contrôle.

## 4. Mesures « simultanées » (CA-150, CA-158)

`ca150-scene` mesure fps, p99, bornage, débit et frames longues **dans le même processus et sur les mêmes images** (`frames.csv`) ; le débit est la pente de
`sim_t_tdb_s` contre `t_wall_s` après la dernière discontinuité de date ; la plage de simulation (1976-2076, D42) est contrôlée. `ca150-tracy` rejoue la scène sur le
build `profiling` pour attribuer les frames > 25 ms (aucune zone Tracy sur le fil de la physique : attribution à la main si ALERT). Scène de charge : `ca158-load`,
même principe sur `--load-scene`.

**Validité des passes pilotées (contrôle bloquant, § 11).** Chaque passe jouée par la souris (`ca150-scene`, `ca150-tracy`, `ca154-memory`, scène de charge de `ca158-load`) doit avoir le cran
« 1 an/s » actif : l'horloge affichée dépasse 10 s/s (lecture de `sim_t_tdb_s` dans `frames.csv`, `product.cran_checks`). Sinon le contrôle « cran 1 an/s actif sur chaque passe » est FAIL pour **chaque**
CA que la passe sert (CA-150, CA-151 volet produit, CA-154, CA-158) et leur verdict est **INVALIDE** : fps, CPU actif, mémoire mesurés sur une physique presque à l'arrêt ne prouvent rien. Deux cas à ne pas confondre :
**cran non actif** (l'horloge cible court à 1 s/s : geste raté, passe INVALIDE, à rejouer après correction) et **monde en retard** (cran actif, débit < 1 an/s : FAIL réel d'ENF-05 par le contrôle de débit ; la scène de charge est
à 0,18 an/s). La fenêtre mesurée de ces passes commence 10 s après le changement de vitesse observé (`Config.cran_warmup_s`), en plus des 10 s de chauffe depuis la première image et de la dernière discontinuité de date.
**Arrêt anticipé** : si la première passe d'une étape pilotée a le cran non actif, les passes suivantes ne sont pas jouées, la campagne s'arrête (message `ARRÊT`, code 1, `NON-OFFICIELLE.txt` écrit : déplacer le dossier avant de rejouer, § 6)
et les étapes suivantes restent NON MESURÉ.

## 5. Captures plein écran (CA-152)

`ca152-shots` lance le portable une fois par planète : recherche de la planète par la boîte de recherche (le produit vole vers elle et la cadre), 9 s de vol, capture
PNG plein écran (`drive.ps1`, `shot:`), maintien de 25 s ; fenêtre mesurée = frames après 13 s (~20 s). Saturne : ombre des anneaux sur le globe et du globe sur les
anneaux, toujours visibles. Jupiter : saut de date vers 2036-01-02 16:44 UTC, milieu de la fenêtre `jup-2036-01-02` du banc D103
(`measurements/q4-e1.2/windows.csv`, transit d'ombre de lune galiléenne sur le disque, détecté sur Horizons) ; **la capture dit si l'ombre est visible**. Contrôles : capture écrite, caméra à moins de **10 rayons** de la planète sur toute la fenêtre (Saturne 60 268 km, Jupiter 71 492 km, rayons équatoriaux IAU 2015 : un seuil en rayons suit la planète, l'ancien 10^10 m valait 140 à 166 rayons et laissait passer un cadrage raté ; un diamètre apparent minimal exigerait le champ de vision, absent de `run.json`), fenêtre ≥ 8 s, ombres actives et au moins un participant (`shadows.enabled`, `shadows.participants` > 0).

**Aucune reprise pour changer la date de capture.** `SHOT_START_UTC` (`tools/q4c/shots.py`) fait partie du harnais commité : le modifier salit l'arbre, déplace `HEAD`, et `ca152-shots` ne peut pas être rejoué seul dans `official/` (la campagne commence par un arbre propre, les étapes déjà présentes ne sont jamais écrasées, § 6). **Tout changement de date de capture impose donc une nouvelle campagne officielle complète** (après un commit de la date, sur le nouveau `HEAD`). Il n'existe pas de variable d'environnement de surcharge de l'instant : en ajouter une aurait fait sortir une mesure du commit mesuré sans qu'il y ait de trace ; une nouvelle campagne complète est la solution la plus simple et la seule qui garde la valeur officielle. Pour ne pas jouer une campagne pour rien, **valider la date avant** par une répétition non officielle : `python tools/q4c/run_q4c.py --rehearsal --only probe ca152-shots` (écrit sous `measurements/4c/rehearsal/<horodatage>/`, jamais sous `official/`), puis relire la capture ; une autre fenêtre du même fichier (`measurements/q4-e1.2/windows.csv`) se choisit à ce moment-là.

## 6. Sorties et reprise

Identiques à Q3. Une correction commitée change `HEAD` : **toute reprise après un commit du produit ou du harnais impose une campagne complète** (c'est aussi le cas d'un changement de date de capture, § 5). Les points d'instrumentation du § 7
sont livrés (`9711115`, `c782801`) : la campagne officielle se joue sur un `HEAD` qui les contient (un binaire antérieur laisserait CA-150 et CA-152 « À TRANCHER » faute de
preuve des ombres, et CA-156, CA-157, CA-159 en FAIL faute de ligne de mesure).

Une campagne **non recevable** (geste raté, veille, arrêt anticipé) n'est jamais effacée : son dossier est déplacé vers `measurements/4c/official-n<k>-<commit>/` avec un `LECTURE.md` qui dit pourquoi
(campagne n° 1 : `official-n1-0ed72b7/`), puis la campagne est rejouée sur un `HEAD` propre.

## 7. Points d'instrumentation du produit : tous livrés

Livrés par `9711115` (I-1, I-5, render-dev) et `c782801` (I-2, I-3, I-4, physics-dev). Formats lus par `tools/q4c/parsers.py` (testés) ; une ligne de banc absente
est un FAIL (« non prouvé »), une preuve de contenu absente d'un `run.json` ou d'un `scene.json` (binaire ancien) un ALERT. Le harnais ne lance jamais `decomposition_of_event_cost_and_world_throughput`
(même binaire que CA-159 : le filtre vise le seul test de mesure).

| N° | CA | Livré | Où, ce que le harnais lit |
|---|---|---|---|
| **I-1** | CA-150, CA-152 | `9711115`, complété par le correctif de revue | `run.json` (produit et lab) : `"shadows": {"enabled": bool, "participants": int}` ; `participants` = maximum, sur la fenêtre, du nombre de participants au plan d'ombres construit (0 si le plan est inactif). Coupées ou `participants` = 0 = FAIL ; champ absent = ALERT. Contrôlé sur **chaque** passe. |
| **I-2** | CA-156 | `c782801` | `crates/world/tests/e12_4c_bench.rs`, `ca156_test_mass_cost_e11_against_product` : `CA156 threads=<1\|6> e11_s_per_year=.. e12_s_per_year=.. j2_earth=<bool> test_masses=10000 rounds=<k> ratio_min=<f> ratio_max=<f> invalid_rounds=<k>` (+ `CA156-DETAIL`, ignorée). Coût = t(avec) - t(sans) masses-tests, médiane de rondes alternées ; `ratio_min` / `ratio_max` = bornes des rapports appariés ronde par ronde ; `invalid_rounds` = rondes au coût ≤ 0, exclues (0 : PASS ; ≤ `rounds`/3 : ALERT ; au-delà ou champ absent : FAIL). |
| **I-3** | CA-157 | `c782801` | même fichier, `ca157_rate_at_5_years_per_s_one_thread` et `..._six_threads` : `CA157 threads=<n> warp_years_per_s=5 achieved_years_per_s=.. moons=12 test_masses=10000` (hôte réel, sans rendu, départ 1976). |
| **I-4** | CA-159 | `c782801` | `p6f_ca45_latency.rs` : monde du produit à 26 corps, classe `Lune` (`modify-body` du GM d'Io), 20 essais par classe, `ca45-latency.csv` aux mêmes colonnes. |
| **I-5** | CA-152 | `9711115` | `pandora-lab --scenario path --scene e12` : 26 corps dont 12 lunes, aplatissements, ombres ; écrit `scene.json` (`scene`, `bodies`, `moons`, `flattened`, `shadowParticipants`). `lab-path` rejoue `path` r1 (référence B de CA-151) puis `path --scene e12` (`raw/lab-path-e12`). |

## 8. Risques connus avant la mesure

1. **CA-151 produit : FAIL probable.** CPU actif du fil de rendu relevé à 4,5 à 4,7 ms (R3) pour un seuil de 2,0 ms ; l'interface, les libellés (suivi ligne 10) et les marqueurs
   de lunes s'ajoutent. À présenter.
2. **CA-150 : bornage d'horloge** et frames lentes avec 26 corps à 1 an/s : la physique des 26 corps coûte ~60 fois celle de 14 (suivi « lot 1a », ADR-0029) ; le débit tenu
   dépend du fil physique (6 fils). Un FAIL de ENF-05 est un résultat valide.
3. **CA-152** : la passe planètes du produit plein écran n'a pas de seuil (consignée).
4. Les bancs de coût GPU ne sont comparables qu'**entre eux dans la même exécution** (la ligne de base absolue d'une même scène a varié d'un facteur 2 entre sessions, 2a) :
   le verdict CA-127 n'utilise que les surcoûts appariés.
5. Durées des bancs `cargo` : estimations (§ 2), à recaler.
6. La compilation des bancs (`build`, étape « bancs ») est longue en release (~10 min à chaud) ; c'est la première raison d'un dépassement de la durée estimée.

## 9. Ce qu'il faudra montrer à l'owner

- **CA-152** : deux captures plein écran (`raw/ca152-shots/saturne/capture.png`, `raw/ca152-shots/jupiter/capture.png`) avec le tableau « passe planètes, GPU total, fps, p99 »
  par planète ; question : l'ombre des anneaux (Saturne) et l'ombre d'une lune (Jupiter) y sont-elles visibles ? les valeurs du produit sont consignées sans seuil (la spec ne
  fixe que celui de `path`) ; `path --scene e12` donne le verdict des décades (seuil 0,05 ms).
- **CA-158** : écart de la scène de charge (fps, débit) aux objectifs d'ENF-26 (60 i/s, 1 an/s) ; non bloquant.
- **CA-155** et **suivi ligne 20** : valeurs mesurées au repos du sous-budget « ombres » (2,6 ms, D117) et de la passe `atmosphere` au limbe, avec proposition de sous-budget pour le § 2.5.
- **CA-157** : débit à 5 ans/s avec lunes, pour information.
- Question : le suivi ligne 10 cite « 0,09 ms pour un corps plein écran (build de test) » sans nommer le banc : lequel faut-il rejouer ?

## 10. Contrôle à sec (2026-12-19, owner en train de jouer : aucune mesure du produit, aucune souris, aucun GPU, aucune compilation)

- `python tools/q4c/run_q4c.py --list` : 16 étapes, total ≈ 99 min (mise à jour du 2026-12-19 après livraison de I-1 à I-5 et correctifs de revue : `ca159-latency` à 7 min avec un hôte par classe ; première version : 88 min).
- Refus réels vérifiés sur ce poste : `python tools/q4c/run_q4c.py --only ca96-publish` → code 2 (arbre modifié, processus `amdrsserv`, `gamebar`, `gamebarftserver`, `radeonsoftware`,
  CPU 26,9 %), aucun dossier de sortie créé.
- Tests Python : `python -m unittest discover -s tools -t tools` : 667 tests, OK (2 ignorés, antérieurs) dont 107 de `tools/q4c/tests/` : lecture des sorties archivées réelles (2a, 2b, 2c), contrôles PASS / FAIL / ALERT de
  chaque CA, refus d'une machine non au repos (seuil 10 %, `main` refuse sans rien lancer), campagne simulée de bout en bout (étapes factices, `summary.md` de 4c), contrôle statique
  que chaque banc lancé par son nom existe dans les sources et lit les variables posées.
- **Non jouées, faute de pouvoir le faire sans gêner l'owner** : `ca152-shots` et les passes du produit (elles prennent la souris et le premier plan), les bancs `cargo` (compilation
  release de ~10 min de `pandora-render`, `pandora-world` et `pandora-app` : aucun binaire de test n'existe dans `target\release`, et les bancs GPU exigent un GPU libre), `portable`.
  Première exécution réelle : la campagne officielle ou une répétition `python tools/q4c/run_q4c.py --rehearsal` sur une machine libre.

## 11. Campagne n° 1 (2026-12-21, `0ed72b7`) : geste du cran 1 an/s raté, correctif et vérification

**Constat.** Dans `ca150-scene`, `ca150-tracy` et `ca154-memory` (6 passes sur 6), `sim_t_tdb_s` avance de 1 s par seconde (0,99999 à 1,00002 s/s) et `warmup.png` montre « 1 s/s » sélectionné : le clic sur le cran n'a pas pris.
La scène de charge (3 passes, sans saut de date) a bien pris le cran (changement de vitesse à 2,1 s ; 0,17 à 0,18 an/s, monde en retard).

**Cause (établie sur les sorties brutes).** Le saut de date reconstruit le monde (masses-tests et lunes du lot 4c) et dure **2,60 à 2,65 s** entre l'appui sur « Go » (première image `sim_stale` : 4,60 s après la première image,
7 passes) et la première image à la nouvelle date (7,19 à 7,30 s). Le geste attendait 1,0 s après « Go » : l'appui sur le cran tombait ~1,1 à 1,2 s **avant** la fin du saut (0,06 + 0,40 + 1,0 + 0,15 = 1,61 s après l'appui sur « Go »
contre 2,65 s). Le produit ne perd pas l'ordre de vitesse une fois émis : `dispatch` le met dans le canal de l'hôte, qui traite les ordres dans l'ordre d'envoi (`crates/world/src/host.rs:751-767`), et `SimClock::jumped_to`
conserve le facteur (`crates/world/src/time.rs:409`). La cause précise de la perte (clic sur un élément déplacé par la barre du temps pendant la reconstruction : barre de progression du saut, `crates/ui/src/panels/time.rs:256-293`,
barre ancrée en bas au centre `crates/ui/src/ui.rs:506`) reste une **hypothèse non vérifiée** : le geste vise (690, 1034), où le bouton « 1 yr/s » se trouve bien hors saut. Vérification : voir ci-dessous.

**Correctif.** `gestures.SCENE_JUMP_WAIT_MS` = 4 000 ms (4,61 s entre « Go » et le cran : 1,96 s, soit 74 %, de marge sur le pire saut mesuré). Pas de condition observable depuis le pilote (`frames.csv` n'est écrit qu'à la sortie du
produit, aucun canal vers le harnais pendant la passe) : délai justifié par la mesure, contrôle a posteriori par `product.cran_checks` et arrêt anticipé (§ 4). La recherche de Jupiter garde `JUMP_WAIT_MS` = 1 s : sa capture de la campagne n° 1
montre Jupiter sélectionné et cadré à 2036-01-02 16:44:08 (le saut y dure 3,64 s ; la saisie dans la boîte de recherche, en haut à gauche, n'est pas déplacée par la barre du temps).

**Verdicts de la campagne n° 1 invalides** (liste complète dans `official-n1-0ed72b7/LECTURE.md`, complétée par le relevé ci-dessus) : CA-150 (fps, p99, CPU, frames longues, bornages, débit : tout est mesuré à 1 s/s) ; CA-151 volet produit
(`[produit] temps CPU actif`, `PASS` sans valeur ; le volet `path` contre B vient de `lab` et reste valable) ; CA-154 (RAM, VRAM) ; décades du produit consignées de `ca150-scene` (INFO, CA-152). **Valables** : CA-153, CA-155, CA-156 (FAIL réel),
CA-157, CA-158 (3 passes à cran actif), CA-159 (FAIL réel), CA-127, CA-96, suivis 10 et 20, CA-03, les captures de `ca152-shots`, et les contrôles d'ombres de `run.json`.

**Vérification du geste (PC au repos, après correction), sans rejouer la campagne :**

```powershell
cd D:\Projects\Pandora
$env:PANDORA_MACHINE = "AMD Ryzen 5 5500, AMD Radeon RX 6700, 16 Go RAM, 1920x1080 (budget-performance.md s.1)"
python tools/q4c/run_q4c.py --rehearsal --only probe ca150-scene
```

Répétition non officielle (1 passe, ~1 min, sous `measurements/4c/rehearsal/<horodatage>/`) : lire `steps/ca150-scene/measure.md`, ligne « cran 1 an/s actif sur chaque passe » (PASS, « cran pris à ~9 s, horloge ~3e7 s/s »)
et `raw/ca150-scene/pass-1/warmup.png` (« 1 yr/s » surligné). **Cette vérification exige les binaires et le dossier portable à jour** (`--only probe ca150-scene` ne compile rien : dossier `D:\Projects\Pandora-portable\Pandora-0.0.0-4c`).
En cas d'échec, relever sur le `warmup.png` ce que le clic a touché, puis compter les images `sim_stale` de `frames.csv` pour mesurer la durée du saut.
