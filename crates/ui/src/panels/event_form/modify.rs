//! Formulaire « Modifier un corps » (plan U3 § 2.4, EF-16 à EF-19) : exactement masse (kg), rayon (km, ou m sous 1 km),
//! position (au) et vitesse (km/s), les unités des formulaires de création. `model` rend l'affichage ; `submission` rend
//! la charge utile de `modify-body` en SI, ou le refus local. Un champ inchangé n'est pas envoyé : l'affichage arrondi ne
//! change aucun bit.

use pandora_i18n::keys::ui;
use pandora_i18n::{Arg, Catalog, Lang};
use pandora_model::{
    DynamicsRole, Object, ObjectId, PropertyKey, SelectedState, Selection, StateVector, Unit, keys,
};
use serde_json::{Value, json};

use crate::creator::units::{AU_M, KM_M};
use crate::format::plain_number;
use crate::names::display_name;
use crate::ui::UiView;

use super::input;
use super::kinds;
use super::number::{mass_text, parse_number, readback};
use super::refusal::{Field, FormRefusal, Reason};
use super::spawn_input::{quantity, shown};
use super::when::{self, PauseInfo, Submission, WhenMode, WhenState};

/// Identifiant de la catégorie des étoiles (`content::categories::Star`) : seule celle-ci admet la relation stellaire.
const STAR_CATEGORY: &str = "star";
/// Décimales de la relecture d'une masse d'étoile, en masses solaires.
const SOLAR_DECIMALS: usize = 4;
const DOMAIN_DECIMALS: usize = 3;
/// Symboles d'unité des quatre champs (identiques dans les deux langues).
const UNIT_KG: &str = "kg";
const UNIT_M: &str = "m";
const UNIT_KM: &str = "km";
const UNIT_AU: &str = "au";
const UNIT_KM_PER_S: &str = "km/s";
/// Chiffres significatifs d'une position et d'une vitesse préremplies.
const STATE_DIGITS: usize = 10;
/// Au-delà, la valeur relue en puissance de dix aide à lire le champ.
const READBACK_FROM: f64 = 1.0e6;

/// Les quatre grandeurs modifiables (EF-16).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModifyField {
    Mass,
    Radius,
    Position,
    Velocity,
}

/// Loi de rayon après un changement de masse (EF-17).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LawChoice {
    /// La loi par défaut de la cible : `radius_law` est omis.
    #[default]
    Default,
    ConstantDensity,
    ConstantRadius,
    /// Relation masse-rayon stellaire : une étoile seulement.
    Stellar,
}

impl LawChoice {
    fn payload_text(self) -> Option<&'static str> {
        match self {
            Self::Default => None,
            Self::ConstantDensity => Some("constant-density"),
            Self::ConstantRadius => Some("constant-radius"),
            Self::Stellar => Some("stellar"),
        }
    }
}

/// Repère de la saisie de position et de vitesse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameChoice {
    /// Relatif au primaire de la région (défaut, comme le panneau du corps).
    Primary,
    /// Barycentrique de la région : le repère de la charge utile.
    Barycentric,
}

/// Textes préremplis, pour reconnaître un champ inchangé.
#[derive(Debug, Clone, PartialEq, Default)]
struct Initial {
    mass: String,
    radius: String,
    position: [String; 3],
    velocity: [String; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModifyState {
    pub object: ObjectId,
    pub mass: String,
    pub radius: String,
    pub position: [String; 3],
    pub velocity: [String; 3],
    pub law: LawChoice,
    pub frame: FrameChoice,
    pub when: WhenState,
    /// Unité du rayon et sa valeur en m.
    radius_unit: (&'static str, f64),
    /// Langue des nombres préremplis (séparateur décimal).
    lang: Lang,
    initial: Initial,
    /// L'utilisateur a choisi le repère à la main : un nouveau préremplissage le garde.
    frame_chosen: bool,
}

/// L'objet visé et ce que la vue sait de lui.
struct Target<'a> {
    object: &'a Object,
    role: DynamicsRole,
    is_star: bool,
    /// État publié de cet objet (seulement s'il est la sélection).
    state: Option<&'a SelectedState>,
    exact: bool,
}

impl Target<'_> {
    fn massive(&self) -> bool {
        self.role == DynamicsRole::Massive
    }

    /// Position et vitesse modifiables : état exact de l'objet connu.
    fn state_active(&self) -> bool {
        self.exact && self.state.is_some()
    }
}

fn target<'a>(view: &'a UiView<'_>, id: ObjectId) -> Option<Target<'a>> {
    let object = view.objects.get(id)?;
    let role = view
        .categories
        .get(&object.category)
        .map_or(DynamicsRole::Massive, |c| c.dynamics_role());
    let selected_here = view.selected == Some(Selection::Object(id));
    Some(Target {
        object,
        role,
        is_star: object.category.0 == STAR_CATEGORY,
        state: view.selected_state.filter(|_| selected_here),
        exact: view.selected_state_exact,
    })
}

/// Masse actuelle : la propriété `mass`, sinon `GM / G`.
fn current_mass(object: &Object, g: f64) -> Option<f64> {
    let get = |key: &str| object.properties.get(&PropertyKey::new(key));
    get(keys::MASS).map(|q| q.value_si).or_else(|| {
        (g.is_finite() && g > 0.0)
            .then(|| get(keys::GM).map(|q| q.value_si / g))
            .flatten()
    })
}

fn state_texts(state: &SelectedState, frame: FrameChoice) -> Option<([String; 3], [String; 3])> {
    let state_vector: StateVector = match frame {
        FrameChoice::Primary => state.heliocentric?,
        FrameChoice::Barycentric => state.local,
    };
    Some((
        state_vector
            .position_m
            .map(|v| shown(v, AU_M, STATE_DIGITS)),
        state_vector
            .velocity_m_per_s
            .map(|v| shown(v, KM_M, STATE_DIGITS)),
    ))
}

fn localized_text(text: String, lang: Lang) -> String {
    if lang == Lang::Fr {
        text.replace('.', ",")
    } else {
        text
    }
}

impl ModifyState {
    /// Formulaire prérempli avec les valeurs actuelles de `object` ; `None` si l'objet n'existe pas.
    pub fn new(view: &UiView<'_>, object: ObjectId) -> Option<Self> {
        let target = target(view, object)?;
        let frame = if target.state.is_some_and(|s| s.heliocentric.is_some()) {
            FrameChoice::Primary
        } else {
            FrameChoice::Barycentric
        };
        let mass =
            current_mass(target.object, view.g_m3_per_kg_s2).map_or_else(String::new, mass_text);
        let radius_m = target
            .object
            .properties
            .get(&PropertyKey::new(keys::RADIUS))
            .map(|q| q.value_si);
        let radius_unit = match radius_m {
            Some(r) if r < KM_M => (UNIT_M, 1.0),
            _ => (UNIT_KM, KM_M),
        };
        let radius = radius_m.map_or_else(String::new, |r| quantity(r, radius_unit.1));
        let (position, velocity) = target
            .state
            .filter(|_| target.exact)
            .and_then(|s| state_texts(s, frame))
            .unwrap_or_default();
        let initial = Initial {
            mass: mass.clone(),
            radius: radius.clone(),
            position: position.clone(),
            velocity: velocity.clone(),
        };
        Some(Self {
            object,
            mass,
            radius,
            position,
            velocity,
            law: LawChoice::Default,
            frame,
            when: WhenState::default(),
            radius_unit,
            lang: Lang::En,
            initial,
            frame_chosen: false,
        })
    }

    /// Les nombres préremplis avec le séparateur décimal de la langue.
    pub fn localized(self, lang: Lang) -> Self {
        let text = |t: String| localized_text(t, lang);
        let initial = Initial {
            mass: text(self.initial.mass),
            radius: text(self.initial.radius),
            position: self.initial.position.map(text),
            velocity: self.initial.velocity.map(text),
        };
        Self {
            mass: text(self.mass),
            radius: text(self.radius),
            position: self.position.map(text),
            velocity: self.velocity.map(text),
            initial,
            lang,
            ..self
        }
    }

    /// Un champ, ou la loi de rayon, a été touché par l'utilisateur.
    fn touched(&self) -> bool {
        self.mass_changed()
            || self.radius_changed()
            || self.state_changed()
            || self.law != LawChoice::Default
    }

    /// Formulaire prérempli de nouveau avec les valeurs de `view`, tant qu'aucun champ n'a été touché ; sinon une copie
    /// inchangée. À l'ouverture, le temps défilait encore : l'état lu n'était pas celui de l'instant figé par la pause
    /// (revue U3, M4). La date choisie et le repère choisi sont gardés.
    pub fn reprefilled(&self, view: &UiView<'_>) -> Self {
        if self.touched() {
            return self.clone();
        }
        let Some(fresh) = Self::new(view, self.object) else {
            return self.clone();
        };
        let mut fresh = fresh.localized(self.lang);
        fresh.when = self.when.clone();
        if self.frame_chosen {
            fresh.set_frame(view, self.frame);
            fresh.frame_chosen = true;
        }
        fresh
    }

    /// Change de repère de saisie : position et vitesse sont préremplies de nouveau dans ce repère.
    pub fn set_frame(&mut self, view: &UiView<'_>, frame: FrameChoice) {
        let Some(target) = target(view, self.object) else {
            return;
        };
        let texts = target
            .state
            .filter(|_| target.exact)
            .and_then(|s| state_texts(s, frame));
        let Some((position, velocity)) = texts else {
            return;
        };
        self.frame = frame;
        self.frame_chosen = true;
        let position = position.map(|t| localized_text(t, self.lang));
        let velocity = velocity.map(|t| localized_text(t, self.lang));
        self.position = position.clone();
        self.velocity = velocity.clone();
        self.initial.position = position;
        self.initial.velocity = velocity;
    }

    fn mass_changed(&self) -> bool {
        self.mass.trim() != self.initial.mass.trim()
    }

    fn radius_changed(&self) -> bool {
        self.radius.trim() != self.initial.radius.trim()
    }

    fn component_changed(&self, vector: usize, index: usize) -> bool {
        let (now, before) = if vector == 0 {
            (&self.position[index], &self.initial.position[index])
        } else {
            (&self.velocity[index], &self.initial.velocity[index])
        };
        now.trim() != before.trim()
    }

    fn state_changed(&self) -> bool {
        (0..2).any(|v| (0..3).any(|i| self.component_changed(v, i)))
    }
}

/// Une grandeur du formulaire, avec son affichage.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldModel {
    pub id: ModifyField,
    pub label: String,
    pub unit: &'static str,
    /// 1 (grandeur scalaire) ou 3 (vecteur).
    pub components: usize,
    pub enabled: bool,
    /// Valeur relue dans la langue courante, une par composante (vide si le texte n'est pas un nombre).
    pub readbacks: Vec<String>,
    /// Refus du champ tel qu'il est saisi, traduit.
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModifyModel {
    pub title: String,
    pub fields: Vec<FieldModel>,
    /// Lois de rayon proposées (vide : corps non massif) ; la relation stellaire seulement pour une étoile.
    pub laws: Vec<(LawChoice, String)>,
    pub law_label: String,
    pub law_hint: String,
    pub frames: Vec<(FrameChoice, String)>,
    pub frame_label: String,
    /// Indications non bloquantes (masse-test sans gravité).
    pub hints: Vec<String>,
    /// Aperçu « hors domaine » d'une masse d'étoile (EF-19) ; ne bloque pas.
    pub out_of_domain: Option<String>,
    /// Pourquoi position et vitesse sont inactives (état approximatif, ou événement daté).
    pub state_note: Option<String>,
    pub apply_label: String,
    pub cancel_label: String,
}

/// Relecture d'un grand nombre tapé en entier ; rien pour un texte déjà en puissance de dix.
fn reading(text: &str, catalog: &Catalog) -> String {
    let large = parse_number(text).filter(|v| v.abs() >= READBACK_FROM && !text.contains('×'));
    large.map_or_else(String::new, |v| {
        catalog.tr(
            ui::FORM_READBACK,
            &[("value", Arg::Str(&readback(v, catalog.lang())))],
        )
    })
}

fn solar_reading(text: &str, solar_mass_kg: f64, catalog: &Catalog) -> String {
    match parse_number(text) {
        Some(v) if solar_mass_kg > 0.0 => catalog.tr(
            ui::FORM_READBACK_SOLAR_MASS,
            &[(
                "value",
                Arg::Str(&plain_number(
                    v / solar_mass_kg,
                    SOLAR_DECIMALS,
                    catalog.lang(),
                )),
            )],
        ),
        _ => reading(text, catalog),
    }
}

fn message(error: Option<FormRefusal>, catalog: &Catalog) -> Option<String> {
    error.map(|e| e.message(catalog))
}

fn vector_error(
    texts: &[String; 3],
    state: &ModifyState,
    vector: usize,
    field: fn(usize) -> Field,
) -> Option<FormRefusal> {
    (0..3)
        .filter(|&i| state.component_changed(vector, i))
        .find_map(|i| input::number(&texts[i], field(i)).err())
}

fn out_of_domain(
    state: &ModifyState,
    target: &Target<'_>,
    view: &UiView<'_>,
    catalog: &Catalog,
) -> Option<String> {
    let limits = view.event_limits;
    if !target.is_star || limits.solar_mass_kg <= 0.0 {
        return None;
    }
    let mass = parse_number(&state.mass)?;
    let solar = mass / limits.solar_mass_kg;
    let (min, max) = limits.star_domain_solar;
    (solar < min || solar > max).then(|| {
        let lang = catalog.lang();
        catalog.tr(
            ui::FORM_STAR_OUT_OF_DOMAIN,
            &[
                ("min", Arg::Str(&plain_number(min, DOMAIN_DECIMALS, lang))),
                ("max", Arg::Str(&plain_number(max, DOMAIN_DECIMALS, lang))),
            ],
        )
    })
}

fn laws(target: &Target<'_>, catalog: &Catalog) -> Vec<(LawChoice, String)> {
    if !target.massive() {
        return Vec::new();
    }
    let mut laws = vec![
        (LawChoice::Default, ui::FORM_RADIUS_LAW_DEFAULT),
        (
            LawChoice::ConstantDensity,
            ui::FORM_RADIUS_LAW_CONSTANT_DENSITY,
        ),
        (
            LawChoice::ConstantRadius,
            ui::FORM_RADIUS_LAW_CONSTANT_RADIUS,
        ),
    ];
    if target.is_star {
        laws.push((LawChoice::Stellar, ui::FORM_RADIUS_LAW_STELLAR));
    }
    laws.into_iter()
        .map(|(law, key)| (law, catalog.tr(key, &[])))
        .collect()
}

/// Modèle d'affichage du formulaire. Sans objet (disparu), un modèle vide dont les champs sont inactifs.
pub fn model(state: &ModifyState, view: &UiView<'_>, catalog: &Catalog) -> ModifyModel {
    let limits = view.event_limits;
    let found = target(view, state.object);
    let name = found.as_ref().map_or_else(
        || format!("#{}", state.object.0),
        |t| display_name(t.object, catalog),
    );
    let massive = found.as_ref().is_none_or(Target::massive);
    // B1 : un événement daté remplace l'état complet ; position et vitesse ne se modifient qu'en mode « maintenant ».
    let dated = state.when.mode == WhenMode::Date;
    let state_active = found.as_ref().is_some_and(Target::state_active) && !dated;
    let is_star = found.as_ref().is_some_and(|t| t.is_star);
    let mass_reading = if is_star {
        solar_reading(&state.mass, limits.solar_mass_kg, catalog)
    } else {
        reading(&state.mass, catalog)
    };
    let mass_error = state
        .mass_changed()
        .then(|| input::mass(&state.mass, limits, massive).err())
        .flatten();
    let radius_error = state
        .radius_changed()
        .then(|| input::radius_in(&state.radius, state.radius_unit.1, limits).err())
        .flatten();
    let fields = vec![
        FieldModel {
            id: ModifyField::Mass,
            label: catalog.tr(ui::FORM_MASS, &[]),
            unit: UNIT_KG,
            components: 1,
            enabled: true,
            readbacks: vec![mass_reading],
            error: message(mass_error, catalog),
        },
        FieldModel {
            id: ModifyField::Radius,
            label: catalog.tr(ui::FORM_RADIUS, &[]),
            unit: state.radius_unit.0,
            components: 1,
            enabled: true,
            readbacks: vec![reading(&state.radius, catalog)],
            error: message(radius_error, catalog),
        },
        FieldModel {
            id: ModifyField::Position,
            label: catalog.tr(ui::FORM_POSITION, &[]),
            unit: UNIT_AU,
            components: 3,
            enabled: state_active,
            readbacks: state.position.iter().map(|t| reading(t, catalog)).collect(),
            error: message(
                vector_error(&state.position, state, 0, Field::Position),
                catalog,
            ),
        },
        FieldModel {
            id: ModifyField::Velocity,
            label: catalog.tr(ui::FORM_VELOCITY, &[]),
            unit: UNIT_KM_PER_S,
            components: 3,
            enabled: state_active,
            readbacks: state.velocity.iter().map(|t| reading(t, catalog)).collect(),
            error: message(
                vector_error(&state.velocity, state, 1, Field::Velocity),
                catalog,
            ),
        },
    ];
    let mut hints = Vec::new();
    if view
        .objects
        .get(state.object)
        .is_some_and(|o| o.region.0 != 0)
    {
        hints.push(catalog.tr(pandora_i18n::keys::creator::TX12_ISOLATED, &[]));
    }
    if found
        .as_ref()
        .is_some_and(|t| t.role == DynamicsRole::TestMass)
    {
        hints.push(catalog.tr(ui::FORM_HINT_TEST_MASS, &[]));
    }
    let primary_ok = found
        .as_ref()
        .and_then(|t| t.state)
        .is_some_and(|s| s.heliocentric.is_some());
    let mut frames = Vec::new();
    if primary_ok {
        frames.push((
            FrameChoice::Primary,
            catalog.tr(ui::FORM_FRAME_PRIMARY, &[]),
        ));
    }
    frames.push((
        FrameChoice::Barycentric,
        catalog.tr(ui::FORM_FRAME_BARYCENTRIC, &[]),
    ));
    ModifyModel {
        title: catalog.tr(ui::FORM_TITLE_MODIFY, &[("name", Arg::Str(&name))]),
        fields,
        laws: found.as_ref().map_or_else(Vec::new, |t| laws(t, catalog)),
        law_label: catalog.tr(ui::FORM_RADIUS_LAW, &[]),
        law_hint: catalog.tr(ui::FORM_RADIUS_LAW_HINT, &[]),
        frames,
        frame_label: catalog.tr(ui::FORM_FRAME, &[]),
        hints,
        out_of_domain: found
            .as_ref()
            .and_then(|t| out_of_domain(state, t, view, catalog)),
        state_note: if dated {
            Some(catalog.tr(ui::FORM_STATE_NOW_ONLY, &[]))
        } else {
            found
                .as_ref()
                .is_some_and(|t| t.state.is_some() && !t.exact)
                .then(|| catalog.tr(ui::STATE_APPROXIMATE, &[]))
        },
        apply_label: catalog.tr(ui::FORM_APPLY, &[]),
        cancel_label: catalog.tr(ui::FORM_CANCEL, &[]),
    }
}

/// Position et vitesse à envoyer, dans le repère de la région : un composant inchangé garde les bits de l'état publié ;
/// un composant saisi en repère « primaire » est converti par `local = saisi + (local − héliocentrique)`.
fn state_payload(
    state: &ModifyState,
    selected: &SelectedState,
    view: &UiView<'_>,
) -> Result<Value, FormRefusal> {
    let relative = state.frame == FrameChoice::Primary;
    let helio = selected.heliocentric.filter(|_| relative);
    let build = |vector: usize,
                 unit: f64,
                 texts: &[String; 3],
                 local: [f64; 3],
                 helio: Option<[f64; 3]>,
                 field: fn(usize) -> Field|
     -> Result<[f64; 3], FormRefusal> {
        let mut out = local;
        for i in 0..3 {
            if state.component_changed(vector, i) {
                let entered = input::number(&texts[i], field(i))? * unit;
                out[i] = entered + helio.map_or(0.0, |h| local[i] - h[i]);
            }
        }
        Ok(out)
    };
    let position = build(
        0,
        AU_M,
        &state.position,
        selected.local.position_m,
        helio.map(|h| h.position_m),
        Field::Position,
    )?;
    let velocity = build(
        1,
        KM_M,
        &state.velocity,
        selected.local.velocity_m_per_s,
        helio.map(|h| h.velocity_m_per_s),
        Field::Velocity,
    )?;
    input::check_position(position, view.event_limits)?;
    input::check_velocity(velocity, view.event_limits)?;
    Ok(input::state_json(position, velocity))
}

/// Charge utile de `modify-body` et instant, ou refus local (aucune commande).
pub fn submission(state: &ModifyState, view: &UiView<'_>) -> Result<Submission, FormRefusal> {
    let limits = view.event_limits;
    let target = target(view, state.object)
        .ok_or_else(|| FormRefusal::new(Field::Target, Reason::NoTarget))?;
    let mut properties = Vec::new();
    if state.mass_changed() {
        let value = input::mass(&state.mass, limits, target.massive())?;
        properties.push(json!({ "key": keys::MASS, "value_si": value, "unit": Unit::Kg }));
    }
    if state.radius_changed() {
        let value = input::radius_in(&state.radius, state.radius_unit.1, limits)?;
        properties.push(json!({ "key": keys::RADIUS, "value_si": value, "unit": Unit::M }));
    }
    if state.when.mode == WhenMode::Date && target.state_active() && state.state_changed() {
        return Err(FormRefusal::new(Field::Form, Reason::StateNowOnly));
    }
    let state_json = match target.state {
        Some(selected) if target.state_active() && state.state_changed() => {
            Some(state_payload(state, selected, view)?)
        }
        _ => None,
    };
    if properties.is_empty() && state_json.is_none() {
        return Err(FormRefusal::new(Field::Form, Reason::NothingChanged));
    }
    let timing = when::resolve(&state.when, view)?;
    if state_json.is_some() {
        when::require_paused(timing, view)?;
    }
    let mut payload = json!({ "object": state.object.0 });
    if !properties.is_empty() {
        let mass_changed = state.mass_changed();
        payload["properties"] = Value::Array(properties);
        // `radius_law` sans changement de masse serait refusé par le type d'événement : on ne l'envoie pas.
        let law_allowed =
            mass_changed && target.massive() && (state.law != LawChoice::Stellar || target.is_star);
        if let Some(text) = state.law.payload_text().filter(|_| law_allowed) {
            payload["radius_law"] = json!(text);
        }
    }
    if let Some(state_json) = state_json {
        payload["state"] = state_json;
    }
    Ok(Submission {
        kind: kinds::MODIFY_BODY,
        payload,
        timing,
    })
}

/// Commandes du formulaire selon la politique de « maintenant » (D76).
pub fn commands(
    state: &ModifyState,
    view: &UiView<'_>,
    pause: PauseInfo,
) -> Result<Vec<crate::command::UiCommand>, FormRefusal> {
    submission(state, view).map(|s| s.into_commands(when::NOW_POLICY, pause))
}
