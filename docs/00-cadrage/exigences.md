# Exigences : Pandora

_Version : 2026-10-15 (pivot univers, D22 à D25) ; 2026-11-15 : EF-31b ajoutée, EF-30 adaptée (D82 à D85) ; 2026-11-23 : cadrage d'E1.2 (D99 à D111, points mineurs m1 à m13), EF-02, EF-04, EF-04b et ENF-06 réécrites, EF-45 et EF-46 ajoutées. Référence pour toutes les specs. Exigences détaillées pour l'**étape 1** uniquement ; étapes 2 à 5 au niveau objectif. Feuille de route : [perimetre.md](perimetre.md). Décisions : [decisions-owner.md](decisions-owner.md)._

## Conventions

| Élément | Signification |
|---|---|
| `EF-xx` / `ENF-xx` | Exigence fonctionnelle / non fonctionnelle. **Un ID n'est jamais réutilisé**, même caduc. Nouvelles exigences : à partir de EF-43 et ENF-21 (EF-47, ENF-27 pour les prochaines). |
| Étape | `E1.1`, `E1.2`, `E2` … `E5` ([perimetre.md](perimetre.md#feuille-de-route)) ; `—` si caduque |
| Statut | **Conservée** : besoin et critère inchangés (seules les références web retirées) · **Adaptée** : même besoin, critère réécrit (pour le natif, ou à l'étape indiquée) · **Déplacée** : ancienne release réaffectée à une étape · **Nouvelle** · **Caduque** : sans objet après le pivot, gardée pour traçabilité |
| `ex-R1.1`, `ex-R2`, `ex-R3+` | Anciennes **releases web** (avant D24). Sans rapport avec les lots de rendu R1 à R3 de la spec 003 ni avec les risques R01 à R31 |
| Vérif. | **T** test automatisé · **M** mesure instrumentée · **R** revue (code, doc ou données) · **D** démonstration jouée et enregistrée |
| `[proposition PO]` | Ajout du product owner, non demandé explicitement par l'owner (révisable en spec) |
| `TOL-xx` | Tolérance de [docs/physics/tolerances.md](../physics/tolerances.md) ; seule valeur de référence pour les tests |

**Machine de référence** (D18) : Ryzen 5 5500, Radeon RX 6700, 16 Go, écran 1920×1080, Windows 11 x64.
**Scène de référence E1** : la scène de l'étape en cours, qualité par défaut, 1080p.
- **E1.1** (close, D98) : 14 corps de EF-02 au barycentre + 10⁴ masses-tests (EF-03) + atmosphère terrestre, anneaux de Saturne et fond de ciel (EF-43) affichés.
- **E1.2** (à partir de l'ouverture d'E1.2) : 25 corps massifs (14 corps de EF-02 au corps + 11 lunes de EF-04), J2 / J4 actifs (D104), + 10⁴ masses-tests + atmosphère terrestre, anneaux, fond de ciel, **ombres et éclipses EF-04b actives**. ENF-01, ENF-04, ENF-05 et ENF-20 se mesurent sur cette scène. Scène de charge inchangée (m3, orchestrateur, 2026-11-23).
**Scène de charge** `[proposition PO]` : 300 corps massifs + 10⁴ masses-tests (ancienne scène du prototype web), pour ENF-26.

---

## Exigences fonctionnelles

### Données initiales et corps

| ID | Étape | Statut | Exigence | Critère vérifiable | Vérif. |
|---|---|---|---|---|---|
| EF-01 | E1.1 | Adaptée | L'état initial est le système solaire réel à une date T0, à partir de vecteurs d'état JPL Horizons pré-calculés hors ligne et embarqués dans les données de l'application (format défini par ADR, versionné, source citée), sans appel réseau à l'exécution. | Étant donné T0 disponible, quand la simulation démarre, alors position et vitesse de chaque corps sont identiques aux valeurs des données embarquées (`TOL-31` : égalité float64), et les données portent, par corps, la source déclarée par Horizons (au 2026-10-11 : DE441 pour Soleil, planètes, Lune, constantes identiques à DE440 ; solutions `JPL#` pour Cérès, Pallas, Vesta) et la date d'extraction. Plage de T0 : **1976-01-01 à 2076-12-31 TDB**, grille journalière à 00:00 TDB, découpée par année et chargée à la demande ([validation.md § Plage de T0](../physics/validation.md#plage-de-t0)). | T |
| EF-02 | E1.2 (E1.1 au barycentre) | Adaptée (D99, D100, 2026-11-23) | Corps massifs simulés : Soleil, Mercure, Vénus, Terre, Lune, Mars, Jupiter, Saturne, Uranus, Neptune, Pluton, Cérès, Vesta, Pallas, **plus les 11 lunes d'EF-04**. À partir d'E1.2, Mars, Jupiter, Saturne, Uranus, Neptune et Pluton sont simulés **au centre du corps** (corps Horizons 499, 599, 699, 799, 899, 999), et non plus au barycentre de leur système. Chaque planète à lunes est intégrée avec ses lunes dans un sous-système planétocentrique (D100). **Mars** passe au corps 499 **sans lunes** (D99) : l'effet de Phobos et Deimos est inférieur au mètre (m1, orchestrateur, 2026-11-23). La **masse affichée est celle de la planète seule**, avec sa propre provenance (source citée dans [constantes.md](../physics/constantes.md), à mettre à jour par l'astrophysicist) ; la mention « masse du système » disparaît. Rappel E1.1 : barycentres (ID 4 à 9), masse du système, Pluton affiché à ~2 100 km de sa position réelle ; cette réécriture lève cette limite. | (1) Les 25 corps massifs (14 + 11 lunes) sont présents, massifs, avec GM et rayon sourcés (ENF-12). (2) À T0, pour Jupiter, Saturne, Uranus, Neptune et Pluton : le barycentre du sous-système (planète + lunes simulées) égale en position **et** en vitesse le barycentre DE441 du système (ID 5 à 9), et la position de la planète relative à ce barycentre égale le vecteur relatif Horizons ; Mars égale le corps 499 ; règle de construction et tolérances : `TOL` à créer par l'astrophysicist dans `docs/physics/` (risque R27). (3) Panneau EF-10 de Jupiter au lancement : masse = GM de la planète / G, badge « réel » avec la source propre à la planète ; aucun libellé « masse du système » dans l'interface (FR/EN, contrôle automatique). (4) Si la dynamique emploie une masse effective différente de la masse affichée (lunes omises intégrées à la planète, règle de `docs/physics/`), la provenance de la masse le dit et liste les lunes incluses `[proposition PO]`. | T, R |
| EF-03 | E1.1 | Conservée | Astéroïdes et comètes représentés comme masses-tests (subissent la gravité, n'en exercent pas). | Étant donné une masse-test **qui ne percute aucun corps massif** pendant l'intervalle simulé, quand on l'ajoute, la supprime ou change sa masse (sous le seuil EF-21), alors les trajectoires des corps massifs sont bit-identiques à celles obtenues sans elle (propagation séparée, [modele-dynamique.md § Masses-tests](../physics/modele-dynamique.md#masses-tests), [masses-tests-pas-decouples.md](../physics/masses-tests-pas-decouples.md)). Si elle percute un corps massif, la fusion EF-25 s'applique. | T |
| EF-04 | E1.2 | Déplacée (ex-R1.1), réécrite (D99, D100, D102 à D105, 2026-11-23) | **Lunes majeures en N-corps réel : 11 lunes** (D99) : Io, Europe, Ganymède, Callisto, Titan, Triton, Charon, Ariel, Umbriel, Titania, Obéron. Intégration en **sous-systèmes planétocentriques** forcés par l'intégration globale, avec **retour en intégration d'un seul bloc** quand un événement casse la hiérarchie (D100 ; ADR-0029, acceptée sous condition du banc B0, D109). **Aplatissement partout** (D104) : J2 dans la dynamique (et J4 pour Jupiter et Saturne), planètes aplaties au rendu, forme aplatie pour les ombres (EF-04b) et la détection de collision (EF-24). Cartes des lunes : zones non cartographiées en teinte neutre, étiquetées « non cartographié », texture de Pluton (« south filled ») mise en conformité (D105). Les lunes sont des corps comme les autres : sélection, marqueur, recherche, vol, 4 événements. | (1) **Présence** : les 11 lunes sont sélectionnables (EF-10, EF-11), trouvées par la recherche FR et EN (EF-10b, ex. « Europe » et « Europa ») et acceptent les 4 événements (EF-16, EF-20, EF-21 à EF-23) par le même chemin que les autres corps (ENF-09). Lunes cherchables et rejoignables en vol (extension de D68), altitude minimale 0,1 rayon (D39, EF-09b) ; marqueurs libellés et regroupés quand ils se chevauchent près d'une planète (m6, orchestrateur, 2026-11-23). (2) **Précision, cible produit D103** : 10 ans après T0, instants des éclipses Terre–Lune à **±1 min** et des transits galiléens à **±2 min** des instants calculés depuis Horizons ; événements de contrôle et T0 fixés par l'astrophysicist dans la spec 004 ; traduction en km : ENF-06. (3) **J2 / J4** : accélération d'un point d'essai autour de chaque planète aplatie égale à la formule de `docs/physics/` (coefficients, rayon de référence et pôle sourcés, aucune valeur de mémoire) à `TOL` à créer. Après un changement de masse ou de rayon (EF-16), J2, J4 (sans dimension) et R_ref sont conservés et marqués « non recalculé » (EF-44) ; le pôle est cinématique et ne réagit à aucun événement (m8, orchestrateur, 2026-11-23). (4) **Forme** : sur une capture de Saturne dont le disque fait ≥ 500 px, rayons polaire et équatorial mesurés égaux à ceux de `constantes.md` à ±1 px `[proposition PO]` ; un impacteur visant le pôle de Saturne entre en contact à la surface de l'ellipsoïde (`TOL-24`). (5) **Hiérarchie** : après un événement qui casse un sous-système (lune rendue non liée, corps entrant dans le sous-système), la simulation passe en un seul bloc ; trajectoires ensuite égales à celles d'une intégration d'un bloc démarrée du même état à `TOL` à créer ; ENF-08 tenue à travers la bascule. (6) **Tir visé sur une lune** (m7, orchestrateur, 2026-11-23) : 20 tirs EF-23 sur une lune choisie parmi les 11 de D99 (choix fixé en spec 004) ; chaque tir est soit confirmé par la vérification en marche avant puis atteint sa cible (100 % des tirs confirmés), soit refusé avec message ; aucun tir confirmé ne manque. Les tirs sur les Galiléennes sortent souvent du domaine garanti : c'est la vérification en marche avant qui juge. (7) **Cartes partielles** (D105) : pour chaque carte à couverture partielle, 100 % des texels hors du masque de couverture ont la teinte neutre fixée en spec ; ces zones sont étiquetées « non cartographié » / « unmapped » à l'écran (forme en spec 004), avec la source de la carte (EF-44) ; aucun comblement non étiqueté (revue des textures et de `assets/LICENSES.md`). Règle de CA-61 conservée pour les textures des lunes : ≥ 4 096 px, exceptions listées si aucune source libre n'existe ; licences consignées par l'orchestrateur avant tout ajout (m13, orchestrateur, 2026-11-23). (8) **Performance** (D102, D109 à D111) : banc d'entrée B0 de l'ADR-0029 mesuré avant tout code de production (condition de D109) ; coût des masses-tests ≤ ×1,2 d'E1.1 (D111) ; `dt_max` de D61 appliqué à l'état global seul (D110). Seuils inchangés (m4, orchestrateur, 2026-11-23) : ENF-01 (≥ 60 fps médian, p99 ≤ 25 ms), ENF-05 (1 an/s), ENF-20, CA-84 (fil de rendu ≤ 2,0 ms), CA-85 (≤ 0,05 ms par décade ≥ 10⁸ m, ombres comprises), ENF-03 (≤ 5 s), ENF-04 (≤ 4 Go), sous-budget GPU « ombres » proposé par render-dev et consigné comme `stars` (D79, D81) ; D73 (1 an/s au plus dans l'interface) non rouverte, débit à 5 ans/s avec lunes consigné pour information (m5, orchestrateur, 2026-11-23). Tous tenus sur la scène de référence E1.2, sans dégrader les lunes, sans baisser ENF-05, sans réduire la liste ; seuil raté → optimisation sans perte de qualité (D30b), puis retour à l'owner avec les mesures. (9) **Vidéo D106** jouée par l'owner : vol vers trois lunes et un événement avec ses conséquences, archivée comme D84. | T, M, R, D |
| EF-04b | E1.2 | Déplacée (ex-R1.1), réécrite (D101, D104, D106, 2026-11-23) | **Ombres et éclipses, fidélité « M2 + Lune cuivrée »** (D101) : ombre et pénombre exactes d'un Soleil étendu avec assombrissement centre-bord ; éclipses entre tous les corps ; ombres des anneaux sur Saturne et de Saturne sur les anneaux ; temps de lumière pris en compte ; lumière réfractée par l'atmosphère terrestre pendant une éclipse de Lune ; ombre de la Lune dans l'atmosphère de la Terre ; ombres projetées par les formes aplaties (D104). **Aucune vue d'éclipse prédéfinie** dans l'interface (D106) : on s'y rend par la date (EF-07) et la caméra. Effets secondaires (lumière renvoyée par les géantes) : différés (D101). | (1) **Fonction d'ombre** : fraction du flux solaire reçue en un point égale au modèle de `docs/physics/` (disque étendu, loi d'assombrissement sourcée) à `TOL` à créer, en 5 points d'essai au moins : pleine lumière (1), pleine ombre (0), deux points de pénombre, un point d'éclipse annulaire ; mêmes points derrière un ellipsoïde aplati. (2) **Toutes les paires** : un test par type de paire sur une configuration synthétique (lune sur planète, planète sur lune, lune sur lune, Lune sur Terre, Terre sur Lune, anneaux sur Saturne, Saturne sur anneaux) donne une ombre non nulle ; aucune liste d'exclusion de corps (revue). (3) **Temps de lumière** : positions de la source et de l'occultant retardées selon le modèle de `docs/physics/`, test unitaire à `TOL` à créer. (4) **Cinq captures de référence** (D106), cadrage fixé, date réelle, qualité par défaut : (a) éclipse de Soleil du 2026-08-12 vue de l'espace ; (b) éclipse de Lune du 2026-03-03 ; (c) transit de l'ombre d'Io sur Jupiter ; (d) Saturne et ombres des anneaux ; (e) Pluton–Charon ; instants exacts, et dates de (c) à (e), fixés en spec 004 par l'astrophysicist ; chacune validée par l'owner, puis test de différence d'image automatisé sur la machine de référence (seuil fixé par qa-engineer, comme EF-13). (5) **Lune cuivrée** : sur (b), au maximum de la totalité, disque lunaire non noir, luminance moyenne > 0 et moyennes des canaux R > G > B `[proposition PO]`. (6) **Ombre de la Lune dans l'atmosphère** : sur (a), luminance moyenne de l'atmosphère dans l'ombre inférieure à celle de l'atmosphère hors de l'ombre `[proposition PO]`. (7) Aucune vue d'éclipse prédéfinie (revue de l'interface). (8) ENF-01 tenue, ombres actives, sur la scène de référence E1.2 ; coût GPU des ombres mesuré et consigné (risque R31). | D, T, M, R |
| EF-43 | E1.1 | Nouvelle `[proposition PO]` | Fond de ciel : étoiles réelles d'un catalogue à licence vérifiée (catalogue et magnitude limite fixés en spec), placées à leur position catalogue dans le repère multi-échelles (ENF-21), pas une image de fond. | Pour 20 étoiles brillantes tirées du catalogue, la direction affichée depuis la Terre égale la direction catalogue à ≤ 1 pixel à 1080p, champ de 60° `[proposition PO]` ; chaque étoile sélectionnable affiche sa source (EF-44). | T, R |

### Temps

| ID | Étape | Statut | Exigence | Critère vérifiable | Vérif. |
|---|---|---|---|---|---|
| EF-05 | E1.1 | Conservée | Pause / reprise. | En pause, l'état (positions, vitesses, temps TDB) ne change pas pendant 10 s réelles. | T |
| EF-06 | E1.1 | Conservée | Vitesse du temps réglable de 1 s/s à ≥ 1 an simulé/s, sens avant. | Aux bornes 1 s/s et 1 an/s, le temps simulé écoulé pendant 10 s réelles est à ±5 % de la consigne sur machine de référence. | M, T |
| EF-07 | E1.1 | Conservée | Saut à une date choisie (saisie UTC, conversion en TDB). | Date valide → temps simulé affiché égal à cette date ; date hors plage (1976-01-01 00:00 TDB ≤ t ≤ 2076-12-31 00:00 TDB) refusée avec un message. | T |
| EF-08 | E1.1 | Adaptée | Retour arrière par snapshots. | Après retour à un snapshot S, l'état est bit-identique à l'état enregistré en S. Politique des snapshots (fréquence, plafond mémoire) redéfinie par le solution-architect pour le natif, dans le budget ENF-04. | T |

### Caméra, affichage, rendu

| ID | Étape | Statut | Exigence | Critère vérifiable | Vérif. |
|---|---|---|---|---|---|
| EF-09 | E1.1 | Conservée | Caméra en orbite autour d'un point + suivi d'un corps. | En suivi, la distance caméra–corps reste constante (±1 %) pendant 60 s simulées à 1 an/s. | T |
| EF-09b | E1.1 | Adaptée | Navigation libre (D17) : rotation, déplacement latéral, zoom continu logarithmique depuis l'altitude minimale (D39 : 400 km pour la Terre, 0,1 rayon pour les autres corps) jusqu'à **10⁵ au** du Soleil `[proposition PO]` (le système solaire vu comme un point du fond de ciel). La caméra ne traverse jamais un corps. | Test automatisé : de 400 km au-dessus de la Terre (et 0,1 rayon au-dessus d'un autre corps) à 10⁵ au puis retour, sans saut, sans passage dans un corps, tremblement ≤ 0,5 px (ENF-21) ; ENF-01 tenue pendant la manœuvre. | T, M |
| EF-10 | E1.1 | Adaptée | Sélection d'un corps au clic ; panneau : nom, masse, rayon, vitesse héliocentrique, distance au Soleil, provenance de chaque valeur (EF-44). | Clic sur un corps ou son marqueur → corps sélectionné, panneau avec valeurs et unités. | T |
| EF-10b | E1.1 | Conservée | Recherche et vol vers un objet (D17) : champ de recherche FR et EN, autocomplétion, insensible à la casse et aux accents ; vol animé (dézoom si proche, traversée, zoom avec cible à ~⅓ de la hauteur d'écran, puis suivi EF-09) ; durée logarithmique en distance bornée entre 2 et 6 s ; vitesse continue ; interruptible ; contourne les corps. | Taper « Saturne » (puis « Saturn ») depuis un zoom sur la Terre → Saturne centrée et suivie ; durée dans les bornes ; profil de vitesse échantillonné sans discontinuité ; une entrée souris pendant le vol l'interrompt. | T, D |
| EF-11 | E1.1 | Conservée | Marqueurs pour les objets trop petits à l'écran. | Tout corps de EF-02 de diamètre apparent < 2 px reste visible via un marqueur cliquable. | T |
| EF-12 | E1.1 | Conservée | Bascule échelle réelle / agrandie, réelle par défaut, affichage seulement. | Au lancement, échelle réelle ; la bascule ne modifie aucun état physique (positions bit-identiques avant/après). | T |
| EF-13 | E1.1 | Adaptée | Rendu photoréaliste natif : textures réelles (Solar System Scope, CC BY 4.0), atmosphère par diffusion (Terre), anneaux de Saturne, HDR + bloom (D15). Ombres / éclipses : EF-04b. | Chaque effet présent sur une capture de référence validée par l'owner ; test visuel automatisé par capture du rendu natif sur la machine de référence contre cette capture (seuil de différence fixé par qa-engineer). | D, T |

### Système d'événements (commun)

| ID | Étape | Statut | Exigence | Critère vérifiable | Vérif. |
|---|---|---|---|---|---|
| EF-14 | E1.1 | Conservée | Tout événement est immédiat ou planifié à un instant TDB précis ; il s'applique exactement à cet instant. | Événement planifié à t_e → l'état juste avant application est celui intégré jusqu'à t_e exactement, quelle que soit la vitesse du temps. | T |
| EF-15 | E1.1 | Conservée | Annuler un événement (restauration par snapshot). | Après annulation, l'état est bit-identique à celui obtenu sans l'événement, au même instant simulé. | T |

Extensibilité : ENF-09.

### Événement 1 : modifier les paramètres d'un corps

| ID | Étape | Statut | Exigence | Critère vérifiable | Vérif. |
|---|---|---|---|---|---|
| EF-16 | E1.1 | Conservée | **Liste fermée E1** des paramètres modifiables, pour tout corps (Soleil inclus) : masse, rayon, position (vecteur), vitesse (vecteur). | L'UI propose exactement ces 4 paramètres, en unité SI affichée ; valeur invalide (masse ≤ 0, rayon ≤ 0, non numérique) refusée avec message. | T |
| EF-17 | E1.1 | Conservée | Après changement de masse, rayon selon la règle choisie : densité constante (défaut hors étoiles, Q4) ou rayon constant ; relation stellaire pour une étoile (EF-18). | Densité constante : rayon ∝ masse^(1/3) à `TOL-27` ; rayon constant : inchangé ; planète sans choix explicite → densité constante. | T |
| EF-18 | E1.1 | Conservée | Étoile : changer la masse met à jour instantanément rayon, luminosité, température / couleur via [etoiles.md](../physics/etoiles.md) (Eker et al. 2018) ; Soleil ancré sur les valeurs nominales IAU. | 3 masses de test : valeurs = formules à `TOL-28` ; Soleil : masse modifiée puis remise → L, R, T nominaux IAU (`TOL-28`). | T, R |
| EF-19 | E1.1 | Conservée | Avertissement « hors domaine » quand une masse sort du domaine de la relation. | Domaine 0,179 à 31 M☉ ([etoiles.md](../physics/etoiles.md#domaines-de-validité-et-avertissements-ef-19)) ; hors bornes → avertissement ≤ 1 s, valeurs marquées « extrapolées » (provenance « spéculatif » avec motif, ADR-0012, EF-44), simulation non bloquée. | T |

### Événement 2 : supprimer un corps

| ID | Étape | Statut | Exigence | Critère vérifiable | Vérif. |
|---|---|---|---|---|---|
| EF-20 | E1.1 | Conservée | Supprimer un corps (massif ou masse-test) à un instant donné. | Corps ni rendu ni sélectionnable ; trajectoire des autres égale à celle d'une simulation lancée sans lui depuis l'état au même instant. | T |

### Événement 3 : faire apparaître un corps

| ID | Étape | Statut | Exigence | Critère vérifiable | Vérif. |
|---|---|---|---|---|---|
| EF-21 | E1.1 | Conservée | Types : météore, astéroïde, planète, étoile, masse et rayon saisis (préréglages par type `[proposition PO]`). L'emplacement d'apparition (« spawn », D25) est donné par EF-22 ou EF-23 en E1 ; orbite et système au choix en E2 / E3. | Chaque type peut être créé ; météore / astéroïde masse-test sous 10¹⁶ kg, massif au-dessus. | T |
| EF-22 | E1.1 | Conservée | Trajectoire libre : position et vitesse saisies (ICRF barycentrique, ou relatif à un corps). | Le corps créé a exactement l'état saisi (changement de repère : `TOL-29`). | T |
| EF-23 | E1.1 | Conservée | Trajectoire visée : choix d'un corps cible, calcul de l'état initial menant à l'impact. | 20 tirs visés de test (Lune, Terre, Mars, Jupiter) : 100 % de collisions avec la cible ; `TOL-24`. | T |

### Événement 4 : impacts et conséquences

| ID | Étape | Statut | Exigence | Critère vérifiable | Vérif. |
|---|---|---|---|---|---|
| EF-24 | E1.1 | Conservée | Détection de collision continue, indépendante de la vitesse du temps. | Météore à 20 km/s visant la Lune, 1 an/s : collision détectée dans 100 % de 100 tirs. | T |
| EF-25 | E1.1 | Conservée | Collision = fusion parfaite, masse et quantité de mouvement conservées. | `|ΔM|/M_total` et `|ΔP| / Σ|m_i v_i|` ≤ `TOL-21`. | T |
| EF-26 | E1.1 | Conservée | Bilan d'énergie de l'impact (J et équivalent TNT). | ½ μ v_rel² à `TOL-22` ; facteur TNT sourcé (NIST SP 811). | T |
| EF-27 | E1.1 | Conservée | Cratère par loi d'échelle (Collins, Melosh & Marcus 2005, [impacts.md](../physics/impacts.md#cratère-ef-27)) ; entrée atmosphérique non modélisée, mention affichée pour Terre, Vénus, Mars. | Table 6 de la publication à `TOL-25` ; mention « atmosphère non modélisée » (FR) / équivalent EN présente. | T, R |
| EF-28 | E1.1 | Conservée | Régime de collision (Leinhardt & Stewart 2012) affiché « régime estimé, non simulé » ; la dynamique fusionne toujours. | `TOL-32` à `TOL-34` ; cas A, B, C, C' d'impacts.md à `TOL-26` ; libellé présent (FR/EN). | T, R |
| EF-29 | E1.1 | Conservée | Débris indicatifs affichés comme « estimation ». | Tout affichage de débris porte « estimation » / « estimate » (provenance « estimé », EF-44). | T |
| EF-29b | E1.1 | Conservée | Avertissement « rupture par marée non simulée » sous la limite de Roche fluide (Q7, [impacts.md](../physics/impacts.md#limite-de-roche-ef-29b)), intégré au rapport d'impact si un impact suit. | Sous `a_fluide` sans impact → avertissement une fois par entrée ; au-dessus → aucun ; franchissement puis impact → pas d'alerte avant le contact, mention dans le rapport. | T |
| EF-45 | E1.2 | Nouvelle (D107, 2026-11-23) | **Conséquences propres aux lunes** : une notification quand une lune devient non liée à sa planète ou percute un corps. Les notifications répétées sont regroupées comme les avertissements de marée (D75) : une ligne par lune et par type, compteur, date du dernier cas. Critère « non liée » : défini par l'astrophysicist dans `docs/physics/`. Rapport de système complet : différé en E2. | (1) Lune d'essai (Europe) dont la vitesse planétocentrique est portée au-dessus du seuil de libération (EF-16), à 1 an/s : une notification « lune non liée » ≤ 1 s réelle après le franchissement du critère `[proposition PO]` ; vitesse portée juste sous le seuil : aucune notification sur 10 ans simulés. (2) Lune percutée par un corps, ou tirée sur sa planète : une notification de collision, en plus du rapport d'impact (EF-26 à EF-29b). (3) Franchissements répétés pour une même lune : une seule ligne, compteur et date du dernier cas justes. (4) Libellés FR et EN (EF-33). | T |
| EF-30 | E1.1 | Adaptée (D83, 2026-11-15) | Démo : météore sur la Lune. Une **partie de démo** livrée (EF-31b ; fichier généré au packaging, hors git, ADR-0027 point 11) est chargée, puis le météore est tiré **en direct** par le directeur de démonstration, comme le ferait un joueur. | Après le seul clic « Démo », sans autre intervention : chargement de la partie → tir → apparition → impact → bilan (énergie, cratère, régime). Vidéo archivée : jointe à une release GitHub, hors git, empreinte SHA-256 versionnée (D84). | D, T |

### Sauvegarde, langue, crédits, provenance

| ID | Étape | Statut | Exigence | Critère vérifiable | Vérif. |
|---|---|---|---|---|---|
| EF-31 | E1.1 | Adaptée | Export d'un scénario (état initial, T0, événements, réglages, objets créés, graine et version des générateurs) dans un format versionné (ADR). | Export → import → simulation sur la même durée : état final bit-identique (même machine, même binaire). | T |
| EF-31b | E1.1 | Nouvelle (D82, 2026-11-15) | Partie instantanée, en plus du scénario rejouable (EF-31) : enregistrer l'univers tel qu'il est (état de tous les corps et des masses-tests, objets créés ou modifiés, provenance, date, réglages du temps, caméra) dans un format versionné (ADR-0027), puis le recharger sans rejeu. Fichier choisi par la boîte de dialogue native de Windows (D85). Après le chargement, l'instant chargé devient l'ancre : pas de retour arrière avant lui ; les événements passés restent visibles (journal, badges EF-44) mais ne sont plus annulables ; les suivants se créent en direct. Limite propre de 32 Mo (la limite de 5 Mo d'EF-32 reste celle des scénarios). | (1) Enregistrer à t, charger, avancer de Δ ≥ 1 an : hachage D7 égal à celui de la simulation non interrompue à chaque année, y compris avec des événements créés après le chargement (même binaire, 1 et 6 fils). (2) Enregistrer → charger → enregistrer : les deux fichiers sont identiques octet pour octet. (3) Avec le jeu complet de 10⁴ masses-tests : fichier ≤ 32 Mo, chargement ≤ 2 s sur la machine de référence (de la commande à la notice). (4) Fichier invalide, version inconnue ou > 32 Mo : refus avec message, état courant intact. (5) Annuler un événement antérieur au chargement : refus avec message ; un événement planifié reste annulable. (6) Retour arrière demandé jusqu'à une date antérieure à l'instant chargé : la simulation s'arrête à cet instant, jamais avant (ADR-0027 point 10). | T |
| EF-32 | E1.1 | Conservée | Import d'un scénario, validé par schéma versionné. | Fichier invalide, version inconnue ou > 5 Mo → refus avec message, état courant intact. | T |
| EF-46 | E1.2 | Nouvelle (D108, 2026-11-23) | Les parties (EF-31b) et scénarios (EF-31) antérieurs aux lunes sont **refusés au chargement** avec un message clair (« fichier antérieur aux lunes »), **sans migration**. La partie de démo du météore (EF-30) et `data/scenarios/demo-meteor-moon.pandora.json` sont régénérés pour E1.2, avec leurs empreintes `data_digests` (m2, orchestrateur, 2026-11-23). | (1) Chaque fichier E1.1 de référence (une partie instantanée, un scénario, l'ancienne partie de démo, gardés comme jeux de test) → refus, message FR « fichier antérieur aux lunes » et équivalent EN, état courant intact, aucun plantage. (2) Avec les fichiers régénérés, les critères d'EF-30, EF-31, EF-31b (dont (3) : ≤ 32 Mo, chargement ≤ 2 s) et EF-32 sont rejoués et tenus sur la scène E1.2 (25 corps massifs). (3) Un fichier E1.2 porte une version de format distincte ; il n'est jamais refusé comme antérieur aux lunes (test). | T |
| EF-33 | E1.1 | Conservée | Interface en anglais (défaut) et français, bascule à chaud (D09). | 100 % des chaînes UI ont une clé dans les deux langues (contrôle automatique) ; défaut EN. | T |
| EF-34 | E1.1 | Conservée | Écran crédits : tous les assets et données, avec auteur, source, licence, lien. | Contenu égal à `assets/LICENSES.md` (contrôle automatique) ; accessible en ≤ 2 clics. | T |
| EF-34b | E1.1 | Adaptée | Au lancement, si aucun GPU compatible avec l'API graphique retenue (ADR) n'est disponible, ou si le pilote est trop ancien, l'application l'affiche avec la marche à suivre (mise à jour du pilote), FR/EN, au lieu de planter. | Lancement forcé sans adaptateur compatible (option de test) → message affiché, sortie propre (code non nul, aucun crash) ; machine de référence → aucun message. | T |
| EF-44 | E1.1 | Nouvelle | Provenance et fidélité affichées : chaque objet et chaque valeur du panneau (EF-10) porte un badge de provenance (réel + source, dérivé + modèle, généré + graine, créé, modifié + événement, estimé, spéculatif) ; chaque région affiche son niveau de fidélité de simulation (ENF-22). | Masse de la Terre au lancement → « réel », source consultable ; après EF-16 → « modifié (événement n) », valeur d'origine et source consultables ; débris → « estimé » ; corps apparu → « créé » ; 100 % des valeurs du panneau ont un badge (contrôle automatique) ; FR/EN. | T |

### Étapes ultérieures (exigences existantes réaffectées)

| ID | Étape | Statut | Exigence | Critère vérifiable | Vérif. |
|---|---|---|---|---|---|
| EF-35 | E2 | Déplacée (ex-R2) | Modèle stellaire poussé : évolution de l'étoile dans le temps. | À spécifier en E2 (sources et tolérances : astrophysicist). | T, R |
| EF-36 | E2 | Déplacée (ex-R2) | Vent stellaire (perte de masse) et effets orbitaux. | À spécifier en E2. | T |
| EF-37 | E2 | Déplacée (ex-R2) | Effets sur les planètes, ex. température d'équilibre recalculée. | À spécifier en E2. | T |
| EF-38 | E2 | Déplacée (ex-R2) | Objets interstellaires réels : ʻOumuamua, Borisov. | À spécifier en E2. | T |
| EF-39 | E2 | Déplacée (ex-R2) | Objets interstellaires inventés. | À spécifier en E2. | T |
| EF-40 | E3 | Déplacée (ex-R3+) | Étoiles proches (catalogue réel). | À spécifier en E3. | — |
| EF-41 | E3 | Déplacée (ex-R3+) | Exoplanètes (catalogue réel). | À spécifier en E3. | — |
| EF-42 | — | Caduque | Lien partageable d'un scénario (web). | Sans objet : le fichier de scénario (EF-31) suffit. | — |

---

## Exigences non fonctionnelles

### Performance (machine de référence)

| ID | Étape | Statut | Exigence | Critère vérifiable | Vérif. |
|---|---|---|---|---|---|
| ENF-01 | E1.1 | Adaptée | 60 fps en 1080p sur la machine de référence (D18), qualité par défaut. | Scène de référence E1, 1 an/s, capture 60 s : fps médian ≥ 60 ; 99ᵉ centile du temps de frame ≤ 25 ms `[proposition PO]`. Cibles des étapes 3 à 5 : question owner Q-B. | M |
| ENF-02 | — | Caduque | 30 fps sur portable iGPU. | Sans objet (C-01). | — |
| ENF-03 | E1.1 | Adaptée | Démarrage rapide. | Du lancement de l'exécutable à la première frame interactive, SSD, médiane de 5 essais : ≤ 5 s `[proposition PO]`. | M |
| ENF-04 | E1.1 | Adaptée | Budget mémoire. | Pic mesuré sur la scène de référence E1 pendant 60 s : VRAM ≤ 4 Go et RAM du processus ≤ 4 Go `[proposition PO]`. Budgets des étapes suivantes fixés dans leur spec (disque : question owner Q-C). | M |
| ENF-05 | E1.1 | Conservée | Débit physique ≥ 1 an simulé par seconde réelle sur la scène de référence, sans dégrader ENF-01 ni ENF-06. | Mesure instrumentée sur machine de référence, simultanée à ENF-01. | M |
| ENF-20 | E1.1 | Adaptée | La physique ne bloque pas le rendu ni l'interface (calcul sur un ou plusieurs fils distincts du fil de rendu). | Pendant 60 s à 1 an/s, aucune frame > 25 ms imputable à la physique (profilage). | M |
| ENF-26 | E1.1 | Nouvelle `[proposition PO]` | Marge de l'architecture : scène de charge mesurée. | Scène de charge (300 massifs + 10⁴ masses-tests) : fps médian et débit physique mesurés et consignés ; objectif ≥ 60 fps et ≥ 1 an/s ; non bloquant pour le jalon E1.1, un écart est présenté à l'owner. | M |

### Exactitude physique

| ID | Étape | Statut | Exigence | Critère vérifiable | Vérif. |
|---|---|---|---|---|---|
| ENF-06 | E1.1 ; lunes E1.2 | Adaptée (D103, 2026-11-23) | Précision vs JPL Horizons, étendue aux lunes en E1.2. | (1) Écart de position de chaque corps de EF-02 hors lunes à T0+1, +10, +100 ans, protocole de [validation.md](../physics/validation.md#banc-de-précision-contre-horizons-enf-06) : ≤ `TOL-01` à `TOL-06`, toujours mesurés sur les **barycentres de système** (planète + lunes simulées) ; le centre de chaque planète se teste par son **décalage planétocentrique** contre Horizons, à `TOL` à créer (m1, orchestrateur, 2026-11-23). (2) **Lunes** (E1.2) : écart de position planétocentrique de chaque lune d'EF-04 contre Horizons à T0+1 et +10 ans ≤ une tolérance par lune, en km, traduite par l'astrophysicist dans la spec 004 depuis la cible en temps de D103 (éclipses Terre–Lune ±1 min, transits galiléens ±2 min, 10 ans après T0) ; **valeurs à fixer au banc**. (3) L'écart dû au schéma en sous-systèmes (D100 : 3,6 km à 10 ans pour Jupiter contre l'intégration d'un bloc) est mesuré au banc et compris dans ces tolérances. | M, T |
| ENF-07 | E1.1 | Conservée | Dérive bornée de l'énergie et du moment cinétique (sans événement). | [validation.md § Conservation](../physics/validation.md#conservation-enf-07), 100 ans : (a) 1PN désactivé : `TOL-10` à `TOL-13` ; (b) 1PN activé : `TOL-14`. CI : 10 ans Newton pur, `TOL-15`. | M, T |
| ENF-08 | E1.1 | Adaptée | Déterminisme : mêmes scénario + entrées → même résultat. | Deux exécutions, même machine, **même binaire** : état bit-identique après 10 ans simulés avec événements. | T |
| ENF-11 | E1.1 | Adaptée | Unités et repères : SI en float64, temps TDB, repère ICRF barycentrique pour le système solaire, rattaché au repère multi-échelles (ENF-21) ; conversion UTC → TDB correcte. | Revue des types ; UTC → TDB vs Horizons sur 10 dates, ≤ `TOL-30`. | R, T |
| ENF-12 | E1.1 | Conservée | Toute constante ou donnée initiale cite sa source. | Contrôle automatique : champ source non vide pour chaque entrée de données ; revue de `docs/physics/`. | T, R |
| ENF-15 | E1.1 | Adaptée | Validation hors ligne contre REBOUND (oracle), jamais embarqué. | Rapport de comparaison archivé par étape (`TOL-20`) ; aucune dépendance GPL dans le binaire (audit de licences). | R, T |

### Architecture transverse (pensée pour l'univers, D24)

| ID | Étape | Statut | Exigence | Critère vérifiable | Vérif. |
|---|---|---|---|---|---|
| ENF-09 | E1.1 | Adaptée | **Système d'événements extensible** (D04), applicable à toute catégorie d'objet (réel, créé, généré) et à tout niveau de fidélité. | Un événement factice ajouté en créant un module et en l'enregistrant, avec 0 ligne modifiée dans le noyau (ordonnanceur, intégrateur, snapshots) — preuve par diff ; ce même événement s'applique par le même chemin à un corps réel et à un corps créé. | T, R |
| ENF-10 | E1.1 | Conservée | Intégrateur derrière une interface commune (IAS15 par défaut, Rein & Spiegel 2015). | Un second intégrateur de test se branche sans modifier le reste du code. | T, R |
| ENF-21 | E1.1 | Nouvelle | **Coordonnées multi-échelles** : tout objet est positionnable dans un volume de 10²⁷ m de côté, avec une précision locale adaptée du millimètre à la surface ; le système solaire est placé dans ce repère (position galactique du Soleil sourcée par l'astrophysicist). | Scène synthétique : deux objets distants de 10 km, placés successivement à 0, 10²¹ m et 10²⁶ m de l'origine → distance relative exacte à ≤ 1 mm ; caméra fixe à 1 m d'un objet de 1 m placé à 10²⁶ m → tremblement ≤ 0,5 px sur 60 s ; aucun Z-fighting entre deux surfaces séparées de 1 m vues à 10 m. | T, M |
| ENF-22 | E1.1 | Nouvelle | **Simulation multi-niveaux de fidélité** : chaque région (système, groupe d'objets) a un niveau (au minimum : N-corps, orbites analytiques, figé), changeable à l'exécution ; le niveau est une donnée affichée (EF-44). | Système fictif de test à 1 pc en niveau « orbites analytiques » pendant que le système solaire est en N-corps : trajectoires du système solaire bit-identiques avec ou sans lui ; passage du système fictif d'analytique à N-corps : discontinuité de position ≤ 1 m `[proposition PO]` ; niveau affiché pour chaque région. | T |
| ENF-23 | E1.1 | Nouvelle | **Procédural déterministe** : tout objet généré est une fonction pure de (graine de l'univers, identifiant de l'objet ou de la cellule, version du générateur) ; ordre de visite indifférent ; version enregistrée dans les sauvegardes. | Générateur de test : 10⁴ objets générés dans deux ordres de visite différents → paramètres bit-identiques ; deux lancements → bit-identiques ; sauvegarde d'une version de générateur différente → avertissement affiché à l'import, jamais de substitution silencieuse. | T |
| ENF-24 | E1.1 | Nouvelle | **Provenance dans le modèle de données** : chaque objet et chaque grandeur physique portent une provenance (réel + source, dérivé + modèle et entrées, généré + graine et version, créé, modifié + événement, estimé, spéculatif) ; la valeur d'origine d'une grandeur modifiée reste consultable. | Contrôle automatique : 100 % des objets et grandeurs de la scène de référence ont une provenance non vide ; après une modification EF-16 puis annulation EF-15, provenance et valeur d'origine restaurées. | T, R |
| ENF-25 | E1.1 | Nouvelle | **Modèle d'objets extensible** : une nouvelle catégorie d'objet (ex. galaxie, terrain, biosphère) s'ajoute par un module, sans modifier le noyau. | Catégorie factice ajoutée avec 0 ligne modifiée dans le noyau (diff) ; elle est sauvegardée, rechargée, sélectionnable et soumise aux événements (ENF-09). | T, R |

### Qualité, plateforme, contraintes projet

| ID | Étape | Statut | Exigence | Critère vérifiable | Vérif. |
|---|---|---|---|---|---|
| ENF-13 | E1.1 | Conservée | Aucun appel réseau à l'exécution (données embarquées). | Réseau coupé : application pleinement fonctionnelle ; aucune requête réseau émise (capture du trafic). | T |
| ENF-14 | E1.1 | Conservée | Assets et données libres uniquement, licence consignée dans `assets/LICENSES.md` avant ajout. | Contrôle CI : tout fichier d'asset ou de données a une entrée dans `LICENSES.md`. | T |
| ENF-16 | E1.1 | Adaptée | Coût 0 € : outils, dépendances et données gratuits ; aucun service payant ni hébergement requis ; code privé (D13). | Revue des dépendances et de la chaîne de build. | R |
| ENF-17 | E1.1 | Adaptée | Mode strict du langage retenu (ADR) : avertissements du compilateur traités comme erreurs, analyse statique sans erreur ; couverture de tests ≥ 80 % sur noyau physique, événements, coordonnées multi-échelles et procédural. | Rapport de compilation et de couverture en CI. | T |
| ENF-18 | E1.1 | Adaptée | Plateforme supportée : Windows 11 x64 sur la machine de référence (Q11). | Suite de tests verte et démo EF-30 jouée sur la machine de référence. | T, D |
| ENF-19 | E1.1 | Conservée | Import sûr : un fichier de scénario ne peut exécuter aucun code ni bloquer l'application. | Fichiers malformés, géants, à valeurs extrêmes (NaN, Infinity) → refus propre (fuzz). | T |

---

## Étapes 2 à 5 : objectifs (exigences à créer dans la spec de chaque étape)

IDs attribués à partir du prochain numéro libre. Jalons : [perimetre.md](perimetre.md#feuille-de-route).

| Étape | Objectifs U | Exigences existantes | Thèmes d'exigences à créer |
|---|---|---|---|
| E2 | U-05, U-06, U-07, U-10 | EF-35 à EF-39 | Liste fermée des paramètres de création (planète, étoile) ; apparition sur orbite / position / système existant ; cohérence physique et traitement hors domaine (Q-A) ; aspect vu de l'orbite généré depuis les paramètres ; rupture par marée (Q7) |
| E3 | U-02, U-03, U-07 | EF-40, EF-41 | Catalogues réels (étoiles, exoplanètes, galaxies) ; génération procédurale de la Voie lactée et des galaxies ; vol continu à toutes les échelles ; recherche universelle ; temps accéléré par niveaux de fidélité ; budgets fps et disque (Q-B, Q-C) |
| E4 | U-08, U-03, U-01 | — | Relief réel et procédural ; atmosphère au sol, nuages, océans ; modèle climatique publié ; entrée atmosphérique ; conséquences au sol des événements |
| E5 | U-09, U-04, U-10 | — | Critères d'habitabilité publiés ; biosphère ; évolution ; civilisations ; réaction aux événements ; étiquetage « modèle spéculatif » ; niveau de simulation (Q-D) |

## Synthèse

| Statut | EF | ENF |
|---|---|---|
| Conservée | 28 : EF-03, EF-05 à EF-07, EF-09, EF-10b, EF-11, EF-12, EF-14 à EF-29, EF-29b, EF-32 à EF-34 | 7 : ENF-05, ENF-07, ENF-10, ENF-12, ENF-13, ENF-14, ENF-19 |
| Adaptée | 9 : EF-01, EF-02, EF-08, EF-09b, EF-10, EF-13, EF-30, EF-31, EF-34b | 12 : ENF-01, ENF-03, ENF-04, ENF-06, ENF-08, ENF-09, ENF-11, ENF-15, ENF-16, ENF-17, ENF-18, ENF-20 |
| Déplacée | 9 : EF-04, EF-04b (E1.2) ; EF-35 à EF-39 (E2) ; EF-40, EF-41 (E3) | — |
| Nouvelle | 5 : EF-31b, EF-43, EF-44, EF-45, EF-46 | 6 : ENF-21 à ENF-26 |
| Caduque | 1 : EF-42 | 1 : ENF-02 |

Par étape (colonne « Étape ») : **E1.1** 39 EF + 25 ENF ; **E1.2** 5 EF (EF-02, EF-04, EF-04b, EF-45, EF-46) ; **E2** 5 EF ; **E3** 2 EF ; caduques 2 (EF-42, ENF-02). Total : 52 EF, 26 ENF. ENF-06 est comptée en E1.1 et étendue aux lunes en E1.2 ; ENF-01, ENF-04, ENF-05 et ENF-20 se mesurent sur la scène E1.2 à partir d'E1.2.
