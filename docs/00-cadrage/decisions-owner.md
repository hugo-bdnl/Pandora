# Décisions de l'owner — Pandora

Journal des décisions prises par l'owner (Hugo). Ces décisions sont fermées : ne pas les rouvrir sans nouvelle demande de l'owner. Les citations entre « » sont les mots de l'owner.

## Entretien de cadrage du 2026-10-11

| # | Date | Sujet | Décision | Mots de l'owner / condition |
|---|---|---|---|---|
| D01 | 2026-10-11 | Plateforme | Web, Three.js | Inquiétude : « en C++ ce serait pas mieux ? ». Validé **sous condition** : première tâche de dev = prototype de performance go/no-go (≈ 300 corps massifs + 10⁴ particules + atmosphère à 60 fps 1080p sur GPU milieu de gamme, physique ≥ 1 an simulé/s). En cas d'échec : physique en C++/Rust → WASM, ou réexamen du natif. |
| D02 | 2026-10-11 | Usage / diffusion | Projet personnel + vitrine publique (site public), code privé | REBOUND (GPL) non embarqué ; utilisé comme oracle de validation hors ligne. |
| D03 | 2026-10-11 | Matériel cible | 60 fps 1080p sur GPU milieu de gamme (GTX 1660 / RTX 3050) ; 30 fps sur portable iGPU récent | — |
| D04 | 2026-10-11 | Impacts R1 | Fusion (masse et quantité de mouvement conservées) + bilan d'énergie + lois d'échelle publiées (cratère : Collins et al. 2005 ; régimes : Leinhardt & Stewart 2012) ; débris indicatifs signalés comme estimation | « ce n'est pas le seul type d'évènement… changer la masse des objets stellaires, et tout ce qu'on peut imaginer d'autre » → système d'événements ouvert / extensible = exigence d'architecture (ENF-09). |
| D05 | 2026-10-11 | Masse extrême / étoiles | Modèle stellaire poussé voulu. R1 : règles simples instantanées (rayon, luminosité, température / couleur par relations publiées ; rayon à densité constante ou au choix de l'utilisateur ; avertissement « hors domaine »). R2 : modèle poussé (évolution dans le temps, vent stellaire, effets sur les planètes, ex. température d'équilibre). | — |
| D06 | 2026-10-11 | Corps R1 | Soleil, 8 planètes, Pluton, Cérès, Vesta, Pallas, Lune + astéroïdes / comètes en masses-tests. Autres lunes majeures (Galiléennes, Titan, Triton…) en R1.1. | — |
| D07 | 2026-10-11 | Hors système solaire | R2 : objets interstellaires (ʻOumuamua, Borisov, objets inventés). R3+ : étoiles proches, exoplanètes. | — |
| D08 | 2026-10-11 | Événements R1 | Les 4 en R1, dans l'ordre : (1) modifier les paramètres d'un corps, (2) supprimer un corps, (3) faire apparaître un corps, (4) impacts et conséquences | « je veux tous les implémenter, on met dans la R1 ce qu'on peut, ordre logique, si on peut tout mettre sans surcharger on le fait ». Ordre et inclusion des 4 : décision de l'orchestrateur dans ce cadre. |
| D09 | 2026-10-11 | Langue de l'UI | FR + EN dès la R1 (i18n), anglais par défaut | — |
| D10 | 2026-10-11 | Contraintes | 0 € ; assets libres uniquement (licence vérifiée, `assets/LICENSES.md`) ; pas de deadline ; qualité avant délai ; jalons par release. Textures : Projet-POO / Solar System Scope, CC BY 4.0 → écran crédits obligatoire. | — |
| D15 | 2026-10-11 | Effets visuels R1 | Textures réelles, atmosphère de la Terre, anneaux de Saturne, HDR + bloom en R1 ; ombres / éclipses en R1.1 | Option A recommandée, retenue. |
| D16 | 2026-10-11 | ADR 0001 à 0006 | Acceptés tels que proposés | — |
| D17 | 2026-10-11 | Navigation et vol vers un objet | Navigation libre (rotation, déplacement, zoom de la surface à la vue d'ensemble) et recherche par nom avec vol animé : dézoom, traversée, zoom sur la cible (EF-09b, EF-10b), en R1 | « taper le nom d'un objet, et on a un déplacement fluide et un zoom dessus. Si on est déjà sur un zoom, on a une animation de dézoom puis déplacement à travers le système + zoom » |
| D18 | 2026-10-11 | Machine de mesure | PC de l'owner : Ryzen 5 5500, Radeon RX 6700, 16 Go, 1080p ; marge GPU F = 1,65 vs GTX 1660 (`docs/architecture/budget-performance.md`) | — |
| D19 | 2026-10-11 | Go partiel du prototype | Si la scène R1 passe mais pas la scène 300 corps : go conditionnel, R1 en TypeScript, portage WASM obligatoire avant R1.1 | Option recommandée retenue. |
| D20 | 2026-10-11 | ADR 0007 et 0008 | Acceptés : ArrayBuffer transférables + hébergement Cloudflare Pages ; masses-tests propagées séparément, option tranchée par le prototype | — |
| D21 | 2026-10-12 | Débit des masses-tests (prototype) | Option A : découpler le pas des masses-tests du pas massif (amendement d'ADR-0008), avant la campagne de mesure. Cause mesurée : 10⁴ particules alignées sur le pas massif de ~1,6 j font 20 à 30 × trop de sous-pas (0,10 an/s mesuré en r1 mode B) | « va pour le A en essayant de trouver s'il est possible de l'optimiser encore plus […] on optimise autant que possible pour l'objectif mais pas de trop » : s'arrêter dès que l'objectif (CA-23/CA-33 avec marge) est atteint. |
| D22 | 2026-10-15 | Pivot univers | Pivot complet : Pandora devient un simulateur d'univers natif (objectifs U-01 à U-11, [brief-v2-univers.md](brief-v2-univers.md)). Web abandonné ; doc physique et conception des événements conservées ; prototype web et campagne 2 arrêtés. Remplace D01, D02 (vitrine publique), D03 (cible matérielle) ; D19 caduque. | « Si ça doit rebattre les cartes de notre projet entier, alors tant pis » |
| D23 | 2026-10-15 | Famille technique | Moteur maison natif. Le solution-architect compare Rust + wgpu et C++ / Vulkan (étude + prototype) avant l'ADR | Option recommandée retenue |
| D24 | 2026-10-15 | Ordre de construction | Physique et événements d'abord : (1) système solaire natif + événements, (2) création de planètes et d'étoiles, (3) galaxie procédurale et exploration, (4) surfaces et environnements, (5) vie et civilisations. Architecture prévue pour l'univers dès l'étape 1 | Option recommandée retenue |
| D25 | 2026-10-15 | « Spawn » (U-07) | Désigne l'emplacement d'apparition d'un objet créé (système, orbite, position), pas le point de départ de l'utilisateur | — |
| D26 | 2026-10-15 | Fluidité (Q-B) | 60 fps en qualité par défaut sur la machine de référence à toutes les étapes ; réglage « ultra » autorisé à descendre jusqu'à 30 fps minimum | Option recommandée retenue |
| D27 | 2026-10-15 | Création hors lois connues (Q-A) | Autorisée, simulée par extrapolation et marquée « hors domaine de validité » ; un « mode libre » (constantes modifiables, marqué « non physique ») sera réévalué après E2 | Option recommandée retenue |
| D28 | 2026-10-15 | Prototype de départage | Rust + wgpu et C++ 20 + Vulkan en parallèle, même périmètre et critères (`docs/architecture/etude-plateforme-native.md` § 5) ; choix final du langage sur mesures | Option recommandée retenue |
| D29 | 2026-10-15 | Outillage | Installation autorisée : Vulkan SDK, RenderDoc, Tracy, cargo-nextest, composants vcpkg et Clang de Visual Studio | — |
| D30 | 2026-10-16 | Optimisation et réutilisation | Objectif : code ultra optimisé, consommation CPU et GPU minimale sans perte de qualité, fluide et puissant en calcul. La réutilisation des meilleures bibliothèques existantes, supportées et optimisées, est un levier assumé (sous réserve des licences D10 et du déterminisme). Catalogue confié au solution-architect (`docs/architecture/catalogue-reutilisation.md`) ; pas de changement de pile pendant le prototype. | « le but est de rendre le code ultra optimisé, de réduire au maximum la conso cpu et gpu sans perdre de qualité […] si utiliser des libs existantes est le levier, alors on doit trouver les meilleures, supportées et optimisées » |
| D30b | 2026-10-16 | Précision de D30 : qualité non négociable | Hiérarchie : (1) aucune perte de qualité sur les objectifs, au sens large (fidélité physique, précision, rendu, fluidité, réactivité) ; (2) puis consommation CPU et GPU minimale. Une optimisation qui dégrade un objectif est refusée. Si le résultat reste très gourmand, c'est accepté : on optimise sans rien sacrifier. | « on réduit au maximum la conso gpu et cpu, mais sans aucune perte de qualité niveau objectif. Si au final ça doit consommer énormément quand même, on optimise mais on ne perd pas de qualité. Je parle pas uniquement de visuel, ça doit bien sûr être fluide, rapide, etc. » |
| D31 | 2026-10-16 | Catalogue d'étoiles réel (O1) | Gaia DR3, sous-échantillonné, crédité ; licence CC BY-NC 3.0 IGO compatible avec un projet personnel à code privé, à réexaminer si une diffusion commerciale apparaît | Option recommandée retenue |
| D32 | 2026-10-16 | Binaires fermés gratuits (O2) | XeSS, futur FSR 4 : acceptés comme options désactivables hors du cœur, seulement si un banc montre zéro dégradation (D30b) | Option recommandée retenue |
| D33 | 2026-10-16 | FFI dans un moteur Rust (O3) | Si Rust est retenu : bibliothèques C/C++ autorisées dans des crates d'enveloppe isolés | Option recommandée retenue |
| D34 | 2026-10-16 | Compression des textures (O4) | BC7/BC5/BC6H uniquement sous seuil perceptuel mesuré au banc ; données quantitatives (relief, etc.) toujours sans perte | Option recommandée retenue |
| D35 | 2026-10-20 | CA-26 du prototype | Validé pour rs et cpp. Défauts communs (Soleil réduit à un point en shot 4, galaxie factice en losange, shot 6, textures basse résolution) consignés en Q4 comme limites du prototype ; ils ne départagent pas les variantes. Le produit final vise un rendu fidèle à l'univers connu (Voie lactée réelle, Soleil réaliste). | « je valide, réserves en q4 […] les defauts communs dans q4 et ne départagent pas rs et cpp » |
| D36 | 2026-10-20 | Plateforme du moteur | **Rust + wgpu** (accès Vulkan direct via `as_hal` au besoin). Prototype de départage : égalité indicative 80/84 (§ 9.3, recommandation de l'étude appliquée) ; corrections d'entrée E1.1 : rendu des planètes découpé par corps, build incrémental ≤ 15 s, cause de l'arrêt par chien de garde. Rapport : `proto/results/q4-rapport-final.md`. | Option recommandée retenue |

## Décisions antérieures (reprises de `docs/STATUS.md`)

| # | Date | Décision |
|---|---|---|
| D11 | 2026-10-11 | Sous-agents plutôt qu'agent teams pour l'instant ; réévaluer au démarrage du dev parallèle |
| D12 | 2026-10-11 | Pas de mod de routage de modèle ; faire un mod « panneau de conso tokens par agent » au démarrage du dev |
| D13 | 2026-10-11 | Dépôt GitHub `Pandora`, privé |
| D14 | 2026-10-11 | Réutiliser d'abord les textures de `Projet-POO` (Solar System Scope, CC BY 4.0) |

## Décisions d'équipe associées (mineures, pour traçabilité)

Prises par l'orchestrateur le 2026-10-11, détaillées dans les ADR (`docs/adr/`) : éphémérides pré-calculées depuis JPL Horizons au build (hors ligne, temps TDB, ICRF barycentrique, SI float64) ; physique TypeScript en Web Worker derrière une interface `Integrator`, IAS15 par défaut, Newton + 1PN, détection de collision continue, déterminisme visé ; rendu relatif caméra + log depth ; export / import JSON en R1 ; TypeScript strict, Vite, Vitest, Playwright, hébergement statique.

Alignement des exigences sur la référence physique `docs/physics/` (orchestrateur, 2026-10-11 ; points P1–P6 du README physique) : EF-01 source déclarée par Horizons (DE441, constantes = DE440), T0 1976-01-01 → 2076-12-31 TDB, grille par année à la demande ; EF-02 Mars, géantes et Pluton au barycentre de leur système (Pluton décalé de ~2 100 km), Charon en R1.1 (EF-04) ; EF-03 bit-identique hors impact de la masse-test ; EF-17/EF-18 relation stellaire par défaut pour les étoiles, ancrée IAU pour le Soleil ; EF-25 normalisation `Σ|m_i v_i|` ; EF-27 entrée atmosphérique non modélisée (mention affichée) ; EF-28 libellé « régime estimé, non simulé » ; EF-29b avertissement Roche intégré au rapport d'impact ; ENF-07 test strict 1PN désactivé + oscillation bornée 1PN activé ; tolérances provisoires remplacées par les `TOL-xx` de `docs/physics/tolerances.md`.

## Points mineurs

Points mineurs Q1 à Q7 : voir « Points tranchés après l'entretien » dans [perimetre.md](perimetre.md).
