# Options de modèles physiques d'E2.2 « Astres vivants »

_Version : 2026-12-24, préparation de l'entretien de cadrage. Rien n'est décidé ici : options et recommandations de l'astrophysicist. Exigences visées :
EF-35 à EF-39, EF-56, EF-59 ([exigences](../00-cadrage/exigences.md)). Volet produit : [preparation-e2.2.md](../00-cadrage/preparation-e2.2.md), noté **PO**._

**Lecture.** Coût de développement : petit, moyen, gros (relatif, sans durée). « calcul » : valeur calculée ici depuis une formule ou une donnée citée.
« à vérifier » : aucune source consultée. Sources entre crochets : [§ Sources](#sources), consultées le 2026-12-24, sauf mention.

## L'essentiel

1. **La durée est le vrai problème.** Le produit couvre 1976 à 2076, à 1 an/s au plus ; le Soleil devient une géante dans 7,6 milliards d'années. Voir le
   [§ 7](#7-échelles-de-temps), à lire en premier.
2. **Recommandé, un mécanisme par durée** : siècles et millénaires avec le moteur actuel, hors écran ; millions d'années avec un calcul accéléré qui garde la forme des
   orbites ; milliards d'années avec un saut (étoile calculée, orbites élargies par la masse perdue), **un futur possible tiré par graine**, et une précision affichée qui se dégrade.
3. **Trois pièges** trouvés en préparant ce document :
   - sans marées, le calcul simple dit que la Terre **survit** au Soleil géant ; le modèle publié dit qu'elle est **avalée** ([§ 3](#3-effets-sur-les-planètes)) ;
   - une planète à 1 au d'une étoile massive est en général avalée **avant** la supernova naturelle ([§ 4](#4-fin-de-vie-et-supernova)) ;
   - une supergéante atteint 1 500 R☉ = 1,04 × 10¹² m (calcul, rayon de [SM09]), au-delà de la borne actuelle de 10¹² m
     ([modele-dynamique.md](modele-dynamique.md#bornes-physiques-des-saisies)).

## 1. Évolution stellaire

But : luminosité `L`, rayon `R`, température `T`, masse `M` et phase selon l'âge, la masse initiale et la métallicité `Z`.

| | A. Formules analytiques (SSE) | B. Table extraite d'une grille moderne | C. Relations actuelles + âge simplifié |
|---|---|---|---|
| Principe | Formules de Hurley et al. 2000 [H00], de la naissance au reste compact, réécrites en Rust depuis l'article | Pistes MESA à métallicité solaire, réduites à quelques centaines de points par masse, interpolées à phase égale | Eker et al. ([etoiles.md](etoiles.md)) et une durée de vie |
| Réalisme | Bon : toutes les phases, vent et reste compris | Meilleur : physique récente | Faible : ni géante, ni fin de vie |
| Domaine | 0,5 à 50 M☉ et `Z` = 0,0001 à 0,03 (grille ajustée) ; au-delà, extrapolé | Selon la grille (tableau suivant) | 0,179 à 31 M☉, sans évolution |
| Écart publié | ≤ 5 % pour l'essentiel ; durée jusqu'à la branche des géantes : 1,9 % (écart type), 4,8 % (max) [H00] | Erreur d'interpolation, à mesurer | Dispersion de 0,129 dex sur `L` à 1 M☉ |
| Calcul | Négligeable : formules fermées | Négligeable ; table de l'ordre du mégaoctet (estimation) | Nul |
| Développement | **Moyen** | **Gros** : 10 Go à traiter une fois, interpolation entre phases | Petit |

**« 5 % » se lit par rapport aux modèles ajustés** (Pols et al. 1998), pas par rapport aux vraies étoiles. Les auteurs relâchent eux-mêmes ce critère pour les phases tardives [H00].

### Licences des données candidates (vérifiées à la source)

| Donnée | Domaine | Licence constatée | Redistribuable ici |
|---|---|---|---|
| Article [H00], formules et coefficients | Ci-dessus | Article de revue ; on réécrit et on cite, comme D164 | Oui, avec citation (risque jugé faible, pas un avis juridique) |
| Codes COSMIC et COMPAS, issus de SSE/BSE | Idem | MIT (fichiers `LICENSE` lus) | Oui ; utiles surtout comme **référence de test** |
| Site MIST, https://mist.science | 0,1 à 300 M☉, [Fe/H] −4 à +0,5 [C16] | **Aucune licence pour les données** ; la mention « CCA 3.0 » est celle du gabarit HTML | **Non**, sauf accord des auteurs |
| Pistes MIST avec rotation, Zenodo 7796366 | 0,1 à 8 M☉ ; arrêt au premier pulse thermique | CC BY 4.0 | Oui, avec attribution ; ne couvre pas les supernovae |
| Grilles Kiauhoku, Zenodo 14908017 (dont MIST) | À vérifier | CC BY 4.0 | Oui, avec attribution |
| **POSYDON v2, Zenodo 22943301** | Étoiles seules : **0,1 à 300 M☉**, 375 modèles par métallicité, jusqu'à la fin de la combustion du carbone [P24] ; phases couvertes sous 5 M☉ à vérifier | **CC BY 4.0** | **Oui**, avec attribution ; archive solaire de 10,2 Go |
| PARSEC (Padoue) | — | « All rights reserved » | **Non** |
| BaSTI | — | Aucune licence trouvée sur la page d'accueil | **Non**, faute de preuve |

### Raccord avec l'existant

- Une étoile créée en E2.1 suit Eker, une moyenne d'âges mêlés. Un modèle avec âge **changera** `L`, `R` et `T` à masse égale. Proposition : elle garde Eker tant
  qu'aucun âge ne lui est donné et que le temps long n'est pas utilisé ; ensuite le modèle évolutif prend le relais, saut affiché. Rien ne change au simple chargement (contrainte PO § 4).
- Soleil : `X = X_réel × f(âge) / f(âge actuel)`. Âge actuel : 4,58 Ga dans [SS08].
- **Changer la masse d'une étoile déjà âgée** (PO m6, « âge conservé ») : à éviter. Un Soleil de 4,58 Ga porté à 10 M☉ dépasserait de loin sa nouvelle durée de vie et mourrait aussitôt.
  Proposition : garder la **fraction de vie** écoulée, convention à sourcer en spec.
- Fonction pure de (masse initiale, `Z`, âge), avec `libm` : même entrée, mêmes bits (ADR-0031 a prévu une émission `f(modèle, t)`).

| Test possible | Écart attendu |
|---|---|
| Portage Rust contre COSMIC ou COMPAS, mêmes options, grille masse × âge | ≤ 10⁻⁶ relatif (à fixer : précision du code de référence à vérifier) |
| Soleil, contre la table 1 de [SS08] : 0,70 L☉ à la naissance ; 1,84 L☉ et 1,37 R☉ à 10,00 Ga | ≤ 10 % sur `L`, ≤ 5 % sur `R` (à mesurer avant de figer) |
| Durée de vie et `L` contre POSYDON, 1 à 40 M☉ | Écart mesuré et publié |
| `L = 4πR²σT⁴` | 10⁻¹² relatif |

**Recommandation.** Option A : un seul modèle publié donne l'évolution, le vent et le reste, sans donnée à embarquer, et [V12] l'a déjà utilisé pour des orbites.
Garder POSYDON (CC BY 4.0) comme contrôle indépendant hors du produit, et comme remplacement possible si l'écart mesuré gêne.

## 2. Vent et perte de masse

Perte lente et isotrope : `a × M` reste constant et l'excentricité ne change pas en moyenne, tant que l'indice `Ψ` est très petit devant 1 [V11] :

$$\Psi = \frac{\dot M}{n\,M} = \frac{1}{2\pi}\left(\frac{\dot M}{1\ M_\odot\,\text{an}^{-1}}\right)\left(\frac{a}{1\ \text{au}}\right)^{3/2}\left(\frac{M}{1\ M_\odot}\right)^{-3/2}$$

**Effet sur 101 ans, planète à 1 au de 1 M☉ (calcul).**

| Étoile | `Ṁ` (M☉/an) | Élargissement | Retard sur l'orbite |
|---|---|---|---|
| Soleil, vent et rayonnement : `(−10,2 ± 1,4) × 10⁻¹⁴` par an sur GM☉ [PI22] | 1,0 × 10⁻¹³ | 1,5 m | ~1 km |
| Soleil au sommet de la branche des géantes (formule de Reimers citée par [H00], état de [SS08]) | 2,1 × 10⁻⁷ | 3 200 km | ~2 × 10⁶ km |
| Étoile en fin de vie, valeur d'étude de [V11] | 10⁻⁵ | 1,5 × 10⁵ km | ~10⁸ km |

| | A. Seulement pendant un temps long | B. Aussi à vitesse normale | C. Vent complet |
|---|---|---|---|
| Principe | La masse perdue agit sur les orbites au moment du saut (§ 7) | En plus, GM varie dans l'intégration entre deux événements | En plus : freinage des planètes, matière accrétée |
| Réalisme | Juste, sauf étoile en fin de vie | Juste partout | Gain faible, modèles incertains |
| Calcul | Nul | Très faible | Moyen |
| Développement | Petit | Moyen : forces, sortie dense, sauvegarde, lunes et astéroïdes lisent GM(t) | Gros |
| Domaine | `Ψ ≪ 1` | Tout `Ψ` | Hors sujet en E2.2 |

**Taux** : ceux de [H00] : Reimers (`η` = 0,5) sur la branche des géantes, Vassiliadis et Wood ensuite, Nieuwenhuijzen et de Jager au-dessus de 4 000 L☉, Wolf-Rayet.
Incertitude réelle : [SS08] trouve 0,268 à 0,388 M☉ perdues par le Soleil géant en changeant seulement `η` dans sa marge d'étalonnage.

**Tests possibles.** Perte linéaire de 10⁻⁵ M☉/an, planète à 1 au : `a × M` constant, excentricité induite de l'ordre de `Ψ` = 1,6 × 10⁻⁶ [V11] ; Soleil non modifié : **bits d'E1 inchangés**.

**Recommandation.** Option A dans le premier temps, B ensuite pour les seules étoiles à fort vent (seuil proposé : élargissement relatif supérieur à 10⁻⁹ en 101 ans, le Soleil est 100 fois en dessous).
B n'est visible que pour une étoile déjà en fin de vie, donc détachable.

## 3. Effets sur les planètes

### 3.1 Température

La formule d'E2.1 ([creation-astres.md § 3](creation-astres.md#3-température-déquilibre)) reste valable ; seul `L(t)` change. Terre, albédo 0,306 (calcul, états de [SS08]) :

| Moment | `L` (L☉) | Distance (au) | Température d'équilibre |
|---|---|---|---|
| Aujourd'hui | 1,00 | 1,00 | 254 K |
| Fin de séquence principale | 1,84 | 1,00 | 296 K |
| Sommet de la branche des géantes, si elle survivait | 2 730 | 1,50 | 1 501 K |

Limite à afficher : sans atmosphère, albédo fixe. La perte des océans arrive bien avant : [K13] place la limite intérieure de la zone habitable à 0,99 au aujourd'hui.

| | A. Température seule | B. Température + repères | C. Climat |
|---|---|---|---|
| Contenu | `T(t)` sur la vie de l'étoile | En plus : zone habitable de [K13] | Atmosphère, océans |
| Développement | Petit | Petit à moyen | Gros, étape 4 |
| Domaine | Tout | Étoiles F, G, K, M de la séquence principale ; ailleurs « non évalué » | — |

### 3.2 Engloutissement

L'orbite s'élargit pendant que l'étoile grossit, et **les marées décident de l'issue**.

| Cas du Soleil | Orbite actuelle minimale pour survivre |
|---|---|
| Sans marée : `a₀ / 0,668 > 1,19 au` (calcul, rayon 256 R☉ et masse 0,668 M☉ de [SS08]) | **0,80 au** : la Terre survit |
| Avec marée et freinage dans l'atmosphère de l'étoile [SS08] | **1,15 au** : la Terre est avalée |

Pour la phase suivante (AGB), [MV12] trouve qu'une planète de type Jupiter est happée jusqu'à environ 3 au autour de 1 M☉ et 5 au autour de 5 M☉ ; une planète tellurique, de 1,5 à 3 au.

| | A. Contact géométrique | B. Marée de la géante, pendant le temps long seulement | C. Marées partout |
|---|---|---|---|
| Principe | Avalée si le périastre passe sous le rayon maximal | Équation publiée du rayon d'orbite, étoile géante seulement [MV12] | Modèle général |
| Réalisme | **Contredit la source pour la Terre** | Bon ; dépend du modèle d'enveloppe convective | Le meilleur |
| Calcul | Nul | Faible : une équation différentielle par planète | Moyen |
| Développement | Petit | Moyen | Gros, déjà placé en E2.4 (A2) |

À vitesse normale, un contact reste traité par la fusion existante (EF-25). L'effet de la planète avalée sur l'étoile est ignoré.

**Tests possibles.** Terre avalée, planète à 1,15 au sauvée, à 0,05 au près (B) ; Mercure et Vénus avalées dans les deux options ; `T` à 10⁻¹² relatif contre la formule.

**Recommandation.** Température B et engloutissement B : sans la marée, Pandora annoncerait pour la Terre l'inverse du résultat publié. Si B est refusée, garder A mais écrire
« limite : marées ignorées, le modèle publié prévoit la Terre avalée ».

## 4. Fin de vie et supernova

### 4.1 Qui explose, et que reste-t-il ?

| Masse initiale (M☉, métallicité solaire, étoile seule) | Fin | Source |
|---|---|---|
| < 8 ± 1 | Naine blanche, sans explosion. Masse finale mesurée par [CU18], de 0,83 à 7,2 M☉ : p. ex. `0,080 M + 0,489` sous 2,85 M☉, soit 0,57 M☉ pour 1 M☉ (calcul) | [SM09], [CU18] |
| ~9 à ~25 | Supernova, étoile à neutrons d'environ 1,4 M☉ | [HE03], [SU16] |
| > ~25 | Trou noir, avec explosion faible ou sans explosion. **Pas de seuil net** : des « îlots » d'étoiles qui explosent parmi d'autres qui s'effondrent | [HE03], [SU16] |
| ~140 à ~260, sans perte de masse (très pauvres en métaux) | Supernova sans aucun reste (instabilité de paires) | [HE03] |

**Une étoile très massive peut disparaître en trou noir sans feu d'artifice** : à expliquer, l'explosion forcée reste possible.

| | A. Règle simple par masse | B. Recette analytique publiée | C. Table d'explosions simulées |
|---|---|---|---|
| Principe | Seuils du tableau, reste de 1,4 M☉ ou trou noir | Cœur carbone-oxygène de [H00], puis reste et retombée de [F12] (« delayed ») | Résultats de [SU16], étoile par étoile |
| Réalisme | Ordre de grandeur | Bon et cohérent avec § 1 ; ne reproduit pas les îlots | Le meilleur ; dépend d'un autre modèle d'étoile |
| Développement | Petit | Petit à moyen | Moyen ; licence des tables à vérifier |

[MM20] propose une variante à tirage aléatoire, plus proche des îlots : en réserve.

### 4.2 Orbites après l'explosion

La matière part à environ 3 200 km/s (calcul : 10⁵¹ erg, 10 M☉) ; elle dépasse une planète à 1 au en 13 h, à 100 au en 55 jours, court devant l'orbite.
La perte de masse peut donc être appliquée d'un coup. Orbite circulaire, `x = M_reste / M_avant` (deux corps, calcul) :

| `x` | Résultat |
|---|---|
| 0,9 | Reste liée, `a` × 1,125, `e` = 0,11 |
| 0,7 | Reste liée, `a` × 1,75, `e` = 0,43 |
| ≤ 0,5 | **Planète libérée**. Ex. 15 → 1,4 M☉ : départ à 104 km/s depuis 1 au |

C'est le cas général : [V11] conclut que la plupart des planètes d'étoiles de 7 à 20 M☉ sont éjectées. Si l'orbite est excentrique, la simulation N-corps donne l'issue sans formule de plus.

**Impulsion du reste.** Étoiles à neutrons : loi log-normale, moyenne de `ln v` = 5,60, écart type 0,68, médiane 266 km/s [DM25]. L'ancienne loi (Maxwell, σ = 265 km/s [HO05]) est
environ 50 % trop rapide en médiane, par une erreur de calcul selon [DM25]. Trou noir par effondrement direct : pas d'impulsion [HE03].
Tirage par graine enregistrée avec l'événement ; valeur affichée et modifiable (« choisi par vous »).

### 4.3 Rayonnement et énergie reçus

| Composante | Énergie totale | Source |
|---|---|---|
| Neutrinos | ~3,6 × 10⁴⁶ J (traversent presque tout) | [J17] |
| Matière éjectée | 0,1 à 2 × 10⁴⁴ J, typique 0,7 × 10⁴⁴ J | [SU16] |
| Lumière (type II-P) | `L₅₀ = 1,85 × 10⁴² E₅₁^{5/6} M₁₀^{−1/2} R₅₀₀^{2/3}` erg/s : ~4,8 × 10⁸ L☉ pendant ~96 jours, soit 1,5 × 10⁴² J (calcul) | [SU16] |

Reçu par une planète comme la Terre, pour 10⁴⁴ J de matière éjectée (calcul, `1/d²`) :

| Distance | Énergie de la matière (J/m²) | Rapport à l'énergie de liaison de la Terre | Température d'équilibre pendant le plateau (albédo 0) |
|---|---|---|---|
| 1 au | 3,6 × 10²⁰ | 200 | 41 000 K |
| 30 au | 4,0 × 10¹⁷ | 0,23 | 7 500 K |
| 100 au | 3,6 × 10¹⁶ | 0,02 | 4 100 K |
| 300 au | 4,0 × 10¹⁵ | 0,002 | 2 400 K |

Le rapport est une **borne haute** : la part réellement absorbée n'est pas connue. **Aucun seuil de destruction publié trouvé** pour une planète autour de son étoile (réponse à PO Q7).
Pour la vie sur Terre, les seuils publiés sont 8 parsecs [GE03] et au moins 20 parsecs [TY23] ; effet sur le climat : étape 4 (A14).

Avant une supernova naturelle, l'étoile est une supergéante de 500 à 1 500 R☉ [SM09], soit 2,3 à 7 au : toute planète plus proche a déjà été avalée. Une explosion **forcée** évite ce cas.

### 4.4 Explosion forcée

| Étoile | Ce que disent les modèles publiés | Proposition |
|---|---|---|
| Assez massive, mais trop jeune | L'explosion est prévue, pas à cet âge | La porter à sa fin de vie calculée, puis § 4.1. PO m4 propose « avancée par vous » plutôt que « hors modèle » : acceptable, car les conséquences restent dans le modèle |
| Sous ~8 M☉ (ex. Soleil) | Aucune explosion ; **aucune valeur publiée** d'énergie ni de reste | Énergie conventionnelle de 10⁴⁴ J, « hors modèle » |

Pour le Soleil, 10⁴⁴ J valent environ 175 fois son énergie de liaison (calcul, polytrope d'indice 3) : si elle est injectée, **rien ne reste**. Options : **A.** destruction totale ;
**B.** reste imposé de 1,4 M☉, impossible sous cette masse ; **C.** reste choisi par l'utilisateur. EF-56 (2) demande une marque « sur le reste » : à reformuler si A est retenue.

Deux étoiles ordinaires qui se touchent : fusion sans explosion (décidé), message « pas assez massives pour exploser ; vous pouvez forcer l'explosion ».

**Tests possibles.** `a` et `e` contre la solution à deux corps, 10⁻¹² relatif juste après l'explosion ; masse avant = reste + éjectée + neutrinos, à l'arrondi ; reste contre [F12] recalculé à part, 10⁻¹² ;
étoile de 5 M☉ : jamais d'explosion ; date contre le code de référence du § 1 ; même graine → mêmes bits ; énergie en `1/d²`, 10⁻¹².

**Recommandation.** Option B avec perte de masse instantanée, impulsion par graine selon [DM25], énergie reçue affichée en « estimation ». Étoile sous le seuil explosée de force : destruction totale, « hors modèle ».

## 5. Rupture par marée

Aujourd'hui : avertissement sous la limite fluide `a = 2,456 R_S (μ_P/μ_S)^{1/3}`, règles R-1 à R-4 ([impacts.md](impacts.md#limite-de-roche-ef-29b)).

| Corps | Critère publié | Remarque |
|---|---|---|
| Planète ou lune massive | Limite fluide actuelle ; passage unique d'une planète de type Jupiter : détruite ou éjectée sous `2,7 R_S (M_P/M_S)^{1/3}` [GU11] | Les deux diffèrent de 10 % seulement |
| Astéroïde en amas de blocs | Distances et vitesses de rupture **nettement plus petites** que dans les études précédentes [ZM20] | La limite fluide casserait trop d'astéroïdes |
| Petit rocher cohésif | Résiste bien en deçà | Taille limite : Holsapple et Michel 2006 et 2008, non lus, **à vérifier** |

**Débris.** Chaque morceau garde la vitesse du corps à la rupture, avec une position décalée : son énergie orbitale s'étale d'environ `± μ_P R_S / d²`. [MP20] montre que cette
approche donne le résultat d'une simulation fluide complète, à bien moindre coût. Selon l'orbite, tout reste lié, ou une moitié s'échappe.

| | A. Un ou deux amas | B. Débris simulés, sans masse | C. Fluide ou amas de blocs |
|---|---|---|---|
| Principe | Orbite liée : un amas de même masse sur la même orbite (PO Q6-A). Passage rapide : **deux** amas, l'un lié, l'autre échappé, selon [MP20] | En plus : 100 à 500 fragments sur les orbites de [MP20], tirés par graine | Rupture calculée |
| Réalisme | Gravité lointaine juste ; étalement en anneau ignoré | Trajectoires justes, tailles arbitraires ; collisions entre débris ignorées | Le meilleur |
| Calcul | Nul | +1 à 5 % de masses-tests ; pas courts : **à mesurer** | Hors budget temps réel |
| Développement | Petit | Moyen | Gros |

Si un contact est déjà prévu (R-3), l'impact l'emporte, comme aujourd'hui. Les lunes de l'astre détruit sont gardées : l'amas conserve la masse.

**Tests possibles.** Part liée contre le déplacement critique `d²/(2a − d)` de [MP20], 10⁻¹² sur la formule ; masse et quantité de mouvement conservées à l'arrondi (A) ; aucun des 10⁴ astéroïdes réels rompu en 101 ans sans passage sous la limite.

**Recommandation.** Option A avec le cas à deux amas, pour les planètes et les lunes seulement ; l'avertissement reste pour les petits corps dont on ignore la cohésion. B rejoint E2.4 (A1), qui aura besoin des mêmes fragments.

## 6. Objets interstellaires

### Objets réels (JPL SBDB, consulté le 2026-12-24)

| | 1I/ʻOumuamua | 2I/Borisov | 3I/ATLAS |
|---|---|---|---|
| Solution JPL | 16 (« Sol. 7c », Micheli et al. 2018) | 54, 2024-06-24 | 55, 2026-10-21, notée « temporaire », à relire au build |
| Périhélie (au) ; excentricité | 0,25591 ; 1,20113 | 2,00652 ; 3,35648 | 1,35200 ; 6,12347 |
| Vitesse à l'infini (calcul depuis `a`) | 26,4 km/s | 32,3 km/s | 58,0 km/s |
| A1 (au/j²) | (2,79 ± 0,36) × 10⁻⁷ | (4,86 ± 0,41) × 10⁻⁸ | (4,62 ± 0,48) × 10⁻⁸ |
| Loi en distance | `ALN` 0,0408, `R0` 5 au, `NM` 2, `NN` 3, `NK` 2,6 | `1/r²`, décalage DT −65 j | `1/r²`, décalage DT +28,5 j |

3I n'est pas dans EF-38 ; le JPL fournit ses données (réponse à PO m18). L'accélération d'ʻOumuamua est mesurée ; sa **cause est débattue** (hydrogène piégé dans la glace d'eau [BS23], objection [HL23]).

**Écart si on ignore cette accélération** (calcul : deux corps, départ au périhélie, avec et sans A1 à A3, décalage DT ignoré) :

| Après le périhélie | ʻOumuamua | Borisov | 3I/ATLAS |
|---|---|---|---|
| 1 an | 3,5 × 10⁶ km | 6,6 × 10⁴ km | 6,2 × 10⁴ km |
| 10 ans | 4,2 × 10⁷ km (0,27°) | 1,0 × 10⁶ km | 7,5 × 10⁵ km |

| | A. Sans accélération | B. Avec A1, A2, A3 et la loi du JPL | C. Trajectoire Horizons rejouée |
|---|---|---|---|
| Réalisme | Écart ci-dessus, affiché | Reproduit la solution du JPL ; reste l'incertitude de A1 (± 13 %, soit ~5 × 10⁶ km à 10 ans pour ʻOumuamua) | Exact, mais **insensible aux événements de l'utilisateur** |
| Calcul | Nul | Nul (3 objets) | Nul |
| Développement | Petit | Moyen : force ajoutée au noyau des masses-tests | Petit, contraire à l'esprit du produit |

B recoupe A3 du catalogue (E2.4) : ici, réservée à ces trois objets. L'objet n'est près du Soleil qu'autour de 2017, 2019 et 2025 : prévoir un raccourci vers ces dates.

### Objets inventés

Paramètres : vitesse à l'infini, direction, périhélie ou distance de visée, taille, densité, date de passage. E2.1 s'arrête à `e ≤ 0,95` (`TOL-83`) : il faut une saisie hyperbolique.
Un modèle fondé sur Gaia prévoit que la moitié des arrivants dépassent 40 km/s à l'infini [EU21]. Au-dessus de 10¹⁶ kg, l'objet est massif et perturbe les planètes (règle actuelle).

**Tests possibles.** Réels : état à + 1 an et + 10 ans contre Horizons, cible ≤ 1 000 km à 1 an avec B (à mesurer). Inventés : déviation contre `2 arcsin(1/e)` et périhélie, 10⁻⁹ relatif sans planètes.

**Recommandation.** Option B, avec les trois objets : ʻOumuamua sans son accélération serait faux de millions de kilomètres dès la première année. Objets inventés par une saisie hyperbolique simple, avec les trois réels comme exemples.

## 7. Échelles de temps

L'owner veut pouvoir aller au-delà de 1976-2076, « avancer à une date ou faire un bond », et « peut-être intégrer le chaos dans notre modèle ». Rien n'est décidé.

### 7.1 D'où vient la borne 1976-2076 ?

| Cause | Ce qu'elle bloque vraiment |
|---|---|
| **Données** : états Horizons embarqués (planètes 63 Mo, lunes 78 Mo, petits corps 114 Mo, mesurés dans `data/`) | Les dates de **départ** (T0, « aller au vrai ciel du… »). Pas l'avance : le moteur calcule la suite sans donnée |
| **Horloge et sauvegardes** : bornes en dur (`crates/world/src/time.rs`), secondes intercalaires avant 1972 absentes, sens avant seulement | L'avance au-delà de 2076, et toute date avant 1972 en UTC |
| **Preuves** : `TOL-01` à `TOL-06` vérifiées jusqu'à + 100 ans | La précision annoncée |
| **Choix D42**, 2026-10-21 | Conservait la plage pour E1.1 ; aucune limite physique |

**La borne n'est donc pas physique.** DE440 couvre 1549-12-21 à 2650-01-25, DE441 de −13 200 à +17 191 ; l'accord entre les deux est meilleur que 1 m pour les planètes sur la plage de DE440 [DE].
On peut se comparer au JPL sur **15 000 ans**.

### 7.2 Siècles et millénaires avec le moteur actuel

Erreur mesurée à 100 ans, puis prolongée (**estimation** : borne basse si elle croît comme `t`, haute comme `t²`) :

| Corps | + 100 ans, mesuré | + 1 000 ans, estimé | Position perdue (1 radian) si `t²` |
|---|---|---|---|
| Planètes telluriques | 42 km | 400 à 4 000 km | ~2 × 10⁵ ans |
| Jupiter, Saturne, Uranus | 117 km | 1 000 à 12 000 km | ~3 × 10⁵ ans |
| Neptune, Pluton | 942 km | 10⁴ à 10⁵ km | > 2 × 10⁵ ans |
| Lune (géocentrique, avec J2) | 398 km | 4 000 à 40 000 km | **~3 000 ans** |
| Cérès, Pallas, Vesta | 2 000 km | 2 × 10⁴ à 2 × 10⁵ km | ~5 × 10⁴ ans |

L'intégrateur lui-même ne coûte qu'environ 1 m en 100 ans : ce sont des **erreurs de modèle** ([validation.md](validation.md)). Ce qui manque alors :

| Effet absent | Taille à 1 000 ans |
|---|---|
| Marée Terre-Lune : accélération de −26″ par siècle² [NA] | ~1 300″, soit 2 400 km sur l'orbite de la Lune (calcul, `½ ṅ t²`) |
| Rotation de la Terre : ΔT imprévisible [NA] | En l'an 3000, ~4 400 s : la Terre serait tournée d'environ 18° (calcul) ; heure et face visible estimées |
| Perte de masse du Soleil [PI22] | ~100 km sur l'orbite de la Terre (calcul) |
| Astéroïdes et objets transneptuniens absents (DE440 en compte 343 et 30, plus un anneau) | Compris dans le tableau précédent |
| Axes des planètes : polynômes modernes ([orientation-corps.md](orientation-corps.md)) | Non garantis après quelques siècles |
| Calendrier, étoiles du ciel, dégazage des comètes | Grégorien prolongé à déclarer ; mouvements propres linéaires ; comètes non prédites |

**Coût.** À 1 an/s, 1 000 ans demandent 17 min et 10 000 ans 2,8 h. Hors écran, sans astéroïdes ni lunes, le noyau atteignait 14,9 an/s sur l'ancienne scène de 2026 ([budget](../architecture/budget-performance.md)) :
environ 1 min pour 1 000 ans (à remesurer). Vers le passé : partir d'un état DE441 à la date voulue est plus sûr que d'intégrer à rebours ; quelques états par siècle suffisent.

### 7.3 De millions à milliards d'années : trois méthodes

| | S1. Intégration symplectique accélérée | S2. Théorie séculaire | S3. Loi de masse + tirage statistique |
|---|---|---|---|
| Principe | Vrai N-corps à grand pas (4 à 6 jours), hors écran | On calcule les ellipses, plus les tours | `a × M` constant ; `e` et `i` tirées dans des lois publiées |
| Garde | Forme, orientation, résonances, position à court terme | Forme et orientation lentes | Taille des orbites ; forme **plausible** |
| Perd | Position après ~10⁵ ans (§ 7.2) ; lunes et 10⁴ astéroïdes (trop chers) | Toute position ; résonances de moyen mouvement (Neptune-Pluton) | Toute position ; histoire réelle |
| Coût publié, 1 cœur | 5 Ga en 12 à 23 jours (i7-3770) [Z15] ; 1 Ga en 8,4 h avec AVX-512 [WH] | 100 Ma en 1,3 s (degré 4) ou 7,5 s (degré 6), i7-7700T [ML] | Nul |
| Soit (calcul) | 1 Ma : 30 s à 7 min ; 1 Ga : 8 h à 4,6 jours | 1 Ga : 13 à 75 s | — |
| Sur 6 cœurs | Une seule histoire ne va **pas** plus vite ; on en calcule 6 à la fois | Idem | — |
| Casse si | Rencontre proche ; astre serré : une planète à 0,05 au impose un pas d'environ 0,2 jour, 20 à 30 fois plus cher ; deux étoiles comparables | Excentricités fortes, compagne proche ou inclinée, résonances ; le modèle de [ML] n'existe que pour **notre** système | Système créé : aucune loi publiée ; compagne proche ; perte de masse rapide (`Ψ` proche de 1) |
| Développement | Moyen à gros | Gros | Petit à moyen |
| Validation | Énergie (10⁻⁸ relatif, à fixer), DE441 sur 15 000 ans, fréquences de précession | Contre S1 sur 10 Ma | Contre les lois publiées |

**Seuils de garde-fou.** S1 et S2 s'arrêtent, au lieu de mentir, dans trois cas : deux corps à moins de 3 rayons de Hill (convention à fixer), critère de stabilité S-3 à S-7 d'E2.1 franchi, étoile qui déborde sur sa voisine (E2.4).

### 7.4 Le chaos

| Fait publié | Valeur |
|---|---|
| Planètes intérieures, temps de Liapounov (une erreur est multipliée par 2,7) | ~5 Ma [HM22], [Z15] |
| Conséquence : 1 mm d'écart au départ devient 1 au | 163 Ma [Z15] |
| Planètes extérieures | ~10 Ma selon [MH99] ; de 5 Ma à l'infini selon les données de départ : **non tranché** [HA07] |
| Forme de l'orbite de la Terre calculable | un peu plus de 50 Ma [LA10] |
| Mercure très excentrique (`e` > 0,7) d'ici 5 Ga | ~1 % [HM22] |
| Lois de `e` et `i` des planètes telluriques sur 5 Ga | Lois de Rice ; planètes extérieures presque sans diffusion [LA08] |

**Trois façons honnêtes de le montrer**

| | C1. Un futur tiré par graine | C2. Éventail de futurs | C3. Précision affichée |
|---|---|---|---|
| Ce qu'on voit | Une histoire, « un futur possible, graine n° … », et un bouton « autre futur » | « Dans 1 futur sur 100, Mercure est perdue » | Un indicateur : position, puis forme seule, puis « possible » |
| Honnêteté | Bonne si la phrase est affichée | La meilleure | Indispensable dans tous les cas |
| Coût | Celui d'une histoire | × 6 à × 100 ; pour un événement à 1 %, il faut des centaines de tirages | Nul |
| Développement | Petit, une fois § 7.3 fait | Moyen à gros (interface comprise) | Petit |

« Intégrer le chaos » ne demande **aucune force en plus** : il est déjà dans les équations. Il s'agit de dire que notre départ n'est connu qu'à une certaine précision, et de tirer une histoire parmi celles qui sont compatibles.

**Déterminisme.** ENF-08 tient : **même partie, même graine, même version → même futur, au bit près**. Conditions :

1. la graine et la version du modèle sont dans la partie ; une version future garde l'ancien modèle ou refuse la partie ;
2. pas fixes sur une **grille absolue** de temps, et tirages liés à une époque de cette grille, pas au nombre de sauts. Sinon « une fois 10 ans » et « dix fois 1 an » donneraient deux futurs (critère b5 de PO) ;
3. un arrêt entre deux points de grille se recalcule depuis le point précédent ;
4. sur un autre processeur, l'identité n'est pas garantie aujourd'hui (même machine, même binaire). Après quelques centaines de millions d'années, un seul bit d'écart suffirait à changer l'histoire : enregistrer le **résultat** du saut dans la partie.

Conséquence voulue : ajouter un astéroïde aujourd'hui peut changer le sort de Mercure dans 3 milliards d'années. C'est l'effet papillon, et il est juste.

### 7.5 Ce que deviennent les corps pendant un bond

| Objet | Règle proposée | Limite |
|---|---|---|
| Étoiles | Toutes avancent ensemble, à la même date (d'accord avec PO Q2-A) | Modèle du § 1 |
| Planète | `a' = a M/M'` ; forme gardée, calculée (S1) ou tirée (S3) ; place sur l'orbite **arbitraire** | [V11] si `Ψ ≪ 1` : 2,6 × 10⁻⁴ à 30 au pour 10⁻⁵ M☉/an (calcul) |
| Corps au-delà de ~10³ au | « Non prédit » | Limite publiée de 10³ à 10⁴ au pour le Soleil [V12] |
| Planète atteinte par l'étoile | Avalée (§ 3.2), listée au rapport | Masse conservée ; quantité de mouvement **non testable**, la place sur l'orbite étant arbitraire (critère b13 de PO) |
| Lune | Orbite autour de la planète inchangée | Fausse pour la Lune au-delà de quelques millions d'années : marées en E2.4 |
| Astéroïde et comète | Même règle que les planètes, « non prédit » | Beaucoup auraient disparu (à vérifier) |
| Objet non lié | Retiré, avec notification | — |
| Deux étoiles | Orbite selon la masse totale ; bond **arrêté** si l'une déborde sur l'autre | Échange de matière : E2.4 |
| Système après le bond | Critères de stabilité d'E2.1 recalculés | La perte de masse peut déstabiliser des planètes stables [DS02] |

**Défilé visible.** Accélérer l'étoile seule pendant que les planètes gardent leur vitesse serait trompeur : pour garder une planète à 30 au dans le régime lent (`k Ψ` ≤ 10⁻³) au sommet de la branche des géantes,
il faut `k` ≤ ~180 (calcul), alors que voir 10 Ga en 100 ans demande `k` = 10⁸. Le défilé doit donc être un **film** du bond : 100 à 200 états calculés, orbites dessinées sans position, état appliqué une seule fois.

### 7.6 Recommandation par palier

| Durée | Méthode | Ce que l'écran annonce |
|---|---|---|
| **Siècle** (jusqu'à ~2650) | Moteur actuel, hors écran si besoin ; plage élargie et prouvée contre DE441 | « Positions calculées. Erreur estimée : Terre … km, Lune … km. » |
| **Millénaire** (jusqu'à ~10 000 ans) | Moteur actuel, hors écran, sans astéroïdes suivis | « Planètes : positions approchées. Lune, heure et face de la Terre : estimées. » |
| **Million** (jusqu'à ~50 Ma) | S1, un futur ; planètes seules, barycentre Terre-Lune | « Forme des orbites calculée. Place des planètes sur leur orbite : non prédite. » |
| **Milliard** | Étoile du § 1, `a × M` constant, puis S3 avec C1 pour le système solaire ; systèmes créés : forme gardée et avertissement de stabilité | « Un futur possible parmi d'autres (graine n° …). Étoile et taille des orbites : modèle publié. Forme : tirage. Positions : inconnues. » |

Au-delà de 50 Ma, S1 reste possible mais ne prédit plus : elle tire elle aussi un futur, bien plus cher.

| Test possible | Écart attendu |
|---|---|
| Moteur actuel contre DE441 à + 600, + 1 000 et + 10 000 ans | À mesurer ; remplace les estimations du § 7.2 |
| S1 contre le moteur actuel sur 1 000 ans ; S1 à deux pas différents sur 10 Ma | À mesurer |
| Moment cinétique par unité de masse avant et après un bond sans tirage | 10⁻¹² relatif |
| `a × M` contre une intégration directe avec perte lente (10⁻⁵ M☉/an, 1 et 5 au, 10 % de masse) | ≤ 10⁻⁴ relatif (à mesurer) |
| Un bond contre dix, même date finale, même graine ; bond de 0 an ; bond, annulation, rejeu | Mêmes bits |
| 10⁴ tirages contre les lois de [LA08] | Écart statistique usuel (test de Kolmogorov-Smirnov) |
| Soleil, + 7,59 Ga | Mercure, Vénus et Terre avalées ; Mars vers 2,3 au (calcul : 1,52 / 0,668) |

**Supernova naturelle.** Commande « aller juste avant la fin », puis vitesse normale jusqu'à l'explosion. La date n'est exacte que dans le modèle : 5 % d'écart sur 10 millions d'années font 500 000 ans.

**Recommandation.** Une seule commande « avancer », dont la méthode dépend de la durée, avec la précision affichée (C3) et un futur par graine (C1). Commencer par le siècle et le milliard d'années, les moins chers ;
le palier du million (S1) et l'éventail (C2) viennent ensuite, en lots détachables.

### 7.7 Écarts avec `preparation-e2.2.md`

| PO | Ce que dit la physique |
|---|---|
| Q1, options B et C : saut, puis défilement | **D'accord** ; mais PO ne couvre que les milliards d'années. Les siècles et millénaires demandés par l'owner sont un autre mécanisme, sans saut |
| Q2-A : tout vieillit ensemble | **D'accord** |
| Q7-B : verdict par seuil publié | Aucun seuil trouvé (§ 4.3) : appliquer le repli prévu par PO, option A |
| Q6-A : un seul amas sur la même orbite | Juste pour une orbite liée ; **faux pour un passage rapide**, où une moitié peut s'échapper : deux amas |
| m13 : seul le dégazage de Borisov est cité | L'oubli principal est ʻOumuamua, écart ~50 fois plus grand (§ 6) |
| m6 : âge conservé si la masse change | L'étoile pourrait mourir aussitôt : garder la fraction de vie (§ 1) |
| b5 : un ou dix sauts, même état | Vrai pour l'étoile ; pour les tirages, seulement avec la grille du § 7.4 |
| b6 : bond de 10⁶ ou 10⁹ ans en ≤ 2 s | Tenable avec S3 ; **impossible** avec S1 (30 s à 7 min par million d'années) : prévoir une barre de progression |
| b13 : quantité de mouvement conservée à l'engloutissement | Non vérifiable pendant un bond ; garder la masse seule |
| § 4 : finesse de la date à 10⁹ ans | Confirmé (4 s, puis 64 s à 10¹⁰ ans, calcul) |

## Questions pour l'owner, par ordre d'importance

1. **Jusqu'où veut-on aller dans le temps ?** (a) Quelques siècles, positions fiables. (b) En plus, des bonds de milliards d'années où l'étoile vieillit, sans connaître la place des planètes. (c) En plus, les millions d'années calculés pour de bon, plusieurs
   minutes d'attente. **Recommandé : (b)**, (c) en lot détachable.
2. **Comment montrer que le futur lointain est imprévisible ?** (a) Un seul futur, tiré au hasard et rejouable, annoncé comme « un futur possible », avec un bouton pour en tirer un autre. (b) Plusieurs futurs avec des pourcentages. (c) Ne rien tirer, garder les orbites
   d'aujourd'hui. **Recommandé : (a)** ; (b) plus tard. Dans tous les cas, la précision est affichée.
3. **Le Soleil géant avale-t-il la Terre ?** Le calcul simple dit non, l'étude publiée dit oui grâce aux marées. (a) Ajouter ces marées, pour ce seul cas. (b) Calcul simple avec avertissement. **Recommandé : (a).**
4. **Que laisse une petite étoile qu'on force à exploser ?** (a) Rien : elle est entièrement détruite. (b) Un astre mort choisi par l'utilisateur. **Recommandé : (a)**, seule suite logique de l'énergie d'une supernova ; marqué « hors modèle ».
5. **Une très grosse étoile peut s'effondrer en trou noir sans exploser. On le montre ?** (a) Oui, avec une explication et la possibilité de forcer l'explosion. (b) Non, toutes explosent. **Recommandé : (a)** ; (b) contredit « la physique publiée décide ».
6. **Une planète trop près d'une supernova est-elle supprimée ?** On connaît l'énergie reçue, pas la part absorbée. (a) « Destruction possible, estimation », et elle reste en place. (b) Supprimée au-dessus d'un seuil que nous inventerions. **Recommandé : (a)**, avec une commande pour la détruire.
7. **ʻOumuamua et Borisov : ajouter leur petite accélération mesurée, et 3I/ATLAS, découvert en 2025 ?** (a) Oui aux deux. (b) Trajectoires simplifiées, avec avertissement. **Recommandé : (a)** ; sans elle, ʻOumuamua est faux de millions de kilomètres en un an.

**Si le périmètre doit maigrir**, ordre proposé de retrait : éventail de futurs, palier du million d'années, défilé, vent à vitesse normale, zone habitable.

## Ce qui reste incertain

| Point | État |
|---|---|
| Écart entre [H00] et une grille moderne, surtout au-dessus de 20 M☉ et sous 0,5 M☉ ; saut entre Eker et le modèle avec âge | Non mesurés ; à faire avant de fixer les `TOL` |
| Erreur du moteur au-delà de 100 ans | **Estimée**, pas mesurée : comparaison à DE441 à faire |
| Coût de S1 sur la machine de référence, présence d'AVX-512 | Non mesuré ; temps publiés sur d'autres processeurs |
| Coefficients des lois de [LA08] ; valables pour le système solaire non modifié seulement | À relever ; un Soleil qui perd de la masse sort de leur domaine |
| Conditions d'origine du code SSE/BSE repris par COSMIC et COMPAS | Dépôts sous MIT ; accord d'origine non vérifié. Évité si l'on réécrit depuis l'article |
| Part de l'énergie d'une supernova absorbée par une planète | Aucune source quantitative trouvée |
| Quelle étoile massive explose | Débat ouvert ; dépend du modèle [SU16] |
| Marée d'une géante, coefficients de [MV12] | Extraits lus ; équations à relire avant la spec |
| Cohésion des petits corps | Holsapple et Michel, doi:10.1016/j.icarus.2006.03.013 et doi:10.1016/j.icarus.2007.09.011 : **non lus** |
| Rayon d'une étoile à neutrons | À sourcer ; 10 km n'est qu'une normalisation dans [J17] |

## Sources

Lecture : résumé (R), extraits du texte (E). Articles lus en prépublication arXiv, sauf [DE].

| Clé | Référence | Lu |
|---|---|---|
| [H00] | Hurley, Pols, Tout 2000, MNRAS 315:543, doi:10.1046/j.1365-8711.2000.03426.x, arXiv:astro-ph/0001295 | E |
| [C16] | Choi et al. 2016 (MIST I), ApJ 823:102, doi:10.3847/0004-637X/823/2/102, arXiv:1604.08592 | E |
| [P24] | Andrews et al. (POSYDON v2), arXiv:2411.02376 ; données doi:10.5281/zenodo.22943301 | E |
| Grilles, codes | doi:10.5281/zenodo.7796366 ; doi:10.5281/zenodo.14908017 ; https://stev.oapd.inaf.it/PARSEC/ ; http://basti-iac.oa-abruzzo.inaf.it/ ; https://github.com/COSMIC-PopSynth/COSMIC ; https://github.com/TeamCOMPAS/COMPAS | Pages, licences |
| [PI22] | Pitjeva et al. 2022, arXiv:2201.09804 | E |
| [V11] | Veras et al. 2011, MNRAS, doi:10.1111/j.1365-2966.2011.19393.x, arXiv:1107.1239 | E |
| [V12] | Veras et Wyatt 2012, MNRAS, doi:10.1111/j.1365-2966.2012.20522.x, arXiv:1201.2412 | E |
| [SS08] | Schröder et Smith 2008, MNRAS, doi:10.1111/j.1365-2966.2008.13022.x, arXiv:0801.4031 | E |
| [MV12] | Mustill et Villaver 2012, ApJ 761:121, doi:10.1088/0004-637X/761/2/121, arXiv:1210.0328 | E |
| [K13] | Kopparapu et al. 2013, arXiv:1301.6674 | R |
| [SM09] | Smartt 2009, ARA&A, doi:10.1146/annurev-astro-082708-101737, arXiv:0908.0700 | E |
| [CU18] | Cummings et al. 2018, ApJ, doi:10.3847/1538-4357/aadfd6, arXiv:1809.01673 | E |
| [HE03] | Heger et al. 2003, ApJ 591, doi:10.1086/375341, arXiv:astro-ph/0212469 | E |
| [SU16] | Sukhbold et al. 2016, ApJ 821:38, doi:10.3847/0004-637X/821/1/38, arXiv:1510.04643 | E |
| [F12] | Fryer et al. 2012, ApJ 749:91, doi:10.1088/0004-637X/749/1/91, arXiv:1110.1726 | E |
| [MM20] | Mandel et Müller 2020, MNRAS, doi:10.1093/mnras/staa3043, arXiv:2006.08360 | E |
| [DM25] | Disberg et Mandel 2025, ApJL, doi:10.3847/2041-8213/adf286, arXiv:2505.22102 | E |
| [HO05] | Hobbs et al. 2005, MNRAS 360, doi:10.1111/j.1365-2966.2005.09087.x, arXiv:astro-ph/0504584 | E |
| [J17] | Janka 2017, arXiv:1702.08825 | E |
| [GE03], [TY23] | Gehrels et al. 2003, ApJ 585, arXiv:astro-ph/0211361 (E) ; Thomas et Yelland 2023, arXiv:2301.05757 (R) | E, R |
| [GU11] | Guillochon et al. 2011, ApJ 732:74, doi:10.1088/0004-637X/732/2/74, arXiv:1012.2382 | E |
| [MP20] | Malamud et Perets 2020, MNRAS, doi:10.1093/mnras/staa142, arXiv:1911.12068 | E |
| [ZM20] | Zhang et Michel 2020, A&A, doi:10.1051/0004-6361/202037856, arXiv:2006.14030 | R |
| [DS02] | Debes et Sigurdsson 2002, ApJ 572, doi:10.1086/340291, arXiv:astro-ph/0202273 | E |
| JPL SBDB | https://ssd-api.jpl.nasa.gov/sbdb.api?sstr=1I (puis 2I, 3I) ; Micheli et al. 2018, doi:10.1038/s41586-018-0254-4 (non lu, cité par le JPL) | Données |
| [BS23], [HL23] | Bergner et Seligman 2023, doi:10.1038/s41586-022-05687-w ; Hoang et Loeb 2023, doi:10.3847/2041-8213/acdf57 | Titres seuls |
| [EU21] | Eubanks et al. 2021, arXiv:2103.03289 | E |
| [DE] | Park et al. 2021, AJ 161:105, doi:10.3847/1538-3881/abd414, https://ssd.jpl.nasa.gov/doc/Park.2021.AJ.DE440.pdf ; https://ssd.jpl.nasa.gov/planets/eph_export.html | E |
| [NA] | NASA GSFC, ΔT (Espenak et Meeus, d'après Morrison et Stephenson 2004), https://eclipse.gsfc.nasa.gov/SEhelp/deltatpoly2004.html | Page |
| [HM22] | Hoang, Mogavero, Laskar 2022, arXiv:2205.04170 (cite Laskar et Gastineau 2009, doi:10.1038/nature08096, non lu) | E |
| [Z15] | Zeebe 2015, arXiv:1506.07602 | E |
| [WH] | Javaheri, Rein, Tamayo 2023 (WHFast512), arXiv:2307.05683 | E |
| [ML] | Mogavero et Laskar 2021, arXiv:2105.14976 | E |
| [LA08] | Laskar 2008, Icarus, doi:10.1016/j.icarus.2008.02.017, arXiv:0802.3371 | E |
| [LA10] | Laskar et al. 2011 (La2010), arXiv:1103.1084 | R |
| [MH99], [HA07] | Murray et Holman 1999, arXiv:astro-ph/9903277 ; Hayes 2007, arXiv:astro-ph/0702179 | E, R |
