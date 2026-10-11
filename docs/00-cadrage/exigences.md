# Exigences — Pandora

_Version : 2026-10-11. Référence pour toutes les specs. Décisions sources : [decisions-owner.md](decisions-owner.md)._

## Conventions

| Élément | Signification |
|---|---|
| `EF-xx` / `ENF-xx` | Exigence fonctionnelle / non fonctionnelle. Un ID n'est jamais réutilisé. |
| Release | `R1`, `R1.1`, `R2`, `R3+`, `Plus tard` (non planifié) — voir [perimetre.md](perimetre.md) |
| Vérif. | **T** test automatisé (Vitest / Playwright) · **M** mesure instrumentée · **R** revue (code, doc ou données) · **D** démonstration jouée et enregistrée |
| `[proposition PO]` | Ajout du product owner, non demandé explicitement par l'owner ; validé par l'orchestrateur le 2026-10-11 (révisable en spec) |
| « à mesurer » / « à fixer » | Valeur non encore établie ; fixée par l'agent indiqué, consignée dans `docs/physics/` avant la recette |

Machines de référence : **GPU milieu de gamme** = GTX 1660 ou RTX 3050, écran 1920×1080 ; **iGPU** = portable récent à GPU intégré (Intel Iris Xe par défaut, ou l'iGPU d'un portable de l'owner ; Q2).
Scène de référence R1 : tous les corps de EF-02 + 10⁴ masses-tests (EF-03) + atmosphère terrestre affichée.

---

## Exigences fonctionnelles

### Données initiales et corps

| ID | Rel. | Exigence | Critère vérifiable | Vérif. |
|---|---|---|---|---|
| EF-01 | R1 | L'état initial est le système solaire réel à une date T0, à partir de vecteurs d'état JPL Horizons pré-calculés au build (JSON versionné, source citée), sans appel réseau à l'exécution. | Étant donné T0 disponible, quand la simulation démarre, alors position et vitesse de chaque corps sont identiques (écart 0, même float64) aux valeurs du JSON, et le JSON porte la source (Horizons, DE440, date d'extraction). Plage de T0 : grille journalière sur environ un siècle autour d'aujourd'hui, bornes exactes fixées par l'astrophysicist (Q1). | T |
| EF-02 | R1 | Corps massifs simulés : Soleil, Mercure, Vénus, Terre, Mars, Jupiter, Saturne, Uranus, Neptune, Pluton, Cérès, Vesta, Pallas, Lune. | Les 14 corps sont présents, massifs (interagissent gravitationnellement), avec masse et rayon sourcés. | T, R |
| EF-03 | R1 | Astéroïdes et comètes représentés comme masses-tests (subissent la gravité, n'en exercent pas). | Étant donné une masse-test, quand on change sa masse ou qu'on la supprime, alors la trajectoire des 14 corps massifs est bit-identique à celle sans la masse-test. | T |
| EF-04 | R1.1 | Lunes majeures (Galiléennes, Titan, Triton, liste exacte à fixer en spec) + aplatissement J2 des planètes concernées. | À spécifier en R1.1 ; tolérance de précision par lune à fixer après banc d'essai (astrophysicist). | T, M |
| EF-04b | R1.1 | Ombres et éclipses entre corps (décision owner D15). | Capture de référence d'une éclipse réelle (date issue des éphémérides) validée par l'owner ; budget ENF-01 tenu. | D, T, M |

### Temps

| ID | Rel. | Exigence | Critère vérifiable | Vérif. |
|---|---|---|---|---|
| EF-05 | R1 | Pause / reprise. | En pause, l'état (positions, vitesses, temps TDB) ne change pas pendant 10 s réelles. | T |
| EF-06 | R1 | Vitesse du temps réglable de 1 s/s à ≥ 1 an simulé/s, sens avant. | Aux bornes 1 s/s et 1 an/s, le temps simulé écoulé pendant 10 s réelles est à ±5 % de la consigne (tolérance [proposition PO]) sur machine de référence. | M, T |
| EF-07 | R1 | Saut à une date choisie (saisie UTC, conversion en TDB). | Quand l'utilisateur saisit une date valide, alors le temps simulé affiché correspond à cette date ; une date hors plage autorisée est refusée avec un message. | T |
| EF-08 | R1 | Retour arrière par snapshots. | Après retour à un snapshot S, l'état est bit-identique à l'état enregistré en S. Intervalle des snapshots : à fixer (solution-architect). | T |

### Caméra, affichage, rendu

| ID | Rel. | Exigence | Critère vérifiable | Vérif. |
|---|---|---|---|---|
| EF-09 | R1 | Caméra en orbite autour d'un point + suivi d'un corps. | En suivi, la distance caméra–corps reste constante (±1 %) pendant 60 s simulées à 1 an/s. | T |
| EF-09b | R1 | Navigation libre dans le système (demande owner D17) : rotation autour du point visé, déplacement latéral, zoom continu (molette, pincement, clavier) d'environ 2 rayons au-dessus de la surface d'un corps jusqu'à une vue d'ensemble englobant l'orbite de Pluton. Vitesse de zoom proportionnelle à la distance (zoom logarithmique). La caméra ne traverse jamais un corps. | E2E : de la surface de la Terre à la vue d'ensemble puis retour, à la molette, sans saut ni passage à l'intérieur d'un corps ; ENF-01 tenu pendant la manœuvre. | T, M |
| EF-10 | R1 | Sélection d'un corps au clic. `[proposition PO]` : panneau affichant nom, masse, rayon, vitesse héliocentrique, distance au Soleil. | Clic sur un corps ou son marqueur → le corps est sélectionné et le panneau affiche ses valeurs avec unités. | T (E2E) |
| EF-10b | R1 | Recherche et vol vers un objet (demande owner D17). Champ de recherche par nom (FR et EN, autocomplétion, insensible à la casse et aux accents). Valider lance un vol animé fluide : (1) si la caméra est proche d'un corps, dézoom jusqu'à une distance qui englobe le départ et la cible ; (2) traversée du système ; (3) zoom sur la cible, cadrée à environ un tiers de la hauteur d'écran ; puis suivi de la cible (EF-09). Durée croissante avec la distance, de façon logarithmique, bornée entre 2 et 6 s. Vitesse sans à-coup (courbe d'accélération continue). L'utilisateur peut interrompre le vol à tout moment. La trajectoire de la caméra contourne les corps. | E2E : taper « Saturne » (puis « Saturn ») depuis un zoom sur la Terre → Saturne centrée et suivie à la fin ; durée dans les bornes ; profil de vitesse échantillonné sans discontinuité ; une saisie de souris pendant le vol l'interrompt. | T, D |
| EF-11 | R1 | Labels / marqueurs pour les objets trop petits à l'écran. | Tout corps de EF-02 dont le diamètre apparent < 2 px (seuil [proposition PO]) reste visible via un marqueur cliquable. | T (E2E) |
| EF-12 | R1 | Bascule échelle réelle / agrandie, réelle par défaut. La bascule n'affecte que l'affichage. | Au chargement, échelle réelle ; la bascule ne modifie aucun état physique (positions bit-identiques avant/après). | T |
| EF-13 | R1 | Rendu photoréaliste : textures réelles (Solar System Scope, CC BY 4.0). Liste R1 (décision owner D15) : atmosphère par diffusion (Terre), anneaux de Saturne, HDR + bloom. Ombres / éclipses : EF-04b (R1.1). | Chaque effet retenu est présent sur une capture de référence validée par l'owner ; test visuel Playwright (WebGL, mode headed) contre cette capture. | D, T |

### Système d'événements (commun)

| ID | Rel. | Exigence | Critère vérifiable | Vérif. |
|---|---|---|---|---|
| EF-14 | R1 | Tout événement est immédiat ou planifié à un instant TDB précis ; il s'applique exactement à cet instant. | Événement planifié à t_e → l'état juste avant application est celui intégré jusqu'à t_e exactement (le pas d'intégration s'arrête à t_e), quelle que soit la vitesse du temps. | T |
| EF-15 | R1 | Annuler un événement (restauration par snapshot). | Après annulation, l'état est bit-identique à celui obtenu sans l'événement, au même instant simulé. | T |

Extensibilité du système d'événements : voir ENF-09.

### Événement 1 — Modifier les paramètres d'un corps

| ID | Rel. | Exigence | Critère vérifiable | Vérif. |
|---|---|---|---|---|
| EF-16 | R1 | **Liste fermée R1** des paramètres modifiables, pour tout corps (Soleil inclus) : masse, rayon, position (vecteur), vitesse (vecteur). Aucun autre paramètre en R1. | L'UI propose exactement ces 4 paramètres ; chacun accepte une valeur en unité SI affichée ; une valeur invalide (masse ≤ 0, rayon ≤ 0, non numérique) est refusée avec message. | T |
| EF-17 | R1 | Après changement de masse, le rayon suit une règle au choix de l'utilisateur : densité constante ou rayon constant. Valeur par défaut : densité constante (Q4). | Densité constante : rayon ∝ masse^(1/3), vérifiable à 10⁻¹² relatif près ; rayon constant : rayon inchangé. | T |
| EF-18 | R1 | Pour une étoile, changer la masse met à jour instantanément rayon, luminosité, température / couleur via des relations publiées (sources à citer par astrophysicist dans `docs/physics/`). | Pour 3 masses de test, les valeurs calculées égalent celles des relations publiées citées (écart à fixer par astrophysicist). | T, R |
| EF-19 | R1 | Avertissement « hors domaine » quand une masse sort du domaine de validité de la relation utilisée. | Bornes de validité consignées par astrophysicist ; masse hors bornes → avertissement visible ≤ 1 s, simulation non bloquée. | T (E2E) |

### Événement 2 — Supprimer un corps

| ID | Rel. | Exigence | Critère vérifiable | Vérif. |
|---|---|---|---|---|
| EF-20 | R1 | Supprimer un corps (massif ou masse-test) à un instant donné. | Après suppression, le corps n'est plus rendu ni sélectionnable, et la trajectoire des autres corps est égale à celle d'une simulation lancée sans ce corps à partir de l'état au même instant. | T |

### Événement 3 — Faire apparaître un corps

| ID | Rel. | Exigence | Critère vérifiable | Vérif. |
|---|---|---|---|---|
| EF-21 | R1 | Types : météore, astéroïde, planète, étoile, avec masse et rayon saisis (préréglages par type `[proposition PO]`). | Chaque type peut être créé ; un météore / astéroïde est masse-test ou massif selon un seuil à fixer (solution-architect + astrophysicist). | T |
| EF-22 | R1 | Trajectoire libre : position et vitesse saisies (repère ICRF barycentrique, ou relatif à un corps). | Le corps créé a exactement l'état saisi (après changement de repère, écart ≤ 10⁻⁹ relatif). | T |
| EF-23 | R1 | Trajectoire visée : l'utilisateur choisit un corps cible ; le système calcule l'état initial menant à l'impact. Paramètres d'entrée exacts à fixer en spec. | Pour 20 tirs visés de test (cibles : Lune, Terre, Mars, Jupiter), 100 % produisent une collision avec la cible. | T |

### Événement 4 — Impacts et conséquences

| ID | Rel. | Exigence | Critère vérifiable | Vérif. |
|---|---|---|---|---|
| EF-24 | R1 | Détection de collision continue (entre les pas), indépendante de la vitesse du temps. | Météore à 20 km/s (paramètre de test) visant la Lune, vitesse du temps 1 an/s : collision détectée dans 100 % de 100 tirs. | T |
| EF-25 | R1 | Collision = fusion parfaite : masse et quantité de mouvement conservées. | Erreur relative sur masse totale et quantité de mouvement totale avant/après ≤ 10⁻¹² (tolérance numérique proposée, à confirmer par astrophysicist). | T |
| EF-26 | R1 | Bilan d'énergie de l'impact affiché (énergie cinétique dissipée, en J et en équivalent TNT `[proposition PO]`). | Valeur affichée = ½ μ v_rel² (μ masse réduite) à 10⁻⁹ relatif ; facteur TNT sourcé. | T |
| EF-27 | R1 | Taille de cratère par loi d'échelle publiée (Collins, Melosh & Marcus 2005 — source non relue, à vérifier par astrophysicist). | Pour les cas de test de la publication, diamètre calculé égal à la valeur publiée (écart à fixer). | T, R |
| EF-28 | R1 | Régime de collision (ex. accrétion, érosion) selon Leinhardt & Stewart 2012 (source non relue, à vérifier). | Pour les cas de test de la publication, régime calculé identique. | T, R |
| EF-29 | R1 | Débris indicatifs, affichés explicitement comme « estimation ». | Tout affichage de débris porte la mention « estimation » (FR) / « estimate » (EN). | T (E2E) |
| EF-29b | R1 | Avertissement « rupture par marée non simulée » quand un corps franchit la limite de Roche d'un autre (Q7). | Cas de test : passage sous la limite de Roche (formule et source fixées par l'astrophysicist) → avertissement affiché ; au-dessus → aucun. | T |
| EF-30 | R1 | Démo scénarisée de bout en bout : météore sur la Lune (scénario JSON livré). | Le scénario se joue sans intervention : chargement → apparition → impact → bilan (énergie, cratère, régime) affiché ; enregistrement vidéo archivé. | D, T (E2E) |

### Sauvegarde, langue, crédits

| ID | Rel. | Exigence | Critère vérifiable | Vérif. |
|---|---|---|---|---|
| EF-31 | R1 | Export d'un scénario en JSON (état initial, T0, événements, réglages). | Export → import → simulation sur la même durée : état final bit-identique à l'original (même navigateur, même machine). | T |
| EF-32 | R1 | Import d'un scénario JSON, validé par schéma versionné. | Fichier invalide, version inconnue ou > taille max (à fixer) → refus avec message, état courant intact. | T |
| EF-33 | R1 | Interface en anglais (défaut) et français, bascule à chaud. | 100 % des chaînes UI ont une clé dans les deux langues (contrôle automatique) ; langue par défaut = EN. | T |
| EF-34 | R1 | Écran crédits listant tous les assets et leur licence (CC BY 4.0 : auteur, source, licence, lien). | Contenu égal à `assets/LICENSES.md` (contrôle automatique) ; accessible en ≤ 2 clics depuis l'écran principal. | T (E2E) |

### Releases ultérieures

| ID | Rel. | Exigence | Critère vérifiable | Vérif. |
|---|---|---|---|---|
| EF-35 | R2 | Modèle stellaire poussé : évolution de l'étoile dans le temps après changement de masse. | À spécifier en R2 (sources et tolérances par astrophysicist). | T, R |
| EF-36 | R2 | Vent stellaire (perte de masse) et ses effets orbitaux. | À spécifier en R2. | T |
| EF-37 | R2 | Effets sur les planètes, ex. température d'équilibre recalculée. | À spécifier en R2. | T |
| EF-38 | R2 | Objets interstellaires réels : ʻOumuamua, Borisov. | À spécifier en R2. | T |
| EF-39 | R2 | Objets interstellaires inventés. | À spécifier en R2. | T |
| EF-40 | R3+ | Étoiles proches. | À spécifier. | — |
| EF-41 | R3+ | Exoplanètes. | À spécifier. | — |
| EF-42 | Plus tard | Lien partageable d'un scénario. | À spécifier. | — |

---

## Exigences non fonctionnelles

### Performance (budget)

| ID | Rel. | Exigence | Critère vérifiable | Vérif. |
|---|---|---|---|---|
| ENF-01 | R1 | 60 fps en 1080p sur GPU milieu de gamme. | Scène de référence, 1 an/s, capture 60 s : fps médian ≥ 60 ; `[proposition PO]` 99ᵉ centile du temps de frame ≤ 25 ms. | M |
| ENF-02 | R1 | 30 fps sur portable iGPU récent. | Même protocole : fps médian ≥ 30. | M |
| ENF-03 | R1 | Chargement < 5 s. | De la navigation à la première frame interactive, cache vide, réseau 4G / 20 Mbit/s (Q5) : < 5 s, médiane de 5 essais. | M |
| ENF-04 | R1 | VRAM < 1,5 Go. | Pic de mémoire GPU mesuré sur la scène de référence pendant 60 s : < 1,5 Go. | M |
| ENF-05 | R1 | Débit physique ≥ 1 an simulé par seconde réelle sur la scène de référence, sans dégrader ENF-01 ni ENF-06. | Mesure dans le Web Worker sur machine de référence. | M |
| ENF-20 | R1 | La physique ne bloque pas l'interface (Web Worker). `[proposition PO]` critère chiffré. | Aucune tâche longue > 50 ms sur le thread principal imputable à la physique pendant 60 s à 1 an/s. | M |

### Exactitude physique

| ID | Rel. | Exigence | Critère vérifiable | Vérif. |
|---|---|---|---|---|
| ENF-06 | R1 | Précision vs JPL Horizons. | Écart de position de chaque corps de EF-02 aux vecteurs Horizons à T0+1, +10, +100 ans. **Tolérances à fixer après banc d'essai** (astrophysicist + qa-engineer). Cible indicative : < 1 000 km pour les planètes sur ±10 ans avec Newton + 1PN — à mesurer. | M, T |
| ENF-07 | R1 | Dérive bornée de l'énergie totale et du moment cinétique total (système sans événement). | Dérive relative sur 100 ans simulés ≤ borne à fixer après banc d'essai ; vérifiée en CI sur un scénario court. | M, T |
| ENF-08 | R1 | Déterminisme : mêmes scénario + entrées → même résultat. | Deux exécutions sur la même machine et le même navigateur : état bit-identique après 10 ans simulés avec événements. Portée : même machine et même navigateur en R1 ; inter-navigateurs hors R1 (Q6). | T |
| ENF-11 | R1 | Unités et repères : SI (m, s, kg) en float64, temps TDB, repère ICRF barycentrique ; conversion UTC → TDB correcte. | Revue des types ; conversion UTC → TDB comparée à Horizons sur 10 dates, tolérance à fixer (astrophysicist). | R, T |
| ENF-12 | R1 | Toute constante ou donnée initiale cite sa source (JPL, IAU, NASA, publication). | Contrôle automatique : chaque entrée des fichiers de données a un champ source non vide ; revue de `docs/physics/`. | T, R |
| ENF-15 | R1 | Validation hors ligne contre REBOUND (oracle), jamais embarqué. | Rapport de comparaison REBOUND archivé par release ; aucune dépendance GPL dans le bundle (audit de licences). | R, T |

### Architecture et qualité

| ID | Rel. | Exigence | Critère vérifiable | Vérif. |
|---|---|---|---|---|
| ENF-09 | R1 | **Système d'événements ouvert / extensible** (exigence d'architecture, demande owner). | Un nouveau type d'événement s'ajoute en créant un module et en l'enregistrant, sans modifier le noyau (ordonnanceur, intégrateur, snapshots). Preuve : un événement factice de test ajouté avec 0 ligne modifiée dans le noyau (diff). | T, R |
| ENF-10 | R1 | Intégrateur derrière une interface `Integrator` (IAS15 par défaut, Rein & Spiegel 2015). | Un second intégrateur de test se branche sans modifier le reste du code ; revue. | T, R |
| ENF-17 | R1 | TypeScript strict ; couverture de tests ≥ 80 % sur le noyau physique et le système d'événements. | Rapport de couverture Vitest en CI. | T |
| ENF-18 | R1 | Navigateurs supportés : Chrome et Edge (versions courantes) en R1 (Q6). | Suite E2E Playwright verte sur chaque navigateur retenu. | T |
| ENF-19 | R1 | Import sûr : un fichier JSON ne peut exécuter aucun code ni bloquer l'application. | Fichiers malformés, géants, à valeurs extrêmes (NaN, Infinity) → refus propre (tests de fuzz). | T |

### Contraintes projet

| ID | Rel. | Exigence | Critère vérifiable | Vérif. |
|---|---|---|---|---|
| ENF-13 | R1 | Fonctionnement sans appel réseau à des API tierces à l'exécution (éphémérides embarquées). | Test E2E avec réseau coupé après chargement : application fonctionnelle ; aucune requête hors domaine du site. | T |
| ENF-14 | R1 | Assets libres uniquement, licence vérifiée et consignée dans `assets/LICENSES.md` avant ajout. | Contrôle CI : tout fichier sous `assets/` a une entrée dans `LICENSES.md`. | T |
| ENF-16 | R1 | Coût 0 € : hébergement statique gratuit (GitHub Pages ou Cloudflare Pages), code privé. | Revue de la configuration de déploiement. | R |

## Synthèse par release

| Release | EF | ENF |
|---|---|---|
| R1 | 36 (EF-01 à EF-03, EF-05 à EF-34, EF-09b, EF-10b, EF-29b) | 20 (ENF-01 à ENF-20) |
| R1.1 | 2 (EF-04, EF-04b) | — |
| R2 | 5 (EF-35 à EF-39) | — |
| R3+ | 2 (EF-40, EF-41) | — |
| Plus tard | 1 (EF-42) | — |
