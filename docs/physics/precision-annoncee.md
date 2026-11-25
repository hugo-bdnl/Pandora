# Précision annoncée du produit (D59)

_Version : 2026-11-04 ; 2026-11-23 (§ 8 : 12 lunes, D112 ; J2 terrestre sur les masses-tests, D113 ; planètes au corps, Uranus et Neptune DE441/DE442, E1.2) ; 2026-11-24 (§ 3 et § 8 : erreur de modèle P-B des masses-tests, D119, information) ; 2026-11-25 (§ 3, § 7 et § 8 : mesures de la campagne officielle B0, `measurements/b0/runs/official/`, commit `505303a`). Propriétaire : `astrophysicist`. Décision : D59 ([arbitrage-ca26-fermeture.md](arbitrage-ca26-fermeture.md)).
L'interface et la documentation utilisateur citent les § 1 et § 2 ; les § 3 à 7 en sont la justification. Chiffres astéroïdes
**remesurés le 2026-11-04** après R3, R2 réservé au contrôle (D60), jeu `data/testmasses/full/` (10 000 objets, 101 années), journal
`measurements/p4b/ca26-d60-closure-full-travail-f6f77f6.log`. Le texte de référence est en français ; la traduction se fait à l'enregistrement des clés i18n._

## 1. Texte court (interface)

> **Précision des petits corps.** À la date de départ, la position d'un astéroïde s'écarte de JPL Horizons de 17 m en médiane, de
> moins de 350 m dans 99 % des cas et de 64 km au pire. Sur un an simulé depuis un état JPL, l'écart reste sous 1 km dans 99 % des cas
> et atteint 151 km au pire. Depuis une date de départ éloignée de tout état JPL, cas le plus défavorable, il reste sous 2,1 km dans
> 99 % des cas et sous 7,3 km dans 99,9 % des cas, avec 86 km au pire sur un cas sur dix mesuré. Les comètes sont moins précises : leur dégazage n'est pas simulé, et l'écart dépasse 1 000 km pour
> les pires d'entre elles.

## 2. Texte complet (documentation utilisateur)

**Ce que vous pouvez attendre.** Pandora part des données de JPL Horizons et simule ensuite le système solaire avec sa propre
physique. Les chiffres ci-dessous disent à quel point le résultat suit JPL, sur toute la plage de dates (1976 à 2076), tant
qu'aucun événement n'a modifié le système.

- **Planètes, Lune, Soleil et les trois gros astéroïdes simulés (Cérès, Pallas, Vesta).** Ils partent de l'état de JPL. Après un an,
  l'écart admis est de 1 km pour les planètes et le Soleil, 3 km pour Cérès, Pallas et Vesta, 60 km pour la Lune.
- **Astéroïdes, à la date de départ.** Leur position vient d'un état JPL annuel, propagé jusqu'à la date choisie. Dans le pire cas de
  date, l'écart à JPL est de 17 m en médiane, 350 m dans 99 % des cas, 1,5 km dans 99,9 % des cas, et 64 km au maximum (astéroïde numéro 2005,
  janvier 2064). Environ 0,2 % des cas dépassent 1 km.
- **Astéroïdes, après un an simulé.** Depuis un état JPL, l'écart reste sous 1 km dans 99 % des cas, sous 3,7 km dans 99,9 % des cas,
  et atteint 151 km au maximum. Ce cas ne vaut que si la simulation part exactement d'un état JPL.
- **Astéroïdes, après un an simulé depuis une date quelconque.** La plupart des dates de départ ne tombent pas sur un état JPL : la
  position y est déjà propagée, et son écart se cumule. Dans le pire cas de date, à mi-chemin entre deux états JPL, l'écart reste sous
  2,1 km dans 99 % des cas et sous 7,3 km dans 99,9 % des cas, avec 86 km au maximum sur un cas sur dix mesuré.
- **Comètes.** Une comète dégaze près du Soleil, et ce jet la pousse. Pandora ne simule pas cet effet. À la date de départ, l'écart
  médian est de 140 m, mais il dépasse 10 km pour 59 comètes, 100 km pour 13 et 1 000 km pour 2 (au pire 14 044 km pour le fragment
  205P-B). Une comète active peut ensuite s'écarter de plusieurs milliers de kilomètres à chaque passage près du Soleil. Le
  panneau d'une comète porte une mention à ce sujet.

**Pourquoi ces grands écarts sont rares.** JPL tient compte de 16 gros astéroïdes, Pandora de 3. Quand un petit astéroïde croise de
près l'un des 13 autres, il est dévié de quelques kilomètres à 150 km par an. Ces rencontres sont rares, d'où une médiane très
basse et un maximum élevé.

**Ce que cela change pour vous.** À l'écran, rien : 151 km à 2 unités astronomiques valent 0,1 seconde d'arc. Un impact sur une
planète ne change pas non plus (64 km contre 6 378 km de rayon terrestre). En revanche, ces chiffres excluent de reproduire un
passage réel à quelques dizaines de kilomètres entre deux astéroïdes pour les cas concernés.

**Ce que « JPL » veut dire ici.** La référence est JPL Horizons, avec les solutions orbitales relevées lors de l'extraction des données
(octobre 2026). JPL met ses orbites à jour : une comparaison avec le Horizons du jour peut donc donner un écart plus grand que
ceux-ci. JPL n'est pas non plus la réalité : son incertitude atteint 13 km en 2075 pour l'astéroïde numéro 2005, et 240 000 km pour Apophis
après son passage de 2029.

**Après un événement.** Dès qu'un événement modifie le système, la comparaison à JPL n'a plus de sens et ces chiffres ne
s'appliquent plus.

## 3. Chiffres et sources

Écart de position `|Δr|`. « Pire date » : milieu de chaque paire d'époques, soit ≈ 183 j de propagation (16 j pour une comète), pire
des deux sens. Une date proche d'une époque stockée (2 juillet pour un astéroïde) fait mieux. Astéroïdes sans paramètre : produit (14 corps)
sans recalage du massif, contre la référence (27 corps) avec recalage. Journal : `measurements/p4b/ca26-d60-closure-full-travail-f6f77f6.log`.

| Population | Instant | Médiane | p99 | p99,9 | Max | Contrôle | Source |
|---|---|---|---|---|---|---|---|
| Astéroïdes sans paramètre non gravitationnel : 9 186 objets, 920 091 milieux | T0, pire date | 0,0167 km | **0,353 km** | 1,530 km | **64,10 km** (2005, 2064-01-01 ; Horizons direct 64,10 km) | `TOL-38`, bloquant | [arbitrage § 3.1](arbitrage-ca26-fermeture.md#31-écart-réel-en-production-sur-full) |
| Astéroïdes sans paramètre, 1 842 808 mesures | + 1 an depuis un état JPL | 0,0575 km | 0,978 km | 3,659 km | **151,2 km** (3946) | `TOL-40b`, information | [arbitrage § 2.2 et § 6](arbitrage-ca26-fermeture.md#22-preuve-causale--rejouer-avec-les-13-perturbateurs-manquants) |
| Astéroïdes sans paramètre, 92 066 mesures (1 milieu sur 10) | + 1 an depuis un T0 dérivé à mi-paire | 0,121 km | **2,032 km** | **7,213 km** | 85,7 km | `TOL-40b`, information : p99 et p99,9 au-delà du seuil, non bloquant | Journal ci-dessus |
| Astéroïdes avec paramètres non gravitationnels | T0, écart entre les deux sens | 0,17 km | 2,4 km | Non consigné | 30 km (effet des perturbateurs seul : 16,1 km) | `TOL-39` | [arbitrage § 3.1](arbitrage-ca26-fermeture.md#31-écart-réel-en-production-sur-full) |
| Comètes : pire écart par comète, sur 16 j | T0, écart entre les deux sens | 0,14 km | p90 : 10,7 km | Non consigné | 14 044 km (205P-B) ; 1 441 km (73P-BT) | `TOL-39` | [arbitrage § 3.1](arbitrage-ca26-fermeture.md#31-écart-réel-en-production-sur-full) |
| T0 dans un jour de fenêtre de rencontre | Moins d'un jour vers l'avant | — | — | — | 0,58 km (Apophis ; 7 181 paires) | `TOL-48` | [arbitrage § 1](arbitrage-ca26-fermeture.md#1-constat) |
| 14 corps massifs | T0 | État Horizons | | | | `TOL-31` | [tolerances.md](tolerances.md#corps-étoiles-repères-temps) |
| 14 corps massifs | + 1 an | Seuils : 1 km (planètes, Soleil), 3 km (Cérès, Pallas, Vesta), 60 km (Lune) | | | Oracle : 0,23 km ; 0,70 km ; 19 km | `TOL-01` à `TOL-06` | [tolerances.md](tolerances.md) |
| Masses-tests, erreur du modèle P-B (E1.2, D119) : produit (membres sous `R_PB`, raccord C², barycentre seul au-delà de 1,25 `R_PB`) contre les membres toujours vus ; 40 masses-tests × 8 phases, pire cas ; cas 3 : 4 masses-tests synthétiques près de Jupiter et Saturne | + 20 ans, sans comparaison à JPL | — | — | — | 27,3 m sans événement ; 367 m (Soleil × 1,5), 794 m (× 1,75), **806 m** (× 2) ; cas 3 : 160,8 / 42,4 m (Jupiter, 0,5 / 1,5 `R_PB`), 198,1 / 104,5 m (Saturne) | Information, **pas un seuil de test** ; `TOL-72` borne l'accélération | `measurements/b0/runs/official/b0-5-tol53.md` l. 10, 19 à 21 (colonne « Produit contre vérité ») et l. 42 à 45 (cas 3), campagne officielle du 2026-11-25 ; [lunes § 5.3](lunes-et-aplatissement.md#53-piste-b--champ-lointain-quadripolaire-moyen-mesurée-non-retenue-d119) |

La ligne « T0 dérivé » est le cas d'une date de départ ordinaire : produit et référence partent chacun de leur état de milieu, l'écart à T0 y est
donc inclus. Son maximum (85,7 km) est plus bas que celui de la ligne précédente parce qu'elle ne porte que sur 1 milieu sur 10, vers l'avant : ce
n'est ni une borne ni un gain. Les centiles sont les chiffres utiles.

Pour les deux lignes « écart entre les deux sens », l'écart mesuré encadre l'erreur entre sa moitié et sa valeur : le modèle de
référence n'y est pas une vérité, car le dégazage et l'effet Yarkovsky lui manquent aussi.

Dépassements à T0, astéroïdes sans paramètre (mesure de `8e6481c`, sur 918 435 milieux, non recomptée) : 1 798 milieux au-delà de 1 km (0,196 %, 1 253 objets au moins une fois en 101 ans), 315 au-delà
de 3 km (274 objets), 31 objets au-delà de 10 km. Ces cas viennent des rencontres avec les 13 perturbateurs absents (97 % des
dépassements de fermeture, [arbitrage § 2.2](arbitrage-ca26-fermeture.md#22-preuve-causale--rejouer-avec-les-13-perturbateurs-manquants)).

Ordre de grandeur de la visibilité : 151 km à 2 au valent 0,10″ ([arbitrage § 3.2](arbitrage-ca26-fermeture.md#32-ce-que-voit-lutilisateur)).

## 4. Référence choisie

| Élément | Choix | Source |
|---|---|---|
| Référence externe | JPL Horizons : DE441 et perturbateurs SB441-N16 | [arbitrage § 2.1, § 10](arbitrage-ca26-fermeture.md#21-liste-réelle-des-perturbateurs-de-jpl) |
| Solutions | Figées dans `horizons_source` à l'extraction du 2026-10-28 ; le jeu est vérifié par son manifeste | [arbitrage § 7](arbitrage-ca26-fermeture.md#7-objets-re-résolus-par-jpl) |
| Instrument de mesure sur tout le jeu | Modèle à 27 corps (14 + 13 perturbateurs), depuis le même état, hors produit | [validation.md](validation.md#exactitude-et-fermeture-des-masses-tests-d59) |
| Contrôle de cet instrument | Écart à Horizons ≤ 0,20 km sur 20 objets (14 pires + 6 témoins, requêtes directes du 2026-11-04) | [arbitrage § 3.1](arbitrage-ca26-fermeture.md#31-écart-réel-en-production-sur-full) |

Ce que vaut cette référence ([arbitrage § 3.3](arbitrage-ca26-fermeture.md#33-ce-que-vaut-la-référence)) :

- Incertitude formelle à 3σ sur la distance à la Terre : 2005 : 1,1 km (2026), 13 km (2075) ; 99942 Apophis : 1,4 km (2026), 240 580 km (2075).
- L'écart à T0 dépasse cette incertitude sur les pires objets (64 km contre 13 km pour 2005) : ce n'est pas du bruit.
- Cette covariance ne compte pas l'incertitude sur les GM des perturbateurs. Celle des GM de DE441 par objet est **NON VÉRIFIÉE**.
- 150 objets sur 10 000 ont été re-résolus par JPL depuis l'extraction. Écart stocké / Horizons actuel, 2026 : astéroïdes médiane 0,15 km,
  max 187 km ; comètes médiane 88 km, max 1 433 km. En 2076 : astéroïdes max 773 km, comètes max 38 183 km ([arbitrage § 7](arbitrage-ca26-fermeture.md#7-objets-re-résolus-par-jpl)).

## 5. Limite sur les comètes

- Le dégazage n'est pas modélisé (Newton + 1PN) ; il domine l'erreur, pas les perturbateurs (effet ≤ 0,34 km sur 16 j).
- Sur 583 comètes de `full/` : 59 > 10 km, 13 > 100 km, 2 > 1 000 km à T0. `TOL-39` n'a pas de marge informative pour un fragment
  (borne de 797 000 km pour 205P-B).
- `TOL-39` borne la propagation contre l'état stocké, **pas la distance à la comète réelle**. Deux solutions JPL de 2P diffèrent de 22 à
  71 678 km selon la date ([masses-tests-donnees.md § 6, O-2](masses-tests-donnees.md#6-points-ouverts)).
- Au-delà de T0 : ~1 600 km de borne et 1 390 km mesurés en 182 j pour 67P au périhélie de 1976, soit plusieurs milliers de km par
  passage au périhélie ([masses-tests-donnees.md § 2.1](masses-tests-donnees.md)). **Non mesuré à + 1 an sur tout le jeu.**
- Le panneau d'une comète porte la mention EF-44. Même limite, en plus petit, pour les astéroïdes à effet Yarkovsky.

## 6. Ce qui n'est pas mesuré

- **Maximum à + 1 an depuis un T0 dérivé sur toutes les dates.** Les centiles sont mesurés (§ 3), sur 1 milieu sur 10. Le maximum exhaustif ne l'est
  pas : ~230 km au pire (151 km × 548 j / 365 j) reste une **estimation**.
- Comptes de dépassement du § 3 après R3 : non recomptés.
- Au-delà d'un an pour un petit corps : pas de chiffre de produit. Horizon de référence : `TOL-05`.
- Modèle de force complet d'Horizons pour les petits corps au-delà des 16 perturbateurs : **NON VÉRIFIÉ**.

## 7. Quand réviser ce texte

| Déclencheur | Action |
|---|---|
| Livraison de R2 et R3 (D59, D60) | **Fait le 2026-11-04** : R3 livrée, R2 réservé au contrôle, §§ 1 à 3 remesurés |
| Ajout des 13 perturbateurs, redemandé à CA-80 (≥ 1,2 an/s, ENF-01 tenu) | Les chiffres changent : ~0,2 km à T0, ~1 km ceinture et ~3 km géocroiseurs à + 1 an ([arbitrage § 4](arbitrage-ca26-fermeture.md#4-options)) ; `TOL-38` à revoir |
| Nouvelle version des données | Tout remesurer : les chiffres valent pour un jeu figé |
| Banc des lunes (B0, puis recette d'E1.2) | **B0 fait le 2026-11-25** (§ 8 : mesures officielles de Pandora) ; à refaire à la recette d'E1.2 et après le test « Puck = 0 » du lot 1 (`TOL-63`) |
| Mesure officielle de B0-5 / `TOL-53`, ou activation de la piste (b) (`PbConfig.quadrupole_far`) | **Mesure officielle faite le 2026-11-25** : chiffres de développement confirmés (§ 3, § 8). À refaire si la piste (b) est activée (D119 la laisse inactive) |

## 8. Lunes et planètes au corps (E1.2)

Proposition de texte (complément du § 2, à reprendre par le PO ; chiffres de la **campagne officielle B0** du 2026-11-25,
`measurements/b0/runs/official/b0-3-scheme.md` l. 41 à 52, écart planétocentrique à Horizons `500@b`, T0 = 2026-01-01 ;
la Lune n'est pas dans B0 : oracle de `TOL-74`, [tolerances.md](tolerances.md#lunes-sous-systèmes-et-aplatissement-e12)) :

| Lune | + 1 an (km) | + 10 ans (km) | Lune | + 1 an (km) | + 10 ans (km) |
|---|---|---|---|---|---|
| Io | 6,70 | 13,46 | Triton | 5,58 | 55,68 |
| Europe | 1,15 | 16,64 | Charon | 2,25 | 22,71 |
| Ganymède | 0,88 | 7,49 | Miranda | 0,90 | 12,07 |
| Callisto | 9,08 | 91,50 | Ariel | 2,87 | 37,03 |
| Titan | 161,58 | 1 564,40 | Umbriel | 1,92 | 20,53 |
| | | | Titania | 2,89 | 28,51 |
| | | | Obéron | 5,84 | 59,09 |


> **Lunes.** Les grandes lunes sont simulées avec leur planète, qui tient compte de son aplatissement. Après dix ans, la position
> d'une lune galiléenne reste à moins d'une centaine de kilomètres de JPL, ce qui place ses passages devant Jupiter à une
> dizaine de secondes près ; la Lune reste à une cinquantaine de kilomètres, soit une éclipse à moins d'une minute près. Titan
> s'écarte davantage (de l'ordre de 1 500 km en dix ans), pour une cause pas encore identifiée ; les lunes d'Uranus, de Neptune
> et de Pluton restent sous 60 km.

**Uranus et Neptune : limite de la référence.** Pandora part des barycentres de système de DE441. Les éphémérides de satellites
qu'Horizons utilise aujourd'hui pour Uranus et Neptune (URA184, NEP098) sont ajustées sur **DE442**, dont les barycentres diffèrent
de ceux de DE441 de 1 141 km (2026) à 2 346 km (2036) pour Uranus et de 336 à 540 km pour Neptune (mesure du 2026-11-23, Horizons
`799@0` contre `7` + `799@7`). Cet écart mesure l'incertitude actuelle des éphémérides d'Uranus et de Neptune, pas une erreur de
Pandora ; il ne se voit qu'en comparant la position absolue de la planète à celle d'Horizons. Texte proposé :

> **Uranus et Neptune.** Leur position vient de l'éphéméride JPL DE441. JPL a publié depuis une solution plus récente qui les
> déplace de 1 000 à 2 400 km (Uranus) et de 300 à 550 km (Neptune) sur la période 2026–2036 : c'est l'ordre de grandeur de
> l'incertitude actuelle sur ces deux planètes.

Autres limites à annoncer : planètes affichées à leur centre réel à quelques kilomètres près (Saturne : jusqu'à ~15 km, Japet et
lunes moyennes non simulées) ; niveau `Analytic` sans aplatissement ([lunes § 8](lunes-et-aplatissement.md#8-niveau-analytic-dun-membre)).

**Erreur de modèle des masses-tests près d'un système de lunes (D119, 2026-11-24).** Une masse-test voit les lunes et
l'aplatissement de la planète sous `R_PB` (Jupiter 1,31 au, Saturne 0,98 au, Uranus 0,31 au, Neptune 0,33 au, Pluton 0,040 au), le
barycentre du système seul au-delà de 1,25 `R_PB`, avec une transition quintique entre les deux
([lunes § 5.1](lunes-et-aplatissement.md#51-r_pb)). Ce modèle est retenu seul et son erreur est publiée (D119) : elle est bornée
à 10⁻¹³ m s⁻² en accélération (`TOL-72`) et vaut, en position à + 20 ans, contre une simulation qui voit toujours les lunes (ligne
« Masses-tests, erreur du modèle P-B » du § 3) :

| Cas (pire masse-test, 20 ans) | Écart |
|---|---|
| Sans événement | 27,3 m |
| Soleil × 1,5 / × 1,75 / × 2 | 367 / 794 / 806 m |
| Masse-test à 0,5 / 1,5 `R_PB` de Jupiter | 160,8 / 42,4 m |
| Masse-test à 0,5 / 1,5 `R_PB` de Saturne | 198,1 / 104,5 m |

Caractère : **information, pas un seuil de test** ; `TOL-53` mesure l'erreur de pas sur ce même modèle, séparément (PASS, pire
5,08 m). Source : `measurements/b0/runs/official/b0-5-tol53.md` l. 10, 19 à 21 et 42 à 45 (campagne officielle B0 du 2026-11-25,
commit `505303a` ; valeurs exactes 27,3 ; 367,4 ; 793,9 ; 806,1 ; 160,752 ; 42,395 ; 198,133 ; 104,452 m, identiques à la mesure
de développement). Ces écarts comparent deux modèles de Pandora, pas Pandora et JPL. Sans événement, 27,3 m en
20 ans reste très sous l'écart des astéroïdes à JPL après un an (§ 3 : p99 de 0,98 km) ; après un événement, la comparaison à JPL
n'a plus de sens (§ 2). À l'écran, rien : 806 m vus à 1 au valent 1,1 milliseconde d'arc. La piste (b) (quadripôle moyen au-delà de `R_PB`) les ramène à 31,5 m au plus (2,0 à 31,5 m) mais
coûte ×1,19 à ×1,28 sur les masses-tests (mesure de développement, hors campagne officielle), au-delà du ×1,2 de D111 : mesurée, non retenue
([lunes § 5.3](lunes-et-aplatissement.md#53-piste-b--champ-lointain-quadripolaire-moyen-mesurée-non-retenue-d119)).
