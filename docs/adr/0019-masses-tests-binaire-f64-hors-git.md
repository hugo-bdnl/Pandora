# ADR-0019 : États des masses-tests en binaire f64, générés hors git, échantillon versionné

- Statut : Accepté le 2026-10-28 (volume ≤ 117 Mo accepté par l'orchestrateur ; décision owner D47 du 2026-10-28 ; remplace en partie ADR-0004 pour les seuls états des masses-tests)
- Décideurs : owner (Hugo), solution-architect ; consultés : astrophysicist (précision), physics-dev (P2)

## Contexte
ADR-0004 (accepté) : données initiales en JSON versionné. D43 : époques des masses-tests (annuelles, 32 j pour les comètes,
fenêtres de rencontre), ≤ 86 Mo prévus à 48 o par état. P2 a mesuré ≈ 149 o par époque en JSON, soit ≈ 266 Mo pour les
10 000 objets ; l'extraction suit la recette en jambes avant/arrière (masses-tests-donnees.md § 3.6, 2 à 4 requêtes
Horizons par objet) ; la règle d'une requête unique (validation.md § Étendue de la requête) ne suffit pas pour elles.
Précision (astrophysicist) : f64 obligatoire (≤ 10 m et ≤ 6 × 10⁻⁷ m/s pour rester ≤ 1 % de `TOL-38` sur 183 j) ;
f32 absolu exclu (~28 km à 183 j) ; f32 relatif non justifié. Contraintes : CA-25 (fichiers par année chargés à la
demande, source et date d'extraction par objet), ADR-0012 (provenance), ENF-08 (déterminisme), D37 (dossier portable).
GitHub avertit au-delà de 50 Mio par fichier, bloque au-delà de 100 Mio et recommande un dépôt < 1 Go
(https://docs.github.com/en/repositories/working-with-files/managing-large-files/about-large-files-on-github, consulté le
2026-10-28) ; dépôt actuel 37 Mio compressé, éphémérides JSON 63 Mo versionnées.

## Options considérées
| Option | Pour | Contre | Sources |
|---|---|---|---|
| **A. Binaire f64 hors git (cache local), échantillon versionné** | ≤ 117 Mo livrés ; lecture sans analyse de texte ; f64 exact ; historique git inchangé à chaque régénération | Clone neuf sans le jeu complet (6 à 21 h de génération) ; binaire illisible en revue (outil `dump`) | D47 ; mesures P2 |
| B. Binaire f64 versionné (ou Git LFS) | Clone complet, aucun cache | +≈ 117 Mo d'historique par génération (régénération attendue : la recette § 3.6 est récente) ; LFS : quota gratuit **NON VÉRIFIÉ**, outil de plus | Doc GitHub ci-dessus |
| C. JSON hors git | Format P2 inchangé, lisible | ≈ 266 Mo livrés ; analyse JSON de ≈ 2,6 Mo par année au démarrage (ENF-03) ; aller-retour texte de f64 à prouver | Mesures P2 |
| D. JSON versionné (ADR-0004 tel quel) | Aucune décision nouvelle | ≈ 266 Mo par génération dans l'historique, dépôt > 1 Go après 3 générations ; 101 fichiers de ≈ 2,6 Mo à chaque régénération | idem |

## Décision
**Option A.** Les éphémérides des 14 corps massifs restent en JSON versionné (ADR-0004 inchangé pour elles).

1. **Emplacements.** Jeu complet généré par `tools/data/` dans `data/testmasses/full/` (`index.json` + `<année>.bin`),
   **ignoré par git** (`/data/testmasses/full/`) ; réponses Horizons brutes dans `/.cache/horizons/` (ignoré : reprise
   après interruption et audit). Versionnés : l'échantillon `data/testmasses/index.json` + `<année>.bin` (18 objets,
   même format, mêmes règles), la liste figée des 10 000 objets (entrée de la recette, § 2 de masses-tests-donnees.md,
   emplacement sous `tools/data/` au choix de physics-dev) et un manifeste `tools/data/manifests/testmasses-full.json`
   (version de recette, date de génération, SHA-256 de `index.json` et de chaque `.bin`) mis à jour à chaque génération.
   La génération écrit dans `full.tmp/` puis renomme en `full/` après vérification : jamais de jeu partiel nommé `full`.
2. **Fichier `<année>.bin`** (tout en little-endian, IEEE 754 binary64, lecture par `from_le_bytes`, sans `unsafe`) :

   | Octets | Champ | Règle |
   |---|---|---|
   | 0–7 | magie `PANDTMSY` (ASCII) | égalité |
   | 8–11 | version de format `u32` = 1 | égalité |
   | 12–15 | ordre des octets `u32` = `0x01020304` (écrit `04 03 02 01`) | égalité |
   | 16–19 | année `i32` | = nom du fichier |
   | 20–23 | nombre d'objets `u32` | = index |
   | 24–27 | nombre d'états `u32` | = somme de la table |
   | 28–31 | version de recette `u32` | = index |
   | 32–63 | SHA-256 de tout ce qui suit l'octet 127 | égalité |
   | 64–127 | réservé, zéros | égalité |
   | table | par objet, 16 o : `id u64`, `count u32` (≥ 1), `source u32` (`SourceId`) | ids strictement croissants, identiques à l'index, même `source` |
   | états | 56 o : `t_tdb_s`, `x, y, z` (m), `vx, vy, vz` (m/s), ICRF barycentrique, TDB | finis ; `t` à 00:00 TDB, strictement croissant par objet ; ordre de la table |

   Contenu d'une année : celui du § 3.2 (époque de l'année, époques de bord, fenêtres, `E_{Y±1}` imposées). Volume :
   ≤ 1,79 × 10⁶ états × 56 o + 101 × 10 000 × 16 o ≈ **≤ 117 Mo** (borne D43 recalculée avec le temps et la table ;
   ≈ 1,2 Mo par année chargée).
3. **Index JSON** (`index.json`, format actuel de `testmasses.rs` étendu) : provenance par objet (`horizons_source`,
   `extracted_utc`, `source`), drapeau non gravitationnel (en-tête Horizons, § 3.6), fenêtres, GM ; ajouts :
   `set` (`"full"` | `"sample"`), `recipe_version`, `horizons_api_version`, par objet l'époque de solution `E_sol`, et
   `files` (année → SHA-256 du `.bin`). Le chargeur refuse un `.bin` dont l'empreinte diffère de `files` (pas de mélange
   entre générations ni entre échantillon et jeu complet).
4. **Jeu complet absent : repli sur l'échantillon avec avertissement**, pas d'erreur. Seule l'absence de
   `full/index.json` déclenche le repli ; un jeu complet présent mais invalide (empreinte, schéma, année manquante) est
   une `DataError`, sans repli. Le jeu chargé est exposé (`Full` | `Sample`), journalisé et affiché (bandeau FR/EN).
   Raisons : un clone neuf ou un agent doit pouvoir lancer le produit sans 6 à 21 h d'extraction ; le produit livré ne
   peut pas être en repli (point 5) ; une erreur silencieuse est exclue des deux côtés. Les mesures officielles
   (ENF-01, ENF-03, CA-26) consignent le jeu et le harnais refuse `Sample`.
5. **Dossier portable.** `tools/package/make_portable.py` copie `data/` (dont `full/`) et **échoue** si `full/` manque
   ou ne correspond pas au manifeste versionné (empreintes, 10 000 objets, 101 années).
6. **Reproductibilité.** Conversion réponses brutes → `.bin` déterministe (même cache → mêmes SHA-256, testé). Une
   régénération à une autre date peut différer (solutions JPL mises à jour) : la date de requête par objet, `E_sol`,
   la version de recette et le manifeste versionné disent quelle génération est livrée.
7. **Coût de génération** : 2 à 4 requêtes par objet, ≈ 20 000 à 40 000 requêtes séquentielles ≤ 1/s ; à ≈ 1,1–1,9 s
   par requête (O-4 : 11 500 requêtes en 3,5 à 6 h), **≈ 6 à 21 h, NON VÉRIFIÉ** (à mesurer) ; fermeture § 3.4 : minutes.

## Conséquences
- Plus facile : dossier portable ≈ 150 Mo de moins qu'en JSON ; dépôt stable ; chargement d'une année sans analyse texte.
- Plus difficile : génération longue et réseau (reprise par cache obligatoire) ; revue des `.bin` par `dump` texte ;
  les tests `cargo nextest` lisent l'échantillon **explicitement** (jamais `full/`, présent ou non), un test vérifie
  que l'échantillon est un sous-ensemble bit à bit du jeu complet quand on lance la vérification de `tools/data/`.
- Risques : livrer un échantillon (bloqué par le point 5) ; dérive du format entre Python et Rust (fichier de
  référence commun testé des deux côtés) ; `InitialConditions.digests` porte les empreintes de `sources.json`, de
  `bodies.json`, des fichiers d'éphémérides lus (année de T0 et années des nœuds de départ de la dérivation des
  masses-tests), de l'index et du `.bin` de l'année de T0. Le monde les conserve (`World::data_digests`),
  `to_scenario` les exporte et `from_scenario` les compare chemin par chemin : un écart donne l'avertissement
  `DataDigestMismatch`, jamais un refus (ADR-0014 point 3). _(Amendé le 2026-11-13, lot P8, D65 : avant P8, ces
  empreintes n'étaient lues par aucun code.)_
- À l'acceptation : la ligne d'ADR-0004 dans `README.md` reçoit « remplacé en partie par ADR-0019 (états des
  masses-tests) ».
