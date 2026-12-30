# Campagne finale d'E2.2a (CA-254, `628e60a`) : RECEVABLE, un seuil manqué

Officielle, arbre propre, 9 étapes jouées, aucune sautée, 37 min, aucune veille, charge CPU 4,3 % au départ. Un seul contrôle en échec.

| Critère | Référence (36 massifs) | Variante serrée (37 massifs) | Seuil | Verdict |
|---|---|---|---|---|
| Images par seconde, médiane, par passe | 165,4 ; 165,2 ; 165,1 | 166,2 ; 166,8 ; 165,6 | ≥ 60 | tenu |
| Temps d'image, 99e centile, ms | 16,37 ; 17,03 ; 17,49 | 16,88 ; 16,87 ; 16,93 | ≤ 25 | tenu |
| Débit, an/s | **0,999 (sous 0,999)** ; 0,999 ; 0,999 | 0,328 ; 0,333 ; 0,331 | ≥ 1 à 0,1 % près ; ≥ 0,1 | **manqué, passe 1 de la référence** |
| Fil de rendu, ms | 1,690 | 1,790 | ≤ 2,0 | tenu |
| Date affichée (CA-202) | | 0 recul, arrêt ≤ 19 ms | 0 recul, ≤ 50 ms | tenu |

| Autre mesure | Valeur | Seuil |
|---|---|---|
| Effet d'une création ou modification (CA-193), médianes | 0,248 ; 0,133 ; 0,131 s | ≤ 0,5 s |
| Pendant une avance de 10 000 ans, images/s, médiane | 165,8 ; 165,7 ; 165,8 | ≥ 60 |
| Images > 25 ms pendant l'avance | 2 ; 2 ; 3, voir plus bas | aucune due à la physique |
| Débit sans rendu : référence ; A détruite ; reste ; reste + planète à 0,05 au | 1,47 ; 1,75 ; 1,71 ; 0,37 an/s | consigné (KA4) |

## Le débit de la référence

Ce n'est pas un accident d'une passe. Recalculé à partir de `frames.csv` sur toute la durée à 1 an/s (environ 79 s, chauffe comprise) :

| | Passe 1 | Passe 2 | Passe 3 |
|---|---|---|---|
| E2.1 (`410166e`, 2026-12-24) | 0,99979 | 0,99970 | 0,99981 |
| E2.2a | 0,99874 | 0,99895 | 0,99895 |

Le temps affiché perd environ 0,1 % sur l'horloge, contre 0,02 à 0,03 % en E2.1, réparti sur toute la passe. Invisible à l'écran, mais les
trois passes sont au bord du seuil et le recul est systématique. Il s'accompagne d'une baisse des images (médiane 178,8 à 165,4 ; 99e centile
14,2 à 16,4 ms) et d'un fil de rendu plus long (1,515 à 1,690 ms).

**Cause non établie.** Le calcul seul garde de la marge (1,47 an/s sans rendu). Deux explications restent possibles : le code d'E2.2a, ou l'état
de la machine (charge 4,3 % contre 1,0 % ; mémoire libre 6,4 contre 8,2 Gio). Pour trancher : rejouer les deux dossiers portables existants
(`Pandora-0.0.0-e21f` et `Pandora-0.0.0-e22f`) en alternance, même scène, même heure. Le seuil n'est pas modifié ici.

## Images de plus de 25 ms pendant l'avance

- Six des sept tombent entre 11,6 et 14,4 s après la première image. Le formulaire s'ouvre vers 11,5 s et le script attend au moins 4 s avant de
  cliquer « Avancer » : elles **précèdent le lancement**. L'outil les compte parce que la date est déjà figée.
- La septième (passe 3, 44,9 ms, à 74,9 s) est pendant l'avance, mais entre deux images : celle d'avant a duré 6,5 ms, celle d'après 2,9 ms. Le
  calcul est le même aux trois passes, et les deux autres n'ont aucune image au-delà de 16,3 ms après le lancement. Attribuée à la machine, sans
  profil pour le prouver.

Conclusion : seuil tenu, aucune image longue attribuable à la physique.

## Limites

- Avec rendu, l'avance de 10 000 ans tient dans une fenêtre de 218 à 219 s, 4 s de formulaire compris, donc environ 215 s ; CA-226 l'a mesurée à
  178 s sans rendu. Le formulaire annonce « about 4 min ».
- Débits des restes mesurés sans rendu. Mémoire et démarrage non rejoués.
