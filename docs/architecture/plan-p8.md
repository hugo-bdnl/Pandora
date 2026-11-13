# Plan du lot P8 : export et import de scénario

_solution-architect, 2026-11-13, état du code `bd617b4` (barrière 1216/1216). Exécutant : physics-dev (tous les
sous-lots, deux agents au plus), puis une passe `reviewer`. Aucun ADR nouveau : le format vient d'ADR-0014 (D41), le
journal d'ADR-0021 (D53 à D55), les événements de simulation d'ADR-0023 (D63), les empreintes d'ADR-0019 (D47). Deux
amendements de texte sont proposés au § 3.3 (sans modifier les ADR)._

**Statut : à exécuter.** Deux décisions sont à remonter à l'owner (§ 0). Aucune ne bloque le démarrage : Q1 est
attendue avant la vague 3 (P8d), Q2 avant la vague 4 (fichier de démo figé).

## 0. Décisions à remonter à l'owner

Vérifié : ni `docs/adr/` ni `docs/00-cadrage/decisions-owner.md` (D1 à D63) ne tranchent ces deux points.

### Q1. Que fait « Charger un scénario » ?

Le fichier garde toujours la date affichée au moment de l'enregistrement (`present_tdb_s`, § 2.1). La question porte
seulement sur ce que fait l'application à l'ouverture du fichier (code de l'hôte en P8d, bouton en U4).

| Option | Ce que voit l'utilisateur | Coût | Compromis |
|---|---|---|---|
| **A. Reprendre à la date enregistrée** (recommandé) | Il retrouve la scène telle qu'il l'a laissée : même date, mêmes objets, impacts passés déjà arrivés, événements futurs toujours prévus, même vitesse du temps, même pause | Le monde est reconstruit depuis T0, puis tous les événements sont rejoués jusqu'à la date enregistrée, avec une barre de progression. Ordre de grandeur : 0,3 s par année simulée à 6 fils, environ 30 s au pire sur 100 ans (mesures P5, ADR-0021) | Attente proportionnelle à la durée simulée avant l'enregistrement. L'interface reste fluide pendant le rejeu (le monde courant reste affiché) |
| B. Repartir de la date de départ (T0) | La scène repart du début, avec tous les événements prévus ; il faut relancer le temps pour revoir ce qui s'était passé | Immédiat après la construction (quelques secondes avec 10 000 masses-tests, comme un saut de date) | Moins fidèle à « reprendre une sauvegarde ». La démo EF-30 marche dans les deux cas, parce qu'elle est enregistrée à sa date de départ |

**Recommandation : A.** Une sauvegarde qu'on recharge doit rendre ce qu'on a sauvé. Le rejeu existe déjà (annulation,
retour arrière) et a une barre de progression. Changer d'avis plus tard coûte une ligne dans l'hôte, le format ne bouge
pas.

### Q2. Contenu définitif du format v1 (amendements d'ADR-0014 et d'ADR-0019)

Une fois des fichiers diffusés, le contenu du format est difficile à défaire : il faudrait une migration v1 → v2 à
garder pour toujours. L'ADR-0014 accepté ne suffit pas à rejouer un scénario. Il manque **le jeu de masses-tests**
(complet ou échantillon : sans lui l'état diffère, donc le hachage aussi) et **la date affichée** (Q1). Ce plan ajoute
ces deux champs, écrit les empreintes en hexadécimal (32 entiers aujourd'hui) et fixe des bornes de taille. Le texte de
l'amendement est au § 3.3.

| Option | Compromis |
|---|---|
| **A. Accepter les amendements A-14 et A-19 du § 3.3** (recommandé) | Format v1 complet et rejouable ; 2 champs de plus, sans effet sur la taille |
| B. Garder ADR-0014 tel quel | Le jeu de masses-tests serait déduit des chemins d'empreinte (fragile), sans reprise à la date ; ajouts futurs = migration v2 |

**Recommandation : A.** P8a code ces champs dès la vague 1. Si l'owner refuse, ils sont retirés avant la vague 4, qui
fige le fichier de démo.

## 1. Périmètre

**Dans P8**

| Élément | Référence | Sous-lot |
|---|---|---|
| Format v1 : types stricts, bornes, migration, écriture atomique, lecture bornée, messages à clé i18n | EF-31, EF-32, ENF-19, ADR-0014 points 1, 2, 4 | P8a |
| Journal en O(n log n) pour l'import (`EventLog::from_envelopes`) | ENF-19 (aucun blocage) | P8a |
| Empreintes de données conservées par le monde, éphémérides de la dérivation ajoutées | SUIVIS « Avant P8 », ADR-0019 (A-19), ADR-0014 point 3 | P8b0 |
| `World::to_scenario`, `World::from_scenario` : seuls les événements de l'utilisateur sont exportés, avertissements | EF-31, ADR-0021 règle 8, ADR-0023 point 4 | P8b |
| Fuzz de `scenario::parse` ≥ 10 min, corpus des cas d'ADR-0014 | CA-72, ENF-19 | P8e (outil), P8f (mesure) |
| Sous-commande `pandora-sim scenario export / run / check` | Preuve EF-31 en CLI, comme `events` (P6f) | P8c |
| Hôte : `Export`, `Import` (commandes déjà existantes, refusées aujourd'hui), monde intact en cas d'échec, présentation jamais bloquée | EF-32, ENF-19, ADR-0014 point 2 | P8d |
| Fichier `data/scenarios/demo-meteor-moon.pandora.json`, preuve EF-31 sur la démo | EF-30, ADR-0014 point 5 | P8f |
| CA-54, volet P8 : catégorie factice créée par événement, sauvegardée, rechargée, 0 ligne de noyau modifiée | ENF-25, ADR-0014 § Conséquences | P8f |
| Clés i18n de `scenario` (fichiers marqués « Owner: lot P8 ») | EF-33 | P8a |

**Hors lot**

| Élément | Lot | Raison |
|---|---|---|
| Boutons Enregistrer / Charger, liste des fichiers, affichage des avertissements, restauration de la caméra (`ViewState`) | U4 (ui-dev) | `ui`, `app` ; P8 fournit les commandes de l'hôte et un accesseur pour la vue importée (§ P8d) |
| Appel de `HostHandle::set_scenario_config` (version, build, clés i18n) au démarrage | U4 | `app` appartient à ui-dev ; tant qu'il n'est pas appelé, les valeurs par défaut du § P8d s'appliquent |
| Clés i18n `world-scenario-*` (enregistrement et textes) | U4 | Précédent P5 et P6 : les clés de `world` sont listées pour les lots U (§ 10) |
| Vidéo de la démo EF-30 | D1 | Spec |
| Rendu, effet visuel au chargement | render-dev | `FrameState` inchangé |
| Scénarios autonomes (état initial copié dans le fichier) | après E1.1 | ADR-0014 a retenu l'état reconstruit depuis `data/` (D41) ; non rouvert |
| Générateurs procéduraux dans le monde (graine, versions) | E3 | Le monde d'E1.1 n'emploie aucun générateur : `universe_seed` = 0, `generators` vide à l'export (§ 2.1) |

**Lignes de `docs/SUIVIS.md` qui citent P8**

| Ligne | Traitement |
|---|---|
| « Avant P8 : `digests` non consommés (phrase d'ADR-0019 fausse) » | **Traitée** : P8b0 (le monde les garde), P8b (export, comparaison à l'import), amendement A-19 (§ 3.3) |
| « Avant P8 : éphémérides de la dérivation absentes de la liste » | **Traitée** : P8b0 |
| Transverses, « P7 : `message_key` `unimplemented!()` » | **Traitée pour `scenario`** (P8a : `ImportError`, `ExportError`). Les autres `unimplemented!()` de cette ligne sont hors lot |
| Revues P6c1, P6c2 : « `seq` des impacts monotone, non rejoué à l'identique » | **Sans effet sur P8** : les événements de simulation ne sont pas exportés (ADR-0021 règle 8) ; les tests comparent les journaux hors `EventId` et `seq` de simulation (b1) |

## 2. Décisions d'architecture du lot

### 2.1 Contenu du fichier (question 1)

L'état initial est **référencé, pas copié** (ADR-0014 point 1, D41) : 14 corps depuis `data/` à T0, masses-tests du
jeu désigné dérivées à T0, objets créés par rejeu de leurs événements. Le format v1 (sous réserve de Q2) :

```rust
// crates/scenario/src/format.rs
pub const FORMAT_ID: &str = "pandora-scenario";
pub const CURRENT_VERSION: u32 = 1;
pub const MAX_BYTES: u64 = 5_000_000;          // EF-32 « 5 Mo »
pub const MAX_EVENTS: usize = 10_000;          // § 2.4
pub const MAX_DIGESTS: usize = 64;             // 8 fichiers au plus aujourd'hui (§ P8b0)
pub const MAX_GENERATORS: usize = 64;
pub const MAX_REGIONS: usize = 64;             // une seule en E1.1, contrôle d'égalité par le monde
pub const MAX_TEXT_CHARS: usize = 256;         // app_version, build_id, chemins, noms de générateur et de région
pub const QUATERNION_NORM_TOLERANCE: f64 = 1.0e-6;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub format: String,                         // = FORMAT_ID
    pub version: u32,                           // = CURRENT_VERSION à l'écriture
    pub app_version: String,                    // CARGO_PKG_VERSION de l'exportateur
    pub build_id: String,                       // commit ; "" = fichier non lié à un build (démo livrée, § 2.6)
    pub t0_tdb_s: f64,                          // ancre du monde (T0, ou date du dernier saut)
    pub present_tdb_s: f64,                     // date affichée à l'export ; t0 <= present <= t_max (Q1, amendement A-14)
    #[serde(with = "digest_hex")]
    pub data_digests: Vec<FileDigest>,          // { "path", "sha256": "<64 hex minuscules>" } (amendement A-14)
    pub test_mass_set: Option<TestMassSetName>, // "full" | "sample" | null (amendement A-14)
    pub universe_seed: u64,                     // 0 en E1.1
    pub generators: Vec<(String, u32)>,         // vide en E1.1
    pub settings: Settings,
    pub regions: Vec<Region>,                   // régions À L'ANCRE (pas après un set-fidelity : ce dernier est dans le journal)
    pub events: Vec<EventEnvelope>,             // origine User seule, passé et futur, ordre des clés du journal
    pub view: Option<ViewState>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TestMassSetName { Full, Sample }
#[serde(deny_unknown_fields)] pub struct Settings { pub solar_1pn: bool, pub warp_s_per_s: f64, pub paused: bool }
#[serde(deny_unknown_fields)] pub struct ViewState { pub target: Option<Selection>, pub camera: UniversePos, pub orientation_xyzw: [f64; 4] }
```

Règles :
- **Journal** : toutes les enveloppes `EventOrigin::User` du journal (`EventLog::iter`), passé et futur, `id`, `seq`,
  `schema_version` et charge conservés tels quels. Un événement annulé n'y est plus (ADR-0021, `Cancel` retire). Un
  événement `Skipped` y reste : il sera de nouveau ignoré au rejeu, de façon déterministe (ADR-0021 preuve 7). Les
  statuts ne sont pas exportés (ils se recalculent).
- **Événements de simulation** (`impact`, `tidal-warning`) : **jamais exportés** (ADR-0021 règle 8). La détection les
  reproduit à l'identique, sauf `EventId` et `seq`, qui ne sont pas reproductibles et n'entrent pas dans le hachage D7.
  L'import refuse un fichier qui en contient (`ImportError::SimulationEvent`), puis `with_event_log` les refuse aussi
  (`WorldError::SimulationEventImported`, déjà présent).
- **Date** : `t0_tdb_s` = `World::anchor_tdb_s()`. `present_tdb_s` = date présentée par l'hôte (CLI : instant du
  monde).
- **Fidélité** : `regions` = régions de l'ancre. Un `set-fidelity` est un événement du journal, il se rejoue. En E1.1,
  le monde importé n'a qu'une région solaire : `from_scenario` exige l'égalité exacte avec les régions du monde neuf
  (identifiant, nom, origine, niveau, primaire).
- **Masses-tests** : `test_mass_set` = `TestMassIndex::set` de l'index qui a construit le monde. Un monde en repli sur
  l'échantillon exporte `"sample"`. `None` pour un monde sans masses-tests.
- **Réglages** : `solar_1pn` vaut toujours `true` en E1.1 (1PN tant qu'un primaire existe, modele-dynamique.md). Un
  fichier à `false` est refusé (`ScenarioMismatch`). `warp_s_per_s` et `paused` viennent de l'horloge de l'hôte et
  sont réappliqués à l'import.
- **Empreintes** : celles du monde (§ P8b0). L'import ne les utilise que comme chaînes à comparer. **Aucun chemin lu
  dans un fichier de scénario n'est jamais ouvert** (ENF-19, point de revue).
- **Vue** : optionnelle, ni lue ni appliquée par le monde ; l'hôte la rend à U4.
- **Écriture** : JSON indenté (`to_vec_pretty`, lisible et comparable par diff, ADR-0014). Clés des charges triées
  (`serde_json::Map` = `BTreeMap`, la fonction `preserve_order` n'est pas activée dans le workspace). f64 en
  représentation la plus courte relue exactement (`float_roundtrip`). Deux exports du même monde avec les mêmes
  métadonnées donnent les mêmes octets (test a1, b6).

**Règle de migration de version.**
1. `version` augmente dès qu'un champ de `Scenario`, `Settings` ou `ViewState` est ajouté, retiré, renommé ou change
   de sens. Les charges utiles ont leur propre `schema_version` par type (`EventType::migrate`, ADR-0005) et ne
   changent pas la version du format.
2. Lecture d'une version `v` : `v` > `CURRENT_VERSION` ou `v` = 0 → `UnsupportedVersion(v)`. `v` < `CURRENT_VERSION`
   → le fichier est lu en `serde_json::Value`, puis les fonctions `v_k_to_v_k+1(Value) -> Result<Value, ImportError>`
   de `migrate.rs` sont appliquées dans l'ordre, puis la lecture typée a lieu. `v` = `CURRENT_VERSION` → lecture typée
   directe.
3. Chaque migration ajoutée vient avec un fichier figé `crates/scenario/tests/fixtures/v<k>.pandora.json`, gardé pour
   toujours, et un test qui l'importe. L'export écrit toujours `CURRENT_VERSION` : aucune écriture d'une version
   ancienne.
4. Charge utile : `schema_version` < celle du type → `migrate(from, payload)`, et l'enveloppe rendue porte la version
   courante. `schema_version` > celle du type → `UnsupportedVersion`.
5. En v1, la table des migrations est vide. Le mécanisme est testé avec un type d'événement factice de schéma 2 (a7).

### 2.2 Export et import (question 2)

```rust
// crates/world/src/world_scenario.rs (nouveau)
pub struct ScenarioMeta {                       // ce que le monde ne connaît pas
    pub app_version: String, pub build_id: String, pub present_tdb_s: f64,
    pub settings: pandora_scenario::Settings, pub view: Option<pandora_scenario::ViewState>,
}
impl World {
    /// Monde du système solaire construit depuis data/ seulement (empreintes non vides, une région solaire à l'ancre),
    /// sinon `ScenarioUnsupported`. NaN : refusé plus tard par `write_file` (`ExportError::NonFinite`).
    pub fn to_scenario(&self, meta: &ScenarioMeta) -> Result<Scenario, WorldError>;
    /// EF-31. `build` doit porter l'index du jeu `s.test_mass_set` (chargé par l'appelant) ; contrôles : jeu, régions,
    /// solar_1pn ; puis `new_solar(reg, build, s.t0_tdb_s, progress)`, `with_event_log(EventLog::from_envelopes(..))`,
    /// comparaison des empreintes. Ne touche aucun monde existant (c'est un constructeur).
    pub fn from_scenario(reg: Arc<Registries>, build: &SolarBuild<'_>, s: &Scenario, progress: &mut dyn FnMut(f64))
        -> Result<(World, Vec<ImportWarning>), WorldError>;
}
```

**Chemin d'export** : hôte (P8d) ou CLI (P8c) → `World::to_scenario(meta)` (sous le verrou, lecture seule) →
`scenario::write_file` (hors verrou) : contrôle des nombres finis, puis de la taille ≤ `MAX_BYTES`, puis écriture dans
`<fichier>.<pid>.tmp` du même dossier, `sync_all`, renommage. En cas d'échec, le fichier temporaire est retiré et le
fichier cible reste intact.

**Chemin d'import** : `scenario::read_file` (au plus `MAX_BYTES + 1` octets lus par `take`) → `parse` (§ 2.4) →
chargement par l'appelant de l'index du jeu désigné (`load_index_of`, **sans repli** : un fichier « full » sur une
machine sans jeu complet est refusé, parce qu'un repli silencieux casserait EF-31, voir ENF-23) →
`World::from_scenario` → **échange**.

**Garantie « état courant intact » (ENF-19, EF-32)** : tout se fait sur un monde neuf. L'hôte ne prend le verrou du
monde courant qu'à deux moments, une lecture brève (registres, configuration, origine de la région) et l'échange final
`*world = fresh`. Une erreur à n'importe quelle étape laisse le monde, le journal, l'horloge et le cache de
présentation tels qu'ils étaient (tests b7, d3). Le monde neuf est construit et rejoué hors du verrou, pour que la
présentation ne soit jamais bloquée (d4).

### 2.3 Preuve EF-31 et événements de simulation (question 3)

« Même durée » = même instant final `t_end`. L'état est une fonction pure de (ancre, journal, instant) (ADR-0021),
indépendante du cache, du découpage en tranches et du nombre de fils (ENF-08). La preuve :

1. Monde A : script joué comme `pandora-sim events` (avance, saisie à l'époque), jusqu'à `t_end`. `H_A` = `state_hash`.
2. Export de A, à `t_end` ou plus tôt (b2, b3), écrit puis relu **par fichier** (`write_file` → `read_file`).
3. Monde B = `from_scenario`, avancé jusqu'à `t_end`. Critère : `H_B == H_A` (bits), mêmes compteurs, journaux égaux
   hors `EventId` et `seq` des événements de simulation (même époque, type, charge et rapport pour chaque impact et
   chaque `tidal-warning`).
4. Fichier exporté : **0** enveloppe d'origine `Simulation` alors que A en contient (impact, `tidal-warning` du script
   CA-23).

Scénarios : script CA-23 de P6 (`crates/sim-cli/tests/fixtures/ca23-p6-script.json`, 10 ans, un événement de chaque
type, un impact, un `tidal-warning`) et démo EF-30 (`crates/world/tests/fixtures/demo-meteor-moon.json`), sur
l'échantillon dans la suite normale (b1, b4) et sur le jeu complet par la CLI (§ 6.2).

### 2.4 Validation à la frontière (ordre de `parse`)

1. `bytes.len() > MAX_BYTES` → `TooLarge`.
2. En-tête : lecture d'une `struct Header { format: String, version: u32 }` qui ignore le reste → `Syntax`,
   `UnknownFormat`, `UnsupportedVersion`.
3. Lecture typée (directe, ou par `Value` puis migrations). `serde_json` borne la profondeur à 128 : la limite
   n'est **pas** désactivée. `deny_unknown_fields` partout (y compris `EventEnvelope`, `Region`, `UniversePos`, § P8a).
   NaN et Infinity ne sont pas du JSON (`Syntax`).
4. Bornes de taille : `events.len() ≤ MAX_EVENTS`, `data_digests ≤ MAX_DIGESTS`, `generators ≤ MAX_GENERATORS`,
   `regions ≤ MAX_REGIONS`, chaque texte ≤ `MAX_TEXT_CHARS` → `LimitExceeded { what, max }`.
5. Nombres : chaque f64 fini (`t0`, `present`, `warp_s_per_s` > 0, époques, `offset_m` de la vue et des régions,
   quaternion) → `NonFinite` ou `Invalid`. Quaternion de norme 1 à `QUATERNION_NORM_TOLERANCE` près. `t0` dans
   [`t_min`, `t_max`]. Chaque époque et `present` dans [`t0`, `t_max`] → `EpochOutOfRange`. `RegionId` strictement
   croissants.
6. Événements, en O(n log n) (`BTreeSet`) : `EventId` et `seq` uniques → `DuplicateId`. Origine `Simulation` →
   `SimulationEvent(id)`. Type connu du registre → `Event(UnknownKind)`. Migration de schéma, puis
   `EventType::validate` avec un contexte d'import : magasin vide (`ObjectStore::empty().with_min_next_id(first_runtime)`),
   `StateLookup` sans état, `t_tdb_s` = époque, `categories` du registre, `first_runtime_object_id` et
   `known_message_keys` des limites. `ObjectId` créés (`created_object_ids`) : uniques sur tout le fichier →
   `DuplicateId`, ≥ `first_runtime_object_id` → `IdCollision` (le contrôle propre au type, `check_object_id`, refuse
   déjà dans `validate`).
7. Générateurs : identifiant inconnu de `known_generators` → `UnknownGenerator`. Version différente →
   `ImportWarning::GeneratorVersion` (ENF-23). `build_id` non vide et différent de `current_build_id` →
   `ImportWarning::OtherBuild`.

**Bornes des identifiants (revue, M1).** `EventId`, `seq` et chaque `ObjectId` créé doivent être < `MAX_USER_IDENTIFIER` = 2^62
(`LimitExceeded` avec `what` = `event-id`, `event-seq`, `object-id`), sous la base des `seq` de simulation (2^63, ADR-0023) et
loin de `u64::MAX` : au-delà, les compteurs `next_*` du monde saturent et le premier impact échoue (`event-duplicate-*`).
`World::with_event_log` et `World::from_scenario` (publics) appliquent la même borne ; l'export aussi (`EventId`, `seq`).

Les contrôles qui demandent les données (empreintes, régions, jeu de masses-tests, `solar_1pn`) sont faits par
`from_scenario` (§ 2.2).

`MAX_EVENTS` = 10 000 : à environ 500 octets par enveloppe, cela remplit les 5 Mo, et c'est au-delà de ce qu'un
utilisateur saisit (le pire cas mesuré en P6 est de quelques dizaines d'événements). La borne garde la
construction du journal sous 1 s (a14, § 6.4).

**Limite connue et assumée** : dans une charge utile (`serde_json::Value`), une clé en double garde la dernière valeur
(comportement de `serde_json`). Les champs des structures typées refusent les doublons. Le test a4 fixe ce
comportement pour qu'il soit explicite.

### 2.5 Fuzz (question 4)

| Option | Pour | Contre | Sources |
|---|---|---|---|
| A. `cargo-fuzz` (libFuzzer) | Guidé par la couverture, référence du domaine | Toolchain **nightly** requise (`-Z sanitizer`), alors que le dépôt est figé en stable 1.99.0 (`rust-toolchain.toml`). Sous Windows MSVC : DLL ASan à copier à la main, erreurs d'édition de liens signalées en 2025 sans correctif confirmé (état actuel **NON VÉRIFIÉ**) ; outil hors catalogue (D30) | [Fuzz Book, Windows Setup](https://rust-fuzz.github.io/book/cargo-fuzz/windows/setup.html) ; [cargo-fuzz #358](https://www.github.com/rust-fuzz/cargo-fuzz/issues/358) ; [forum Rust 136336](https://users.rust-lang.org/t/running-cargo-fuzzer-on-windows-msvc/136336) |
| B. `afl.rs` | Guidé par la couverture | Pas de Windows natif | Fuzz Book |
| C. `proptest` / `arbitrary` en dépendance de test | Génération structurée, stable | Dépendance nouvelle (catalogue, `cargo deny`, tableau du graphe) ; pas guidé par la couverture non plus | docs.rs |
| **D. Fuzzer à mutations écrit dans un test, sans dépendance** | Stable, Windows, `cargo nextest` seul ; graine consignée, donc reproductible ; mutations conscientes du JSON ; chronométrage par entrée et chien de garde | Pas guidé par la couverture (compensé : corpus qui couvre chaque refusal, mutations structurées, critère « chaque variante d'`ImportError` atteinte ») ; ≈ 250 lignes à maintenir | — |

**Décision : D** (pas de dépendance, pas de nightly). Raison écrite du composant maison : A demande un nightly et une
installation Windows fragile, B ne tourne pas sous Windows, C ajoute une dépendance sans apporter la couverture. Si
un jour une machine Linux ou WSL est disponible, `cargo-fuzz` pourra compléter D sans le remplacer.

- Emplacement : `crates/world/tests/p8e_fuzz_import.rs`. `world` a déjà `pandora-content` en dépendance de test (pour
  les registres réels) et `pandora-scenario` en dépendance normale : aucune arête nouvelle dans le graphe (test
  `workspace_graph`). L'horloge est permise dans un test (`static_rules` ne lit que `src/`, comme
  `p6f_ca45_latency.rs`).
- Générateur : SplitMix64 local (aucun `rand`). Graine `PANDORA_FUZZ_SEED`, durée `PANDORA_FUZZ_SECONDS` (600 par
  défaut).
- Corpus initial, généré en code (pas de fichiers de 5 Mo dans git) : export valide d'un monde échantillon avec un
  événement de chaque type, démo, et les cas d'ADR-0014 (identifiants en double, `ObjectId` < `FIRST_RUNTIME_OBJECT_ID`,
  époques hors plage, `MAX_BYTES` et `MAX_BYTES + 1`, clé inconnue à chaque niveau, `NaN`, `1e400`, imbrication de 129
  niveaux, origine `Simulation`, versions 0 et 2, format faux, nombre de 4 999 000 chiffres, chaîne de 4,9 Mo,
  10 001 événements).
- Mutations : inversion de bit, octet remplacé par un octet sensible (`{ } [ ] " , : - . e 0 \0 0xFF`), insertion,
  suppression, duplication ou troncature d'une plage, croisement de deux entrées. Mutations JSON sur une entrée
  valide : nombre remplacé par une valeur extrême (±0, ±1e308, 5e-324, `u64::MAX`, 2⁵³ + 1), chaîne vide, longue ou
  Unicode, clé retirée ou ajoutée, élément de tableau dupliqué (identifiants en double), imbrication accrue.
- Pour chaque entrée : `catch_unwind(AssertUnwindSafe(|| parse(..)))` et durée mesurée (`Instant`). Panique, ou
  durée > 1 s : entrée écrite dans `measurements/p8/fuzz-failure-<graine>-<n>.bin`, et échec. Un chien de garde
  (fil séparé, battement atomique) écrit l'entrée en cours et appelle `abort` si une entrée dépasse 10 s (vrai
  blocage).
- Deux exécutions de 10 min (§ 6.1) : profil `test` (contrôles de débordement actifs) et `--release` (le produit).

### 2.6 Fichier de démo (question 6) : livré en P8

`data/scenarios/demo-meteor-moon.pandora.json` est **livré en P8 (P8f)** :
1. il ne peut être produit que par l'export, qui est P8 ; U4 (ui-dev) n'a pas le droit d'écrire dans `world` ni dans
   `sim-cli` ;
2. il sert de preuve EF-31 sur la démo et de test du format (lecture du fichier versionné à chaque exécution de la
   suite) ;
3. il est généré par une commande, pas écrit à la main (`pandora-sim scenario export --neutral-build`, § P8c), et un
   test `#[ignore]` sur le jeu complet vérifie qu'une régénération donne les mêmes octets (f3).

Contenu : T0 = 820 497 600 s TDB (2026-01-01 00:00), `present_tdb_s` = T0, jeu `"full"` (le produit livré a toujours
le jeu complet, ADR-0019 point 5), un seul événement de l'utilisateur (le `spawn-body` visé de la démo, enregistré à
T0 pour l'époque T0 + 10 j), aucun impact (détecté au rejeu). `build_id` = `""` : le fichier n'est lié à aucun build,
donc aucun avertissement `OtherBuild` au chargement de la démo (CA-46 : joué sans intervention). U4 l'ouvre par
`DataRoot`.

### 2.7 CA-54 volet P8 (question 5)

Test `crates/world/tests/p8f_ca54_scenario.rs`, sur le modèle de `p7_ca54_extensible.rs`. Tout est défini **dans le
fichier de test** :
- une catégorie factice `probe-test` (rôle `TestMass`, propriété `radius`) ;
- un type d'événement factice `spawn-probe-test` (schéma 1, `created_object_ids`, `assign_object_ids`, `validate`
  avec id ≥ premier id d'exécution, `apply` → `Change::AddObject`).

Registres = `content::builtin()` plus ces deux enregistrements. Monde échantillon, saisie du `spawn-probe-test`,
avance, export par fichier, relecture, `from_scenario`, avance jusqu'au même instant. Critères : l'objet existe, de
catégorie `probe-test`, `state_of` est `Some` (sélectionnable), même hachage. Contre-épreuve : le même fichier lu avec
`builtin()` seul est refusé (`Event(UnknownKind)`) et un monde courant reste intact.

**Preuve « 0 ligne de noyau »** : ce fichier est **commité seul**, après la fusion des vagues 1 à 3. La sortie de
`git show --stat <commit>` (un seul fichier sous `crates/`) et celle du test sont archivées dans
`measurements/p8/ca54-diff.txt`. Le test `the_core_names_no_category` (P7) reste vert.

## 3. Écarts constatés et décisions mineures

### 3.1 Écarts entre contrat d'API, ADR et code

| # | Constat | Résolution |
|---|---|---|
| E1 | Contrat : `World::from_scenario(reg, root, ds, s, cfg) -> Result<Self, _>`. Cette signature ne dit pas quel jeu de masses-tests charger et ne rend pas les avertissements (empreintes) | `from_scenario(reg, &SolarBuild, s, progress) -> Result<(World, Vec<ImportWarning>), _>` (§ 2.2) |
| E2 | Contrat : `to_scenario(&self) -> Scenario`. Le monde ne connaît ni la version, ni le build, ni la vitesse du temps, ni la pause, ni la vue, ni la date affichée | `to_scenario(&self, &ScenarioMeta) -> Result<Scenario, _>` |
| E3 | `Scenario` (squelette L0) : pas de jeu de masses-tests ni de date affichée ; `sha256` sérialisé en 32 entiers ; pas de `deny_unknown_fields` sur `Scenario`, `Settings`, `ViewState`, `EventEnvelope`, `Region`, `UniversePos`, alors qu'ADR-0014 l'exige | § 2.1 (Q2) ; `deny_unknown_fields` ajouté (P8a) |
| E4 | `World::new_with_factory` jette `InitialConditions.digests` ; rien ne les lit. La phrase d'ADR-0019 « un scénario rejoué sur une autre génération est détectable » est donc fausse | P8b0 et P8b ; amendement A-19 |
| E5 | La dérivation des masses-tests lit les éphémérides des nœuds de départ (`massive_state_at` → `initial_conditions`), parfois d'une autre année que T0, sans les ajouter aux empreintes | P8b0 |
| E6 | `EventLog::with` recopie tout le vecteur à chaque insertion (enveloppes et charges clonées) ; `with_event_log` l'appelle n fois → O(n²) : environ 5 × 10⁷ clonages pour 10⁴ événements, donc un blocage | `EventLog::from_envelopes` en O(n log n), employé par `with_event_log` (P8a, P8b) |
| E7 | `ImportLimits` n'a ni les générateurs connus ni le build courant : ENF-23 et `OtherBuild` ne peuvent pas être produits par `parse` | Champs `known_generators`, `current_build_id` ajoutés |
| E8 | `HostCommand::Export(PathBuf)` et `Import(PathBuf)` existent déjà (refusés par `unavailable`) et sont construits par `app/src/dispatch.rs`. `HostNotice` est filtré **exhaustivement** dans `app/src/product.rs`, donc une variante de notice en plus casserait `app` (crate de ui-dev) | Aucune variante de `HostNotice` ajoutée : `Imported(warnings)`, `Exported(path)`, `Rejected`, `Progress` suffisent. Variante de **commande** `ExportWithView` ajoutée (aucun `match` sur `HostCommand` dans `app`). Vue importée exposée par un accesseur (§ P8d) |
| E9 | L'hôte (`world`) ne connaît ni `i18n::keys::ALL` (le graphe interdit `world` → `i18n`, contrat § i18n) ni le commit du build (`app` et `sim-cli` ont leur `build.rs`, pas `world`) | `HostHandle::set_scenario_config` ; valeurs par défaut `CARGO_PKG_VERSION`, `build_id` = `"unknown"`, aucune clé, aucun générateur (§ P8d) ; appel en U4 |
| E10 | `ImportError::message_key` et `message_args` sont `unimplemented!()` | P8a |
| E11 | `world.rs`, `scenario/src/{lib,parse,write}.rs`, `sim-cli/src/scenario_cmd.rs` portent des attributs de squelette (`#![expect(unused_variables)]`, `#![allow(dead_code, …)]`). Une fois les corps écrits, un `expect` non rempli fait échouer clippy `-D warnings` | Retirés par le sous-lot qui remplit le fichier |
| E12 | Spec § 6.1 : P8 = 1,5 j | Plan : 2,5 j (hôte, CLI, correctif des empreintes, fuzz maison, fichier de démo). À accepter par l'orchestrateur (même cas que Q2 de P6) |
| E13 | ADR-0014 point 2 cite `UnknownMessageKey`, mais aucune charge utile d'E1.1 ne contient de `MessageKey` | Variante gardée (contrat) ; les clés lues sont contrôlées par `EventType::validate` à partir de `known_message_keys` (contexte d'import) |

### 3.2 Décisions mineures prises

Fuzz maison (§ 2.5) ; démo livrée en P8 avec `build_id` vide (§ 2.6) ; pas de repli sur l'échantillon à l'import ;
`solar_1pn = false` refusé ; régions de l'ancre exportées ; `MAX_EVENTS` = 10 000 et les autres bornes du § 2.1 ;
écriture `<fichier>.<pid>.tmp` puis renommage (`std::fs::rename` remplace la cible existante sous Windows,
`MoveFileExW` avec `MOVEFILE_REPLACE_EXISTING`, d'après la documentation de la bibliothèque standard) ; JSON indenté ;
empreintes comparées comme un ensemble par chemin (ordre indifférent), avertissements triés par chemin ; CLI
`scenario export` qui saisit tout le script **à T0** (ajout seul), puis avance éventuellement jusqu'à
`--present-days` ; `GENERATOR_ID` de `procgen` passé en `known_generators` par la CLI.

### 3.3 Amendements proposés (texte à insérer par l'orchestrateur après acceptation, Q2)

**A-14, ADR-0014, après le point 1 :**

> **Amendement (2026-11-13, lot P8, accepté le …).** Le format v1 ajoute : `present_tdb_s` (date affichée à l'export,
> dans [`t0_tdb_s`, fin de plage]) ; `test_mass_set` (`"full"`, `"sample"` ou `null`, jeu de masses-tests dont le
> monde a été construit ; l'import charge ce jeu, sans repli) ; empreintes écrites `{ "path", "sha256": "<hex>" }`.
> `build_id` vide = fichier non lié à un build (aucun avertissement « autre build »). Les régions exportées sont celles
> de l'ancre ; `settings.solar_1pn` vaut `true` en E1.1. Bornes : `MAX_EVENTS` = 10 000, 64 empreintes, 64
> générateurs, 64 régions, textes de 256 caractères au plus. `World::from_scenario` reçoit un `SolarBuild` et rend
> les avertissements ; `World::to_scenario` reçoit les métadonnées que le monde ne connaît pas. Le fuzz de
> `scenario::parse` est un fuzzer à mutations sans dépendance, dans un test (`cargo-fuzz` exige une toolchain
> nightly) ; règle de migration : plan-p8.md § 2.1.

**A-19, ADR-0019, dans « Conséquences », la phrase « `InitialConditions.digests` porte les empreintes des `.bin`, donc
un scénario rejoué sur une autre génération est détectable (ADR-0014, ENF-08) » devient :**

> `InitialConditions.digests` porte les empreintes de `sources.json`, de `bodies.json`, des fichiers d'éphémérides
> lus (année de T0 et années des nœuds de départ de la dérivation des masses-tests), de l'index et du `.bin` de
> l'année de T0. Le monde les conserve (`World::data_digests`), `to_scenario` les exporte et `from_scenario` les
> compare chemin par chemin : un écart donne l'avertissement `DataDigestMismatch`, jamais un refus (ADR-0014 point 3).
> _(Amendé le …, lot P8 : avant P8, ces empreintes n'étaient lues par aucun code.)_

## 4. Sous-lots

| # | Contenu | Fichiers possédés (physics-dev) | Dépend de | Parallèle avec | Est. (j) |
|---|---|---|---|---|---|
| P8a | Format, analyse, validation, migration, écriture, erreurs à clé ; journal O(n log n) ; clés i18n de `scenario` | `scenario/src/*`, `scenario/tests/*` (nouveaux), `events/src/{envelope,log}.rs`, `model/src/region.rs` (1 ligne), `coords/src/universe_pos.rs` (1 ligne), `i18n/src/keys/scenario.rs`, `i18n/locales/{fr,en}/errors-scenario.ftl` | — | P8b0 | 0,5 |
| P8b0 | Empreintes conservées, éphémérides de la dérivation | `world/src/region/testmass_start.rs`, `world/src/solar_build.rs`, `world/src/world.rs` (champ, accesseur), `world/tests/p8b0_digests.rs` | — | P8a | 0,25 |
| P8b | `to_scenario`, `from_scenario`, avertissements, refus | `world/src/world_scenario.rs` (nouveau), `world/src/world.rs` (retrait des bouchons), `world/src/world_events.rs` (`with_event_log`), `world/src/snapshots.rs` (accesseur), `world/src/error.rs`, `world/src/lib.rs`, `world/tests/p8b_*.rs` | P8a, P8b0 | P8e | 0,5 |
| P8e | Fuzzer et corpus | `world/tests/p8e_fuzz_import.rs` (nouveau, seul fichier) | P8a | P8b | 0,25 |
| P8c | CLI `scenario export / run / check` | `sim-cli/src/scenario_cmd.rs`, `sim-cli/src/events_cmd.rs` (visibilité, en-tête de rapport généralisé), `sim-cli/tests/p8c_scenario_cli.rs` | P8b | P8d | 0,25 |
| P8d | Hôte : `Export`, `ExportWithView`, `Import`, configuration | `world/src/host.rs`, `world/src/host/scenario.rs` (nouveau), `world/tests/p8d_host_scenario.rs` | P8b | P8c | 0,5 |
| P8f | Fichier de démo, preuves de bout en bout, CA-54, mesures | `data/scenarios/demo-meteor-moon.pandora.json` (nouveau), `world/tests/p8f_demo_scenario.rs`, `world/tests/p8f_ca54_scenario.rs`, `measurements/p8/` | tous | — | 0,25 |

Règles communes : tests écrits d'abord et **vus en échec** (sortie d'échec citée dans le compte rendu de l'agent) ;
aucune horloge hors de `host.rs`, `host/` et des fichiers de test ; fonctions < 50 lignes, fichiers < 800 lignes ;
aucune nouvelle dépendance (`Cargo.toml` inchangés, `Cargo.lock` inchangé) ; `det_math` pour toute puissance (aucune
n'est prévue) ; chaque erreur visible porte une clé i18n et ses arguments ; aucune valeur attendue d'un test existant
n'est modifiée, et en particulier aucun hachage (`p4b_product_path_golden`, `fbee5e40…`, CA-23) ; agents :
`cargo nextest run -p <crate> --locked`, clippy des crates déterministes avec `-F clippy::disallowed_methods`,
`cargo fmt --check`.

### P8a. Format, analyse, écriture

**Fichiers.** `scenario/src/{format,parse,validate,migrate,write,error,lib}.rs` ; nouveau `scenario/src/digest_hex.rs`
(module serde, encodage hexadécimal écrit à la main, ≈ 30 lignes, aucune dépendance) ; `events/src/envelope.rs`
(`#[serde(deny_unknown_fields)]` sur `EventEnvelope`) ; `events/src/log.rs` (`from_envelopes`) ;
`model/src/region.rs` et `coords/src/universe_pos.rs` (`#[serde(deny_unknown_fields)]`) ; `i18n/src/keys/scenario.rs`,
`i18n/locales/{fr,en}/errors-scenario.ftl` ; tests `scenario/tests/{p8a_format,p8a_refusals,p8a_write}.rs` (registres
factices définis dans les tests : `scenario` n'a pas `content` en dépendance) et test unitaire de `log.rs`.

**API.**

```rust
// format.rs : § 2.1, plus
pub struct ImportLimits<'a> {
    pub t_min_tdb_s: f64, pub t_max_tdb_s: f64,          // world::time::RANGE_MIN_TDB_S / RANGE_MAX_TDB_S (appelant)
    pub first_runtime_object_id: u64,                    // data::FIRST_RUNTIME_OBJECT_ID
    pub known_message_keys: &'a [&'a str],               // i18n::keys::ALL (app) ; &[] ailleurs
    pub known_generators: &'a [(&'a str, u32)],          // E1.1 : [(procgen::GENERATOR_ID, GENERATOR_VERSION)]
    pub current_build_id: &'a str,
}
pub enum ImportWarning { DataDigestMismatch { path: String }, GeneratorVersion { generator: String, saved: u32, current: u32 },
                         OtherBuild { saved: String } }   // inchangé
// error.rs
pub enum ImportError { TooLarge, Io(String), Syntax(String), UnknownFormat, UnsupportedVersion(u32), Invalid(String),
    DuplicateId(String), IdCollision(u64), EpochOutOfRange(f64), UnknownMessageKey(String), Event(EventError),
    // Model(ModelError) : retirée à la revue P8 (m5), jamais construite par `parse`.
    /* nouveaux */ LimitExceeded { what: &'static str, max: usize }, NonFinite(String), SimulationEvent(u64),
    UnknownGenerator(String) }
pub enum ExportError { Io(String), NonFinite(String), /* nouveau */ TooLarge { bytes: u64 },
    /* revue (m4) */ LimitExceeded { what: &'static str, max: usize } }   // mêmes bornes qu'à l'import
impl ImportError { pub fn message_key(&self) -> &'static str; pub fn message_args(&self) -> Vec<(String, String)>; }
impl ExportError { pub fn message_key(&self) -> &'static str; pub fn message_args(&self) -> Vec<(String, String)>; }
// parse.rs : read_file, parse (signatures du contrat) ; migrate.rs : pub(crate) fn migrate(v: Value, from: u32) -> Result<Value, ImportError>
// write.rs : pub fn to_bytes(s: &Scenario) -> Result<Vec<u8>, ExportError> (finis, taille) ; write_file (contrat)
// events/src/log.rs
impl EventLog {
    /// Même résultat que des `with` successifs (époques normalisées, -0.0 -> 0.0 ; DuplicateId, DuplicateSeq ; ordre des
    /// clés), en O(n log n) : tri stable par EventKey puis contrôle des doublons par BTreeSet.
    pub fn from_envelopes(events: Vec<EventEnvelope>) -> Result<Self, EventError>;
}
```

Clés (`message_key`), enregistrées dans `i18n/src/keys/scenario.rs` et dans les deux `.ftl` : `scenario-too-large`
(`max_bytes`), `scenario-io` (`detail`), `scenario-syntax` (`detail` : ligne et colonne de `serde_json`),
`scenario-unknown-format`, `scenario-unsupported-version` (`version`, `current`), `scenario-invalid` (`detail`),
`scenario-duplicate-id` (`id`), `scenario-id-collision` (`id`, `first_runtime`), `scenario-epoch-out-of-range`
(`t_tdb_s`), `scenario-unknown-message-key` (`key`), `scenario-event-invalid` (`cause` = clé de l'`EventError`),
`scenario-limit-exceeded` (`what`, `max`), `scenario-non-finite` (`field`),
`scenario-simulation-event` (`id`), `scenario-unknown-generator` (`generator`), `scenario-export-io` (`detail`),
`scenario-export-non-finite` (`field`), `scenario-export-too-large` (`bytes`, `max_bytes`), `scenario-export-limit-exceeded` (`what`, `max`, revue m4). Avertissements, avec la
même règle : `scenario-warning-data-digest` (`path`), `scenario-warning-generator-version`, `scenario-warning-other-build`
(méthode `ImportWarning::message_key` / `message_args`, ajoutée dans `format.rs`).

**Tests d'abord.**

| # | Test (fichier) | Critère |
|---|---|---|
| a1 | `a_scenario_roundtrips_through_bytes_exactly` (`p8a_format`) : `Scenario` complet (vue, 2 événements factices, f64 5e-324, 1.7976931348623157e308, 0.1, époque -0.0) → `to_bytes` → `parse` → égal ; `to_bytes` deux fois → mêmes octets ; empreinte en hex minuscule de 64 caractères | Égalité de valeur et d'octets (EF-31) |
| a2 | `max_bytes_is_accepted_and_one_more_is_refused` (`p8a_refusals`) : scénario valide complété par des espaces jusqu'à 5 000 000 octets puis 5 000 001, par `parse` et par `read_file` ; fichier de 6 Mo par `read_file` | Accepté ; `TooLarge` ; `TooLarge` (EF-32, ADR-0014 § Preuves P8) |
| a3 | `header_refusals` : format autre, version 0 et 2, version absente ou texte, document vide, non-objet | `UnknownFormat`, `UnsupportedVersion(0/2)`, `Syntax` |
| a4 | `unknown_fields_are_refused_at_every_level` : clé inconnue à la racine, dans `settings`, `view`, `view.camera`, une région, une enveloppe ; doublon de champ typé ; doublon de clé dans une charge → dernière valeur gardée | `Syntax` ; `Syntax` ; comportement constaté et figé (§ 2.4) |
| a5 | `non_finite_and_out_of_range_numbers_are_refused` : `NaN`, `Infinity`, `1e400`, `-1e400` dans `t0`, une époque, `warp`, la vue ; `warp` ≤ 0 ; époque < `t0`, > `t_max` ; `t0` hors plage ; `present` < `t0` | `Syntax` ou `NonFinite` (les deux acceptés, **NON VÉRIFIÉ** : ce que fait `serde_json` sur `1e400`) ; `Invalid` ; `EpochOutOfRange` (ENF-19) |
| a6 | `identifiers_are_unique_and_above_the_runtime_floor` : `EventId` en double, `seq` en double, même `ObjectId` créé par deux apparitions factices, `ObjectId` < `first_runtime` | `DuplicateId` ×3, `IdCollision` (ADR-0014 point 2) |
| a7 | `events_are_known_migrated_and_validated` : type inconnu ; schéma 3 pour un type de schéma 2 ; schéma 1 → `migrate` appelée, charge transformée, enveloppe en schéma 2 ; `validate` en échec ; origine `Simulation` ; le contexte d'import a un magasin vide et les `known_message_keys` des limites (assertion dans le type factice) | `Event(UnknownKind)`, `Event(UnsupportedVersion)`, succès, `Event(InvalidPayload)`, `SimulationEvent` (ADR-0021 règle 8) |
| a8 | `size_limits_are_enforced` : 10 001 événements, 65 empreintes, 65 générateurs, 65 régions, texte de 257 caractères, imbrication de 129 niveaux dans une charge | `LimitExceeded` ×5 ; `Syntax` (limite de récursion) |
| a9 | `warnings_follow_enf23_and_build_rules` : générateur connu, autre version ; générateur inconnu ; `build_id` autre ; `build_id` vide | `GeneratorVersion` ; `UnknownGenerator` ; `OtherBuild` ; aucun avertissement (ENF-23) |
| a10 | `pathological_inputs_return_quickly` : nombre de 4 999 000 chiffres, chaîne de 4,9 Mo, 200 000 `[` | Refus en < 1 s chacun (profil `test`). Échec → ajouter avant la lecture typée un balayage qui refuse tout jeton numérique de plus de 64 caractères (`LimitExceeded { what: "number-length", max: 64 }`) |
| a11 | `view_and_regions_are_checked` : quaternion de norme 1,01 ; `RegionId` non croissants ; `offset_m` NaN | `Invalid`, `Invalid`, `Syntax` ou `NonFinite` |
| a12 | `every_error_has_a_key_and_its_arguments` : chaque variante d'`ImportError`, d'`ExportError` et d'`ImportWarning` → clé de la liste ci-dessus, arguments nommés comme dans les `.ftl` | Exact (EF-32 « refus avec message ») ; le test de parité d'`i18n` passe |
| a13 | `write_is_atomic_and_refuses_bad_content` (`p8a_write`) : NaN dans `warp` ; contenu de plus de `MAX_BYTES` ; dossier absent ; fichier cible existant puis écriture refusée → cible intacte, aucun `.tmp` restant ; écriture réussie qui remplace une cible existante | `NonFinite`, `TooLarge`, `Io` ; octets de la cible inchangés ; remplacement (ADR-0014 point 4) |
| a14 | `from_envelopes_equals_successive_with` (`log.rs`) : 1 000 enveloppes mélangées, doublons d'id et de seq, -0.0 ; 10 000 enveloppes | Même `EventLog`, mêmes erreurs ; < 1 s (indicatif, profil `test`) |

**Fin.** `cargo nextest run -p pandora-scenario -p pandora-events -p pandora-model -p pandora-coords -p pandora-i18n
--locked` ; clippy des crates déterministes avec `-F clippy::disallowed_methods` ; `cargo fmt --check`.

### P8b0. Empreintes conservées et éphémérides de la dérivation

**Fichiers.** `world/src/region/testmass_start.rs`, `world/src/solar_build.rs`, `world/src/world.rs` ; test
`world/tests/p8b0_digests.rs`.

**Comportement.**
1. `massive_state_at` rend aussi l'empreinte du fichier d'éphémérides lu (`ic.digests.last()`, chemin
   `data/ephemeris/<année>.json`). Elle est remontée par un collecteur privé `&mut Vec<FileDigest>` le long de
   `ring_propagator` et des fonctions privées. **Les signatures publiques de `propagate_test_masses*` et de
   `derive_test_mass_states` ne changent pas** (elles passent un collecteur jetable).
2. `derive_from_year` (pub(crate)) rend `(Vec<DerivedTestMass>, Vec<FileDigest>)`. `solar_initial_conditions` ajoute
   ces empreintes à `init.digests` après l'index et le `.bin`, puis **dédoublonne par chemin** en gardant la première
   occurrence.
3. `World` gagne `pub(crate) data_digests: Vec<FileDigest>`, posé dans `new_with_factory` depuis `init.digests`, vide
   pour `from_parts`, et l'accesseur `pub fn data_digests(&self) -> &[FileDigest]`. `jump_to` le renouvelle sans code
   de plus (il reconstruit le monde par `new_solar_with_categories`).
4. Aucun état ni aucune trajectoire ne change : seule une liste de chaînes s'allonge.

**Tests d'abord.**

| # | Test | Critère |
|---|---|---|
| g1 | `the_world_keeps_the_digests_of_every_file_it_read` : `new_solar` sur l'échantillon à T0 = 2026-01-01 → `sources.json`, `bodies.json`, `ephemeris/2026.json`, index, `testmasses/2026.bin`, plus les années des nœuds de départ ; chemins uniques ; chaque SHA-256 recalculé sur le fichier | Égalité exacte |
| g2 | `derivation_ephemerides_of_another_year_are_listed` : T0 choisi par l'agent pour qu'un groupe de l'échantillon parte de l'année précédente (lu par `start_epoch`, date et raison en commentaire) | `ephemeris/<Y−1>.json` présent (E5) |
| g3 | `jump_renews_the_digests` | Liste de la nouvelle date |
| g4 | `from_parts_world_has_no_digest` | Vide |
| g5 | Non-régression : `p4b_testmass_world` (comparaison `production.digests` ajustée **seulement** pour les empreintes de dérivation, justifié dans le compte rendu), `p4b_product_path_golden`, CA-23 | Hachages inchangés |

**Fin.** `cargo nextest run -p pandora-world --locked`, clippy, fmt.

### P8b. Monde : export et import

**Fichiers.** `world/src/world_scenario.rs` (nouveau : `ScenarioMeta`, `to_scenario`, `from_scenario`, comparaison
des empreintes, contrôles) ; `world/src/world.rs` (retrait des deux bouchons et de `#![expect(unused_variables)]`) ;
`world/src/world_events.rs` (`with_event_log` construit le journal par `EventLog::from_envelopes`) ;
`world/src/snapshots.rs` (`pub(crate) fn anchor_regions(&self) -> Arc<Vec<Region>>` sur `SnapshotRing`) ;
`world/src/error.rs` ; `world/src/lib.rs` (exports) ; tests `world/tests/{p8b_roundtrip,p8b_refusals}.rs`.

**API.** § 2.2, plus :

```rust
// error.rs
WorldError::Scenario(ImportError)            // clé : celle de l'ImportError
WorldError::Export(ExportError)              // clé : celle de l'ExportError
WorldError::ScenarioUnsupported              // "world-scenario-unsupported" : monde non construit depuis data/
WorldError::ScenarioMismatch { what: &'static str } // "world-scenario-mismatch", arg what ∈ {regions, solar-1pn, test-mass-set}
```

**Comportement de `from_scenario`** : (1) `s.test_mass_set` = jeu de `build.test_masses` (les deux absents
compris), sinon `ScenarioMismatch("test-mass-set")` ; (2) `s.settings.solar_1pn`, sinon `ScenarioMismatch("solar-1pn")` ;
(3) `new_solar(reg, build, s.t0_tdb_s, progress)` (date hors des données → `Data`) ; (4) `s.regions` égales aux régions
du monde neuf, sinon `ScenarioMismatch("regions")` ; (5) `with_event_log(EventLog::from_envelopes(s.events.clone())?)` ;
(6) avertissements `DataDigestMismatch` pour chaque chemin de l'union dont l'empreinte diffère ou manque d'un côté,
triés par chemin. `to_scenario` : `data_digests` vide ou régions de l'ancre différentes d'une seule région solaire →
`ScenarioUnsupported`.

**Tests d'abord** (échantillon ; aides reprises de `p6f_determinism.rs` et `p5a_common`) :

| # | Test | Critère |
|---|---|---|
| b1 | `ef31_ca23_script_export_import_same_duration_same_hash` : script CA-23, 10 ans, export à `t_end` par fichier, import, avance à `t_end` | `state_hash` égal ; compteurs égaux ; impacts et `tidal-warning` redétectés (époque, charge, rapport égaux) ; journaux égaux hors id et `seq` de simulation ; **0** `Simulation` dans le fichier (EF-31, ADR-0021 règle 8) |
| b2 | `ef31_export_mid_run_keeps_future_events` : export à `t0` + 3 ans (événements futurs au journal) | Hachage égal à `t_end` |
| b3 | `ef31_export_after_rewind_and_cancel` : `Rewind` à 2 ans, export, import ; puis `Cancel` d'un `modify-body`, export, import | Hachages égaux à l'exécution directe ; événement annulé absent du fichier, événement `Skipped` présent (ADR-0021 preuves 7 et 16) |
| b4 | `ef31_demo_fixture_roundtrip` : journal de la démo, 0,1 an | Un impact, hachage égal |
| b5 | `imported_world_hash_does_not_depend_on_threads_or_cache` : import à 1 et 6 fils, politique par défaut et ancre seule | Hachage égal (ENF-08) |
| b6 | `export_is_idempotent` : export → fichier → import → export, mêmes métadonnées | Octets identiques |
| b7 | `from_scenario_refusals` : régions (niveau, origine, nombre), `solar_1pn = false`, jeu « sample » face à un build sans index (et l'inverse), `t0` hors des données, événement avant l'ancre, enveloppe `Simulation` construite en mémoire ; un monde A existant garde hachage, journal et instant | `ScenarioMismatch(..)`, `Data`, `EventBeforeAnchor`, `SimulationEventImported` ; A inchangé (ENF-19) |
| b8 | `digest_differences_are_warnings_not_refusals` : une empreinte altérée, une retirée, une ajoutée | Trois `DataDigestMismatch`, chemins exacts, monde construit |
| b9 | `worlds_not_built_from_data_cannot_be_exported` : monde `from_parts` | `ScenarioUnsupported` |
| b10 | `regions_exported_are_those_of_the_anchor` : `set-fidelity` vers figé puis retour, export, import | Régions N-corps dans le fichier ; hachage égal |
| b11 | `export_after_a_confirmed_jump_uses_the_new_anchor` | `t0_tdb_s` = date du saut ; import et hachage égaux |
| b12 | `ten_thousand_events_import_in_under_a_second` (`#[ignore]`, release) : 10 000 `modify-body` futurs | `from_envelopes` + `with_event_log` < 1 s ; `measurements/p8/import-size.md` |

**Fin.** `cargo nextest run -p pandora-world --locked`, clippy, fmt.

### P8e. Fuzzer et corpus

**Fichier.** `world/tests/p8e_fuzz_import.rs` (seul fichier ; découpé en sous-modules `#[path]` sous
`world/tests/p8e_fuzz/` si le fichier dépasse 400 lignes). Conception : § 2.5.

**Tests d'abord.**

| # | Test | Critère |
|---|---|---|
| e1 | `p8e_corpus_cases_are_refused_with_their_key` : chaque cas d'ADR-0014 du corpus | Clé attendue par cas (table dans le test) |
| e2 | `p8e_fuzz_smoke_fixed_seed` : graine fixe, 3 000 entrées mutées (nombre fixe, pas de durée) | 0 panique ; nombres d'acceptés et de refus par clé identiques d'une exécution à l'autre (déterminisme du fuzzer) |
| e3 | `p8e_valid_corpus_entries_build_or_refuse_cleanly` : chaque entrée du corpus acceptée par `parse` → `from_scenario` (échantillon) | `Ok` ou `Err`, jamais de panique |
| e4 | `p8e_fuzz_import_ten_minutes` (`#[ignore]`) : durée et graine par variables d'environnement ; écrit `measurements/p8/fuzz-import-<profil>.md` (graine, durée, entrées, acceptées, refus par clé, durée maximale et p99 par entrée, commit, machine, profil) et `fuzz-import-<profil>.csv` (minute, entrées, maximum en ms) | 0 panique, maximum ≤ 1 s, durée ≥ 600 s, **chaque variante d'`ImportError` atteinte au moins une fois** sauf `Io`, `UnknownMessageKey` et `NonFinite` (inatteignables par `parse` sur des octets : lecture de fichier, aucune charge qui porte une clé, JSON sans NaN ni Infinity ; `NonFinite` est une défense) ; la variante `Model`, jamais construite, a été retirée à la revue (m5), au moins une entrée acceptée (CA-72) |

**Fin.** `cargo nextest run -p pandora-world --locked -E 'test(p8e_)'`, clippy, fmt.

### P8c. CLI `pandora-sim scenario`

**Fichiers.** `sim-cli/src/scenario_cmd.rs` (sous-commandes clap, retrait de `#![expect(unused_variables)]`) ;
`sim-cli/src/events_cmd.rs` : `Entry`, `TestMasses`, `parse_script`, `build_world`, `play` passent `pub(crate)` ;
`report_value(args, ..)` reçoit un `RunHeader { threads, testmasses, t0 }` au lieu de `&Args`. **La sortie de
`events` ne change pas d'un octet** (`p6f_events_cli.rs` vert). Test `sim-cli/tests/p8c_scenario_cli.rs`.

```text
pandora-sim scenario export --data <racine> --t0 <TDB s> --script <json> --testmasses full|sample --threads <n>
                            [--present-days <f64 >= 0>] [--neutral-build] --out <fichier.pandora.json>
  monde à T0, toutes les entrées du script saisies à T0 pour leur époque (ajout seul), avance jusqu'à
  t0 + present-days (0 par défaut), to_scenario (app_version = CARGO_PKG_VERSION, build_id = PANDORA_GIT_COMMIT
  ou "" avec --neutral-build, settings { true, 1, true }, view None), write_file.
pandora-sim scenario run --data <racine> --file <fichier> --years <f64> --threads <n> [--out <json>]
  read_file (limites : plage de time.rs, FIRST_RUNTIME_OBJECT_ID, aucune clé, [(procgen)], build courant), index du
  jeu désigné, from_scenario, avance jusqu'à t0 + years ; sortie = celle de `events` (`pandora-events/1`) plus
  "warnings" : [clés].
pandora-sim scenario check --file <fichier>
  parse seul ; sortie JSON { "ok", "warnings" } ou { "ok": false, "key", "args" } ; code 1 si refus.
```

**Tests d'abord.**

| # | Test | Critère |
|---|---|---|
| c1 | `export_then_run_gives_the_events_hash` : démo, échantillon, 0,1 an : `events` contre `scenario export` puis `scenario run` | Même `state_hash`, mêmes compteurs (EF-31, CLI) |
| c2 | `check_reports_keys` : fichier valide ; fichier de 5 000 001 octets ; version 2 | Code 0 ; code 1 avec `scenario-too-large` ; code 1 avec `scenario-unsupported-version` |
| c3 | `export_is_reproducible` : deux exports ; `--neutral-build` | Octets identiques ; `"build_id": ""` |
| c4 | Non-régression `p6f_events_cli.rs` | Inchangé |

**Fin.** `cargo nextest run -p pandora-sim-cli --locked`, clippy, fmt.

### P8d. Hôte

**Fichiers.** `world/src/host.rs` (`mod scenario;`, deux lignes dans `handle`, champs de `Shared`, méthodes de
`HostHandle`, retrait de `unavailable` s'il n'a plus d'appelant) ; `world/src/host/scenario.rs` (nouveau :
`Worker::export`, `Worker::import`) ; test `world/tests/p8d_host_scenario.rs`.

**API.**

```rust
pub enum HostCommand { /* existants */ Export(PathBuf), Import(PathBuf),
    /* nouveau */ ExportWithView { path: PathBuf, view: ViewState } }
#[derive(Debug, Clone)]
pub struct ScenarioConfig { pub app_version: String, pub build_id: String,
    pub known_message_keys: &'static [&'static str], pub known_generators: Vec<(String, u32)> }
// Default : CARGO_PKG_VERSION, "unknown", &[], vec![]
impl HostHandle {
    pub fn set_scenario_config(&self, c: ScenarioConfig);          // U4 l'appelle au démarrage
    pub fn imported_view(&self) -> Option<ViewState>;              // vue du dernier import réussi (U4)
}
```

**`Export(path)` / `ExportWithView`** : sous le verrou, `to_scenario(meta)` avec `present` = date présentée de
l'horloge, `warp` et `paused` de l'horloge, `view` ; verrou relâché ; `write_file` → `Exported(path)` ou
`Rejected { key, args }`.

**`Import(path)`**, sur le fil de l'hôte :
1. `read_file` + `parse` (sans verrou ; limites tirées de la configuration et des constantes) → refus = `Rejected`.
2. Verrou bref : registres (`world.registries`), configuration (`cfg`), origine de la région 0 de l'ancre.
3. Contrôle du facteur de temps (`SimClock::set_warp` à blanc) → refus = `Rejected` (`time-invalid-warp`).
4. `load_index_of(root, &ds.sources, set)` si un jeu est désigné → erreur de données = `Rejected`.
5. `Progress(0.0)` ; `World::from_scenario` hors verrou (fractions intermédiaires annoncées comme pour `Jump`).
6. **Option A de Q1** : avance du monde neuf jusqu'à `present_tdb_s` par tranches ≤ `SLICE_MAX_S`, hors verrou,
   `Progress` après chaque tranche, arrêt testé entre deux tranches (`shared.stop`). Option B : étape sautée.
7. Verrou : `*world = fresh` ; horloge `jumped_to(present)` (B : `t0`), puis facteur et pause du fichier ;
   `halted = false` ; `earliest_bits` = ancre ; `refresh` ; vue mémorisée ; `Imported(warnings)`.
8. `Progress(1.0)` toujours une fois la progression annoncée (succès ou échec). Tout échec entre 1 et 6 laisse le
   monde, le journal, l'horloge et le cache inchangés.

**Tests d'abord.**

| # | Test | Critère |
|---|---|---|
| d1 | `export_writes_user_events_and_clock_settings` | `Exported(path)` ; fichier lisible ; événements `User` seuls ; `warp`, `paused`, `present` de l'horloge |
| d2 | `import_replaces_the_world_and_resumes` : export après 2 ans avec un impact, monde changé, `Import` | `Imported` ; hachage = `from_scenario` + avance à `present` ; horloge à `present`, facteur et pause du fichier ; ancre = `t0` |
| d3 | `failed_imports_leave_everything_intact` : syntaxe, 5 000 001 octets, version 2, type inconnu, régions différentes, jeu complet absent (racine de test sans `full/`), facteur hors bornes | `Rejected` avec la clé attendue, aucun `Imported` ; hachage, journal, statuts, instant, horloge, `earliest_tdb_s` inchangés (EF-32, ENF-19) |
| d4 | `the_presenter_is_never_blocked_during_an_import` : import avec reprise de 2 ans, appels `latest_into` à 60 Hz pendant l'import | Durée maximale d'un appel < 50 ms ; image de l'ancien monde jusqu'à l'échange (ENF-19 « aucun blocage », ENF-20) |
| d5 | `export_with_view_and_imported_view_roundtrip` | Vue égale |
| d6 | `shutdown_during_an_import_resume_returns_within_two_slices` | Arrêt borné ; ancien monde gardé |
| d7 | `scenario_config_feeds_the_import_limits` : `build_id` configuré différent du fichier | `Imported([OtherBuild])` |

**Fin.** `cargo nextest run -p pandora-world --locked`, clippy, fmt.

### P8f. Démo, preuves de bout en bout, CA-54

**Fichiers.** `data/scenarios/demo-meteor-moon.pandora.json` (produit par la commande du § 6.2, jamais édité à la
main) ; `world/tests/p8f_demo_scenario.rs` ; `world/tests/p8f_ca54_scenario.rs` (**commit séparé**, § 2.7) ;
`measurements/p8/`.

**Tests d'abord.**

| # | Test | Critère |
|---|---|---|
| f1 | `p8f_demo_file_parses_with_one_user_event` | Version 1, `t0` = 820 497 600, jeu `full`, un `spawn-body` visé, 0 `Simulation`, `build_id` vide |
| f2 | `p8f_demo_file_roundtrips_on_the_sample` : le fichier avec `test_mass_set` remplacé en mémoire par `sample`, import deux fois, 0,1 an ; et la démo jouée comme `events` | Avertissements = exactement **4** `DataDigestMismatch` (et non 2 : la comparaison par chemin est symétrique) : `data/testmasses/full/{index.json,2026.bin}` (absents du monde) et `data/testmasses/{index.json,2026.bin}` (absents du fichier) ; un impact ; hachages égaux entre eux et à l'exécution directe (EF-30, EF-31) |
| f3 | `p8f_demo_file_matches_its_regeneration_on_the_full_set` (`#[ignore]`, jeu complet) | Octets du fichier = sortie de la commande du § 6.2 ; import sans avertissement |
| f4 | `p8f_ca54_fake_category_is_saved_and_reloaded` (§ 2.7) | Objet présent, catégorie `probe-test`, `state_of` `Some`, hachage égal ; contre-épreuve refusée, monde intact (CA-54, ENF-25) |

**Fin.** Barrière complète (orchestrateur) ; mesures du § 6.

## 5. Parallélisme et ordre

| Vague | Agent A | Agent B | Barrière |
|---|---|---|---|
| 1 | P8a | P8b0 | Suite complète, revue courte de l'API de `scenario` |
| 2 | P8b | P8e | Suite complète |
| 3 | P8c | P8d (réponse à Q1 requise) | Suite complète, revue |
| 4 | P8f (réponse à Q2 requise) | — | Suite complète, mesures, revue finale ; commit CA-54 seul |

Dans une vague, les deux agents n'ont **aucun fichier commun**. Fichiers repris d'une vague à l'autre : `world/src/world.rs`
(P8b0, puis P8b), `sim-cli/src/events_cmd.rs` (P8c seul). Les vagues 1 à 3 compilent un crate que l'autre agent
modifie (P8b0 compile `scenario`, P8e et P8c compilent `world`) : **une arborescence de travail (`git worktree`) par
agent**, fusion à la barrière, comme en P6. Ordre strict : P8a → P8b → P8c, P8d → P8f ; P8b0 → P8b ; P8a → P8e.

## 6. Protocoles de mesure

Machine de référence au repos, arbre propre, commit consigné, jeu complet présent (`data/testmasses/full/`) pour 6.2.

### 6.1 CA-72 : fuzz de l'import

- Exécution 1, profil `test` (contrôles de débordement actifs) :
  `PANDORA_FUZZ_SEED=1 PANDORA_FUZZ_SECONDS=600 cargo nextest run -p pandora-world --locked --run-ignored ignored-only
  -E 'test(p8e_fuzz_import_ten_minutes)' --no-capture`
- Exécution 2, produit : même commande avec `--release` et `PANDORA_FUZZ_SEED=2`.
- Sorties : `measurements/p8/fuzz-import-test.{md,csv}`, `measurements/p8/fuzz-import-release.{md,csv}` ; aucun
  fichier `fuzz-failure-*`.
- Critère (CA-72, ENF-19) : ≥ 600 s chacune ; 0 panique ; 0 entrée > 1 s ; variantes atteintes (e4).

### 6.2 EF-31 en CLI sur le jeu complet, et fichier de démo

- `cargo build --release --locked -p pandora-sim-cli`.
- CA-23 : `pandora-sim events --script crates/sim-cli/tests/fixtures/ca23-p6-script.json --years 10 --testmasses full
  --threads 6` (H_A) ; `pandora-sim scenario export --script <même> --testmasses full --out ca23.pandora.json` ;
  `pandora-sim scenario run --file ca23.pandora.json --years 10 --threads 6`, puis `--threads 1` (H_B, H_C).
- Démo : `pandora-sim scenario export --script crates/world/tests/fixtures/demo-meteor-moon.json --testmasses full
  --neutral-build --out data/scenarios/demo-meteor-moon.pandora.json`, puis deux `scenario run --file <démo> --years
  0.1`, comparés à `events --script <démo> --years 0.1 --testmasses full`.
- Sorties : `measurements/p8/ef31-cli-runs.txt` (JSON bruts) et `measurements/p8/ef31-summary.md` (commandes, commit,
  machine, hachages, verdict).
- Critère : H_A = H_B = H_C ; démo : trois hachages égaux, un impact ; compteurs égaux ; journaux égaux hors `EventId`
  et `seq` de simulation.

### 6.3 CA-54 volet P8

`git show --stat <commit CA-54>` et la sortie de `cargo nextest run -p pandora-world --locked -E 'test(p8f_ca54) |
test(the_core_names_no_category)'` dans `measurements/p8/ca54-diff.txt`. Critère : un seul fichier modifié sous
`crates/`, tests verts.

### 6.4 Indicatives

`measurements/p8/import-size.md` (b12) : `parse` d'un fichier de 5 Mo et de 10 000 événements, `from_envelopes`,
`with_event_log`, médiane de 5. Repère : chacun < 1 s.

## 7. Couverture

| Exigence | Sous-lot | Tests |
|---|---|---|
| EF-31 (export → import → même durée → état bit-identique) | P8a, P8b, P8c, P8f | a1, b1 (`ef31_ca23_script_export_import_same_duration_same_hash`), b2, b3, b4, b5, b6, b10, b11, c1, f2, § 6.2 |
| EF-32 (invalide, version inconnue, > 5 Mo → refus avec message, état intact) | P8a, P8b, P8d | a2 (`max_bytes_is_accepted_and_one_more_is_refused`), a3, a4, a12, b7, c2, d3 (`failed_imports_leave_everything_intact`) |
| ENF-19 (aucun code exécuté, aucun blocage ; malformés, géants, NaN, Infinity) | P8a, P8d, P8e | a5 (`non_finite_and_out_of_range_numbers_are_refused`), a8, a10, d4 (`the_presenter_is_never_blocked_during_an_import`), e1, e2, e4 ; revue « aucun chemin du fichier ouvert » |
| CA-72 (fuzz ≥ 10 min, 0 plantage, 0 blocage > 1 s, état intact) | P8e, P8f, P8d | e4 (`p8e_fuzz_import_ten_minutes`), § 6.1, d3 |
| CA-54 volet P8 / ENF-25 « sauvegardée, rechargée » | P8f | f4 (`p8f_ca54_fake_category_is_saved_and_reloaded`), § 6.3 |
| EF-30 (scénario livré) | P8f | f1, f2, f3 |
| ENF-23 (version de générateur → avertissement) | P8a | a9 (`warnings_follow_enf23_and_build_rules`) |
| ADR-0021 règle 8 et preuve 16 (P8) | P8a, P8b | a7, b1, b3 |
| ADR-0014 § Preuves P8 | P8a, P8b, P8e, P8f | a2, a3 à a11, b1, e4, f4 |
| ADR-0019 (empreintes) | P8b0, P8b | g1, g2, b8 |

## 8. Risques et points de revue

| Risque | Parade, point de revue |
|---|---|
| Import et original divergent (événement saisi à l'époque courante, visée recalculée, impact redétecté) | b1 à b4 sur le script CA-23 complet ; § 6.2 sur le jeu complet |
| Correctif des empreintes qui change un état | g5 : hachages inchangés ; seule une liste de chaînes change |
| Analyse lente sur une entrée pathologique (nombre géant, `float_roundtrip`) — **NON VÉRIFIÉ** | a10 ; parade définie (balayage à 64 caractères) |
| Chemin d'empreinte malveillant (`..\..\`) ouvert par erreur | Règle § 2.1 ; revue de `world_scenario.rs` et `host/scenario.rs` |
| Fuzzer non guidé par la couverture, branches non atteintes | Corpus par refus, critère « variantes atteintes » (e4) |
| Scénario qui crée 10⁴ corps massifs : simulation très lente après import | Non bloquant pour l'import (hôte par tranches, présentation libre) ; même effet qu'une saisie à la main ; accepté |
| Reprise longue (option A de Q1) sur un fichier de 100 ans | Progression, arrêt possible (d6), ancien monde affiché ; ordre de grandeur annoncé à l'owner |
| Fichier de démo périmé après un changement de données ou de format | f3 (`#[ignore]`, jeu complet), régénération par commande |
| Signatures du contrat modifiées (E1, E2, E7) | Alignement du contrat au § 9 |

## 9. Documents à aligner après le lot

- **`contrat-api-e1.1.md`** (solution-architect) : `scenario` (§ 2.1, `ImportLimits`, erreurs, `to_bytes`, bornes),
  `events` (`EventLog::from_envelopes`, `deny_unknown_fields`), `world` (`from_scenario`, `to_scenario`, `ScenarioMeta`,
  `data_digests`, variantes de `WorldError`, `HostCommand::ExportWithView`, `ScenarioConfig`, `set_scenario_config`,
  `imported_view`), `sim-cli` (`scenario`).
- **ADR-0014 et ADR-0019** : amendements A-14 et A-19 (§ 3.3), après la réponse de l'owner à Q2.
- **`workspace-e1.1.md`** : fichiers ajoutés (`scenario/src/digest_hex.rs`, `world/src/world_scenario.rs`,
  `world/src/host/scenario.rs`, `data/scenarios/`).
- **`sequences.md`** : séquence import / export de l'hôte (§ P8d).
- **`STATUS.md`, `SUIVIS.md`** (orchestrateur) : lignes « Avant P8 » closes ; charge 2,5 j (E12).

## 10. Clés i18n à enregistrer en U4

`world-scenario-unsupported`, `world-scenario-mismatch` (`what` : `regions`, `solar-1pn`, `test-mass-set`). Les clés
`scenario-*` sont enregistrées par P8a. Notices de l'hôte à afficher : `Imported` (avertissements
`scenario-warning-*`), `Exported`, `Rejected` (clé de l'erreur), `Progress` pendant la reprise.
