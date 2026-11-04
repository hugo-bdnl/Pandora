# ADR-0020 : Entrée de `Provenance::Derived` à une époque, pour les états dérivés

- Statut : Accepté (2026-11-04, décision owner D52 ; précise ADR-0012 ; ne casse aucun format versionné, réversible, voir Conséquences)
- Décideurs : owner (Hugo), solution-architect ; à relire : physics-dev, astrophysicist, ui-dev

## Contexte
`masses-tests-donnees.md` § 3.2 exige le libellé « dérivé de Horizons (époque E) par propagation Pandora sur ancre − E ».
ENF-24 et ADR-0012 veulent pour `Derived` un modèle et ses entrées. `QuantityRef { object, key }` désigne une grandeur
courante du magasin : il ne peut pas dire « l'état de cet objet à E ». `test_mass_object` écrit donc
`inputs: [QuantityRef { object, key: keys::STATE }]`, soit un état dérivé de lui-même, et jette
`DerivedTestMass::start_epoch_tdb_s`.

Constats sur le code (commit 7328548) :
- `Scenario` ne contient ni `Object` ni `Provenance` (ADR-0014 point 1) ; aucun fichier de `data/`, de `tools/` ni fixture
  ne sérialise un `Derived` ; `Provenance` n'apparaît pas dans `crates/content/src`. `Object: Serialize` ne sert qu'à la
  comparaison par valeurs sérialisées (CA-53, `p7_ca53_provenance.rs`).
- `World::state_hash` et `sim::state_hash` excluent déjà la provenance (doc de `World::state_hash`).
- `state_provenance` n'est écrit en production comme `Derived` qu'à un endroit (`test_mass_object`).
- `World::anchor_tdb_s()` vaut **T0** (borne de retour arrière), pas le nœud de grille : `grid_epoch_tdb_s` n'est pas
  conservé par `World` (seulement `RegionBuild` et `InitialConditions`). Or le libellé a besoin du nœud.
- `state_of` et `state_at` sont appelés à chaque image pour l'objet sélectionné (`app/src/product.rs:252`).
- Tailles mesurées (rustc 1.99, copie des types, `size_of`) : `QuantityRef` 32 o, enum d'entrée de l'option A 32 o,
  `Provenance` 56 o avec l'un ou l'autre : `Object` ne grossit pas.

## Options considérées
| Option | Déterminisme, `state_hash` | Format de scénario | EF-44 | Coût pour 10⁴ objets |
|---|---|---|---|---|
| **A. `inputs: Vec<DerivedInput>`, enum `Quantity(QuantityRef)` ou `SourceState { object, epoch_tdb_s, source }`** | E vient du `.bin`, indépendant du nombre de fils ; hachage inchangé | Aucun effet, `version` reste 1 | Libellé lu dans la provenance ; survit dans `Original::State` | Inline identique ; une allocation de moins par objet (plus de `String` « state ») ; ≈ 0,3 Mo de `Vec` comme aujourd'hui |
| A'. `QuantityRef.epoch_tdb_s: Option<f64>` | Idem | Aucun effet | Pas de source d'entrée (repli sur `Object.provenance`) ; `None` à tous les sites | +16 o par entrée (≈ 0,16 Mo) ; `QuantityRef` perd `Eq` ; « state » reste une clé qui n'est pas une grandeur |
| B1. Champ `Object.state_start_epoch_tdb_s: Option<f64>` | Idem | Aucun effet | Absent de `Original::State` : E perdu après `SetState` sauf à étendre `Original` ; deux structures à tenir cohérentes, défaut qui a fait écarter l'option C d'ADR-0012 | +16 o sur tous les objets, massifs compris (≈ 0,16 Mo) ; tous les sites `Object { .. }` à reprendre |
| B2. Variante `Provenance::DerivedState { model, epoch, source }` | Idem | Aucun effet | Deux variantes pour un badge, contre « une variante, un badge » ; `Derived` cesse de couvrir tout le dérivé | Comme A |
| C. E recalculé à la demande depuis index, année et ancre | Pur, mais lié à la règle `start_epoch` courante : une règle changée réécrit l'histoire sans signal ; hachage inchangé | Aucun effet | Provenance incomplète par construction : `is_complete` et CA-53 ne voient pas E ; `state_of` devient faillible | 0 dans l'objet, mais année gardée en RAM (≈ 1,2 Mo, ADR-0019) ou fichier relu à chaque image sur le chemin de `state_of` ; `model` ne peut pas le faire seul (pas d'accès à `data`) |

Sources : ADR-0012, ADR-0014, ADR-0019 ; `crates/model/src/{quantity,provenance,object}.rs` ;
`crates/world/src/{solar_build,world,time_travel}.rs` ; `crates/scenario/src/format.rs`.

## Décision
**Option A**, plus la date de l'ancre exposée à côté de la provenance.

1. Dans `crates/model/src/provenance.rs` :
   ```rust
   #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
   #[non_exhaustive]
   pub enum DerivedInput {
       Quantity(QuantityRef),
       SourceState { object: ObjectId, epoch_tdb_s: f64, source: SourceId },
   }
   // Provenance::Derived { model: ModelId, inputs: Vec<DerivedInput> }
   ```
   `QuantityRef` ne change pas. `SourceState` : l'état de l'objet lu dans les données à E, source citée dans l'entrée
   (la provenance se suffit, y compris dans `Original::State`). `Derived` vaut pour `state_provenance`, en plus de `Real`,
   `Created` et `Modified` (ADR-0012 ne le listait pas, `test_mass_object` le fait déjà).
2. **Ancre.** `state_provenance` décrit l'état à l'ancre : `SelectedState` gagne `state_anchor_tdb_s: f64`, nœud de
   grille conservé par `World` depuis `init.grid_epoch_tdb_s`. Sert aussi au cas `Real` (E = ancre, § 3.2). Ne pas lire
   `World::anchor_tdb_s()`, qui vaut T0.
3. **Complétude.** `is_complete` de `Derived` exige, pour `SourceState`, `epoch_tdb_s` fini et `source` dans la table.
   Un `Derived` sans entrée reste accepté (non changé ici).
4. **Hachage.** La provenance reste hors de `state_hash` ; balises `pandora-world/1` et hachages attendus inchangés.
   Elle reste comparée par valeurs sérialisées (ENF-24).
5. **Corps massifs non listés.** L'état dérivé dépend aussi de leurs états Horizons. Ils ne sont pas des entrées :
   14 entrées × 10⁴ objets pour un seul libellé affiché, et ils sont fixés par E, l'ancre, le modèle et les empreintes de
   données. Même règle pour les paramètres non gravitationnels (dans l'index). L'owner peut demander l'inverse à la relecture.
6. **Format.** `Provenance` reste hors du scénario v1. Si P5 ou P8 veut l'y écrire (charge utile d'événement), cela passe
   par un ADR, avec migration ADR-0014.

## Preuves, par lot
- **P5** : tests listés ci-dessous, dont `SetState` sur une masse-test dérivée puis annulation (CA-53) : E conservé dans
  `Original::State`, `state_provenance` restaurée à l'identique.
- **U2** : libellé § 3.2 FR/EN sur une masse-test dérivée et sur une masse-test exacte.

Changement de code pour physics-dev, propriétaire de `crates/model/` et `crates/world/` sur ce lot :

| Fichier | Changement |
|---|---|
| `crates/model/src/provenance.rs` | `DerivedInput` ci-dessus ; `Derived.inputs: Vec<DerivedInput>` ; `DerivedInput::is_complete(&self, &SourceTable) -> bool` ; `Provenance::is_complete` : `!model.0.is_empty() && inputs.iter().all(..)` |
| `crates/model/src/lib.rs` | Exporter `DerivedInput` |
| `crates/model/src/state_vector.rs` | `SelectedState.state_anchor_tdb_s: f64`, seule construction : `world.rs:507` |
| `crates/model/src/object.rs` | Commentaire de `state_provenance` : ajouter `Derived` |
| `crates/world/src/world.rs` | Champ `grid_epoch_tdb_s: f64` de `World`, posé dans `new_with_factory` depuis `init` ; `state_of`/`state_at` le recopient (un `Jump` reconstruit le `World`, un retour arrière ne le change pas : pas de champ de snapshot) |
| `crates/world/src/solar_build.rs` | `inputs: vec![DerivedInput::SourceState { object: entry.id, epoch_tdb_s: derived.start_epoch_tdb_s, source: entry.source }]` ; retirer `PropertyKey`, `QuantityRef`, `keys` des imports ; réécrire les lignes 16 à 18 de l'en-tête |

Tests à adapter : `crates/model/tests/store_and_provenance.rs:262` et `crates/world/tests/p7_ca53_provenance.rs:54`
(`DerivedInput::Quantity(..)`) ; `crates/world/tests/p4b_testmass_world.rs` : `manual_initial` (lignes 130 à 165, garder
E à côté de chaque état) et l'assertion des lignes 509 à 520.

Tests à ajouter :

| Fichier | Test | Vérifie |
|---|---|---|
| `crates/model/tests/store_and_provenance.rs` | `source_state_input_is_complete_only_with_a_known_source_and_a_finite_epoch` | Source inconnue, NaN, infini → incomplet et listé par `provenance_gaps` sous `keys::STATE` |
| idem | `the_serialized_provenance_distinguishes_two_epochs` | Deux E différents → deux textes différents (CA-53 compare ces textes) |
| `crates/world/tests/p4b_testmass_world.rs` | `the_derived_state_names_the_stored_epoch_it_starts_from` | Date hors nœud : E égal bit à bit à `derive_from_year(..).start_epoch_tdb_s`, présent dans l'année chargée, E ≠ ancre ; `exact` → `Real` |
| idem | `the_derived_provenance_does_not_depend_on_threads_or_on_a_jump_round_trip` | Valeurs sérialisées égales pour 1, 2, 3, 6 fils, et après saut A → B → A |
| idem | `the_state_hash_ignores_the_derivation_epoch` | Deux `InitialConditions` qui ne diffèrent que par E de l'entrée : même `state_hash` |
| idem | `the_selected_state_gives_the_grid_anchor_not_t0` | T0 hors nœud : `state_anchor_tdb_s` = `grid_epoch_tdb_s` ≠ `World::anchor_tdb_s()` ; inchangé après avance et retour arrière |
| `crates/world/tests/` (test P5 de CA-53) | `set_state_on_a_derived_test_mass_keeps_the_epoch_and_undo_restores_it` | `Original::State.provenance` contient E ; annulation → valeurs sérialisées identiques |

## Conséquences
- Plus facile : libellé § 3.2 complet à partir de `SelectedState` seul ; le chaînage `Modified` garde E sans code ; une
  autre sorte d'entrée (ex. état produit par un autre modèle) s'ajoute comme variante.
- Plus difficile : tout site `Derived` écrit `DerivedInput::Quantity(..)` (2 tests et les fonctions de `content` à venir).
- Compatibilité : la forme sérialisée de `Derived` change, mais rien de persistant ne la porte : `CURRENT_VERSION` reste
  1, aucune migration. Retour arrière : un type, un site d'écriture, aucun fichier.
- Risque : `epoch_tdb_s` en clair est dupliqué par rapport à l'index ; il reflète la génération du jeu lue au
  démarrage ou au saut, ce qui est le sens voulu. Les empreintes de données disent quelle génération (ADR-0019 ; leur
  consommation par `World` reste à faire avant P8, `docs/STATUS.md`).
- Hors de ce lot, à l'acceptation, par leurs propriétaires : `docs/architecture/contrat-api-e1.1.md` (lignes 134, 143,
  160 à 164), « Limite connue » de `masses-tests-donnees.md` § 3.2, ligne d'ADR-0012 dans `README.md` (« précisé par
  ADR-0020 »).
