# Notes owner : carte et galaxie (à reprendre au cadrage)

_2026-12-26, discussion sur Elite Dangerous. Souhait et analyse, pas une spec : rien n'est conçu ni placé. Décision owner à inscrire dans `decisions-owner.md` au prochain numéro libre._

Mots de l'owner : « si c'est déjà prévu jsp, j'aimerais bien ajouter un système de map assez travaillé ».

## Souhait : un système de carte assez travaillé

L'owner veut une « map » dans Pandora. Aucune carte n'était prévue (E3 ne prévoit que recherche et vol vers un objet).

À trancher avec lui au cadrage :

- **Portée** : carte du système (orbites, astres, systèmes créés), carte galactique, ou les deux.
- **Place** : avec E3, où la galaxie existe (recommandation de l'orchestrateur, règle d'ordre D124), ou une première
  carte du système plus tôt.
- **Usages** : repérer, chercher, filtrer, voler vers un objet, voir la provenance.

## Peuplement de la galaxie (E3.1, E3.2)

Principe retenu comme intéressant par l'owner : **les étoiles réelles sont des points fixes, le procédural remplit
autour**. Un modèle de densité donne le nombre d'étoiles d'une cellule ; les étoiles du catalogue sont placées à leur
position ; le reste est généré par une graine tirée de la cellule (ENF-23). Elite Dangerous (Stellar Forge) applique ce
principe à toute la Voie lactée (https://elite-dangerous.fandom.com/wiki/Stellar_Forge) : cela montre qu'il tient en
pratique, pas qu'il est scientifiquement exact.

Points à traiter (analyse de l'orchestrateur, non vérifiée chez Frontier) :

- **Double compte** : retirer les étoiles réelles du total à générer, type par type.
- **Catalogue inégal** : presque complet pour les étoiles brillantes, très incomplet pour les faibles et lointaines.
- **Nouvelle découverte** : ajouter une étoile réelle ne doit pas redistribuer les étoiles générées (sauvegardes).
- **Artefacts** : le découpage en cellules ne doit pas se voir (des joueurs d'Elite signalent des champs en cubes).
- **Provenance** : chaque étoile est marquée réelle ou générée (ENF-24, EF-44).
