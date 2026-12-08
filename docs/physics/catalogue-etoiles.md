# Catalogue d'étoiles du fond de ciel (EF-43, CA-63, K6)

_Version : 2026-10-20 (lot A1 de la spec 003), complétée le 2026-11-15 (lot R3 : amendements A-1 et A-2, extrémité
rouge de G − V, distances estimées, appariement ; mesures sur `data/stars/stars.bin`, § 9 ; taille du pixel de CA-63
et éclairement des étoiles, § 5 et § 6.4). Propriétaire :
`astrophysicist`. Utilisateurs : R3 (render-dev, ciel), qa-engineer (CA-62, CA-63). Les comptes des § 3 à § 5 viennent
de requêtes ADQL faites le 2026-10-20 ; les comptes du fichier livré (482 408 étoiles) sont ceux de
`data/stars/stars.json` et du § 9._

## 1. Exigences couvertes

| Exigence | Ce qu'elle impose ici |
|---|---|
| EF-43, D31 | Étoiles réelles de Gaia DR3, sous-échantillonnées, créditées ; licence CC BY-NC 3.0 IGO acceptée par l'owner (dépôt public, usage non commercial des données) |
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
| [PM13] | Pecaut, M. J., Mamajek, E. E. 2013, ApJS 208, 9 ; table en ligne version 2022.04.16 (§ 6.1) | Aucune licence indiquée ; valeurs numériques citées | Citer Pecaut & Mamajek 2013 (demande de l'auteur) | 2026-11-15 |
| [CIE] | CIE 018:2019, fonctions colorimétriques CIE 1931 2°, doi:10.25039/CIE.DS.xvudnb9b (validation de Kang, § 6.3, outil seulement, non versionné) | CC BY-SA 4.0 (métadonnées du jeu de données) | Si le fichier est un jour versionné | 2026-11-15 |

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

**Règle 4, contrepartie sans parallaxe : voulue, confirmée le 2026-11-15** (question R3). 1 742 étoiles Hipparcos sont
gardées pour cette raison. Mesure (script `tools/physics-lab/r3_star_checks.py` et fusion rejouée sur le cache brut) :
aucune de leurs 1 742 contreparties Gaia n'a de mouvement propre (solutions à 2 paramètres) ; Hipparcos en fournit un
pour 1 741 d'entre elles, et une parallaxe de ϖ/σ ≥ 5 pour 899. Sans cette règle, ces étoiles n'auraient ni mouvement
propre ni distance mesurée. L'erreur de position ajoutée est celle d'Hipparcos ramené à J2016,0 (~1 mas + ~1 mas/an ×
24,75 ans ≈ 0,03″, § 2), négligeable devant 1 px = 112,5″. Médiane de |G − Hp| des paires : 0,24 mag, compatible avec
une même étoile (seuil de la règle 3 : 1 mag). Il reste 2 711 étoiles Gaia sans mouvement propre et sans contrepartie
Hipparcos (drapeau « mouvement propre absent ») : elles restent fixes à leur position J2016,0 ; une étoile de 0,1″/an
s'écarterait de 6″ (0,05 px) en 2076.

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

**Extrémité rouge (décision R3, 2026-11-15) : garder V = G − f(x) jusqu'à BP − RP = 5,0, sans plafond.**

- Au bord, `f(5,0) = −3,563`, donc V − G = +3,56. Mesuré sur le fichier : V − G va de 0,027 à 3,563, V maximal 13,56,
  125 672 étoiles de V > 10 (13 702 de V > 11, 3 863 de V > 12), toutes Gaia.
- Ce n'est pas un défaut : la bande G s'étend vers le proche infrarouge, où une étoile froide émet l'essentiel de son
  flux, et V est la bande retenue parce qu'elle suit la luminance perçue (§ 4 bis, raison 2). Une étoile de
  BP − RP = 5 et G = 10 est réellement ~26 fois moins lumineuse dans le visible (10^(0,4 × 3,56)) que G ne le laisse
  croire. Plafonner V − G l'afficherait trop brillante.
- Domaine de la relation ([PHOT] § 5.5.1, relu le 2026-11-15) : −0,5 < BP − RP < 5,0 (Table 5.10), 96 413 sources
  d'ajustement (Table 5.7), étoiles standard de Stetson (2000). La documentation précise que l'extension vers le rouge
  n'est valable que pour les **géantes M**, pas pour les naines M. À G ≤ 10, les étoiles de BP − RP > 3 sont presque
  toutes des géantes : une naine M de G ≤ 10 doit être à quelques parsecs (estimation, ordre de grandeur NON VÉRIFIÉ).
  Pour une naine M proche, V peut être faux de quelques dixièmes de magnitude (NON CHIFFRÉ par la source).
- Effet sur l'éclat affiché : nul en exposition automatique (le § 3 situe le seuil de visibilité bien avant V = 10) ;
  visible seulement en surexposition manuelle, où ces étoiles apparaissent à leur vraie faiblesse visuelle.
- Complétude : `f(x) ≤ −0,027` sur tout le domaine, donc toute étoile de V ≤ 10,03 avec BP − RP mesuré a G ≤ 10 :
  la sélection en G est complète en V jusqu'à 10,03 environ. Les étoiles de V > 10 sont un surplus d'étoiles rouges.
  Les retirer réduirait la passe d'environ 26 %, mais c'est un levier de performance (ENF-01), pas une correction
  physique : décision de performance, hors de ce document.
- Les 1 088 étoiles ramenées au bord haut (BP − RP vrai > 5,0) reçoivent V − G = 3,56, une borne inférieure : elles
  sont affichées au moins aussi brillantes qu'en réalité. Toutes ont V ≥ 8,53 (médiane 12,93) : effet invisible en
  exposition automatique, accepté.

Pour mémoire : CA-62 (b) dépend de cette bande (rapport de flux Soleil / Sirius en V) ; la correction de distance de
Sirius vue depuis la caméra est obligatoire à 10⁵ au ([constantes.md](constantes.md#magnitudes-du-soleil-ca-62)).

## 5. Positions, mouvements propres, distances

| Élément | Règle | Justification chiffrée |
|---|---|---|
| Repère | ICRS (les deux catalogues), axes identiques à ceux de la simulation (ICRF, [README](README.md#repère)) | Aucune rotation |
| Époques de référence | Gaia DR3 : J2016,0 ; Hipparcos : J1991,25, ramené à J2016,0 au build (époque commune du contrat, § 8) | Catalogues |
| **Propagation à T0** (amendement A-1, 2026-11-15) | **Mouvement d'espace à vitesse radiale nulle** : `û(t) = normalise(û₀ + μ⃗ Δt)`, `μ⃗ = μα* ê_α + μδ ê_δ`, `ê_α = (−sin α, cos α, 0)`, `ê_δ = (−sin δ cos α, −sin δ sin α, cos δ)`, `Δt` en années juliennes de 365,25 j depuis J2016,0. C'est le mouvement rectiligne uniforme exact d'une étoile sans vitesse radiale ; il n'a pas de singularité aux pôles. La propagation linéaire en (α, δ) n'en est qu'une approximation au second ordre | **Obligatoire** : l'étoile G ≤ 10 de plus grand mouvement propre (source Gaia 4472832130942575872, G = 8,19, μ = 10,39″/an, ϖ = 547 mas : l'étoile de Barnard, identification NON VÉRIFIÉE) se déplace de 623″ entre 2016 et 2076, soit 5,5 px (1 px = 60°/1920 = 112,5″). Écart entre les deux formules, mesuré sur les 482 408 étoiles de 1976 à 2076 : **au plus 0,745″** (Gaia DR3 4810594479418041856, δ = −45,04°, μ = 8,644″/an, 2076 ; l'étoile de Kapteyn, identification NON VÉRIFIÉE), soit 0,0066 px ; 11 étoiles au-dessus de 0,2″ à +60 ans, 1 à −40 ans ; Barnard 0,012″ à +60 ans. L'écart vient du terme `(μα* Δt)² tan δ / 2` de la formule linéaire (0,65″ attendu pour cette étoile, du second ordre : rapport 4 entre 60 et 30 ans). Seuil de test : **1″** (0,009 px). La courbure propre de la formule vectorielle (arc `atan(μΔt)` au lieu de `μΔt`) vaut 0,002″ pour Barnard à 60 ans |
| Termes négligés | Accélération de perspective (vitesse radiale) ; aberration annuelle (≤ 20,5″) | `|μ̇| = 2 μ v_r / d = 2 μ v_r ϖ / (A × 206 264,806″)`, avec `A` = 1 au par an julien = 149 597 870,7 km / 31 557 600 s = 4,740 47 km/s. Requête Gaia DR3 du 2026-11-15 (G ≤ 10, `radial_velocity` connue, ϖ > 50 mas, tri par μ̇) : maximum **Barnard, 1,28 mas/an²** (v_r = −110,5 km/s), soit `μ̇ Δt²/2` = **2,3″ en 2076** (0,02 px) ; Kapteyn 1,10 mas/an² (v_r = +245,1 km/s), 2,0″ ; la troisième (Gaia DR3 762815470562110464) 0,33 mas/an², 0,6″. Ce terme négligé domine donc l'écart entre les deux formules de propagation ; les deux restent sous 0,03 px. Aberration ≤ 0,18 px. Les directions rendues sont géométriques, comme les états Horizons (`VEC_CORR = NONE`) |
| Distance | `d = 1/ϖ` si ϖ/σ_ϖ ≥ 5 (475 641 étoiles Gaia de G ≤ 10) ; Hipparcos : idem avec sa parallaxe | Erreur relative ≤ 20 % |
| Distance absente ou incertaine (6 465 étoiles Gaia de G ≤ 10, dont 4 604 sans parallaxe ; fichier livré : 6 018 étoiles, voir la décision R3 ci-dessous) | Distance médiane des étoiles de la même tranche de 1 mag ayant ϖ/σ ≥ 5, calculée au build ; drapeau « distance estimée ». **Corrigé le 2026-11-15** : tranches de 1 mag en **V**, médiane prise sur l'**union** des étoiles mesurées des deux catalogues (au lieu d'une table par catalogue, en G pour Gaia) | Effet visible seulement loin du Soleil : depuis 10⁵ au, l'erreur de direction est ≤ 10⁵ au / d, soit < 1 px pour d > 1 kpc. Option : distances de Bailer-Jones et al. 2021 (`external.gaiaedr3_distance`), qui ne couvrent que 1 861 de ces 6 465 étoiles ; licence **NON VÉRIFIÉE** ; non retenue |
| Position 3D (ENF-21) | `r = d û(T0)` depuis le barycentre du système solaire, puis le repère d'univers ([constantes.md](constantes.md#soleil-dans-la-galaxie-enf-21-ca-50)) | Depuis 10⁵ au, la parallaxe de Proxima atteint ~20° : la 3D est nécessaire, pas une sphère céleste |

Conséquence pour le test d'EF-43 / CA-63 : la « direction catalogue » de référence est la direction **propagée à T0**
(même formule), vue depuis la Terre ; comparer à la direction brute J2016,0 ferait échouer l'étoile de Barnard.

**Taille du pixel (précisé le 2026-11-15, relecture R3).** Le test CA-63 (`crates/render/tests/support/scene.rs`) prend
le champ de 60° en **vertical** sur 1 080 px (1920 × 1080). En projection perspective, 1 px vaut 220,5″ au centre de
l'image et diminue vers les bords : 107,4″ (radial) au bord gauche ou droit, 92,4″ (radial) dans un coin. La valeur
1 px = 112,5″ (60°/1920) utilisée dans ce document n'est donc pas le minimum de l'image ; elle reste une échelle
prudente pour les étoiles proches du centre. Aucune conclusion ne change : le plus grand terme négligé (2,3″, § 5)
vaut 0,025 px dans le pire coin, et l'écart A-1 (0,745″) 0,008 px.

### 5.1 Distances estimées : ce qu'elles sont, décision R3 (2026-11-15)

**Ce qu'elles étaient avant la correction ci-dessous** (lecture de `tools/data/stars.py` avant R3a ; le code actuel
applique la décision de ce paragraphe, tranches en V sur l'union) : pour chaque étoile sans
parallaxe de ϖ/σ ≥ 5, la distance est la **médiane des distances mesurées** (1/ϖ, ϖ/σ ≥ 5) des étoiles du **même
catalogue** dans la **même tranche de 1 mag** (G pour Gaia, V pour Hipparcos). Si cette tranche n'avait aucune étoile
mesurée, l'outil prendrait la tranche voisine la plus proche : c'est ce que compte
`distance_estimates_from_neighbour_bin`, qui vaut 0. Il n'y a donc pas de contradiction : les 6 018 étoiles (4 565
Gaia, 1 453 Hipparcos) ont toutes la médiane de leur propre tranche, et le nom `BinMedian` du chargeur est exact. Ce
n'est **pas une mesure de l'étoile** mais une valeur statistique de placement : 8 valeurs distinctes pour Gaia, 11 pour
Hipparcos. Les 2 813 étoiles sans mouvement propre en font toutes partie (solutions à 2 paramètres).

**Défaut trouvé : les médianes Hipparcos sont biaisées vers le proche.** Avec σ_ϖ ~ 1 mas, la condition ϖ/σ ≥ 5 ne
retient que les étoiles Hipparcos à moins de ~200 pc (biais de troncature), et les étoiles Hipparcos gardées par la
fusion sont un échantillon particulier (binaires, solutions à 2 paramètres, très brillantes). Médianes mesurées par
tranche de V (étoiles mesurées du fichier) :

| Tranche de V | Gaia seul | Hipparcos seul (table actuelle) | Union (règle retenue) |
|---|---|---|---|
| [3, 4) | 58,8 pc (293) | 48,9 pc (37) | 57,2 pc (330) |
| [5, 6) | 120,2 pc (3 221) | 78,3 pc (97) | 117,9 pc (3 318) |
| [7, 8) | 227,3 pc (29 372) | 100,2 pc (242) | 226,0 pc (29 614) |
| [8, 9) | 319,6 pc (83 251) | 99,3 pc (245) | 318,8 pc (83 496) |
| [9, 10) | 437,3 pc (223 472) | 67,3 pc (108) | 437,1 pc (223 580) |
| [10, 11) | 771,9 pc (111 254) | 114,7 pc (1) | 771,9 pc (111 255) |

Entre parenthèses : nombre d'étoiles mesurées. Les 1 453 Hipparcos estimées (dont 1 392 entre V = 6 et 10) sont donc
placées 2 à 6 fois trop près. Parmi elles, 102 n'ont pas de parallaxe, 83 une parallaxe ≤ 0, 542 un ϖ/σ < 2 et 726 un
ϖ/σ entre 2 et 5.

**Décision** : tranches de 1 mag en **V** (la seule magnitude commune), médiane sur l'**union** des étoiles mesurées
des deux catalogues, appliquée aux deux catalogues. Gaia domine toutes les tranches de V ≥ 3 et y est peu biaisé
(σ_ϖ ~ 0,02 mas à G ≤ 10 : troncature vers ~10 kpc). Les tranches V < 2 ne contiennent que des étoiles Hipparcos
(3, 10 et 30 étoiles mesurées pour V < 0, [0, 1) et [1, 2)) : le biais y reste. Garder le nom `BinMedian`, avec cette
définition en commentaire ; l'inspecteur affiche « distance estimée (médiane de la tranche de magnitude) ». Changer la
règle change la recette du build (`recipe_version`) et `stars.bin` (lot R3a).

**Limite acceptée** : les supergéantes brillantes à parallaxe Hipparcos 1997 faible gardent une distance fausse d'un
facteur 5 à 20. Exemples : Deneb (HIP 102098, ϖ = 1,01 ± 0,57 mas) placée à 42,3 pc ; Bételgeuse (HIP 27989,
7,63 ± 1,64 mas) à 32,0 pc ; Antarès (HIP 80763, 5,40 ± 1,68 mas) à 42,3 pc. Vue depuis la Terre, la direction est
juste. Depuis la caméra la plus lointaine (10⁵ au), l'erreur de direction vaut `D (1/d_est − 1/d_vrai)` : pour Deneb,
avec `d_vrai` pris à 1/ϖ = 990 pc (valeur elle-même peu sûre, ϖ/σ = 1,8), `10⁵ au / 42,3 pc − 10⁵ au / 990 pc` ≈ 0,011 rad ≈ 20 px. Corriger ces cas demanderait des parallaxes
meilleures, par exemple la nouvelle réduction Hipparcos (van Leeuwen 2007), dont la licence est **NON VÉRIFIÉE** (§ 2) :
suivi possible, pas en R3.

## 6. Couleur (amendement A-2, décidé le 2026-11-15)

Affichage seulement (règle d'[etoiles.md § Couleur](etoiles.md#couleur) : corps noir à T). La couleur ne porte aucun
flux : l'éclairement vient de V seul (§ 4 bis, CA-62 d). `stars.bin` ne contient pas `teff_gspphot` (requête du § 9) :
la température vient de l'indice de couleur pour les deux catalogues.

### 6.1 Indice de couleur → température : une seule table pour les deux catalogues

**Source [PM13]** : Pecaut, M. J., Mamajek, E. E. 2013, ApJS 208, 9, « Intrinsic colors, temperatures, and bolometric
corrections of pre-main-sequence stars », table en ligne « A Modern Mean Dwarf Stellar Color and Effective Temperature
Sequence », **version 2022.04.16**, https://www.pas.rochester.edu/~emamajek/EEM_dwarf_UBVIJHK_colors_Teff.txt
(téléchargée le 2026-11-15, SHA-256 `1de2edeec17bb3346e0e4e70b999de5ee29947df38474e64cddb7cfacc164b7f`). Colonnes
`Teff`, `B-V` et `Bp-Rp` ; l'auteur demande de citer Pecaut & Mamajek 2013. Licence : aucune indiquée sur la page (ce
sont des valeurs numériques citées, pas un asset) ; citation à porter dans l'écran « sources » avec les catalogues.
Les couleurs BP − RP de la table viennent de Gaia DR2 (notes de version de la table, 2019 à 2020) ; l'écart DR2 / DR3
sur BP − RP est négligeable pour un affichage (NON CHIFFRÉ ici).

**Règle** : interpolation linéaire de `Teff` en fonction de l'indice, entre lignes consécutives de la table ; hors de la
plage de la table, valeur de la ligne extrême (pas d'extrapolation).

| Indice | Lignes utilisées (indice strictement croissant) | Plage de l'indice | Plage de T |
|---|---|---|---|
| Gaia BP − RP | B9V à M8.5V (61 lignes) | −0,120 à 5,10 | 10 700 à 2 420 K |
| Hipparcos B − V | O3V à M9V (86 lignes) | −0,330 à 2,17 | 44 900 à 2 380 K |

Lignes de [PM13] retenues (type, Teff en K, B − V, BP − RP ; « — » = absent de la table) :

```
O3V 44900 -0.330 —      O4V 42900 -0.326 —      O5V 41400 -0.323 —      O5.5V 40500 -0.322 —
O6V 39500 -0.321 —      O6.5V 38300 -0.319 —    O7V 37100 -0.318 —      O7.5V 36100 -0.317 —
O8V 35100 -0.315 —      O8.5V 34300 -0.314 —    O9V 33300 -0.312 —      O9.5V 31900 -0.307 —
B0V 31400 -0.301 —      B0.5V 29000 -0.289 —    B1V 26000 -0.278 —      B1.5V 24500 -0.252 —
B2V 20600 -0.215 —      B2.5V 18500 -0.198 —    B3V 17000 -0.178 —      B4V 16400 -0.165 —
B5V 15700 -0.156 —      B6V 14500 -0.140 —      B7V 14000 -0.128 —      B8V 12300 -0.109 —
B9V 10700 -0.070 -0.120 B9.5V 10400 -0.050 -0.087 A0V 9700 0.000 -0.037 A1V 9300 0.035 0.005
A2V 8800 0.070 0.068    A3V 8600 0.100 0.110    A4V 8250 0.140 0.166    A5V 8100 0.160 0.194
A6V 7910 0.185 0.222    A7V 7760 0.210 0.263    A8V 7590 0.250 0.320    A9V 7400 0.270 0.327
F0V 7220 0.295 0.377    F1V 7020 0.330 0.434    F2V 6820 0.370 0.490    F3V 6750 0.390 0.518
F4V 6670 0.410 0.546    F5V 6550 0.440 0.587    F6V 6350 0.486 0.640    F7V 6280 0.500 0.670
F8V 6180 0.530 0.694    F9V 6050 0.560 0.719    F9.5V 5990 0.580 0.767  G0V 5930 0.595 0.784
G1V 5860 0.622 0.803    G2V 5770 0.650 0.823    G3V 5720 0.660 0.832    G4V 5680 0.670 0.841
G5V 5660 0.680 0.850    G6V 5600 0.700 0.869    G7V 5550 0.710 0.880    G8V 5480 0.730 0.900
G9V 5380 0.775 0.950    K0V 5270 0.816 0.983    K1V 5170 0.857 1.01     K2V 5100 0.884 1.10
K3V 4830 0.990 1.21     K4V 4600 1.090 1.34     K5V 4440 1.150 1.43     K6V 4300 1.240 1.53
K7V 4100 1.340 1.70     K8V 3990 1.363 1.73     K9V 3930 1.400 1.79     M0V 3850 1.420 1.84
M0.5V 3770 1.445 1.97   M1V 3660 1.485 2.09     M1.5V 3620 1.495 2.13   M2V 3560 1.505 2.23
M2.5V 3470 1.522 2.39   M3V 3430 1.53 2.50      M3.5V 3270 1.60 2.78    M4V 3210 1.65 2.94
M4.5V 3110 1.69 3.16    M5V 3060 1.83 3.35      M5.5V 2930 1.94 3.71    M6V 2810 2.01 4.16
M6.5V 2740 2.07 4.50    M7V 2680 2.12 4.65      M7.5V 2630 2.14 4.72    M8V 2570 2.15 4.86
M8.5V 2420 2.16 5.10    M9V 2380 2.17 (4.78 non utilisé : la colonne BP − RP redescend après M8.5V)
```

Contrôles : G2V donne 5 770 K pour B − V = 0,650 et pour BP − RP = 0,823 (Soleil : 5 772 K, IAU 2015 B3,
[constantes.md](constantes.md)) ; BP − RP = 0,82 ([CV18] de constantes.md) donne 5 784 K.

**Pourquoi cette table plutôt que les candidates** :

| Candidate | Domaine | Verdict |
|---|---|---|
| Mucciarelli, Bellazzini & Massari 2021, A&A 653, A90, doi:10.1051/0004-6361/202140979, Table 1 (relue le 2026-11-15) | BP − RP **0,39 à 1,50** (naines, σ = 61 K) et **0,33 à 1,81** (géantes, σ = 83 K) ; couleurs **dérougies** et [Fe/H] en entrée | Rejetée : couvre F à K seulement, alors que 15 % des étoiles du fichier ont BP − RP > 1,8 et 2 % < 0 (§ 9) ; demande un dérougissement et une métallicité que le fichier n'a pas |
| Ballesteros 2012, EPL 97:34008, doi:10.1209/0295-5075/97/34008, éq. 14 (relue le 2026-11-15) | **Aucun domaine donné par la source** : température de corps noir ajustée sur B − V, dite « comparable » aux données stellaires réunies par Sekiguchi & Fukugita 2000 (AJ 120, 1072), sans chiffre. Pôle à B − V = −0,674 | Remplacée en R3, voir ci-dessous |
| `teff_gspphot` Gaia DR3 | 273 239 étoiles sur 482 106 | Absente de `stars.bin` (requête du § 9) ; mélangerait deux méthodes |
| Corps noir synthétique dans les bandes Gaia | Toutes couleurs | Bandes passantes et licence NON VÉRIFIÉES ; une étoile n'est pas un corps noir dans BP / RP |

**Domaine de validité de Ballesteros 2012, mesuré contre [PM13]** (script `tools/physics-lab/r3_star_colour.py`) :
écart ≤ 6 % pour −0,11 ≤ B − V ≤ 1,42 (B8V à M0V ; Soleil : 5 778 K pour 0,65, +0,1 %) ; −14 à −60 % pour
B − V ≤ −0,13 (B7V à O3V : 17 800 K au lieu de 44 900 K pour O3V) ; +6 à +25 % pour B − V ≥ 1,50 (M2V à M8.5V). Sur
les 2 487 étoiles Hipparcos colorées du fichier, 65 ont B − V < −0,11 et 113 ont B − V > 1,45. La table est retenue
pour les deux catalogues : une seule source, un domaine qui couvre tout le fichier, le même traitement des deux
indices. Le test `colour_temperature_from_bv_matches_ballesteros_sun` devient
`colour_temperature_from_bv_matches_pecaut_mamajek_g2v` (5 770 K à B − V = 0,650, à l'arrondi f32 près).

**Erreurs connues** :

1. [PM13] décrit des **naines** de la séquence principale. À même couleur, une géante K ou M est plus chaude que la
   naine de quelques centaines de kelvins au plus (ordre de grandeur NON VÉRIFIÉ). Les étoiles G ≤ 10 de
   BP − RP > 3 sont presque toutes des géantes (§ 4 bis) : leur teinte est un peu trop orangée.
2. Les couleurs sont **observées**, donc rougies par l'extinction : une étoile B lointaine reçoit une température plus
   basse que la vraie. C'est voulu : la teinte affichée est celle que voit un observateur proche du Soleil, comme la
   magnitude (§ 7).
3. Gaia BP − RP < −0,120 (2 012 étoiles) : 10 700 K, plafond de la table. Une étoile B chaude paraît un peu moins
   bleue qu'un corps noir à sa vraie température ; l'écart de chromaticité reste limité (x = 0,281 à 10 000 K contre
   0,253 à 25 000 K, CIE 1931).

### 6.2 Étoiles sans couleur ou hors domaine

| Cas | Nombre (fichier) | Affichage |
|---|---|---|
| Sans indice (Gaia sans BP − RP, Hipparcos sans B − V) | 288 + 91 = 379 ; V ≥ 6,87, médiane 9,39 | **Blanc neutre** : sRGB linéaire R = G = B, normalisé à Y = 1 (chromaticité du point blanc D65, x = 0,3127, y = 0,3290, IEC 61966-2-1). Pas de teinte solaire inventée : la couleur est inconnue. Drapeau « couleur absente » visible dans l'inspecteur |
| Gaia ramenée au bord haut (BP − RP vrai > 5,0, stocké 5,0) | 1 088 ; V ≥ 8,53, médiane 12,93 | Règle du § 6.1 sur la valeur stockée : 5,0 → 2 482 K (orange profond). Surtout des géantes M ou AGB froides ; borne acceptée, drapeau « couleur hors domaine » |
| Gaia ramenée au bord bas (BP − RP vrai < −0,5) | 6 | 10 700 K (plafond de la table) |

### 6.3 Température → couleur affichée

1. **Chromaticité** : approximation du lieu de Planck de Kang et al. 2002 (Kang, B., Moon, O., Hong, C., Lee, H.,
   Cho, B., Kim, Y., « Design of Advanced Color Temperature Control System for HDTV Applications », J. Korean Phys.
   Soc. 41(6), 865–871). Coefficients lus dans une source secondaire (article « Planckian locus » de Wikipédia,
   consulté le 2026-11-15) ; article original **NON LU**. Ils sont **validés numériquement** contre le lieu exact :
   intégrale de Planck (`c₂` = 1,438 776 877 × 10⁻² m K, CODATA 2018) pondérée par les fonctions colorimétriques
   CIE 1931 2° (CIE 018:2019, doi:10.25039/CIE.DS.xvudnb9b, CC BY-SA 4.0, pas de 1 nm de 360 à 830 nm). **Écart
   maximal Δ(u, v) CIE 1960 = 3,9 × 10⁻⁴ de 1 667 à 25 000 K** (400 points). Domaine : T bornée à [1 667 ; 25 000] K.
   Les températures de la table vont de 2 380 à 44 900 K : les étoiles O à B1 sont affichées à 25 000 K (chromaticité
   x = 0,2525, y = 0,2522).

   ```
   1667 ≤ T ≤ 4000 :  x = −0,2661239e9/T³ − 0,2343580e6/T² + 0,8776956e3/T + 0,179910
   4000 ≤ T ≤ 25000 : x = −3,0258469e9/T³ + 2,1070379e6/T² + 0,2226347e3/T + 0,240390
   1667 ≤ T ≤ 2222 :  y = −1,1063814 x³ − 1,34811020 x² + 2,18555832 x − 0,20219683
   2222 ≤ T ≤ 4000 :  y = −0,9549476 x³ − 1,37418593 x² + 2,09137015 x − 0,16748867
   4000 ≤ T ≤ 25000 : y = +3,0817580 x³ − 5,87338670 x² + 3,75112997 x − 0,37001483
   ```

2. **xyY → sRGB linéaire**, Y = 1 : `X = x/y`, `Z = (1 − x − y)/y`, puis la matrice IEC 61966-2-1 (amendement 2003,
   7 décimales) `[3,2406255 −1,5372080 −0,4986286 ; −0,9689307 1,8757561 0,0415175 ; 0,0557101 −0,2040211 1,0569959]`
   (lue sur l'article « sRGB » de Wikipédia le 2026-11-15 ; norme non lue). La luminance d'un triplet sRGB linéaire est
   `Y = 0,2126 R + 0,7152 G + 0,0722 B` (ligne Y de la matrice inverse, calculée).
3. **Normalisation à Y = 1 : validée.** C'est elle qui garantit que la couleur ne change pas le flux (CA-62 d).
   Mesures : les composantes sortent de [0 ; 1] (2 420 K : R = 2,13 ; 25 000 K : B = 1,93 ; 5 772 K :
   [1,113 0,975 0,913]) mais restent positives pour T ≥ 2 000 K (B = +0,020 à 2 000 K, négative seulement sous
   ~1 900 K, hors de nos températures). **Conséquence pour le stockage `unorm8x4` du plan** : un triplet à Y = 1 ne
   tient pas dans [0 ; 1]. Stocker `rgb / max(rgb)` et renormaliser à Y = 1 dans le shader (division par
   `0,2126 R + 0,7152 G + 0,0722 B` du triplet quantifié), ou toute autre méthode qui rend Y = 1 après quantification.
   Critère du test `star_colour_keeps_luminance` : **|Y − 1| ≤ 1 × 10⁻³ sur la couleur telle que le shader l'utilise**
   (après quantification), pour T de 1 667 à 25 000 K et pour le blanc neutre.

Faire mieux que Kang (table précalculée de l'intégrale exacte) n'apporterait rien de visible : 3,9 × 10⁻⁴ en (u, v)
est sous la quantification 8 bits. Kang est retenu.

### 6.4 Éclairement d'une étoile vue de la caméra (relecture R3, 2026-11-15)

- Au barycentre : `E = E₀ × 10^(−0,4 V)`, `E₀ = 2,54 × 10⁻⁶ lx` (`ZERO_MAGNITUDE_ILLUMINANCE_LUX`, source et contrôle
  dans [constantes.md](constantes.md) et [rendu-photometrie.md](rendu-photometrie.md) : Crumey 2014 § 2).
- Depuis la caméra à la distance `d` de l'étoile : `E (d_cat / d)²`, où `d_cat` est la distance du catalogue (1/ϖ ou
  médiane de tranche, § 5). Loi en inverse carré exacte pour une source ponctuelle sans extinction (§ 7). Pour une
  étoile à distance estimée, l'éclat vu de loin hérite de l'erreur de distance ; depuis 10⁵ au (0,48 pc), le facteur
  reste à moins de 2 % de 1 pour `d_cat` > 50 pc, quelle que soit l'erreur sur `d_cat`.
- `HDR_PRE_EXPOSURE = 1,5 × 10⁻⁵` n'est pas une grandeur physique : facteur d'échelle du tampon HDR commun à tous les
  objets (Soleil, planètes, étoiles), compensé par l'exposition ; il ne change aucun rapport de flux (CA-62 b, d). Sa
  justification (plage numérique) est dans `crates/render/src/photometry.rs`.
- La couleur (§ 6.3) est renormalisée à Y = 1 dans le shader avec les poids `0,2126 ; 0,7152 ; 0,0722` : elle ne
  porte aucun flux.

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
  (propagation linéaire en (α, δ) dans `tools/data/stars.py`, 24,75 ans ; l'écart avec la formule vectorielle du § 5
  est du second ordre, `(μα* Δt)² tan δ / 2`, soit 0,036″ pour α Cen A (HIP 71683, μα* = −3 678 mas/an, δ = −60,8°, calcul sur le cache Hipparcos) ; les termes négligés restent
  < 1″) ; l'exécution propage ensuite toutes les étoiles de J2016,0 à T0 (`direction_icrf_at`, formule vectorielle).
  Une étoile sans couleur (fichier livré : 288 Gaia sans BP − RP, 91 Hipparcos sans B − V) a `color = None` ;
  pour Gaia, `v_mag = G` (§ 4 bis) ; affichage en blanc neutre (§ 6.2).

## 9. Mesures sur le fichier livré (lot R3, 2026-11-15)

Fichier : `data/stars/stars.bin`, SHA-256 `50289ad464f52de2a6ba14eea51e592e9c9e711c3dea45f0bf51f5cfcbd4cca5`
(482 408 étoiles : 479 830 Gaia, 2 578 Hipparcos ; requête Gaia sans `teff_gspphot`, voir `stars.json`). Scripts :
`tools/physics-lab/r3_star_checks.py` (A-1, couleurs, G − V, distances ; second appel avec le cache brut Hipparcos
pour les parallaxes) et `tools/physics-lab/r3_star_colour.py` (lieu de Planck, Kang, Ballesteros ; fichier CIE en
argument, non versionné).

| Contrôle | Configuration | Mesure | Seuil | Résultat |
|---|---|---|---|---|
| A-1, vectorielle contre linéaire en (α, δ) | 482 408 étoiles, Δt = −40 et +60 ans | max 0,745″ (+60 ans), 0,331″ (−40 ans) | 1″ (0,009 px) | PASS |
| Perspective négligée | Gaia DR3, G ≤ 10, ϖ > 50 mas, v_r connue | max 2,3″ en 2076 (Barnard) | 1 px = 112,5″ | PASS |
| Kang contre Planck ⊗ CIE 1931 | 1 667 à 25 000 K, 400 points | Δ(u, v) ≤ 3,9 × 10⁻⁴ | quantification 8 bits | PASS |
| [PM13] au Soleil | G2V | 5 770 K (B − V 0,650 ; BP − RP 0,823) | 5 772 K ± 1 % | PASS |
| V − G | Gaia avec BP − RP | 0,027 à 3,563 ; V max 13,563 | relation [PHOT], −0,5 à 5,0 | conforme |
| Distances estimées, tranche voisine | 6 018 étoiles | 0 (toutes : médiane de leur tranche) | — | conforme |
| Distances estimées Hipparcos | V de 7 à 10 | médiane Hipparcos 2 à 6 fois sous Gaia | — | **corrigé** (§ 5.1) |

Tests à adapter (propriétaire du code) :

- `space_motion_matches_linear_alpha_delta_within_0_2_arcsec` → `..._within_1_arcsec` ; il borne déjà le maximum à
  1″ et Barnard à 0,2″. Le texte de A-1 dans `plan-r3.md` devient : « Écart avec la propagation linéaire en α, δ :
  au plus 0,75″ mesuré sur le catalogue (Gaia DR3 4810594479418041856, δ = −45°, 2076), seuil de test 1″ ; Barnard
  0,012″. Pas de singularité aux pôles. »
- `colour_temperature_from_bv_matches_ballesteros_sun` → `colour_temperature_from_bv_matches_pecaut_mamajek_g2v`.
- `test_distance_bin_median_when_parallax_poor` (outil) : tranches en V, médiane sur l'union des deux catalogues.
- `star_colour_keeps_luminance` : |Y − 1| ≤ 1 × 10⁻³ après quantification (§ 6.3).
