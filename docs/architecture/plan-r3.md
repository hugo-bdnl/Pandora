# Plan du lot R3 : ciel réel (Gaia DR3 + complément Hipparcos), Soleil ponctuel, aucune galaxie factice

**Livré (2026-11-15) :** code `4fd26e8`, barrière 1685/1685. Commits clés : `e0317b1` (R3a extraction), `ce0fa9e` (R3b),
`e8b399a` (distances et couleurs), `31c20b7` (R3c passe GPU, HDR f32), `4e1d8cb` (R3d `sky.rs`), `f5c6294` (R3e
preuves), `e037aa1` (relecture physique), `4fd26e8` (mesures 1080p, assertion D81). Écarts principaux : Hipparcos lu dans
`public.hipparcos` de l'archive ESA et non sur TAPVizieR (ADR-0025, amendement) ; catalogue complet de 482 408 étoiles et
sous-budget `stars` de 0,6 ms vérifié au harnais à fréquence GPU pleine (D79, D81) ; couleur par Pecaut & Mamajek, sans
`teff_gspphot` ; variable `PANDORA_MEASURE_SIZE` pour les mesures en 1080p ; vérification NVIDIA d'ADR-0026 non faite.
Détail au § 10 ; A-3, A-4, A-5, W-a, W-b insérés le 2026-11-15 (contrat révision 6, workspace révision 4,
`budget-performance.md` § 2.5). A-1 et A-2 sont dans `catalogue-etoiles.md` ; A-6 (spec) n'est pas inséré.

**Statut : à exécuter.** Cinq décisions sont à remonter à l'owner (§ 0). Q1 et Q5 bloquent l'extraction (R3a). Q4
bloque le changement de cible HDR dans R3c. Les autres sous-lots peuvent démarrer.

_solution-architect, 2026-11-14. Code étudié : `51ac485` (HEAD `585f051` ne change que des documents). Exécutant :
render-dev (deux agents au plus, tests écrits d'abord et vus en échec), puis une passe `reviewer`. astrophysicist
intervient sur les amendements A-1 à A-3 (`docs/physics/`). Deux ADR sont proposés :
[ADR-0025](../adr/0025-catalogue-etoiles-binaire-versionne.md) (stockage du catalogue) et
[ADR-0026](../adr/0026-cible-hdr-rgba32float.md) (dynamique HDR). Ce plan ne modifie ni le contrat, ni le workspace, ni
la spec, ni `SUIVIS`, ni `LICENSES.md`, ni `sources.json` : les textes à insérer sont au § 3.3. Lot parallèle : U3
(ui-dev, D74). Les fichiers partagés sont au § 2.6._


**Décisions (2026-11-15).** Owner : Q3 = calcul 3D sur GPU (D77), Q5 = binaire versionné (D78, ADR-0025 accepté). Orchestrateur : Q1 = Hipparcos 1997 (CC BY-NC 3.0 IGO, mêmes termes que Gaia, couvert par D31) ; Q2 = G ≤ 10 avec repli pré-autorisé à V ≤ 9 au-delà de 0,30 ms ; Q4 = `Rgba32Float` (ADR-0026 accepté, vérification NVIDIA avant Q3) ; O1 sélection d'étoile en R3s après U3 ; O2 reliquats R2 hors R3 sauf Soleil 5772 K ; O3 W-a accepté ; O4 extraction avant le 24 novembre 2026.

## État de départ (vérifié dans le code à `51ac485`)

| Élément | État |
|---|---|
| `crates/data/src/stars.rs` | Types du contrat. `StarCatalog::{get, iter, len, is_empty}` et `StarRecord::direction_icrf_at` valent `unimplemented!("lot R3")`. Aucun chargeur, aucun fichier `data/stars/` |
| `crates/render/src/stars/mod.rs` + `shaders/stars/stars.wgsl` | Passe prête et testée. Deux lots d'instances : le catalogue (directions monde fixes) et la source dynamique (le Soleil réduit sous 2 px). Une instance fait 16 o (direction + éclairement). Les étoiles sont blanches (`color_temperature_k` ignoré). Le quadrilatère fait au moins 8 × 8 px (`MIN_HALF_PX = 4`) |
| `StarDraw` (`render/src/frame.rs`) | `direction_icrf: [f32; 3]`, `v_mag`, `color_temperature_k`. Directions fixes : la parallaxe et le mouvement propre doivent être recalculés par l'appelant |
| `Renderer::set_stars` (`submit.rs`) | Existe ; **jamais appelé** par `app`. Le produit n'affiche aucune étoile (`measurements/u2/README.md` : « à 10⁵ au, aucune étoile n'est visible ») |
| Photométrie | `HDR_PRE_EXPOSURE = 1,5e-5` fixe et cible `Rgba16Float` : une étoile de V > 6 environ vaut 0 dans le tampon (calcul dans ADR-0026). Le commentaire de la constante renvoie le problème à R3 |
| CA-60 | Captures 4 à 6 validées sans étoiles (`measurements/r2/framing.txt` : « étoiles : R3 ») |
| CA-62 | Tests R2 verts. Sirius y est **injecté** à la main (V = −1,44, ϖ = 379,21 mas) |
| CA-64 | `frame_graph::tests::no_galaxy_slot` existe. `render` ne voit que `coords` (`lab/tests/workspace_graph.rs`). `app` ne dépend pas de `procgen` ; `world` en dépend |
| Sources | `data/sources.json` a déjà `gaia-dr3` (id 3) et `hipparcos-1997` (id 4), datées du 2026-10-20 (date des requêtes de comptage d'A1) |
| Physique | `docs/physics/catalogue-etoiles.md` (A1) fixe la sélection (G ≤ 10), la fusion Hipparcos, V depuis G et BP − RP, les distances et la propagation. Deux points restent ouverts : la couleur pour Gaia (§ 6) et la règle de propagation (voir A-1) |

## 0. Décisions à remonter à l'owner

Vérifié : D31 (Gaia DR3, CC BY-NC 3.0 IGO) et D38 (exposition physique, aucun gain propre aux étoiles) sont acquis. OD-4 A
(aucune bande diffuse avant E3) aussi. Ni `decisions-owner.md` (D01 à D74) ni `docs/adr/` (0001 à 0024) ne tranchent les
points suivants.

### Q1. Licence du complément pour les étoiles trop brillantes pour Gaia (règle projet : licence vérifiée avant ajout)

Aucune des 20 étoiles les plus brillantes n'a de contrepartie fiable dans Gaia DR3 (`catalogue-etoiles.md` § 4). Sans
complément, CA-63 échoue.

| Option | Ce que l'on obtient | Licence | Compromis |
|---|---|---|---|
| **A. Hipparcos 1997** (ESA SP-1200, `I/239/hip_main`) (recommandé) | Les 20 plus brillantes, et environ 1,7 × 10⁴ étoiles de Hp ≤ 10 absentes de Gaia ; V de Johnson fournie | **CC BY-NC 3.0 IGO**, « Credit: ESA » (page ESA vérifiée par astrophysicist le 2026-10-20) : **mêmes termes que Gaia (D31)** | Projet personnel à code privé (levé par D128, données NC redistribuées sous attribution) : compatible. À réexaminer comme D31 si une diffusion commerciale apparaît |
| B. Yale Bright Star Catalogue, 5ᵉ éd. | Environ 9 100 étoiles jusqu'à V ≈ 6,5 : ne couvre pas les 16 722 étoiles de Hp ≤ 10 sans contrepartie Gaia | **NON VÉRIFIÉE** | Trou entre V ≈ 6,5 et 10 ; une licence de plus à vérifier |
| C. Aucun complément | Ciel sans Sirius, Canopus, Véga… | — | CA-63 échoue |

**Recommandation : A.** Mêmes termes et même crédit que la licence déjà acceptée. Crédit affiché par l'écran de
crédits, qui lit `assets/LICENSES.md` tel quel (§ 3.3, texte proposé).

### Q2. Nombre d'étoiles (compromis réalisme / performance)

Visibilité estimée à l'exposition plancher (ciel noir, compensation 0 EV), avec la courbe de tonemapping assimilée à
une droite dans les basses valeurs (**NON VÉRIFIÉ** contre `tonemap::WHITE_POINT`) :
- une étoile de V = 8 sort à environ 15/255 ;
- une étoile de V = 10 sort à environ 2/255, juste au-dessus du seuil.

Au-delà de G = 10, on n'ajoute que des étoiles invisibles sans compensation manuelle.

| Option | Étoiles (A1) | Disque (ADR-0025) | VRAM (36 o par instance) | Ciel |
|---|---|---|---|---|
| **A. G ≤ 10** (recommandé) | environ 5,0 × 10⁵ | environ 28 Mo | environ 18 Mo | Toutes les étoiles visibles à l'exposition automatique ; marge pour + EV |
| B. G ≤ 9 | environ 1,9 × 10⁵ | environ 11 Mo | environ 7 Mo | Les étoiles de V ≈ 9 à 10 manquent (les plus nombreuses) |
| C. G ≤ 8 | environ 7 × 10⁴ | environ 4 Mo | environ 2,5 Mo | Ciel visiblement plus pauvre à l'exposition plancher |

**Recommandation : A**, avec un repli **pré-autorisé**. Le fichier est trié du plus brillant au plus faible (ADR-0025),
donc couper au chargement ne demande aucune régénération. Si la passe `stars` dépasse 0,30 ms médian sur la RX 6700
(budget 0,5 ms de la cible ÷ F = 1,65, `budget-performance.md` § 2.2) après les leviers 1 et 2 du § 2.4, la limite passe
à V ≤ 9. Le nombre retenu est consigné (CA-63).

### Q3. Parallaxe des étoiles proches (ligne de `docs/SUIVIS.md` « à décider à l'ouverture de R3 »)

Depuis 10⁵ au, la parallaxe de Proxima atteint environ 20° (`catalogue-etoiles.md` § 5). Sirius y gagne jusqu'à
0,44 mag ou en perd jusqu'à 0,37 (`constantes.md`, CA-62 b). ENF-21 et EF-43 placent les étoiles « dans le repère
multi-échelles, pas sur une sphère ». La caméra du produit va jusqu'à 10⁵ au (EF-09b). Ordre de grandeur : la parallaxe
de Proxima dépasse 1 px (112,5″) dès que la caméra s'éloigne de 146 au du Soleil.

| Option | Ce que voit l'utilisateur | Coût | Compromis |
|---|---|---|---|
| A. Sphère céleste (directions vues du barycentre, flux du catalogue) | Ciel figé partout. Faux au-delà d'environ 150 au : Proxima et α Cen à 20° de leur place depuis 10⁵ au, Sirius à ± 0,4 mag | Le moins cher (−0,3 j) | Contredit ENF-21 / EF-43 et `catalogue-etoiles.md` § 5. CA-62 b n'est vrai qu'avec Sirius injecté |
| B. Parallaxe sur CPU : `set_stars` refait quand la caméra a bougé de plus de 146 au | Juste | 5 × 10⁵ étoiles recalculées (≈ 3 à 5 ms avec rayon, **NON MESURÉ**) et 18 Mo téléversés à **chaque image** pendant un vol au-delà de 10³ au | Pics de temps de frame pendant la manœuvre ENF-01 (zoom à 10⁵ au) ; p99 menacé |
| **C. Parallaxe sur GPU** (recommandé) | Juste partout : direction et éclairement recalculés par étoile depuis la caméra (§ 2.3) | +20 o par instance, une dizaine d'opérations de plus par sommet ; aucun travail CPU par image | La passe porte la géométrie 3D ; le mouvement propre suit le même chemin (aucun recalcul après un saut de date) |

**Recommandation : C.** Elle est exacte à toutes les échelles du produit et rend le ciel de 10⁵ au fidèle. Elle ne
coûte rien au CPU. Elle supprime aussi l'appel à `set_stars` après un saut de date : la couture avec U3 se réduit donc à
un seul appel au chargement (§ 2.6).

### Q4. Plage dynamique HDR (ADR-0026, compromis réalisme / performance, exigence matérielle)

Aujourd'hui, une étoile de V > 6 environ vaut 0 dans le tampon HDR, quelle que soit l'exposition (calcul dans ADR-0026).
Sans correction, les 5 × 10⁵ étoiles ne donnent qu'environ 7 000 points visibles.

| Option | Effet | Coût | Compromis |
|---|---|---|---|
| **A. Cible `Rgba32Float`** (recommandé) | Le Soleil et les étoiles de V = 10 coexistent dans toutes les captures (le 4 inclus) | +16,6 Mo de VRAM. Bande passante doublée sur les passes HDR (estimée à moins de 0,3 ms sur la RX 6700, **NON MESURÉ**). Exige `FLOAT32_BLENDABLE` (vérifiée sur la RX 6700 ; GTX 1660 et RTX 3050 **NON VÉRIFIÉES**) | Nouvelle exigence matérielle ; à vérifier sur la cible avant Q3 |
| B. `Rgba16Float` et pré-exposition adaptative | Les étoiles faibles disparaissent quand le Soleil (ou une planète très claire) est dans le champ : capture 4 limitée à V < 5 à 7 environ | +0,3 j ; boucle de rétroaction (retard d'une frame, dépassement après un saut d'EV) | Moins vrai que l'appareil photo de D38 |
| C. Statu quo | Ciel limité à V < 6 environ | 0 | G ≤ 10 inutile |

**Recommandation : A.** C'est un changement de format, sans politique nouvelle, et la chaîne D38 reste inchangée. Si une
cible NVIDIA n'a pas la fonctionnalité : option B par un nouvel ADR.

### Q5. Stockage du catalogue (ADR-0025)

| Option | Effet | Compromis |
|---|---|---|
| **A. Binaire versionné, environ 28 Mo** (recommandé) | Clone propre, recette Q2 et produit hors ligne ont le ciel complet | Environ 28 Mo d'historique par régénération (rare : DR3 est figé) |
| B. Hors git avec échantillon (modèle ADR-0019) | Dépôt inchangé | Le clone propre échoue à CA-63 sans extraction réseau préalable |
| C. CSV versionné (`stars.csv` de la spec) | Lisible | Environ 45 à 60 Mo, analyse au démarrage |

**Recommandation : A.** CA-63 cite `stars.csv` comme preuve. Le CSV devient une sortie de test (directions mesurées,
`measurements/r3/stars.csv`), plus le fichier de données (amendement A-6).

### Points tranchés par l'orchestrateur (pas par l'owner)

| Point | Recommandation |
|---|---|
| O1. Sélection d'une étoile (volet EF-44 d'EF-43 : « chaque étoile sélectionnable affiche sa source ») | **Lot R3s après U3** (0,5 j). Il touche `crates/ui` (inspecteur, `StarView`), `navigation` (`pick` des `StarTarget`) et `product.rs`, tous dans U3 ou à côté. R3 livre la donnée (`StarRecord.source`, `StarCatalog::get`) |
| O2. Reliquats R2 de `docs/SUIVIS.md` | **Dans R3** : couleur du Soleil à 5772 K (même fonction que les étoiles) ; « pré-exposition adaptative » (retirée par ADR-0026 option A). **Hors R3** (lot « reliquats R2 » à planifier) : Soleil ponctuel non atténué derrière le limbe (transmittance de l'atmosphère par source ponctuelle), phase des anneaux > 6°, liseré, nuages et spéculaire, aplatissement de Saturne, CA-62 c strict en 8 bits, gel de r2-run1 |
| O3. `render` gagne une dépendance **de test** à `pandora-data` (CA-63 et captures avec le vrai catalogue) | Accepter (amendement W-a). Le principe « le rendu ne voit pas la physique » vaut pour les dépendances normales, que le test du graphe contrôle séparément |
| O4. Extraction **avant la fermeture de l'archive Gaia** (quelques jours ouvrés avant DR4, le 2026-12-02) | R3a en premier, au plus tard le 2026-11-24 ; réponses brutes en cache |

## 1. Périmètre

**Dans le lot**

| Élément | Exigence | Sous-lot |
|---|---|---|
| Outil d'extraction et de fusion Gaia DR3 + Hipparcos 1997, fichier `data/stars/stars.bin` + `stars.json` | EF-43, CA-63, ADR-0025 | R3a |
| Chargeur Rust, `StarRecord` complet (propagation, couleur, distance), contrôles CA-63 sur le fichier | EF-43, CA-63 | R3b |
| Passe `stars` : mouvement propre et parallaxe sur GPU, éclairement corrigé de la distance, couleur, cible `Rgba32Float`, coût borné | EF-43, ENF-21, CA-62, ENF-01, ADR-0026 | R3c |
| Branchement dans `app` : chargement au démarrage, un seul `set_stars` | EF-43 | R3d |
| Preuves : CA-63 sur GPU (20 étoiles, ≤ 1 px, au moins 5 hors du centre), CA-64, captures CA-60 4 à 6 avec étoiles, ENF-01 / ENF-04 | CA-60, CA-63, CA-64, ENF-01 | R3e |
| Soleil ponctuel : couleur 5772 K, bascule disque ↔ point inchangée | CA-62, spec ligne 150 | R3c |

**Hors lot** : sélection d'une étoile (O1, lot R3s) ; noms d'étoiles (`StarRecord::name` reste `None`, voir § 3.2) ;
bande de la Voie lactée (OD-4 A, E3) ; atténuation atmosphérique des sources ponctuelles et autres reliquats R2 (O2) ;
variabilité ; extinction interstellaire (`catalogue-etoiles.md` § 7) ; Gaia DR4.

## 2. Décisions d'architecture du lot

### 2.1 Catalogue (ADR-0025)

- **Sélection** : `catalogue-etoiles.md` § 3 à § 5 sans changement.
  - Gaia DR3 `gaia_source`, `phot_g_mean_mag <= 10`, environ 482 106 lignes (comptées le 2026-10-20) ;
  - fusion positionnelle Hipparcos (règles 1 à 7 du § 4) ;
  - V depuis G et BP − RP (§ 4 bis, [PHOT] Table 5.9) ;
  - distance `1/ϖ` si ϖ/σ ≥ 5, sinon médiane par tranche de magnitude, avec un drapeau ;
  - positions Hipparcos ramenées de J1991,25 à J2016,0.
  - Total attendu : environ 5,0 × 10⁵ étoiles.
- **Colonnes Gaia demandées** : `source_id, ra, dec, pmra, pmdec, parallax, parallax_over_error, phot_g_mean_mag, bp_rp, teff_gspphot`.
  - La requête est asynchrone. Limite anonyme : 3 × 10⁶ lignes et 90 min selon l'ancienne FAQ de l'archive (https://www.cosmos.esa.int/web/gaia-users/archive/faq-old) ; valeur actuelle **NON VÉRIFIÉE**. 4,8 × 10⁵ lignes y tiennent.
  - Hipparcos et la table de correspondance : TAPVizieR et archive Gaia, comme A1.
- **Outil** : `tools/data/stars.py` (requêtes, cache, fusion, calculs) et `tools/data/starformat.py` (écriture et lecture du binaire), sous-commandes `stars` et `stars-dump` de `cli.py`.
  - Réponses brutes dans `/.cache/stars/` (`/.cache/` est déjà ignoré, `.gitignore` ligne 60).
  - Même cache, mêmes octets.
  - `--offline` reconvertit depuis le cache.
- **Fichiers versionnés** :
  - `data/stars/stars.bin` (56 o par étoile, trié par V croissante, `StarId` = rang + 1) ;
  - `data/stars/stars.json` (requêtes, dates UTC, comptes de chaque étape, SHA-256, version de recette) ;
  - `crates/data/tests/fixtures/stars-reference.bin` + `.expected.json` (une dizaine d'étoiles, dont Sirius, Barnard, une étoile sans couleur, une sans parallaxe : parité Python / Rust).
- **Mémoire et chargement** :
  - environ 136 o par `StarRecord` (contrat, `size_of` à consigner), soit environ 68 Mo de RAM ;
  - lecture + SHA-256 + décodage estimés à moins de 100 ms (**NON MESURÉ**, consigné en R3e : ENF-03).
- **Licence et attribution** :
  - CC BY-NC 3.0 IGO pour les deux catalogues ;
  - textes de crédit de `catalogue-etoiles.md` § 2.5 (phrase DPAC pour Gaia, « Credit: ESA » pour Hipparcos) ;
  - entrées proposées au § 3.3.

### 2.2 Calculs

**Mouvement propre (plage 1976 à 2076, époque J2016,0).**
- Propagation **par mouvement d'espace à vitesse radiale nulle** :
  - `û(t) = normalise(û₀ + μ⃗ Δt)` ;
  - `μ⃗ = μα* ê_α + μδ ê_δ`, avec `ê_α = (−sin α, cos α, 0)` et `ê_δ = (−sin δ cos α, −sin δ sin α, cos δ)` ;
  - `Δt = (t − STAR_EPOCH_TDB_S) / 31 557 600 s` (an julien, IAU).
- Le § 5 de `catalogue-etoiles.md` dit « linéaire en α, δ » : les deux formules diffèrent au second ordre (moins de 0,2″ pour l'étoile de Barnard en 2076, soit 0,002 px), mais la formule vectorielle n'a pas de singularité aux pôles (`μα*/cos δ`) et s'évalue en f32 sur GPU sans trigonométrie. Amendement A-1 (astrophysicist).
- Accélération de perspective et aberration : négligées (§ 5, au plus 0,02 et 0,18 px).
- CPU : `StarRecord::direction_icrf_at(t)`, référence f64 dans `data`. Les sinus et cosinus passent par `libm` (D3 ; `data` gagne la dépendance `libm`, déjà dans le verrou : amendement W-b).
- GPU : même formule en f32 (§ 2.3).

**Couleur depuis BP − RP.**
- Température :
  - `teff_gspphot` de Gaia DR3 quand il existe (273 239 étoiles sur 482 106) ;
  - sinon une relation BP − RP → T_eff publiée, choisie par astrophysicist (A-2 ; candidate : Mucciarelli, Bellazzini et Massari 2021, A&A 653, A90, **NON VÉRIFIÉE** ici) ;
  - Hipparcos : Ballesteros 2012 depuis B − V (§ 6, vérifiée) ;
  - sans couleur : blanc (drapeau).
- Affichage :
  - chromaticité du corps noir par l'approximation du lieu de Planck de Kang et al. 2002 (domaine 1 667 à 25 000 K, bornée aux bords ; référence à relire par astrophysicist, **NON VÉRIFIÉE** ici) ;
  - puis passage de xyY à sRGB linéaire (matrice IEC 61966-2-1) ;
  - **normalisée à Y = 1**. L'éclairement V reste le seul porteur du flux, donc CA-62 d est préservé : aucun gain par classe, la couleur ne change pas la luminance.
  - La fonction est calculée sur CPU (`render/src/stars/color.rs`). Elle est testée, puis passée par instance (RGB normalisé, `unorm8x4`).
- **Soleil à 5772 K** (`constantes.md`, IAU 2015 B3) par la même fonction, pour la source ponctuelle (et pour le disque si le coût est nul : ajouter un uniforme de teinte dans `planet/`, sinon suivi).

**Photométrie et exposition.**
- Inchangées dans leur principe (D38) : `illuminance_lux(V)` × `HDR_PRE_EXPOSURE`, gaussienne à flux conservé, exposition automatique sur la scène.
- Ajout : l'éclairement est corrigé de la distance caméra–étoile (§ 2.3).
- Avec ADR-0026 option A, la valeur stockée d'une étoile de V = 10 vaut environ 9e-10 en f32 : elle est représentable.
- Visibilité : déterminée par l'exposition seule (Q2).

**Étoiles plus brillantes que la saturation de Gaia (G < 3).**
- Hipparcos 1997 (Q1), par la fusion du § 4 :
  - Hipparcos est gardé si Hp ≤ 3, si l'étoile n'a pas de contrepartie, ou si la contrepartie n'a pas de parallaxe ;
  - toute source Gaia à moins de 3″ d'une Hipparcos de Hp ≤ 6 est retirée.
- Yale BSC n'apporte rien de plus (Q1 B).

### 2.3 Passe `stars` : géométrie 3D sur GPU (Q3 = C)

**Instance** (36 o) :
- `dir_epoch: [f32; 3]` : `û₀`, unitaire ICRF ;
- `pm_rad_per_yr: [f32; 3]` : `μ⃗` ;
- `distance_pc: f32` ;
- `lux_at_catalogue: f32` : éclairement × `HDR_PRE_EXPOSURE` ;
- `rgb: u32` : `unorm8x4`.

**Par image** (uniforme, calculé en f64 sur CPU) :
- `dt_yr = (frame.t_tdb_s − STAR_EPOCH_TDB_S) / an julien` ;
- `obs_pc = (camera.position − origine) / pc`, où l'origine est le barycentre du système solaire (`model::galactic::solar_system_origin()`), passée une fois avec `set_stars`.

**Sommet** (f32) :
- `u = normalize(dir_epoch + pm · dt_yr)` ;
- `p = distance_pc · u − obs_pc` ;
- `d = length(p)` ;
- `dir = p / d` ;
- `lux = lux_at_catalogue · (distance_pc / d)²`.
- La suite est inchangée (rotation de vue, gaussienne, quadrilatère).

**Précision f32** :
- à 5 kpc, l'erreur absolue sur `distance_pc · u` vaut environ 3e-4 pc, soit 6e-8 rad, très en dessous de 1 px (5,45e-4 rad) ;
- le terme `pm · dt` vaut au plus 3e-3 (Barnard en 2076) ;
- `obs_pc` vaut au plus 0,49 pc.
- Les tests comparent le GPU à la référence f64 (§ 7).

**Contrat de rendu** (amendement A-4) :
- `StarDraw { direction_epoch_icrf: [f32; 3], proper_motion_rad_per_yr: [f32; 3], distance_pc: f32, v_mag: f32, color_temperature_k: f32 }` ;
- `Renderer::set_stars(&mut self, origin: UniversePos, stars: &[StarDraw])` ;
- `RenderFrame { …, t_tdb_s: f64 }` (nouveau champ : 1 ligne dans `app/shell.rs`, 16 littéraux dans les tests de `render`, possédés par R3).
- La conversion couleur se fait dans `render` au téléversement.

**Conséquence** : `set_stars` n'est appelé **qu'au chargement**. Le saut de date, le retour arrière, le temps à 1 an/s et
le vol à 10⁵ au passent par l'uniforme.

### 2.4 Coût GPU (ENF-01) et leviers

Budget de la passe : 0,5 ms sur la cible, soit **0,30 ms médian sur la RX 6700** (`budget-performance.md` § 2.2, F =
1,65). Estimation (**NON MESURÉE**, mesurée en premier dans R3c avec 5 × 10⁵ étoiles synthétiques) :
- **Sommets** : 5 × 10⁵ instances × 4 sommets = 2 × 10⁶ invocations par image, toutes les étoiles étant traitées même hors champ.
- **Fragments** :
  - le champ 60° × 92° couvre 1,46 sr, soit 11,6 % du ciel : environ 6 × 10⁴ étoiles à l'écran (plus vers le plan galactique) ;
  - chaque quadrilatère fait au moins 64 px, soit environ 4 × 10⁶ fragments à mélange additif en f32.

Leviers, dans l'ordre :
1. **Quadrilatère adapté au flux** : demi-côté minimal de 2 px (au lieu de 4) quand la valeur d'affichage maximale (`exposure.x`) reste sous 16 fois le seuil d'invisibilité. La gaussienne (σ = 0,75 px) perd moins de 2e-3 de son flux à 2,5 px. Les sources brillantes gardent 4 px, donc CA-62 b est inchangé (tests R2 rejoués).
2. **Rejet au sommet** : une étoile hors champ (`v.z` ou NDC hors de [−1,1] avec marge) ou invisible même à l'exposition maximale reçoit un quadrilatère dégénéré.
3. **Coupe au chargement** (Q2) : V ≤ 9 par préfixe du fichier trié.
4. Hors lot, seulement si 1 à 3 ne suffisent pas : tri spatial par tuiles et rejet des tuiles hors champ (passe de calcul). Composant propre, à justifier par la mesure.

Autres postes :
- cible HDR f32 (ADR-0026) : surcoût mesuré séparément ;
- VRAM : environ 18 Mo d'instances + 16,6 Mo de cible ;
- RAM : environ 70 Mo (ENF-04 : 4 Go).

### 2.5 Couleur, Soleil ponctuel, bascule

La source ponctuelle du Soleil (`sun_source`) prend sa couleur à 5772 K par `stars::color`. La décision disque ↔ point
reste « au dernier bit » celle de la passe `planets` (code R2 inchangé). Le Soleil n'est pas une étoile du catalogue :
ses données viennent de l'état simulé, pas du catalogue.

### 2.6 Branchement dans `app` et couture avec U3

**Couture minimale** (aucun fichier d'U3 touché) :
- `crates/app/src/sky.rs` (nouveau, R3) : `pub fn install(renderer: &mut Renderer, root: &Path) -> Result<usize, String>`.
  - Il appelle `pandora_data::stars::load`, convertit chaque `StarRecord` en `StarDraw` (`direction_icrf_at(STAR_EPOCH_TDB_S)`, `proper_motion_vector_rad_per_yr()`, `distance`, `v_mag`, `color_temperature_k()`), puis fait **un seul** `renderer.set_stars(solar_system_origin(), &draws)`.
  - Il rend le nombre d'étoiles et le journalise.
- `crates/app/src/shell.rs` (environ 4 lignes) :
  - `let mut renderer` ;
  - dans la branche produit (`None =>`), après `ProductSource::new` : `sky::install(&mut renderer, &root).map_err(|e| messages::startup_failure(&e))?` ;
  - dans `redraw` : `t_tdb_s: sf.t_tdb_s` dans le littéral `RenderFrame`.
- `crates/app/src/lib.rs` : une ligne `pub mod sky;`.

**`product.rs`, `bridge.rs` et `dispatch.rs` ne sont pas touchés.** La source `Driver` (lab, scènes T-E*) n'installe pas
d'étoiles : ses mesures de référence ne changent pas. ENF-01 se mesure dans le produit, comme en U2.

R3 n'ajoute **aucune clé i18n** : une erreur de catalogue est une `DataError` existante (`Io`, `Schema`,
`MissingSource`), dont les clés sont dans `errors-data.ftl`. U3 réécrit largement `crates/i18n`.

| Fichier | U3 | R3 | Risque |
|---|---|---|---|
| `crates/app/src/lib.rs` | `pub mod product_events;` en vague 0 (U3a, `plan-u3.md` § 2.2) | une ligne `pub mod sky;` en R3d (vague 2) | Aucun : après la fusion d'U3a, `lib.rs` appartient à R3 (`plan-u3.md` § 2.2 point 2) |
| `crates/app/src/shell.rs` | non touché (absent de la liste des fichiers d'U3, `plan-u3.md` § 4) | environ 4 lignes | Aucun |
| `Cargo.lock` | si U3 ajoute un crate | dépendance de test `render → data`, `data → libm` (aucun crate externe nouveau) | Régénérer le verrou à l'intégration |
| `crates/app/src/product.rs` | oui, en vague 0 (U3a) | **non** (la propriété transférée à R3 après U3a n'est pas utilisée) | — |

Accord avec `plan-u3.md` § 2.2 : R3 ne touche `app` qu'en R3d, après la fusion d'U3a. R3 n'a besoin d'aucune clé
`ui-*` et ne touche ni `crates/ui` ni `crates/i18n`.

## 3. Écarts, décisions mineures, amendements

### 3.1 Écarts entre documents et code

| Écart | Traitement |
|---|---|
| La spec (CA-63) et `constantes.md` citent `stars.csv` ; le contrat cite `data/stars/` ; le workspace cite `tools/data/stars/` | `data/stars/stars.bin` + `stars.json` (ADR-0025) ; `tools/data/stars.py` + `starformat.py` (même structure plate que `testmasses.py`) ; `stars.csv` = directions mesurées par CA-63 (A-6) |
| `StarRecord::distance_m: Option<f64>` ne dit pas si la distance est mesurée ou estimée (`catalogue-etoiles.md` § 5 veut un drapeau) | A-3 : `distance: StarDistance` (`Parallax { m }` ou `BinMedian { m }`) |
| `catalogue-etoiles.md` § 5 : propagation linéaire en α, δ | A-1 : mouvement d'espace à v_r = 0 (§ 2.2) |
| `catalogue-etoiles.md` § 6 : relation BP − RP → T et bandes passantes non vérifiées | A-2 : `teff_gspphot`, sinon une relation publiée choisie par astrophysicist |
| `render/src/stars/mod.rs` en tête : « couleur pas encore utilisée » ; commentaire de `HDR_PRE_EXPOSURE` : pré-exposition pour R3 | Corrigés par R3c |
| `ca62_photometry.rs` injecte Sirius | Gardé (test de rendu isolé). R3b ajoute un test « Sirius du catalogue = constantes.md » |

### 3.2 Décisions mineures prises

- `StarRecord::name` vaut `None` pour toutes les étoiles en E1.1 : la correspondance HIP → nom n'est pas sourcée (`catalogue-etoiles.md` § 4). Une source de noms (liste WGSN de l'UAI, licence **NON VÉRIFIÉE**) est une décision pour R3s.
- Les drapeaux « couleur absente », « hors domaine » et « distance estimée » sont lus du fichier et exposés par des méthodes de `StarRecord`, pour le futur inspecteur.
- Le catalogue n'entre ni dans `state_hash` ni dans `InitialConditions.digests` (ADR-0025 point 6).
- Le chargement est synchrone au démarrage, et sa durée est consignée. Au-delà de 300 ms, prévoir un fil de chargement (suivi).

### 3.3 Amendements proposés (texte à insérer par l'orchestrateur après le lot)

- **A-1** (`catalogue-etoiles.md` § 5, astrophysicist) : « Propagation à T0 : mouvement d'espace à vitesse radiale nulle, `û(t) = normalise(û₀ + μ⃗ Δt)`. Écart avec la propagation linéaire en α, δ : au plus 0,2″ (Barnard, 2076). Pas de singularité aux pôles. »
- **A-2** (`catalogue-etoiles.md` § 6, astrophysicist) : la relation BP − RP → T_eff retenue pour les étoiles sans `teff_gspphot`, et le passage corps noir → sRGB (Kang et al. 2002, à relire), normalisé à Y = 1.
- **A-3** (contrat `pandora-data`) :
  - `pub enum StarDistance { Parallax { m: f64 }, BinMedian { m: f64 } }` remplace `distance_m: Option<f64>` ;
  - méthodes `proper_motion_vector_rad_per_yr() -> [f64; 3]`, `color_temperature_k() -> Option<f32>`, `flags()` ;
  - `pub fn load(root: &DataRoot, sources: &SourceTable) -> Result<StarCatalog, DataError>` ;
  - `size_of::<StarRecord>()` mesurée.
- **A-4** (contrat `pandora-render`) : `StarDraw` (§ 2.3), `Renderer::set_stars(origin, stars)`, `RenderFrame::t_tdb_s`, `HDR_FORMAT = Rgba32Float` (si Q4 = A).
- **A-5** (`budget-performance.md` § 2.2) : la ligne « Fond étoilé » consigne la mesure R3. Ajouter une ligne « cible HDR f32 » (Q4 = A).
- **A-6** (spec, CA-63, colonne Preuve) : « `data/stars/stars.json` (comptes) + test GPU `ca63_star_directions` + `measurements/r3/stars.csv` » à la place de « `stars.csv` + harnais ». Volet EF-44 d'EF-43 (sélection) : lot R3s.
- **W-a** (`workspace-e1.1.md`) :
  - R3 possède `app/src/sky.rs` (nouveau), environ 4 lignes de `shell.rs`, une ligne `pub mod` de `lib.rs` ;
  - `tools/data/stars.py`, `starformat.py`, `tests/test_stars.py` ;
  - dépendance de test `pandora-render → pandora-data` (table du test `workspace_graph.rs`).
- **W-b** (`workspace-e1.1.md` § dépendances, `workspace_graph.rs`) : `pandora-data` dépend de `libm` (D3 : sinus et cosinus de `direction_icrf_at`).
- **`assets/LICENSES.md`** (orchestrateur ou W1) : section « Star catalogue (`data/stars/`) ».
  - Gaia DR3 et Hipparcos 1997, CC BY-NC 3.0 IGO avec lien ;
  - textes de crédit du § 2.5 de `catalogue-etoiles.md` ;
  - modifications : sous-échantillon G ≤ 10, fusion, V calculée, époque J2016,0 ;
  - une ligne par fichier (`stars.bin`, `stars.json`, la fixture de test).
  - Indispensable pour CA-04 (contrôle automatique : 100 % des fichiers de données).
- **`data/sources.json`** (orchestrateur, seul rédacteur) : `retrieved_utc` de `gaia-dr3` et `hipparcos-1997` passent à la date d'extraction réelle de R3a. Aucune entrée nouvelle : [XM] et [PHOT] servent au build, ils ne sont la source d'aucune étoile (`catalogue-etoiles.md` § 8).
- **`docs/SUIVIS.md`** : retirer « aucune étoile dans le produit », « parallaxe à décider » et « pré-exposition adaptative » (si Q4 = A) ; ajouter R3s (sélection) et les reliquats R2 restants (O2).

## 4. Sous-lots

Chaque test est écrit d'abord et vu en échec. Barrière par crate : `cargo nextest run -p <crate> --locked`.

### R3a. Extraction et fusion (render-dev, agent 1) : 0,6 j (réseau)

**Fichiers** : `tools/data/stars.py`, `tools/data/starformat.py`, `tools/data/cli.py` (sous-commandes `stars` et
`stars-dump`), `tools/data/tests/test_stars.py`, `tools/data/README.md` (section), `data/stars/stars.bin`,
`data/stars/stars.json`, `crates/data/tests/fixtures/stars-reference.bin` + `.expected.json`.

**Tests** (`python -m unittest discover -s tools -t tools`, sans réseau, sur des lignes synthétiques) :
- `test_fusion_keeps_hipparcos_without_gaia_counterpart`, `test_fusion_keeps_hipparcos_when_hp_le_3`, `test_fusion_keeps_hipparcos_when_counterpart_has_no_parallax` (règle 4) ;
- `test_fusion_removes_all_gaia_within_3_arcsec_of_bright_hipparcos` (4 bis) ;
- `test_no_duplicate_pair_within_3_arcsec` (règle 6) ;
- `test_hipparcos_propagated_to_j2016` ;
- `test_v_from_g_bp_rp_matches_solar_control` (BP − RP = 0,82 → G − V = −0,153, § 4 bis) ;
- `test_g_minus_hp_relation_solar_control` (−0,28) ;
- `test_colour_out_of_domain_clamped_and_flagged` ;
- `test_distance_bin_median_when_parallax_poor` ;
- `test_binary_round_trip`, `test_same_cache_same_sha256` ;
- `test_sorted_by_v_then_catalogue_then_id`.

**Preuve** : `stars.json` consigne les comptes de chaque étape (Gaia G ≤ 10, candidats Hipparcos, gardés, retirés par
4 bis, total) : c'est le nombre d'étoiles de CA-63. Extraction faite **avant le 2026-11-24** (O4).

### R3b. Chargeur et `StarRecord` (render-dev, agent 1) : 0,4 j

**Fichiers** : `crates/data/src/stars.rs` (et `crates/data/src/stars/binary.rs` si le fichier dépasse 400 lignes),
`crates/data/Cargo.toml` (`libm`), `crates/data/tests/stars_catalogue.rs`, `crates/lab/tests/workspace_graph.rs` (table :
`libm` pour `data`).

**Tests** :
- `stars_binary_matches_python_reference` (fixture commune) ;
- `load_rejects_bad_magic_digest_order_unknown_catalogue_and_nonfinite` ;
- `ca63_catalogue_has_the_twenty_brightest_hip_from_hipparcos` (20 numéros HIP du § 4, provenance `hipparcos-1997`) ;
- `ca63_no_gaia_hipparcos_pair_within_3_arcsec` (sur `data/stars/stars.bin`, grille en déclinaison) ;
- `ca63_count_matches_stars_json` ;
- `ca63_every_star_has_gaia_or_hipparcos_source` ;
- `ca63_gaia_records_respect_the_g_limit` ;
- `barnard_moves_623_arcsec_by_2076` (± 1″, § 5) ;
- `space_motion_matches_linear_alpha_delta_within_0_2_arcsec` (A-1, toutes les étoiles, 1976 et 2076) ;
- `sirius_matches_constantes` (V = −1,44, ϖ = 379,21 mas ± arrondi du catalogue) ;
- `colour_temperature_from_bv_matches_ballesteros_sun` ;
- `size_of_star_record_is_recorded`.

### R3c. Passe `stars` (render-dev, agent 2, en parallèle de R3a et R3b) : 0,9 j

**Fichiers** : `crates/render/src/stars/mod.rs`, `stars/color.rs` (nouveau), `stars/propagation.rs` (nouveau, miroir CPU
f32 de la formule du sommet), `shaders/stars/stars.wgsl`, `src/frame.rs` (`StarDraw`, `RenderFrame::t_tdb_s`),
`frame_graph.rs`, `pass.rs`, `submit.rs` (signature de `set_stars`), `device.rs` (`HDR_FORMAT`, `REQUIRED_FEATURES`, si
Q4 = A), `tonemap/mod.rs` et `shaders/tonemap/bloom.wgsl` (première réduction), `photometry.rs` (commentaire), les 11
fichiers de tests qui construisent un `RenderFrame`, `tests/support/` (relecture f32), `tests/r3_stars.rs` et
`tests/r3_perf.rs` (nouveaux).

**Tests** :
- `gpu_structures_have_the_layout_the_shader_expects` (36 o) ;
- `the_stars_shader_is_valid_wgsl` ;
- `gpu_proper_motion_matches_cpu_reference_1976_2076` (miroir f32 contre formule f64, ≤ 0,05 px) ;
- `parallax_of_a_star_at_1_3_pc_seen_from_1e5_au_matches_analytic` (GPU, ≤ 0,5 px) ;
- `illuminance_follows_camera_distance_constantes_table` (Sirius : 3 cas de `constantes.md`, ± 1 %) ;
- `faint_v10_star_is_nonzero_in_hdr` (régression f16, ADR-0026) ;
- `star_colour_keeps_luminance` (Y = 1 : CA-62 d) ;
- `blackbody_5772_k_is_the_sun_tint` et `planck_locus_bounds` ;
- `small_quad_keeps_flux_within_2e_3` (levier 1) ;
- `off_screen_star_emits_no_fragment` (levier 2) ;
- `r3_stars_pass_cost` (`#[ignore]`, mesure : 5 × 10⁵ étoiles synthétiques, `gpu_stars_ms` médian consigné).
- Rejouer `ca62_photometry.rs`, `r2_exposure.rs` et `ca60_image_diff.rs` (images 1 à 3), qui doivent rester verts.

### R3d. Branchement (render-dev, agent 2) : 0,2 j

**Fichiers** : `crates/app/src/sky.rs` (nouveau), `crates/app/src/lib.rs` (une ligne), `crates/app/src/shell.rs` (environ
4 lignes, § 2.6), `crates/app/tests/r3_sky.rs` (nouveau).

**Tests** :
- `sky_maps_every_record_once_with_epoch_direction_and_pm` ;
- `sky_install_fails_cleanly_on_missing_or_corrupt_catalogue` (message de démarrage, pas de panique) ;
- `sky_prefix_cut_keeps_the_brightest` (levier 3).

### R3e. Preuves (render-dev, après R3b à R3d) : 0,5 j

**Fichiers** : `crates/render/Cargo.toml` (dépendance de test `pandora-data`), `crates/lab/tests/workspace_graph.rs`
(table des dépendances de test internes), `crates/render/tests/ca63_star_directions.rs` (nouveau),
`crates/render/tests/support/scene.rs` et `ca60_shots.rs` (captures 4 à 6 avec le catalogue), références CA-60 4 à 6 (après
validation de l'owner), `crates/app/tests/ca64_no_fake_galaxy.rs` (nouveau), `measurements/r3/` (README, `stars.csv`,
captures, `frames.csv` résumés).

**Tests et mesures** :
- **`ca63_twenty_brightest_within_one_pixel_from_earth`** (GPU, catalogue réel, adaptateur Vulkan réel) :
  - caméra au centre de la Terre (éphéméride de `data`) à T0 = 2026-01-01, 1080p, champ 60° ;
  - pour chacune des 20 étoiles, une visée qui la place entre 300 et 500 px du centre (les 20 sont « hors du centre », au-delà du minimum de 5 exigé), plus une visée centrée ;
  - centroïde HDR dans une fenêtre 9 × 9 autour de la projection f64 de `direction_icrf_at(T0)` ;
  - écart ≤ 1 px ;
  - écrit `measurements/r3/stars.csv` (`hip_id,aim,x_px,y_px,expected_x_px,expected_y_px,err_px`) quand `PANDORA_R3_OUT` est posé.
- **`ca64_product_world_has_no_generated_object`** : le monde de production (`World::new_solar`, échantillon) ne contient aucun objet à provenance « généré », ni de catégorie `procgen`.
- **`ca64_no_procgen_or_galaxy_in_render_and_app_sources`** : recherche statique de `procgen` et `galax` dans `crates/render/src`, `crates/render/shaders`, `crates/app/src`. Les commentaires d'historique sont listés en exception nommée.
- Le test `no_galaxy_slot` existant est gardé.
- **Captures CA-60 4 à 6 avec étoiles**, plus une capture « ciel vers le centre galactique depuis la Terre », présentées à l'owner (démonstration, règle D51). Références de `ca60_image_diff` remplacées **après** validation. La capture 6 (10⁵ au) sert aussi de preuve visuelle de CA-64.
- **ENF-01** : manœuvre U2 rejouée (protocole `measurements/u2/run_u2.ps1`, 60 s, 1 an/s, zoom 400 km → 10⁵ au → retour). Critères : fps médian ≥ 60, p99 ≤ 25 ms, `gpu_stars_ms` médian ≤ 0,30 ms (RX 6700). Plus une scène statique tournée vers le plan galactique (pire cas de densité).
- **ENF-04** : pics de VRAM et de RAM avant / après.
- **ENF-03** : durée de `sky::install` consignée.

### Revue

Une passe `reviewer` sur l'ensemble : 0,3 j. astrophysicist relit A-1 et A-2 et les tests `barnard_*`, `sirius_*` et
`illuminance_*` (0,2 j, en parallèle de R3c).

## 5. Parallélisme et ordre

| Vague | Agent 1 (render-dev) | Agent 2 (render-dev) | Autres |
|---|---|---|---|
| 1 | R3a (réseau, **au plus tôt**, O4) | R3c (étoiles synthétiques ; mesure de coût d'abord) | astrophysicist : A-1, A-2 |
| 2 | R3b (format figé par ADR-0025 ; fixture de R3a) | R3c (fin), puis R3d | — |
| 3 | R3e (CA-63, CA-64, captures) | R3e (ENF-01 avec l'orchestrateur) | owner : validation des captures |

Aucun fichier n'est commun aux deux agents dans une même vague. `crates/lab/tests/workspace_graph.rs` est touché par
R3b (vague 2) puis par R3e (vague 3) : même agent, l'un après l'autre.

## 6. Protocoles de mesure

1. **Coût de la passe** (R3c, puis R3e sur le vrai catalogue) : `gpu_stars_ms` (colonne existante de `frames.csv`), médiane et p99, 1080p, RX 6700 ; ciel quelconque et ciel vers le plan galactique.
2. **Surcoût de la cible HDR f32** : même scène que la capture 1 (limbe à 400 km) et la manœuvre, temps GPU total avant / après ADR-0026.
3. **ENF-01** : manœuvre U2 rejouée, jeu de masses-tests complet (`testMassSet = full`), mêmes critères qu'en U2 (§ 6.2 de `plan-u2.md`).
4. **ENF-04 / ENF-03** : compteurs du harnais (`memcounters.py`) ; durée de chargement journalisée par `sky::install`.

## 7. Couverture

| Critère | Preuve | Sous-lot |
|---|---|---|
| EF-43 « étoiles réelles d'un catalogue à licence vérifiée » | `stars.json` (requêtes, dates), `LICENSES.md` (§ 3.3), `ca63_every_star_has_gaia_or_hipparcos_source` | R3a, R3b |
| EF-43 « position catalogue dans le repère multi-échelles » | `parallax_of_a_star_at_1_3_pc_…`, `illuminance_follows_camera_distance_…`, `gpu_proper_motion_matches_cpu_reference_…` | R3c |
| EF-43 « 20 étoiles, ≤ 1 px depuis la Terre » ; CA-63 « dont au moins 5 hors du centre » | `ca63_twenty_brightest_within_one_pixel_from_earth`, `measurements/r3/stars.csv` | R3e |
| EF-43 « chaque étoile sélectionnable affiche sa source » | **Lot R3s** (O1). R3 fournit `StarRecord.source` et `StarCatalog::get` | R3s |
| CA-63 « G ≤ 10, nombre consigné » | `ca63_gaia_records_respect_the_g_limit`, `ca63_count_matches_stars_json` | R3b |
| CA-63 « complément pour les étoiles trop brillantes, licence consignée » ; « 20 plus brillantes présentes » | `ca63_catalogue_has_the_twenty_brightest_hip_…`, `ca63_no_gaia_hipparcos_pair_…`, Q1 | R3b |
| CA-64 « aucun objet de procgen ni galaxie factice » | `ca64_product_world_has_no_generated_object`, `ca64_no_procgen_or_galaxy_…`, `no_galaxy_slot`, capture 6 (owner) | R3e |
| CA-62 (volet R3) « une seule chaîne, Sirius du catalogue » | `sirius_matches_constantes`, `star_colour_keeps_luminance`, tests R2 rejoués | R3b, R3c |
| CA-60 captures 4 à 6 avec étoiles | captures + `ca60_image_diff` re-référencé après validation | R3e |
| ENF-01, ENF-04 (budget de la passe) | § 6 | R3e |

## 8. Risques, points de revue, questions ouvertes

| Risque | Effet | Parade |
|---|---|---|
| Archive Gaia fermée quelques jours ouvrés avant DR4 (2026-12-02) | Extraction impossible | R3a en vague 1, avant le 2026-11-24 ; cache brut ; repli sur le miroir VizieR `I/355` (limites **NON VÉRIFIÉES**) |
| Passe au-dessus de 0,30 ms | ENF-01 entamé | Leviers 1 à 3 (§ 2.4), mesurés en premier ; repli V ≤ 9 pré-autorisé (Q2) |
| `FLOAT32_BLENDABLE` absente sur GTX 1660 / RTX 3050 | Pas de démarrage sur la cible | Vérifier avant Q3 ; sinon option B d'ADR-0026 par un nouvel ADR |
| Images CA-60 1 à 3 changées par la cible f32 | Faux échec de `ca60_image_diff` | Rejouer ; re-référencer seulement après revue (règle `SUIVIS`) |
| Captures 4 à 6 refaites | Validation owner à refaire | Démonstration groupée en fin de R3e |
| Fausses associations Gaia autour des étoiles brillantes | Doublons, points parasites | Règles 4 bis et 6, testées |
| Couleur Gaia : relation non encore choisie (A-2) | Couleurs fausses (affichage seulement) | Blanc par défaut tant que A-2 n'est pas tranché ; aucun effet sur le flux |
| `StarId` = rang : change si le catalogue est régénéré | Une sélection d'étoile enregistrée dans un scénario pointerait ailleurs | Point de revue de R3s (clé durable : identifiant Gaia ou HIP) |
| Conflit avec U3 sur `shell.rs` ou `lib.rs` | Fusion manuelle | § 2.6 : R3d en dernier, couture de 5 lignes |
| Taille de fichier réelle > 45 Mo | Seuil GitHub proche | Revenir à ADR-0025 |

**Questions ouvertes** : aucune autre que Q1 à Q5 et O1 à O4.

## 9. Estimation

| Sous-lot | Jours |
|---|---|
| R3a extraction et fusion | 0,6 |
| R3b chargeur | 0,4 |
| R3c passe (3D GPU, couleur, f32, leviers) | 0,9 |
| R3d branchement | 0,2 |
| R3e preuves et mesures | 0,5 |
| Revue | 0,3 |
| **Total render-dev** | **2,9 j** (+ 0,2 j astrophysicist en parallèle) |

C'est **+0,9 j sur les 2 j de la spec**, pour trois raisons absentes de l'estimation initiale :
- le défaut de plage dynamique f16 (ADR-0026, +0,2 j) ;
- la parallaxe et le mouvement propre sur GPU (Q3 C, +0,3 j) ;
- les captures CA-60 4 à 6 à refaire et faire valider (+0,2 j).

Le reste (+0,2 j) vient de la fusion Hipparcos, plus fine que prévu (règle 4 bis).

Variantes :
- Q3 = A : −0,3 j ;
- Q4 = B : +0,3 j ;
- O1 (sélection dans R3) : +0,5 j, et conflit avec U3.

## 10. Écarts à la livraison

_Constatés à la clôture (code `4fd26e8`, `measurements/r3/README.md`, `data/stars/stars.json`, lignes R3 de
`docs/SUIVIS.md`) ; le code fait foi._

| # | Prévu (§) | Livré |
|---|---|---|
| L1 | Hipparcos et table de correspondance par TAPVizieR et archive Gaia (§ 2.1) | Hipparcos lu dans `public.hipparcos` de l'archive Gaia ESA (TAPVizieR injoignable le 2026-11-15) ; aucune table de correspondance : fusion positionnelle (3″, 1 mag). ADR-0025 amendé |
| L2 | Colonnes Gaia avec `teff_gspphot` ; relation BP − RP → T publiée (§ 2.2, A-2) | Requête sans `teff_gspphot` ; table de Pecaut & Mamajek 2013 pour B − V et BP − RP (`catalogue-etoiles.md` § 6.1) |
| L3 | ≈ 5,0 × 10⁵ étoiles, 136 o par `StarRecord` | 482 408 étoiles (479 830 Gaia, 2 578 Hipparcos), 27,0 Mo ; `size_of::<StarRecord>()` = 128 o |
| L4 | Sous-budget 0,30 ms, repli à V ≤ 9 (§ 2.4, Q2) | Passe mesurée 0,44 à 0,52 ms en R3c : catalogue complet gardé, sous-budget relevé à **0,6 ms** (D79), vérifié **au harnais** à fréquence GPU pleine (D81 : 0,41 à 0,42 ms) ; ≈ 1,0 ms dans le produit, hors critère. `brightest_prefix` existe, non utilisé |
| L5 | Bloom : `FLOAT32_FILTERABLE` ou `textureLoad` (ADR-0026) | `textureLoad` ; seule `FLOAT32_BLENDABLE` est exigée. Vérification NVIDIA non faite |
| L6 | A-1 : écart au plus 0,2″ (Barnard) | Au plus 0,745″ sur le catalogue (Gaia DR3 4810594479418041856, 2076), seuil de test 1″ ; Barnard 0,012″ (`catalogue-etoiles.md` § 9) |
| L7 | `sky::install` < 100 ms (NON MESURÉ) | ≈ 160 ms ; démarrage 1,43 s pour 5 s (CA-81) |
| L8 | ENF-01, ENF-04 dans le produit | D'abord en 1536 × 864, refaits en 1920 × 1080 (revue R3) avec `PANDORA_MEASURE_SIZE` (`shell.rs`) : 165 à 166 i/s, p99 8,7 à 11,1 ms ; RAM 1,6 Go, VRAM 1,25 Go : **tenus** |
| L9 | Fichiers du § 4 | En plus : `data/src/stars/{binary,colour}.rs`, `render/src/{pass,photometry}.rs`, `tonemap/mod.rs`, `shaders/tonemap/bloom.wgsl`, `stars/propagation.rs`, `app/tests/{r3_sky,ca64_no_fake_galaxy}.rs`, `render/tests/r3_real_sky_cost.rs`, `tools/data/cli.py` et `README.md`, `data/scenarios/demo-meteor-moon.pandora.json` (empreinte de `sources.json`) ; `tools/physics-lab/r3_star_*.py` (astrophysicist) |
| L10 | Captures CA-60 4 à 6 | Nouvelles références validées (D80) ; capture 7 (centre galactique) sans test automatisé |
| L11 | A-6 (spec, CA-63) | Non inséré : hors `docs/architecture/` (product-owner) |
