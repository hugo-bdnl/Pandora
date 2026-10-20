# Tolérances numériques

_Version : 2026-10-11, mise à jour 2026-10-12 (TOL-35 mesuré, TOL-37 ajouté) et 2026-10-13 (colonne « Mesuré » de TOL-35, TOL-35b, TOL-37 ; aucun seuil modifié). Fichier de référence cité par la skill `physics-validation` : un test cite l'identifiant `TOL-xx`,
jamais une valeur en dur sans référence. Protocoles : [validation.md](validation.md)._

Statut : **« provisoire, à confirmer par banc »** pour toute ligne marquée P. Les valeurs P sont dérivées de mesures
faites le 2026-10-11 avec l'oracle REBOUND (marge ~3 à 100 selon le cas) ; elles seront figées après le premier banc de
l'implémentation TypeScript (qa-engineer + astrophysicist). Les lignes marquées F sont fixées (exigence, exactitude
mathématique ou précision de la publication).

## Précision contre Horizons (ENF-06) — Newton + 1PN, IAS15 ε = 10⁻⁹

Écart de position barycentrique max `|r_sim − r_Horizons|` (km), pour chaque T0 du banc.

| ID | Corps | T0 + 1 an | T0 + 10 ans | T0 + 100 ans | Statut | Mesuré (max, oracle) |
|---|---|---|---|---|---|---|
| TOL-01 | Mercure, Vénus, Terre, Mars (B) | 1 | 10 | 100 | P | 0,23 / 2,6 / 42 |
| TOL-02 | Jupiter, Saturne, Uranus (B) | 1 | 50 | 500 | P | 0,12 / 11 / 117 |
| TOL-03 | Neptune, Pluton (B) | 1 | 50 | 3 000 | P | 0,13 / 14 / 942 |
| TOL-04 | Lune | 60 | 600 | 5 000 | P | 19 / 173 / 1 640 |
| TOL-05 | Cérès, Pallas, Vesta | 3 | 60 | 6 000 | P | 0,70 / 18 / 2 000 |
| TOL-06 | Soleil | 1 | 3 | 100 | P | 0,04 / 0,73 / 24 |

## Conservation (ENF-07) et intégrateur

Valeurs d'oracle : préciser les unités (SI ou G = 1) et la configuration ; l'erreur d'arrondi en dépend (jusqu'à un
facteur 8 sur Kepler circulaire, mesuré le 2026-10-12). Mesures appariées Pandora / REBOUND :
[validation.md](validation.md#kepler-à-deux-corps).

| ID | Grandeur | Seuil | Statut | Mesuré (oracle) |
|---|---|---|---|---|
| TOL-10 | Énergie, Newton pur, 14 corps, 100 ans : `max |ΔE/E_0|` | 1 × 10⁻¹² | P | 3,7 × 10⁻¹⁵ |
| TOL-11 | Moment cinétique, idem : `max |ΔL|/|L_0|` | 1 × 10⁻¹² | P | 2 × 10⁻¹⁶ |
| TOL-12 | Quantité de mouvement, idem : `|ΔP| / Σ|μ_i v_i|` | 1 × 10⁻¹⁴ | P | 2,9 × 10⁻¹⁷ |
| TOL-13 | Barycentre, idem : `|R − R_0 − V_0 t|` | 1 m | P | 4 × 10⁻⁶ m |
| TOL-14 | Énergie newtonienne avec 1PN, 100 ans : `max |ΔE/E_0|` (oscillation bornée) | 1 × 10⁻⁸ | P | 2,1 × 10⁻⁹ |
| TOL-15 | CI, Newton pur, 10 ans : `max |ΔE/E_0|` et `max |ΔL|/|L_0|` | 1 × 10⁻¹³ | P | ~2 × 10⁻¹⁵ |
| TOL-16 | Kepler e = 0, 1000 périodes : `|Δr|/a` | 1 × 10⁻¹⁰ | P | 3,4 × 10⁻¹² (REBOUND, G = 1) ; Pandora SI 1,15 × 10⁻¹¹ (REBOUND SI apparié : 6,8 × 10⁻¹²) |
| TOL-17 | Kepler e = 0,9, 1000 périodes ou temps intermédiaire : `|Δr|/a` | 1 × 10⁻⁸ | P | 2,6 × 10⁻¹⁰ (REBOUND, G = 1, configuration non consignée) ; Pandora SI 4,0 × 10⁻⁹ (REBOUND SI apparié : 5,8 × 10⁻⁹) ; marge ~2 × à surveiller |
| TOL-18 | Réversibilité e = 0,9, 10 périodes aller-retour : `|Δr|/a` | 1 × 10⁻¹⁰ | P | 6,7 × 10⁻¹³ |
| TOL-19 | Précession 1PN de Mercure : écart relatif au taux analytique | 1 × 10⁻³ | P | 4 × 10⁻⁶ |
| TOL-35 | Test D4 d'ADR-0008 : propagation séparée (B/C) contre IAS15 global (A), masses-tests sans rencontre proche (< 0,01 au) : écart de position | 1 km à + 100 ans | P | Schéma découplé (D21, [masses-tests-pas-decouples.md](masses-tests-pas-decouples.md)) contre schéma aligné, 250 masses-tests de `r1`, 2026-10-12 : max 5,3 m (`dt_max` = 32 j) ; 1,3 km à `dt_max` = 64 j (rejeté). B (et C k = 3) contre A, CA-21, porte L4 sur commit `6be20eb` (2026-10-13) : max 5,78 m sur 90 masses-tests |
| TOL-35b | Idem, masses-tests avec rencontre proche : écart de position 1 an après le périastre (au-delà, la divergence est chaotique et sans sens) | 1 × 10⁻⁶ × distance de périastre + 1 km | P | CA-21, porte L4 sur commit `6be20eb` (2026-10-13), référence A à ε = 10⁻¹¹ : pire rapport B/seuil 0,0024. Pour mémoire, A(ε = 10⁻⁹) contre A(ε = 10⁻¹¹) : rapport 0,53 (Vesta, 3,5 km ; `CA-21_A-reference-convergence.json`, [masses-tests-pas-decouples.md § 6, E5](masses-tests-pas-decouples.md#6-expériences-2026-10-12)) |
| TOL-37 | Sortie dense d'une masse-test (schéma découplé, [masses-tests-pas-decouples.md](masses-tests-pas-decouples.md#3-points-de-synchronisation)) contre Kepler analytique : Soleil fixe, a = 2,5 au, e = 0,2, ε = 10⁻⁹, 100 ans ; max de `|r_dense − r_kep|` sur 4000 instants de la dernière orbite | 1 m | P | 0,12 m (chemin masse-test, pas naturels, 2026-10-12) ; 0,034 m (CA-18, schéma par blocs, B et C k = 2, 2026-10-13) |
| TOL-36 | EF-03 si l'option A était retenue : écart de position des corps massifs avec ou sans une masse-test, 10 ans | 1 m | P | Non mesuré ; non applicable avec B/C (identité bit à bit) |
| TOL-20 | Simulateur vs REBOUND (mêmes réglages) : écart de position max | 1 m à + 1 an ; 1 km à + 100 ans | P | Variation interne de l'oracle avec ε : ~1 m à 100 ans |

## Collisions, impacts, événements

| ID | Grandeur | Seuil | Statut | Origine |
|---|---|---|---|---|
| TOL-21 | Fusion (EF-25) : `|ΔM|/M_total` et `|ΔP| / Σ|m_i v_i|` | 1 × 10⁻¹² | F | Proposition d'EF-25 confirmée, avec normalisation précisée ([impacts.md](impacts.md#fusion-parfaite-ef-25)) ; attendu ~10⁻¹⁶ |
| TOL-22 | Énergie dissipée (EF-26) vs `½ μ_red V_i²` | 1 × 10⁻⁹ relatif | F | Proposition d'EF-26 confirmée |
| TOL-23 | Bilan d'énergie N-corps de la fusion : résidu / `Q_diss` | 1 × 10⁻⁶ | P | `δ_3` estimé ~10⁻⁷ `Q_diss` pour un impact lunaire |
| TOL-24 | Tir visé (EF-23) : `|t_c − t_i|` | 10 s | P | Marge de départ 10⁻³ (R_T + R_p) ≈ 0,1 s à 20 km s⁻¹ |
| TOL-25 | Cratère vs Collins et al. 2005, Table 6 | 1 % relatif | F | Table arrondie à 3 chiffres ; recalcul : 0,4 % et 0,2 % |
| TOL-26 | Cas de référence A, B, C, C' ([impacts.md](impacts.md#cas-de-référence-chiffrés)) | 1 × 10⁻⁶ relatif ; régime identique | F | Valeurs du tableau données à 4–5 chiffres : comparer à la précision affichée |
| TOL-32 | L&S 2012 Table 1, colonne α | ± 0,005 absolu | F | Arrondi de la table |
| TOL-33 | L&S 2012 Table 1, colonne « M_lr/M_tot Predicted » | ± 0,01 absolu | F | Arrondi de la table |
| TOL-34 | L&S 2012, `Q'*_RD` modèle vs empirique (b = 0) | facteur 2 | F | L&S 2012 §3.1.2 |

## Corps, étoiles, repères, temps

| ID | Grandeur | Seuil | Statut | Origine |
|---|---|---|---|---|
| TOL-27 | Rayon à densité constante (EF-17) : `R_new / (R_old (m_new/m_old)^{1/3}) − 1` | 1 × 10⁻¹² | F | Proposition d'EF-17 confirmée |
| TOL-28 | Relations stellaires (EF-18) : valeur calculée vs formule de [etoiles.md](etoiles.md) | 1 × 10⁻¹² relatif (formule) ; 1 × 10⁻⁶ relatif (table arrondie d'etoiles.md) | F | Évaluation de formule ; `Math.pow`, `Math.log10` à ~1 ulp |
| TOL-29 | Changement de repère (EF-22) : `|Δr|` | `≤ 10⁻⁹ |r_rel| + 10⁻¹⁵ |r_corps|` | F | EF-22 (10⁻⁹) ; terme absolu ajouté pour un `r_rel` petit devant la position du corps de référence |
| TOL-30 | UTC → TDB vs Horizons (ENF-11) | 20 µs | F | Série tronquée (10 µs, Kaplan 2005) + arrondi Horizons (1 µs) ; mesuré 0,5 µs |
| TOL-31 | État initial vs JSON (EF-01) | 0 (égalité float64) | F | EF-01 |
