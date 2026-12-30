# Démonstrations owner d'E2.2a (CA-251, CA-223)

Produit : `D:\Projects\Pandora-jeu\Pandora-0.3.0-demo\pandora.exe`, copie de celui de la campagne (`628e60a`). **Tout se fait à la souris** : c'est
le critère. Au lancement, cliquer **FR** en haut à droite. Compter 5 min, puis 2 à 5 min.

## 1. Créer un visiteur interstellaire (CA-251)

1. En haut à droite : **Événements**, puis **Créer un visiteur interstellaire**.
2. Dans « Préréglages », cliquer **Comète interstellaire · Borisov**. Le dessin compare 700 m à la tour Eiffel, la phrase et les champs se remplissent.
3. Cliquer **Objet interstellaire · ‘Oumuamua** : dessin, phrase et trajectoire bleue changent. Bouger le curseur de diamètre : ils suivent.
4. Dézoomer à la molette, derrière le formulaire, pour voir la trajectoire entière et le Soleil.
5. **Créer**, puis tout de suite « Aller à l'astre » dans le bandeau (ou plus tard **Événements**, **Journal**, **Aller à**), et cliquer son marqueur : sa
   fiche et sa trajectoire s'affichent.
6. Vitesse **30 j/s** : il passe au plus près du Soleil environ un an après sa création, soit une douzaine de secondes.
7. Facultatif : **Événements**, **Journal**, **Annuler** : il disparaît.

À juger : les noms des préréglages, la clarté du formulaire, le dessin et la phrase qui suivent les valeurs.

## 2. Avancer longtemps (CA-223)

1. **Avant tout clic**, lire dans la barre du temps la phrase sous « Aller à la date » et celle à droite d'**Avancer…** : la différence est-elle claire ?
2. **Avancer…**, puis **+ 100 ans** : aucune case pour les lunes.
3. **+ 1 000 ans** : la case « Suivre aussi les lunes des autres planètes » apparaît, avec son attente. La cocher : l'attente annoncée s'allonge et la
   ligne des lunes change. La décocher.
4. Lire l'attente estimée et la liste de ce qui est suivi ou non, puis **Avancer**.
5. Pendant l'avance : tourner la vue, et voir la date et le temps restant. **Arrêter ici** arrête quand on veut.
6. À l'arrivée, cliquer la Terre : sa fiche dit la précision de sa position.
7. Cliquer **−30 j** : la date tombe dans l'avance, le bandeau l'explique et propose **Revenir au départ de l'avance**.

Pour la version longue, **+ 10 000 ans** prend environ 3 min 35.

À juger : comprend-on ce qui sera gardé et l'attente avant de lancer ? L'attente annoncée est-elle honnête ?

## Joué par l'orchestrateur, 2026-12-30 (accord owner), validé par l'owner (D202)

Les deux parcours, avec le pilote souris (`tools/q3/drive.ps1`), sur ce produit. Clavier : une seule fois, pour chercher « Terre » (hors critères). Captures
locales : `.cache/demo-e22a/`.

| Étape | Vu |
|---|---|
| Visiteur : préréglages Borisov et ʻOumuamua, curseur à 145 m | Dessin, phrase, champs et trajectoire suivent |
| Création, passage près du Soleil, fiche, annulation | Conforme ; 0,38 au du Soleil huit jours après le passage prévu à 0,256 au |
| + 100 ans, + 1 000 ans, case des lunes | Case absente à 100 ans, présente à 1 000 ; attente de 24 s à 5 min quand on la coche |
| Avance de 1 000 ans | Date, temps restant et barre affichés ; arrivée au 3027-01-09, moins de 27 s après le lancement |
| Fiche de la Terre en 3027, − 30 j, retour au départ | Précision affichée, bandeau et deux boutons, avance effacée |

Remarques, aucune contraire à un critère :
1. Un visiteur créé près du Soleil se perd dans un marqueur groupé (« Jupiter +11 ») ; « Aller à » y mène sans le sélectionner, et « Voir le passage »
   n'existe que pour les trois visiteurs réels.
2. À la fin d'une avance, le bandeau dit seulement « Événement 1 appliqué. ».
3. « Avance jusqu'au … effacée. Vos autres événements restent pr… » : phrase coupée en français.
4. Après « Revenir au départ de l'avance », la date est 7 jours plus tard que la date affichée au départ (temps réglé à 30 j/s) : le moteur calcule
   un peu devant l'affichage et l'avance part de son instant à lui.
5. + 100 ans annonce 50 s, + 1 000 ans 24 s : exact (lunes et astéroïdes calculés jusqu'à 100 ans), mais surprenant sans explication.
