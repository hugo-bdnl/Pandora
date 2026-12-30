# Préparation du cadrage d'E2.4 : événements extrêmes

_Version : 2026-12-25, rapprochée d'E2.2 le 2026-12-27 (§ 7). Statut : **préparation** ; choix de l'owner au § 9, inscrits (D191 à D194). Les § 1 à 6 ont été
écrits hors du PC, sans voir E2.2 : en cas d'écart, le § 7 fait foi. À relire après E2.2 et E2.3._

## 1. Ce qui est déjà décidé

| Point | Source |
|---|---|
| Neuf sujets : A1 à A4 et A7 à A11 du [catalogue](catalogue-evenements.md) | D159 |
| Tout événement extrême peut être **forcé** par l'utilisateur, marqué « hors modèle » si la physique ne le prévoit pas ; ses conséquences suivent les modèles | D168, EF-59 |
| A2 (marées) et A3 (radiation) sont des effets continus : rien à forcer | Catalogue, `[proposition]` |
| Chaque événement a son effet visuel | D173 |
| Lumière déviée par un trou noir : à évaluer après E3 | `perimetre.md`, hors périmètre |
| Climat, atmosphère et vie : étapes 4 à 6 | `perimetre.md` |

## 2. Le constat : quatre chantiers, pas un livrable

Les neuf sujets n'ont ni la même physique, ni les mêmes prérequis, ni la même taille.

| Partie | Sujets | Ce qu'on pourra faire | Prérequis | Taille estimée |
|---|---|---|---|---|
| **1. Collisions réelles** | A1 fragmentation | Briser deux planètes, voir les morceaux orbiter et retomber, former un anneau ou une lune | Animation d'E2.3 | Grande |
| **2. Comètes et petits corps** | A3 radiation et poussées, A4 activité | Voir une queue de comète naître près du Soleil ; trajectoires de comètes plus justes | Rendu d'effets d'E2.3 | Moyenne |
| **3. Marées et étoiles serrées** | A2 marées, A7 fusion d'étoiles, A8 échange de masse, nova, supernova de naine blanche | Voir une lune s'éloigner, deux étoiles se rapprocher et fusionner | Partie 2 d'E2.2 (vie des étoiles, bonds dans le temps) ; naines blanches | Grande |
| **4. Astres compacts** | A9 fusions d'étoiles à neutrons et de trous noirs, A10 trou noir actif, A11 sursaut gamma | Créer un trou noir, déchirer une étoile, provoquer un sursaut | Astres compacts, **placés dans aucun livrable** | Très grande |

**Trou dans le plan** : naines blanches, étoiles à neutrons et trous noirs sont « hors E2.1 » à la création, et aucun livrable ne les reprend. La supernova d'E2.2
en produira sans doute comme restes. A8, A9 et A10 les exigent : leur création est à inscrire, au début de la partie 3 ou 4.

## 3. Ce que chaque sujet demande

| # | Départ naturel | Ce que « forcer » veut dire `[proposition]` | On voit | Difficulté principale |
|---|---|---|---|---|
| A1 | Régime de collision déjà calculé (EF-28) | Briser une planète sans impact | Fragments, anneau de débris | Nombre de corps (§ 4) |
| A2 | Permanent | Rien à forcer | Presque rien en direct : effet très lent | Échelle de temps (§ 4) |
| A3 | Permanent | Rien à forcer | Rien : trajectoire modifiée | Paramètres JPL déjà connus du projet, forces non branchées |
| A4 | Comète proche du Soleil | Activer une comète ou un astéroïde glacé | **Chevelure et queues** | Rendu ; éclat observé très variable |
| A7 | Contact de deux étoiles | Faire fusionner une paire | Éclat, matière éjectée, étoile nouvelle | Masse perdue et étoile obtenue |
| A8 | Étoile qui déborde vers sa voisine | Nova, supernova de naine blanche | Filet de matière, disque, explosion | Couplage avec l'évolution des étoiles |
| A9 | Paire très serrée | Fusionner la paire | Étoiles à neutrons : éclat ; trous noirs : **presque rien** | Vitesses et pas de temps (§ 4) |
| A10 | Étoile qui passe trop près | Nourrir un trou noir | Disque brillant, étoile étirée | Taille à l'écran (§ 4) |
| A11 | Mort de certaines étoiles, ou suite d'A9 | Déclencher et orienter le jet | Bref éclat, si le jet vise la caméra | Effets utiles surtout sur l'atmosphère et la vie, donc plus tard |

## 4. Les points durs, chiffrés

Calculs de ce document.

- **Fragments.** Avec 300 corps massifs et 10⁴ petits corps, la simulation tient 0,165 an/s (D142), contre 1 an/s visé. Il faut donc peu de fragments « lourds », et
  des débris légers qui subissent la gravité sans l'exercer. Ces derniers existent déjà (masses-tests), mais ne se percutent pas entre eux :
  un anneau se formera, il ne se regroupera pas en lune par ce moyen.
- **Marées.** Leurs effets se comptent en millions d'années et plus. À 1 an/s, un million d'années dure 11,6 jours réels. Sans les bonds dans le temps
  de la partie 2 d'E2.2, A2 sera calculé mais jamais vu.
- **Spirale de deux astres compacts** (formule de Peters 1964, orbite circulaire, à relire). Deux étoiles à neutrons de 1,4 M☉ à 100 000 km fusionnent en ≈ 12 000 ans ; à
  10 000 km, en ≈ 1,2 an, avec un tour toutes les 10 s. Une orbite aussi courte est très loin de ce que le moteur suit à
  grande vitesse : la fin doit être une **formule**, pas une intégration.
- **Précision près d'un trou noir.** Le moteur n'applique la correction relativiste qu'autour de l'astre principal, et avertit hors de son domaine. Elle ne vaut plus rien
  près de l'horizon.
- **Taille d'un trou noir.** 10 M☉ : 30 km de rayon, soit ≈ 0,0004 px à 1 au. Un trou noir d'origine stellaire ne se voit que par sa matière brillante.
  Il déchire le Soleil à ≈ 0,01 au. À un million de M☉, le rayon atteint 0,02 au et la déchirure ≈ 0,47 au : bien plus spectaculaire.

## 5. Choix à trancher

### 5.1 Découpage et ordre

| Option | Contenu | Pour | Contre |
|---|---|---|---|
| **A. Quatre parties livrées l'une après l'autre (retenue)** | Ordre 1, 2, 3, 4 ; version jouable et recette à chaque partie | Un résultat visible à chaque fois ; on peut s'arrêter entre deux ; D159 respectée | E2 dure plus longtemps avant E3 |
| B. Parties 1 à 3 en E2.4, partie 4 après E3 | Trous noirs, fusions compactes et sursauts après la galaxie | Rejoint la lumière déviée, déjà « après E3 » ; E3 arrive plus tôt | Révise D159 ; les événements les plus violents attendent |
| C. Un seul livrable | Tout, une recette | Une seule recette | Très long sans rien à montrer ; risque R34 (projet jamais fini) |

La partie 1 vient d'abord : elle remplace l'« estimation » acceptée en E2.3, où une planète brisée se reforme. La partie 2 ne dépend pas de
l'évolution des étoiles et peut passer devant si E2.2 prend du retard.

### 5.2 Fragmentation (A1)

| Option | Pour | Contre |
|---|---|---|
| **A. Quelques gros morceaux simulés à fond, et un nuage de débris légers (retenue)** | Orbites justes, anneau possible, vitesse tenue | Le nuage ne se regroupe pas tout seul |
| B. Gros morceaux seulement | Simple et rapide | Pas d'anneau, spectacle pauvre |
| C. Collision simulée comme un fluide (méthode SPH) | Le plus réaliste | Autre moteur physique, calcul long, hors du temps réel ; à garder comme référence hors ligne |

Nombre de gros morceaux à fixer par un banc de mesure ; ordre de grandeur proposé : 10 à 30.

### 5.3 Marées (A2)

| Option | Pour | Contre |
|---|---|---|
| **A. Effet calculé en permanence, visible grâce aux bonds dans le temps d'E2.2 (retenue)** | Un seul outil pour les étoiles et les marées | Attend la partie 2 d'E2.2 |
| B. Réglage « marées accélérées », marqué « hors modèle » | Visible tout de suite | Fausse aussi le reste du système ; à expliquer |
| C. Reporter A2 à l'étape 4 | Allège E2.4 | Révise D159 ; pas de rapprochement d'étoiles naturel pour A7 |

### 5.4 Aspect d'un trou noir (A10)

| Option | Pour | Contre |
|---|---|---|
| **A. Disque noir et matière brillante, sans déviation de la lumière, limite affichée (retenue, première version)** | Suit le périmètre actuel | Loin de l'image connue du trou noir au halo déformé |
| **B. Avancer la lumière déviée dans cette partie (retenue, seconde version)** | L'image que tout le monde attend | Chantier de rendu en plus ; révise le périmètre |
| C. Trou noir invisible, effets seuls | Très simple | Décevant |

**Retenu par l'owner : A, puis B.** Deux lots `[proposition]` :
1. disque noir et matière brillante, limite affichée ;
2. lumière déviée : fond d'étoiles déformé, anneau de lumière, disque vu par-dessus et par-dessous. Dernier lot de la partie 4, qui peut se livrer sans lui.

**Référence visuelle (D200)** : observations et simulations scientifiques, pas une illustration. Un trou noir sans matière proche reste un disque noir ; la lumière
déviée n'y change que les étoiles autour.

À prévoir dès le premier lot, pour ne pas le refaire : garder séparés le trou noir, sa matière et le fond de ciel. La difficulté du second est que les
étoiles sont dessinées une à une : les dévier demande soit de déplacer chaque étoile, soit de passer par une image du ciel entier. Un essai comparera les
deux. `perimetre.md` place aujourd'hui la lumière déviée après E3 : ligne à réviser.

## 6. Sources candidates

Titres et auteurs vérifiés sur arXiv ; **contenu non lu**, sauf mention contraire. À relire avant toute spec.

| Sujet | Source |
|---|---|
| A1 | Leinhardt & Stewart 2012, [arXiv:1106.6084](https://arxiv.org/abs/1106.6084), déjà utilisé par `impacts.md` : tailles et vitesses des fragments (éq. 31 à 39) |
| A2 | Mercury-T, Bolmont et al., [arXiv:1507.04751](https://arxiv.org/abs/1507.04751) ; Lu et al., [arXiv:2303.00006](https://arxiv.org/abs/2303.00006) (REBOUNDx : comparaison hors ligne seulement, ENF-15) |
| A3 | Farnocchia et al., effet Yarkovsky mesuré, [arXiv:1212.4812](https://arxiv.org/abs/1212.4812) ; paramètres des comètes : SBDB, déjà utilisé |
| A4 | À chercher : taux de dégazage, forme des queues, éclat |
| A7 | Glebbeek et al., [arXiv:1307.2445](https://arxiv.org/abs/1307.2445) ; cas observé V1309 Scorpii, Tylenda et al., [arXiv:1012.0163](https://arxiv.org/abs/1012.0163) |
| A8 | Novae : Yaron et al., [arXiv:astro-ph/0503143](https://arxiv.org/abs/astro-ph/0503143) ; Chomiuk et al., [arXiv:2011.08751](https://arxiv.org/abs/2011.08751). Transfert de masse et naines blanches : à chercher |
| A9 | Trous noirs : Jiménez-Forteza et al., [arXiv:1611.00332](https://arxiv.org/abs/1611.00332) ; étoiles à neutrons : Radice et al., [arXiv:1809.11161](https://arxiv.org/abs/1809.11161) ; GW170817, [arXiv:1710.05832](https://arxiv.org/abs/1710.05832) |
| A10 | Guillochon & Ramirez-Ruiz, [arXiv:1206.2350](https://arxiv.org/abs/1206.2350) ; Gezari, [arXiv:2104.14580](https://arxiv.org/abs/2104.14580) |
| A11 | Piran, [arXiv:astro-ph/0405503](https://arxiv.org/abs/astro-ph/0405503) ; effets sur l'ozone, Thomas et al., [arXiv:astro-ph/0411284](https://arxiv.org/abs/astro-ph/0411284) |

## 7. Rapprochement avec E2.2 (2026-12-27, orchestrateur)

| # | La préparation dit | E2.2 dit | Conséquence pour E2.4 |
|---|---|---|---|
| 1 | Naines blanches, étoiles à neutrons et trous noirs : dans aucun livrable (§ 2) | **Inexact** : naines blanches par le curseur d'âge en E2.2b (EF-69) ; les deux autres comme restes complets (masse, rayon, température, disque noir) dès E2.2a ; création directe déjà renvoyée à E2.4 (D181) | Prérequis des parties 3 et 4 en grande partie livrés avant |
| 2 | A1 réutilise les fragments de la rupture d'E2.2 | E2.2 ne crée pas de fragments : un ou deux amas, jamais rompus de nouveau (EVA § 2.4) | A1 est à faire en entier, et doit aussi remplacer les amas |
| 3 | Les bonds d'E2.2b rendront les marées visibles (D193) | Un bond garde l'orbite des lunes, « marées à long terme non modélisées » (EF-67 (8)), et tire au sort la forme des orbites (D177) | **Pas gratuit** : la partie 3 devra ajouter les marées au calcul du bond, et accorder orbite tirée au sort et orbite arrondie par les marées |
| 4 | Un million d'années à regarder | Calcul direct sur des millions d'années reporté (D178) | Marées visibles par formule dans le bond, pas par simulation directe |
| 5 | Lumière déviée « après E3 » | Même statut en E2.2a, mention « lumière non déviée » | Révisé par D194 ; la mention reste jusqu'à la partie 4 |
| 6 | Premier lot du trou noir : disque noir | Déjà livré en E2.2a pour un reste (CA-244) | Reste la matière brillante |
| 7 | Poussées des comètes (A3) à brancher | Force mesurée des trois visiteurs codée au lot A5 (EVA § 3.1) | A3 la réutilise ; loin de la date de mesure, position « estimée » |

## 8. Risques propres

- **Taille** : quatre chantiers, dont deux grands et un très grand (R34).
- **Physique hors domaine** : presque tout événement forcé dans le système solaire sera « extrapolé » ; l'affichage doit rester honnête sans tout noyer sous les mentions.
- **Vitesse** : fragments et orbites très courtes menacent les seuils de D151. Un banc d'entrée est à prévoir pour les parties 1 et 4.
- **Attente visuelle** : fusion de trous noirs et marées n'ont presque rien à montrer. À dire à l'owner dès le cadrage.

## 9. Choix de l'owner (2026-12-25 ; D191 à D194)

| # | Question | Choix |
|---|---|---|
| 1 | Découpage (§ 5.1) | **A** : quatre parties successives, version jouable à chacune |
| 2 | Fragmentation (§ 5.2) | **A** : gros morceaux simulés et nuage de débris légers |
| 3 | Marées (§ 5.3) | **A** : calculées en permanence, visibles par les bonds dans le temps |
| 4 | Trou noir (§ 5.4) | **A d'abord, puis B** : sans lumière déviée, puis avec |

Périmètre et exigences à jour. Reste à faire :
le cadrage détaillé de la partie 1. Idée liée : [vues en longueurs d'onde](idee-vues-longueurs-onde.md), utile surtout aux parties 1 et 4.
