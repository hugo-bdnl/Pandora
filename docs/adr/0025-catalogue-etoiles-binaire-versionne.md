# ADR-0025 : Catalogue d'étoiles en binaire versionné, généré par `tools/data/`

- Statut : Accepté (D78, 2026-11-15)
- Décideurs : owner (Hugo), solution-architect ; consultés : astrophysicist (contenu, `catalogue-etoiles.md`), render-dev (R3)

## Contexte
EF-43 et CA-63 demandent le ciel réel : Gaia DR3 à G ≤ 10, plus un complément Hipparcos pour les étoiles trop brillantes
pour Gaia (K6). Cela fait environ 5,0 × 10⁵ étoiles (`docs/physics/catalogue-etoiles.md` § 3 et § 4). La licence Gaia est
acceptée (D31). ADR-0004 met les données initiales en JSON versionné. ADR-0019 met les masses-tests en binaire f64
hors git, avec un échantillon versionné. Aucun des deux ne traite les étoiles.

Contraintes :
- Q2 fait sa recette sur un clone propre.
- CA-75 : l'application fonctionne sans réseau.
- ENF-03 : temps de démarrage.
- ENF-12 : une source par entrée.
- D7 : les étoiles n'entrent pas dans l'état simulé, donc pas dans `state_hash`.
- GitHub avertit au-dessus de 50 Mio par fichier et recommande un dépôt de moins de 1 Go (page citée par ADR-0019).

Gaia DR3 est figé. Gaia DR4 sort le 2 décembre 2026 (annonce ESA du 7 mai 2026, https://www.cosmos.esa.int/web/gaia/news).
L'archive sera fermée quelques jours ouvrés juste avant cette date.

## Options considérées
| Option | Pour | Contre | Sources |
|---|---|---|---|
| **A. Binaire LE versionné** (`data/stars/stars.bin`, environ 28 Mo, plus `stars.json` de provenance) | Le clone propre a le ciel complet, sans réseau ; chargement sans analyse de texte ; même en-tête et même contrôle SHA-256 qu'ADR-0019 | Environ 28 Mo d'historique à chaque régénération (rare : DR3 est figé ; DR4 demandera une nouvelle décision) ; fichier illisible en revue (outil `dump`) | Comptes de `catalogue-etoiles.md` § 3 ; ADR-0019 |
| B. Binaire hors git, échantillon versionné (modèle ADR-0019) | Historique git inchangé | Le clone propre n'affiche que l'échantillon : CA-63 échoue en Q2 sans une extraction réseau préalable (requêtes TAP, durée **NON VÉRIFIÉE**, de l'ordre des minutes) ; un repli de plus à afficher | ADR-0019 |
| C. CSV versionné (`stars.csv`, le nom écrit dans la spec) | Lisible, diff possible | Environ 45 à 60 Mo (estimation), proche du seuil de 50 Mio ; analyse de 5 × 10⁵ lignes au démarrage ; aller-retour texte des f64 à prouver | idem |

## Décision
**Option A.**

1. **Génération** : `python tools/data/cli.py stars`, en Python standard, avec réseau au build seulement.
   - Sources : requêtes ADQL asynchrones sur l'archive Gaia (`gaiadr3.gaia_source`, `gaiadr3.hipparcos2_best_neighbour`) et sur TAPVizieR (`I/239/hip_main`).
   - Les réponses brutes vont dans `/.cache/stars/`, que git ignore déjà (`/.cache/`).
   - Règles de fusion, magnitudes V, distances et époques : `catalogue-etoiles.md` § 3 à § 5.
   - Même cache, mêmes octets (testé).
2. **En-tête** : 128 octets, little-endian.
   - Octets 0 à 7 : magie `PANDSTAR`.
   - Octets 8 à 11 : version `u32` = 1.
   - Octets 12 à 15 : ordre des octets `0x01020304`.
   - Octets 16 à 19 : nombre d'étoiles `u32`.
   - Octets 20 à 23 : version de recette `u32`.
   - Octets 24 à 31 : époque `f64`, en s TDB depuis J2000. Elle doit valoir `STAR_EPOCH_TDB_S`.
   - Octets 32 à 63 : SHA-256 de tout ce qui suit l'octet 127.
   - Octets 64 à 67 : G limite `f32`.
   - Octets 68 à 71 : nombre d'étoiles Gaia `u32`.
   - Octets 72 à 75 : nombre d'étoiles Hipparcos `u32`.
   - Octets 76 à 127 : zéros.
3. **Enregistrement** : 56 octets par étoile.
   - Octets 0 à 7 : `gaia_dr3_id u64` (0 = aucun).
   - Octets 8 à 11 : `hip_id u32` (0 = aucun).
   - Octet 12 : catalogue `u8`, qui donne le `SourceId` (1 pour `gaia-dr3`, 2 pour `hipparcos-1997`).
   - Octet 13 : drapeaux `u8` (couleur absente, couleur hors domaine, distance estimée, mouvement propre absent).
   - Octet 14 : type de couleur `u8` (0 aucune, 1 BP − RP, 2 B − V).
   - Octet 15 : réservé.
   - Octets 16 à 31 : `ra_rad`, `dec_rad` en `f64`, ICRS à J2016,0.
   - Octets 32 à 39 : `pm_ra_cosdec`, `pm_dec` en mas/an julien, `f32`.
   - Octets 40 à 43 : `distance_pc f32`.
   - Octets 44 à 47 : `v_mag f32`.
   - Octets 48 à 51 : `g_mag f32` (NaN = absente).
   - Octets 52 à 55 : indice de couleur `f32` (NaN = absent).
   - **Tri** : par `v_mag` croissante, puis par catalogue, puis par identifiant. `StarId` = rang + 1. Les N premières étoiles sont donc les N plus brillantes, ce qui permet de couper à la lecture (levier de performance) sans régénérer le fichier.
4. **`stars.json`** (versionné) : texte des requêtes, URL, date UTC de chaque requête, comptes de chaque étape de fusion, version de recette, SHA-256 de `stars.bin`. Le chargeur refuse un `stars.bin` dont l'empreinte diffère de `stars.json` et de l'en-tête.
5. **Chargeur** (`pandora_data::stars::load`) :
   - lecture par `from_le_bytes`, sans `unsafe` ;
   - refus d'une valeur non finie (sauf les NaN prévus), d'un tri faux, d'un catalogue inconnu ou d'une clé absente de `data/sources.json` (ENF-12).
   - Fichier absent ou invalide : erreur de démarrage du produit. Il n'y a pas de repli : le fichier est versionné.
6. **Hors `state_hash`, hors `InitialConditions.digests`** : les étoiles ne changent pas la simulation (D7). Un scénario reste donc valide si le catalogue change.
7. **Fichier de référence commun** `crates/data/tests/fixtures/stars-reference.bin`, d'une dizaine d'étoiles, écrit par Python et relu par Rust (parité du format, comme ADR-0019).

## Conséquences
- Plus facile :
  - le produit et la recette ont le ciel sans réseau, dès le clone ;
  - le niveau de détail se règle à la lecture (préfixe trié) ;
  - le format est aligné sur ADR-0019 (outillage de revue `dump` partagé).
- Plus difficile : chaque régénération ajoute environ 28 Mo à l'historique. Passer à Gaia DR4 (époque différente, contenu différent) demandera une décision et un nouvel en-tête (l'époque est vérifiée).
- Risques :
  - extraction impossible pendant la fermeture de l'archive avant DR4 (repli : miroir VizieR de Gaia DR3, `I/355`, limites **NON VÉRIFIÉES**) ;
  - taille réelle au-dessus de l'estimation (le build consigne les comptes ; au-delà de 45 Mo, revenir ici) ;
  - un `StarId` change si le catalogue est régénéré. Il ne doit pas servir de clé durable dans un scénario : point de revue du lot de sélection des étoiles.

## Amendement du 2026-11-15 : source de lecture d'Hipparcos (livraison de R3a, commit `e0317b1`)

- **Écart au point 1.** Hipparcos 1997 n'est pas lu sur TAPVizieR (`I/239/hip_main`) mais dans la copie
  `public.hipparcos` de l'**archive Gaia de l'ESA** (`https://gea.esac.esa.int/tap-server/tap`, même service que Gaia DR3).
- **Pourquoi.** TAPVizieR (`https://tapvizier.cds.unistra.fr/TAPVizieR/tap`) n'a pas répondu le 2026-11-15 (connexion
  expirée), alors que l'extraction devait se faire avant la fermeture de l'archive Gaia qui précède DR4 (O4 du plan R3 :
  avant le 2026-11-24). La copie ESA est le même catalogue (ESA SP-1200) : mêmes comptes que `I/239/hip_main`
  (118 218 entrées, 108 003 de V ≤ 10, `catalogue-etoiles.md` § 4). Requête, date et note : `data/stars/stars.json`,
  entrée `hipparcos-1997` ; citation mise à jour dans `data/sources.json` (id 4). Licence et crédit inchangés
  (CC BY-NC 3.0 IGO, « Credit: ESA »).
- **Autres écarts constatés au point 1.** La table `gaiadr3.hipparcos2_best_neighbour` n'est pas interrogée : la fusion
  est positionnelle (rayon 3″, tolérance 1 mag, `stars.json` § `fusion_rules`). La requête Gaia ne demande pas
  `teff_gspphot` : la couleur vient de la table de Pecaut & Mamajek pour les deux catalogues (`catalogue-etoiles.md`
  § 6.1, amendement A-2).
- **Livré.** 482 408 étoiles (479 830 Gaia, 2 578 Hipparcos), `stars.bin` de 27 014 976 octets (sous les 45 Mo du
  point de retour), recette 2.
- **Conséquence.** Une régénération future peut revenir à TAPVizieR sans changer le format : seule la provenance de
  `stars.json` change. Le repli du risque « fermeture de l'archive » (miroir VizieR de Gaia, `I/355`) dépend, lui, de
  TAPVizieR : il n'est pas plus sûr que la source Hipparcos d'origine.
