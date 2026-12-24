# Guide utilisateur de Pandora (version E1.1)

Pandora est un simulateur du système solaire. Les positions de départ viennent des éphémérides JPL. Les corps s'attirent selon la gravitation réelle. Vous pouvez modifier un corps, créer un météore et regarder ce qui se passe.

Ce guide décrit ce que le produit fait aujourd'hui. Il ne décrit pas ce qui est prévu.

Deux améliorations sont en cours et ne sont pas décrites ici : un marqueur pour les objets créés, et l'atmosphère de la Terre qui suivra le rayon modifié.

## Sommaire

1. [Démarrage et vue de départ](#1-démarrage-et-vue-de-départ)
2. [Caméra](#2-caméra)
3. [Pourquoi on perd le cadrage, et comment retrouver son corps](#3-pourquoi-on-perd-le-cadrage-et-comment-retrouver-son-corps)
4. [Temps](#4-temps)
5. [Sélection et panneau du corps](#5-sélection-et-panneau-du-corps)
6. [Événements](#6-événements)
7. [Ce qu'on voit et ce qu'on ne voit pas](#7-ce-quon-voit-et-ce-quon-ne-voit-pas)
8. [Menu Fichier](#8-menu-fichier)
9. [Langue](#9-langue)
10. [Limites connues](#10-limites-connues)
11. [Annexe pour les développeurs](#11-annexe-pour-les-développeurs)

---

## 1. Démarrage et vue de départ

### Lancer le produit

- Version livrée : lancez `pandora.exe`, à côté des dossiers `data/` et `assets/`.
- Depuis le dépôt, à la racine : `cargo run --locked -p pandora-app --bin pandora`.

Au premier lancement, le dossier `user/` est créé à côté de l'exécutable. Il contient `saves/`, `scenarios/` et `logs/`. Si ce dossier n'est pas modifiable, Pandora utilise `%LOCALAPPDATA%\Pandora\user`.

### Ce que vous voyez au départ

- La caméra tourne autour de la Terre, côté jour.
- La date de départ est autour du 1er janvier 2026. La date exacte est dans la barre du temps.
- Le temps s'écoule à 1 s/s : une seconde simulée par seconde réelle.
- L'échelle est « Réelle » et la caméra est en mode « Orbite ».
- L'interface est en anglais. Voir [Langue](#9-langue).

### Où sont les commandes

| Zone de l'écran | Contenu |
|---|---|
| En haut à gauche | Champ « Rechercher » |
| En haut à droite | Menu « Fichier », bouton « Événements », langue « EN » et « FR », bouton « Crédits » |
| À droite | Panneau « Corps sélectionné » (quand un corps est sélectionné) |
| À gauche, sous la recherche | Panneau « Événements » (quand il est ouvert) et notifications |
| En bas à gauche | Panneau « Vue » : « Caméra » et « Échelle » |
| En bas, au centre | Barre « Temps » : date, pause, vitesse, saut dans le temps, retour arrière |

Les clics et la molette sur un panneau n'agissent pas sur la caméra.

---

## 2. Caméra

### Les trois modes

Le mode se choisit dans le panneau « Vue », ligne « Caméra ».

| Mode | Ce que fait la caméra |
|---|---|
| Orbite | Elle tourne autour d'une cible. Sa direction reste fixe par rapport aux étoiles. |
| Suivi | Elle suit la cible. Le Soleil reste fixe à l'écran. |
| Libre | Elle se déplace comme un vaisseau. Elle ne suit plus aucun corps. |

Passer d'Orbite à Suivi, ou l'inverse, sur la même cible ne change ni la cible ni la distance.

### Commandes

Les touches sont repérées par leur position sur le clavier. Sur un clavier AZERTY, ce sont les touches qui sont au même endroit que W, A et Q d'un clavier QWERTY.

| Commande | QWERTY | AZERTY | En Orbite ou Suivi | En Libre |
|---|---|---|---|---|
| Glisser, bouton gauche | | | Tourne autour de la cible (inclinaison limitée à ±89°) | Regarde autour de soi |
| Glisser, bouton droit ou milieu | | | Quitte le corps : passe en Libre et déplace latéralement | Déplace latéralement |
| Molette | | | Zoom (×1,25 par cran, lissé). Pas plus près que la limite de la cible | Avance ou recule le long du regard |
| Avancer | W | Z | Passe en Libre, puis avance | Avance |
| Reculer | S | S | Passe en Libre, puis recule | Recule |
| Gauche | A | Q | Passe en Libre, puis va à gauche | Va à gauche |
| Droite | D | D | Passe en Libre, puis va à droite | Va à droite |
| Monter | R | R | Passe en Libre, puis monte | Monte |
| Descendre | F | F | Passe en Libre, puis descend | Descend |
| Roulis à gauche | Q | A | Tourne l'image (1 rad/s). Ne quitte pas le corps | Tourne l'image |
| Roulis à droite | E | E | Tourne l'image. Ne quitte pas le corps | Tourne l'image |
| Maj (Shift) | | | Sans effet seule | Multiplie par 10 la vitesse de déplacement des touches de déplacement |
| Échap | | | Sans effet, sauf pendant un vol | Sans effet, sauf pendant un vol |
| Clic bref, bouton gauche | | | Sélectionne un corps ou son marqueur. Ne déplace pas la caméra | Idem |
| Double-clic | | | Rien | Rien |

Pendant un vol de la caméra (voir plus bas), toute commande de caméra interrompt le vol. Échap l'interrompt aussi. Dans un formulaire d'événement, Échap ferme le formulaire.

Un clic bref sélectionne. Il ne déplace jamais la caméra. C'est la cause la plus fréquente de confusion : voir la [section 3](#3-pourquoi-on-perd-le-cadrage-et-comment-retrouver-son-corps).

### Aller vers un corps

1. Cliquez dans le champ « Rechercher » (indication : « Nom d'un corps… »).
2. Tapez un nom, en français ou en anglais.
3. Cliquez une suggestion, ou appuyez sur Entrée pour prendre la première.

La caméra vole vers le corps, en 2 à 6 secondes. Elle arrive en mode « Suivi ». Le corps est cadré au tiers de la hauteur de l'écran. Si rien ne correspond, le message « Aucun corps correspondant. » s'affiche.

Autre chemin : dans le journal des événements, le bouton « Aller à » vole vers l'objet de l'événement.

### Boutons « Orbite » et « Suivi »

Ces boutons prennent comme cible :

1. la cible actuelle, s'il y en a une ;
2. sinon, la dernière cible suivie ;
3. sinon, le corps le plus proche.

Ils ne prennent jamais le corps sélectionné par un clic.

> Deux améliorations sont en cours (marqueur des objets créés, atmosphère de la Terre qui suit le rayon modifié). Leur comportement final n'est pas décrit ici.

---

## 3. Pourquoi on perd le cadrage, et comment retrouver son corps

Tous les cas ci-dessous sont normaux. Ils viennent des règles de la caméra.

| Ce que vous avez fait | Ce que vous voyez | Explication |
|---|---|---|
| Cliquer un corps | Le panneau s'ouvre, la caméra ne bouge pas | Un clic sélectionne seulement. La caméra suit un corps seulement après un vol (recherche, « Aller à ») ou au démarrage. |
| Passer en « Libre » (bouton, glisser droit, touches de déplacement) | Le corps sort de l'écran | La caméra reste fixe dans l'espace, mais le corps avance (la Terre va à environ 30 km/s). À vitesse du temps élevée, il sort du champ en une fraction de seconde. |
| Revenir en « Orbite » ou « Suivi » depuis « Libre » | Le corps n'est plus qu'un point | La caméra se tourne vers la dernière cible suivie, qui peut être loin. La distance reste celle de la caméra. |
| Passer de « Réelle » à « Agrandie » | La caméra recule d'elle-même, le corps remplit l'écran | Les corps sont agrandis 20 fois. La caméra ne peut pas être plus près que 400 km de la surface agrandie de la Terre (0,1 rayon pour les autres corps). Si elle était plus près, elle recule seule en environ 0,5 s. En « Libre », la poussée est instantanée. |
| Passer de « Agrandie » à « Réelle » | Le corps rétrécit, comme un dézoom | La caméra ne bouge pas. Le corps devient 20 fois plus petit à l'écran. Zoomez à la molette. |

### Retrouver son corps

1. Mettez le temps en pause si le corps file (bouton « Pause »).
2. Tapez son nom dans « Rechercher », puis Entrée.
3. Attendez la fin du vol : la caméra est en « Suivi » sur ce corps.
4. Réglez la distance à la molette.

Pour un corps créé par vous : utilisez le bouton « Aller à » de la ligne du journal. Voir la [section 6](#6-événements).

> Deux améliorations sont en cours (marqueur des objets créés, atmosphère de la Terre qui suit le rayon modifié). Leur comportement final n'est pas décrit ici.

---

## 4. Temps

Tout se passe dans la barre « Temps », en bas de l'écran.

### Pause et reprise

Le bouton « Pause » arrête le temps. Il devient « Reprendre ».

### Voir la vitesse du temps

La vitesse est le temps simulé par seconde réelle. Elle est affichée de deux façons :

- le cran actif est surligné parmi les boutons de vitesse (après le mot « Vitesse ») ;
- la valeur est écrite à côté du curseur, par exemple en « s/s », « min/s », « h/s », « j/s », « sem/s » ou « an/s ».

Il y a sept crans, de 1 s/s à 1 an/s : 1 s/s, 1 min/s, 1 h/s, 1 j/s, 1 sem/s, 30 j/s, 1 an/s. Le curseur est logarithmique et va aussi de 1 s/s à 1 an/s. Le temps ne s'écoule jamais à l'envers : pour reculer, utilisez les boutons de retour arrière.

Si la simulation ne suit pas la vitesse demandée, la mention « Simulation en retard » apparaît en orange près de la date. Dans ce cas, la date affichée est bornée.

### Date affichée

La date présente est affichée en UTC, à gauche de la barre.

### Saut dans le temps

Le saut est dans la deuxième ligne de la barre « Temps ».

1. Écrivez la date dans le champ « Aller à la date (UTC) », au format `AAAA-MM-JJ hh:mm:ss`.
2. Cliquez « Aller », ou appuyez sur Entrée.

Pandora recalcule alors les positions depuis les éphémérides. Une barre « Recalcul en cours… » indique l'avancement.

Un saut efface vos modifications : événements appliqués, événements en attente et objets créés. Si vous en avez, une notification demande confirmation. Cliquez « Confirmer le saut » pour continuer. Le texte de la notification donne le nombre d'événements et d'objets qui seraient perdus.

Une date mal écrite est refusée avec le message « Format de date invalide. Attendu : AAAA-MM-JJ hh:mm:ss (UTC). ». Les dates avant 1972 sont refusées. Les dates hors de la plage prise en charge sont refusées, avec la plage dans le message.

### Retour arrière

Les boutons « −1 h », « −1 j » et « −30 j » reviennent dans l'historique enregistré. Vos événements sont conservés : ils redeviennent « Planifié » s'ils sont après la nouvelle date. Les boutons sont grisés tant qu'il n'y a pas d'historique.

Après le chargement d'une partie, on ne peut pas revenir avant l'instant chargé. Voir la [section 8](#8-menu-fichier).

---

## 5. Sélection et panneau du corps

### Sélectionner un corps

- Cliquez le corps ou son marqueur dans la scène, ou
- cherchez-le par son nom dans « Rechercher » (cela vole aussi vers lui).

Le panneau « Corps sélectionné » s'ouvre à droite. Pour le fermer, cliquez « Fermer ».

### Contenu du panneau

En haut : « Catégorie », « Région » et « Fidélité » (« N-corps », « Analytique » ou « Figé »). Puis les lignes suivantes, chacune avec son badge :

- « Nom » ;
- « Masse » (ou « Masse du système (lunes comprises) » pour un barycentre) ;
- « Rayon » ;
- « Vitesse héliocentrique » ;
- « Distance au Soleil » ;
- « Luminosité » et « Température effective », quand elles existent.

Si l'état affiché n'est pas exactement celui de la date, la vitesse et la distance sont précédées de « ≈ ». Un message précise : « État approché : la dernière image publiée, pas la date affichée exacte. »

### Les badges

Chaque ligne porte un badge. Cliquez-le pour voir la source ou le calcul.

| Badge | Sens |
|---|---|
| Réel | Donnée mesurée, avec sa source, sa licence et sa date d'extraction |
| Dérivé | Calculé à partir d'autres valeurs, avec le modèle et les données utilisées |
| Généré | Produit par un générateur, avec sa version et sa graine |
| Créé | Objet créé par un événement de l'utilisateur |
| Modifié | Valeur changée par un événement. Le détail donne la loi et la valeur d'origine |
| Estimé | Loi d'échelle, non simulée |
| Spéculatif | Hors du domaine de validité du modèle, avec la raison |

La vitesse et la distance sont toujours « Dérivé » : elles sont calculées par le modèle de la région.

### Boutons d'événement

En bas du panneau : « Modifier… », « Supprimer… » et « Viser ce corps… ». Les deux premiers n'existent pas pour un objet statique. Voir la [section 6](#6-événements).

---

## 6. Événements

Un événement est un changement que vous faites dans la simulation : créer un corps, en modifier un, en supprimer un, changer la fidélité d'une région. Pandora garde la liste de vos événements dans le journal.

### Ouvrir le panneau

Cliquez « Événements », en haut à droite. Le panneau a deux onglets : « Créer » et « Journal ».

### Les types d'événements

| Type (journal) | Comment le créer |
|---|---|
| Création : étoile, Création : planète | Onglet « Créer », boutons « Créer une étoile » et « Créer une planète » |
| Création : astéroïde, Création : météore | Onglet « Créer », boutons « Créer un astéroïde » et « Créer un météore », ou bouton « Viser ce corps… » du panneau du corps |
| Modification d'un corps | Bouton « Modifier… » du panneau du corps |
| Suppression d'un corps | Bouton « Supprimer… » du panneau du corps |
| Changement de fidélité | Onglet « Créer », section « Avancé », bouton « Fidélité de la région » |
| Impact | Créé par la simulation, pas par vous |
| Rupture par marée (avertissement) | Créé par la simulation, pas par vous |

### Le temps pendant la saisie

À l'ouverture d'un formulaire, le temps se met en pause. La mention « Le temps est en pause pendant la saisie. » s'affiche. Quand vous validez ou fermez le formulaire, le temps repart. Il ne repart pas si vous avez vous-même touché au temps pendant la saisie (pause, vitesse, saut, retour arrière).

### Le champ « Quand »

Chaque formulaire a un champ « Quand » :

- « Maintenant » : l'événement a lieu à la date affichée ;
- « À la date » : l'événement a lieu à la date que vous écrivez (UTC, `AAAA-MM-JJ hh:mm:ss`).

Une date dans le futur donne un événement « Planifié ». Il s'applique quand le temps atteint cette date.

Une date dans le passé est refusée : « La date de l'événement précède la date affichée : un événement ne peut pas changer le passé. » La date affichée elle-même est acceptée. Pour agir sur le passé, faites d'abord un retour arrière, puis créez l'événement.

Position et vitesse d'un corps ne se modifient que « Maintenant ». Un événement daté remplacerait tout l'état. Un message l'explique dans le formulaire.

### Créer un météore

1. Cliquez « Événements », onglet « Créer », puis « Créer un météore ».
2. « Créer un astéroïde » ouvre le même formulaire, avec le préréglage de l'astéroïde.
3. Gardez ou changez le « Nom ». Par défaut, c'est le nom du type.
4. Au besoin, partez d'un préréglage (voir « Préréglages de création ») ; sinon réglez « Masse » (kg) et « Rayon » (m pour un météore, km pour un astéroïde). Le préréglage du météore est un rayon de 10 m et une masse volumique de 3 000 kg/m³, soit environ 12 600 tonnes.
5. Choisissez la « Trajectoire » (voir ci-dessous).
6. Réglez « Quand ».
7. Cliquez « Créer ».

Le formulaire s'ouvre à gauche, à la place du menu, comme celui d'une planète. Sans rien changer, l'astre part sur une orbite presque circulaire autour du Soleil, à 2,7 au, dans la ceinture d'astéroïdes.

Une grande masse affiche à côté sa valeur en puissance de dix, précédée du signe « = ». Un champ invalide affiche son message en rouge, et le bouton ne crée rien.

#### Les préréglages

| Type | Rayon | Masse |
|---|---|---|
| Météore | 10 m | Boule de 3 000 kg/m³ |
| Astéroïde | 1 km | Boule de 3 000 kg/m³ |
| Planète | Rayon de la Terre | Masse de la Terre |
| Étoile | Rayon nominal du Soleil | Masse nominale du Soleil |

Les préréglages « Planète » et « Étoile » ne servent qu'au tir « Lancer un corps » ; « Créer une planète » et « Créer une étoile » ont leur propre formulaire.

Un météore ou un astéroïde de moins de 10¹⁶ kg est trop petit pour attirer les autres corps : sa masse ne compte que pour l'impact. Au-delà, c'est un corps massif, qui attire les autres. Une planète et une étoile sont toujours massives. Le formulaire affiche l'indication qui correspond à votre masse. Une masse d'étoile hors du domaine du modèle est signalée, sans être bloquée.

#### Préréglages de création

Vous n'avez pas besoin de connaître la masse d'un astre pour en créer un. En haut de « Nouvelle étoile », « Nouvelle planète », « Nouvel astéroïde » et « Nouveau météore », la rubrique « Préréglages » propose des astres connus :

| Formulaire | Préréglages | Champs remplis |
|---|---|---|
| Étoile | six, de la naine rouge (Lalande 21185) au type O (10 Lacertae) | masse |
| Planète | Mars, Terre, Kepler-10 b, Neptune, Saturne, Jupiter | masse, glace, gaz |
| Astéroïde | Bennu, Éros, Chicxulub, Vesta, Cérès | masse, rayon |
| Météore | 2008 TC3, Tcheliabinsk, Toungouska, Canyon Diablo | masse, rayon |

- Un préréglage remplit les champs, il ne reproduit pas l'astre : le rayon et la température d'une étoile, le rayon d'une planète viennent des lois du créateur. Le nom que vous donnez n'est pas remplacé. Le préréglage reste marqué tant que ses valeurs ne changent pas.
- **La comparaison** dessine le corps et un objet familier (Soleil, Terre, autobus, tour Eiffel, Everest, Lune, etc.) à la même échelle, avec le rapport des diamètres. Une forme trop petite pour être vue est signalée, jamais grossie.
- **La phrase** décrit le résultat pour les valeurs en cours. Pour un astéroïde ou un météore, elle décrit un impact sur la Terre réelle : Pandora ne simule pas l'atmosphère, le corps atteint toujours le sol.
- **Le curseur** change la masse d'une étoile ou d'une planète, ou le diamètre d'un petit corps (à masse volumique constante). Les champs précis, en dessous, vont au-delà de ses limites.
- Les masses d'étoile et de planète se saisissent en masses solaires et en masses terrestres. « au » est l'unité astronomique, la distance Terre-Soleil, environ 150 millions de km. La masse d'un petit corps peut s'écrire « 7,327 × 10¹⁰ » ou « 7,327e10 » (kg).
- Les sources des valeurs sont citées dans les crédits.

#### Les trois trajectoires

| Trajectoire | Sens |
|---|---|
| Libre | Vous écrivez la position (au) et la vitesse (km/s) depuis le centre de gravité du système, tout près du Soleil. |
| Relative à un corps | Vous choisissez un « Corps de référence ». La position et la vitesse écrites s'ajoutent à celles de ce corps. La position est en au autour d'une étoile, en km autour d'un autre corps. |
| Visée sur un corps | Vous choisissez où et quand le projectile touche sa cible. Pandora calcule le départ. |

### Viser un impact dans N jours

Deux chemins. Dans « Créer un astéroïde » ou « Créer un météore », choisissez la trajectoire « Visée sur un corps » ; si rien n'est sélectionné, la cible par défaut est la Lune. Ou sélectionnez la cible et cliquez « Viser ce corps… » dans son panneau : le formulaire « Lancer un corps » s'ouvre avec la cible choisie, et son « Type » propose « Météore », « Astéroïde », « Planète » et « Étoile ». Dans les deux cas, la case « Mettre en pause à l'impact » est cochée.

Le sens des champs :

| Champ | Sens |
|---|---|
| « Cible » | Le corps que le projectile doit toucher |
| « Impact après le départ (jours) » | N : nombre de jours entre le départ et l'impact. Le départ est la date de l'événement (« Maintenant » : la date affichée). Défaut : 20. Il doit être positif et d'un an au plus (365,25 jours) |
| « Vitesse d'impact » | Vitesse relative au contact, en km/s. Défaut : 20. Elle doit dépasser la vitesse de libération mutuelle des deux corps, sinon la visée échoue |
| « Direction d'arrivée » | Direction de la vitesse au contact (trois nombres). Elle ne peut pas être nulle. Défaut : (0,3 ; −0,5 ; 0,8) |
| « Angle d'impact » | En degrés, de 0 à 64,1. 0 : choc de face. Plus il est grand, plus le choc est rasant. Défaut : 45 |
| « Côté touché » | Position du point de contact autour de la direction d'arrivée, en degrés. Défaut : 57,3 |
| « Mettre en pause à l'impact » | Quand la date affichée atteint l'impact, le temps se met en pause |

Ce qui se passe quand vous cliquez « Créer » (« Lancer » dans « Lancer un corps ») :

1. Pandora calcule d'où le projectile doit partir pour toucher la cible à la bonne date, avec la gravité de tous les corps.
2. Le météore apparaît à la date de l'événement, déjà lancé vers la cible.
3. Le temps repart. Le météore voyage pendant N jours simulés.
4. À l'impact, le météore fusionne avec la cible. Le temps se met en pause (si la case est cochée), et le rapport d'impact s'ouvre.

Une visée « Maintenant » demande que le temps soit en pause. Sinon, le formulaire refuse et affiche : « Mettez le temps en pause pour appliquer une position, une vitesse ou un tir visé maintenant. » Cliquez « Mettre en pause », puis « Créer ». Le formulaire met déjà le temps en pause à l'ouverture, sauf si vous l'avez relancé.

Si la visée échoue (le projectile toucherait un autre corps d'abord, par exemple), l'événement est refusé et une notification en donne le motif.

Pour passer vite de la création à l'impact, augmentez la vitesse du temps. À haute vitesse, la fin de l'approche peut aller très vite : laissez la case « Mettre en pause à l'impact » cochée.

### Modifier un corps

1. Sélectionnez le corps, puis cliquez « Modifier… ».
2. Changez « Masse », « Rayon », « Position » ou « Vitesse ». Les champs sont préremplis avec les valeurs actuelles.
3. Les unités sont celles de la création : masse en kg (« 5,97217 × 10²⁴ »), rayon en km (en m sous 1 km), position en au, vitesse en km/s. Pour la position et la vitesse, choisissez « Mesuré depuis » : « l'astre central » (défaut) ou « le centre de gravité du système ».
4. Après un changement de masse, choisissez la « Loi de rayon » : « Par défaut », « Densité constante », « Rayon constant », ou « Relation stellaire » (étoiles seulement).
5. Réglez « Quand », puis cliquez « Appliquer ».

Si rien n'a changé, le formulaire affiche « Aucun champ n'a changé. ». Les valeurs changées portent ensuite le badge « Modifié ».

Pour supprimer un corps : « Supprimer… », puis « Supprimer ». Il n'y a pas de confirmation. Le journal permet d'annuler.

Un formulaire « Fidélité de la région » (section « Avancé ») change le niveau de calcul d'une région : « N-corps », « Analytique » ou « Figé ». Le texte d'aide du formulaire détaille chaque niveau.

### Le journal

L'onglet « Journal » liste tous les événements, dans l'ordre. Chaque ligne donne :

- le numéro, la date (UTC) et le type ;
- l'objet concerné, l'origine (« Utilisateur » ou « Simulation ») et le statut.

Les statuts sont « Planifié » (pas encore atteint), « Appliqué » et « Ignoré » (avec le motif).

Les boutons d'une ligne :

| Bouton | Effet |
|---|---|
| « Annuler » | Annule l'événement. La simulation est recalculée sans lui (barre « Recalcul en cours… »). Seulement pour vos événements |
| « Voir le rapport » | Ouvre le rapport de l'événement, s'il en a un |
| « Aller à » | Vole vers l'objet de l'événement |

Un événement de la simulation (un impact, par exemple) ne s'annule pas lui-même. Passez la souris sur « Simulation » : la bulle dit d'annuler l'événement qui l'a causé.

Les avertissements de rupture par marée d'une même paire de corps sont regroupés en une ligne. Cliquez « Afficher les entrées » pour les voir, « Masquer les entrées » pour les replier.

#### Événements « Historique »

Après le chargement d'une partie, les événements d'avant le chargement portent le badge « Historique ». Ils restent visibles, mais ne s'annulent plus : le bouton « Annuler » est remplacé par le badge. Les événements planifiés après l'instant chargé restent annulables, et les nouveaux événements se créent normalement.

### Le rapport d'impact

Le rapport s'ouvre tout seul à l'impact, dans une fenêtre déplaçable. Vous pouvez le rouvrir avec « Voir le rapport » dans le journal. Il n'apparaît pas avant que la date affichée atteigne l'impact.

Le tableau a trois colonnes : « Grandeur », « Valeur » et « Source ». La source est un badge. Cliquez « Détail des sources » pour le détail.

- **Dérivé** : calculé directement à partir de l'état simulé des deux corps. C'est le cas de la vitesse d'impact, de l'angle d'impact, de l'énergie dissipée, de l'équivalent en TNT, de l'énergie potentielle mutuelle, de la variation d'énergie due aux autres corps et du moment cinétique transféré.
- **Estimé** : donné par des lois d'échelle, non simulé. C'est le cas du cratère (diamètre, profondeur, volume, masse excavée), du régime de collision, des masses de débris et de la limite de Roche fluide. Ces valeurs sont des ordres de grandeur.

La section « Mentions » liste les réserves, par exemple « Estimation : les débris sont indicatifs, aucune particule n'est simulée. » ou « Cible à atmosphère : atmosphère non modélisée. ». Quand un cratère n'a pas de sens (cible sans surface solide, par exemple), le rapport donne la raison.

### Les notifications

Les messages du produit s'affichent en bandeau à gauche : « Information », « Avertissement » et « Erreur ». Une information se ferme seule après 8 secondes. Un avertissement ou une erreur reste jusqu'à ce que vous cliquiez « Fermer ». Une notification d'événement propose « Voir le rapport » quand il y en a un.

---

## 7. Ce qu'on voit et ce qu'on ne voit pas

### Un météore est minuscule

Un météore créé (moins de 10¹⁶ kg) est une masse-test. Il est dessiné comme un petit point blanc d'environ 2 pixels, comme les autres petits corps. Il n'a pas de trajectoire dessinée. L'échelle « Agrandie » ne l'agrandit pas.

Avec le préréglage (rayon 10 m), il est invisible en taille réelle depuis une vue de la Lune. Ce n'est pas une panne : c'est sa taille réelle.

### Pas d'effet visuel à l'impact

En E1.1, l'impact ne dessine ni éclair, ni cratère, ni débris. Ce que vous observez :

- le temps se met en pause (si la case est cochée) ;
- le rapport d'impact s'ouvre ;
- le projectile fusionne avec la cible et disparaît.

Le cratère visible au sol est prévu plus tard. Il n'existe pas aujourd'hui.

### Corps créés sans texture

Un corps créé par vous qui n'a pas de texture dans la bibliothèque est dessiné comme une sphère grise unie.

> Deux améliorations sont en cours (marqueur des objets créés, atmosphère de la Terre qui suit le rayon modifié). Leur comportement final n'est pas décrit ici.

---

## 8. Menu Fichier

Le menu « Fichier » est en haut à droite. Il a cinq entrées. Toutes sont grisées pendant une opération sur un fichier (« Opération sur un fichier en cours… »).

### Partie et scénario : la différence

| | Partie | Scénario |
|---|---|---|
| Extension | `.pandora-save` | `.pandora.json` |
| Dossier par défaut | `user/saves/` | `user/scenarios/` |
| Contenu | L'univers tel qu'il est : état de tous les corps, objets créés ou modifiés, journal, date, réglages du temps | Le point de départ et vos événements |
| Chargement | Immédiat, sans recalcul | Recalcul des événements depuis le départ |
| Taille maximale | 32 Mo | 5 Mo |
| Après chargement | Les événements d'avant sont « Historique » et ne s'annulent plus. On ne peut pas reculer avant l'instant chargé | Les événements restent annulables |

Une partie continue exactement comme la simulation d'origine, avec le même programme. Avec un autre programme, l'état est restauré à l'identique, mais la suite peut différer, et un avertissement le dit.

### Les cinq entrées

| Entrée | Effet |
|---|---|
| « Enregistrer la partie… » | Écrit un fichier `.pandora-save` |
| « Charger une partie… » | Remplace l'état actuel par celui du fichier. Passez la souris sur l'entrée : l'aide rappelle que les événements d'avant ne seront plus annulables |
| « Exporter le scénario… » | Écrit un fichier `.pandora.json` |
| « Importer un scénario… » | Remplace l'état actuel par le scénario |
| « Démonstration » | Lance la démonstration (voir plus bas) |

Pandora ouvre la boîte de fichier de Windows. Le dossier proposé est celui de la dernière fois, sinon `user/saves` ou `user/scenarios`. Une notification confirme chaque réussite, par exemple « Partie enregistrée sous … ».

### Confirmations et refus

- **Perte de modifications.** « Charger une partie… », « Importer un scénario… » et « Démonstration » remplacent l'état actuel. Si vous avez créé des événements depuis le dernier enregistrement, une fenêtre demande : « Vos événements ont changé depuis le dernier enregistrement. Continuer et perdre ces changements ? ». Les boutons sont « Continuer » et « Annuler ». Le bouton « Annuler » a le focus : appuyer sur Entrée ne perd rien. Échap ferme sans continuer.
- **Écrasement.** Si le fichier existe déjà : « Le fichier … existe déjà. Le remplacer ? ».
- **Dossier protégé.** On ne peut pas enregistrer dans les dossiers `data/` et `assets/` de l'application. Le message est : « Un fichier ne peut pas être enregistré dans le dossier … de l'application. Choisissez un autre dossier. »
- **Fichier invalide.** Un fichier corrompu, d'une version inconnue ou trop gros est refusé avec un message. L'état actuel reste intact.
- **Autre version du programme.** Un scénario ou une partie enregistré par un autre programme est accepté, avec un avertissement : le résultat peut être différent.

### La démonstration

La démonstration charge une partie livrée dans `data/saves/`, puis tire un météore sur la Lune, comme vous le feriez. Un seul clic suffit. Les étapes affichées sont :

1. « Chargement de la démonstration… »
2. « Vol vers la Lune »
3. « Un météore est lancé sur la Lune »
4. « Le météore file vers la Lune »
5. « Approche finale, temps ralenti »
6. « Rapport d'impact »
7. « Fin de la démonstration »

L'impact tombe 6 heures simulées après le tir. Toute commande de votre part interrompt la démonstration. Si le fichier de démonstration manque, l'entrée est grisée avec le message : « La partie de démonstration est introuvable : elle est livrée avec l'application. »

---

## 9. Langue

En haut à droite, cliquez « EN » ou « FR ». Le changement est immédiat : les panneaux ouverts restent ouverts. La langue par défaut est l'anglais.

La recherche accepte les noms français et anglais, quelle que soit la langue choisie.

Le bouton « Crédits » ouvre « Crédits et licences » : toutes les données et tous les assets, avec leur source et leur licence.

---

## 10. Limites connues

- **Taille des objets créés.** Un météore réaliste est invisible de loin. Voir la section 7.
- **Pas d'effet visuel d'impact.** Seul le rapport l'indique.
- **Cadrage.** Un clic sélectionne sans cadrer, et le passage en « Libre » ou le changement d'échelle peuvent faire perdre le corps. Ces comportements sont décrits à la section 3. Ils sont connus.
- **Atmosphère.** L'atmosphère n'est pas modélisée dans le rapport d'impact : un petit projectile se fragmenterait en altitude, et le cratère est alors surestimé.
- **Collisions.** À l'impact, les deux corps fusionnent toujours. Le régime donné par le rapport est une estimation. Aucun débris n'est simulé.
- **Rupture par marée.** Quand un corps passe sous la limite de Roche, le produit avertit mais ne simule pas la rupture.
- **Masse-test.** Un météore de moins de 10¹⁶ kg n'attire pas les autres corps.
- **Corps massifs.** La modification d'un corps massif n'est pas encore prise en charge dans tous les cas : l'événement peut être ignoré, avec un message.
- **Passé.** Un événement ne peut pas changer le passé.
- **Dates.** Les dates avant 1972 sont refusées. La plage est limitée par les éphémérides.
- **Saut.** Un saut dans le temps efface vos modifications.
- **Parties.** Une partie ne se recharge pas sous une autre disposition d'état sans conversion. Si la conversion ferait perdre de l'exactitude, le chargement est refusé.
- **Jeu de masses-tests.** Si le jeu complet est absent, Pandora charge un petit échantillon et le signale par une notification.
- **Plateforme.** Windows 11 x64.

---

## 11. Annexe pour les développeurs

Ce guide n'est pas une spécification. Pour le détail, voir :

- caméra et navigation : `docs/architecture/plan-u1.md` ;
- temps, panneaux et notifications : `docs/architecture/plan-u2.md` ;
- événements et formulaires : `docs/architecture/plan-u3.md` ;
- fichiers, parties et démonstration : `docs/architecture/plan-u4.md` et `docs/adr/0027-partie-instantanee-etat-complet.md` ;
- format de scénario : `docs/adr/0014-format-scenario-json-versionne.md` ;
- exigences : `docs/00-cadrage/exigences.md` (EF-30, EF-31, EF-31b, EF-32, EF-33) ;
- lois d'impact : `docs/physics/impacts.md` ;
- tir visé : `docs/physics/modele-dynamique.md`.

Libellés : `crates/i18n/locales/fr/main.ftl`. Un libellé cité ici doit rester identique à ce fichier.

Sources de cette version du guide :

- touches : `crates/app/src/nav_input.rs` ;
- panneaux : `crates/ui/src/panels/` ;
- préréglages : `crates/app/src/product_events.rs` ;
- valeurs par défaut du tir visé : `crates/ui/src/panels/event_form/spawn.rs`.
