# Tolérances numériques

_Version : 2026-10-11, mise à jour 2026-10-12 (TOL-35 mesuré, TOL-37 ajouté), 2026-10-13 (colonne « Mesuré » de TOL-35, TOL-35b, TOL-37 ; aucun seuil modifié) 2026-10-20 (TOL-38, TOL-39 : états dérivés des masses-tests réelles, lot A1 de la spec 003) 2026-10-21 (TOL-40 : fermeture au build ; domaine de TOL-38/39 restreint aux propagations sans rencontre traversée) et 2026-10-27 (TOL-41, TOL-42 : niveau analytique, lot P7 ; revue astrophysicist). Fichier de référence cité par la skill `physics-validation` : un test cite l'identifiant `TOL-xx`,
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
| TOL-38 | État dérivé d'une masse-test **sans** paramètre non gravitationnel dans [SBDB] (ni A1, A2, A3, ni AMRAT), source Horizons « JPL#… » : propagation Pandora depuis l'époque de départ du § 3.2 (`|T0 − E| ≤ 183 j`, **aucune fenêtre de rencontre traversée**) contre Horizons à la date d'arrivée, `|Δr|` | 1 km | P | 0,213 km au pire (10 Hygiea, 2026), 18 astéroïdes, époques 1976, 2026, 2076, 2026-10-20 ([masses-tests-donnees.md § 3.3](masses-tests-donnees.md#33-mesure-de-lerreur-de-la-propagation-2026-10-20-et-2026-10-21)) ; même ordre que `TOL-05` à + 1 an (3 km), dont il reprend la cause (perturbateurs absents) |
| TOL-39 | Idem, objet **avec** paramètres non gravitationnels (astéroïdes A1/A2/A3/AMRAT, toutes les comètes ; comètes : `|T0 − E| ≤ 16 j`) : `|Δr|` | `1 km + 3 × ½ |A| g(r_min) Δt²`, `|A| = (A1² + A2² + A3²)^{1/2}` (au j⁻², [SBDB]), `g(r) = ALN (r/R0)^{−NM}` avec les constantes de l'objet dans [SBDB] (défauts des comètes affichés par [SBDB] : ALN = 0,111 262 042 6, NM = 2,15, R0 = 2,808 au), `r_min` = plus petite distance héliocentrique sur l'intervalle ; borne supérieure de la fonction de Marsden (facteur `(1 + (r/R0)^n)^{−k}` ≤ 1 omis) | P | Apophis 1,91 km à 183 j (borne 7,7 km) ; comètes à 16 j : 8,97 km au pire (67P, 1976) ; à 183 j, 67P 1 390 km (borne 4 800 km) ([masses-tests-donnees.md § 3.3](masses-tests-donnees.md#33-mesure-de-lerreur-de-la-propagation-2026-10-20-et-2026-10-21)). Proposition de l'astrophysicist : ordre de grandeur `½ A g Δt²` vérifié sur 67P (borne 1 600 km, mesuré 1 390 km), marge 3. Fermeture sur 32 j (comètes) : 37,0 km au pire (2P, 2076 ; borne 277 km). Bennu (source SPK non JPL#) exclu au build |
| TOL-40 | Fermeture au build ([masses-tests-donnees.md § 3.4](masses-tests-donnees.md#34-contrôles-au-build-obligatoires)) : objet sans paramètre non gravitationnel, propagation Pandora d'une époque stockée à la suivante (≤ 365 j, sans fenêtre de rencontre entre les deux) contre l'état stocké, `|Δr|` | 3 km | P | 0,71 km au pire sur 365 j (10 Hygiea, 2026), 18 astéroïdes, 3 époques, 2026-10-21 ; même valeur que `TOL-05` à + 1 an, de même cause |
| TOL-41 | Aller-retour état → éléments → état au même instant (`sim::kepler`, passage d'un niveau dynamique vers le niveau analytique, ADR-0013 §3, ENF-22), orbite liée `0 ≤ e < 1` : `|Δr|` et `|Δv|` | `|Δr| ≤ 20 ε a (1 + 0,05/(1 − e))` avec ε = 2⁻⁵² (soit `4,4 × 10⁻¹⁵ a (1 + 0,05/(1 − e))`) ; `|Δv| ≤ 10⁻⁹ |v|` | P | Astrophysicist, 2026-10-27 (sonde hors dépôt sur `pandora-sim`, 400 cas par couple (a, e), a de 0,05 à 10⁵ au, e de 0 à 0,999 999, i de 0 à π dont 10⁻¹⁴ et π − 10⁻¹⁴) : pire `|Δr|/a` 1,35 × 10⁻¹⁵ (e ≤ 0,5), 1,9 × 10⁻¹⁵ (0,9), 5,5 × 10⁻¹⁵ (0,99), 6,2 × 10⁻¹⁴ (0,999), 4,2 × 10⁻¹³ (0,9999), 4,2 × 10⁻¹¹ (0,999 999), marge ≥ 3,3 ; `|Δv|/|v|` ≤ 2,7 × 10⁻¹² (e ≤ 0,9999), 2,1 × 10⁻¹⁰ (0,999 999). Physics-dev (672 orbites, e ≤ 0,99) : 0,73 m à 1 000 au, 2,2 × 10⁻² m pour a ≤ 30 au. Cause : arrondi f64 (a tiré de l'énergie `v²/2 − μ/r`, cancellation ∝ 1/(1 − e) près du périastre), pas la méthode. **Conséquence pour le saut ≤ 1 m (ENF-22, ADR-0013 §3)** : garanti si `a (1 + 0,05/(1 − e)) ≤ 2,2 × 10¹⁴ m`, soit a ≤ 1 500 au (e = 0), ≤ 250 au (e = 0,99), ≤ 30 au jusqu'à e = 0,999 ; non tenu au-delà (mesuré : 189 m à a = 30 au, e = 0,999 999). Le sens analytique → N-corps, seul visé par le critère d'ENF-22, est une recopie (saut nul) |
| TOL-42 | Propagation analytique (`sim::kepler::state_from_elements`) contre la conique exacte calculée en précision étendue (mpmath, 50 chiffres) avec les mêmes éléments f64, après `N = |t − t_epoch| / P` périodes : `|Δr|/a` | `20 ε (1 + 0,05/(1 − e)) + 8π ε N` (≈ 5,6 × 10⁻¹² à 10³ périodes, 5,6 × 10⁻¹⁰ à 10⁵ périodes) | P | Astrophysicist, 2026-10-27 : 6 orbites (e de 0,0167 à 0,999 999, a de 1 à 30 au), 25 instants chacune jusqu'à 10⁵ P : pire 1,65 × 10⁻¹² (N ≤ 10³), 2,13 × 10⁻¹⁰ (N = 10⁵), marge ≥ 2,6. Test CA-51 (circulaire, état à N P contre l'état initial) : 2,0 × 10⁻¹² à 10³ P, 1,29 × 10⁻¹⁰ à 10⁵ P. Cause : moyen mouvement `n = √(μ/a³)` arrondi à quelques ε, multiplié par la phase 2πN (dérive linéaire en temps, aucune erreur de troncature). Remplace TOL-16/17 pour le niveau analytique (TOL-16/17 restent les tolérances de l'intégrateur N-corps) |
