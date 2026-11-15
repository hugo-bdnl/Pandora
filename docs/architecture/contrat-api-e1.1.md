# Contrat d'API par crate — E1.1

_Version : 2026-11-15, révision 6 (livraison d'U3 et de R3, d'après le code `4fd26e8` : U3 A-20 à A-27 dans
`pandora-ui`, `pandora-app`, `pandora-world`, `pandora-model`, `pandora-i18n` ; R3 A-3 dans `pandora-data`, A-4 dans
`pandora-render`, `app::sky` ; `SelectedState::heliocentric` et `distance_to_sun_m` optionnels, écart antérieur
constaté) ; 2026-11-14, révision 5 (amendements U2 A-4 à A-9 dans `pandora-ui`, `pandora-app`, `pandora-navigation`,
`pandora-i18n` ; `HostHandle::state_of`, `clock`, `earliest_tdb_s`, `present_tdb_s` ; `WorldError::JumpDropsChanges` ;
`Modified { rule }` d'ADR-0024) ; 2026-11-13, révision 4 (amendements U1 A-1 à A-3 dans `pandora-navigation`) ; 2026-10-21, révision 3 (ajouts de R0 consignés : `coords`, `render`, `app::Driver`, écart provisoire de `lab` ;
révision 2 : corrections de la revue adverse M1 à M11, m1 à m9). Auteur : solution-architect (lot A0, spec 003). Arborescence, propriétaires et dépendances : [workspace-e1.1.md](workspace-e1.1.md)._

Règles :

- L0 recopie ces signatures dans les fichiers indiqués, corps `unimplemented!()`, docstrings d'une ligne. Les
  lots remplissent les corps ; **changer une signature publique** = demande à l'orchestrateur (elle peut toucher un
  autre propriétaire). Ajouter des éléments **privés** ou des modules internes est libre.
- Unités dans les noms (ADR-0003 conservé) : `_m`, `_m_per_s`, `_kg`, `_m3_per_s2`, `_tdb_s`, `_s`, `_rad`, `_w`, `_k`.
  Temps simulé : secondes TDB depuis J2000 TDB, `f64`.
- Erreurs : un type `…Error` par crate (`enum`, `Display`, `std::error::Error`), jamais de `panic!` sur une entrée
  externe. **Chaque type d'erreur fournit `fn message_key(&self) -> &'static str` et `fn message_args(&self) ->
  Vec<(String, String)>`** (aucune dépendance vers `model` ajoutée pour cela) ; `world` et `app` construisent le
  `MessageKey` des `HostNotice` à partir de ces deux fonctions ; l'UI traduit (EF-33) ; `Display` sert au journal seulement. Données externes (fichiers,
  scénarios) validées à la frontière (`data`, `scenario`).
- Immuabilité : `ObjectStore` et les événements sont des valeurs immuables partagées par `Arc` ; une modification
  produit une nouvelle valeur (ADR-0005 « état → nouvel état »). Les tableaux chauds de l'intégrateur restent mutables
  en place (performance), encapsulés dans `sim`.
- Sérialisation : types sauvegardés (`model`, `events`, `scenario`, `coords::UniversePos`) dérivent
  `serde::{Serialize, Deserialize}` ; `serde` avec la fonctionnalité `rc` (pour `Arc<…>`), `glam` avec `serde`.
- Les types marqués « porté » reprennent l'API du prototype (`proto-departage-final:proto/rs/crates/…`) ; seules les
  différences sont écrites ici.

## `pandora-coords` (porté, R0)

```rust
pub const CELL_SIZE_M: f64 = 1_099_511_627_776.0; // 2^40 m
pub struct UniversePos { pub cell: [i64; 3], pub offset_m: glam::DVec3 } // Copy, PartialEq, Debug, Serialize, Deserialize
pub enum PositionError { NonFinite, CellOverflow }
impl UniversePos {
    pub const ORIGIN: Self;
    pub fn try_from_meters(m: DVec3) -> Result<Self, PositionError>;
    pub fn try_add(self, delta_m: DVec3) -> Result<Self, PositionError>;
    pub fn delta_m(from: Self, to: Self) -> DVec3;            // ex-`sub` : soustraction entière puis f64
    pub fn to_camera_relative_f32(self, camera: Self) -> glam::Vec3;
}
// camera.rs (nouveau, R0) : type partagé par navigation (producteur) et render (consommateur)
pub struct CameraView { pub position: UniversePos, pub orientation: glam::DQuat, pub fov_y_rad: f64, pub exposure_bias_ev: f64 } // Copy, PartialEq, Debug
```

Ajouts de R0 (revue : compatibles avec les lots suivants), `crates/coords/src/camera.rs` et `lib.rs` :

```rust
pub const DEFAULT_FOV_Y_RAD: f64 = std::f64::consts::FRAC_PI_3;   // 60°
impl CameraView {
    /// Regarde vers `forward` (non nul, repère monde) ; `up_hint` remplacé s'il est parallèle à `forward` ; biais d'exposition nul.
    pub fn looking_along(position: UniversePos, forward: DVec3, up_hint: DVec3, fov_y_rad: f64) -> Self;
    pub fn forward(&self) -> DVec3;  pub fn up(&self) -> DVec3;  pub fn right(&self) -> DVec3; // unitaires, repère monde
}
pub use camera::{CameraView, DEFAULT_FOV_Y_RAD};
pub use glam;                                                      // ré-export : `pandora_coords::glam::{DQuat, DVec3}`
```

Convention de `orientation` : repère caméra vers repère monde (ICRF) ; la caméra regarde vers -Z, son haut est +Y, sa droite +X.

## `pandora-sim` (porté + P3, P6, P7)

```rust
// state.rs — ex-scene.rs sans lecture de fichier (la lecture passe dans `data` ; `lab` lit sa fixture lui-même)
pub struct BodyState { pub position_m: [f64; 3], pub velocity_m_per_s: [f64; 3], pub gm_m3_per_s2: f64, pub radius_m: f64 }
pub struct State { pub t_tdb_s: f64, pub bodies: Vec<BodyState> }
pub enum SimError { /* porté */ }

// integrator.rs — interface commune ENF-10 / CA-28
pub trait Integrator: Send {
    type Snapshot: Clone + Send + 'static;                    // état interne complet (t, x, v et résidus, b, e, dt, compteurs, premier pas)
    fn reset(&mut self, initial: &State, forces: ForceModel) -> Result<(), SimError>;
    fn step_toward(&mut self, t_tdb_s: f64) -> Result<StepResult, SimError>; // ne dépasse jamais t (EF-14)
    fn time_tdb_s(&self) -> f64;
    fn state(&self) -> State;
    fn step_polynomial(&self) -> &StepPolynomial;             // sortie dense du dernier pas (ADR-0009)
    fn snapshot(&self) -> Self::Snapshot;                     // état de reprise au DÉBUT du pas courant (ADR-0009 règle 7)
    fn restore(&mut self, s: &Self::Snapshot);
}
pub struct Ias15 { /* porté */ }   impl Integrator for Ias15 { type Snapshot = Ias15Snapshot; /* … */ }
pub struct ForceModel { pub kernel: ForceKernel, pub solar_1pn: bool } // porté
/// Paramètres de pas EN VIGUEUR (modele-dynamique.md § Snapshots et reprise) : champs obligatoires, sans `Option` ni
/// `Default` utilisé à la restauration ; un snapshot sans eux ne peut pas exister (refus par le type).
pub struct StepParams {
    pub dt_max_massive_s: f64, pub dt_max_test_mass_s: f64, pub epsilon: f64, pub safety_factor: f64,
    pub corrector_threshold: f64, pub corrector_max_iterations: u32, pub level_max: u32, pub limiter_eta: f64,
    pub grid_origin_tdb_s: f64,                               // t_g
}

// testmass/ — ADR-0009 (P3)
pub struct TestMassSet { /* x, v, résidus, état de prédicteur par particule ; SoA */ }
pub struct TestMassPropagator { /* anneau, blocs dyadiques, t_g */ }
impl TestMassPropagator {
    pub fn new(set: TestMassSet, config: TestMassConfig) -> Result<Self, SimError>;
    pub fn push_polynomial(&mut self, p: &StepPolynomial);
    pub fn advance_validated_to(&mut self, t_tdb_s: f64) -> Result<(), SimError>;
    pub fn sample_into(&self, t_tdb_s: f64, out_position_m: &mut [[f64; 3]]) -> Result<(), SimError>;
    pub fn snapshot(&self) -> TestMassSnapshot;               // ≈ 52 f64 par particule + t_g (masses-tests-pas-decouples.md)
    pub fn restore(&mut self, s: &TestMassSnapshot);
}

// collision.rs (P6), kepler.rs (P7)
pub struct Contact { pub t_tdb_s: f64, pub a: usize, pub b: usize }      // indices locaux à la région
pub fn earliest_contact(/* polynômes du pas, rayons */) -> Option<Contact>;
pub struct ConicElements { /* a_m, e, i_rad, Ω, ω, M0, epoch_tdb_s, mu_m3_per_s2 */ }
pub fn elements_from_state(r_m: [f64; 3], v_m_per_s: [f64; 3], mu_m3_per_s2: f64, t_tdb_s: f64) -> Result<ConicElements, SimError>;
pub fn state_from_elements(el: &ConicElements, t_tdb_s: f64) -> Result<([f64; 3], [f64; 3]), SimError>;

pub fn state_hash(state: &State) -> [u8; 32];                 // porté (D7)
pub mod det_math; pub mod fp_env; pub mod runner;             // portés ; `runner` sert aussi à `lab` (scénarios path, jitter)
```

## `pandora-procgen` (porté)

API du prototype inchangée (`generate`, `generate_table`, `params_hash`, `VisitOrder`), plus :

```rust
pub const GENERATOR_ID: &str = "procgen-test"; pub const GENERATOR_VERSION: u32; // enregistrés dans les scénarios
```

## `pandora-model` (P7) — ADR-0011, ADR-0012, ADR-0013

```rust
// ids.rs
pub struct ObjectId(pub u64);  pub struct RegionId(pub u32);  pub struct EventId(pub u64);  pub struct SourceId(pub u32);
pub struct StarId(pub u32);                                   // indice dans data::StarCatalog
pub enum Selection { Object(ObjectId), Star(StarId) }
pub struct CategoryId(pub String);    // ex. "planet" ; sérialisé tel quel
pub struct PropertyKey(pub String);   // ex. "mass", "radius", "gm", "luminosity" (W), "effective_temperature" (K) ; `modify-body` accepte "radius_law" : "constant-density" | "constant-radius" | "stellar" (EF-17, lot P5c)
pub struct ModelId(pub String);       // modèle de calcul, ex. "ias15-nbody", "radius-constant-density"
pub struct MessageKey(pub std::borrow::Cow<'static, str>); // clé i18n ; une clé lue d'un fichier est validée contre i18n::keys::ALL (scenario)
pub struct FileDigest { pub path: String, pub sha256: [u8; 32] } // empreinte d'un fichier de data/ (data, scenario)

// quantity.rs
#[non_exhaustive] pub enum Unit { Kg, M, MPerS, M3PerS2, S, K, W, Dimensionless }
pub struct Quantity { pub value_si: f64, pub unit: Unit, pub provenance: Provenance }
pub struct QuantityRef { pub object: ObjectId, pub key: PropertyKey }

// provenance.rs — ADR-0012
pub enum Original {                                           // valeur d'avant la modification, avec sa provenance
    Quantity(Quantity),
    State { state: StateVector, epoch_tdb_s: f64, provenance: Box<Provenance> },
}
pub enum Provenance {
    Real { source: SourceId },
    Derived { model: ModelId, inputs: Vec<DerivedInput> },    // ADR-0020 : Quantity(QuantityRef) | SourceState { object, epoch_tdb_s, source }
    Generated { generator: String, version: u32, seed: u64 },
    Created { event: EventId },
    Modified { event: EventId, original: std::sync::Arc<Original>,
               rule: Option<Box<Provenance>> },             // ADR-0024 : loi de recalcul (Derived, Speculative) posée par le noyau ; None = valeur saisie
    Estimated { model: ModelId },
    Speculative { model: ModelId, reason: MessageKey },
}
pub enum BadgeKind { Real, Derived, Generated, Created, Modified, Estimated, Speculative }
impl Provenance { pub fn badge(&self) -> BadgeKind; pub fn origin(&self) -> Option<&Original>; } // origin : première valeur de la chaîne
// ADR-0024 : `rule` hors hachage D7 et absente de la forme sérialisée quand elle vaut None (serde skip) ; `is_complete`
// exige aussi une `rule` complète. `World` (SetProperty, world_events.rs et world_massive.rs, `recorded_quantity`)
// enveloppe toute provenance reçue autre que `Modified` quand l'objet a déjà la grandeur.

// source.rs
pub struct Source { pub id: SourceId, pub citation: String, pub url: String, pub retrieved_utc: String, pub licence: String }
pub struct SourceTable { /* BTreeMap<SourceId, Source> */ }
impl SourceTable { pub fn get(&self, id: SourceId) -> Option<&Source>; pub fn iter(&self) -> impl Iterator<Item = &Source>; }

// state_vector.rs
pub struct StateVector { pub position_m: [f64; 3], pub velocity_m_per_s: [f64; 3] }
pub struct SelectedState {                                    // EF-10 : panneau de l'objet sélectionné (produit par world)
    pub position: pandora_coords::UniversePos,
    pub local: StateVector,                                   // A-24 (U3p) : repère local de la région, même instant que heliocentric,
                                                              // = World::local_state_of bit à bit ; préremplissage et conversion des formulaires ; hors hachage et scénario
    pub heliocentric: Option<StateVector>,                    // relatif au primaire de la région ; None sans primaire (Soleil retiré, P5b)
    pub distance_to_sun_m: Option<f64>,                       // idem (révision 6 : Option constaté dans le code, le contrat disait f64)
    pub provenance: Provenance,                               // = object.state_provenance (état à l'ancre)
    pub state_anchor_tdb_s: f64,                              // nœud de grille de l'état (ADR-0020), pas T0
    pub model: ModelId,                                       // modèle de propagation de la région (badge « dérivé »)
}

// object.rs
pub enum DynamicsRole { Massive, TestMass, Static }
#[non_exhaustive] pub enum RenderHint { Sphere { texture: Option<String> }, Point, Marker }
pub struct Object {
    pub id: ObjectId, pub category: CategoryId, pub name: String, pub horizons_id: Option<String>, pub region: RegionId,
    pub provenance: Provenance,
    pub state_provenance: Provenance,  // provenance de l'état à l'ancre : Real (éphémérides), Created (apparition),
                                       // Modified { original: Original::State à t_e } après Change::SetState
    pub properties: std::collections::BTreeMap<PropertyKey, Quantity>,
}

// category.rs — ADR-0011
pub struct PropertySpec { pub key: PropertyKey, pub unit: Unit, pub required: bool, pub editable: bool, pub min_si: f64, pub max_si: f64 }
pub trait Category: Send + Sync {
    fn id(&self) -> CategoryId;
    fn label(&self) -> MessageKey;
    fn properties(&self) -> &[PropertySpec];
    fn dynamics_role(&self) -> DynamicsRole;
    fn render_hint(&self, object: &Object) -> RenderHint;
    fn validate(&self, object: &Object) -> Result<(), ModelError>;   // défaut : contrôle des PropertySpec
}
pub struct CategoryRegistry { /* BTreeMap<CategoryId, Arc<dyn Category>> */ }
impl CategoryRegistry {
    pub fn new() -> Self;
    pub fn register(self, c: std::sync::Arc<dyn Category>) -> Result<Self, ModelError>; // doublon → erreur
    pub fn get(&self, id: &CategoryId) -> Option<&dyn Category>;
}

// store.rs — immuable, partage structurel
pub struct ObjectStore { /* Arc<BTreeMap<ObjectId, Arc<Object>>>, next_id */ }
impl ObjectStore {
    pub fn empty() -> Self;
    pub fn get(&self, id: ObjectId) -> Option<&Object>;
    pub fn iter(&self) -> impl Iterator<Item = &Object>;     // ordre croissant d'ObjectId (déterminisme)
    pub fn with_object(&self, o: Object, reg: &CategoryRegistry) -> Result<Self, ModelError>; // id déjà présent → erreur
    pub fn without(&self, id: ObjectId) -> Result<Self, ModelError>;
    pub fn with_property(&self, id: ObjectId, key: PropertyKey, q: Quantity, reg: &CategoryRegistry) -> Result<Self, ModelError>;
    pub fn with_state_provenance(&self, id: ObjectId, p: Provenance) -> Result<Self, ModelError>;
    pub fn next_id(&self) -> ObjectId;
}

// region.rs — ADR-0013
pub enum Fidelity { NBody, Analytic, Frozen }
pub struct Region { pub id: RegionId, pub name: String, pub origin: pandora_coords::UniversePos, pub fidelity: Fidelity, pub primary: Option<ObjectId> }

pub enum ModelError { UnknownCategory(CategoryId), DuplicateCategory(CategoryId), DuplicateObject(ObjectId), UnknownObject(ObjectId), MissingProperty(PropertyKey), OutOfRange { key: PropertyKey, value_si: f64 }, NonFinite(PropertyKey), UnitMismatch(PropertyKey) }
```

## `pandora-events` (P5) — ADR-0005

```rust
pub struct EventKind(pub String);                                   // ex. "modify-body"
pub enum EventOrigin { User, Simulation }
pub struct EventEnvelope {                                          // forme sérialisée (journal, scénario)
    pub id: EventId, pub seq: u64, pub epoch_tdb_s: f64, pub kind: EventKind,
    pub schema_version: u32, pub origin: EventOrigin, pub payload: serde_json::Value,
}
// change.rs — primitives fermées appliquées par le noyau ; tout type d'événement s'y ramène (ENF-09)
pub enum Change {
    AddObject { object: Object, state: Option<StateVector> },
    RemoveObject { id: ObjectId },
    SetProperty { id: ObjectId, key: PropertyKey, quantity: Quantity },
    SetState { id: ObjectId, state: StateVector },  // le noyau écrit aussi state_provenance = Modified { event, Original::State à t_e }
    SetFidelity { region: RegionId, level: Fidelity },
}
pub struct EventContext<'a> { pub t_tdb_s: f64, pub event: EventId, pub objects: &'a ObjectStore, pub states: &'a dyn StateLookup, pub categories: &'a CategoryRegistry, pub first_runtime_object_id: u64, pub known_message_keys: &'a [&'a str] }
pub trait StateLookup { fn state(&self, id: ObjectId) -> Option<StateVector>; }
pub struct EventOutcome { pub changes: Vec<Change>, pub report: Option<Report> }
pub struct Report { pub title: MessageKey, pub items: Vec<(MessageKey, Quantity)>, pub warnings: Vec<MessageKey> } // rapport d'impact, EF-19

pub trait EventType: Send + Sync {
    fn kind(&self) -> EventKind;
    fn schema_version(&self) -> u32;
    fn validate(&self, payload: &serde_json::Value, ctx: &EventContext<'_>) -> Result<(), EventError>; // à l'import : ObjectId créés ≥ FIRST_RUNTIME_OBJECT_ID, MessageKey connues
    fn apply(&self, payload: &serde_json::Value, ctx: &EventContext<'_>) -> Result<EventOutcome, EventError>; // pur
    fn migrate(&self, from_version: u32, payload: serde_json::Value) -> Result<serde_json::Value, EventError>;
}
pub struct EventRegistry { /* BTreeMap<EventKind, Arc<dyn EventType>> */ }
impl EventRegistry { pub fn new() -> Self; pub fn register(self, t: Arc<dyn EventType>) -> Result<Self, EventError>; pub fn get(&self, k: &EventKind) -> Option<&dyn EventType>; }

pub struct Registries { pub categories: CategoryRegistry, pub events: EventRegistry }

pub struct EventLog { /* Arc<Vec<EventEnvelope>> trié par (epoch_tdb_s, seq) */ }
impl EventLog { pub fn empty() -> Self; pub fn with(&self, e: EventEnvelope) -> Result<Self, EventError>; /* id ou seq en double → erreur */ pub fn without(&self, id: EventId) -> Self; pub fn iter(&self) -> impl Iterator<Item = &EventEnvelope>; pub fn due_in(&self, from_tdb_s: f64, to_tdb_s: f64) -> impl Iterator<Item = &EventEnvelope>; }
pub enum EventError { UnknownKind(EventKind), UnsupportedVersion { kind: EventKind, version: u32 }, InvalidPayload(String), DuplicateId(EventId), Model(ModelError) }
```

## `pandora-content` (P5, P6, P7)

```rust
pub fn builtin() -> Result<Registries, EventError>;    // seul endroit où l'on enregistre : 1 ligne par catégorie / type
pub mod categories;  // Star, Planet, DwarfPlanet, Moon, Asteroid, TestMass, Spawned : impl Category
pub mod events;      // ModifyBody, RemoveBody, SpawnBody, Impact, SetFidelity : impl EventType
// events/set_fidelity.rs (P5d) : kind "set-fidelity", schema_version 1, migrate = identité ; un seul Change::SetFidelity
//   charge (deny_unknown_fields, un objet JSON et rien d'autre) : { "region": u32, "level": "NBody" | "Analytic" | "Frozen" }
//   (forme serde de pandora_model::Fidelity). validate juge la forme seule (EventContext ne porte pas les régions) ;
//   la région et le niveau sont jugés par le monde à l'application (refus : WorldError::FidelityRefused, événement Skipped).
pub mod impact;      // énergie (EF-26), cratère (EF-27), régime (EF-28), Roche (EF-29b) : fonctions pures, TOL-xx en tests
pub mod stellar;     // relations d'etoiles.md (EF-18, EF-19)
```

## `pandora-data` (P2 ; `stars.rs` en R3) — ADR-0004

Masses-tests : format binaire, jeu complet hors git, repli sur l'échantillon et jeu chargé exposé (`Full` | `Sample`) :
[ADR-0019](../adr/0019-masses-tests-binaire-f64-hors-git.md).

```rust
pub struct DataRoot { /* dossier contenant data/ et assets/ */ }
pub fn locate_root(explicit: Option<&std::path::Path>, exe_dir: &std::path::Path) -> Result<DataRoot, DataError>; // règle § 5 de workspace-e1.1.md
pub struct DataSet { pub sources: SourceTable, pub bodies: Vec<BodyRecord>, pub stars: StarCatalog, pub digests: Vec<FileDigest> } // R3 : `load` laisse `stars` vide ; le catalogue est chargé par stars::load (app::sky)
pub struct BodyRecord { pub name: String, pub category: CategoryId, pub horizons_id: String, pub gm_m3_per_s2: Quantity, pub radius_m: Quantity }
pub fn load(root: &DataRoot) -> Result<DataSet, DataError>;                         // validé, sources non vides (ENF-12)
pub const T0_MIN_TDB_S: f64; pub const T0_MAX_TDB_S: f64;                           // EF-01 / EF-07, depuis validation.md
pub const FIRST_RUNTIME_OBJECT_ID: u64;                                             // ids < : réservés à data (corps, masses-tests)
pub fn initial_conditions(root: &DataRoot, ds: &DataSet, t0_tdb_s: f64) -> Result<InitialConditions, DataError>; // charge l'année à la demande ; hors plage → erreur
pub struct InitialConditions { pub t0_tdb_s: f64, pub grid_epoch_tdb_s: f64, pub objects: Vec<(Object, StateVector)>, pub digests: Vec<FileDigest> }

// stars.rs (R3, livré) — EF-43, EF-44 : table statique, pas d'objets du magasin. 482 408 étoiles : 479 830 Gaia DR3 (G ≤ 10)
// + 2 578 Hipparcos 1997 (data/stars/stars.json). Aucun événement sur elles en E1.1.
// Photométrie et astrométrie : docs/physics/catalogue-etoiles.md (§ 4 bis bande V, § 5 propagation, § 6 couleur, § 8).
// Format du fichier : ADR-0025 (binaire LE versionné, 56 o par étoile, trié par V croissante) ; décodage dans stars/binary.rs.
pub const STARS_BIN_PATH: &str = "data/stars/stars.bin"; pub const STARS_JSON_PATH: &str = "data/stars/stars.json";
pub enum StarColor { BpRp(f32), BV(f32) }                    // indice de couleur avec sa bande (Gaia : BP − RP ; Hipparcos : B − V)
pub enum StarDistance { Parallax { m: f64 }, BinMedian { m: f64 } } // A-3 : 1/ϖ mesurée, ou médiane de la tranche de 1 mag en V (§ 5.1)
impl StarDistance { pub fn metres(self) -> f64; pub fn is_estimated(self) -> bool; }
pub struct StarFlags { pub colour_absent: bool, pub colour_out_of_domain: bool, pub distance_estimated: bool, pub proper_motion_absent: bool } // ADR-0025 point 3
pub struct CatalogueSources { pub gaia: SourceId, pub hipparcos: SourceId }
pub struct StarRecord {
    pub id: StarId, pub name: Option<String>, pub gaia_dr3_id: Option<u64>, pub hip_id: Option<u32>, // name = None pour toutes en E1.1 (noms : R3s)
    pub ra_rad: f64, pub dec_rad: f64,                       // ICRS, à l'époque de référence commune STAR_EPOCH_TDB_S (J2016,0)
    pub pm_ra_cosdec_rad_per_s: f64, pub pm_dec_rad_per_s: f64, // mouvement propre (0 si absent)
    pub distance: StarDistance,                              // A-3 : remplace distance_m: Option<f64>
    pub v_mag: f32,                                          // V de Johnson, calculée au build (§ 4 bis) : seule magnitude de la chaîne photométrique
    pub g_mag: Option<f32>,                                  // conservée pour traçabilité ; None pour le complément Hipparcos
    pub color: Option<StarColor>,
    pub source: SourceId,                                    // « gaia-dr3 » ou « hipparcos-1997 » : un SourceId par catalogue, partagé
    pub flags: StarFlags,
}
pub const STAR_EPOCH_TDB_S: f64 = 504_921_600.0;             // J2016,0 ; le script R3 ramène les positions Hipparcos (J1991,25) à cette époque
impl StarRecord {
    pub fn direction_icrf_at(&self, t_tdb_s: f64) -> [f64; 3];      // A-1 : mouvement d'espace à v_r = 0, û(t) = normalise(û₀ + μ⃗ Δt) ; libm (D3)
    pub fn proper_motion_vector_rad_per_yr(&self) -> [f64; 3];      // μ⃗ ICRF en rad par an julien, pour la passe GPU
    pub fn color_temperature_k(&self) -> Option<f32>;               // A-2 : table Pecaut & Mamajek 2013 (B − V et BP − RP) ; None sans couleur
    pub fn flags(&self) -> StarFlags;
}
// Taille mesurée : size_of::<StarRecord>() = 128 o (test size_of_star_record_is_recorded) → ≈ 59 Mio pour 482 408 étoiles.
pub struct StarCatalog { /* Vec<StarRecord> trié par StarId = rang + 1 = V croissante */ }
impl StarCatalog { pub fn get(&self, id: StarId) -> Option<&StarRecord>; pub fn iter(&self) -> impl Iterator<Item = &StarRecord>; pub fn len(&self) -> usize; pub fn is_empty(&self) -> bool; }
pub fn load(root: &DataRoot, sources: &SourceTable) -> Result<StarCatalog, DataError>; // A-3 ; ADR-0025 point 5
pub fn catalog_from_bytes(path: &str, bytes: &[u8], sources: CatalogueSources) -> Result<StarCatalog, DataError>; // sans stars.json (tests, fixture)
// `load` refuse : format invalide (magie, version, époque ≠ STAR_EPOCH_TDB_S, tri, catalogue inconnu, valeur non finie hors
// NaN prévus), empreinte du contenu ou du fichier différente de l'en-tête ou de stars.json (DigestMismatch), comptes
// différents, source absente de la table (ENF-12). Pas de repli : le fichier est versionné (ADR-0025).

pub enum DataError { RootNotFound, Io { path: String, message: String }, Schema { path: String, message: String }, OutOfRange { t_tdb_s: f64 }, MissingSource { path: String },
    DigestMismatch { path: String, expected: String, actual: String } } // ADR-0019, réutilisé par stars::load
```

## `pandora-scenario` (P8) — ADR-0014

```rust
pub const FORMAT_ID: &str = "pandora-scenario";  pub const CURRENT_VERSION: u32 = 1;
pub const MAX_BYTES: u64 = 5_000_000;                          // EF-32 « 5 Mo » = 5 × 10⁶ octets
pub struct Scenario {
    pub format: String, pub version: u32, pub app_version: String, pub build_id: String,
    pub t0_tdb_s: f64, pub data_digests: Vec<FileDigest>, pub universe_seed: u64, pub generators: Vec<(String, u32)>,
    pub settings: Settings, pub regions: Vec<Region>,
    pub events: Vec<EventEnvelope>, pub view: Option<ViewState>,   // objets créés : reconstruits par rejeu des événements d'apparition
}
pub struct Settings { pub solar_1pn: bool, pub warp_s_per_s: f64, pub paused: bool }
pub struct ViewState { pub target: Option<Selection>, pub camera: pandora_coords::UniversePos, pub orientation_xyzw: [f64; 4] }
pub enum ImportWarning { DataDigestMismatch { path: String }, GeneratorVersion { generator: String, saved: u32, current: u32 }, OtherBuild { saved: String } }
pub struct ImportLimits<'a> { pub t_min_tdb_s: f64, pub t_max_tdb_s: f64, pub first_runtime_object_id: u64, pub known_message_keys: &'a [&'a str] }
pub fn read_file(path: &std::path::Path, reg: &Registries, lim: &ImportLimits<'_>) -> Result<(Scenario, Vec<ImportWarning>), ImportError>; // lit au plus MAX_BYTES + 1 octets (`take`)
pub fn parse(bytes: &[u8], reg: &Registries, lim: &ImportLimits<'_>) -> Result<(Scenario, Vec<ImportWarning>), ImportError>; // bytes.len() > MAX_BYTES → TooLarge
// Les ObjectId créés et les MessageKey contenus dans les charges utiles sont contrôlés par EventType::validate
// (contexte : ImportLimits), appelé par parse pour chaque événement ; parse contrôle le reste (en-tête, époques, unicité).
pub fn write_file(path: &std::path::Path, s: &Scenario) -> Result<(), ExportError>; // temporaire + renommage
pub enum ImportError { TooLarge, Io(String), Syntax(String), UnknownFormat, UnsupportedVersion(u32), Invalid(String), DuplicateId(String), IdCollision(u64), EpochOutOfRange(f64), UnknownMessageKey(String), Event(EventError), Model(ModelError) }
pub enum ExportError { Io(String), NonFinite(String) }
```

## `pandora-world` (P3, P4, P5, P7)

```rust
pub struct WorldConfig { pub snapshot_policy: SnapshotPolicy, pub threads: usize }
pub struct World { /* store, régions + propagateurs, journal, snapshots, registres */ }
impl World {
    pub fn new(reg: Arc<Registries>, init: InitialConditions, solar_system_origin: UniversePos, cfg: WorldConfig) -> Result<Self, WorldError>;
    pub fn from_scenario(reg: Arc<Registries>, root: &DataRoot, ds: &DataSet, s: &Scenario, cfg: WorldConfig) -> Result<Self, WorldError>; // EF-31
    pub fn to_scenario(&self) -> Scenario;
    pub fn time_tdb_s(&self) -> f64;
    pub fn advance_to(&mut self, t_tdb_s: f64) -> Result<AdvanceReport, WorldError>;     // applique les événements dus à leur instant exact
    pub fn submit(&mut self, kind: EventKind, epoch_tdb_s: f64, payload: serde_json::Value) -> Result<EventId, WorldError>;
    pub fn cancel(&mut self, id: EventId) -> Result<(), WorldError>;                      // EF-15
    // Variantes à rappel (ADR-0021 point 10), seules utilisées par l'hôte : `progress(fraction)` après chaque tranche
    // de rejeu rend ReplaySlice { compute_s, stop } ; stop → WorldError::ReplayStopped, monde et journal d'avant.
    pub fn submit_with_progress(&mut self, kind: EventKind, epoch_tdb_s: f64, payload: serde_json::Value, progress: &mut dyn FnMut(f64) -> ReplaySlice) -> Result<(EventId, AdvanceReport), WorldError>;
    pub fn cancel_with_progress(&mut self, id: EventId, progress: &mut dyn FnMut(f64) -> ReplaySlice) -> Result<AdvanceReport, WorldError>;
    pub fn rewind_to(&mut self, t_tdb_s: f64) -> Result<(), WorldError>;                  // EF-08
    pub fn jump_to(&mut self, root: &DataRoot, ds: &DataSet, t_tdb_s: f64) -> Result<(), WorldError>; // EF-07, nouvelle ancre
    pub fn objects(&self) -> &ObjectStore;
    pub fn regions(&self) -> &[Region];
    pub fn state_of(&self, id: ObjectId) -> Option<SelectedState>;
    pub fn local_state_of(&self, id: ObjectId, t_tdb_s: f64) -> Option<StateVector>; // repère local de la région (source de SelectedState::local)
    pub fn event_log(&self) -> &EventLog;
    pub fn events_view(&self) -> EventsView;                // A-23 (U3p) : journal + curseur + ignorés, copie Arc
    pub fn publish(&self, t_tdb_s: f64, out: &mut FrameState) -> Result<(), WorldError>;  // échantillonne les polynômes, ne coupe aucun pas
    pub fn state_hash(&self) -> [u8; 32];
    pub fn snapshot_stats(&self) -> SnapshotStats;
}
pub struct AdvanceReport { pub applied: Vec<EventId>, pub reports: Vec<(EventId, Report)>, pub contacts: Vec<EventId> }
// world_events.rs, event_status.rs — A-23 (U3p) : vue du journal pour l'interface, sans copie des statuts un par un
pub struct EventsView { pub log: EventLog, pub applied: Option<EventKey>, pub skipped: BTreeMap<EventId, SkipReason> } // applied : clé du dernier traité
impl EventsView { pub fn status(&self, id: EventId) -> Option<EventStatus>; } // None hors journal ; clé ≤ applied et non ignoré : Applied
pub enum EventStatus { Pending, Applied, Skipped(SkipReason) }
pub struct SkipReason { pub key: &'static str, pub args: Vec<(String, String)> }

// region/ — ADR-0013
pub trait RegionPropagator: Send {
    fn fidelity(&self) -> Fidelity;
    fn model(&self) -> ModelId;                              // pour Provenance::Derived des états
    fn time_tdb_s(&self) -> f64;
    fn advance_to(&mut self, t_tdb_s: f64) -> Result<Vec<Contact>, WorldError>;
    fn state(&self, local: usize, t_tdb_s: f64) -> Result<StateVector, WorldError>; // repère local de la région
    fn apply(&mut self, change: &Change, local: Option<usize>) -> Result<(), WorldError>;
    /// P5d : états EXACTS de tous les objets locaux à t_e (le monde y est) pour un changement de niveau (ADR-0013 § 3).
    /// N-corps : hard_sync(t_e, false) puis lecture (coupe, pas la sortie dense) ; analytique, figé : state(i, t_e).
    /// Par défaut : refus. Après un échec, la région N-corps est à reprendre par restore.
    fn exact_states_at(&mut self, t_e_tdb_s: f64) -> Result<Vec<StateVector>, WorldError>;
    /// Plus ancien instant lisible ; None = sans limite. N-corps : début de l'anneau retenu ; analytique et figé : t_e
    /// s'ils sont nés d'un changement de niveau (readable_from), None sinon.
    fn earliest_readable_tdb_s(&self) -> Option<f64>;
    fn snapshot(&self) -> Box<dyn PropagatorSnapshot>;
    fn restore(&mut self, s: &dyn PropagatorSnapshot) -> Result<(), WorldError>;
    fn hash_into(&self, h: &mut sha2::Sha256);
}
pub trait PropagatorSnapshot: Send + Sync {
    fn bytes(&self) -> usize; fn as_any(&self) -> &dyn std::any::Any;
    /// P5d : niveau du propagateur qui a produit le snapshot. None = inconnu (snapshot de test) : restauration sur le vivant.
    fn fidelity(&self) -> Option<Fidelity>;
    /// P5d (ADR-0021, préalables) : propagateur NEUF de la forme du snapshot, déjà restauré à son instant ; paramètres
    /// portés par le snapshot, jamais pris par défaut. Par défaut : refus.
    fn instantiate(&self, ctx: &RebuildContext) -> Result<Box<dyn RegionPropagator>, WorldError>;
}
/// Ce qui vient du monde, pas du snapshot : fragments de masses-tests (WorldConfig::threads, sans effet sur les bits,
/// D5) et catégories à rôle de masse-test.
pub struct RebuildContext { pub shards: usize, pub test_mass_categories: Vec<CategoryId> }
// World::restore_snapshot (P5d) : par région, niveau du snapshot égal au niveau vivant (ou None) → can_restore puis
// restore sur le vivant (chemin d'avant, mêmes bits) ; niveau différent → instantiate. Toutes les instances et
// vérifications d'abord, échange en dernier : tout ou rien.
/// Intégrateur massif recréable depuis sa configuration (P5d) ; implémenté pour Ias15 (Config = Ias15Config).
pub trait RebuildableIntegrator: Integrator + Sized {
    type Config: Clone + Send + Sync + 'static;
    fn rebuild_config(&self) -> Self::Config;
    fn rebuild(config: &Self::Config) -> Result<Self, SimError>;
}
/// N-corps : massif `I` + masses-tests. Snapshot en un point de synchronisation t_S : massif = état de reprise au
/// début du pas qui contient t_S (ADR-0009 règle 7) ; masses-tests = état commun à t_S.
pub struct NBodyRegion<I: Integrator> { /* massif I + TestMassPropagator + StepParams */ } // RegionPropagator pour I: RebuildableIntegrator
// Champs obligatoires, jamais de défaut : les trois publics, plus (privés) time_tdb_s, locals, field, forces,
// massive_template (P5b) et integrator: I::Config, shared_level_max, retained_spans (P5d, pour instantiate).
pub struct NBodySnapshot<I: RebuildableIntegrator> { pub massive: I::Snapshot, pub test_masses: TestMassSnapshot, pub params: StepParams, /* … */ }
pub struct AnalyticRegion { /* ConicElements par objet autour du primaire ; readable_from_tdb_s: Option<f64> */ }
pub struct FrozenRegion { /* états figés ; readable_from_tdb_s: Option<f64> */ }
// AnalyticRegion::readable_from(self, t) -> Self et FrozenRegion::readable_from(self, t) -> Self (P5d) : région née
// d'un changement de niveau à t_e ; state(i, t < t_e) → WorldError::OutOfRange (pas de lecture à rebours du nouveau
// modèle). Champ de la valeur, donc du snapshot ; HORS hachage D7 (balises pandora-analytic/2 inchangées).

// time.rs (P4) — ENF-11, EF-07
pub struct UtcDateTime { pub year: i32, pub month: u8, pub day: u8, pub hour: u8, pub minute: u8, pub second: f64 }
pub fn utc_to_tdb_s(utc: &UtcDateTime) -> Result<f64, TimeError>;   // TOL-30 ; table des secondes intercalaires sourcée
pub fn tdb_s_to_utc(t_tdb_s: f64) -> Result<UtcDateTime, TimeError>;
pub struct SimClock { /* warp, pause, sens avant */ }
impl SimClock { pub fn target_tdb_s(&self, wall_now_s: f64) -> f64; pub fn set_warp(&self, s_per_s: f64) -> Result<Self, TimeError>; pub fn paused(&self, p: bool) -> Self; }

// snapshots.rs (P4) — ADR-0015
pub enum SnapshotClass { Anchor, Event, Recent, History }
pub struct SnapshotPolicy { pub event_slots: usize, pub recent_slots: usize, pub history_slots: usize, pub recent_period_compute_s: f64, pub history_period_compute_s: f64, pub hard_cap_bytes: usize }
impl Default for SnapshotPolicy { /* 10, 40, 30, 1 s, 10 s, 512 Mio = 536 870 912 o */ }
pub struct SnapshotStats { pub bytes: usize, pub count_by_class: [usize; 4], pub last_replay_wall_s: f64 }

// frame_state.rs — seule sortie vers app / rendu ; constructible hors de World (lab, ADR-0017)
pub struct ObjectSample { pub id: ObjectId, pub position: UniversePos, pub radius_m: f64, pub orientation: glam::DQuat, pub category: CategoryId, pub horizons_id: Option<String>, pub hint: RenderHint }
pub struct FrameState { pub t_tdb_s: f64, pub objects: Vec<ObjectSample>, pub test_mass_positions: Vec<UniversePos>, pub fidelity_by_region: Vec<(RegionId, Fidelity)> }

// host.rs (P4) — fil de simulation (ENF-20), jamais bloqué par la présentation
pub enum HostCommand {
    SetWarp(f64), Pause(bool),
    /// EF-14. t_e ≥ instant du monde : ajout au journal seul ; date présentée ≤ t_e < instant du monde :
    /// submit_with_progress (rejeu) ; t_e < date présentée : Rejected `world-event-before-present` (ADR-0021 point 5).
    Submit { kind: EventKind, epoch_tdb_s: f64, payload: serde_json::Value },
    /// P5d, événement immédiat (ADR-0022 point 5) : en marche t_e = instant du monde (≤ 32 j après la date présentée),
    /// ajout seul ; en pause t_e = date présentée, rejeu si le monde est en avance. UiCommand::SubmitNow (A-20, U3) ;
    /// l'interface ne l'envoie pour une position, une vitesse ou un tir visé qu'en pause (D76, refus local sinon).
    SubmitNow { kind: EventKind, payload: serde_json::Value },
    /// EF-15 : cancel_with_progress ; un événement non encore traité est retiré sans rejeu.
    Cancel(EventId),
    Rewind(f64), Jump(f64), JumpConfirmed(f64), Export(std::path::PathBuf), Import(std::path::PathBuf), Shutdown,
}
// Rejeu de Submit, SubmitNow, Cancel (ADR-0021 point 10) : Progress 0, fractions, 1 (toujours clos) ; compute_s mesuré
// par tranche ; stop = arrêt demandé ; horloge figée à la date présentée pendant le rejeu (image de secours non
// rafraîchie), reprise à l'heure murale de la fin avec facteur et pause d'avant, relevée au premier instant lisible
// (earliest_readable_tdb_s) si un événement Massif ou un changement de niveau l'a placé après elle (saut ≤ 32 j).
// Export, Import : Rejected `world-command-unavailable` jusqu'à P8.
pub enum HostNotice {
    EventApplied(EventId), Report(EventId, Report), Imported(Vec<ImportWarning>), Exported(std::path::PathBuf), Progress { replay_fraction: f64 },
    EventSkipped { event: EventId, key: MessageKey, args: Vec<(String, String)> }, // ADR-0021 règle 6
    Notice { key: MessageKey, args: Vec<(String, String)> },                       // information sans refus
    Rejected { key: MessageKey, args: Vec<(String, String)> },  // MessageKey(Cow::Borrowed(err.message_key())), err.message_args()
    Fatal { key: MessageKey, args: Vec<(String, String)> },
}
pub struct HostHandle { /* canaux + double tampon FrameState */ }
pub fn spawn(world: World, root: DataRoot, ds: Arc<DataSet>) -> Result<HostHandle, WorldError>;
impl HostHandle {
    pub fn send(&self, c: HostCommand) -> Result<(), WorldError>;
    pub fn latest_into(&self, t_present_tdb_s: f64, out: &mut FrameState) -> bool;
    pub fn notices(&self) -> Vec<HostNotice>;
    pub fn objects(&self) -> ObjectStore;                   // copie Arc, pour l'UI
    pub fn regions(&self) -> Vec<Region>;
    pub fn present_tdb_s(&self) -> (f64, bool);             // instant présenté voulu (horloge de l'hôte), borné ; vrai si borné (UiView::clamped)
    pub fn clock(&self) -> SimClock;                        // facteur et pause en vigueur (UiView::warp_s_per_s, paused)
    pub fn state_of(&self, id: ObjectId, t_present_tdb_s: f64) -> Option<(SelectedState, bool)>;
        // EF-10 : état à la date présentée, lu dans les polynômes de l'image (true) ; repli sur l'instant du monde (false) ;
        // None si le monde est verrouillé (try_lock) ou l'objet inconnu. app relit au plus 4 ms (read_with_patience).
    pub fn earliest_tdb_s(&self) -> f64;                    // ancre : plus ancien instant de Rewind (T0 ou dernier saut accepté)
    pub fn snapshot_stats(&self) -> SnapshotStats;          // run.json, CA-30
    pub fn event_log(&self) -> EventLog;                    // P5d : copie du journal (diagnostic, tests) ; attend le verrou
    pub fn events(&self) -> EventsView;                     // A-23 (U3p) : jamais d'attente ; try_lock, sinon la dernière vue publiée par le
        // fil de simulation (après chaque commande et chaque tranche de rejeu) ; pendant un long rejeu : la vue d'avant. Lu par app::product_events
    pub fn stop(self) -> Result<(), WorldError>;
    /// P5d, publique : arrête le fil sans consommer la poignée ; un rejeu en cours rend la main entre deux tranches,
    /// monde et journal d'avant (ADR-0021 preuve 9) ; le monde reste lisible ensuite. Sans effet si déjà arrêté.
    pub fn shutdown(&mut self) -> Result<(), WorldError>;
}
pub enum WorldError { Sim(SimError), Event(EventError), Model(ModelError), Data(DataError), Import(ImportError), Time(TimeError), OutOfRange(f64), /* … variantes P4 à P5c … */ FidelityRefused(FidelityRefusal), Channel,
    JumpDropsChanges { loss: JumpLoss, target_tdb_s: f64 }, // D57, U2 : clé world-jump-drops-runtime-objects, args applied_events,
}                                                           // pending_events, runtime_objects, target_tdb_s (date visée, format {:e})
pub struct JumpLoss { pub applied_events: usize, pub pending_events: usize, pub runtime_objects: usize }
// D57 (U2) : Jump refusé → Rejected avec cette clé (UI : Warning, bouton « Confirmer » vers target_tdb_s) ; JumpConfirmed
// qui a perdu des changements → Notice (Info) avec la clé distincte `world-jump-changes-dropped` (A-25, U3p :
// host::NOTICE_JUMP_CHANGES_DROPPED), mêmes arguments, sans bouton.
/// P5d : set-fidelity refusé avant toute écriture (événement Skipped, monde et hachage intacts). Une clé par motif.
pub enum FidelityRefusal {
    UnknownRegion(RegionId),                          // world-fidelity-unknown-region      (arg region)
    Unchanged { region: RegionId, level: Fidelity },  // world-fidelity-unchanged           (args region, level)
    NotAlone,                                         // world-fidelity-not-alone           (SetFidelity avec un autre Change)
    NoPrimary(RegionId),                              // world-fidelity-no-primary          (vers analytique)
    UnboundOrbit(ObjectId),                           // world-fidelity-unbound-orbit       (vers analytique, arg object)
    NoMassiveBody(RegionId),                          // world-fidelity-no-massive-body     (vers N-corps)
    StaticObject(ObjectId),                           // world-fidelity-static-object       (vers N-corps)
    PrimaryNotFirst(ObjectId),                        // world-fidelity-primary-not-first   (vers N-corps, aucun réordonnancement)
}
// Recouvrement de sphères au retour en N-corps : WorldError::EventOverlap (règle O-2, jusqu'à P6).
// Rapport d'un passage vers analytique ou figé : titre `event-report-set-fidelity`, avertissement
// `event-warning-fidelity-not-modelled` (world_massive::warning::FIDELITY_NOT_MODELLED) ; vers N-corps : aucun rapport.
// N-corps né d'un changement de niveau (world_fidelity.rs) : t0 = t_g = t_e, Ias15Config::default(), noyau Pairwise,
// 1PN si primaire, default_step_params(t_e, DEFAULT_EPS) avec dt_max des masses-tests par test_mass_dt_max_s (D61).
```

## `pandora-sim-cli` (P1)

Binaire `pandora-sim` : sous-commandes `run` (scène, durée, hachage), `bench` (CA-23 : 1/2/3/6 fils), `procgen`
(CA-52), `hash` ; sortie JSON sur stdout ; code non nul sur erreur. Arguments du prototype conservés quand ils existent.

## `pandora-render` (R0 à R3)

```rust
pub enum RenderError { NoCompatibleAdapter { reason: String }, DriverTooOld { found: String, required: String }, Surface(String), Device(String) }
pub enum PresentModeRequest { Immediate, Mailbox, Fifo }
pub struct RendererConfig { pub present_mode: PresentModeRequest, pub validation: bool, pub force_no_adapter: bool }
/// Ajout de R0 : les 4 derniers champs alimentent `run.json` (aucun consommateur du contrat n'est touché).
pub struct AdapterInfo {                                    // Debug, Clone, PartialEq, Eq
    pub name: String, pub driver: String, pub backend: String,
    pub vendor_id: u32, pub device_id: u32, pub device_type: String, pub driver_info: String,
}
/// EF-34b : appelé AVANT toute fenêtre et tout Renderer ; aucun crash si aucun adaptateur Vulkan (ou forcé par l'option de test)
pub fn probe_adapter(cfg: &RendererConfig) -> Result<AdapterInfo, RenderError>;
pub struct Renderer { /* device, graphe de frame, passes */ }
impl Renderer {
    pub fn new(window: std::sync::Arc<winit::window::Window>, cfg: RendererConfig, assets: &std::path::Path) -> Result<Self, RenderError>;
    pub fn resize(&mut self, width_px: u32, height_px: u32);
    pub fn set_stars(&mut self, origin: UniversePos, stars: &[StarDraw]); // A-4 (R3) : au chargement SEULEMENT (app::sky::install) ; origin =
        // solar_system_origin() ; parallaxe, mouvement propre et éclairement par distance calculés par image sur GPU (D77)
    pub fn render(&mut self, frame: &RenderFrame, ui: Option<&UiPaint>) -> Result<FrameTimings, RenderError>;
    pub fn present_mode_obtained(&self) -> PresentModeRequest; // CA-14
    // Ajouts de R0 (`submit.rs`), publics, lus par `app` pour `run.json`, `frames.csv` et les captures :
    pub fn last_cpu_wait_ms(&self) -> f64;                     // attentes de synchronisation de la dernière frame (hors CPU actif, spec 003 § 5.2)
    pub fn present_fallback_reason(&self) -> Option<&str>;     // raison du repli du mode de présentation (CA-14)
    pub fn adapter_info(&self) -> AdapterInfo;
    pub fn validation_layer_active(&self) -> bool;             // couche demandée ET sonde reçue
    pub fn size_px(&self) -> [u32; 2];
    pub fn frames_rendered(&self) -> u64;
    pub fn frames_skipped(&self) -> u64;                       // frames sans image de swapchain
    pub fn take_gpu_samples(&mut self) -> Vec<GpuSample>;      // résultats GPU devenus disponibles (`timestamps::GpuSample { frame, total_ms, pass_ms }`)
    pub fn drain_gpu_samples(&mut self) -> Vec<GpuSample>;     // fin de run : attend les résultats en vol
    pub fn request_capture(&mut self);                         // copie la prochaine frame, avant l'UI
    pub fn take_capture(&mut self) -> Result<Option<Capture>, RenderError>;
}
/// Image de la swapchain relue (avant l'UI) : RGBA8, lignes contiguës. Ajout de R0, ré-exporté à la racine de `render`.
pub struct Capture { pub size: [u32; 2], pub rgba: Vec<u8> }   // Debug, Clone, PartialEq, Eq
pub use pandora_coords::CameraView;
pub struct BodyDraw { pub key: u64, pub position: UniversePos, pub radius_m: f64, pub orientation: glam::DQuat, pub material: MaterialKey }
pub struct MaterialKey(pub String);                         // texture, anneaux, atmosphère : table d'assets
pub struct MarkerDraw { pub position: UniversePos, pub label_px: Option<[f32; 2]>, pub selected: bool }
pub struct StarDraw {                                       // A-4 (R3), une instance GPU de 36 o par étoile (couleur convertie au téléversement)
    pub direction_epoch_icrf: [f32; 3],                      // û₀ à STAR_EPOCH_TDB_S
    pub proper_motion_rad_per_yr: [f32; 3],                  // μ⃗ ICRF (StarRecord::proper_motion_vector_rad_per_yr)
    pub distance_pc: f32,                                    // au barycentre, mesurée ou estimée
    pub v_mag: f32,                                          // V vue du barycentre ; éclairement corrigé de (distance_pc / d_caméra)² sur GPU
    pub color_temperature_k: f32,                            // non finie ou ≤ 0 : blanc D65 (render::stars::color, Kang 2002, Y = 1)
}
pub struct RenderFrame<'a> {
    pub camera: CameraView, pub sun: UniversePos, pub bodies: &'a [BodyDraw], pub points: &'a [UniversePos], pub markers: &'a [MarkerDraw],
    pub radius_scale: f64,                                  // EF-12 : 1,0 = échelle réelle ; > 1 = mode agrandi (rayons affichés seulement)
    pub t_tdb_s: f64,                                       // A-4 (R3) : instant de la frame, pour le mouvement propre des étoiles
}
// device.rs (A-4, ADR-0026) : pub const HDR_FORMAT = Rgba32Float ; FLOAT32_BLENDABLE dans REQUIRED_FEATURES (absente : erreur
// de démarrage NoCompatibleAdapter avec la raison) ; pas de FLOAT32_FILTERABLE : la première réduction du bloom lit par
// textureLoad. HDR_PRE_EXPOSURE = 1,5e-5 inchangé. Vérifié sur RX 6700, NON VÉRIFIÉ sur NVIDIA (avant Q3).
pub struct UiPaint { /* primitives egui tessellées + textures delta */ }
pub struct FrameTimings { pub gpu_pass_ms: Vec<(&'static str, f64)>, pub cpu_record_ms: f64, pub cpu_submit_ms: f64 }
```

**Module public `render::geometry`** (ajout de R0, `geometry.rs`, porté du prototype ; fichier de R0 que T-E1 et R1
remplacent côté passe `planets`, pas côté mesures). Sert `lab` (`jitter`, `zfight`) et l'emplacement `planets` de R0 :

```rust
pub type Clear = wgpu::Color;
pub const OFFSCREEN_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
pub enum MeshKind { Cube, Quad, Sphere }                          // Copy, PartialEq, Eq
pub struct Style { pub mesh: MeshKind, pub color: [f32; 3], pub flat: bool }
pub fn test_material(mesh: MeshKind, rgb: [u8; 3], flat: bool) -> MaterialKey;
pub fn parse_material(key: &MaterialKey) -> Style;
pub struct GeometryRenderer { /* … */ }
impl GeometryRenderer {
    pub fn new(gpu: &GpuContext, color_format: wgpu::TextureFormat) -> PassResult<Self>;
    pub fn prepare(&mut self, gpu: &GpuContext, camera: &CameraInput, sun: UniversePos, bodies: &[BodyDraw], radius_scale: f64);
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>);
}
pub struct BodiesPass { /* … */ }                                 // impl RenderPass, nom "planets" ; new(gpu, &TargetFormats)
pub struct OffscreenTarget { /* … */ }                            // RGBA8 + profondeur reverse-Z, relecture CPU
impl OffscreenTarget {
    pub fn new(device: &wgpu::Device, size: [u32; 2]) -> Self;
    pub fn size(&self) -> [u32; 2];
    pub fn render_and_read(&self, gpu: &GpuContext, renderer: &mut GeometryRenderer, camera: &CameraInput, bodies: &[BodyDraw], clear: wgpu::Color) -> Result<Vec<u8>, PassError>;
}
```

**Convention des clés de maillage de test** : `MaterialKey("test:<mesh>:rrggbb[:flat]")`, `<mesh>` = `cube` (arête
`2 × radius_m`), `quad` (carré de côté `2 × radius_m` dans le plan local XY, normale +Z) ou `sphere` (rayon `radius_m`) ;
`rrggbb` = 6 chiffres hexadécimaux ; `flat` = couleur unie sans ombrage lambertien. Toute autre clé (préfixe autre que
`test`, maillage inconnu, couleur invalide) donne une sphère grise `[0.6, 0.6, 0.6]` ombrée. Les clés de texture
réelles (R1) ne commencent pas par `test:`. `RenderHint::Sphere { texture: Some(clé) }` transporte cette clé de `lab`
à `render` via `MaterialKey`.

**Écart EF-34b (point ouvert, voir [workspace-e1.1.md](workspace-e1.1.md) § 6, W-5)** : `RenderError::DriverTooOld
{ found, required }` est déclaré, a sa clé i18n (`render-driver-too-old`) et ses arguments (`found`, `required`),
mais aucun code ne le produit : le pilote Vulkan minimum n'est pas fixé. Seuls `NoCompatibleAdapter`, `Surface` et
`Device` sont produits en R0.

## `pandora-win-dialog` (R0) — enveloppe FFI Win32 (D33, règle 5 d'ADR-0010)

```rust
// Seul contenu : MessageBoxW (windows-sys 0.52, déjà dans l'arbre via winit). `unsafe` permis dans ce crate seulement.
pub enum DialogKind { Error, Warning }
pub fn show(kind: DialogKind, title: &str, body: &str);     // bloquant, sans fenêtre parente ; aucune erreur remontée
```

## `pandora-navigation` (U1)

```rust
pub struct NavTarget { pub id: ObjectId, pub position: UniversePos, pub radius_m: f64, pub min_altitude_m: f64,
                       pub is_light_source: bool }   // A-1 (U1) : repère du suivi
pub struct StarTarget { pub id: StarId, pub direction_icrf: glam::DVec3 } // direction propagée à T0
pub struct KeyState { pub forward: bool, pub back: bool, pub left: bool, pub right: bool, pub up: bool, pub down: bool, pub fast: bool, pub roll_left: bool, pub roll_right: bool }
pub struct NavInput { pub drag_px: [f32; 2], pub pan_px: [f32; 2], pub scroll: f32, pub keys: KeyState, pub click_px: Option<[f32; 2]>, pub viewport_px: [u32; 2],
                      pub cancel: bool }             // A-2 (U1) : Échap, interrompt un vol, sans autre effet
pub enum CameraModeRequest { Orbit, Follow, Free }
pub enum CameraMode { Orbit { target: ObjectId }, Follow { target: ObjectId }, Free, FlyTo { target: ObjectId } }
pub struct CameraRig { /* position UniversePos, orientation DQuat, mode, animation */ }
impl CameraRig {
    pub fn new(initial: CameraView) -> Self;
    pub fn update(&self, input: &NavInput, targets: &[NavTarget], stars: &[StarTarget], dt_s: f64) -> (Self, NavOutput); // nouvel état
    pub fn fly_to(&self, target: ObjectId) -> Self;
    pub fn with_mode(&self, mode: CameraModeRequest) -> Self;
    pub fn mode(&self) -> CameraMode;                // A-1 (U1) : demande en attente → mode demandé, sinon mode courant
    pub fn view(&self) -> CameraView;
}
pub struct NavOutput { pub picked: Option<Selection>, pub arrived: Option<ObjectId>,
                       pub altitude_m: Option<f64> } // A-1 (U1) : altitude de surface, voir ci-dessous
pub fn min_altitude_m(horizons_id: Option<&str>, radius_m: f64) -> f64; // D39 : "399" (Terre) → 400 km ; autres → 0,1 rayon
pub const MAX_DISTANCE_FROM_SUN_M: f64;                                 // 10⁵ au (EF-09b), au depuis constantes.md
pub const ECLIPTIC_NORTH_ICRF: glam::DVec3;                             // U1 : axe vertical, obliquité IAU 2006 (constantes.md)
```

Règles d'usage (amendements A-1 et A-2, plan U1 § 3.3, corrigés d'après le code livré le 2026-11-13) :

- `update` : `dt_s` en secondes **murales** depuis l'image précédente, non fini ou négatif → 0, borné à 0,1 s ;
  pause et facteur de temps sans effet sur la caméra. La position en orbite et en suivi est recalculée depuis la
  cible de la **même** image (`targets`). Une cible de rayon non fini ou ≤ 0 est ignorée sans bruit (l'appelant
  journalise). Cible absente de l'image : libre à la dernière pose.
- `NavOutput::altitude_m` : altitude au-dessus de la **surface** (distance au centre − `radius_m`, ≥ 0) du corps
  dont la **sphère d'exclusion** (`radius_m + min_altitude_m`) est la plus proche ; `None` sans cible.
- `fly_to` : demande résolue au `update` suivant ; cible inconnue ou de rayon invalide : abandon, mode inchangé,
  `arrived = None`. À l'arrivée : suivi de la cible, `arrived = Some(cible)`.
- `with_mode(Free)` est **immédiat** (libre, au repos, à la pose courante). `with_mode(Orbit | Follow)` hors vol :
  demande résolue au `update` suivant sur la cible courante, sinon la dernière cible, sinon le corps le plus
  proche. Pendant un vol (ou une demande en attente qui suit un vol), toute demande de mode passe en **libre à la
  pose courante, sans pivot**.
- Toute action de l'utilisateur dans l'image (glisser, molette, clic, déplacement ou roulis au clavier,
  `cancel`) interrompt un vol : libre à partir de la **dernière pose de vol rendue**, puis l'entrée de l'image
  s'applique.
- Le roulis (`roll_left`, `roll_right`) agit en libre, **en orbite et en suivi**.
- Suivi : le repère tourne avec la direction cible → source de lumière la plus proche parmi les cibles
  `is_light_source` (autre que la cible) ; sans source, le suivi se comporte comme l'orbite. `app`
  (`product_camera.rs`) ne marque comme source que la **première** étoile, dans l'ordre de `bridge.rs` : le suivi
  et l'éclairage partent de la même étoile.
- Mode agrandi (`ScaleMode::Enlarged`) : `app` passe le rayon **affiché** (`radius_m × radius_scale`) dans
  `NavTarget::radius_m` ; `min_altitude_m` (D39) reste calculé sur le rayon réel. Non-traversée, distance
  d'arrivée et altitude suivent donc le corps tel qu'il est dessiné.
- `MAX_DISTANCE_FROM_SUN_M` est mesurée depuis `pandora_model::galactic::solar_system_origin()` (le Soleil peut
  être retiré).
- `NavOutput::picked` (A-8, U2) : `Some(Selection::Object(id))` si le clic de l'image touche un corps de l'image
  **affichée** (pose d'avant le pas et cibles du `update` précédent, `shown_targets` privé ; premier appel : cibles
  courantes) ; `None` sinon. Un clic dans le vide ne retire pas la sélection ; un clic pendant un vol l'interrompt
  **et** sélectionne.

**`navigation::pick`** (amendement A-8, U2b ; module public, non réexporté à la racine) :

```rust
pub const MARKER_THRESHOLD_PX: f64 = 2.0;    // = render::markers::MARKER_THRESHOLD_PX (test d'égalité dans app/src/product_ui.rs)
pub const MARKER_PICK_RADIUS_PX: f64 = 8.0;  // = render::markers::MARKER_HALF_PX (idem)
/// Objet sous le clic dans l'image `view`, `None` sinon. `click_px` et `viewport_px` en pixels physiques.
pub fn pick(view: &CameraView, viewport_px: [u32; 2], click_px: [f32; 2], targets: &[NavTarget]) -> Option<ObjectId>;
```

Projection et diamètre apparent recopiés en f64 de `render::markers` (`navigation` ne dépend pas de `render`). Priorité :
(1) les disques de diamètre apparent ≥ `MARKER_THRESHOLD_PX` qui contiennent le clic, le plus proche de la caméra ;
(2) sinon le centre le plus proche à l'écran parmi ceux à moins de `max(rayon apparent, MARKER_PICK_RADIUS_PX)` ;
égalité : plus petit `ObjectId`. Cible invalide, derrière la caméra, clic non fini ou fenêtre nulle : ignoré ou `None`.
`pick` n'applique pas l'occultation des marqueurs (`render::markers::is_occluded`) : un marqueur caché juste derrière
un limbe reste cliquable à moins de 8 px hors du disque (SUIVIS, revue U2).

**`navigation::search`** (amendement A-3, U1d ; module public, non réexporté à la racine) :

```rust
pub const MAX_QUERY_CHARS: usize = 64;
pub const MAX_HITS: usize = 8;
pub struct SearchEntry { pub id: ObjectId, pub names: Vec<String> }  // ex. ["Saturn", "Saturne"] ; noms fournis par U2
pub enum MatchKind { Exact, Prefix, WordPrefix, Substring }           // ordre de classement (Ord)
pub struct SearchHit { pub id: ObjectId, pub matched_name: String, pub kind: MatchKind }
pub struct SearchIndex { /* formes pliées concaténées, précalculées */ }
impl SearchIndex {
    pub fn new(entries: Vec<SearchEntry>) -> Self;   // entrées d'un même ObjectId fusionnées
    pub fn query(&self, text: &str) -> Vec<SearchHit>; // ≤ MAX_HITS, un résultat par objet, ordre : kind, longueur, ObjectId
}
pub fn fold(text: &str) -> String; // contrôles retirés, ≤ MAX_QUERY_CHARS caractères, minuscules, latin accentué → base
```

`query` replie la requête comme `fold`, mais la tronque au plus grand de `MAX_QUERY_CHARS` et du plus long nom
indexé ; requête vide après pliage → aucun résultat. Écritures non latines : minuscules seulement.

## `pandora-i18n` (U2) — ADR-0016

```rust
pub enum Lang { En, Fr }                                     // défaut En (D09)
pub struct Catalog { /* Arc de deux fluent_bundle::concurrent::FluentBundle (EN, FR), langue courante */ } // Clone
impl Catalog {
    pub fn new(lang: Lang) -> Result<Self, I18nError>;       // ressources intégrées par include_str!, toutes chargées
    pub fn with_lang(&self, lang: Lang) -> Self;             // bascule à chaud (EF-33) : copie de l'Arc, rien n'est relu
    pub fn lang(&self) -> Lang;
    pub fn shares_resources_with(&self, other: &Self) -> bool; // U2 : même Arc (preuve de la bascule sans relecture)
    pub fn tr(&self, key: &str, args: &[(&str, Arg<'_>)]) -> String; // clé absente → "⟦key⟧", jamais de panique (sans journal : `log` absent d'i18n)
}
pub enum Arg<'a> { Str(&'a str), Int(i64) }                  // nombres réels formatés par ui::format, pas par Fluent
pub mod keys;                                                // `pub const X: &str` par clé + `pub const ALL: &[&str]`
pub fn missing_keys(lang: Lang) -> Vec<&'static str>;        // test de parité EF-33
pub enum I18nError { Parse { lang: Lang, message: String } }
impl I18nError { pub fn message_key(&self) -> &'static str; pub fn message_args(&self) -> Vec<(String, String)>; } // A-9 : ui-i18n-parse ; args lang, message
```

Amendement A-9 (U2a, 2026-11-14) : `set_use_isolating(false)` sur les deux paquets (sans quoi Fluent entoure chaque
argument de U+2068 / U+2069). Modules de clés ajoutés : `keys::time` (`time-invalid-date`, `time-before-leap-table`,
`time-invalid-warp`, ressource `errors-time.ftl`) et `keys::bodies` (`body-<nom anglais en minuscules>` des 14 corps de
`data/bodies/bodies.json`, ressource `bodies.ftl`) ; `keys::world` porte toutes les clés `world-*` émises hors tests
par `world` et `app` (30 constantes). Le test `ef33_every_key_produced_by_world_and_app_is_registered` lit
`crates/{world,app}/src` et échoue sur toute clé `world-`, `time-` ou `ui-` sans constante. Une région nouvelle exige sa
clé `ui-region-<nom>` (EN, FR) ; sinon l'identifiant brut s'affiche.

Amendement A-27 (U3b, 2026-11-15) : `keys::events` (23 constantes) et `keys::impact` (44) sont remplis ; `keys::world`
reçoit `world-jump-changes-dropped` (A-25) ; `keys::ui` porte les clés `ui-form-*`, `ui-journal-*`, `ui-report-*` d'U3.
Règle : toute clé produite par `content`, `events` ou `world` (préfixes `event-`, `impact-`, `crater-`, `regime-`,
`debris-`, `roche-`, `tidal-`, `spawn-`, `provenance-`, `stellar-`, `collins-`, `leinhardt-`, `radius-`) a sa constante et
ses textes EN et FR, sinon `i18n/tests/u3_event_keys.rs` échoue ; il vérifie aussi les mentions exigées par EF-19,
EF-27 à EF-29b.

`i18n` prend des clés `&str` (`&key.0` pour un `MessageKey`) et reste sans dépendance interne (alternative refusée :
`model` → `i18n`, qui ferait compiler Fluent dans le noyau). `app` passe `i18n::keys::ALL` à `scenario` pour valider
les clés lues d'un fichier.

## `pandora-ui` (U2 à U4)

```rust
pub enum ScaleMode { Real, Enlarged }                        // EF-12
pub struct StarView<'a> { pub record: &'a StarRecord }       // étoile sélectionnée : source via record.source (EF-44)
pub struct HostNoticeView { pub key: MessageKey, pub args: Vec<(String, String)>, pub severity: NoticeSeverity, pub report: Option<Report>,
    pub event: Option<EventId> }                             // A-22 : Some pour Report, EventApplied, EventSkipped
pub enum NoticeSeverity { Info, Warning, Error }
pub struct UiView<'a> {
    pub objects: &'a ObjectStore, pub regions: &'a [Region], pub sources: &'a SourceTable, pub categories: &'a CategoryRegistry,
    pub t_tdb_s: f64, pub warp_s_per_s: f64, pub paused: bool, pub scale_mode: ScaleMode, pub camera_mode: CameraModeRequest,
    pub selected: Option<Selection>, pub selected_state: Option<&'a SelectedState>, pub selected_star: Option<StarView<'a>>,
    pub notices: &'a [HostNoticeView], pub credits_markdown: &'a str,
    // A-5 (U2) :
    pub earliest_tdb_s: f64,                  // HostHandle::earliest_tdb_s : plus ancien instant de Rewind
    pub clamped: bool,                        // HostHandle::present_tdb_s().1 : instant borné (simulation en retard)
    pub replay_fraction: Option<f64>,         // dernier Progress, None hors recalcul ou après 1,0
    pub selected_state_exact: bool,           // HostHandle::state_of(..).1 ; faux aussi quand l'état vient du cache d'app
    pub utc_of: fn(f64) -> Option<UtcView>,   // TDB → UTC, fournie par app (app::product_ui::utc_of, enveloppe de world::tdb_s_to_utc)
    pub g_m3_per_kg_s2: f64,                  // sim::constants::GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 (CODATA 2022 = 2018) : masse = GM / G
    // A-21 (U3) :
    pub event_log: &'a EventLog,              // HostHandle::events().log, via app::product_events::EventsCache
    pub event_statuses: &'a EventStatusesView,
    pub event_limits: &'a EventLimits,
    pub spawn_presets: &'a [SpawnPreset],     // un par type de corps créé
    pub tdb_of_text: fn(&str) -> DateInput,   // app::product_events::tdb_of_text : mêmes règles que JumpUtc
}
// ui::events_view (A-21) : types de vue remplis par app, car ui ne dépend ni de world, ni de content, ni de sim
pub struct EventStatusesView { pub applied: Option<EventKey>, pub skipped: BTreeMap<EventId, SkipView> } // Default : vide
pub struct SkipView { pub key: MessageKey, pub args: Vec<(String, String)> }
pub struct EventLimits { pub mass_max_kg: f64, pub massive_mass_min_kg: f64, pub radius_max_m: f64, pub position_max_m: f64,
    pub speed_max_m_per_s: f64, pub massive_threshold_kg: f64, pub impact_parameter_max: f64, pub aim_span_max_s: f64,
    pub star_domain_solar: (f64, f64), pub solar_mass_kg: f64, pub name_max_chars: usize }   // Default : zéros (U3a)
pub enum SpawnKindView { Meteor, Asteroid, Planet, Star }
pub struct SpawnPreset { pub kind: SpawnKindView, pub mass_kg: f64, pub radius_m: f64 }
pub enum DateInput { Tdb(f64), Format, OutOfRange { min: String, max: String }, Invalid }
pub struct UtcView { pub year: i32, pub month: u8, pub day: u8, pub hour: u8, pub minute: u8, pub second: f64 } // A-5
pub enum UiCommand {
    SetWarp(f64), Pause(bool), JumpUtc(String),
    JumpUtcConfirmed(String),                                // A-4 (U2) : saut confirmé (D57), journal et objets ajoutés abandonnés
    Rewind(f64),
    Submit { kind: String, epoch_tdb_s: f64, payload: serde_json::Value },
    SubmitNow { kind: String, payload: serde_json::Value },  // A-20 (U3) : → HostCommand::SubmitNow (ADR-0022 point 5)
    Cancel(EventId),
    Select(Option<Selection>), FlyTo(ObjectId), SetCameraMode(CameraModeRequest), SetScaleMode(ScaleMode),
    SetLang(Lang), SetExposureBias(f64), Save(String), Load(String), Quit,
}
pub struct Ui { /* Catalog, recherche et son index, texte de date, notices fermées, crédits ouverts */ }
impl Ui {
    pub fn new(catalog: Catalog) -> Self;
    pub fn frame(&mut self, ctx: &egui::Context, view: &UiView<'_>) -> Vec<UiCommand>;
    pub fn search_text(&self) -> &str;                       // U2 : texte de recherche (gardé à la bascule de langue)
    pub fn lang(&self) -> Lang;                              // U2 : langue courante du catalogue
    pub fn event_index_builds(&self) -> u32;                 // U3 (revue M1) : reconstructions de l'index du journal, pour les tests
}
pub mod command;     // UiCommand, ScaleMode
pub mod event_index; // U3 (revue M1) : EventIndex, index du journal reconstruit seulement quand (longueur, condensé des (id, seq))
                     // change, lu en O(log n) par le journal, les notices, le rapport et la surveillance des tirs ;
                     // rang (base 1) affiché partout ; paires de marée (D75) ; KIND_TIDAL_WARNING, tidal_pair, log_digest
pub mod events_view; // A-21, ci-dessus
pub mod format;      // A-6 et A-26, ci-dessous
pub mod names;       // U2 : display_name(&Object, &Catalog) -> String ; search_entries(&ObjectStore, &CategoryRegistry, &Catalog) -> Vec<SearchEntry>
pub mod panels;      // U2 : credits, inspector, notices, search, time, view ; U3 : events (+ events/journal), event_form
                     // (draw, draw_body, fidelity, input, modify, number, refusal, remove, spawn, when), impact_report (+ model)
```

**`ui::format`** (amendement A-6, U2c) :

```rust
pub enum DisplayUnit { Kg, Km, Au, KmPerS,
    J, TntKg, M, M3, JPerKg, KgM2PerS, Deg, W, K, Plain }   // A-26 (U3f) : M = m sous 10 km, km au-delà ; TntKg affiché en t de TNT ;
                                                            // Deg depuis rad ; Plain = notation scientifique sans unité
pub fn display_unit_of(unit: Unit, key: &str) -> DisplayUnit; // A-26 : affichage d'une grandeur de rapport
pub fn format_value(value_si: f64, unit: DisplayUnit, lang: Lang) -> String; // kg : 4 chiffres significatifs, notation ×10ⁿ ;
                                                                          // km : 1 décimale ; km/s : 3 ; au : 6 chiffres significatifs ; non fini → « — »
pub fn badge(p: &Provenance) -> &'static str;                             // clé ui-badge-<kind> (EF-44)
pub fn badge_detail(p: &Provenance, sources: &SourceTable, catalog: &Catalog,
                    utc_of: fn(f64) -> Option<UtcView>) -> String;        // origine (ENF-24) ; Modified : événement, loi `rule` (ADR-0024), valeur d'origine et source
```

`format_quantity` (squelette de L0, jamais appelé) est supprimé. FR : virgule décimale et espace fine insécable U+202F
pour les milliers ; EN : point et virgule. L'inspecteur appelle une variante interne (`detail`) qui nomme les objets
des entrées `Derived` et connaît l'ancre de l'état ; `badge_detail` nomme les objets par leur numéro (`#n`).

Règles d'usage de l'interface (amendements A-4 et A-5, plan U2 § 3.3, corrigés d'après le code livré le 2026-11-14) :

- Disposition : chaque panneau est un `egui::Area` ancré au bord (recherche en haut à gauche, langue et crédits en haut
  à droite, notices au centre haut, corps à droite, temps au centre bas sur deux lignes, vue en bas à gauche) ; la
  scène reste visible sous les panneaux.
- `UiView::warp_s_per_s` et `paused` sont lus dans `HostHandle::clock()` (autorité de l'hôte), plus dans
  `DispatchState`. La bascule de langue est faite par `Ui` (même catalogue, autre langue), qui émet `SetLang` pour
  `DispatchState` ; l'état des panneaux survit.
- Arguments des notices : un argument dont le nom finit par `_tdb_s` et qui se lit comme un `f64` fini est affiché en
  date UTC (`utc_of`) ; les autres tels quels. 64 notices au plus (`panels::notices::MAX_VISIBLE`).
- D57 (A-4) : seule une notice `world-jump-drops-runtime-objects` de sévérité **`Warning`** (refus de l'hôte) porte le
  bouton « Confirmer le saut » ; il émet `JumpUtcConfirmed` avec la date de **son** argument `target_tdb_s`, écrite
  `AAAA-MM-JJ hh:mm:ss.ffffff` (secondes décimales : relue par `dispatch`, elle reste dans la plage). La notice `Info`
  de même clé (saut confirmé qui a perdu des changements) n'a pas de bouton. Toute commande `JumpUtc`,
  `JumpUtcConfirmed`, `Rewind`, `Load`, `Submit` ou `Cancel` émise ferme les confirmations en attente.
- Masse affichée : propriété `mass` si présente, sinon `GM / g_m3_per_kg_s2` avec la provenance du GM ; GM d'un
  barycentre (`horizons_id` 1 à 9) : libellé « masse du système ». État marqué « ≈ » quand `selected_state_exact` est
  faux.

Règles d'usage d'U3 (amendements A-20 à A-26, d'après le code livré le 2026-11-15, `4fd26e8`) :

- « Maintenant » (D76, `event_form::when::NOW_POLICY = PauseWhileEditing`) : ouvrir un formulaire en marche émet
  `Pause(true)` ; l'envoi ou la fermeture émet `Pause(false)` si c'est le formulaire qui avait mis la pause. Un
  événement « maintenant » part en `SubmitNow`. Si l'utilisateur relance le temps pendant la saisie, une position, une
  vitesse ou un tir visé « maintenant » est **refusé localement** (`ui-form-pause-for-state`, bouton « Mettre en
  pause », formulaire gardé) ; les autres types partent en `[Pause(true), SubmitNow, Pause(false)]`. Position et
  vitesse ne se modifient que « maintenant » : en mode daté, refus local `ui-form-state-now-only` (revue U3, B1).
- Date saisie : `UiView::tdb_of_text`. Un `Submit` d'époque antérieure à `TimeContext::present_tdb_s` est refusé par
  `dispatch` (notice locale `ui-event-date-past`, aucun ordre). `SubmitNow`, comme `Submit`, ferme les confirmations
  D57 en attente.
- Journal : statut jugé à la date affichée (curseur et ignorés d'`EventStatusesView`) ; « Annuler » seulement sur les
  événements `User` (D54) ; avertissements de marée regroupés par paire (D75 : une ligne, compteur, dernière date) ;
  numéro affiché = rang dans le journal (base 1, `EventIndex::rank_of`), aussi dans le bandeau et le rapport.
- Rapports : 256 gardés au plus, **retenus jusqu'à ce que la date affichée atteigne l'époque de l'événement** (le
  monde a jusqu'à 32 j d'avance) ; un rapport d'impact ouvre sa fenêtre seul. Un tir visé créé avec la case « Mettre
  en pause à l'impact » (cochée par défaut, Q4) émet `Pause(true)` quand la date affichée atteint l'impact.
- Notices : une `Info` se ferme seule après `panels::notices::INFO_LIFETIME_S` = 8 s réelles ; `Warning` et `Error`
  restent jusqu'à fermeture.
- `format::scientific` : exposant négatif écrit `10^-8` (le glyphe U+207B manque aux polices d'egui), zéro écrit `0`,
  exposant nul omis.

`ui` dépend de `model` (`SelectedState`, provenance), `events` (`Report`), `data` (`StarRecord`), `navigation`
(`CameraModeRequest`) et `i18n`, jamais de `world` ni de `sim` (une modification de l'intégrateur ne recompile pas
l'UI) ; `HostNoticeView` est construit par `app` depuis `HostNotice`.

Conversion dans `app/src/product.rs` (`notice_view`, lot P5d) : clé et arguments relayés tels quels, jamais de texte.
`Rejected`, `EventSkipped` → `Warning` ; `Fatal` → `Error` ; `Notice` → `Info` ; `Report` → `Info` avec le rapport
(clé = son titre). A-5 (U2) : `EventApplied(id)` → notice `Info` `ui-notice-event-applied` (argument `event`) ;
`Progress` → `UiView::replay_fraction` (`app::product_ui::progress_after`) ; `Imported`, `Exported` ignorées jusqu'à U4.
A-22 (U3a) : `notice_view` remplit `HostNoticeView::event` pour `Report(id, _)`, `EventApplied(id)` et
`EventSkipped { event, .. }`, `None` sinon (test `notice_view_keeps_the_event_id`).

## `pandora-app` (R0, T-E3, T-E4, R1) et `pandora-lab` (R0) — ADR-0017

```rust
// app/src/lib.rs
pub struct AppConfig { pub root: Option<PathBuf>, pub metrics_dir: Option<PathBuf>, pub present_mode: PresentModeRequest, pub force_no_adapter: bool, pub validation: bool }
/// Implémenté par lab seulement. Avec un Driver, `run` ne charge pas `data/`, ne crée ni World ni host :
/// l'état affiché vient de `Driver::frame_state` (mesures T-E1 à T-E4 possibles après R0, sans P2 ni P4).
pub trait Driver {
    fn info(&self) -> DriverInfo;                                                 // OBLIGATOIRE (ajout de R0, pas de défaut) : identité du run
    fn fixed_time_tdb_s(&self) -> Option<f64>;
    fn frame_state(&mut self, ctx: &DriverContext) -> Result<FrameState, String>; // corps synthétiques ou issus de sim::runner
    fn update(&mut self, ctx: &DriverContext) -> Result<DriverFrame, String>;     // caméra et objets de test imposés
    fn finish(&mut self, out_dir: &Path) -> Result<(), String>;
}
pub struct DriverContext { pub frame_index: u64, pub wall_s: f64, pub viewport_px: [u32; 2] } // Copy, PartialEq
pub struct DriverFrame {                                    // Clone, PartialEq
    pub camera: CameraView, pub extra_bodies: Vec<BodyDraw>, pub done: bool,
    pub cam_altitude_m: f64,                                // ajout de R0 : altitude caméra / surface de référence, colonne `cam_altitude_m`
    pub clamped: bool,                                      // ajout de R0 : la source d'état a borné l'instant demandé, colonne `sim_clamped`
    pub capture: Option<String>,                            // ajout de R0 : nom du PNG (dans le dossier de sortie) pour cette frame, avant l'UI
}
/// Ajout de R0 : identité du run, écrite dans `run.json` (`AppConfig` ne porte pas ces champs) ; `duration_s` borne aussi le chien de garde.
pub struct DriverInfo { pub scenario: String, pub warmup_s: f64, pub duration_s: f64 } // Clone, PartialEq
pub fn run(cfg: AppConfig, driver: Option<Box<dyn Driver>>) -> std::process::ExitCode;
pub use pandora_world::{FrameState, ObjectSample};          // pour lab, qui ne dépend pas de world
pub use pandora_model::{CategoryId, ObjectId, RenderHint};
pub use pandora_render::PresentModeRequest;                 // ajout de R0 ; `driver::{Driver, DriverContext, DriverFrame, DriverInfo}` ré-exportés à la racine
// Modules publics de R0 (hors contrat de lots suivants) : bridge, cli, dispatch, driver, messages (textes bilingues de démarrage), metrics,
// orientation, paths, phase_log, png, product (état de démarrage sans Driver), shell.
// U1 : nav_input, product_camera (W-1). U2 : product_ui (W-3). U3 : product_events (W-7). R3 : sky (W-a).
```

**`app::product_events`** (A-22, U3a puis U3d) : seul point d'entrée des événements dans `app` après la couture
(`product.rs` n'a été modifié qu'en U3a) :

```rust
pub const EVENTS_REFRESH_PERIOD: Duration;                 // 250 ms : 4 lectures par seconde au plus
pub struct EventsCache { pub log: EventLog, pub statuses: EventStatusesView, pub limits: EventLimits, pub presets: Vec<SpawnPreset>, /* last_read */ }
impl EventsCache {
    pub fn ready(data: &DataSet) -> Self;                  // limites et préréglages remplis, journal vide
    pub fn refreshed(self, host: &HostHandle, data: &DataSet, notices: &[HostNotice]) -> Self; // relit HostHandle::events() si 250 ms
        // sont passées OU si une notice de l'image change le journal ; valeur remplacée, jamais mutée
    pub fn refreshed_with(self, now: Instant, data: &DataSet, notices: &[HostNotice], read: impl FnOnce() -> EventsView) -> Self; // test d5
}
pub fn event_limits() -> EventLimits;                      // content::bounds, spawn::MASSIVE_THRESHOLD_KG, sim::aim, content::stellar (test d2)
pub fn spawn_presets(data: &DataSet) -> Vec<SpawnPreset>;  // météore R = 10 m, astéroïde R = 1 km, ρ = 3 000 kg/m³ (impacts.md) ; planète = Terre (399) ; étoile = Soleil nominal (IAU 2015 B3)
pub fn tdb_of_text(text: &str) -> DateInput;               // dispatch::resolve_date : mêmes refus que JumpUtc
```

**`app::sky`** (A-4, R3d) : seul appelant de `Renderer::set_stars`, une fois, dans la branche produit de `shell.rs`
(la source `Driver` de `lab` n'installe pas d'étoiles) :

```rust
pub fn star_draw(record: &StarRecord) -> StarDraw;         // direction à J2016,0, μ⃗, distance en pc, V, température (NaN sans couleur)
pub fn star_draws(catalog: &StarCatalog) -> Vec<StarDraw>; // ordre du catalogue (V croissante)
pub fn brightest_prefix(draws: &[StarDraw], v_max: f32) -> &[StarDraw]; // repli « coupe à V ≤ v_max » ; non utilisé (D79 : catalogue complet)
pub fn load_draws(root: &Path) -> Result<Vec<StarDraw>, String>;
pub fn install(renderer: &mut Renderer, root: &Path) -> Result<usize, String>; // erreur → boîte de dialogue de démarrage ; durée journalisée (~160 ms)
```

**Taille de fenêtre de mesure** (`shell.rs`, R3e) : `pub const MEASURE_CLIENT_SIZE: [u32; 2] = [1920, 1080]`. Le produit
interactif l'impose (fenêtre non redimensionnable) quand un `Driver` est présent **ou** quand la variable
d'environnement `PANDORA_MEASURE_SIZE` est posée ; sinon la fenêtre garde la règle d'U2 (80 % du moniteur). Sert les
mesures ENF-01 et ENF-04 en 1080p (`measurements/r3/README.md`).

**`app::dispatch`** (amendement A-7, U2d) :

```rust
pub struct TimeContext { pub present_tdb_s: f64, pub earliest_tdb_s: f64 }     // date présentée, HostHandle::earliest_tdb_s
pub struct Dispatched { pub state: DispatchState, pub host: Vec<HostCommand>, pub camera: Option<CameraAction>,
                        pub notices: Vec<HostNoticeView> }                     // refus locaux (Warning), jamais d'ordre dans ce cas
pub fn dispatch(state: &DispatchState, command: UiCommand, user_dir: &Path, time: &TimeContext) -> Dispatched;
pub fn parse_utc(text: &str) -> Option<UtcDateTime>;  // « AAAA-MM-JJ hh:mm:ss[.fff] », `T` admis ; seconde dans [0 ; 61[
```

Routage des événements (A-20, A-22, U3) : `Submit` d'époque finie `< present_tdb_s` → notice locale
`ui-event-date-past`, aucun ordre ; sinon `HostCommand::Submit` ; époque non finie : ignoré (journal). `SubmitNow` →
`HostCommand::SubmitNow` tel quel ; `Cancel(id)` → `HostCommand::Cancel(id)`.

Routage du temps (Q2 = A) : `JumpUtc(texte)` → format invalide : notice `ui-date-format` ; année hors 1 à 9999, avant
1972 (`BeforeLeapTable`) ou hors `[RANGE_MIN_TDB_S ; RANGE_MAX_TDB_S]` : `ui-date-out-of-range` (args `date`, `min`,
`max` en UTC calculés depuis ces constantes : borne basse arrondie à la seconde suivante, haute à la seconde
précédente, soit « 1975-12-31 23:59:14 » et « 2076-12-30 23:58:50 ») ; date inexistante : `time-invalid-date` ;
`earliest ≤ t ≤ present` : `HostCommand::Rewind(t)` (journal gardé, D53) ; sinon `HostCommand::Jump(t)`.
`JumpUtcConfirmed(texte)` → mêmes refus, puis `HostCommand::JumpConfirmed(t)`, jamais un retour arrière.
`UiCommand::Rewind(t)` suit la même règle (`Jump` hors de l'historique présenté) ; non fini : ignoré. Aucune commande
de l'interface ne vise ]date présentée ; instant du monde].

**`app::product_ui`** (U2d, fonctions pures appelées par `product.rs`) : `utc_of(f64) -> Option<UtcView>` ;
`STATE_PATIENCE: Duration` (4 ms) et `read_with_patience(patience, read) -> Option<T>` : `state_of` relu au plus
4 ms par image (une tentative toujours faite ; `try_lock` côté hôte, le fil physique ne lève pas le pied) ;
`SelectedCache::resolve(self, selected, fetched) -> (Self, Option<StateEntry>)` : sous verrou, le dernier état du
**même** objet, marqué non exact ; `progress_after(previous, &HostNotice) -> Option<f64>`.

Ordre de démarrage (`shell.rs`, R0). L'exécutable n'a pas de console (`windows_subsystem = "windows"`) : toute erreur
de démarrage passe par `win_dialog::show(Error, …)` avec le texte traduit, puis sortie code ≠ 0.

1. `Catalog` (intégré, ne lit aucun fichier) ;
2. `paths` : racine introuvable → boîte de dialogue « données introuvables » ;
3. `render::probe_adapter` : échec → boîte de dialogue « pilote ou GPU incompatible », marche à suivre (EF-34b, CA-66) ;
4. fenêtre → `Renderer::new` ;
5. **sans `Driver`** : données → `World` → `host::spawn` → boucle (`latest_into` à chaque frame) ;
   **avec `Driver`** (lab) : ni données, ni `World`, ni host ; boucle sur `Driver::frame_state` et `Driver::update`,
   puis `Driver::finish` (ADR-0017).

- `pandora` (produit) : `pandora.exe [--root DIR] [--metrics DIR] [--present-mode immediate|mailbox|fifo]
  [--force-no-adapter] [--validation]` ; sans option : produit normal. `--metrics` écrit `frames.csv` et `run.json`
  (format porté, + mode de présentation demandé / obtenu, CA-14, + `SnapshotStats`) ; `--force-no-adapter` sert au
  test d'EF-34b.
- Fonctionnalité Cargo `profiling` de `pandora-app` (et `pandora-render`) : active `tracy-client` (zones nommées,
  CA-11). Absente par défaut et du dossier portable (ADR-0017).
- `pandora-lab` : `pandora-lab --scenario path|jitter|zfight|drawcalls|stars --out DIR [options du prototype]` ;
  appelle `pandora_app::run` avec un `Driver` ; définitions de la spec 002 § 4.3 à 4.5 à l'identique ; `path` et
  `jitter` font tourner `sim::runner` sur la fixture `crates/lab/fixtures/scene-r1.json` (portée du prototype).
- **Écart provisoire de R0, résolu en T-E1 (W-6)** : `crates/lab/src/bodies.rs` utilise `sim::runner::start` (IAS15, 1PN)
  + `set_target_tdb_s` + `sample_into` ; un saut en avant attend au plus 10 s que le fil physique produise l'instant
  demandé ; `DriverFrame::clamped` reporte le bornage réel (`Scene::take_clamped`). Les mesures `path` et `jitter`
  antérieures à T-E1 (orbites circulaires de R0) restent « non comparables à CA-20 ».
