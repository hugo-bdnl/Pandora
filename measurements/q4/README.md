# Lot Q4 : banc physique long (CA-21, CA-22, CA-24)

Date : 2026-11-13. Machine : AMD Ryzen 5 5500 (6 coeurs, 12 fils), 15,9 Go, Windows 11 Pro 10.0.26300, rustc 1.99.0.
Commit des mesures : `df5de2d` (parent `a37a307` ; aucun fichier de `crates/*/src/` ni de `docs/physics/` modifié).
Les seuils sont ceux de `docs/physics/tolerances.md`, colonne « Seuil », statut P (provisoire) ; ils n'ont pas été touchés.

## Verdicts

| Critère | Verdict | Résumé |
|---|---|---|
| CA-21 (ENF-06, `TOL-01` à `TOL-06`) | **TENU sur le périmètre mesurable, PARTIEL** | Toutes les cellules mesurées sont sous le seuil (rapport écart/seuil ≤ 0,39). **Non mesurés** : + 100 ans à T0 = 2026-01-01 et 2076-01-01, + 10 ans à T0 = 2076-01-01 : la plage de `data/ephemeris` s'arrête au 2076-12-31 (voir § CA-21, lacunes). |
| CA-22 (a) (ENF-07, `TOL-10` à `TOL-13`) | **TENU** | Pire rapport écart/seuil 8,1 × 10⁻⁴ (`TOL-10`, 8,1 × 10⁻¹⁶ contre 10⁻¹² ; corrigé à la relecture, valeur du tableau détaillé). |
| CA-22 (b) (`TOL-14`) | **TENU** | Pire 2,49 × 10⁻⁹ contre 10⁻⁸ (marge 4,0), T0 = 1976-01-01. |
| CA-22, CI (`TOL-15`) | **TENU** | 6,5 × 10⁻¹⁶ et 1,6 × 10⁻¹⁶ contre 10⁻¹³ (test déjà dans la barrière). |
| CA-24 (ENF-15, `TOL-20`) | **TENU**, relu (astrophysicist, `revue-astrophysicist.md`) | Pire écart Pandora - REBOUND : 1,6 mm à + 1 an (seuil 1 m), 5,0 m à + 100 ans (seuil 1 km). REBOUND 5.2.2, roue précompilée, hors dépôt. |

La relecture par l'astrophysicist (spec 003 § 6.1, lot Q4 « astrophysicist relit ») n'est **pas** faite : le verdict
CA-24 : mesuré et relu (2026-11-13, revérifié le 2026-11-18 : `revue-astrophysicist.md`) ; à l'origine « mesuré, relecture en attente » (voir la liste de relecture prioritaire en fin de fichier).

## Fichiers

| Fichier | Contenu |
|---|---|
| `horizons-raw.txt` | Sortie brute du test `q4_horizons_long` (une ligne `Q4H` par corps et par nœud de grille) |
| `horizons-tables.md` | Tableaux produits par `tools/q4report` à partir du fichier brut (pire corps par T0 et horizon, puis tous les corps) |
| `conservation-2026-raw.txt` | Sortie brute du test existant `conservation.rs` (T0 = 2026-01-01) |
| `conservation-other-t0-raw.txt` | Sortie brute du test `q4_conservation_other_t0` (T0 = 1976-01-01 et 2076-01-01) |
| `pandora-side-raw.txt` | États de départ et états à + 1 an et + 100 ans de Pandora (lignes `Q4R`), entrée du script REBOUND local |
| `rebound-results.txt` | Sortie brute du script REBOUND local (versions, réglages, écarts par corps) |

Le script REBOUND est `tools/oracle/q4_rebound.py` (D71 : scripts important REBOUND admis dans `tools/oracle/` seulement ;
`validation.md` § Oracle REBOUND). Il a produit `rebound-results.txt` ; réglages, formule et commande au § CA-24.

## Commandes (depuis la racine, `export CARGO_BUILD_JOBS=6`, une commande cargo à la fois)

```text
cargo nextest run -p pandora-sim --locked --release --run-ignored ignored-only --no-capture -E "test(q4_horizons_long)"
cargo nextest run -p pandora-sim --locked --release --run-ignored ignored-only --no-capture -E "test(q4_conservation_other_t0)"
cargo nextest run -p pandora-sim --locked --release --run-ignored ignored-only --no-capture -E "test(q4_rebound_pandora_side)"
cargo nextest run -p pandora-sim --locked --release --no-capture -E "binary(conservation)"
cd tools && python -m q4report.horizons ../measurements/q4/horizons-raw.txt     # tableaux
```

Durées (nextest, test seul, machine non mise au repos) : `q4_horizons_long` 2,9 s ; `q4_conservation_other_t0` 4,4 s ;
`q4_rebound_pandora_side` 2,4 s ; `conservation` (3 tests) 2,6 s. Les bancs sont courts parce que IAS15 fait ~290 pas par
an simulé (100 ans en ~1 s) : aucune raison de les exclure de la CI en `--release`, mais ils restent `#[ignore]` dans le
profil de développement (lent hors `--release`).

## CA-21 : Horizons à + 1, + 10, + 100 ans

Configuration : Newton + 1PN du Soleil (avec réaction), 14 corps de la scène r1, GM de `r1-massive.json` (DE440), IAS15
ε = 10⁻⁹. **État de départ et référence : `data/ephemeris/AAAA.json`** (Horizons, ICRF, barycentre du système solaire,
une requête unique 1976–2076 par corps, source DE441 / JPL#48, #74, #36 ; en-tête de chaque fichier). Rien n'est produit
par le simulateur. Le test lit les fichiers du dépôt ; aucune donnée n'a été téléchargée.

Écarts au protocole de `validation.md`, tous déclarés dans l'en-tête du test :

1. **Grille quotidienne** : T0 + 365,25 j et + 3652,5 j tombent entre deux nœuds. Chaque horizon est mesuré aux deux
   nœuds entiers qui l'encadrent (365 et 366 j ; 3652 et 3653 j) et le pire des deux est retenu ; + 100 ans = 36 525 j
   exactement (un seul nœud). Biais de lecture au plus 0,5 j de croissance d'erreur (0,014 % de la durée à 10 ans). La
   fixture existante `horizons.rs` mesure T0 = 2026 à 365,25 j exactement (+ 1 an).
2. **Plage des données** : `data/ephemeris` couvre 1976-01-01 à 2076-12-31. T0 = 1976-01-01 et 1976-07-01 (ajouté, pour
   un second tirage) portent 1, 10 et 100 ans ; T0 = 2026-01-01 porte 1 et 10 ans (+ 50 ans en information, sans seuil) ;
   T0 = 2076-01-01 ne porte que 365 j.
3. **Référence des petits corps** : la requête unique commençant en 1976 donne un biais ≤ 0,3 km contre une requête
   directe (`validation.md`, « Étendue de la requête ») ; Cérès à + 1 an est mesurée à 0,20 km pour un seuil de 3 km, donc
   aucun ajout au seuil `TOL-05` n'est nécessaire.

### Tableau par T0 et horizon (pire corps = plus grand rapport écart / seuil)

| T0 | Horizon | Pire corps | TOL | Écart (km) | Seuil (km) | Rapport | Verdict |
|---|---|---|---|---|---|---|---|
| 1976-01-01 | + 1 an | Lune | `TOL-04` | 18,77 | 60 | 0,313 | TENU |
| 1976-01-01 | + 10 ans | Vesta | `TOL-05` | 17,67 | 60 | 0,295 | TENU |
| 1976-01-01 | + 100 ans | Lune | `TOL-04` | 1 518 | 5 000 | 0,304 | TENU |
| 1976-07-01 | + 1 an | Lune | `TOL-04` | 23,26 | 60 | 0,388 | TENU |
| 1976-07-01 | + 10 ans | Lune | `TOL-04` | 204,4 | 600 | 0,341 | TENU |
| 1976-07-01 | + 100 ans | Lune | `TOL-04` | 1 909 | 5 000 | 0,382 | TENU |
| 2026-01-01 | + 1 an | Lune | `TOL-04` | 13,47 | 60 | 0,225 | TENU |
| 2026-01-01 | + 10 ans | Lune | `TOL-04` | 173,2 | 600 | 0,289 | TENU |
| 2026-01-01 | + 100 ans | | | | | | **NON MESURÉ** (2126, hors plage) |
| 2076-01-01 | + 1 an (365 j) | Lune | `TOL-04` | 20,51 | 60 | 0,342 | TENU |
| 2076-01-01 | + 10 ans, + 100 ans | | | | | | **NON MESURÉ** (hors plage) |

Le tableau par corps (14 corps × T0 × horizon, écart et seuil) est dans `horizons-tables.md`. Pires rapports par
famille de seuils, tous T0 mesurés confondus (lecture de `horizons-raw.txt`) : voir `horizons-tables.md`.

Comparaison au banc préliminaire du 2026-10-11 (`validation.md`, max des deux T0 testés, REBOUND) : Lune 19 / 173 / 1 640
km ; Pandora : 18,8 / 204 / 1 909 km (T0 1976-07-01 ajouté, plus grand que les deux T0 du préliminaire). Pas de
désaccord de nature : les écarts viennent des mêmes causes de modèle (Lune sans J2 ni marées, objets absents).

### Lacunes de CA-21 (à décider, rien n'est exécuté)

Le critère exige + 100 ans « à chaque T0 du banc » (1976, 2026, 2076). La plage de `data/ephemeris` ne permet que T0 ∈
[1976-01-01 ; 1976-12-30]. Options pour couvrir 2026 + 100 ans = 2126 et 2076 + 100 ans = 2176 :
(A) extraire d'Horizons 2077–2176 (une requête unique par corps, recette de `validation.md`) : nécessite un
téléchargement, donc l'accord de l'owner, et un nouveau fichier de données (taille ≈ 24 Mo par siècle en binaire) ;
(B) intégrer en arrière depuis 2076 (T0 = 2076-12-30 vers 1976) : `Ias15` ne sait pas aller en arrière pour les
corps massifs (aucun pas négatif dans `crates/sim/src`), donc modification de `sim` ; (C) déclarer CA-21 satisfait sur
T0 ∈ {1976} pour + 100 ans et amender le critère (décision de l'astrophysicist / de l'orchestrateur).

## CA-22 : conservation sur 100 ans

Échantillon tous les 0,1 an (1000 points) à l'instant d'intégration réel, invariants calculés côté test (sommes de
Neumaier, GM de la scène, G se simplifie) : `max |ΔE/E₀|`, `max |ΔL|/|L₀|`, `|ΔP|/Σ|μ v|`, écart du barycentre au mouvement
uniforme. Sorties : `conservation-2026-raw.txt`, `conservation-other-t0-raw.txt`.

### (a) 1PN désactivé (Newton pur), 100 ans

| T0 | `TOL-10` ΔE/E₀ (seuil 1e-12) | `TOL-11` ΔL/L₀ (1e-12) | `TOL-12` ΔP/Σ\|μv\| (1e-14) | `TOL-13` barycentre (1 m) | Verdict |
|---|---|---|---|---|---|
| 1976-01-01 | 8,122e-16 | 1,571e-16 | 1,364e-16 | 4,193e-6 m | TENU |
| 2026-01-01 | 6,498e-16 | 1,589e-16 | 1,659e-16 | 4,266e-6 m | TENU |
| 2076-01-01 | 8,122e-16 | 2,757e-16 | 1,685e-16 | 3,944e-6 m | TENU |

Pire rapport : `TOL-10` 8,1 × 10⁻⁴, `TOL-11` 2,8 × 10⁻⁴, `TOL-12` 1,7 × 10⁻², `TOL-13` 4,3 × 10⁻⁶. Marges : 1,2 × 10³ à
2,3 × 10⁵ (la plus faible : `TOL-12`, facteur 59).

Observation (qualité de la mesure, pas un défaut) : `TOL-10` prend deux valeurs, 6,498e-16 et 8,122e-16, soit 4 et 5 fois
1,6245e-16 (de l'ordre de l'ulp relatif de E₀ ; l'identité avec l'ulp n'a pas été vérifiée), identiques à des T0
différents ; la valeur à 10 ans (`TOL-15`) est égale à celle à 100 ans. La mesure est donc quantifiée au plancher
d'arrondi du calcul de E côté test : aucune dérive séculaire n'est résolue sur 100 ans.

### (b) 1PN activé, 100 ans

| T0 | `TOL-14` ΔE/E₀ (seuil 1e-8) | ΔL/L₀ (information) | ΔP/Σ\|μv\| (info) | Barycentre (info) | Verdict |
|---|---|---|---|---|---|
| 1976-01-01 | 2,488e-9 | 5,618e-10 | 1,624e-16 | 5,618e-6 m | TENU (rapport 0,25, marge 4,0) |
| 2026-01-01 | 1,563e-9 | non imprimé | non imprimé | non imprimé | TENU (rapport 0,16, marge 6,4) |
| 2076-01-01 | 2,288e-9 | 5,498e-10 | 1,489e-16 | 4,219e-6 m | TENU (rapport 0,23, marge 4,4) |

Aucun seuil n'existe pour ΔL, ΔP, barycentre avec 1PN (`validation.md` ne l'exige que pour l'énergie newtonienne).
La quantité de mouvement est conservée à 10⁻¹⁶ avec 1PN (la réaction sur le Soleil la préserve, comme annoncé dans
`modele-dynamique.md`). Valeur de `TOL-14` consignée dans `tolerances.md` : 2,1 × 10⁻⁹ (oracle REBOUND, 2026-10-11) ; ici 1,56 × 10⁻⁹ (Pandora, T0 2026).

### CI (`TOL-15`), Newton pur, 10 ans, T0 = 2026-01-01

`max |ΔE/E₀|` 6,498e-16 et `max |ΔL|/|L₀|` 1,589e-16 contre 1e-13 : TENU (marges 154 et 629). Test déjà dans la barrière.

## CA-24 : oracle REBOUND (ENF-15, `TOL-20`)

**Verdict : TENU, relecture de l'astrophysicist en attente.** Oracle : REBOUND **5.2.2** (build Oct 5 2026), installé par
`pip install --only-binary=:all: rebound` (roue précompilée Windows, aucune compilation) dans un environnement virtuel du
dossier temporaire ; IAS15, ε = 10⁻⁹, `adaptive_mode` = PRS23 (relus dans l'installation). Le script `q4_rebound.py`
est archivé dans `tools/oracle/` (D71) ; sa description complète (réglages, formule 1PN, commande) est aussi en en-tête de
`rebound-results.txt`. Mêmes états de départ et mêmes GM que Pandora : Pandora imprime ses états de départ (`Q4R init`) et
REBOUND les relit (SI, G = 1, « masse » = GM, aucune conversion). Départ : scène r1, T0 = 2026-01-01 (Newton, 1PN) ;
Kepler : e = 0,9, a = 1 au, périastre, GM Soleil + sonde de GM 1, plan de `kepler.rs`. Écart = max sur les corps de
`|r_Pandora − r_REBOUND|`, aux instants exacts T0 + 1 et + 100 années juliennes (sortie dense de Pandora ; REBOUND
`exact_finish_time`).

| Configuration (`validation.md` § Oracle) | Horizon | Écart max (m) | Pire corps | Seuil `TOL-20` | Rapport | Verdict |
|---|---|---|---|---|---|---|
| (a) 14 corps, Newton | + 1 an | 1,604e-3 | Lune | 1 m | 1,6e-3 | TENU |
| (a) 14 corps, Newton | + 100 ans | 1,482 | Lune | 1 000 m | 1,5e-3 | TENU |
| (b) 14 corps, Newton + 1PN | + 1 an | 1,474e-3 | Lune | 1 m | 1,5e-3 | TENU |
| (b) 14 corps, Newton + 1PN | + 100 ans | 5,013 | Lune | 1 000 m | 5,0e-3 | TENU |
| (c) Kepler e = 0,9 (sonde) | + 1 an | 3,048e-3 | sonde | 1 m | 3,0e-3 | TENU |
| (c) Kepler e = 0,9 (sonde) | + 100 ans | 1,160 | sonde | 1 000 m | 1,2e-3 | TENU |

Durées REBOUND : Newton et Kepler < 2 s ; 1PN 760 s pour 100 ans (callback Python), 47 s pour 1 an.

Sorties : `rebound-results.txt` (écart par corps). Ces écarts sont de l'ordre de la variation interne de l'oracle avec ε
(~1 m à 100 ans, `tolerances.md` `TOL-20`) : à + 100 ans, Newton (1,5 m) et Kepler (1,2 m) sont au niveau de cette
variation, donc de l'ordre du bruit d'arrondi chaotique du choix du pas ; ce n'est pas démontré ici (variation de ε non
mesurée dans Q4).

Réserves :

- Le script 1PN a été exécuté sur les lignes `Q4R` de la première exécution du test `q4_rebound_pandora_side`
  (arbre non commité) ; la seconde exécution, au commit `df5de2d`, donne des lignes `Q4R` **identiques** (comparées avec
  `diff`, aucune différence), qui sont celles archivées dans `pandora-side-raw.txt`.
- Un seul T0 (2026-01-01) et une seule orientation de Kepler : pas de balayage. Le cas 1PN à + 100 ans (5,0 m) est 3,4 fois
  celui de Newton (1,5 m) : même ordre, mais c'est le seul écart qui s'écarte de la variation interne annoncée (~1 m).
- La roue REBOUND utilisée est la 5.2.2, comme l'oracle de 2026-10-11.
- Le rapport est archivé ici ; `validation.md` demande un rapport « par release dans `docs/specs/` (qa-engineer) » : à
  recopier au moment de la release (non fait : `docs/specs/` n'est pas dans le périmètre demandé).

## Points ouverts de `docs/SUIVIS.md` (lignes « Physique » et « astrophysicist »)

| Point | Traité par Q4 ? |
|---|---|
| « banc ENF-06 » (ligne Physique) | **Oui**, sous réserve des lacunes de CA-21 ci-dessus |
| O-3 (coût après un Soleil lourd ; `evenements-corps-massifs.md`) et O-3 (masse estimée, `masses-tests-donnees.md`) | Non : Q4 ne touche ni événements ni masses-tests |
| O-5 (rendu sans Soleil ; rencontres de Jupiter à plus de 0,05 au) | Non |
| `TOL-39` (b) sur l'écart brut ; `is_signalled` ; écart 137052 ; 2P `K273/26` | Non (masses-tests) |
| astrophysicist : Lune × 300, règle `dt_max` près d'une paire lourde | Non |
| astrophysicist : `TOL-37` « NON VÉRIFIÉ » (protocole et script absents du dépôt, 2,2 mm / 1,3 mm) | Non (hors Q4) ; toujours ouvert |

## À relire en priorité (astrophysicist)

1. **1PN à + 100 ans : 5,0 m** (Newton 1,5 m ; Kepler 1,2 m), seul écart à 3,4 fois la variation interne de l'oracle.
   Vérifier que ce n'est pas la formule (réaction sur le Soleil, vitesse héliocentrique) ni le traitement d'une force
   dépendant de la vitesse par REBOUND (prédicteur) ; une variation de ε de l'oracle sur ce cas trancherait.
2. **Définition de l'oracle** : G = 1 avec « masse » = GM en unités SI, formule 1PN réécrite en Python à partir de
   `modele-dynamique.md` (non partagée avec le code Rust : indépendance réelle de l'implémentation, pas du modèle).
3. **CA-21, lacune de plage** (voir ci-dessus) : décider entre extraction 2077–2176, intégration arrière, ou amendement du critère.
4. **Seuils P** : tous les rapports écart / seuil de CA-21 sont entre 0,2 et 0,4 (le Lune domine) ; les seuils
   `TOL-01` à `TOL-06` « valeurs mesurées × ~3 » sont donc cohérents avec les mesures natives. Aucune révision proposée.
5. Lune : 1,5 à 1,9 × 10³ km à + 100 ans, cause de modèle déjà identifiée (pas de J2 terrestre ni de marées).

## Questions ouvertes

- CA-21 : option (A), (B) ou (C) pour + 100 ans à T0 = 2026 et 2076 ?
- Résolue par la décision D71 (owner, 2026-11-13) : les scripts qui importent REBOUND sans en contenir le code sont admis
  dans `tools/oracle/` (en-tête SPDX GPL-3.0-or-later, hors crates, hors bundle, jamais lancés par la CI). Fait :
  `make_p5b_fixture.py` déplacé de `crates/world/tests/fixtures/rebound/` vers `tools/oracle/` (la fixture figée
  `p5b_events.txt` reste en place) ; `q4_rebound.py` versé dans `tools/oracle/`.
- `TOL-37` reste « NON VÉRIFIÉ » (hors périmètre Q4).
