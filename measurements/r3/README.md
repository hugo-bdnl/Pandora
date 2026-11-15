# Lot R3e : preuves du ciel réel (plan R3 § 4 R3e et § 6)

Date : 2026-11-15. Machine de référence (Ryzen 5 5500, RX 6700, Windows 11, écran 165 Hz). Profil `release`, commit de base
`4e1d8cb` + arbre de travail modifié (`-dirty` : fichiers de U3 en cours de revue, sans effet sur le rendu du ciel). Catalogue :
`data/stars/stars.bin`, 482 408 étoiles (D79 : catalogue complet). Un seul cargo ou produit à la fois pendant les mesures.
Fenêtre du produit : 1 536 × 864 pixels utiles (fenêtre par défaut), présentation `fifo` sauf mention. Les gestes sont simulés par
`run_r3.ps1` (copie de `measurements/u2/run_u2.ps1`, second glisser corrigé par `[int]`, `--root`, modes `plane` et `--present-mode`).

## Reprise en 1920 × 1080 (relecture R3 : ENF-01 et ENF-04 n'étaient mesurés qu'en 1536 × 864)

Date : 2026-11-15, machine au repos (aucun cargo, rustc ni autre agent pendant les mesures ; la compilation de la tâche était terminée), Ryzen 5 5500,
RX 6700, Windows 11, écran 1920 × 1080 à 165 Hz, `PANDORA_MACHINE` = « AMD Ryzen 5 5500, AMD Radeon RX 6700, 16 Go RAM, 1920x1080 » (budget-performance § 1). Profil `release`,
commit de base `41dc771` (`-dirty` : seul `crates/app/src/shell.rs` est modifié, voir plus bas ; aucun code de rendu). Catalogue complet (482 408 étoiles),
`testMassSet` = `Full`, présentation `fifo`. **Résolution vérifiée dans `run.json` : `"resolution": [1920, 1080]`** (4 runs, `1080p/*/run.json`).

Mise en oeuvre : variable d'environnement `PANDORA_MEASURE_SIZE` (ajout minimal de 2 lignes dans `shell.rs::init`) : si elle est posée, le produit interactif ouvre sa fenêtre
à `MEASURE_CLIENT_SIZE` (1920 × 1080, non redimensionnable), comme les runs pilotés. Sans elle, rien ne change (fenêtre à 80 % du moniteur). `drive1080.ps1` place ensuite la fenêtre en
topmost avec la zone client en (0, 0), ce qui masque la barre des tâches ; les coordonnées sont relatives à la zone client. `run_1080p.sh <mode>` enchaîne lancement, gestes, arrêt ;
`peak.ps1` mesure le pic d'engagement privé. Gestes identiques à `run_r3.ps1` (mêmes durées, mêmes glissers), coordonnées adaptées à la disposition 1080p.

### ENF-01 en 1080p (`1080p/*/frames.csv`, `1080p/stats-summary.txt`)

| Run (`fifo`, 165 Hz) | Images | Médiane | p99 | Critère | Verdict fps, p99 | `gpu_stars_ms` méd. / p99 |
|---|---|---|---|---|---|---|
| `manoeuvre` (1 an/s, 400 km, 10^5 au, retour, rotation x2, « Saturne ») | 11 914 | 6,02 ms (166,0 i/s) | 11,06 ms | >= 60 i/s, p99 <= 25 ms | **tenu** | 0,989 / 1,101 ms |
| `static` (vue de départ ; 45 s utiles : 165,5 i/s, p99 8,84 ms) | 9 035 | 6,04 ms (165,4 i/s) | 8,80 ms | idem | **tenu** | 1,000 / 1,174 ms |
| `plane` (visée à ~6° du centre galactique) | 9 395 | 6,04 ms (165,5 i/s) | 8,67 ms | idem | **tenu** | 1,075 / 1,149 ms |
| `u3` (statique, panneau Événements ouvert, onglet Journal, 1 entrée ; 45 s utiles) | 7 413 | 6,01 ms (166,4 i/s) | 9,20 ms (max 10,9 ms) | idem (ENF-01 d'U3) | **tenu** | 1,0 ms |

Manoeuvre : altitude min 4,000 × 10^5 m, max 1,495 × 10^16 m (10^5 au) ; horloge bridée sur 2 528 images (21 %, CA-80 connu). Les statistiques « course entière » incluent la mise en place ;
le maximum de 30 à 39 ms (images de démarrage) n'est pas un critère (le p99 l'est). Sur les 45 s utiles du statique le maximum est de 10,9 ms.

Temps GPU par image, `static` : total 3,90 ms (p99 4,40) contre 3,60 ms à 1536 × 864 (+8 %), tonemap 1,78 ms contre 1,31 ms, atmosphère 0,81 ms contre 0,57 ms : le coût en pixels existe,
mais la frame (6,0 ms, bornée par la synchronisation verticale à 165 Hz) a une marge de 2,7x sur les 16,7 ms de 60 i/s et de 4x sur le p99 de 25 ms.
`gpu_stars_ms` ne dépend pas de la résolution (1,00 ms ici, 0,99 ms à 864p) : **1,0 ms dans le produit, comme en R3e. Par décision owner D81 (2026-11-15, option A), le 0,6 ms se vérifie au harnais à fréquence GPU pleine (tenu, ci-dessous) ; dans le produit, seul ENF-01 s'applique (tenu).**

### D81 : assertion au harnais (`r3_real_sky_pass_cost`, 1080p, GPU saturé, `--release`)

Assertion ajoutée dans `crates/render/tests/r3_real_sky_cost.rs` (médiane <= 0,6 ms quand la pause est nulle et que le profil est release ; le test reste `#[ignore]`) :

| Ciel | `gpu_stars_ms` médiane / p99 | Verdict |
|---|---|---|
| Pôle galactique nord | 0,4125 / 0,5881 ms | **tenu** |
| Centre galactique (plan) | 0,4219 / 0,5859 ms | **tenu** |
| Anticentre (plan) | 0,4097 / 0,5209 ms | **tenu** |

### ENF-04 en 1080p (`1080p/memory/run1`, `run2`, `peak-private-commit.txt`)

| Mesure | 1536 × 864 (historique, « après ») | 1920 × 1080 | Critère | Verdict |
|---|---|---|---|---|
| Pic RAM (Private Bytes, harnais, 60 s) passage 1 / 2 | 1 808 / 1 597 Mo | 1 553 / 1 597 Mo | <= 4 Go | **tenu** |
| Pic d'engagement privé (système, 3 lancements de 12 s) | 1 858 à 1 859 Mo | 1 858 Mo (3 sur 3) | <= 4 Go | **tenu** |
| Pic d'ensemble de travail | 864 Mo | 864 Mo | - | inchangé |
| Ensemble de travail à 12 s | 385 à 399 Mo | 393 à 394 Mo | - | inchangé |
| Pic VRAM (Dedicated Usage, harnais) passage 1 / 2 | 1 182 / 1 182 Mo | 1 250 / 1 250 Mo | <= 4 Go | **tenu** (+68 Mo) |

La VRAM croît de 68 Mo (+5,8 %) avec les 1,56x pixels en plus (cibles HDR `Rgba32Float`) : 1,25 Go pour 4 Go de marge. Les FAIL « marqueurs » et « code de sortie » du harnais sont ceux de R3e (produit interactif tué au délai).

### Verdict

- **ENF-01 : tenu en 1080p** (4 scènes dont le panneau Événements ouvert : 165 à 166 i/s, p99 8,7 à 11,1 ms contre 25 ms). `gpu_stars_ms` vaut 1,0 ms dans le produit (GPU à fréquence réduite) et 0,41 à 0,42 ms au harnais à fréquence pleine :
  **tenu selon D81** (vérification au harnais).
- **ENF-04 : tenu en 1080p** (RAM 1,6 Go, engagement 1,86 Go, VRAM 1,25 Go, pour 4 Go).

Fichiers : `1080p/{static,plane,manoeuvre,u3}/{frames.csv,run.json,phase.log}`, `1080p/memory/`, `1080p/stats-summary.txt` (`frames_stats.py`), captures du produit `1080p/{static,plane,m1-near,m2-far,m3-saturne,u3-form,u3-applied,u3-setup,u3-end}.png`,
`1080p/sky-1080p.png` (10^5 au, copie de `m2-far.png`), scripts `drive1080.ps1`, `run_1080p.sh`, `peak.ps1`.

---

## Mesures historiques en 1536 × 864 (R3e, première session)

**Valeurs ci-dessous : fenêtre par défaut de 1 536 × 864, conservées en historique. Les valeurs officielles d'ENF-01 et d'ENF-04 sont celles de la section 1920 × 1080 ci-dessus.**

## CA-63 : 20 étoiles les plus brillantes à 1 px près depuis la Terre

Test `ca63_twenty_brightest_within_one_pixel_from_earth` (GPU Vulkan réel, couches de validation, 482 408 étoiles téléversées) :
caméra au centre de la Terre (éphéméride de `data`, T0 = 2026-01-01), 1080p, champ 60°, tampon HDR f32, centroïde de luminance 9 × 9 autour de la
projection f64 de `direction_icrf_at(T0)`. Chaque étoile est visée deux fois : à 300 à 500 px du centre (les 20, au-delà du minimum de 5), puis au centre.
Détail : `stars.csv` (40 mesures).

| Mesure | Résultat | Critère | Verdict |
|---|---|---|---|
| Écart maximal sur 40 mesures | 0,0207 px (HIP 37279, hors centre) | <= 1 px | **tenu** |
| Étoiles placées hors du centre (300 à 500 px) | 20 | >= 5 | **tenu** |
| Erreurs de validation wgpu | 0 | 0 | **tenu** |

## CA-64 : aucun objet généré ni galaxie factice

| Preuve | Verdict |
|---|---|
| `ca64_product_world_has_no_generated_object` (`World::new_solar`, échantillon de masses-tests : aucune provenance `Generated`, ni catégorie `procgen` ou `galax*`) | **tenu** |
| `ca64_no_procgen_or_galaxy_in_render_and_app_sources` (recherche statique dans `crates/render/src`, `crates/render/shaders`, `crates/app/src` ; 3 exceptions nommées, toutes dans `frame_graph.rs` : un commentaire d'historique et le test `no_galaxy_slot`) | **tenu** |
| `no_galaxy_slot` (existant, gardé) | **tenu** |
| Capture 6 (`captures/6_solar_system_1e5au.png`) : ciel de points isolés du catalogue, aucune texture de galaxie | validée par l'owner (D80) |

## ENF-01 : fps et coût de la passe `stars`

Critères : fps médian >= 60, p99 du temps de frame <= 25 ms, `gpu_stars_ms` médian <= 0,6 ms (D79, et non 0,30 ms du plan).
Jeu de masses-tests complet (`testMassSet` = `Full`). Statistiques : `frames_stats.py`, résumé brut dans `stats-summary.txt`
(l'intervalle entre images est calculé sur `t_wall_s`).

| Run (produit, `fifo` 165 Hz) | Images | Médiane | p99 | Max | `gpu_stars_ms` médiane / p99 | Verdict fps, p99 | Verdict `gpu_stars_ms` |
|---|---|---|---|---|---|---|---|
| `manoeuvre` (60 s, 1 an/s, 400 km, 10^5 au, retour, rotation x2, recherche « Saturne ») | 10 714 | 6,00 ms (166,6 fps) | 11,75 ms | 23,8 ms | 0,997 / 1,480 ms | **tenu** | **non tenu** |
| `static` (45 s, vue de départ, latitude galactique +34°) | 8 773 | 6,03 ms (165,8 fps) | 9,15 ms | 22,1 ms | 0,987 / 1,002 ms | **tenu** | **non tenu** |
| `plane` (45 s, visée à ~6° du centre galactique, latitude galactique ~0°) | 9 090 | 6,04 ms (165,7 fps) | 9,09 ms | 20,4 ms | 1,037 / 1,052 ms | **tenu** | **non tenu** |
| `manoeuvre`, `--present-mode immediate` (diagnostic) | 11 071 | 5,41 ms (184,8 fps) | 11,14 ms | 19,3 ms | 1,001 / 1,482 ms | **tenu** | **non tenu** |
| `plane`, `--present-mode immediate` (diagnostic) | 9 968 | 5,20 ms (192,4 fps) | 9,11 ms | 19,2 ms | 1,037 / 1,505 ms | **tenu** | **non tenu** |

Manoeuvre : altitude min 4,000 × 10^5 m (butée D39), max 1,495 × 10^16 m (10^5 au) ; horloge bridée sur 1 526 images (14 %) à 1 an/s avec le jeu
complet (CA-80, connu). Temps GPU total médian 3,15 ms, p99 6,03 ms. Le second glisser de rotation est maintenant joué.
Le harnais (`analyze --criteria ca80`) confirme fps médian 166,6 et p99 11,75 ms ; ses FAIL « -dirty », `durationS` et bornages sont connus et sans rapport avec le ciel.

**Le critère `gpu_stars_ms` <= 0,6 ms n'est PAS tenu dans le produit** (0,99 à 1,04 ms), alors que ENF-01 (fps, p99) l'est avec une grande marge (frame de 6 ms
pour 16,7 ms). Mesure du coût pur de la passe, `r3_real_sky_pass_cost` (vrai catalogue, 1080p, images soumises en continu, sans présentation) :

| Ciel (1080p, GPU saturé) | `gpu_stars_ms` médiane / p99 | Avec pause de 4 ms entre images (GPU à moitié occupé) |
|---|---|---|
| Pôle galactique nord (peu dense) | 0,357 / 0,467 ms | 0,916 / 0,925 ms |
| Centre galactique (plan, pire cas) | 0,433 / 0,570 ms | 1,225 / 1,239 ms |
| Anticentre (plan) | 0,419 / 0,572 ms | 1,092 / 1,103 ms |

Lecture : à horloge GPU maximale la passe tient 0,6 ms (médiane et p99, **tenu**) ; dès que le GPU n'est pas saturé, comme dans le produit à 165 Hz
(GPU occupé à ~55 %), l'horloge descend et la même passe est mesurée 2,5 à 3 fois plus longue. Le produit mesure donc ~1,0 ms. La colonne de `frames.csv`
est vraie dans les conditions d'usage, le critère de 0,6 ms n'y est pas tenu. Décision prise depuis (owner, D81 : option A). Options présentées : (A) fixer D79 sur la mesure du harnais à horloge pleine
(0,36 à 0,43 ms) et sur le temps GPU total ; (B) garder 0,6 ms dans le produit et appliquer les leviers du plan § 2.4 (coupe à V <= 9, repli pré-autorisé Q2) ;
(C) porter le critère à 1,2 ms dans le produit. Recommandation : A, car le coût dépend de l'état d'alimentation du GPU et non de la passe, et le temps GPU total (3,2 ms) reste très en deçà du budget.

## ENF-04 : mémoire, avant et après les étoiles

« Avant » : commit `293c2fb` (passe `stars` présente, aucun `set_stars`), construit à partir d'un `git archive`. « Après » : arbre courant. Harnais `memory --exe` (60 s,
échantillon 1 s ; `typeperf` pour la VRAM), deux passages, plus le pic d'engagement privé du système (`PeakPagedMemorySize64`, 3 lancements de 12 s par exécutable).

| Mesure | Avant | Après | Critère | Verdict |
|---|---|---|---|---|
| Pic RAM (Private Bytes, harnais) passage 1 / 2 | 1 607 / 1 591 Mo | 1 808 / 1 597 Mo | <= 4 Go | **tenu** |
| Pic d'engagement privé (système, 3 lancements) | 1 858 à 1 859 Mo | 1 858 à 1 859 Mo | <= 4 Go | **tenu** |
| Pic d'ensemble de travail (3 lancements) | 864 Mo | 864 Mo | - | inchangé |
| Ensemble de travail à 12 s | 374 Mo | 385 à 399 Mo | - | +11 à +25 Mo |
| Pic VRAM (Dedicated Usage, harnais) passage 1 / 2 | 1 180 / 1 180 Mo | 1 182 / 1 182 Mo | <= 4 Go | **tenu** |
| Tampon d'instances de la passe (calcul : 482 408 × 36 o) | 0 | 17,4 Mo | - | consigné |

Le 1 808 Mo du passage 1 « après » n'est pas reproduit (1 597 Mo au passage 2) : échantillon pris pendant le décodage du catalogue ; le pic système mesure 1 858 Mo des deux côtés,
atteint avant les étoiles (construction du monde avec le jeu complet). Le compteur `typeperf` de la VRAM a une granularité qui ne montre que +2 Mo pour 17,4 Mo calculés.
Les FAIL « marqueurs » et « code de sortie » du harnais sont identiques avant et après : le produit interactif n'a pas de fin automatique, le harnais le tue au délai.

## ENF-03 : durée de `sky::install`

| Mesure | Valeur | Critère |
|---|---|---|
| Journal `sky::install` (lecture, SHA-256, décodage, téléversement) | 156 à 162 ms (orchestrateur, journal de démarrage) | < 100 ms estimés au plan : **dépassé de ~60 ms** |
| Phase `sky` de `phase.log` (installation + préparation de la première image), 5 runs | 0,20 à 0,25 s | consigné |
| Démarrage jusqu'à `PANDORA_FIRST_FRAME` (harnais `startup`, médiane de 5) | avant 1,27 s, après 1,43 s (+0,16 s) | <= 5 s (CA-81) : **tenu** |

L'estimation du plan (< 100 ms) était marquée NON MESURÉE ; la mesure est de ~160 ms, sans conséquence sur CA-81 (ENF-03 : démarrage <= 5 s).

## Captures CA-60 4 à 6 avec le catalogue, et capture galactique (pour validation owner, règle D51)

Générées par `ca60_shots` (mêmes scènes et cadrages que `ca60_image_diff`, `t_tdb_s` = T0 ; les captures 1 à 3 restent sans étoiles), converties par `rgba2png.py`.
Dossier `captures/` (1920 × 1080, PNG RGBA8). `framing.txt` n'est pas conservé : les cadrages sont dans `support/scene.rs`.

| Fichier | Contenu |
|---|---|
| `captures/4_sun_1e13m.png` | Soleil à 1e13 m, ciel du catalogue |
| `captures/5_sky_from_earth.png` | Ciel depuis la Terre, Soleil à -6° : crépuscule clair, aucune étoile visible (exposition EV100 5,7 : la lumière du ciel noie les étoiles, conforme à la photométrie) |
| `captures/6_solar_system_1e5au.png` | Système solaire à 1e5 au, ciel du catalogue (preuve visuelle CA-64) |
| `captures/7_galactic_centre_from_earth.png` | Nouvelle : ciel de nuit vers Sgr A* depuis la surface, élévation 38°, Soleil à -40°, 2026-06-21 00:00 TDB, champ 60° |
| `captures/1_*.png` à `3_*.png` | Régénérées, identiques aux références (écart max 1 niveau) |

Capture 7 : le 1er janvier le centre galactique est à ~15° du Soleil (invisible de nuit) ; la date est donc le 2026-06-21 (indice 171 de `data/ephemeris/2026.json`, Soleil, Terre et Lune de cette date).
Le ciel montre des étoiles G <= 10 : le centre galactique n'est pas une nébuleuse lumineuse comme sur une photo longue pose (pas de fond diffus Voie lactée dans le catalogue, conforme à CA-64).

Captures du produit (fenêtre complète) : `shots/m1-near.png`, `m2-far.png` (10^5 au : les étoiles sont visibles, défaut U2 corrigé), `m3-saturne.png`, `plane.png`, `static.png` ;
références antérieures de l'orchestrateur : `sky-1e5au.png`, `launch-earth.png`. Dans `plane.png` la bande dense du plan galactique est nette.

Différence d'image des candidates contre le rendu courant (`PANDORA_CA60_REFS=measurements/r3/captures`) : 6 captures sur 6 à écart nul (MAE 0,0000, max 0) : le rendu est identique d'un processus à l'autre.
Différence contre les références actuelles de `measurements/r2/` : 1 à 3 passent (max 1 niveau) ; 4 : MAE 1,61, 6 : MAE 1,34 (étoiles ajoutées) ; 5 : MAE 0,018, max 10 niveaux sur ~2 pixels (effet de la cible f32).

### Remplacer les références après validation de l'owner

Aucune référence n'a été remplacée. Fichiers à remplacer : `measurements/r2/4_sun_1e13m.png`, `measurements/r2/5_sky_from_earth.png`, `measurements/r2/6_solar_system_1e5au.png`
(les références 1 à 3 restent). Commande, depuis la racine :

```
for n in 4_sun_1e13m 5_sky_from_earth 6_solar_system_1e5au; do cp measurements/r3/captures/$n.png measurements/r2/$n.png; done
cargo nextest run -p pandora-render --locked six_shots_match_owner_validated_references
```

La capture 7 n'a pas de référence automatisée (hors `NAMES` de `ca60_image_diff.rs`) : l'ajouter demande de décider si on la verrouille. Les PNG sont ignorés par `.gitignore`
sauf `measurements/r2/[1-6]_*.png` : le commit des trois PNG remplacés est donc automatique, `measurements/r3/` reste local.

## Tests (`cargo nextest run -p pandora-render -p pandora-app -p pandora-lab --locked`, `nextest.txt`)

367 tests : 366 passés, 1 échec connu : `ca60_image_diff::six_shots_match_owner_validated_references` (captures 4, 5 et 6, jusqu'au remplacement des références ; en R3c seules 5 et 6 échouaient,
la 4 s'y ajoute parce qu'elle contient maintenant les étoiles). `cargo clippy --workspace --all-targets --locked -- -D warnings` et `cargo fmt --check` propres.

## Écarts au plan

- Critère `gpu_stars_ms` : 0,6 ms (D79) au lieu de 0,30 ms ; non tenu dans le produit (voir ENF-01), tenu à horloge GPU pleine.
- ENF-03 : `sky::install` mesuré à ~160 ms, au-dessus de l'estimation du plan (100 ms).
- Fichiers hors liste de R3e : `crates/render/tests/r3_real_sky_cost.rs` (nouvelle mesure ignorée, § 6 point 1), `crates/render/tests/ca60_image_diff.rs` (rend les captures 4 à 6 avec les étoiles ;
  variable `PANDORA_CA60_REFS`), `Cargo.lock` (une ligne : dépendance de test `pandora-data`), `measurements/r3/run_r3.ps1`.
- CA-63 : l'origine des étoiles et la caméra sont exprimées autour de `UniversePos::ORIGIN` (comme les autres tests de rendu) et non de `solar_system_origin()` : `render` ne voit pas `pandora-model`
  et l'offset de 10^20 m perdrait la position de la Terre en f64 ; seul le vecteur Terre-étoile compte. La parallaxe (<= 0,004 px) est calculée par le GPU et négligée dans l'attendu, comme le plan le demande.
- Capture galactique : date du 2026-06-21 et non T0, sans quoi le centre galactique est dans le ciel de jour.
- ENF-01 « scène statique vers le plan galactique » : la visée est obtenue par un glisser de +138° autour du nord de l'écliptique (calcul de la latitude galactique de la vue de départ, +34°, puis balayage de l'azimut) ;
  la direction exacte (centre ou anticentre, tous deux à latitude galactique ~0) n'est pas vérifiée à l'image, le pire cas de densité est mesuré avec précision par `r3_real_sky_pass_cost`.
- Mesure « avant » construite à partir de `git archive 293c2fb` (sans les modifications non commitées de U3).
- Dans le produit, la fenêtre était de 1 536 × 864 et non 1080p : corrigé par la reprise en 1920 × 1080 (section en tête de ce fichier). La mesure du harnais était déjà en 1080p.
- Non faits : aucune optimisation de la passe (hors périmètre R3e) ; capture 7 non verrouillée par un test d'image.
