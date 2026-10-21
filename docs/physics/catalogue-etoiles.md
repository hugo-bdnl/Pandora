# Catalogue d'étoiles du fond de ciel (EF-43, CA-63, K6)

_Version : 2026-10-20 (lot A1 de la spec 003). Propriétaire : `astrophysicist`. Utilisateurs : R3 (render-dev, ciel),
qa-engineer (CA-62, CA-63). Les comptes viennent de requêtes ADQL faites le 2026-10-20 sur les archives citées ; le
fichier `stars.csv` réel sera produit par l'outil de build (R3), qui consigne ses propres comptes._

## 1. Exigences couvertes

| Exigence | Ce qu'elle impose ici |
|---|---|
| EF-43, D31 | Étoiles réelles de Gaia DR3, sous-échantillonnées, créditées ; licence CC BY-NC 3.0 IGO acceptée par l'owner (projet personnel, code privé) |
| CA-63 | Magnitude limite G ≤ 10 proposée (ajustable par A1), nombre d'étoiles consigné ; complément pour les étoiles trop brillantes pour Gaia (K6) ; les 20 plus brillantes présentes ; direction à ≤ 1 px (1080p, champ 60°) |
| CA-62 | Une seule chaîne photométrique Soleil / planètes / étoiles : bande commune (§ 4 bis), magnitude du Soleil de [constantes.md](constantes.md#magnitudes-du-soleil-ca-62) |
| ENF-21 | Étoiles placées en 3D dans le repère multi-échelles (§ 5), pas sur une sphère |

## 2. Sources et licences

| Réf. | Source | Licence | Crédit exigé | Vérifié |
|---|---|---|---|---|
| [GDR3] | Gaia Collaboration, Vallenari, A., et al. 2023, « Gaia Data Release 3. Summary of the content and survey properties », A&A, doi:10.1051/0004-6361/202243940 ; mission : Gaia Collaboration 2016, « The Gaia mission », A&A, doi:10.1051/0004-6361/201629272. Table `gaiadr3.gaia_source`, archive ESA https://gea.esac.esa.int/archive/ (TAP `https://gea.esac.esa.int/tap-server/tap`) | **CC BY-NC 3.0 IGO** (« Gaia data are distributed under the CC BY-NC 3.0 IGO license », https://www.cosmos.esa.int/web/gaia-users/license) | Phrase de remerciement de la documentation DR3 (§ 2.5 ci-dessous) | 2026-10-20 |
| [HIP] | ESA 1997, *The Hipparcos and Tycho Catalogues*, ESA SP-1200. Table principale `I/239/hip_main` (CDS VizieR, https://tapvizier.cds.unistra.fr/TAPVizieR/tap) | **CC BY-NC 3.0 IGO** (page ESA https://www.cosmos.esa.int/web/hipparcos/catalogues) | « Credit: ESA » | 2026-10-20 |
| [XM] | Table de correspondance Gaia DR3 – Hipparcos-2 `gaiadr3.hipparcos2_best_neighbour` (archive Gaia) | Comme [GDR3] | Comme [GDR3] | 2026-10-20 |
| [PHOT] | Documentation Gaia DR3, § 5.5.1 « Photometric relationships with other photometric systems », Tables 5.8 à 5.10 (J. M. Carrasco, M. Bellazzini), https://gea.esac.esa.int/archive/documentation/GDR3/Data_processing/chap_cu5pho/cu5pho_sec_photSystem/cu5pho_ssec_photRelations.html | Documentation ESA | — | 2026-10-20 |

Pourquoi le Hipparcos de 1997 ([HIP]) et non la nouvelle réduction (van Leeuwen 2007) pour le complément : même
licence et même crédit que Gaia (pages ESA vérifiées), magnitude V de Johnson fournie (la nouvelle réduction ne donne
que Hp), et précision largement suffisante (positions ~1 mas à J1991.25, mouvements propres ~1 mas/an, soit ≤ 0,1″ en
2076 contre 1 px ≈ 112″). Licence de la nouvelle réduction : **NON VÉRIFIÉE**, non utilisée. Conditions VizieR : données
libres en contexte scientifique, citation des auteurs exigée, usage commercial selon l'origine
(https://cds.unistra.fr/vizier-org/licences_vizier.html) ; l'origine ESA impose CC BY-NC 3.0 IGO. Comme D31, cette
licence est à réexaminer si une diffusion commerciale apparaît.

### 2.5 Texte de crédit à afficher (EF-44, écran « sources »)

- Gaia : « This work has made use of data from the European Space Agency (ESA) mission Gaia
  (https://www.cosmos.esa.int/gaia), processed by the Gaia Data Processing and Analysis Consortium (DPAC,
  https://www.cosmos.esa.int/web/gaia/dpac/consortium). Funding for the DPAC has been provided by national
  institutions, in particular the institutions participating in the Gaia Multilateral Agreement. » (texte de
  https://gea.esac.esa.int/archive/documentation/GDR3/Miscellaneous/sec_credit_and_citation_instructions/, consulté le 2026-10-20), plus les deux références de [GDR3].
- Hipparcos : « Credit: ESA », plus la référence ESA SP-1200.
- Licence : « CC BY-NC 3.0 IGO » avec lien, pour les deux.

## 3. Sélection Gaia DR3 et magnitude limite

Comptes `gaiadr3.gaia_source` (requêtes du 2026-10-20) :

| Limite | Étoiles | Avec parallaxe | Avec BP − RP |
|---|---|---|---|
| G ≤ 6 | 6 764 | 6 518 | 6 764 |
| G ≤ 8 | 62 723 | 61 817 | 62 703 |
| G ≤ 9 | 177 426 | 175 485 | 177 343 |
| **G ≤ 10 (retenu)** | **482 106** | 477 502 (dont 475 641 à ϖ/σ ≥ 5) | 481 812 |
| G ≤ 11 | 1 247 240 | 1 236 322 | 1 246 297 |

- Source la plus brillante de Gaia DR3 : G = 1,73. Les étoiles plus brillantes manquent : c'est K6 (§ 4).
- **Recommandation : garder G ≤ 10.** Avec l'exposition physique (OD-2, option A retenue par D38), les étoiles
  faibles ne sont visibles qu'en surexposition manuelle (± EV) ; G ≤ 10 laisse de la marge pour ce réglage (seuil de
  visibilité en exposition automatique à mesurer par R2/R3, pas de valeur sourcée ici). G ≤ 11 multiplie le volume par 2,6 pour des étoiles invisibles en exposition automatique.
- Volume estimé à G ≤ 10, complément inclus (~4,99 × 10⁵ étoiles) : sur disque, ~64 o par étoile (identifiant,
  α, δ, ϖ, μα*, μδ en float64 ; V, couleur, drapeaux) ≈ **32 Mo** ; en VRAM, ~20 o par étoile (position float32 relative
  à la cellule, flux, couleur) ≈ **10 Mo**, soit 0,25 % du budget ENF-04 (4 Go). Coût de rendu (ENF-01) : à mesurer
  par R3 ; si la passe dépasse son budget, baisser la limite à G ≤ 9 (177 k étoiles) est le premier levier.
- Ne pas filtrer sur `in_qso_candidates` / `in_galaxy_candidates` (1 222 sources à G ≤ 10 marquées) : ces tables de
  candidats privilégient la complétude, et à G ≤ 10 il s'agit presque toujours d'étoiles (pureté **NON VÉRIFIÉE** ;
  conséquence au pire : quelques galaxies réelles brillantes rendues comme des points, ce qui n'est pas une « galaxie
  factice » au sens de CA-64).

## 4. Complément pour les étoiles trop brillantes pour Gaia (K6)

Constat (requêtes du 2026-10-20) :

- **Aucune des 20 étoiles les plus brillantes du ciel n'a de contrepartie fiable dans Gaia DR3** : aucune n'a de
  correspondance dans [XM], sauf α Cen B (HIP 71681), associée à une source de G = 20,9 (fausse association).
- Hipparcos [HIP] contient 118 218 entrées (V ≤ 10 : 108 003). Parmi les 117 955 étoiles de la nouvelle réduction
  (identifiants HIP identiques) : 99 525 ont une correspondance [XM] ; **16 722 étoiles de Hp ≤ 10 n'en ont pas**
  (998 de Hp ≤ 6) ; 70 correspondances de Hp ≤ 10 ont G − Hp > 3 (fausses associations probables) ; sur 165 étoiles de
  Hp ≤ 3, seules 57 sont associées.
- Inversement, 59 sources Gaia de G < 3 n'ont pas de correspondance [XM] (p. ex. ε UMa, solution à 2 paramètres) : un
  simple « Hipparcos si absent de [XM] » produirait des **doublons**. La fusion doit donc être positionnelle.

Les 20 étoiles les plus brillantes (tri par V de [HIP], requête du 2026-10-20 ; la 20ᵉ place est partagée à V = 1,25,
la suivante, α Cen B, est à 1,35) :

| # | HIP | Étoile | V | # | HIP | Étoile | V |
|---|---|---|---|---|---|---|---|
| 1 | 32349 | Sirius | −1,44 | 11 | 68702 | Hadar (β Cen) | 0,61 |
| 2 | 30438 | Canopus | −0,62 | 12 | 97649 | Altaïr | 0,76 |
| 3 | 69673 | Arcturus | −0,05 | 13 | 60718 | Acrux (α Cru) | 0,77 |
| 4 | 71683 | α Cen A | −0,01 | 14 | 21421 | Aldébaran | 0,87 |
| 5 | 91262 | Véga | 0,03 | 15 | 65474 | Spica | 0,98 |
| 6 | 24608 | Capella | 0,08 | 16 | 80763 | Antarès | 1,06 |
| 7 | 24436 | Rigel | 0,18 | 17 | 37826 | Pollux | 1,16 |
| 8 | 37279 | Procyon | 0,40 | 18 | 113368 | Fomalhaut | 1,17 |
| 9 | 7588 | Achernar | 0,45 | 19 | 62434 | Mimosa (β Cru) | 1,25 |
| 10 | 27989 | Bételgeuse (variable) | 0,45 | 20 | 102098 | Deneb | 1,25 |

Les noms sont donnés pour lecture humaine (correspondance HIP – nom **NON VÉRIFIÉE** une à une dans une source
d'identification ; le test de CA-63 doit porter sur les numéros HIP).

**Règle de fusion recommandée** (outil de build R3) :

1. Base : Gaia DR3, G ≤ 10.
2. Candidats Hipparcos : toutes les entrées [HIP] de V ≤ 10 (ou Hp ≤ 10 si V manque).
3. Pour chaque candidat, chercher une contrepartie Gaia : source à ≤ 3″ de la position Hipparcos **propagée de J1991,25
   à J2016,0** par son mouvement propre, avec `|G − G_prédit| ≤ 1`, où `G_prédit = Hp + f(B − V)` et
   `G − Hp = −0,023 92 − 0,406 9 (B−V) + 0,045 69 (B−V)² − 0,045 2 (B−V)³` ([PHOT] Table 5.8, σ = 0,024, domaine
   −0,25 < B−V < 1,9, géantes M seulement au-delà de 1,4). Contrôle fait : pour le Soleil (B−V = 0,65) la relation
   donne −0,28, contre M_G − M_Hp = 4,67 − 4,93 = −0,26 ([constantes.md](constantes.md#magnitudes-du-soleil-ca-62)).
4. **Garder Hipparcos et retirer la contrepartie Gaia** si : pas de contrepartie, ou Hp ≤ 3, ou contrepartie sans
   parallaxe (solution à 2 paramètres). Sinon garder Gaia et ignorer le candidat Hipparcos.
4 bis. Pour toute étoile Hipparcos **retenue** de Hp ≤ 6, retirer **toute** source Gaia à ≤ 3″ (à J2016,0), quelle que
   soit sa magnitude : autour des étoiles brillantes, Gaia contient des sources parasites ou des fragments de la même
   étoile (exemple : α Cen B associée à une source de G = 20,9, § 4).
5. Estimation : ~1,7 × 10⁴ étoiles prises dans Hipparcos (borne haute tirée de [XM] : 16 722 + 70 + étoiles de
   Hp ≤ 3), total ~5,0 × 10⁵. Le nombre exact est consigné par le build (CA-63).
6. Contrôle de non-doublon (à ajouter à CA-63) : dans le catalogue fusionné, aucune paire Gaia – Hipparcos à moins de
   3″ (à J2016,0), **sans condition de magnitude**. Une vraie binaire serrée dont une composante est dans Hipparcos et
   l'autre seulement dans Gaia est ainsi réduite à l'étoile Hipparcos : perte acceptée (≤ 3″ ≪ 1 px).
7. Contrôle de présence : les 20 numéros HIP du tableau ci-dessus sont dans `stars.csv`, avec la provenance
   « Hipparcos 1997 ».

## 4 bis. Bande photométrique commune

**Recommandation : Johnson V (système Vega) comme bande unique de la chaîne photométrique** (Soleil, planètes,
étoiles), pour trois raisons : (1) le complément Hipparcos fournit V directement, et Sirius n'a pas de G mesurée ;
(2) V est proche de la luminance photopique que l'exposition automatique (D38) imite ; (3) la magnitude absolue du Soleil
en V est la mieux établie (M_V☉ = 4,81, [constantes.md](constantes.md#magnitudes-du-soleil-ca-62)).

| Provenance | Calcul de V | Erreur attendue |
|---|---|---|
| Hipparcos | `V` de [HIP] (champ `Vmag`) | ~0,01 mag (arrondi du catalogue) |
| Gaia, BP − RP connu | `V = G − f(x)`, `x = BP − RP`, `f(x) = −0,027 04 + 0,014 24 x − 0,215 6 x² + 0,014 26 x³` ([PHOT] Table 5.9, σ = 0,030 17, domaine −0,5 < x < 5,0, Table 5.10) | σ = 0,03 mag (dispersion de la relation) |
| Gaia, BP − RP absent (294 étoiles à G ≤ 10) | `V = G`, drapeau « couleur absente » | Jusqu'à quelques dixièmes de magnitude pour une étoile rouge |

Contrôle de la relation (2026-10-20) : avec BP − RP = 0,82 pour le Soleil ([CV18] de constantes.md), `f` donne −0,153,
contre M_G − M_V = −0,14 : accord à 0,013 mag. L'affectation des colonnes de la table extraite a été confirmée par ce
calcul (les coefficients sont dans l'ordre constante, x, x², x³).

Hors domaine de couleur : garder la valeur au bord du domaine et poser le drapeau. Variables (Bételgeuse,
Mira…) : magnitude moyenne du catalogue, pas de variabilité en E1.1.

Pour mémoire : CA-62 (b) dépend de cette bande (rapport de flux Soleil / Sirius en V) ; la correction de distance de
Sirius vue depuis la caméra est obligatoire à 10⁵ au ([constantes.md](constantes.md#magnitudes-du-soleil-ca-62)).

## 5. Positions, mouvements propres, distances

| Élément | Règle | Justification chiffrée |
|---|---|---|
| Repère | ICRS (les deux catalogues), axes identiques à ceux de la simulation (ICRF, [README](README.md#repère)) | Aucune rotation |
| Époques de référence | Gaia DR3 : J2016,0 ; Hipparcos : J1991,25, ramené à J2016,0 au build (époque commune du contrat, § 8) | Catalogues |
| **Propagation à T0** | Linéaire : `α(T0), δ(T0)` par le mouvement propre, sur `T0 − époque` | **Obligatoire** : l'étoile G ≤ 10 de plus grand mouvement propre (source Gaia 4472832130942575872, G = 8,19, μ = 10,39″/an, ϖ = 547 mas : l'étoile de Barnard, identification NON VÉRIFIÉE) se déplace de 623″ entre 2016 et 2076, soit 5,5 px (1 px = 60°/1920 = 112,5″) |
| Termes négligés | Accélération de perspective (vitesse radiale) ; aberration annuelle (≤ 20,5″) | Barnard : `μ̇ = 2 μ v_r / d` ≈ 1,3 × 10⁻³ ″/an² (v_r = −110 km/s de Gaia DR3), soit 2,3″ en 60 ans = 0,02 px ; aberration ≤ 0,18 px. Les directions rendues sont géométriques, comme les états Horizons (`VEC_CORR = NONE`) |
| Distance | `d = 1/ϖ` si ϖ/σ_ϖ ≥ 5 (475 641 étoiles Gaia de G ≤ 10) ; Hipparcos : idem avec sa parallaxe | Erreur relative ≤ 20 % |
| Distance absente ou incertaine (6 465 étoiles Gaia de G ≤ 10, dont 4 604 sans parallaxe) | Distance médiane des étoiles de la même tranche de 1 mag en G ayant ϖ/σ ≥ 5, calculée au build ; drapeau « distance estimée » | Effet visible seulement loin du Soleil : depuis 10⁵ au, l'erreur de direction est ≤ 10⁵ au / d, soit < 1 px pour d > 1 kpc. Option : distances de Bailer-Jones et al. 2021 (`external.gaiaedr3_distance`), qui ne couvrent que 1 861 de ces 6 465 étoiles ; licence **NON VÉRIFIÉE** ; non retenue |
| Position 3D (ENF-21) | `r = d û(T0)` depuis le barycentre du système solaire, puis le repère d'univers ([constantes.md](constantes.md#soleil-dans-la-galaxie-enf-21-ca-50)) | Depuis 10⁵ au, la parallaxe de Proxima atteint ~20° : la 3D est nécessaire, pas une sphère céleste |

Conséquence pour le test d'EF-43 / CA-63 : la « direction catalogue » de référence est la direction **propagée à T0**
(même formule), vue depuis la Terre ; comparer à la direction brute J2016,0 ferait échouer l'étoile de Barnard.

## 6. Couleur

Affichage seulement (règle d'[etoiles.md § Couleur](etoiles.md#couleur) : corps noir à T). Il faut une température :

| Provenance | Proposition | Statut |
|---|---|---|
| Hipparcos (B − V) | `T = 4600 K [1/(0,92 (B−V) + 1,7) + 1/(0,92 (B−V) + 0,62)]` (Ballesteros 2012, EPL 97:34008, doi:10.1209/0295-5075/97/34008, éq. 14, relue le 2026-10-20) | Formule vérifiée ; précision non chiffrée dans la source (comparaison qualitative à la littérature) |
| Gaia (BP − RP) | `teff_gspphot` de Gaia DR3 quand il existe (273 239 étoiles sur 482 106 à G ≤ 10) ; sinon couleur BP − RP convertie en T par corps noir synthétique dans les bandes passantes Gaia DR3 (calcul au build) | Bandes passantes et leur licence **NON VÉRIFIÉES** : point ouvert pour R3 |

## 7. Ce que ce catalogue ignore

Étoiles plus faibles que V ≈ 10 (hors complément), variabilité, étoiles doubles non résolues par les catalogues
(composantes fusionnées), extinction interstellaire (les magnitudes sont observées, donc déjà rougies et atténuées
pour un observateur proche du Soleil ; fausses vues de loin, sans effet en E1.1), forme et taille apparente des étoiles
(toutes ponctuelles : les plus grands diamètres apparents stellaires sont de l'ordre de quelques centièmes de seconde d'arc, ordre de grandeur NON VÉRIFIÉ dans une source, très en dessous de 1 px = 112,5″).

## 8. Correspondance avec le contrat d'API E1.1

Contrat : `docs/architecture/contrat-api-e1.1.md` (`StarRecord`, `SourceId`).

- **Deux `SourceId`** pour les étoiles, un par catalogue d'origine, partagé par toutes ses étoiles : « Gaia DR3 »
  ([GDR3]) et « Hipparcos 1997 » ([HIP], complément K6). La table de correspondance [XM] et la documentation [PHOT]
  servent au build seulement : elles ne sont pas la source d'une étoile.
- `StarRecord` (contrat révisé) porte `v_mag` (V de Johnson, seule magnitude de la chaîne photométrique, calculée au
  build selon le § 4 bis), `color: Option<StarColor>` (`BpRp` pour Gaia, `BV` pour Hipparcos ; la température de
  couleur est dérivée par l'application selon le § 6) et des positions à l'époque commune `STAR_EPOCH_TDB_S` = J2016,0.
- Conséquences pour le build (R3) : les étoiles Hipparcos sont ramenées de J1991,25 à J2016,0 par leur mouvement propre
  (même propagation linéaire que le § 5, 24,75 ans ; erreur des termes négligés pour l'étoile de Barnard < 1″) ;
  l'exécution propage ensuite toutes les étoiles de J2016,0 à T0 (`direction_icrf_at`). Une étoile sans couleur
  (294 étoiles Gaia de G ≤ 10 sans BP − RP) a `color = None` et `v_mag = G` (§ 4 bis).
