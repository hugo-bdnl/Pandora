# Préparation du cadrage d'E2.3 : événements vus de l'espace

_Version : 2026-12-25, rapprochée d'E2.2 le 2026-12-27 (§ 8). Statut : **préparation** ; choix de l'owner au § 9, inscrits (D187 à D190). Les § 1 à 7 ont été
écrits hors du PC, sans voir E2.2 : en cas d'écart, le § 8 et `docs/physics/` font foi._

## 1. Ce qui est déjà décidé

| Point | Source |
|---|---|
| E2.3 montre trois choses : un impact, une planète détruite, une supernova | EF-61, EF-57, EF-58 |
| Impact : taille, durée et éclat **physiques** ; rien si l'effet est trop petit ou trop faible ; ralenti automatique sans arrêt, désactivable | D173 |
| Le cratère détaillé et les conséquences au sol restent en E4.1 | D173 |
| La simulation est bit-identique avec et sans animation | EF-57, EF-58, EF-61 |
| Un événement forcé contre le modèle porte la marque « hors modèle » | D168, EF-59 |
| Chaque événement d'E2.4 aura aussi son effet visuel : E2.3 pose le socle | D173 |

Reste à cadrer : ce qu'on voit exactement, quand on ralentit, et ce qu'on affiche là où la simulation et le spectacle divergent.

## 2. Ce que la physique donne à voir

Calculs de ce document : image de 1080 px pour 60° de champ, caméra à la distance d'arrivée du vol automatique (5,29 rayons). Formules
relues dans les articles et domaines de validité : [effets-visuels.md](../physics/effets-visuels.md).

| Événement | Taille à l'écran | Durée réelle | À 1 an/s, sans ralenti |
|---|---|---|---|
| Éclair d'un météore de 10 m sur la Lune | Point (1 px = 8 km) | La plupart des éclairs observés < 66 ms [1] | Invisible |
| Gerbe de matière du même impact (cratère de 905 m) | < 1 px ; visible seulement de près (1 px = 0,19 km à l'altitude minimale) | ≈ 20 s (√(D/g)) | Invisible |
| Boule de feu, astéroïde de 1 km sur Terre, 20 km/s | ≈ 1 px de diamètre | ≈ 3 min [2] | Invisible |
| Boule de feu, astéroïde de 10 km sur Terre, 20 km/s | ≈ 9 px de diamètre | ≈ 30 min [2] | Invisible |
| Panache sur Jupiter, type Shoemaker-Levy 9 (3 000 km) | ≈ 9 px de haut | ≈ 10 min de montée [3] | Invisible |
| Planète détruite | Tout l'écran | Temps caractéristique √(R³/GM) : 13 min pour la Terre ; dispersion en heures | Invisible |
| Supernova : la matière atteint 1 au | Tout le système | ≈ 4 à 8 h (10 000 à 5 000 km/s) | 2 images |
| Supernova : la matière atteint 30 au (Neptune) | Tout le système | ≈ 5 à 10 jours | 1 à 2 images |
| Supernova : phase brillante (étoile à enveloppe d'hydrogène) | — | ≈ 100 jours [4] | ≈ 16 images |

Cinq conséquences :

1. **Sans ralenti, rien n'est visible** à grande vitesse. Le ralenti n'est pas un confort, il porte tout le livrable. D173 ne le prévoit que pour les impacts.
2. **Un éclair plus petit qu'un pixel peut quand même se voir**, comme une étoile. Pour le météore de 10 m, l'énergie rayonnée (≈ 4 × 10¹² J, efficacité
   de 1,5 × 10⁻³ [1]) étalée sur 1 s vaut ≈ 360 fois la lumière solaire renvoyée par le pixel lunaire en plein jour. C'est un total, surtout
   infrarouge ; en lumière visible, le rapport tombe à ≈ 40, ce qui reste bien visible. EF-61 (1) écrit « effet sous le pixel **ou** trop faible : rien » :
   à reformuler par « trop faible **pour être vu** », sinon presque aucun éclair ne sera dessiné.
3. **La supernova avale la caméra.** Sa surface lumineuse atteint ≈ 10¹³ m, soit ≈ 67 au, en ≈ 12 à 23 jours (10 000 à 5 000 km/s). Tout le système planétaire est
   dedans.
4. **Une supernova ne commence pas par un grand éclair visible.** Le premier éclat est presque tout en ultraviolet ; l'éclat visible monte
   ensuite et culmine ≈ 2 semaines plus tard. L'animation doit donc montrer une montée, pas un flash suivi d'une extinction.
5. **Les durées vont de 0,1 s à 100 jours.** Un facteur de ralenti unique ne convient pas : il doit s'adapter à l'événement, et varier pendant la supernova.

## 3. Le point dur : ce que devient la planète détruite

- **Déchirée par marée.** E2.2 la simule (lot A3). L'animation doit montrer ce que ce lot calcule : corps restants, masse perdue, instant.
- **Détruite par collision.** La simulation **fusionne** toujours les deux corps, alors que le régime affiché dit « super-catastrophique »
  (`docs/physics/impacts.md`). Exemple du cas C de ce document : le plus gros morceau estimé ne garde que 2,7 % de la masse, mais la simulation
  garde un corps entier. La fragmentation réelle n'arrive qu'en E2.4 (A1).

| Option | On voit | Pour | Contre |
|---|---|---|---|
| **A. Destruction, puis astre reformé en fusion (retenue)** | Éclatement, nuage, puis corps incandescent là où la simulation le place ; mention « estimation : fragments non simulés » | Spectacle complet dès E2.3 ; image et simulation concordent à la fin | Le retour d'un astre entier est faux pour les cas les plus violents ; la mention le dit |
| B. Marée seulement ; collision reportée en E2.4 | Collision : gros éclair, puis astre fusionné | Rien de faux | EF-57 réduite ; choc de deux planètes peu spectaculaire |
| C. Avancer la fragmentation réelle (A1) avant E2.3 | Vrais fragments en orbite | Le plus juste | Gros chantier de physique, E2.3 retardée |

## 4. Le ralenti automatique

Atout existant : la simulation calcule **en avance** sur la date affichée (`crates/world/src/host.rs`, 32 jours au plus). Un impact est donc
souvent connu avant d'être montré.

- À 1 an/s, 24 jours d'avance ne font que 0,07 s d'écran. Un freinage exponentiel qui tient dans cette avance passe de 1 an/s à 1 min/s en
  ≈ 0,9 s : sec, mais continu. **Calcul, non essayé** ; l'avance réelle varie avec le système et la charge.
- La démo sait déjà changer de vitesse (3 600 puis 60 s/s) ; la vitesse minimale du produit est 1 s/s. Un éclair de 66 ms y dure ≈ 4 images : pas besoin
  de descendre plus bas.

| Option | Règle | Pour | Contre |
|---|---|---|---|
| A. Un ralenti adapté pour les trois événements (était recommandée) | Vitesse choisie pour que l'effet dure ≈ 5 à 10 s à l'écran ; seulement si l'effet serait visible dans l'image ; toute action de l'utilisateur sur la vitesse reprend la main | Tout devient visible, une seule règle | Étend D173 aux deux autres événements |
| **B. Ralenti pour les impacts seulement (retenue, étendue ensuite à la supernova)** | D173 à la lettre | Rien à décider | Supernova et destruction invisibles à grande vitesse |
| C. Pas de ralenti, bouton « Revoir » | L'événement se rejoue après coup | Jamais d'interruption | Contraire à D173 ; on rate le direct |

**Retenu par l'owner : ralenti pour les impacts et la supernova.** Conséquences :
- une planète détruite par **collision** est un impact : elle a le ralenti ;
- une **déchirure par marée** garde la vitesse choisie ; à grande vitesse, l'utilisateur ralentit lui-même ou revient en arrière ;
- la supernova demande une vitesse **variable** `[proposition]` : lente au départ de l'explosion et pendant le recul de la caméra (§ 5), puis de
  plus en plus rapide pendant l'expansion (heures, puis jours), enfin retour à la vitesse choisie. Durée à l'écran à fixer sur prototype.

À préciser dans la spec : plusieurs événements rapprochés (proposition : un seul ralenti pour l'ensemble, puis un délai minimal avant le suivant).

## 5. La supernova vue de l'intérieur

| Option | On voit | Pour | Contre |
|---|---|---|---|
| A. Caméra libre, et bouton « Prendre du recul » (était recommandée) | De près : éclat, puis matière qui arrive et enveloppe la vue, puis se dissipe. Le bouton éloigne la caméra pour voir la coquille entière | L'owner garde la main ; les deux vues existent | Deux rendus à soigner : dedans et dehors |
| B. Recul automatique | La caméra s'éloigne seule au départ de l'explosion | Meilleure image garantie | Retire la caméra des mains de l'utilisateur ; contraire à l'esprit de D172 |
| C. Vue extérieure seulement | Dedans, simple éblouissement | Moins de travail | On perd « ma planète voit arriver l'explosion » |

**Retenu par l'owner : variante de A et B.** Au départ de l'explosion, la caméra recule et se place **automatiquement** pour cadrer
l'événement, sans bouton ; dès qu'elle est en place, elle redevient **libre**, et l'utilisateur peut revenir dans la matière. Les deux rendus, dedans et
dehors, restent donc à faire.

À préciser dans la spec `[propositions]` : recul seulement si la caméra est dans le système qui explose ; toute action sur la caméra pendant
le recul l'interrompt. Le ralenti (§ 4) commence avant l'explosion et couvre le recul,
pour que l'expansion ne se joue pas avant que la caméra soit en place.

Deux difficultés à traiter en conception :
- ADR-0031 permet une étoile dont l'émission varie avec le temps, donc l'éclairage des planètes est prêt. Mais son calcul d'ombre suppose une
  source plus petite que sa distance aux planètes, ce qui devient faux dès que la surface lumineuse les atteint.
- L'exposition automatique est plafonnée. Au plateau, ≈ 10³⁵ W [4], soit ≈ 260 millions de Soleils : il faut décider ce qu'on voit à cette intensité.

## 6. Portée des impacts, technique et lots

**Cas d'impact proposés.** Tous partagent l'éclair ; le reste dépend de la cible.

| Cible | Montré | Dit, non montré |
|---|---|---|
| Sans atmosphère (Lune, astéroïdes) | Éclair, gerbe de matière balistique | — |
| Terre, Mars, Vénus, Titan | Éclair, boule de feu | Freinage et explosion en altitude (E4.2) |
| Planètes géantes | Éclair, panache | Taches sombres durables |
| Étoiles | Rien de plus qu'aujourd'hui | Effet non modélisé |

Trou à connaître : un très grand impact (cratère de 186 km, ≈ 6 px) ne laissera **aucune trace** sur la planète avant E4.1. Proposition :
l'assumer et le dire dans le rapport d'impact.

**Technique** `[proposition, à confier au solution-architect et au render-dev]` :

- Chaque effet est une **fonction pure de l'événement du journal et de la date affichée**. Pause, retour en arrière, sauvegarde et
  bit-identité en découlent sans rien stocker. Les morceaux dessinés ne sont jamais des corps de la simulation.
- Chaque effet est décrit par sa **température et sa puissance rayonnée**, jamais par une couleur fixe : c'est plus juste, et cela permettra
  l'infrarouge et l'ultraviolet ([idée](idee-vues-longueurs-onde.md)).
- Particules évaluées sur la carte graphique (trajectoires calculées, pas intégrées) pour gerbes et débris ; volume lumineux
  simplifié pour boules de feu, nuages et coquille. Le halo lumineux (`bloom`) existe déjà.
- Une passe de rendu à ajouter : le graphe actuel n'a pas d'emplacement pour des effets.
- Budget proposé : ≤ 2 ms de carte graphique pour un effet plein écran. Le fil de rendu est déjà à 1,70 ms pour 2,0 : presque tout doit rester sur la carte.

| Lot proposé | Contenu | Dépend de |
|---|---|---|
| 0 Entrée | Modèle physique des effets, prototype de volume lumineux mesuré sur la RX 6700 | Manques du § 7 comblés |
| 1 Socle | Effets datés, passe de rendu, règle « visible ou non », ralenti | — |
| 2 Impacts | EF-61, démo comprise | 1 |
| 3 Planète détruite | EF-57 | 1, E2.2 A3 |
| 4 Supernova | EF-58, recul automatique de la caméra, ralenti à vitesse variable | 1, E2.2 A4 |
| 5 Recette | Captures, performance, bit-identité | 2 à 4 |

Le lot 2 passe en premier parce qu'il ne dépend pas d'E2.2 et valide le ralenti sur le cas le plus simple.

**Risques** : aspect artificiel des effets (une capture par type validée par l'owner, au plus tôt) ; coût plein écran quand la caméra est dans le
nuage ; ralentis trop fréquents dans un système chaotique ; formules hors de leur domaine pour les impacts géants (marque « extrapolé »).

## 7. Sources

Relues le 2026-12-25 dans le texte des articles : formules, constantes, domaines et **manques** dans
[effets-visuels.md](../physics/effets-visuels.md), projet à valider par l'`astrophysicist`.

| # | Sujet | Source |
|---|---|---|
| 1 | Éclairs lunaires | NELIOTA : [arXiv:1710.08915](https://arxiv.org/abs/1710.08915), [arXiv:2403.19613](https://arxiv.org/abs/2403.19613) |
| 2 | Boule de feu | Collins et al. 2005, éq. 32 à 35 |
| 3 | Panache sur Jupiter | [arXiv:1102.3117](https://arxiv.org/abs/1102.3117) ; les 10 min de montée viennent d'un résumé, non relu |
| 4 | Supernova | Kasen & Woosley 2009, [arXiv:0910.1590](https://arxiv.org/abs/0910.1590) ; Nakar & Sari 2010, [arXiv:1004.2496](https://arxiv.org/abs/1004.2496) |

Trois manques à combler avant la spec : durée d'un éclair selon la taille du projectile, constantes d'éjection pour la roche, refroidissement
d'une planète après une collision géante.

## 8. Rapprochement avec E2.2 (2026-12-27, orchestrateur)

Sources : spec 006, `evenements-astres.md` (« EVA »), ADR-0033. E2.2 fait foi, sauf choix contraire de l'owner.

| # | La préparation dit | E2.2 dit | Conséquence pour E2.3 |
|---|---|---|---|
| 1 | L'animation montre « corps restants, masse perdue » (§ 3) | Aucune masse perdue : un ou deux amas, somme des masses conservée (EVA § 2.3) | Montrer un ou deux nuages qui restent groupés, pas une perte de masse (`effets-visuels.md` § 2) |
| 2 | Rupture partielle, totale ou violente selon la distance (`effets-visuels.md` § 5) | Astre entièrement rompu dès la limite de marée (EVA § 2.1) | **Contradiction, réglée** : l'image suit la simulation ; une phrase dit qu'un seul passage n'arracherait peut-être qu'une partie |
| 3 | Planète détruite : astre reformé en fusion (D187) | Rupture ou « Détruire » : amas gris et mat (D186) | Deux fins : fusion pour une collision, amas pour une marée ou un ordre (EF-57) |
| 4 | Une planète proche est-elle détruite par l'explosion ? | Non, jamais d'office ; « Détruire » sur ordre (EF-56 (4), (7)) | Troisième déclencheur déjà dans EF-57 |
| 5 | Éclat calculé pour une supergéante de 500 R☉ | En E2.2a l'étoile forcée n'a pas vieilli : quelques R☉ ; petite étoile entièrement détruite, sans reste | **Contradiction, réglée** : second modèle pour les étoiles compactes d'E2.2a, « extrapolé » (§ 1.3 de la note) ; l'éclat d'une supergéante attend E2.2b |
| 6 | Énergie de l'explosion : 0,3 à 5 × 10⁴⁴ J | Borne haute de 2,03 × 10⁴⁴ J, pour l'énergie reçue seulement (EVA § 1.7) | Éclat et vitesse : 0,7 × 10⁴⁴ J, valeur typique |
| 7 | La matière met des heures à des jours à atteindre les planètes | Orbites changées d'un coup, à l'instant de l'explosion (EVA § 1.5) | Décalage invisible à l'œil (106 000 km au plus dans les cas calculés) ; phrase prête (§ 1.6 de la note) |
| 8 | Ne traite pas l'effondrement sans explosion | Certaines étoiles s'effondrent sans exploser (EF-56 (5)) | Pas d'animation d'explosion dans ce cas (EF-58 (6)) |
| 9 | L'événement doit enregistrer énergie, masse éjectée, rayon, instant, marque | Prévu : instant, impulsion et marque ; pas l'état de l'étoile avant l'explosion | **Ajouté aux lots A3a et A4a** (spec 006, PO-11) |
| 10 | Vitesse et avance à refaire si la plage change | Vitesse maximale et avance de 32 jours inchangées (ADR-0033 § 2) | Calculs du § 4 toujours bons |
| 11 | Ralenti et recul de la caméra | Avance longue et bond : rien n'est montré, aucun arrêt (EF-63, EF-67) | Ni animation, ni ralenti, ni recul pendant une avance ou un bond (EF-58 (8)) |
| 12 | — | L'événement d'impact ne garde que deux identifiants : ni tailles, ni masses, ni direction d'arrivée | À ajouter en E2.3, champs facultatifs ; un impact enregistré avant n'aura pas d'animation complète |

**Ordres de grandeur du § 2 corrigés** (astrophysicist, 2026-12-27) : à 1 an/s, la matière atteint 1 au en moins de 0,1 image, pas 2 ; les délais dépendent de l'étoile (Soleil : 3,8 h à 1 au et 4,8 j
à 30 au ; 15 M☉ : 14 h et 17,7 j) ; pour une étoile d'E2.2a, l'éclat culmine entre 17 et 118 jours et la surface lumineuse atteint 34 à 70 au ; « ≈ 2 semaines » ne vaut que pour une supergéante,
qui a aussi un premier pic visible en moins d'une heure ; la gerbe d'un météore monte plus haut que son cratère, visibilité à fixer.

À dire au cadrage : « Détruire » n'a pas été cité dans le choix du ralenti ; par défaut, comme la marée, pas de ralenti.

## 9. Choix de l'owner (2026-12-25 ; D187 à D190)

| # | Question | Choix |
|---|---|---|
| 1 | Planète détruite par collision (§ 3) | **A** : destruction, puis astre reformé en fusion, mention « estimation » |
| 2 | Ralenti automatique (§ 4) | Impacts (D173) **et supernova** ; pas la déchirure par marée |
| 3 | Supernova (§ 5) | Recul et placement **automatiques** de la caméra, sans bouton, puis caméra libre |
| 4 | Impacts montrés (§ 6) | **A** : le tableau du § 6 ; aucune trace au sol avant E4.1 |

Exigences à jour (EF-57, EF-58, EF-61). Reste à faire : la spec, après E2.2b.
