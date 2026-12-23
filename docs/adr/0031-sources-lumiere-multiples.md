# ADR-0031 : Sources de lumière multiples, ombres de la source dominante de chaque astre (E2.1)

- Statut : Accepté (2026-12-23, D157)
- Décideurs : owner (Hugo), solution-architect ; à relire : render-dev, astrophysicist, physics-dev
- Portée : met en œuvre D148. Applique ADR-0011 règle 2 (le rendu ne connaît pas les catégories). Précise ADR-0028
  (contenu du plan de lecture). Ne change ni ADR-0026 (cible HDR) ni ADR-0029 (temps de lumière).

## Contexte
D148 : toutes les étoiles éclairent les planètes ; ombres exactes, atmosphères et anneaux suivent la plus lumineuse ; la
limite est affichée. Une étoile créée doit briller avec la couleur de sa température. Il faut aussi ne pas refaire ce
travail pour la supernova (E2.2, D153) et son animation (E2.3, D152).

Lu dans le code (`a34de98`) :

| Constat | Où |
|---|---|
| La lumière vient de la **première** étoile de la frame | `crates/app/src/bridge.rs:125` ; même choix unique dans `crates/app/src/light_time.rs:69` |
| Une seule position de source par image | `crates/render/src/frame.rs:65` (`RenderFrame::sun`) |
| Seule la clé `sun` est émissive ; une étoile créée est dessinée comme une boule éclairée | `crates/render/src/planet/mod.rs:119`, `:644` |
| Loin, seule la clé `sun` devient un point lumineux | `crates/render/src/stars/mod.rs:305` |
| Rayon solaire fixe dans les ombres et les anneaux | `shadows/mod.rs:198`, `planet/ring_shadow.rs:56`, `rings/mod.rs:448` |
| Magnitude et rayon solaires fixes dans l'éclairement et la luminance du disque | `photometry.rs:22`, `:26`, `:108`, `:119` |
| Luminosité et température d'une étoile créée existent au magasin, mais le rendu ne les reçoit pas | `crates/content/src/events/spawn.rs`, `build_object` ; `crates/world/src/frame_state.rs:7` |
| Mesure d'exposition plafonnée à 65 536 cd/m² ; au-delà de 2¹⁸ cd/m², un pixel est jugé émetteur et ignoré | `photometry.rs:186`, `shaders/tonemap/exposure.wgsl:6`, `:109` |
| L'atténuation du sol par l'atmosphère est une table lue par l'angle de la lumière | `shaders/planet/sphere.wgsl:229` |

Budget mesuré le 2026-12-23 (`measurements/4c/official-n3-56056d4/`) : ombres 2,336 ms au pire pour 2,6 ms autorisées
(D117), soit **0,264 ms de marge GPU** ; fil de rendu 1,848 ms pour 2,0 ms, soit **0,15 ms de marge CPU**.

Calcul : un sol d'albédo 0,3 à 1 au du Soleil vaut environ 12 300 cd/m². À 0,05 au, 400 fois plus, soit environ
4,9 × 10⁶ cd/m² : au-dessus du plafond et du seuil « émetteur ». La planète serrée de D151 serait donc mal exposée.

## Options considérées
| Option | Pour | Contre |
|---|---|---|
| A. Une source par image, la plus lumineuse | Presque aucun changement | Une planète proche de l'étoile secondaire serait éclairée par l'autre ; contraire à D148 |
| **B. Par astre : une source dominante avec ombres, les autres en lumière directe sans ombre** | Conforme à D148 ; coût des ombres inchangé par pixel | Pas d'éclipse de l'étoile secondaire ; bascule visible quand la dominante change |
| C. Ombres exactes pour chaque étoile | Exact | Coût des ombres multiplié par le nombre d'étoiles : environ 4,7 ms au pire pour deux (estimation), hors budget |
| D. Éclairage différé ou lancer de rayons | Nombre de sources libre | Refonte du moteur de rendu, ombres analytiques d'E1.2 perdues ou refaites |

## Décision
**Option B.** Le rendu reçoit une liste de sources, sans notion de « Soleil ».

1. **Type unique.** `LightSource { key, position, radius_m, luminance_cd_m2, rgb }`, avec `rgb` normalisée à luminance 1.
   `RenderFrame::sun` devient `lights: &[LightSource]`. `BodyDraw` gagne `emission: Option<Emission>`. Un corps émet parce
   qu'il porte une émission, jamais à cause de son nom ou de sa catégorie. `SUN_MATERIAL_KEY` ne sert plus qu'à la texture.
2. **D'où vient l'émission.** `ObjectSample` la publie. Elle est évaluée par une **fonction pure de (modèle de l'astre, `t`)**,
   comme l'orientation. En E2.1, le modèle est constant entre deux événements : rayon et température du magasin.
   Un modèle variable dans le temps pourra s'y brancher sans toucher au rendu : c'est la seule préparation faite pour E2.2
   et E2.3, dont rien n'est spécifié ici.
3. **Photométrie.** Tout est rapporté au Soleil mesuré : luminance V du disque = celle du Soleil × rapport des
   luminances de corps noir en bande V, T contre 5 772 K. L'éclairement en découle par le rayon et la distance. Couleur :
   `stars::color`, déjà utilisée pour le catalogue. Le Soleil sans L ni T au magasin garde ses valeurs actuelles.
   L'assombrissement du bord reste celui du Soleil pour toutes. L'astrophysicist valide la relation et son erreur, surtout
   pour les étoiles froides (**NON VÉRIFIÉ**).
4. **Source dominante.** Pour chaque astre, celle qui lui donne le plus grand éclairement V **reçu**, calculé aux centres et
   sans occultation ; à égalité, le plus petit `ObjectId`. Sans mémoire d'une image à l'autre : même état, même image.
   Elle pilote ombres, temps de lumière, atmosphère, anneaux et leurs ombres, avec son propre rayon.
   « La plus lumineuse » de D148 veut dire « la plus lumineuse vue de l'astre » (confirmé par D157).
5. **Autres sources.** Lambert simple, colorée, sans ombre portée ; la face nuit reste donc noire pour chaque
   source. Trois sources secondaires exactes par astre ; les suivantes sont fondues en une seule, de direction moyenne
   pondérée par l'éclairement : aucune étoile n'est ignorée. Sur un corps à atmosphère, leur lumière au sol passe par la
   même table d'atténuation. Le ciel n'est diffusé que pour la dominante.
6. **Ombres.** Le plan d'occultants est construit par source dominante distincte (une seule dans le système
   solaire). Une étoile n'est ni récepteur ni occultant : l'éclipse d'une étoile par une autre n'est pas calculée.
7. **Étoile lointaine.** Toute étoile de moins de 2 px devient un point de même flux dans la passe `stars`, par la règle
   actuelle du Soleil appliquée à toutes.
8. **Exposition.** Le plafond de mesure et le seuil « émetteur » sont relevés ensemble, pour couvrir une planète à
   0,05 au d'une étoile créée. Un corps émissif est reconnu par son émission, pas par sa seule luminance. Valeurs fixées
   par render-dev ; les scènes d'E1.2 ne doivent pas changer.
9. **Limite affichée** dès que deux étoiles existent : « Ombres, atmosphères et anneaux suivent l'étoile qui éclaire le plus
   chaque astre ; les éclipses de l'autre étoile ne sont pas calculées ».

Budgets proposés `[proposition architecte]`, scène de création courante (2 étoiles, 8 planètes), 1080p : surcoût GPU des
sources secondaires ≤ 0,3 ms ; ombres toujours ≤ 2,6 ms ; fil de rendu toujours ≤ 2,0 ms.

## Conséquences
- **Plus facile** : une étoile créée brille, colore et éclaire ; une émission variable ou un nouvel émetteur se branche au
  point 2 ; le faux cas « corps nommé Sun » disparaît (avec ADR-0032).
- **Plus difficile** : `sun` est remplacé dans les passes `planets`, `atmosphere`, `rings`, `stars`, `shadows`, `geometry` et
  dans `app`. À faire en un seul lot, avec un propriétaire du rendu.
- **Changement visible** : après une modification de la masse du Soleil, l'éclairage suivra ses nouvelles valeurs ;
  aujourd'hui il reste constant. Une partie d'E1.2 qui a modifié le Soleil n'aura donc plus la même image.
- **Risques** : à égalité d'éclairement, ombres et atmosphère changent d'étoile d'un coup (l'éclairement total reste
  continu) ; la marge CPU de 0,15 ms est faible ; le coût GPU des sources secondaires est supposé petit, **NON VÉRIFIÉ**.

## Vérification
| Preuve | Attendu |
|---|---|
| Scènes d'E1.2, Soleil non modifié | Images identiques ; ombres ≤ 2,6 ms |
| Calcul CPU contre pixel lu, une planète et deux étoiles | Éclairement = somme des deux, dans la tolérance de CA-62 |
| Planète passant d'une étoile à l'autre ; ordre des étoiles inversé | Dominante correcte ; même image quel que soit l'ordre |
| Étoile chaude et étoile froide, de près puis à moins de 2 px | Couleur et flux continus au raccord |
| Planète à 0,05 au | Surface lisible, non saturée |
| Campagne finale (D156) | Les trois budgets ci-dessus |

## Amendement 1 (2026-12-23, D160)
Remplace, au point 3, le rapport de luminances de corps noir. La luminance V du disque d'une étoile créée vaut celle du Soleil
× le rapport tiré de la température et des corrections bolométriques mesurées de Pecaut & Mamajek 2013, selon
`docs/physics/creation-astres.md` § 7 (formule, nœuds, comportement hors table ; `TOL-88`). Motif : le corps noir rendait une étoile de 0,3 M☉
1,8 fois trop brillante, et 2,3 fois à 0,179 M☉. La table est évaluée sur le processeur. Inchangés : la couleur (`stars::color`),
l'assombrissement du bord, le Soleil non modifié et tous les autres points.
