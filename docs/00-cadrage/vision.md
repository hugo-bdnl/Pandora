# Vision : Pandora

_Version : 2026-10-15 (pivot univers). Sources : [brief-v2-univers.md](brief-v2-univers.md) (objectifs U-01 à U-11, contraintes C-01 à C-05), [brief.md](brief.md), [decisions-owner.md](decisions-owner.md) (D22 à D25). Remplace la vision « simulateur web du système solaire » du 2026-10-11. 2026-11-23 : stack tranchée (D36), critère S1.5 ajouté pour E1.2 (D101, D103, D106)._

## En une phrase

Un simulateur d'univers **natif**, photoréaliste, partant du **vrai** ciel (système solaire, étoiles et galaxies cataloguées) et générant le reste de façon procédurale, où l'on **déclenche des événements, crée planètes et étoiles là où on le veut, explore à n'importe quelle échelle** et **observe les conséquences réelles**, de l'orbite jusqu'à la surface, puis jusqu'à la vie et aux civilisations.

## Problème

| Outil | Ce qu'il fait bien | Ce qui manque à l'owner |
|---|---|---|
| NASA Eyes on the Solar System | Données réelles, rendu de grande qualité | Aucune action sur la physique ; système solaire seulement |
| SpaceEngine | Univers entier réel + procédural, photoréaliste, surfaces visitables | Planètes sur orbites képlériennes analytiques ([spaceengine.org, mise à jour « Ships »](https://spaceengine.org/?p=4922)) : pas de N-corps, pas d'événements à conséquences physiques, pas de simulation de la vie |
| Universe Sandbox | Gravité N-corps, collisions, climat simple, matériaux ([page Steam](https://store.steampowered.com/app/230290/Universe_Sandbox/)) | Pas d'univers procédural explorable ; surfaces non visitables (non mentionnées par l'éditeur) |

Aucun outil ne réunit les trois : l'univers explorable de SpaceEngine, la physique agissante d'Universe Sandbox et la rigueur sourcée de NASA Eyes.

## Différenciation

| Axe | NASA Eyes | SpaceEngine | Universe Sandbox | **Pandora** |
|---|---|---|---|---|
| État initial | Éphémérides réelles | Catalogues réels + procédural | Scénarios prédéfinis | Éphémérides JPL Horizons, catalogues réels, procédural déterministe ailleurs |
| Dynamique | Lue dans les éphémérides | Orbites analytiques (Kepler) | N-corps | N-corps validé (IAS15, Newton + 1PN) là où l'on regarde, niveaux de fidélité affichés ailleurs |
| Événements | Non | Non | Oui | Oui, système ouvert, conséquences chiffrées et sourcées |
| Création | Non | Éditeur d'objets | Oui | Planètes, étoiles, systèmes, emplacement d'apparition choisi (D25) |
| Échelle | Système solaire | Surface → univers | Système → galaxie | Surface → univers (progressif, étapes 1 à 4) |
| Vie, civilisations | Non | Non simulées | Non | Étape 5, étiquetée « modèle spéculatif » |
| Honnêteté | Données NASA | Réel / procédural distingués | Variable | Chaque valeur porte sa provenance : réel (source), dérivé, généré (graine), créé, modifié, estimé, spéculatif |

Les colonnes concurrentes décrivent l'état connu au 2026-10-15, d'après les sources citées ; ce n'est pas une analyse exhaustive.

## Utilisateur cible

Le grand public n'est plus une cible (C-01, D22). Un seul utilisateur : l'owner, sur sa machine (D18). Les « personas » sont ses quatre modes d'usage.

| Mode | Ce qu'il fait | Ce qui le satisfait | Ce qui le fait partir | Étapes |
|---|---|---|---|---|
| **Expérimentateur** | Modifie, supprime, fait apparaître, provoque des impacts | Conséquences visibles et chiffrées, physique réelle | Approximation non signalée, effet exagéré | 1 → 5 |
| **Créateur** | Crée planètes, étoiles, systèmes, choisit où ils apparaissent | Liberté (« créer ce qu'on veut ») sans perdre la cohérence physique | Paramètre bridé sans explication | 2 → 5 |
| **Explorateur** | Voyage de la surface à l'univers, découvre des lieux jamais vus | Continuité visuelle à toute échelle, lieux procéduraux crédibles et stables | Écran de chargement, tremblements, lieu différent à chaque visite | 3 → 4 |
| **Observateur du vivant** | Peuple une planète, regarde la vie et les civilisations évoluer | Évolution plausible, réactive aux événements | Résultat arbitraire présenté comme science | 5 |

## Principes produit

1. **Vrai d'abord** (U-11) : le point de départ est l'univers réel là où il est connu ; toute valeur physique cite sa source.
2. **Honnête** : réel, dérivé, généré, créé, modifié, estimé et spéculatif sont distingués à l'écran. Le niveau de fidélité de la simulation d'une région est affiché.
3. **Conséquences visibles** : un événement produit un résultat observable et chiffré, même infime (le dire plutôt que l'exagérer).
4. **Pensé pour l'univers dès l'étape 1** (D24) : coordonnées multi-échelles, simulation multi-niveaux, procédural déterministe, provenance, événements et objets extensibles. Aucune étape ne doit imposer une refonte du noyau.
5. **Une étape = un produit utilisable** : chaque étape se termine sur un jalon mesuré, avec preuves.
6. **Qualité avant délai** : pas de deadline, performance mesurée sur la machine de l'owner.

## Critères de succès par étape

Détail des jalons : [perimetre.md § Feuille de route](perimetre.md#feuille-de-route).

| # | Étape | Critère | Mesure |
|---|---|---|---|
| S1.1 | 1 | Précision physique conservée après portage natif | ENF-06 et ENF-07 tenus (`TOL-01` à `TOL-15`) |
| S1.2 | 1 | Démo de bout en bout | Scénario « météore sur la Lune » joué sans intervention (EF-30) |
| S1.3 | 1 | Fluidité sur la machine de l'owner | ENF-01 et ENF-05 : 60 fps médian à 1080p et ≥ 1 an simulé/s simultanément |
| S1.4 | 1 | Architecture prête pour l'univers | ENF-21 à ENF-25 prouvés par tests synthétiques (objet à 10²⁶ m, système fictif hors du système solaire, générateur procédural de test) |
| S1.5 | 1 (E1.2) | Éclipse réelle reproduite | Les 5 captures à date réelle de D106 (dont l'éclipse de Soleil du 2026-08-12 et l'éclipse de Lune du 2026-03-03) validées par l'owner, tests de différence d'image verts (EF-04b) ; instants des éclipses Terre–Lune à ±1 min et des transits galiléens à ±2 min, 10 ans après T0 (D103, EF-04) ; preuves : spec 004 CA-123 et CA-104 |
| S2.1 | 2 | Création d'une étoile et d'une planète, apparition au lieu choisi | Étoile et planète créées, paramètres de la liste fermée de l'étape 2, orbite choisie ; conséquences dynamiques et thermiques calculées et sourcées |
| S3.1 | 3 | Exploration continue | Vol de l'orbite terrestre jusqu'à une autre galaxie sans écran de chargement ni tremblement |
| S3.2 | 3 | Univers stable | Un lieu procédural revisité est identique bit à bit |
| S4.1 | 4 | Surfaces visitables | Descente continue de l'orbite à 2 m du sol, sur un corps réel et sur une planète créée |
| S5.1 | 5 | Vie réactive et honnête | Biosphère peuplée, évolution déterministe par graine, modifiée de façon traçable par un événement ; 100 % des résultats étiquetés « modèle spéculatif » |

## Contraintes

0 € ; assets et données libres, licence vérifiée (`assets/LICENSES.md`) ; code privé ; pas de deadline (C-05, D10). Application native (D22) en Rust + wgpu (D36, ADR-0010). Machine de référence : Ryzen 5 5500, Radeon RX 6700, 16 Go, 1080p (D18). Exigences de performance élevées acceptées (C-02).
