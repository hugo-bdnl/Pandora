# Catalogue des événements physiques : Pandora

_Version : 2026-12-23 (D147 à D159). Demande owner : le moteur gère toutes sortes d'événements physiques et leurs conséquences. Ce tableau dit ce qui existe, ce qui est planifié et ce qui ne l'est nulle part. Règle owner : ce qui est déjà au plan garde son étape. Exigences : [exigences.md](exigences.md). Livrables : [perimetre.md](perimetre.md#livrables-autonomes-et-dépendances)._

« Aujourd'hui » = version E1.2 (D146). « — » = sans objet. « Aucune » = aucune animation prévue.

## Événements livrés ou prévus

### Corps et orbites

| Événement | Conséquences physiques attendues | Aujourd'hui | Physique | Animation | Source |
|---|---|---|---|---|---|
| Modifier masse, rayon, position ou vitesse | Orbites de tous les corps recalculées ; étoile : luminosité, rayon et température | Livré | E1.1 | — | EF-16 à EF-19 |
| Supprimer un corps | Orbites recalculées sans lui | Livré | E1.1 | — | EF-20 |
| Créer un météore, un astéroïde, ou tirer sur une cible | Trajectoire, impact éventuel | Livré | E1.1 | — | EF-21 à EF-23 |
| Créer une planète ou une étoile complète | Orbites perturbées, éclairage, température d'équilibre | Partiel : masse, rayon, position et vitesse seulement | E2.1 | — | D147 à D155, EF-47 à EF-53 |
| Étoile créée trop près de la Terre | Terre arrachée à son orbite, éjectée ou absorbée ; rupture par marée | Orbites et fusion calculées ; rupture seulement signalée | Orbites : E1.1 ; rupture : E2.2 | Destruction : E2.3 | EF-25, EF-29b, EF-57 |
| Lune arrachée à sa planète ou percutée | Nouvelle orbite, notification | Livré | E1.2 | — | EF-45, D137 |
| Éclipse, transit, ombre des anneaux | Lumière reçue réduite | Livré | E1.2 | E1.2 (rendu en direct) | EF-04b |
| Passage d'un objet interstellaire | Trajectoire hyperbolique, perturbations | Non | E2.2 | — | EF-38, EF-39 |
| Passage sous la limite de Roche | Rupture de l'astre par marée | Avertissement seul | E2.2 | E2.3 pour une planète | Q7, EF-29b, D152 |

### Impacts

| Événement | Conséquences physiques attendues | Aujourd'hui | Physique | Animation | Source |
|---|---|---|---|---|---|
| Impact sur un corps | Fusion, énergie, cratère, régime, débris estimés | Livré : rapport chiffré, aucun effet visuel | E1.1 | Éclair et éjectas vus de l'espace : E2.3 (D173, EF-61) ; cratère : E4.1 | EF-24 à EF-29, D86 |
| Collision qui détruit une planète | Régime « super-catastrophique », masse des débris estimée | Régime affiché, la dynamique fusionne | Régime : E1.1 ; fragments : E2.4 (A1) | E2.3 | EF-28, D152 |
| Entrée atmosphérique d'un impacteur | Freinage, énergie déposée dans l'air | Mention « atmosphère non modélisée » | E4.2 | Non précisée | EF-27 |
| Effets d'un impact sur la vie | Extinction mesurée | Non | E6 | Aucune | S6.1 |

### Étoiles

| Événement | Conséquences physiques attendues | Aujourd'hui | Physique | Animation | Source |
|---|---|---|---|---|---|
| Vieillissement d'une étoile | Luminosité, rayon et température changent ; la température des planètes suit | Non | E2.2 | Aucune | EF-35, EF-37 |
| Vent stellaire | Perte de masse, effets sur les orbites | Non | E2.2 | Aucune | EF-36 |
| Supernova, naturelle ou forcée | Masse perdue, reste, orbites défaites, rayonnement reçu par les planètes | Non | E2.2 | E2.3 | D152, D153, EF-56, EF-58 |

### Vivant et civilisations

| Événement | Conséquences attendues | Aujourd'hui | Physique ou modèle | Animation | Source |
|---|---|---|---|---|---|
| Semer une biosphère, poser des êtres | Survie ou mort selon des limites publiées | Non | E5 | Aucune (fil d'actualité) | D131, S5.1, S5.2 |
| Extinction, diversification, oxygénation | Biosphère modifiée | Non | E6 | Aucune (fil d'actualité) | D127, S6.1 |
| Actions des civilisations : guerre, commerce, colonisation, lancements | Calculées par le moteur, décidées par l'IA | Non | E7 à E9 | Non précisée | D123, D127, D130 |
| Découverte de physique spéculative | Nouvelles technologies, étiquetées | Non | E10 | Non précisée | D129, D133 |

## Règle commune : forcer un événement extrême (D168, EF-59)

Un événement extrême arrive seul quand le modèle physique le prévoit. L'utilisateur, et lui seul, peut aussi le forcer ; il porte alors la
marque « hors modèle » si la physique ne le prévoyait pas. Concernés : supernova, destruction d'une planète, rupture par marée, et les événements
A1 et A4 à A14 ci-dessous. Les marées à long terme (A2) et la pression de radiation (A3) sont des effets continus, pas des événements : rien à
déclencher `[proposition orchestrateur]`.

## Événements placés par D159

Ils n'étaient prévus dans aucun livrable ; l'owner les a tous placés par domaine (D159), aucun en E2.1. Le livrable exact des étapes 3 et 4, les exigences et les animations seront fixés au cadrage de chaque étape.

| # | Placement | Événement | Conséquences physiques attendues | Aujourd'hui | Mention existante |
|---|---|---|---|---|---|
| A1 | E2.4 | Fragmentation réelle d'une collision | Fragments simulés, qui orbitent et retombent ; anneau ou lune possibles | Débris estimés, non simulés | « Hors E1 » ([perimetre.md](perimetre.md#hors-périmètre)) |
| A2 | E2.4 | Marées à long terme | Lune qui s'éloigne, rotation qui se verrouille, orbites circularisées | Non | Notée « à réévaluer en E2 » avant ce cadrage, sans livrable |
| A3 | E2.4 | Pression de radiation et forces non gravitationnelles | Dérive des petits corps et des comètes | Non | Comme A2 |
| A4 | E2.4 | Activité d'une comète | Dégazage, perte de masse, queue visible | Non | Aucune |
| A5 | Étape 4 | Éruption stellaire et tempête magnétique | Rayonnement et particules reçus, aurores | Non | Champ magnétique d'une planète créée à l'étape 4 (D154), sans événement associé |
| A6 | Étape 4 | Perte d'atmosphère sous l'effet d'une étoile proche | Atmosphère qui s'échappe, masse et climat modifiés | Non | Aucune |
| A7 | E2.4 | Fusion de deux étoiles | Nouvelle étoile, matière éjectée, éclat | Fusion simple : masses additionnées, relations d'EF-18 | Aucune, au-delà d'EF-25 |
| A8 | E2.4 | Échange de masse entre étoiles proches, nova, supernova d'une naine blanche | Matière transférée, explosions | Non | D153 ne couvre que la fin de vie d'une étoile massive et l'explosion forcée |
| A9 | E2.4 | Fusion d'étoiles à neutrons ou de trous noirs | Ondes gravitationnelles, éclat, masse rayonnée | Non | Aucune |
| A10 | E2.4 | Trou noir actif | Matière avalée, étoile déchirée (lumière déviée : après E3, inchangé) | Non | Lentille gravitationnelle seule : « à évaluer après E3 » |
| A11 | E2.4 | Sursaut gamma | Rayonnement reçu à grande distance, effet sur les atmosphères et la vie | Non | Aucune |
| A12 | Étape 4 | Volcanisme, séismes, tectonique | Relief, atmosphère et climat modifiés | Non | Aucune |
| A13 | Étape 3 | Naissance d'une étoile ou d'un système planétaire | Effondrement d'un nuage, disque, planètes qui se forment | Non | Aucune |
| A14 | Étape 4 | Effet d'un impact ou d'une supernova sur le climat | Refroidissement, poussières, chimie de l'atmosphère | Non | Climat en E4.2 et conséquences au sol à l'étape 4, sans lien écrit avec ces événements |

Exclu par le périmètre, donc non proposé : collision de galaxies (dynamique N-corps des galaxies) et expansion de l'univers.
