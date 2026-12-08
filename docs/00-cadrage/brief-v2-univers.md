# Brief v2 de l'owner : de « système solaire » à « univers » (2026-10-15)

_Statut : **adopté** (pivot D22 à D25 du 2026-10-15, voir [decisions-owner.md](decisions-owner.md)). Étend [brief.md](brief.md), qui reste la référence de l'étape 1._

## Texte d'origine (à ne pas réécrire)

> salut, j'ai trouvé sur steam un moteur appelé SpaceEngine, qui ressemble beaucoup à ce que je veux faire.
> c'est un moteur/simulateur dont voici la description steam : The world's first e-based photorealistic
> interactive 3D planetarium that models the entire Universe, using procedural generation for uncharted
> areas. […] J'aimerais beaucoup quelque chose d'aussi réaliste, qui ressemble à ça, dans lequel on peut
> également déclencher des évènements et observer les conséquences, comme dans l'objectif initial,
> également créer des planètes, etc, et à terme, au maximum de capcaités, pouvoir créer/observer
> l'environnement de la planète créer, pareil avec les étoiles, choisir son endroit de spawn, sa
> température, sa taille, tout. Encore au delà, simuler la vie en peuplant les planètes, les civilisation,
> etc. ça agrandit énormément le projet, mais on oublie l'accès à tout le monde, tant pis s'il faut des
> performances, je veux un truc ultra complet, avec de nouveaux horizons, a savoir pouvoir créer ce qu'on
> veut, explorer des endroits inexplorés, à n'importe quelle échelle, etc. Si ça doit rebattre les cartes de
> notre projet entier, alors tant pis. Je suis par ailleurs convaincu qu'en web ça ne tiendra pas, je crois
> que SpaceEngine utilise du c++. Tant pis s'il faut recoder la physique de 0, je veux arriver aux
> objectifs que je t'ai décrits, identifie les tous et note-les bien.

Référence citée : SpaceEngine (moteur maison C++, OpenGL → Vulkan, shaders GLSL, Windows ; code fermé).

## Objectifs identifiés

Les objectifs du brief initial restent valables ; ils deviennent un sous-ensemble.

| ID | Objectif | Origine |
|---|---|---|
| U-01 | Réalisme visuel du niveau de SpaceEngine (photoréaliste, de la surface d'une planète à l'espace) | « aussi réaliste, qui ressemble à ça » |
| U-02 | Modéliser l'univers entier : données réelles là où elles existent, génération procédurale pour les zones non cartographiées | référence SpaceEngine |
| U-03 | Explorer librement des endroits inexplorés, à **n'importe quelle échelle** (surface → système → galaxie → univers) | « explorer des endroits inexplorés, à n'importe quelle échelle » |
| U-04 | Déclencher des événements et observer leurs conséquences (objectif initial conservé : modifier, supprimer, faire apparaître, impacts…) | « comme dans l'objectif initial » |
| U-05 | Créer des planètes, avec tous leurs paramètres | « créer des planètes » |
| U-06 | Créer des étoiles : emplacement, température, taille, « tout » | « pareil avec les étoiles » |
| U-07 | Choisir l'endroit d'apparition (« spawn ») d'un objet créé : système, orbite, position (D25) | « choisir son endroit de spawn » |
| U-08 | Générer et observer l'**environnement** d'une planète créée (relief, atmosphère, climat, surface), visitable | « créer/observer l'environnement de la planète créée » |
| U-09 | Simuler la vie : peupler des planètes, faire émerger et évoluer des civilisations | « simuler la vie en peuplant les planètes, les civilisations » |
| U-10 | Liberté totale de création : « créer ce qu'on veut » | « pouvoir créer ce qu'on veut » |
| U-11 | Physique réelle conservée (principe « vrai d'abord » du brief initial) | brief initial, non contredit |

## Contraintes modifiées

| ID | Changement | Impact sur les décisions existantes |
|---|---|---|
| C-01 | Accessibilité au grand public abandonnée : « on oublie l'accès à tout le monde » | Remet en cause D02 (vitrine web publique) et D03 (GTX 1660 / iGPU) |
| C-02 | Performances matérielles exigeantes acceptées : « tant pis s'il faut des performances » | Cible = PC haut de gamme (au minimum celui de l'owner, D18) |
| C-03 | Web jugé insuffisant par l'owner ; natif (C++ comme SpaceEngine) envisagé | Remet en cause D01, ADR-0001, 0002, 0006, 0007 |
| C-04 | Réécriture complète acceptée, physique comprise | Le code TypeScript et le prototype de perf deviennent jetables ; la doc physique reste réutilisable |
| C-05 | Inchangées sauf avis contraire : 0 €, assets libres, code privé (levée par D128), pas de deadline, qualité avant délai | D10 |
