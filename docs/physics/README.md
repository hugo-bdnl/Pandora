# Référence physique — Pandora

_Version : 2026-10-11 ; 2026-11-23 (E1.2 : lunes, aplatissement, ombres, `TOL-60` à `TOL-79`) ; 2026-11-25 (revue CA-99) ; 2026-12-23 (E2.1 : création d'astres, `TOL-81` à `TOL-88`) ; 2026-12-24 (E2.2a : événements et avance longue, `TOL-89` à `TOL-99`) ; 2026-12-27 (E2.3 : effets visuels, `TOL-100` à `TOL-105`). Propriétaire : `astrophysicist`. Statut : **référence R1** (les valeurs marquées « provisoire » seront figées après le banc de précision)._

Ce dossier est la **seule référence** pour `physics-dev` (implémentation) et `qa-engineer` (tests). Toute constante,
formule ou tolérance utilisée dans le code ou les tests doit renvoyer à une section de ces fichiers. Une valeur
absente ici ne doit pas être inventée : demander à `astrophysicist`.

## Index

| Fichier | Contenu |
|---|---|
| [README.md](README.md) | Unités, repères, échelles de temps, conventions, traçabilité EF/ENF, points ouverts |
| [constantes.md](constantes.md) | Constantes fondamentales, paramètres des 14 corps R1 (GM, rayons, densités), position galactique et magnitudes du Soleil (ENF-21, CA-62), sources et incertitudes |
| [modele-dynamique.md](modele-dynamique.md) | Équations du mouvement, terme 1PN, réglages IAS15, détection de collision, application des événements, tir visé |
| [precision-annoncee.md](precision-annoncee.md) | **Précision annoncée du produit (D59)** : texte à citer par l'interface et la documentation utilisateur, chiffres mesurés, référence, limite sur les comètes |
| [masses-tests-pas-decouples.md](masses-tests-pas-decouples.md) | Masses-tests à pas découplés (D21) : blocs dyadiques, `dt_max`, limiteur de rencontre, points de synchronisation, pistes de réduction du coût |
| [evenements-corps-massifs.md](evenements-corps-massifs.md) | Modification et retrait d'un corps massif (P5b) : procédure à `t_e`, repère sans recentrage, bilans, cas limites, Soleil retiré, `dt_max` après événement, prédicteurs, tests d'acceptation, `TOL-49` à `TOL-53` |
| [impacts.md](impacts.md) | Fusion, bilan d'énergie, cratère (Collins et al. 2005), régimes (Leinhardt & Stewart 2012), débris, limite de Roche |
| [etoiles.md](etoiles.md) | Relations masse–luminosité, masse–rayon, masse–température (Eker et al. 2018), couleur, domaines de validité |
| [catalogue-etoiles.md](catalogue-etoiles.md) | Fond de ciel E1.1 (EF-43, CA-63) : Gaia DR3 G ≤ 10 + complément Hipparcos (K6), licences, bande V commune, propagation des positions, distances |
| [arbitrage-ca26-fermeture.md](arbitrage-ca26-fermeture.md) | Fermeture des masses-tests sur le jeu complet : cause (13 perturbateurs SB441-N16 absents), erreur réelle en production, options et décision D59 pour CA-26 |
| [masses-tests-donnees.md](masses-tests-donnees.md) | Liste des 10⁴ masses-tests réelles (P-3), comètes et forces non gravitationnelles, politique d'époques (K5) avec fenêtres de rencontre, contrôles au build, `TOL-38` à `TOL-40b`, `TOL-48` |
| [rendu-photometrie.md](rendu-photometrie.md) | Rendu R2 : atmosphère (verdict sur la référence Monte-Carlo de B6, terme sol–ciel manquant), loi photométrique des anneaux de Saturne (Salo & French 2010), point zéro V en lux |
| [lunes-et-aplatissement.md](lunes-et-aplatissement.md) | **E1.2** : sous-systèmes des 12 lunes (D99, D112 ; repère, équations, J2/J4, figure des Galiléennes, 1PN planétaire), conditions initiales, `R_PB`, critères de rupture et « lune non liée » (EF-45), dissolution, niveau `Analytic`, cible D103 en km, Roche, forme aplatie, questions owner |
| [ombres-eclipses.md](ombres-eclipses.md) | **E1.2** : fonction d'ombre M2 (Soleil étendu, assombrissement, ellipsoïdes, anneaux), temps de lumière, Lune cuivrée, références des 5 captures D106, événements de contrôle D103 |
| [orientation-corps.md](orientation-corps.md) | **E1.2** (D136) : axe et rotation propre de chaque corps (éléments IAU, formules, instant, cas tranchés), validation Horizons, méridien des cartes |
| [creation-astres.md](creation-astres.md) | **E2.1** : étoile et planète créées (rayon selon composition, albédo, rotation), température d'équilibre, placement par éléments, orientation, avertissements de stabilité et jeu de cas, photométrie, distance minimale d'un système isolé, effets négligés |
| [exemples-astres.md](exemples-astres.md) | **E2.1, lot 3b** (EF-60) : préréglages d'étoile, planète, astéroïde et météore, valeurs sourcées et écart avec les lois, objets de comparaison, phrases FR et EN avec leurs conditions, bornes des curseurs |
| [evenements-astres.md](evenements-astres.md) | **E2.2a** : supernova forcée (reste, impulsion, orbites, énergie reçue), rupture par marée, visiteurs réels et inventés, rapport de système, avance longue (paliers d'erreur, axe de la Terre, astéroïdes remis en place) |
| [effets-visuels.md](effets-visuels.md) | **E2.3** : ce que l'on dessine d'une supernova, d'une planète rompue ou reformée et d'un impact (éclat, taille, durée, température), données à enregistrer avec l'événement, `TOL-100` à `TOL-105` |
| [validation.md](validation.md) | Plage de T0, protocoles de test (Horizons, Kepler, conservation, collisions, déterminisme, REBOUND) |
| [tolerances.md](tolerances.md) | **Toutes les tolérances numériques** (fichier cité par la skill `physics-validation`) |

## Unités

- **SI en interne, float64** (ADR-0003) : m, s, kg, m s⁻¹, m s⁻², J, W, K.
- **Paramètre gravitationnel GM (m³ s⁻²) = grandeur primaire de la dynamique.** La masse en kg n'est qu'une grandeur
  d'affichage ou de saisie : `masseKg = gmM3PerS2 / G`. Raison : GM☉ est connu à ~10⁻¹¹ près (éphémérides) alors que
  G n'est connu qu'à 2,2 × 10⁻⁵ près (CODATA 2022, voir [constantes.md](constantes.md#constantes-fondamentales)).
  Utiliser `G × M` dans la dynamique introduirait une erreur relative de 2 × 10⁻⁵ sur GM☉, soit une erreur
  de mouvement moyen de 10⁻⁵ : ~10⁴ km par an sur la position de la Terre. IAU 2015 Résolution B3 (point 5)
  recommande d'ailleurs d'exprimer les masses SI comme `(GM)/G` en citant la valeur de G utilisée.
- Les noms et types portent l'unité : `positionM`, `velocityMPerS`, `gmM3PerS2`, `radiusM`, `epochTdbS`, `energyJ`.
- Les angles internes sont en radians ; les degrés et secondes d'arc ne servent qu'à l'affichage et aux tests.

## Repère

- **Repère de la simulation : ICRF, origine au barycentre du système solaire (SSB)**, axes équatoriaux ICRF
  (pas l'écliptique). C'est le repère des vecteurs Horizons demandés avec `CENTER='500@0'`, `REF_SYSTEM='ICRF'`,
  `REF_PLANE='FRAME'` (paramètres exacts : [validation.md](validation.md#extraction-horizons)).
- Le barycentre du **sous-système simulé** (14 corps) n'est pas exactement le SSB d'Horizons, qui inclut 343
  astéroïdes et des objets transneptuniens (Park et al. 2021). Mesuré le 2026-10-11 : vitesse du barycentre des
  14 corps ≈ 1,7 × 10⁻⁵ m s⁻¹ par rapport au SSB, soit **~53 km par siècle**. C'est la quantité de mouvement des
  corps absents, Éris surtout, changée de signe ([mesure](../../measurements/e22a-avance/LECTURE.md)). On **ne recentre pas** l'état
  initial : EF-01 exige que l'état initial soit identique au JSON. Cette dérive est incluse dans les tolérances
  de [tolerances.md](tolerances.md).
- Repère relatif à un corps (saisie EF-22, affichage) : translation pure, `r = r_bary − r_corps(t)`,
  `v = v_bary − v_corps(t)`, sans rotation. Aucun repère tournant ni écliptique n'est utilisé dans le noyau.

## Échelles de temps

- **Temps interne : TDB**, en secondes depuis J2000 TDB (JD 2451545,0 TDB = 2000-01-01T12:00:00 TDB),
  variable `epochTdbS` (float64). Les éphémérides DE440/DE441 sont intégrées en TDB (Park et al. 2021).
- **Conversion UTC → TDB (à la frontière UI uniquement, ADR-0003)** :

| Étape | Formule | Source |
|---|---|---|
| UTC → TAI | `TAI = UTC + ΔAT`, ΔAT = TAI − UTC tiré d'une table de secondes intercalaires. Depuis le 2017-01-01 0 h UTC : **ΔAT = 37 s** « jusqu'à nouvel ordre » ; pas de seconde intercalaire fin décembre 2026. | IERS Bulletin C 72 (2026-07-06), https://datacenter.iers.org/data/latestVersion/bulletinC.txt (consulté 2026-10-11) |
| TAI → TT | `TT = TAI + 32,184 s` (exact) | IERS Conventions 2010, TN 36, §10.1 p. 151, https://iers-conventions.obspm.fr/content/chapter10/tn36_c10.pdf |
| TT → TDB | `TDB − TT = 0,001657 sin(628,3076 T + 6,2401) + 0,000022 sin(575,3385 T + 4,2970) + 0,000014 sin(1256,6152 T + 6,1969) + 0,000005 sin(606,9777 T + 4,0212) + 0,000005 sin(52,9691 T + 0,4444) + 0,000002 sin(21,3299 T + 5,5431) + 0,000010 T sin(628,3076 T + 4,2490)` (s ; arguments en rad), `T = (JD_TT − 2451545,0)/36525` | Kaplan 2005, USNO Circular 179, éq. 2.6 (arXiv:astro-ph/0602086). Erreur max ≈ 10 µs de 1600 à 2200 (même source). |

- Vérification faite le 2026-10-11 : pour 2026-01-01 00:00 UTC, la formule donne TDB − UTC = 69,1839195 s ;
  Horizons (quantité 30, `TDB-UT`) donne 69,183920 s. Écart 0,5 µs.
- **TDB → UTC (affichage)** : inversion par 2 itérations de point fixe (l'écart TDB − TT < 2 ms rend l'itération
  convergente au premier pas à mieux que 10⁻⁹ s).
- **Table des secondes intercalaires** : embarquée (`crates/world/src/time.rs`, `LEAP_SECONDS`, 28 entrées de
  1972-01-01 à 2017-01-01, ΔAT de 10 s à 37 s, champ `source` non vide par entrée) ; la plage T0 commence en 1976, après
  l'abandon de l'UTC « élastique » d'avant 1972 (une date avant 1972-01-01 est refusée, `time-before-leap-table`).
  Sources : NAIF, noyau `naif0012.tls`, `DELTET/DELTA_AT`
  (https://naif.jpl.nasa.gov/pub/naif/generic_kernels/lsk/naif0012.tls, consulté le 2026-11-03) ; IERS,
  `Leap_Second.dat`, mise à jour par le Bulletin C 72 (https://hpiers.obspm.fr/iers/bul/bulc/Leap_Second.dat,
  consulté le 2026-11-03, expire le 2027-06-28). Les deux listes donnent les mêmes 28 dates et valeurs. **Dates
  futures** : ΔAT = 37 s est extrapolé ; une seconde intercalaire future est imprévisible (CGPM 2022, Résolution 4 :
  « the maximum value for the difference (UT1-UTC) will be increased in, or before, 2035 » ; la nouvelle valeur
  maximale est renvoyée à la CGPM de 2026 ; https://www.bipm.org/en/cgpm-2022/resolution-4, consulté le 2026-11-03).
  Le code suppose des sauts de + 1 s (test de la table) ; une seconde intercalaire négative, permise par la définition
  de l'UTC, demanderait d'adapter `ends_with_leap_second` et l'inverse. L'UI affiche
  l'UTC futur comme « UTC extrapolé ». **Seconde intercalaire** : 23:59:60 n'est admise que le dernier jour d'un saut
  (les sauts de la table), l'étiquette 23:59:60 reçoit le ΔAT d'avant le saut ; `tdb_s_to_utc` rend `second = 60 + fraction`
  à l'intérieur du saut.
- **Fonctions transcendantes** : la conversion UTC ↔ TDB utilise `sim::det_math::sin` (libm, D3) ; elle est hors de
  la boucle d'intégration, donc sans effet sur le déterminisme de la dynamique (ADR-0002).
- **Horloge de simulation (EF-05 à EF-07)** : `SimClock` (`crates/world/src/time.rs`) est une valeur immuable
  `(t_réf, mur_réf, facteur, pause)` ; `cible(mur) = t_réf + facteur × (mur − mur_réf)` (figée en pause). Chaque
  changement (facteur, pause, saut, retour) rebase `t_réf` sur la cible courante : le temps simulé est continu. Facteur
  accepté : de 1 s/s (EF-06) à la plage entière par seconde (`T0_MAX − T0_MIN` ≈ 3,19 × 10⁹ s/s ≈ 101 ans/s, soit plus
  de 1 an/s), toujours en avant. Plage de simulation : 1976-01-01 00:00 TDB ≤ t ≤ 2076-12-31 00:00 TDB, bornes
  incluses (D42), soit en UTC 1975-12-31 23:59:13,816 à 2076-12-30 23:58:50,816 (TDB − UTC = 46,183902 s et 69,183904 s, ΔAT extrapolé à 37 s au-delà de la table) : une saisie « 2076-12-31 00:00 UTC » est refusée ; un saut ou un retour hors plage est refusé (`world-out-of-range`), un retour avant l'ancre (T0 ou
  dernier saut) aussi (`world-rewind-before-anchor`). **`Rewind(t)` est un retour** : `t` entre l'ancre et l'instant
  courant du monde ; un `t` futur est refusé (`world-rewind-to-future`), le futur passe par l'horloge ou par `Jump`
  (revue P4, I4). **Autorité unique** : l'hôte possède la `SimClock` et la publie ; la présentation la lit à chaque image
  (`HostHandle::present_tdb_s`). **Avance du monde** sur la date présentée : `min(facteur × 0,25 s, 32 j)`, strictement
  dans la fenêtre de polynômes retenue (au moins 64 j derrière l'instant du monde), même à 5 ans/s. L'heure murale est toujours injectée (aucune horloge système
  dans le noyau hors `host.rs`).

## Conventions

| Sujet | Convention |
|---|---|
| Identité des corps | Identifiant stable (`bodyId`), jamais réutilisé ; l'ordre des boucles de force suit un index déterministe (voir [modele-dynamique.md](modele-dynamique.md#déterminisme)) |
| Planètes à satellites non simulés | E1.1 : Mars, Jupiter, Saturne, Uranus, Neptune, Pluton = **barycentre du système** (Horizons 4 à 9), GM du système (DE440). **E1.2** : Mars au corps 499 (GM `GM4`) ; les 5 autres au corps dans leur sous-système, le global portant le barycentre au GM système de DE440 (`GM_B^glob`, depuis le 2026-12-18 ; le sous-système garde `μ_S`, [lunes § 4.2](lunes-et-aplatissement.md#42-gm-du-barycentre-dans-le-global--gm-système-de-de440-révisé-le-2026-12-18-lot-4b)) |
| Rayon de collision | Rayon moyen volumétrique (sphère) ; **E1.2** : Terre, Mars et géantes en ellipsoïdes de révolution `pck00011` (collision, rendu, ombres, D104), lunes en sphères de rayon moyen |
| Vitesse héliocentrique (EF-10) | `|v_corps − v_Soleil|` (vitesses barycentriques au même instant TDB) |
| Distance au Soleil (EF-10) | `|r_corps − r_Soleil|`, centre à centre |
| Énergie TNT | 1 tonne de TNT = 4,184 × 10⁹ J (NIST SP 811, annexe B.8, « ton of TNT (energy equivalent) ») |
| Masse affichée des planètes géantes | E1.1 : « masse du système ». **E1.2** : masse de la planète seule (GM de l'éphéméride de satellites / G) ; masse dynamique `μ_P'` (lunes repliées incluses) en provenance `Derived` |
| « estimation » | Toute grandeur issue d'une loi d'échelle (cratère, régime, débris) est affichée comme estimation (EF-29) |

## Traçabilité des exigences R1

| Exigence | Section de référence |
|---|---|
| EF-01 état initial Horizons | [validation.md § Plage T0](validation.md#plage-de-t0), [validation.md § Extraction Horizons](validation.md#extraction-horizons), [constantes.md](constantes.md) |
| EF-02 14 corps massifs | [constantes.md § Corps R1](constantes.md#paramètres-des-corps-r1) |
| EF-03 masses-tests | [modele-dynamique.md § Masses-tests](modele-dynamique.md#masses-tests), [masses-tests-pas-decouples.md](masses-tests-pas-decouples.md) |
| EF-05 pause | [modele-dynamique.md § Déterminisme](modele-dynamique.md#déterminisme) (aucune coupe de pas liée à l'horloge) |
| EF-06 vitesse du temps | [modele-dynamique.md § Déterminisme](modele-dynamique.md#déterminisme), [validation.md § Débit](validation.md#mesures-de-coût-pour-enf-05) |
| EF-07 saut à une date | Ce fichier § Échelles de temps ; [validation.md § Plage T0](validation.md#plage-de-t0) |
| EF-08 retour arrière | [modele-dynamique.md § Snapshots](modele-dynamique.md#snapshots-et-reprise) |
| EF-10 panneau (vitesse, distance) | Ce fichier § Conventions |
| EF-12 bascule d'échelle | Hors physique (rendu seul) ; [modele-dynamique.md § Déterminisme](modele-dynamique.md#déterminisme) |
| EF-14 événement à t_e exact | [modele-dynamique.md § Événements](modele-dynamique.md#application-des-événements) |
| EF-15 annulation | [modele-dynamique.md § Snapshots](modele-dynamique.md#snapshots-et-reprise) |
| EF-16 paramètres modifiables | [modele-dynamique.md § Événements](modele-dynamique.md#application-des-événements), [modele-dynamique.md § Bornes](modele-dynamique.md#bornes-physiques-des-saisies), [evenements-corps-massifs.md](evenements-corps-massifs.md) |
| EF-17 rayon après changement de masse | [modele-dynamique.md § Rayon](modele-dynamique.md#rayon-après-changement-de-masse) |
| EF-18, EF-19 étoiles | [etoiles.md](etoiles.md) |
| EF-20 suppression (CA-42) | [evenements-corps-massifs.md](evenements-corps-massifs.md) |
| EF-21 apparition, seuil masse-test | [modele-dynamique.md § Seuil](modele-dynamique.md#seuil-masse-test--corps-massif-ef-21) |
| EF-22 trajectoire libre | Ce fichier § Repère |
| EF-23 trajectoire visée | [modele-dynamique.md § Tir visé](modele-dynamique.md#tir-visé-ef-23) |
| EF-24 collision continue | [modele-dynamique.md § Collisions](modele-dynamique.md#détection-de-collision-continue-ef-24) |
| EF-25 fusion | [impacts.md § Fusion](impacts.md#fusion-parfaite-ef-25) |
| EF-26 énergie | [impacts.md § Énergie](impacts.md#bilan-dénergie-ef-26) |
| EF-27 cratère | [impacts.md § Cratère](impacts.md#cratère-ef-27) |
| EF-28 régime | [impacts.md § Régime](impacts.md#régime-de-collision-ef-28) |
| EF-29 débris | [impacts.md § Débris](impacts.md#débris-indicatifs-ef-29) |
| EF-29b limite de Roche | [impacts.md § Roche](impacts.md#limite-de-roche-ef-29b) |
| EF-30 démo météore → Lune | [impacts.md § Cas de référence](impacts.md#cas-de-référence-chiffrés), [validation.md § Collisions](validation.md#collisions-et-impacts) |
| EF-31 export/import bit-identique | [modele-dynamique.md § Déterminisme](modele-dynamique.md#déterminisme) |
| ENF-05 débit physique | [validation.md § Coût](validation.md#mesures-de-coût-pour-enf-05) |
| ENF-06 précision vs Horizons | [validation.md § Banc Horizons](validation.md#banc-de-précision-contre-horizons-enf-06), [tolerances.md](tolerances.md) |
| ENF-07 conservation | [validation.md § Conservation](validation.md#conservation-enf-07), [tolerances.md](tolerances.md) |
| ENF-08 déterminisme | [validation.md § Déterminisme](validation.md#déterminisme-enf-08) |
| ENF-10 interface `Integrator`, IAS15 | [modele-dynamique.md § IAS15](modele-dynamique.md#intégrateur-ias15) |
| ENF-11 unités, repères, UTC → TDB | Ce fichier ; [validation.md § Temps](validation.md#conversion-utc--tdb-enf-11) |
| ENF-12 sources des constantes | [constantes.md](constantes.md) (chaque valeur porte sa source) |
| ENF-15 oracle REBOUND | [validation.md § REBOUND](validation.md#oracle-rebound-enf-15) |
| ENF-19 import sûr (valeurs extrêmes) | [modele-dynamique.md § Bornes](modele-dynamique.md#bornes-physiques-des-saisies) |
| EF-03 masses-tests réelles (E1.1, P-3, K5) | [masses-tests-donnees.md](masses-tests-donnees.md), [arbitrage-ca26-fermeture.md](arbitrage-ca26-fermeture.md) |
| EF-43 fond de ciel (CA-63, K6) | [catalogue-etoiles.md](catalogue-etoiles.md) |
| ENF-21 position galactique (CA-50) | [constantes.md § Soleil dans la Galaxie](constantes.md#soleil-dans-la-galaxie-enf-21-ca-50) |
| EF-02, EF-04, EF-45, ENF-06 (E1.2) | [lunes-et-aplatissement.md](lunes-et-aplatissement.md), [constantes.md § Corps d'E1.2](constantes.md#corps-de12--planètes-au-corps-lunes-aplatissement), [validation.md § E1.2](validation.md#e12--lunes-et-sous-systèmes) |
| EF-04b (E1.2) | [ombres-eclipses.md](ombres-eclipses.md) |
| CA-128, D136 (orientation, E1.2) | [orientation-corps.md](orientation-corps.md), [tolerances.md](tolerances.md#orientation-des-corps-d136) (`TOL-80`) |
| EF-47 à EF-51, EF-53, EF-55 (E2.1) | [creation-astres.md](creation-astres.md), [tolerances.md](tolerances.md#création-dastres-e21) (`TOL-81` à `TOL-88`) |
| EF-56 (E2.2a) | [evenements-astres.md § 1](evenements-astres.md#1-supernova-forcée), `TOL-89` à `TOL-91` |
| EF-65, EF-29b (E2.2a) | [evenements-astres.md § 2](evenements-astres.md#2-rupture-par-marée), `TOL-92`, `TOL-93`, `TOL-21` |
| EF-38, EF-39 | [evenements-astres.md § 3](evenements-astres.md#3-visiteurs), `TOL-94`, `TOL-95`, `TOL-106` |
| EF-66 (E2.2a) | [evenements-astres.md § 4](evenements-astres.md#4-rapport-de-système-ef-66), `TOL-96` |
| EF-63, EF-64 (E2.2a) | [evenements-astres.md § 5](evenements-astres.md#5-avance-longue), `TOL-97`, `TOL-98` |
| CA-62 photométrie du Soleil | [constantes.md § Magnitudes du Soleil](constantes.md#magnitudes-du-soleil-ca-62), [catalogue-etoiles.md § 4 bis](catalogue-etoiles.md#4-bis-bande-photométrique-commune) |

## Éléments NON VÉRIFIÉS

| Élément | Où | Conséquence |
|---|---|---|
| Incertitudes publiées des GM planétaires DE440 (table de Park et al. 2021 non relue) | [constantes.md](constantes.md) | Colonne incertitude GM partiellement vide ; sans effet sur la dynamique |
| Primaires sRGB et matrice XYZ → sRGB (IEC 61966-2-1, norme payante non relue) | [etoiles.md](etoiles.md#couleur) | Couleur d'affichage seulement |
| Seuil de taille sous lequel un corps résiste aux marées par sa cohésion (Holsapple & Michel 2006) | [impacts.md](impacts.md#limite-de-roche-ef-29b) | Option de filtrage de l'avertissement Roche, non retenue par défaut |
| Murray & Dermott 1999 (formules de Roche) lu via Hesselbrock & Minton 2019 seulement | [impacts.md](impacts.md#limite-de-roche-ef-29b) | Coefficients 1,442 et 2,456 vérifiés dans la source secondaire |
| Numéro de section « § 10.1 p. 151 » de l'IERS TN 36 pour TT = TAI + 32,184 s (PDF non lisible par l'outil ; la valeur est vérifiée dans Kaplan 2005 § 2 et `naif0012.tls`, `DELTET/DELTA_T_A`) | Ce fichier, `time.rs` | Citation seulement, valeur vérifiée |
| Seuil masse-hydrogène des étoiles (~0,08 M☉) | [etoiles.md](etoiles.md) | Message hors domaine seulement |
| Valeur de T☉ utilisée par Eker et al. 2018 pour Stefan–Boltzmann | [etoiles.md](etoiles.md) | ≤ 0,1 % sur T |
| Conditions d'utilisation du fichier CIE 1931 | [etoiles.md](etoiles.md#couleur) | À vérifier avant d'embarquer le fichier (ENF-14) |
| Taille sous laquelle un impacteur pierreux se fragmente dans l'atmosphère terrestre (~100 m) | [impacts.md](impacts.md#cratère-ef-27) | Texte d'avertissement seulement |
| Housen & Holsapple 2011 (masse éjectée en cratérisation), cité via L&S 2012 | [impacts.md](impacts.md#débris-indicatifs-ef-29) | Non utilisé en R1 |
| Classement de `Math.sqrt` dans ECMA-262 | [modele-dynamique.md](modele-dynamique.md#déterminisme) | Aucune sur un même moteur |
| Unité de `GMSDOT` dans l'en-tête DE440 | [constantes.md](constantes.md) | Grandeur ignorée en R1 |
| Mesure de `TOL-37` sur rencontres (2,2 mm ; 1,3 mm sur 11 cas) : protocole et script absents du dépôt | [tolerances.md](tolerances.md) | Valeur d'information, seuil inchangé |
| Réglage explicite d'ε dans REBOUND 5.2.2 (valeur par défaut supposée) | [evenements-corps-massifs.md](evenements-corps-massifs.md#9-expériences-2026-11-04) | À lever avant de figer la fixture T9 |
| Écart des bandes passantes Gaia DR2 / DR3 pour M_G☉ = 4,67 | [constantes.md](constantes.md#magnitudes-du-soleil-ca-62) | Contrôle seulement (la bande de référence est V) |
| Volume et page de [GRAV22] (A&A 657:L12) | [constantes.md](constantes.md) | Aucune (valeur retenue : [GRAV21]) |
| Licence de la nouvelle réduction Hipparcos et des distances de Bailer-Jones et al. 2021 | [catalogue-etoiles.md](catalogue-etoiles.md) | Non utilisées |
| Correspondance HIP – nom propre des 20 étoiles | [catalogue-etoiles.md](catalogue-etoiles.md#4-complément-pour-les-étoiles-trop-brillantes-pour-gaia-k6) | Lecture humaine ; les tests portent sur les numéros HIP |
| Bandes passantes Gaia DR3 (couleur → T) | [catalogue-etoiles.md](catalogue-etoiles.md#6-couleur) | Couleur d'affichage |
| Sens exact de `CAP` (Horizons, comètes), limites de l'API Horizons | [masses-tests-donnees.md](masses-tests-donnees.md#6-points-ouverts) | À tester en P2 |
| Relation diamètre–H–albédo et valeurs par défaut | [masses-tests-donnees.md](masses-tests-donnees.md#22-masse-dune-masse-test-impacts-seulement-ef-25) | Masse d'impact estimée seulement |
| Limite de stabilité ≈ 0,5 R_H (prograde), Hamilton & Burns 1991 (non relu) | [lunes-et-aplatissement.md § 6](lunes-et-aplatissement.md#6-hiérarchie--critères-de-rupture-et-lune-non-liée-ef-45) | Seuil `f_H` de bascule seulement |
| Sens du J2 = 4,036 × 10⁻³ du bloc URA184 (petites lunes) | [lunes-et-aplatissement.md § 4.3](lunes-et-aplatissement.md#43-uranus--j2-tranché-r28) | Aucune : URA182.21 retenu |
| Modèle de force d'Horizons pour les petits corps : J2 terrestre inclus ? | [lunes-et-aplatissement.md § 5.2](lunes-et-aplatissement.md#52-j2-des-masses-tests-rayon-dapplication) | Rejeu de `TOL-38` à `TOL-48` avec J2 |
| Coefficients de Neckel & Labs 1994 (lois par longueur d'onde ; la loi grise vient de Pierce & Slaughter 1977, vérifiée le 2026-11-25) | [ombres-eclipses.md § 1.2](ombres-eclipses.md#12-assombrissement-centre-bord) | Pénombre colorée seulement (non retenue) |
| Contenu de García-Muñoz & Pallé 2011 (Lune cuivrée) ; indice de réfraction de l'air (`T_aer` : calé le 2026-12-22, à un facteur ~1,5 près) | [ombres-eclipses.md § 3](ombres-eclipses.md#3-lune-cuivrée-lumière-réfractée-dans-lombre-de-la-terre) | Couleur de la Lune éclipsée, `TOL-76` |
| Ombre de Charon sur Pluton le 1988-01-07 (calcul Horizons seul) ; heure CET des tables de Grenade | [ombres-eclipses.md § 4](ombres-eclipses.md#4-références-des-cinq-captures-d106-ef-04b-4-ca-123) | Date de la capture (e) ; recoupement de (c) |
| Méthode d'Eberly (distance point–ellipsoïde) ; densité de la glace de surface | [lunes-et-aplatissement.md § 10](lunes-et-aplatissement.md#10-roche-impacts-forme-aplatie) | Contact d'un corps massif ; cratère sur glace |
| Dates des éclipses de Lune de 1986 (second T0 de D103) | [ombres-eclipses.md § 5](ombres-eclipses.md#5-événements-de-contrôle-d103-ef-04-2-ca-104) | T0 facultatif |
| Modèle de rotation d'Horizons pour Cérès et Vesta ; méridien et date des cartes Solar System Scope (géantes, Soleil, Vénus) | [orientation-corps.md § 8](orientation-corps.md#8-validation-contre-horizons) | Longitude de Cérès et de Vesta : jusqu'à 1,4° et 4,4° d'écart en 2076 ; longitude des détails des géantes non prédictive |
| Domingos et al. 2006 et Gladman 1993 (formules lues dans des articles qui les citent) ; borne basse de Müller et al. 2024 (absente de l'article) ; loi de rayon à trois composants | [creation-astres.md § 11](creation-astres.md#11-non-vérifié) | Avertissements S-3 et S-5 ; rayon d'une planète créée à ± 15 % |
| Vondrák et al. 2011 (coefficients lus dans ERFA) ; branche massive du portage de Hurley 2000 ; effet du nouveau pôle terrestre sur la Lune ; solution 3I n° 55, temporaire | [evenements-astres.md § 7](evenements-astres.md#7-à-vérifier) | Axe de la Terre après 2076 ; nature du reste près des limites ; paliers de la Lune |
| Statut des données JPL hors États-Unis | [masses-tests-donnees.md](masses-tests-donnees.md#1-sources) | Comme pour les éphémérides |

## Écarts et précisions vis-à-vis du cadrage

Signalés à l'orchestrateur ; aucun document de cadrage n'a été modifié.

| Exigence | Constat | Proposition |
|---|---|---|
| EF-01 « DE440 » | Horizons déclare aujourd'hui DE441 pour Soleil, planètes, Lune ; constantes identiques, planètes à < 1 m | Le JSON porte la source déclarée par Horizons ([validation.md](validation.md#extraction-horizons)) |
| EF-03 | Bit-identique seulement avec la propagation séparée (ADR-0008 B/C) et sans impact ; faux avec un pas IAS15 global (option A) | Formulation proposée dans [modele-dynamique.md](modele-dynamique.md#masses-tests) |
| EF-17 / EF-18 | Les deux règles de rayon s'appliquent à une étoile sans ordre de priorité | Relation stellaire par défaut pour les étoiles ([etoiles.md](etoiles.md#ancrage-sur-le-soleil)) |
| EF-25 | « Erreur relative » sur une quantité de mouvement totale voisine de zéro | Normaliser par `Σ|m_i v_i|` (`TOL-21`) |
| EF-28 + fusion décidée | Régime « hit-and-run / érosion » affiché alors que la dynamique fusionne | Libellé « régime estimé, non simulé » ([impacts.md](impacts.md)) |
| EF-29b | L'avertissement Roche précède presque tout impact | P6 |
| ENF-07 | Avec 1PN actif, l'énergie newtonienne n'est pas un invariant | Test strict 1PN désactivé + test d'oscillation bornée ([validation.md](validation.md#conservation-enf-07)) |
| EF-02 « Pluton » | Le barycentre du système Pluton est à ~2 100 km de Pluton | P1 |
| EF-17 / D158 (E2.1) | « Densité constante par défaut » pour une planète contredit « valeurs liées recalculées » pour une planète créée | Planète de `create-body` : loi de rayon par composition ; densité constante pour les corps réels et `spawn-body` ([creation-astres.md § 2.1](creation-astres.md#21-rayon)) |
| EF-51 (1) (E2.1) | L'éclairement affiché est en bande V, pas proportionnel à la luminosité totale | Test sur `ρ_V(T) (R/R☉)²/d²` et l'angle d'incidence (`TOL-88`) |
| EF-39 (E2.2a) | Vitesse, direction, distance minimale et date ne définissent pas une trajectoire unique | Un angle de plus, « côté du passage », 0 par défaut ([evenements-astres.md § 3.2](evenements-astres.md#32-visiteurs-inventés)) |
| EF-63 (2) (E2.2a) | « Écart à DE441 » : la position absolue contient une dérive commune invisible | Position relative au Soleil, dérive commune contrôlée à part (`TOL-97`) |
| ADR-0002 / ENF-08 | Le déterminisme exige que l'horloge de rendu ne coupe jamais un pas, et que les snapshots contiennent l'état interne de l'intégrateur | Contrainte pour solution-architect ([modele-dynamique.md](modele-dynamique.md#déterminisme)) |

## Points ouverts : tranchés par l'orchestrateur (2026-10-11)

| # | Sujet | Décision |
|---|---|---|
| P1 | Pluton | (a) barycentre du système Pluton + GM système en R1 ; limite connue : Pluton affiché au barycentre (~2 100 km de sa vraie position), visible en zoom rapproché. Charon en R1.1 avec les lunes. |
| P2 | Entrée atmosphérique | (a) ignorée en R1, mention « atmosphère non modélisée » dans le rapport d'impact. |
| P3 | Relations stellaires pour le Soleil | (a) ancrées sur les valeurs nominales IAU (pas de saut à la première modification). |
| P4 | Masses-tests et pas IAS15 | Tranché par le prototype de performance (voir ADR-0008 proposé). Complété le 2026-10-12 (D21) : pas découplés, [masses-tests-pas-decouples.md](masses-tests-pas-decouples.md). |
| P5 | Volume de la grille T0 | Découpage par année, chargé à la demande ; détail dans `docs/architecture/`. |
| P6 | Avertissement Roche | Fusionné dans le rapport d'impact (pas d'alerte séparée avant chaque impact). |

Outillage : les scripts d'expérience vont dans `tools/rebound-oracle/` (arborescence c4).
