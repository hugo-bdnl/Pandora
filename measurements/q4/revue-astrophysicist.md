# Revue astrophysicist du rapport REBOUND du lot Q4 (CA-24, ENF-15, `TOL-20`)

Date : 2026-11-18. Relecteur : astrophysicist. Revue en lecture seule : aucun fichier du dépôt n'est modifié, à part celui-ci.

**Verdict : CA-24 : relu, conforme.**

Cette revue consigne au bon endroit la relecture faite le 2026-11-13, déjà inscrite dans `docs/physics/validation.md`
§ « Relecture du lot Q4 ». Absente de `measurements/q4/`, elle n'avait pas été vue par la recette Q2
(`measurements/q2/README.md`, E6). Les nombres clés ont été recalculés ce jour à partir des fichiers bruts.

## Fichiers relus

Tous au commit `e8b2db6`, celui qui a versé les mesures Q4. Les mesures elles-mêmes ont été produites au commit `df5de2d`,
qui figure dans les en-têtes des fichiers bruts.

- `measurements/q4/README.md` (§ CA-24)
- `measurements/q4/rebound-results.txt` (sortie brute de l'oracle, REBOUND 5.2.2)
- `measurements/q4/pandora-side-raw.txt` (lignes `Q4R` : états de départ et états de Pandora à + 1 an et + 100 ans)
- `tools/oracle/q4_rebound.py` (script de l'oracle)
- `docs/physics/tolerances.md` (`TOL-20`), `docs/physics/validation.md` (§ Oracle REBOUND), `docs/physics/modele-dynamique.md` (§ 1PN)
- `docs/00-cadrage/exigences.md` (ENF-15), `docs/specs/003-e1.1-systeme-solaire-natif.md` (CA-24)

## Contrôles

| Contrôle | Constat | Résultat |
|---|---|---|
| Mêmes conditions initiales | REBOUND relit les états `Q4R init` imprimés par Pandora (`repr` f64 exacte). Les états initiaux des cas `newton` et `1pn` sont identiques bit à bit (recalculé). Pour Kepler, \|r\| = 1,497 × 10¹⁰ m = a(1 − e) et \|v\| = 1,298 × 10⁵ m/s = vitesse au périastre, avec a = 1 au, e = 0,9 et GM☉ de DE440. | OK |
| Unités et repère | SI, G = 1 et « masse » = GM, donc accélération GM_j r/r³ sans aucune conversion. ICRF barycentrique, aucun `move_to_com`, temps en secondes TDB, horizons en années juliennes (31 557 600 s). | OK |
| Réglages de l'intégrateur | IAS15, ε = 10⁻⁹, PRS23, lus dans l'installation et imprimés dans `rebound-results.txt`. Ce sont les réglages de Pandora. | OK |
| Formule 1PN de l'oracle | `da = μ0/(c² r³)[(4μ0/r − v²) r + 4(r·v) v]` en héliocentrique, avec une réaction `−Σ(μ_i/μ0) da_i`. C'est la formule de `modele-dynamique.md` (IERS TN 36, éq. 10.12, β = γ = 1), réécrite en Python indépendamment du code Rust. `force_is_velocity_dependent = 1` est bien positionné. | OK |
| Métrique | max sur les corps de \|r_Pandora − r_REBOUND\|, aux instants exacts T0 + 1 an et T0 + 100 ans : c'est la définition de `TOL-20`. | OK |
| Résultat contre `TOL-20` | Rapports écart/seuil : 1,6 × 10⁻³, 1,5 × 10⁻³ et 3,0 × 10⁻³ à + 1 an (seuil 1 m) ; 1,5 × 10⁻³, 5,0 × 10⁻³ et 1,2 × 10⁻³ à + 100 ans (seuil 1 km). Pire rapport : 5,0 × 10⁻³ (1PN, Lune), soit une marge de 200. | TENU |
| 5,0 m de la Lune (1PN, + 100 ans) | Test de proportionnalité, recalculé ce jour à partir de `pandora-side-raw.txt`. L'effet 1PN sur le vecteur Terre–Lune vaut 89,8 m à + 1 an et 9,73 km à + 100 ans, soit × 108. Un défaut de formule croîtrait comme l'effet, donc donnerait au plus 0,16 m à + 100 ans. L'écart observé croît × 3 400 (Newton : × 924), ce qui est la signature de l'arrondi de la phase lunaire, pas celle de la formule. Mercure : 0,75 m d'écart pour un effet de 6,28 × 10³ km, soit un rapport de 1,2 × 10⁻⁷. | Pas d'écart de formule |

## Constats

**Bloquant** : aucun.

**Majeur** : aucun.

**Mineurs** (aucun ne change le verdict) :

1. **Traçabilité.** `measurements/q4/README.md` affiche encore « TENU (relecture en attente) », alors que la relecture
   existe depuis le 2026-11-13 dans `validation.md`. C'est la cause du constat E6 de la recette Q2.
   Correction : remplacer la mention par un renvoi vers ce fichier.
2. **Variation interne de l'oracle avec ε non mesurée au lot Q4.** La valeur « ~1 m à 100 ans » de `TOL-20` vient du banc
   du 2026-10-11. Le README le dit et ne présente pas comme démontré que les écarts sont de l'arrondi. Le test de
   proportionnalité tranche sans cette mesure pour la question de la formule. Ce n'est pas exigé par `TOL-20`.
3. **Séquences de pas différentes après + 1 an.** REBOUND s'arrête exactement à + 1 an (`exact_finish_time`) puis
   repart ; Pandora interpole sans s'arrêter. Les deux séquences de pas divergent donc après + 1 an. La perturbation est
   au niveau de l'arrondi et de la troncature, et elle est déjà incluse dans les 1,5 à 5,0 m mesurés : la comparaison
   en devient un peu prudente, pas fausse.
4. **Résolution à + 1 an.** Pour les corps lointains, les écarts sont au plancher f64. Uranus et Pluton sont à
   4,8828 × 10⁻⁴ m, soit exactement 1 ulp (2⁻¹¹ m) pour des coordonnées de l'ordre de 10¹² m. Pluton est à 0 en 1PN. La
   résolution reste 2 000 fois sous le seuil de 1 m, donc la mesure est utilisable.
5. **Un seul T0 et une seule orientation de Kepler.** Cela suffit pour `TOL-20`, qui teste l'équivalence du code et
   non la précision du modèle : celle-ci relève de CA-21. Il ne faut pas en conclure davantage.
6. **Copie dans `docs/specs/`.** `validation.md` demande un rapport « par release dans `docs/specs/` ». ENF-15 n'exige
   qu'un rapport « archivé par étape », ce que fait `measurements/q4/`. La copie reste une tâche du qa-engineer pour la
   release, sans effet sur CA-24.

## Portée de la conclusion

`TOL-20` établit que Pandora intègre le **même modèle** que l'oracle à ≤ 5 m sur 100 ans (indépendance d'implémentation,
modèle commun). Il ne dit rien de l'écart à la réalité : Lune sans J2 ni marées, absence des termes EIH complets. Cet
écart est couvert par CA-21 (`TOL-01` à `TOL-06`). Le README ne va pas au-delà.
