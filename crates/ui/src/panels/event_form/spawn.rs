//! Formulaires de `spawn-body` (plan U3 § 2.4, EF-21 à EF-23), préréglage, nom, masse, rayon : « Créer un astéroïde »
//! et « Créer un météore » (type fixé, trajectoire libre, relative ou visée) ; tir visé depuis la fiche d'un corps (les
//! quatre types, visée seulement : une planète ou une étoile se crée par le créateur). `object` est omis de la charge utile : le monde l'attribue.

use pandora_i18n::keys::{creator as creator_tx, ui};
use pandora_i18n::{Arg, Catalog};
use pandora_model::{ObjectId, RegionId};
use serde_json::{Value, json};

use crate::creator::units::KM_M;
use crate::events_view::SpawnKindView;
use crate::format::{MISSING, plain_number};
use crate::names::display_name;
use crate::ui::UiView;

use super::input;
use super::kinds;
use super::number::{mass_text, norm, parse_number};
use super::refusal::{Field, FormRefusal, Reason};
use super::spawn_input::{angle, quantity, radius_unit};
use super::when::{self, PauseInfo, Submission, WhenState};

/// Défauts du tir visé, repris du scénario de démonstration EF-30 (plan U3 § 2.4) : impact 20 jours après le départ,
/// vitesse 20 000 m/s, direction (0,3 ; −0,5 ; 0,8), b = 0,7071 (angle ≈ 45°), azimut 1,0 rad.
pub const AIM_DEFAULT_DAYS: f64 = 20.0;
pub const AIM_DEFAULT_SPEED_M_PER_S: f64 = 20_000.0;
pub const AIM_DEFAULT_DIRECTION: [f64; 3] = [0.3, -0.5, 0.8];
/// Valeur écrite du scénario EF-30 (4 chiffres), pas 1/√2 : le tir de démonstration utilise ce littéral.
#[allow(clippy::approx_constant)]
pub const AIM_DEFAULT_IMPACT_PARAMETER: f64 = 0.7071;
pub const AIM_DEFAULT_AZIMUTH_RAD: f64 = 1.0;
/// Cible du tir quand rien n'est sélectionné : la Lune (nom anglais de `data/bodies/bodies.json`).
pub(crate) const DEFAULT_AIM_TARGET_NAME: &str = "Moon";
const DAY_S: f64 = 86_400.0;
const SOLAR_DECIMALS: usize = 3;
const UNIT_KG: &str = "kg";
const UNIT_KM_PER_S: &str = "km/s";
/// Au-delà, la valeur relue en puissance de dix aide à lire le champ.
const READBACK_FROM: f64 = 1.0e6;

/// Trajectoire initiale (EF-22, EF-23).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrajectoryChoice {
    /// Barycentrique : état saisi tel quel, dans le repère de la région.
    Free,
    /// Relative à un corps : état saisi ajouté à celui du corps.
    Relative,
    /// Visée : le projectile touche la cible à la date d'impact.
    Aimed,
}

/// Entrée du menu « Créer » qui passe par `spawn-body`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmallBody {
    Asteroid,
    Meteor,
}

/// Classe du corps créé (EF-21).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyClass {
    TestMass,
    Massive,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpawnState {
    /// Rubrique « Préréglages » affichée.
    pub aid: crate::creator::aid::Cache,
    /// Masse, rayon et masse volumique écrits par le curseur : la masse volumique ne dérive pas d'un cran à l'autre.
    pub(super) slid: Option<(String, String, f64)>,
    pub kind: SpawnKindView,
    /// Tir visé ouvert depuis la fiche d'un corps : le type se choisit, la trajectoire est la visée.
    pub launch: bool,
    pub name: String,
    pub mass: String,
    pub radius: String,
    pub trajectory: TrajectoryChoice,
    pub reference: Option<ObjectId>,
    pub region: Option<RegionId>,
    pub position: [String; 3],
    pub velocity: [String; 3],
    pub target: Option<ObjectId>,
    pub impact_days: String,
    pub speed: String,
    pub direction: [String; 3],
    /// Angle entre la vitesse d'arrivée et la verticale du point touché, degrés (0 : de face).
    pub impact_angle_deg: String,
    pub azimuth_deg: String,
    /// Les distances saisies sont en km (autour d'un corps qui n'est pas une étoile).
    pub(super) in_km: bool,
    /// Q4 : mettre en pause quand la date affichée atteint l'impact ; cochée par défaut pour un tir visé seulement, et
    /// proposée seulement pour lui (revue U3, M2).
    pub pause_at_impact: bool,
    pub when: WhenState,
}

fn plain(value: f64) -> String {
    quantity(value, 1.0)
}

fn kind_key(kind: SpawnKindView) -> &'static str {
    match kind {
        SpawnKindView::Meteor => ui::FORM_SPAWN_KIND_METEOR,
        SpawnKindView::Asteroid => ui::FORM_SPAWN_KIND_ASTEROID,
        SpawnKindView::Planet => ui::FORM_SPAWN_KIND_PLANET,
        SpawnKindView::Star => ui::FORM_SPAWN_KIND_STAR,
    }
}

fn kind_payload(kind: SpawnKindView) -> &'static str {
    match kind {
        SpawnKindView::Meteor => "meteor",
        SpawnKindView::Asteroid => "asteroid",
        SpawnKindView::Planet => "planet",
        SpawnKindView::Star => "star",
    }
}

const KINDS: [SpawnKindView; 4] = [
    SpawnKindView::Meteor,
    SpawnKindView::Asteroid,
    SpawnKindView::Planet,
    SpawnKindView::Star,
];

impl SpawnState {
    /// Formulaire de création d'un météore (préréglage), trajectoire libre ; `selected` sert de référence et de cible.
    pub fn new(view: &UiView<'_>, selected: Option<ObjectId>) -> Self {
        let first = view.objects.iter().next().map(|o| o.id);
        let moon = view
            .objects
            .iter()
            .find(|o| o.name == DEFAULT_AIM_TARGET_NAME)
            .map(|o| o.id);
        let region = selected
            .and_then(|id| view.objects.get(id))
            .map(|o| o.region)
            .or_else(|| view.regions.first().map(|r| r.id));
        let mut state = Self {
            aid: Default::default(),
            slid: None,
            kind: SpawnKindView::Meteor,
            launch: false,
            name: String::new(),
            mass: String::new(),
            radius: String::new(),
            trajectory: TrajectoryChoice::Free,
            reference: selected.or(first),
            region,
            position: std::array::from_fn(|_| plain(0.0)),
            velocity: std::array::from_fn(|_| plain(0.0)),
            target: selected.or(moon),
            impact_days: plain(AIM_DEFAULT_DAYS),
            speed: quantity(AIM_DEFAULT_SPEED_M_PER_S, KM_M),
            direction: AIM_DEFAULT_DIRECTION.map(plain),
            impact_angle_deg: angle(AIM_DEFAULT_IMPACT_PARAMETER.asin()),
            azimuth_deg: angle(AIM_DEFAULT_AZIMUTH_RAD),
            in_km: false,
            pause_at_impact: false,
            when: WhenState::default(),
        };
        state.apply_preset(view);
        state
    }

    /// Formulaire « Créer un astéroïde » ou « Créer un météore » : préréglage de ce type, trajectoire libre.
    pub fn small(view: &UiView<'_>, selected: Option<ObjectId>, body: SmallBody) -> Self {
        let mut state = Self {
            kind: match body {
                SmallBody::Asteroid => SpawnKindView::Asteroid,
                SmallBody::Meteor => SpawnKindView::Meteor,
            },
            ..Self::new(view, selected)
        };
        state.apply_preset(view);
        state.propose_belt_orbit(view);
        state
    }

    /// Formulaire de tir visé sur `target`.
    pub fn aimed_at(view: &UiView<'_>, target: ObjectId) -> Self {
        Self {
            launch: true,
            trajectory: TrajectoryChoice::Aimed,
            target: Some(target),
            ..Self::new(view, Some(target))
        }
    }

    /// Nom proposé : le libellé du type, dans la langue courante.
    pub fn with_default_name(self, catalog: &Catalog) -> Self {
        let name = catalog.tr(kind_key(self.kind), &[]);
        let mut state = Self { name, ..self };
        state.localize(catalog.lang());
        state
    }

    fn apply_preset(&mut self, view: &UiView<'_>) {
        if let Some(preset) = view.spawn_presets.iter().find(|p| p.kind == self.kind) {
            self.mass = mass_text(preset.mass_kg);
            self.radius = quantity(preset.radius_m, radius_unit(self.kind).1);
        }
    }

    /// Change de type : préréglage de ce type ; le nom suit le libellé tant que l'utilisateur ne l'a pas changé.
    pub fn set_kind(&mut self, view: &UiView<'_>, catalog: &Catalog, kind: SpawnKindView) {
        let untouched =
            self.name.trim().is_empty() || self.name == catalog.tr(kind_key(self.kind), &[]);
        self.kind = kind;
        if untouched {
            self.name = catalog.tr(kind_key(kind), &[]);
        }
        self.apply_preset(view);
        self.localize(catalog.lang());
    }
}

fn massive_of(kind: SpawnKindView, mass_kg: f64, threshold_kg: f64) -> bool {
    match kind {
        SpawnKindView::Planet | SpawnKindView::Star => true,
        SpawnKindView::Meteor | SpawnKindView::Asteroid => mass_kg >= threshold_kg,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpawnModel {
    pub title: String,
    pub kind_label: String,
    pub kinds: Vec<(SpawnKindView, String)>,
    pub name_label: String,
    pub name_error: Option<String>,
    pub mass_label: String,
    pub mass_unit: &'static str,
    pub mass_readback: String,
    pub mass_error: Option<String>,
    pub radius_label: String,
    pub radius_unit: &'static str,
    pub radius_readback: String,
    pub radius_error: Option<String>,
    /// « masse-test » ou « corps massif » selon le type et la masse (EF-21) ; `None` : masse illisible.
    pub class: Option<BodyClass>,
    /// Indications non bloquantes (D55 pour une masse-test, gravité d'un corps massif).
    pub hints: Vec<String>,
    /// Aperçu « hors domaine » d'une masse d'étoile (EF-19) ; ne bloque pas.
    pub out_of_domain: Option<String>,
    pub trajectory_label: String,
    pub trajectories: Vec<(TrajectoryChoice, String)>,
    /// D'où se mesurent la position et la vitesse d'une trajectoire libre.
    pub trajectory_hint: Option<String>,
    pub position_unit: &'static str,
    pub velocity_unit: &'static str,
    /// Sens de l'angle d'impact.
    pub aim_hint: String,
    /// La case « Mettre en pause à l'impact » n'existe que pour un tir visé.
    pub pause_at_impact_visible: bool,
    pub pause_at_impact_label: String,
    pub create_label: String,
    pub cancel_label: String,
}

fn readback(text: &str, catalog: &Catalog) -> String {
    // Un champ déjà écrit en puissance de dix n'a pas à être relu.
    let large = parse_number(text).filter(|v| v.abs() >= READBACK_FROM && !text.contains('×'));
    large.map_or_else(String::new, |v| {
        catalog.tr(
            ui::FORM_READBACK,
            &[(
                "value",
                Arg::Str(&super::number::readback(v, catalog.lang())),
            )],
        )
    })
}

fn out_of_domain(state: &SpawnState, view: &UiView<'_>, catalog: &Catalog) -> Option<String> {
    let limits = view.event_limits;
    if state.kind != SpawnKindView::Star || limits.solar_mass_kg <= 0.0 {
        return None;
    }
    let solar = state.mass_kg(view)? / limits.solar_mass_kg;
    let (min, max) = limits.star_domain_solar;
    (solar < min || solar > max).then(|| {
        let lang = catalog.lang();
        catalog.tr(
            ui::FORM_STAR_OUT_OF_DOMAIN,
            &[
                ("min", Arg::Str(&plain_number(min, SOLAR_DECIMALS, lang))),
                ("max", Arg::Str(&plain_number(max, SOLAR_DECIMALS, lang))),
            ],
        )
    })
}

fn class_of(state: &SpawnState, view: &UiView<'_>) -> Option<BodyClass> {
    let threshold_kg = view.event_limits.massive_threshold_kg;
    let mass = state.mass_kg(view);
    let massive = match state.kind {
        SpawnKindView::Planet | SpawnKindView::Star => true,
        SpawnKindView::Meteor | SpawnKindView::Asteroid => {
            massive_of(state.kind, mass?, threshold_kg)
        }
    };
    Some(if massive {
        BodyClass::Massive
    } else {
        BodyClass::TestMass
    })
}

fn name_error(state: &SpawnState, max: usize) -> Option<FormRefusal> {
    check_name(&state.name, max).err()
}

fn check_name(name: &str, max: usize) -> Result<String, FormRefusal> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(FormRefusal::new(Field::Name, Reason::NameEmpty));
    }
    if trimmed.chars().count() > max {
        return Err(FormRefusal::new(Field::Name, Reason::NameTooLong { max }));
    }
    Ok(trimmed.to_owned())
}

/// Titre : le type créé, ou le corps visé par un tir.
pub fn title(state: &SpawnState, view: &UiView<'_>, catalog: &Catalog) -> String {
    if state.launch {
        let target = state
            .target
            .and_then(|id| view.objects.get(id))
            .map_or_else(|| MISSING.to_owned(), |o| display_name(o, catalog));
        return catalog.tr(ui::FORM_TITLE_LAUNCH, &[("name", Arg::Str(&target))]);
    }
    let key = match state.kind {
        SpawnKindView::Asteroid => ui::FORM_TITLE_NEW_ASTEROID,
        // `launch` seul permet de choisir une planète ou une étoile.
        _ => ui::FORM_TITLE_NEW_METEOR,
    };
    catalog.tr(key, &[])
}

/// Bouton de validation : « Lancer » pour un tir depuis la fiche d'un corps, « Créer » sinon.
pub(crate) fn submit_key(state: &SpawnState) -> &'static str {
    if state.launch {
        ui::FORM_LAUNCH
    } else {
        ui::FORM_CREATE
    }
}

fn kind_choices(state: &SpawnState, catalog: &Catalog) -> Vec<(SpawnKindView, String)> {
    let kinds: &[SpawnKindView] = if state.launch { &KINDS } else { &[] };
    kinds
        .iter()
        .map(|&k| (k, catalog.tr(kind_key(k), &[])))
        .collect()
}

fn trajectory_choices(state: &SpawnState, catalog: &Catalog) -> Vec<(TrajectoryChoice, String)> {
    if state.launch {
        return Vec::new();
    }
    [
        (TrajectoryChoice::Free, ui::FORM_TRAJECTORY_FREE),
        (TrajectoryChoice::Relative, ui::FORM_TRAJECTORY_RELATIVE),
        (TrajectoryChoice::Aimed, ui::FORM_TRAJECTORY_AIMED),
    ]
    .map(|(choice, key)| (choice, catalog.tr(key, &[])))
    .to_vec()
}

/// Modèle d'affichage du formulaire.
/// Région où la saisie placera le corps : celle choisie, ou celle du corps de référence ou visé.
fn retained_region(state: &SpawnState, view: &UiView<'_>) -> Option<RegionId> {
    let of = |id: Option<ObjectId>| id.and_then(|id| view.objects.get(id)).map(|o| o.region);
    match state.trajectory {
        TrajectoryChoice::Free => state.region,
        TrajectoryChoice::Relative => of(state.reference),
        TrajectoryChoice::Aimed => of(state.target),
    }
}

pub fn model(state: &SpawnState, view: &UiView<'_>, catalog: &Catalog) -> SpawnModel {
    let limits = view.event_limits;
    let class = class_of(state, view);
    let massive = class == Some(BodyClass::Massive);
    let mut hints = Vec::new();
    match class {
        Some(BodyClass::TestMass) => hints.push(catalog.tr(ui::FORM_HINT_TEST_MASS, &[])),
        Some(BodyClass::Massive) => hints.push(catalog.tr(ui::FORM_HINT_MASSIVE, &[])),
        None => {}
    }
    if retained_region(state, view).is_some_and(|r| r != RegionId(0)) {
        hints.push(catalog.tr(creator_tx::TX12_ISOLATED, &[]));
    }
    let error = |e: Option<FormRefusal>| e.map(|e| e.message(catalog));
    SpawnModel {
        title: title(state, view, catalog),
        kind_label: catalog.tr(ui::FORM_KIND, &[]),
        kinds: kind_choices(state, catalog),
        name_label: catalog.tr(ui::FORM_NAME, &[]),
        name_error: error(name_error(state, limits.name_max_chars)),
        mass_label: catalog.tr(ui::FORM_MASS, &[]),
        mass_unit: UNIT_KG,
        mass_readback: readback(&state.mass, catalog),
        mass_error: error(mass_of(state, view, massive).err()),
        radius_label: catalog.tr(ui::FORM_RADIUS, &[]),
        radius_unit: radius_unit(state.kind).0,
        radius_readback: readback(&state.radius, catalog),
        radius_error: error(radius_of(state, view).err()),
        class,
        hints,
        out_of_domain: out_of_domain(state, view, catalog),
        trajectory_label: catalog.tr(ui::FORM_TRAJECTORY, &[]),
        trajectories: trajectory_choices(state, catalog),
        trajectory_hint: (!state.launch && state.trajectory == TrajectoryChoice::Free)
            .then(|| catalog.tr(ui::FORM_TRAJECTORY_FREE_HINT, &[])),
        position_unit: state.distance_unit().0,
        velocity_unit: UNIT_KM_PER_S,
        aim_hint: catalog.tr(ui::FORM_AIM_ANGLE, &[]),
        pause_at_impact_visible: state.trajectory == TrajectoryChoice::Aimed,
        pause_at_impact_label: catalog.tr(ui::FORM_PAUSE_AT_IMPACT, &[]),
        create_label: catalog.tr(submit_key(state), &[]),
        cancel_label: catalog.tr(ui::FORM_CANCEL, &[]),
    }
}

fn mass_of(state: &SpawnState, view: &UiView<'_>, massive: bool) -> Result<f64, FormRefusal> {
    let value = state.mass_kg(view);
    let value = value.ok_or_else(|| FormRefusal::new(Field::Mass, Reason::NotANumber))?;
    input::check_mass(value, view.event_limits, massive)
}

fn radius_of(state: &SpawnState, view: &UiView<'_>) -> Result<f64, FormRefusal> {
    let value = state.radius_m(view);
    let value = value.ok_or_else(|| FormRefusal::new(Field::Radius, Reason::NotANumber))?;
    input::check_radius(value, view.event_limits)
}

fn no_target(field: Field) -> FormRefusal {
    FormRefusal::new(field, Reason::NoTarget)
}

/// Région d'un objet de la vue.
fn region_of(
    view: &UiView<'_>,
    id: Option<ObjectId>,
    field: Field,
) -> Result<RegionId, FormRefusal> {
    let id = id.ok_or_else(|| no_target(field))?;
    view.objects
        .get(id)
        .map(|o| o.region)
        .ok_or_else(|| no_target(field))
}

fn free_state(state: &SpawnState, view: &UiView<'_>) -> Result<Value, FormRefusal> {
    let unit = state.distance_unit().1;
    let position = input::vector(&state.position, Field::Position)?.map(|v| v * unit);
    let velocity = input::vector(&state.velocity, Field::Velocity)?.map(|v| v * KM_M);
    input::check_position(position, view.event_limits)?;
    input::check_velocity(velocity, view.event_limits)?;
    Ok(input::state_json(position, velocity))
}

fn aimed_trajectory(
    state: &SpawnState,
    view: &UiView<'_>,
    departure_tdb_s: f64,
) -> Result<Value, FormRefusal> {
    let limits = view.event_limits;
    let target = state.target.ok_or_else(|| no_target(Field::Target))?;
    let days = input::number(&state.impact_days, Field::ImpactDays)?;
    let span_s = days * DAY_S;
    if !(span_s > 0.0 && span_s <= limits.aim_span_max_s) {
        return Err(FormRefusal::new(
            Field::ImpactDays,
            Reason::ImpactWindow {
                span_days: limits.aim_span_max_s / DAY_S,
            },
        ));
    }
    let speed = state
        .speed_m_per_s()
        .ok_or_else(|| FormRefusal::new(Field::ImpactSpeed, Reason::NotANumber))?;
    if speed <= 0.0 {
        return Err(FormRefusal::new(
            Field::ImpactSpeed,
            Reason::SpeedNotPositive,
        ));
    }
    if speed >= limits.speed_max_m_per_s {
        return Err(FormRefusal::new(
            Field::ImpactSpeed,
            Reason::SpeedMax {
                max: limits.speed_max_m_per_s,
            },
        ));
    }
    let direction = input::vector(&state.direction, Field::Direction)?;
    if norm(direction) == 0.0 {
        return Err(FormRefusal::new(Field::Direction(0), Reason::DirectionZero));
    }
    let b = impact_parameter(state, limits.impact_parameter_max)?;
    let azimuth = state
        .azimuth_rad()
        .ok_or_else(|| FormRefusal::new(Field::Azimuth, Reason::NotANumber))?;
    Ok(json!({
        "frame": "aimed",
        "target": target.0,
        "impact_epoch_tdb_s": departure_tdb_s + span_s,
        "impact_speed_m_per_s": speed,
        "arrival_direction": input::array(direction),
        "impact_parameter": b,
        "azimuth_rad": azimuth,
    }))
}

/// `b` déduit de l'angle saisi ; le refus porte les bornes de `b`, affichées en degrés.
fn impact_parameter(state: &SpawnState, max: f64) -> Result<f64, FormRefusal> {
    input::number(&state.impact_angle_deg, Field::ImpactParameter)?;
    state
        .impact_parameter_of()
        .filter(|b| (0.0..=max).contains(b))
        .ok_or_else(|| {
            FormRefusal::new(
                Field::ImpactParameter,
                Reason::ImpactParameter { min: 0.0, max },
            )
        })
}

/// Charge utile de `spawn-body` et instant, ou refus local (aucune commande).
pub fn submission(state: &SpawnState, view: &UiView<'_>) -> Result<Submission, FormRefusal> {
    let limits = view.event_limits;
    let name = check_name(&state.name, limits.name_max_chars)?;
    let massive = massive_of(
        state.kind,
        state.mass_kg(view).unwrap_or(0.0),
        limits.massive_threshold_kg,
    );
    let mass_kg = mass_of(state, view, massive)?;
    let radius_m = radius_of(state, view)?;
    let timing = when::resolve(&state.when, view)?;
    let (region, trajectory) = match state.trajectory {
        TrajectoryChoice::Free => (
            region_of_free(state, view)?,
            json!({ "frame": "barycentric", "state": free_state(state, view)? }),
        ),
        TrajectoryChoice::Relative => (
            region_of(view, state.reference, Field::Reference)?,
            json!({
                "frame": "relative",
                "reference": state.reference.map_or(0, |r| r.0),
                "state": free_state(state, view)?,
            }),
        ),
        TrajectoryChoice::Aimed => {
            let region = region_of(view, state.target, Field::Target)?;
            let trajectory = aimed_trajectory(state, view, when::departure_tdb_s(timing, view))?;
            when::require_paused(timing, view)?;
            (region, trajectory)
        }
    };
    Ok(Submission {
        kind: kinds::SPAWN_BODY,
        payload: json!({
            "kind": kind_payload(state.kind),
            "name": name,
            "region": region.0,
            "mass_kg": mass_kg,
            "radius_m": radius_m,
            "trajectory": trajectory,
        }),
        timing,
    })
}

fn region_of_free(state: &SpawnState, view: &UiView<'_>) -> Result<RegionId, FormRefusal> {
    state
        .region
        .or_else(|| view.regions.first().map(|r| r.id))
        .ok_or_else(|| no_target(Field::Reference))
}

/// Commandes du formulaire selon la politique de « maintenant » (D76).
pub fn commands(
    state: &SpawnState,
    view: &UiView<'_>,
    pause: PauseInfo,
) -> Result<Vec<crate::command::UiCommand>, FormRefusal> {
    submission(state, view).map(|s| s.into_commands(when::NOW_POLICY, pause))
}
