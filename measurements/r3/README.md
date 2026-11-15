# Lot R3e : preuves du ciel réel (plan R3 § 4 R3e et § 6)

Date : 2026-11-15. Machine de référence (Ryzen 5 5500, RX 6700, Windows 11, écran 165 Hz). Profil `release`, commit de base
`4e1d8cb` + arbre de travail modifié (`-dirty` : fichiers de U3 en cours de revue, sans effet sur le rendu du ciel). Catalogue :
`data/stars/stars.bin`, 482 408 étoiles (D79 : catalogue complet). Un seul cargo ou produit à la fois pendant les mesures.
Fenêtre du produit : 1 536 × 864 pixels utiles (fenêtre par défaut), présentation `fifo` sauf mention. Les gestes sont simulés par
`run_r3.ps1` (copie de `measurements/u2/run_u2.ps1`, second glisser corrigé par `[int]`, `--root`, modes `plane` et `--present-mode`).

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
| Capture 6 (`captures/6_solar_system_1e5au.png`) : ciel de points isolés du catalogue, aucune texture de galaxie | à valider par l'owner |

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
est vraie dans les conditions d'usage, le critère de 0,6 ms n'y est pas tenu. Décision à prendre (owner) : (A) fixer D79 sur la mesure du harnais à horloge pleine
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
- Dans le produit, la fenêtre est de 1 536 × 864 et non 1080p : le coût de la passe est donc plutôt sous-estimé que sur-estimé ; la mesure du harnais est en 1080p.
- Non faits : aucune optimisation de la passe (hors périmètre R3e) ; capture 7 non verrouillée par un test d'image.
