# Vision — Pandora

_Version : 2026-10-11. Sources : [brief.md](brief.md), [decisions-owner.md](decisions-owner.md)._

## En une phrase

Un simulateur web du **vrai** système solaire, au rendu photoréaliste type NASA Eyes, où l'on **modifie la physique et déclenche des événements** (changer une masse, supprimer un corps, faire apparaître un météore, provoquer un impact) pour **voir les conséquences réelles**, calculées par une physique N-corps validée.

## Problème

Les visualiseurs de référence (NASA Eyes on the Solar System) montrent le système solaire tel qu'il est, avec un rendu de grande qualité, mais ne permettent pas d'agir sur la physique. Les simulateurs « bac à sable » permettent d'agir mais ne partent pas des positions réelles, ou n'ont ni le rendu ni la rigueur physique (sources, tolérances chiffrées).

## Ce qui différencie Pandora de NASA Eyes

| Axe | NASA Eyes | Pandora |
|---|---|---|
| État initial | Positions réelles (éphémérides) | Positions réelles : vecteurs d'état JPL Horizons (DE440, Park et al. 2021) |
| Rendu | Photoréaliste (Three.js, log depth, Float64) | Même ambition, même famille technique (Three.js) |
| Physique | Trajectoires lues dans les éphémérides | **Intégration N-corps en direct** (IAS15, Newton + 1PN), donc modifiable |
| Interaction | Navigation, temps, missions | **Modifier** paramètres, **supprimer** / **faire apparaître** des corps, **impacts** avec conséquences |
| Rigueur | Données NASA | Chaque constante sourcée, précision mesurée contre Horizons, conservation bornée |
| Partage | Liens | Export / import JSON de scénario (R1), lien partageable plus tard |

## Utilisateurs cibles

| Persona | Qui | Ce qu'il veut | Ce qui le fait partir |
|---|---|---|---|
| **Hugo (owner)** | Créateur, utilisateur principal, exigeant sur le réalisme | Expérimenter librement (« tout ce qu'on peut imaginer »), physique réelle, visuel ultra réaliste et propre | Approximation non signalée, rendu « jeu vidéo », lenteur |
| **Visiteur public** | Curieux arrivant sur le site vitrine, sans formation en mécanique céleste, PC ou portable récent | Comprendre en < 1 min, lancer un scénario spectaculaire (ex. météore sur la Lune), voir le résultat | Chargement long, saccades, interface opaque, langue (FR ou EN) |

## Principes produit

1. **Vrai d'abord** : l'état initial est le système solaire réel ; toute valeur physique cite sa source.
2. **Honnête** : ce qui est estimé (débris, hors domaine d'un modèle) est affiché comme tel.
3. **Conséquences visibles** : un événement produit un résultat observable (trajectoire, cratère, bilan d'énergie), même quand l'effet orbital est infime (un météore réaliste décale une planète de < 1 m : le dire plutôt que l'exagérer).
4. **Extensible** : les événements sont un système ouvert ; en ajouter un ne doit pas réécrire le noyau.
5. **Qualité avant délai** : pas de deadline, jalons par release.

## Critères de succès de la R1

| # | Critère | Mesure |
|---|---|---|
| S1 | Précision physique chiffrée | Écart aux vecteurs Horizons à T0+1/10/100 ans ; tolérances fixées après banc d'essai (cible indicative < 1 000 km pour les planètes sur ±10 ans, à mesurer) — voir ENF-06 |
| S2 | Démo scénarisée de bout en bout | Scénario « météore sur la Lune » joué sans intervention, du chargement au bilan d'impact — voir EF-30 |
| S3 | Performance | 60 fps 1080p sur machine de référence — voir ENF-01 |
| S4 | Conservation | Dérive de l'énergie et du moment cinétique bornée — voir ENF-07 |

## Contraintes

0 €, assets libres à licence vérifiée (`assets/LICENSES.md`), code privé, site public statique, pas de deadline. Détail : [perimetre.md](perimetre.md), [exigences.md](exigences.md).
