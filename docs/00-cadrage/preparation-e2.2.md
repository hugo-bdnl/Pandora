# Préparation du cadrage d'E2.2 « Astres vivants »

> **Document remplacé le 2026-12-24** par [perimetre.md § E2.2a](perimetre.md#e22a--événements-visiteurs-et-avance-longue) et [§ E2.2b](perimetre.md#e22b--vie-des-étoiles-et-bonds), et par [exigences.md § E2.2a et E2.2b](exigences.md#e22a-et-e22b). Décisions : D177 à D182 de [decisions-owner.md](decisions-owner.md). Gardé pour l'historique : ne pas s'y référer pour développer.

_Version : 2026-12-24. Auteur : product-owner. **Rien n'est décidé ici** : tout est `[proposition PO]`, sauf ce qui cite une décision (Dxx) ou une exigence (EF-xx)._
_Choix de modèle physique, formules, seuils et tolérances : `docs/physics/options-e2.2.md` (`astrophysicist`, en cours d'écriture, noté **OPT** ; non lu ici)._

**Pour trancher vite** : lire le § 6. Les questions 1 à 4 fixent la forme du livrable, les questions 5 à 7 son contenu.

| # | Question | Recommandation |
|---|---|---|
| Q1 | Comment faire passer des millions ou des milliards d'années ? | Un « temps long » séparé du temps normal : saut, puis défilement en continu |
| Q2 | Qui vieillit ? | Toute la partie, Soleil compris |
| Q3 | Un ou deux livrables ? | Deux : événements d'abord, temps long ensuite |
| Q4 | Peut-on choisir l'âge d'une étoile à sa création ? | Oui, avec un curseur d'âge |
| Q5 | Que voit-on changer sur les planètes ? | Les planètes créées changent d'aspect, les réelles gardent leur image avec une mention |
| Q6 | Que reste-t-il d'une planète déchirée ? | Un amas de débris sur la même orbite, en attendant les fragments d'E2.4 |
| Q7 | Une supernova peut-elle détruire une planète ? | Oui, si l'énergie reçue dépasse un seuil publié |

## 1. Parcours utilisateur visés

**P1. Vieillir une étoile.** Fiche d'une étoile → « Évolution ». Une frise montre les étapes de sa vie et où elle en est. L'utilisateur choisit un âge, ou une étape
(« Fin de la séquence principale »). Avant de valider, il lit ce qui va changer. Ensuite, taille, couleur, éclat et masse ont changé, et le rapport de système s'ajoute aux rapports.

**P2. Voir les planètes chauffer ou être englouties.** Pendant ce vieillissement, la température d'équilibre de chaque planète suit l'éclat de l'étoile. Les orbites
s'élargissent quand l'étoile perd de la masse. Une planète que l'étoile atteint est absorbée ; le rapport dit laquelle, quand et pourquoi.

**P3. Faire exploser une étoile.** *Naturellement* : une étoile assez massive explose à la fin de sa vie, à la date du modèle. *Sur ordre* : « Forcer une supernova »
sur n'importe quelle étoile, marquée « hors modèle » si elle ne devait pas exploser (D153, D168). Dans les deux cas : masse perdue, reste, orbites défaites, énergie reçue par chaque planète.
En E2.2 cela se lit dans la scène et dans le rapport ; l'animation est en E2.3 (EF-58).

**P4. Une planète déchirée par la marée.** Une planète passe trop près d'un astre massif, ou l'utilisateur force la rupture (EF-59). Elle n'existe plus comme planète.
Le rapport donne la distance, la limite franchie et la masse concernée. L'animation est en E2.3 (EF-57).

**P5. Un visiteur interstellaire.** « Aller à » → ʻOumuamua ou Borisov, à la date de leur passage réel (EF-38). Ou bien créer un visiteur : préréglage, vitesse d'arrivée,
direction, distance minimale au Soleil, aperçu de la trajectoire (EF-39). L'écran montre qu'il n'est pas lié au Soleil et ce qu'il perturbe.

**P6. Lire le rapport de système.** Après tout événement important, un rapport compare le système avant et après : astres disparus, orbites changées, astres libérés,
températures. Il s'ouvre par l'accès unique aux rapports (EF-62, D174) et n'interrompt jamais la simulation (D172).

## 2. Périmètre et découpage

### Dedans

| Élément | Source | Exigence |
|---|---|---|
| Évolution d'une étoile : éclat, rayon, température, masse, étape de vie | D05, D124 | EF-35 |
| Temps long (mécanisme : Q1) | Nécessaire à EF-35 | à créer |
| Vent stellaire : perte de masse et effet sur les orbites | D05 | EF-36 |
| Température des planètes qui suit l'étoile ; planète engloutie | D05 | EF-37 |
| Supernova naturelle ou forcée, conséquences et reste | D153 | EF-56, EF-59 |
| Rupture par marée, naturelle ou forcée | Q7 de `perimetre.md`, EF-59 | à créer |
| Rapport de système | D107 | à créer |
| Visiteurs interstellaires réels et inventés | D07 | EF-38, EF-39 |
| Expliquer pourquoi deux étoiles qui se touchent n'explosent pas, et proposer l'explosion forcée | `SUIVIS.md` § Supernova (owner, 2026-12-24) | EF-56 |

### Dehors

| Élément | Où |
|---|---|
| Animations d'une planète détruite, d'une supernova, d'un impact | E2.3 (D152, D173) |
| Fragments simulés, marées à long terme, queue et dégazage des comètes, fusion réaliste d'étoiles, novae, trou noir actif, sursaut gamma | E2.4 (D159) |
| Éruptions stellaires, perte d'atmosphère, climat, effet d'une supernova sur l'air | Étape 4 (D159) |
| Atmosphère, anneaux, champ magnétique d'un astre créé | Étape 4 (D154) |
| Lumière déviée par un trou noir | Après E3 (`perimetre.md`) |
| Effet sur la vie | E5, E6 |
| Nébuleuse visible autour d'un reste d'étoile | Prévue nulle part : à placer plus tard, pas proposée ici |

### Découpage recommandé (option B de Q3)

La coupure suit la vraie frontière technique : ce qui se passe **à la vitesse normale** d'un côté, ce qui demande le **temps long** de l'autre.
Noms provisoires, à fixer si l'owner retient la scission.

**Premier livrable : événements et visiteurs**

| Lot | Contenu | Dépend de | Détachable |
|---|---|---|---|
| A0 | Fichiers d'E2.1 figés avant tout code ; ADR et banc du temps long, sans interface | — | Non |
| A1 | Rapport de système | A0 | Non : sert à tous les autres |
| A2 | Rupture par marée | A1 | Non : l'animation EF-57 en dépend |
| A3 | Supernova forcée, reste, orbites, énergie reçue | A1 | Non : l'animation EF-58 en dépend |
| A4 | Visiteurs réels (EF-38) et inventés (EF-39) | A0 | **Oui**, sans effet sur le reste |
| A5 | Recette | A1 à A4 | Non |

**Second livrable : vie des étoiles**

| Lot | Contenu | Dépend de | Détachable |
|---|---|---|---|
| B1 | Temps long : saut, date, journal, retour arrière, sauvegarde | A0 | Non |
| B2 | Évolution (EF-35) ; frise de vie ; âge à la création (Q4) | B1 | Non |
| B3 | Vent (EF-36), orbites, planètes englouties | B2 | Non |
| B4 | Températures (EF-37) | B2 | Non |
| B5 | Aspect des planètes créées mis à jour (Q5) | B4 | **Oui** |
| B6 | Supernova naturelle | A3, B2 | Non |
| B7 | Défilement continu (Q1, option C) | B2 à B4 | **Oui** |
| B8 | Recette | tous | Non |

En parallèle : A2 et A4 ; puis B3 et B4 si leurs fichiers sont distincts. L'étude A0 peut continuer pendant A1 à A4, et son résultat est présenté avant B1.

**Avis** : à faire d'un bloc, le livrable est trop gros. Il réunit neuf sujets, dont un changement de la représentation du temps qui touche le monde, l'horloge et les sauvegardes.
**Mieux vaut le scinder.** Conséquence à accepter : la supernova naturelle et le vieillissement arrivent dans le second.

## 3. Brouillon de critères d'acceptation

Repères de travail `b1` à `b29`, pas des identifiants. « `TOL` » = tolérance à créer par `astrophysicist`. Les nombres sans source sont des `[proposition PO]`.

| # | Exigence | Critère | Lot | Vérif. |
|---|---|---|---|---|
| b1 | EF-35 | Étoiles créées de trois masses au moins, choisies dans OPT, à cinq âges chacune : éclat, rayon et température égaux au modèle publié à `TOL` | B2 | T |
| b2 | EF-35 | Étoile hors du domaine de masse du modèle : vieillissement possible, valeurs marquées « extrapolé » (D27) | B2 | T |
| b3 | EF-35 | Soleil réel non vieilli : éclat, rayon et température nominaux inchangés au bit près ; Soleil vieilli puis annulé : retour aux mêmes bits | B2 | T |
| b4 | EF-35 | Étape de vie affichée en FR et en EN, avec la source du modèle (EF-44), et juste de part et d'autre de chaque changement d'étape | B2 | T |
| b5 | Temps long (à créer) | Avancer de N ans en une fois ou en dix fois donne le même état d'étoile, à `TOL` | B1 | T |
| b6 | Temps long | Avancer de 1 an, de 10⁶ ans et de 10⁹ ans : résultat visible en ≤ 2 s sur la machine de référence, médiane de 20 | B1 | M |
| b7 | Temps long | Même journal rejoué deux fois, à 1 et 6 fils : état bit-identique (ENF-08) | B1 | T |
| b8 | Temps long | Avant validation, l'écran annonce ce qui n'est pas calculé pendant la période (positions exactes, rencontres, marées) ; après, les positions portent « estimé » | B1 | T |
| b9 | Temps long | Un événement planifié dans la période sautée est annoncé avant validation, puis noté « ignoré » avec son motif ; jamais perdu en silence | B1 | T |
| b10 | EF-36 | Masse perdue par l'étoile sur une période égale au modèle à `TOL` ; affichée dans la fiche | B3 | T |
| b11 | EF-36 | Demi-grand axe d'une planète d'essai après une perte de masse lente égal à la solution publiée à `TOL` | B3 | T |
| b12 | EF-37 | Température d'équilibre d'une planète à cinq âges de son étoile : formule d'EF-53 appliquée à l'éclat du moment, à `TOL-82` ; mention « sans atmosphère » conservée | B4 | T |
| b13 | EF-37 | Étoile dont le rayon atteint l'orbite d'une planète : planète absorbée, masse et quantité de mouvement conservées à `TOL-21`, rapport qui nomme la cause | B3 | T |
| b14 | EF-37 | Planète créée réchauffée au-delà d'un palier d'aspect : surface refaite avec la même graine, bit-identique après rechargement (ENF-23) | B5 | T, D |
| b15 | EF-56 (1) | Étoile assez massive : explosion à la date du modèle à `TOL` ; étoile sous le seuil : aucune explosion naturelle jusqu'à la fin de sa vie | B6 | T |
| b16 | EF-56 (2), EF-59 | Explosion forcée : commande en deux clics depuis la fiche ; marque « hors modèle » sur l'événement, au journal et sur le reste si le modèle ne la prévoyait pas | A3 | T |
| b17 | EF-56 (3) | Masse avant = reste + masse perdue, à `TOL` ; orbite d'une planète d'essai après l'explosion égale à la solution publiée à `TOL`, un cas lié et un cas libéré | A3 | T |
| b18 | EF-56 (4) | Énergie reçue par chaque planète égale au modèle à `TOL` ; doubler la distance la divise par quatre | A3 | T |
| b19 | EF-59 (3) | Partie jouée 100 ans sans commande de l'utilisateur : aucun événement marqué « forcé » | A3 | T |
| b20 | Rupture (à créer) | Planète d'essai dont l'orbite passe la limite retenue par OPT : rupture à l'instant du franchissement ; orbite 1 % au-dessus : aucune rupture sur 10 ans | A2 | T |
| b21 | Rupture | Masse et quantité de mouvement conservées à `TOL` ; l'astre n'est plus présenté comme une planète ; aucun petit corps qui tient par sa cohésion n'est rompu (règle OPT) | A2 | T |
| b22 | Rupture | Partout où la rupture est simulée, le texte « rupture par marée non simulée » (EF-29b) disparaît | A2 | T |
| b23 | EF-38 | Chaque visiteur réel retenu : date et distance de leur passage au plus près du Soleil égales à JPL Horizons à `TOL` ; source affichée | A4 | T |
| b24 | EF-39 | Visiteur créé par vitesse d'arrivée, direction et distance minimale : valeurs relues sur sa trajectoire égales à la saisie à `TOL` ; orbite liée refusée avec un message | A4 | T |
| b25 | Rapport de système (à créer) | Pour chaque astre : présent, absorbé, détruit ou libéré ; orbite, distance et température avant et après. Valeurs égales à l'état du monde aux deux instants | A1 | T |
| b26 | Rapport de système | Accessible par « Rapports » sans modifier la liste (EF-62 (3)) ; ni pause ni fenêtre ouverte seule (D172) | A1 | T |
| b27 | EF-08, EF-15 | Vieillissement, supernova, rupture : annulation → état bit-identique à celui sans l'événement ; retour arrière puis reprise → même hachage | A2, A3, B1 | T |
| b28 | Sauvegarde (à créer) | Partie, scénario et système isolé d'E2.1 figés : chargés sans message, état bit-identique ; partie enregistrée après 10⁹ ans puis rechargée : état identique | A0, B1 | T |
| b29 | ENF-01, ENF-27 | Scène de référence d'E2.1 : seuils de D151 toujours tenus ; 60 images par seconde pendant un défilement continu (B7) | A5, B8 | M |

## 4. Conséquences sur l'existant

### Sauvegardes
- **Compatibilité.** Règle d'ADR-0032 point 7 : aucun événement livré ne change de version sans migration. L'âge, l'étape de vie et la masse perdue entrent donc en champs nouveaux et facultatifs.
- **Étoiles déjà créées.** Elles n'ont pas d'âge, et leurs valeurs viennent d'une relation moyenne qui mélange des âges variés (`etoiles.md`). Un modèle d'évolution donnera
  d'autres chiffres à la même masse. Règle de raccord à choisir par OPT. Contrainte produit : une étoile ne change pas d'éclat au simple chargement d'une partie.
- **Date.** Le format, le chargement et l'horloge refusent aujourd'hui toute date hors de 1976 à 2076. Le nombre qui porte la date perd en finesse quand il grandit : pas de 4 s à un milliard
  d'années, de 64 s à dix milliards (calcul). Il faut une origine de temps déplaçable : ADR nécessaire.
- **Données des visiteurs réels.** Les ajouter au jeu d'astéroïdes changerait son empreinte, enregistrée dans chaque partie. Mieux vaut un fichier séparé (même prudence que D164 dans `SUIVIS.md`).

### Retour arrière et annulation
- Un vieillissement est un événement du journal : il s'annule et se rejoue (ADR-0021). Il se calcule en une fois ; son rejeu ne coûte donc rien de sensible.
- Le coût d'une annulation reste celui des années simulées normalement depuis l'événement.
- « Aller à une date » garde son sens (D57) : retour au ciel réel, modifications perdues après confirmation. C'est **une autre commande** que « Vieillir ». Noms et emplacements bien distincts.
- La fin de vie d'une étoile, une rupture naturelle et un engloutissement sont des conséquences : on annule leur cause (D54).

### Interface du temps
- La vitesse normale reste plafonnée à 1 an/s (D73, non rouverte). Le temps long est un mode à part, visible en permanence quand il est actif.
- Au-delà de 2076, la date se lit « présent + 3,2 millions d'années ». Jour et heure n'y ont plus de sens.
- Textes d'E2.1 à revoir : « sans évolution » (TX-16) et « rupture par marée non simulée » (EF-29b).

### Physique et performance
- **Le système solaire non modifié ne doit pas changer d'un bit.** Appliquer le vent du Soleil au temps normal changerait toutes ses trajectoires, donc les parties et les preuves d'E1.2.
  Proposition : vent appliqué en temps normal seulement au-dessus d'un seuil fixé par OPT ; toujours appliqué en temps long.
- **Restes très compacts.** Une étoile à neutrons ou un trou noir permettent des orbites très serrées, donc des pas de calcul très courts. L'avertissement de ralentissement (EF-50) et D163 s'appliquent.
- **Forte perte de masse.** Elle relance le calcul des 10⁴ astéroïdes, comme une étoile ajoutée ou retirée (D61, D167). À mesurer au lot A3.
- **Astre très grand.** Une étoile géante peut remplir l'écran et contenir la caméra. Altitude minimale et vol sont à adapter.
- **Orientation des planètes.** Les formules d'axes et de rotation sont faites pour notre époque. Leur emploi à des millions d'années est à trancher par OPT.

## 5. Risques

Identifiants à créer au cadrage.

| Risque | Prob. | Impact | Parade |
|---|---|---|---|
| **Temps long** plus lourd que prévu : date, horloge, sauvegarde et journal touchés ensemble | Élevé | Élevé | Étude et ADR dès A0 ; scission (Q3) ; défilement continu détachable |
| **Modèle d'évolution** sans source libre couvrant toutes les masses et toutes les étapes | Moyen | Élevé | OPT avant la spec ; masses hors domaine marquées « extrapolé » (D27) ; licence vérifiée avant ajout (ENF-14) |
| **Rupture de valeurs** entre les étoiles d'E2.1 et le nouveau modèle | Élevé | Moyen | Règle de raccord unique ; fichiers d'E2.1 figés ; test b28 |
| **Fausse précision** : positions des planètes après des millions d'années prises pour vraies | Élevé | Moyen | Marque « estimé », annonce avant validation (b8), rapport |
| **Système solaire modifié sans le vouloir** par le vent ou l'horloge | Moyen | Élevé | Test au bit près contre E2.1 à chaque lot |
| **Débit effondré** autour d'un reste compact ou après une explosion | Moyen | Moyen | Mesure en A3 ; avertissement EF-50 ; ralentissement en douceur (D163) |
| **Déception visuelle** : une supernova qui se lit surtout dans un rapport avant E2.3 | Élevé | Moyen | Le dire à l'écran et à l'owner ; E2.3 suit directement (D152) |
| **Périmètre qui enfle** : fragments, marées, novae demandés en route | Élevé | Moyen | Liste fermée ; renvoi à E2.4 (D159) |
| **Ruptures abusives** : l'avertissement actuel se déclenche même pour un météore de 10 m (`SUIVIS.md`) | Élevé | Moyen | Critère de cohésion par OPT ; test b21 |

## 6. Questions à l'owner

Effort relatif, non chiffré en jours. « Réversible » = facile à changer plus tard.

### Q1. Comment faire passer des millions ou des milliards d'années ?
La simulation calcule chaque orbite pas à pas, à 1 an par seconde au plus. À cette vitesse, un million d'années prend plus de 11 jours, et un milliard plus de 31 ans.
Il faut donc une seconde façon de faire passer le temps : on calcule l'étoile et la forme des orbites, plus chaque tour de chaque planète.

| Option | Réalisme | Performance | Effort | Réversibilité |
|---|---|---|---|---|
| **A. Curseur d'âge** : on change l'âge de l'étoile, la date et les orbites ne bougent pas | Faible : étoile vieille dans un système resté jeune | Instantané | Faible | Bonne |
| **B. Saut** : « avancer de 2 milliards d'années », on arrive directement au résultat | Bon : étoile, orbites, températures avancent ensemble ; positions des planètes estimées | Une ou deux secondes visées | Moyen à élevé | Moyenne : change les sauvegardes |
| **C. Saut et défilement** : B, plus un mode où l'on regarde l'étoile grossir et les planètes chauffer, que l'on arrête quand on veut | Comme B | Comme B, plus l'image à tenir à 60 par seconde | Élevé | Comme B ; le défilement se détache |

**Recommandation : C, en livrant d'abord B.** C'est le même calcul ; le défilement ne fait que le montrer, et c'est lui qui donne le plaisir de voir vivre une étoile.
S'il coûte trop, il se reporte sans rien perdre du reste. A est écartée : elle ne montre pas de vraies conséquences.

### Q2. Quand le temps long passe, qui vieillit ?
Si vous vieillissez une étoile que vous avez créée, le Soleil et la Terre peuvent vieillir avec elle ou rester à aujourd'hui.
Le programme fait avancer tous les systèmes à la même date (ADR-0013).

| Option | Réalisme | Performance | Effort | Réversibilité |
|---|---|---|---|---|
| **A. Toute la partie, Soleil compris** | Fort : une seule date pour tous ; on peut voir la fin du Soleil et de la Terre | Bonne | Moyen | Bonne |
| **B. Seulement le système de l'étoile choisie** | Faible : deux dates en même temps ; impossible pour une étoile créée près du Soleil | Bonne | Élevé | Faible |
| **C. Tous les astres sauf le Soleil**, figé tel quel | Faible, mais le système solaire réel reste intact | Bonne | Moyen | Bonne |

**Recommandation : A.** C'est simple à comprendre et physiquement cohérent. Le vrai ciel n'est jamais perdu : on annule, ou on revient à une date réelle (D57).

### Q3. Un grand livrable, ou deux plus petits ?
E2.2 réunit neuf sujets. Certains fonctionnent à la vitesse normale (explosion forcée, rupture, visiteurs, rapport) ; les autres attendent tous le temps long.

| Option | Réalisme | Performance | Effort | Réversibilité |
|---|---|---|---|---|
| **A. Un seul livrable** | Identique à la fin | Une campagne de mesure | Le plus long avant de pouvoir jouer | — |
| **B. Deux : événements et visiteurs, puis vie des étoiles** | Identique à la fin | Deux campagnes | Un peu plus de recette ; version jouable bien plus tôt | Bonne |
| **C. Deux, vie des étoiles d'abord** | Identique à la fin | Deux campagnes | Commence par le plus risqué ; première version jouable plus tardive | Bonne |

**Recommandation : B.** Vous jouez plus tôt avec les explosions et les ruptures, et le sujet difficile est étudié pendant ce temps au lieu de tout bloquer.
Si vieillir une étoile est ce que vous attendez le plus, C se défend.

### Q4. Peut-on choisir l'âge d'une étoile quand on la crée ?
Aujourd'hui on ne crée que des étoiles ordinaires, en pleine force de l'âge. Les géantes, naines blanches, étoiles à neutrons et trous noirs ne sont pas proposés,
et **aucun livrable ne les prévoit**.

| Option | Réalisme | Performance | Effort | Réversibilité |
|---|---|---|---|---|
| **A. Non** : on crée jeune, puis on vieillit | Fort | Bonne | Faible | Bonne |
| **B. Curseur d'âge à la création** : la masse et l'âge donnent le type d'étoile | Fort : l'étoile est toujours cohérente avec son histoire | Bonne | Moyen | Bonne |
| **C. B, plus la création directe d'étoiles à neutrons et de trous noirs** | Moyen : objets sans histoire | Risque de ralentissement près d'eux | Élevé | Bonne |

**Recommandation : B.** Géantes et naines blanches s'obtiennent alors tout de suite, sans formulaire de plus. Étoiles à neutrons et trous noirs viennent des supernovae ;
leur création directe se décidera au cadrage d'E2.4, qui en a besoin (événements A9 et A10).

### Q5. Que voit-on changer sur les planètes ?
La température est calculée, mais l'aspect d'une planète créée est figé à sa création (ADR-0032). La Terre et les autres planètes réelles utilisent de vraies photos.
Sans rien faire, une Terre brûlante garderait donc ses océans bleus.

| Option | Réalisme | Performance | Effort | Réversibilité |
|---|---|---|---|---|
| **A. Chiffres seulement** | Faible à l'œil, honnête avec une mention | Nul | Faible | Bonne |
| **B. Planètes créées redessinées ; planètes réelles inchangées, avec la mention « aspect actuel, non recalculé »** | Bon pour les créées | Quelques secondes par planète, en arrière-plan | Moyen | Bonne |
| **C. Planètes réelles redessinées aussi**, au-delà d'une certaine température | Spectaculaire, mais invente un visage à la Terre avant l'étude du climat | Comme B | Élevé | Moyenne |

**Recommandation : B.** Le générateur sait déjà tenir compte de la température. Pour la Terre, l'aspect juste dépend de l'air et des océans, prévus à l'étape 4.

### Q6. Que reste-t-il d'une planète déchirée par la marée ?
Les vrais fragments, qui orbitent et retombent, sont prévus en E2.4 (D159). D'ici là, il faut décider ce que devient la planète rompue.

| Option | Réalisme | Performance | Effort | Réversibilité |
|---|---|---|---|---|
| **A. Un amas de débris** : la même masse sur la même orbite, présentée comme des débris et non plus comme une planète | Moyen : gravité conservée, dispersion non calculée et dite | Nul | Faible | Très bonne : E2.4 le remplace |
| **B. La planète disparaît**, sa masse va à l'astre qui l'a déchirée | Faible : les débris ne tombent pas tous | Nul | Faible | Bonne |
| **C. Vrais fragments dès maintenant** | Fort | Coût à mesurer | Élevé | Bonne, mais avance une partie d'E2.4 |

**Recommandation : A.** Elle ne détruit ni masse ni mouvement et respecte votre règle « ce qui est au plan n'est pas avancé » (D152).

### Q7. Une supernova peut-elle détruire une planète ?
L'énergie reçue par une planète est divisée par quatre quand la distance double. On peut s'arrêter à ce chiffre, ou en tirer un verdict : intacte, touchée ou détruite.

| Option | Réalisme | Performance | Effort | Réversibilité |
|---|---|---|---|---|
| **A. Chiffres seulement** | Exact mais incomplet : une planète collée à l'explosion resterait entière | Nul | Faible | Bonne |
| **B. Verdict par seuil publié** ; planète détruite traitée comme en Q6 | Bon, si OPT trouve un seuil sourcé | Nul | Moyen | Bonne |

**Recommandation : B**, avec la marque « estimation ». Si aucun seuil publié n'existe, A, et la planète garde la mention « destruction non modélisée ».

## 7. Points mineurs, tranchables par l'orchestrateur

| # | Point | Proposition |
|---|---|---|
| m1 | Niveau de validation | Comme E2.1 (D156) : contrôle complet pour la physique, le déterminisme et la sauvegarde ; une campagne de performance par livrable, quelques captures. Vidéo facultative (D175) |
| m2 | Seuils de vitesse | D151 inchangée ; seul ajout : durée d'un saut (b6) |
| m3 | Explosion ou engloutissement pendant un temps long | Pas d'arrêt d'office (esprit de D172) : ligne au bandeau et rapport. Avant de lancer, un choix « Aller juste avant l'explosion » |
| m4 | Étoile massive que l'on fait exploser avant l'heure | Mention « avancée par vous », sans « hors modèle » : l'étoile devait bien exploser (D153). À confirmer au regard d'EF-59 (2) |
| m5 | Valeur déverrouillée (rayon, température) quand l'étoile vieillit | Elle reste celle de l'utilisateur, marquée « hors modèle », comme après un changement de masse (D158) ; le formulaire propose de la reverrouiller |
| m6 | Changer la masse d'une étoile déjà âgée | Âge conservé, étape de vie recalculée ; modèle à valider par OPT |
| m7 | Événements planifiés dans la période sautée | Annoncés, puis marqués « ignoré » (b9) ; à annuler avant de partir si on y tient |
| m8 | Les 10⁴ astéroïdes pendant un temps long | Orbites conservées, positions « estimées » ; règle exacte : OPT |
| m9 | Lunes réelles après un temps long | Même traitement ; mention « marées à long terme non modélisées » jusqu'à E2.4 |
| m10 | Énergie reçue d'une supernova dans un système isolé | Calculée aussi pour les planètes du système solaire : la lumière traverse, même si l'attraction entre les deux n'est pas calculée (D157) |
| m11 | Déclenchement du rapport de système | Supernova, rupture, engloutissement, temps long, étoile créée ou supprimée ; à la demande pour le reste. Regroupement comme D75 |
| m12 | Visiteurs réels | Présents en permanence sur leur vraie trajectoire, trouvables par la recherche, bouton « Voir le passage » qui utilise le saut de date et son avertissement (D57) |
| m13 | Dégazage de Borisov | Forces non modélisées avant E2.4 (A3, A4) : mention affichée ; tolérance de b23 fixée en conséquence |
| m14 | Préréglages | Terme technique et astre de référence, par exemple « Comète interstellaire · Borisov » ; jamais « comme … » |
| m15 | Emplacement des commandes | « Évolution » et « Forcer une supernova » dans la fiche de l'étoile, « Forcer la rupture » dans celle de la planète, visiteur dans « Créer » ; mêmes formulaires qu'en E2.1 |
| m16 | Apparence d'un trou noir | Disque noir à sa taille physique, sans déviation de la lumière, limite affichée ; marqueur quand il est trop petit |
| m17 | Deux étoiles qui se touchent | Fusion actuelle conservée (EF-25) ; le rapport explique pourquoi il n'y a pas d'explosion et propose de la forcer |
| m18 | Troisième visiteur, 3I/ATLAS, découvert en juillet 2025 ([NASA](https://science.nasa.gov/solar-system/comets/3i-atlas/)) et absent de D07 | L'ajouter si JPL Horizons fournit ses données (à vérifier par `astrophysicist`). Petit ajout au périmètre : à signaler à l'owner en une ligne |

### Écarts relevés dans les documents, à corriger après l'accord de l'owner

| Où | Écart |
|---|---|
| `exigences.md`, Conventions, Synthèse, table des étapes | EF-61 annoncée comme prochain numéro libre, alors qu'EF-61 et EF-62 sont prises ; EF-59 à EF-62 absentes de la ligne « Nouvelle » et de la ligne E2 |
| `perimetre.md`, E2.2 | Rupture par marée et rapport de système n'ont pas d'exigence numérotée |
| `perimetre.md`, E3 | « Temps accéléré par niveaux de fidélité » est rangé en E3, alors qu'EF-35 demande un temps long dès E2.2. Proposition : le vieillissement en E2.2, l'accélération propre aux galaxies en E3 |
| `perimetre.md`, hors périmètre d'E2.1 | Géantes, naines blanches, étoiles à neutrons, trous noirs : renvoyés hors d'E2.1 sans livrable d'accueil (Q4) |
| `exigences.md`, EF-57 | Une planète détruite par une supernova (Q7) n'est pas un déclencheur de l'animation |
| `vision.md` | Aucun critère de succès S2.x pour E2.2, E2.3 et E2.4 |
| `catalogue-evenements.md` | La colonne « Aujourd'hui » décrit E1.2, pas E2.1 |
