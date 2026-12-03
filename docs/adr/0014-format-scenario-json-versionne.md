# ADR-0014 : Format de scénario — JSON versionné, types serde stricts, validation à la frontière

- Statut : Accepté (2026-10-21, décision owner D41 ; précise ADR-0005, ne le contredit pas ; révision 2 après revue adverse : M4, M10, m1 à m3)
- Décideurs : owner (Hugo), solution-architect ; à relire : physics-dev, qa-engineer

## Contexte
EF-31 : export d'un scénario (état initial, T0, événements, réglages, objets créés, graine et version des
générateurs), format versionné ; export → import → même durée : état final bit-identique (même machine, même
binaire). EF-32 : fichier invalide, version inconnue ou > 5 Mo refusé, état courant intact. ENF-19 : aucun code
exécuté, aucun blocage ; fuzz ≥ 10 min (CA-72). ENF-23 : version de générateur différente → avertissement, jamais
de substitution silencieuse. ADR-0005 a fixé : JSON, journal versionné, « état initial + journal ». `serde_json` est
déjà dans la pile (option `float_roundtrip`).

## Options considérées
| Option | Pour | Contre | Sources |
|---|---|---|---|
| **A. JSON, types Rust `serde` (`deny_unknown_fields`) + validation sémantique explicite** | Conforme à ADR-0005 ; un seul jeu de types = le schéma ; lisible et comparable par diff ; f64 relus exactement avec `float_roundtrip` | Pas de schéma JSON publié pour des outils tiers (non demandé) | https://docs.rs/serde_json (feature `float_roundtrip`) |
| B. JSON + JSON Schema (`jsonschema`) puis `serde` | Schéma publiable | Deux sources de vérité à garder égales ; dépendance de plus | https://json-schema.org |
| C. Binaire (`postcard`) | Compact, rapide | Illisible ; contredit ADR-0005 (JSON) ; inutile sous 5 Mo | https://docs.rs/postcard |
| D. RON | Lisible, proche de Rust | Contredit ADR-0005 ; moins d'outils | https://docs.rs/ron |

## Décision
**Option A.** Fichier `*.pandora.json`, rangé dans `user/scenarios/` (dossier portable, D37).

1. Contenu (`scenario::Scenario`, contrat d'API) : `format` = `"pandora-scenario"`, `version`, version et
   identifiant de build de l'application, `t0_tdb_s`, empreintes SHA-256 des fichiers de données utilisés
   (`bodies.json`, année d'éphémérides de T0, masses-tests), graine de l'univers et versions des générateurs,
   réglages (1PN, vitesse, pause), régions et niveaux, journal d'événements (`EventEnvelope` : id, séquence,
   `epoch_tdb_s`, type, version de schéma, charge utile), vue (optionnelle). **Ni l'état initial ni les objets
   créés ne sont recopiés** : l'état est reconstruit depuis `data/` à T0, les objets créés par rejeu de leurs
   événements d'apparition (une seule source de vérité, pas de contrôle de cohérence à écrire).

   **Amendement (2026-11-13, lot P8, accepté le 2026-11-13, D65).** Le format v1 ajoute : `present_tdb_s` (date
   affichée à l'export, dans [`t0_tdb_s`, fin de plage]) ; `test_mass_set` (`"full"`, `"sample"` ou `null`, jeu de
   masses-tests dont le monde a été construit ; l'import charge ce jeu, sans repli) ; empreintes écrites
   `{ "path", "sha256": "<hex>" }`. `build_id` vide = fichier non lié à un build (aucun avertissement « autre
   build »). Les régions exportées sont celles de l'ancre ; `settings.solar_1pn` vaut `true` en E1.1. Bornes :
   `MAX_EVENTS` = 10 000, 64 empreintes, 64 générateurs, 64 régions, textes de 256 caractères au plus.
   `World::from_scenario` reçoit un `SolarBuild` et rend les avertissements ; `World::to_scenario` reçoit les
   métadonnées que le monde ne connaît pas. Le fuzz de `scenario::parse` est un fuzzer à mutations sans dépendance,
   dans un test (`cargo-fuzz` exige une toolchain nightly) ; règle de migration : plan-p8.md § 2.1. Le chargement
   reprend à `present_tdb_s` (D64).
2. Import, dans cet ordre, sur le fil de simulation (jamais celui du rendu) :
   - taille : EF-32 « 5 Mo » = `MAX_BYTES` = 5 × 10⁶ octets ; lecture par `take(MAX_BYTES + 1)`, plus de `MAX_BYTES`
     octets lus → refus (tests aux bornes `MAX_BYTES` accepté, `MAX_BYTES + 1` refusé) ;
   - analyse `serde_json` (profondeur bornée par défaut à 128) ; `format` et `version` (supérieure à la courante
     → refus ; inférieure → migrations `vN → vN+1` successives) ;
   - chaque nombre fini ; `t0_tdb_s` et chaque `epoch_tdb_s` dans [`T0_MIN_TDB_S`, `T0_MAX_TDB_S`] (EF-01, EF-07) ;
   - unicité des `EventId`, des `seq` et des `ObjectId` apparaissant dans les charges utiles d'apparition ; aucun
     `ObjectId` créé inférieur à `FIRST_RUNTIME_OBJECT_ID` (pas de collision avec les identifiants de `data`) —
     contrôle fait par `EventType::validate` du type d'apparition, appelé par l'import, comme celui des `MessageKey`
     des charges utiles ; `parse` refuse aussi directement `bytes.len() > MAX_BYTES` ;
   - catégories et types d'événements connus du registre, charge utile validée par le type
     (`EventType::validate`, migration de schéma par type) ; toute `MessageKey` lue appartient à
     `i18n::keys::ALL` ;
   - construction d'un **nouveau** `World` complet, puis
   échange : en cas d'erreur à une étape quelconque, l'état courant n'est pas touché.
3. Avertissements non bloquants affichés : empreinte de données différente, version de générateur différente
   (ENF-23), autre build (la bit-identité n'est garantie que pour le même binaire, ENF-08).
4. Export : f64 écrits en représentation la plus courte relue exactement (`ryu` via `serde_json`) ; NaN ou
   infini → refus d'export ; écriture dans un fichier temporaire puis renommage (pas de fichier tronqué).
5. Démo EF-30 livrée au même format : `data/scenarios/demo-meteor-moon.pandora.json`.

## Preuves, par lot
- **P8** : export → import → même durée, hachage D7 final égal (EF-31) ; fuzz de `scenario::parse` ≥ 10 min (CA-72) ;
  bornes `MAX_BYTES` accepté, `MAX_BYTES + 1` refusé, par `read_file` et par `parse` ; cas de refus du point 2,
  état courant intact ; CA-54 (catégorie factice sauvegardée, rechargée).
- **P5** : rejeu du journal depuis l'ancre (annulation EF-15) : même hachage que l'exécution directe ; c'est le
  mécanisme qu'utilise l'import.
- **P6** : scénario de démo EF-30 (apparition puis impact) rejoué deux fois, hachage identique (CA-23, volet
  événements).

## Conséquences
- Plus facile : test EF-31 (export, import, hachage D7 final égal) ; fuzz direct de `scenario::parse` (CA-72) ; le
  corpus de fuzz contient les cas ci-dessus (identifiants en double ou en collision avec `data`, époques hors plage,
  taille `MAX_BYTES` ± 1, clé inconnue).
- Preuve d'ENF-25 « sauvegardée, rechargée » (CA-54) : en P8, objet d'une catégorie factice créé par événement,
  exporté, réimporté, présent après rejeu.
- Plus difficile : toute évolution de format exige une fonction de migration et son test.
- Risque : un scénario n'est rejouable qu'avec les mêmes données ; l'empreinte rend l'écart visible, pas
  impossible. Si l'owner veut des scénarios autonomes (partage avec d'autres versions de données), il faudra
  inclure l'état initial (taille à mesurer contre 5 Mo).

## Amendement (2026-11-23, ADR-0029, D109)

Changement de version seulement ([ADR-0029](0029-sous-systemes-planetocentriques-lunes.md) point 6) : la `version` de `pandora-scenario` est incrémentée et les empreintes de `bodies.json` et des années d'éphémérides changent (lunes, planètes au lieu des barycentres). Décision D108 : l'étape de migration « E1.1 → E1.2 » de la chaîne `vN → vN+1` (point 2) **refuse toujours**, avec la clé `scenario-pre-moons` (« fichier antérieur aux lunes »), état courant intact. Aucune migration n'est écrite ; le scénario de démo est régénéré.

## Amendement (2026-12-03, lot 1g d'E1.2)

Livré (`fa949b6`) : `version` de `pandora-scenario` = **2**. Une version 1 est refusée par `scenario-pre-moons` (argument
`version`) dès la lecture de `format` et `version` (`read_header`), **avant la lecture typée** ; l'étape de migration
« 1 → 2 » refuse de même. Les textes FR et EN du message sont du lot 3f. Fuzz CA-143 : voir l'amendement du 2026-12-03
d'[ADR-0027](0027-partie-instantanee-etat-complet.md).
