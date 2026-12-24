//! Formulaire du créateur d'astres (spec 005 P1 à P3, lot 3) : créer une étoile ou une planète, modifier un astre créé.
//! L'état garde les textes saisis ; [`payload`] en tire la saisie à évaluer et la commande ; [`model`] l'affichage ;
//! [`draw`] le dessin. Aucune loi ici : les valeurs calculées viennent de l'évaluation de l'hôte.

mod aid;
pub mod draw;
pub mod isolated;
pub mod model;
pub mod payload;
pub mod refusal;

use pandora_i18n::Catalog;
use pandora_i18n::keys::ui;
use pandora_model::{DynamicsRole, Object, ObjectId, PropertyKey, RegionId, Selection, keys};

use crate::creator::units::{
    AU_M, DAY_S, DEG_RAD, EARTH_MASS_KG, EARTH_RADIUS_M, GM_SUN_M3_PER_S2, HOUR_S, KM_M, PERCENT,
    SOLAR_RADIUS_M,
};
use crate::creator::{
    BodyInfo, CentreChoice, CreatorEvaluation, CreatorKind, CurrentAnswer, Draft, Linked,
    LinkedMap, PlaneChoice,
};
use crate::ui::UiView;

use super::modify::FrameChoice;
use super::number::parse_number;
use super::refusal::Reason;
use super::when::WhenState;

pub use self::model::Alert;

/// Catégorie des étoiles (`content::categories::Star`).
const STAR_CATEGORY: &str = "star";
/// Région du système solaire ; toute autre est un système isolé.
pub(crate) const SOLAR_SYSTEM: RegionId = RegionId(0);
/// Distance proposée d'une étoile neuve, au (spec 005 § 5, scène de référence : étoile A à 1 000 au).
const DEFAULT_STAR_DISTANCE_AU: &str = "1000";
/// Distance proposée d'une planète neuve autour d'une étoile, au (convention du formulaire).
const DEFAULT_PLANET_DISTANCE_AU: &str = "1";
/// Distance proposée d'une lune neuve, km (convention du formulaire).
const DEFAULT_MOON_DISTANCE_KM: &str = "400000";

/// Comment l'astre est placé.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlacementChoice {
    /// Modification : la trajectoire n'est pas touchée.
    Unchanged,
    Orbit,
    State,
    /// Système isolé, loin du Soleil : création d'une étoile seulement.
    Isolated,
}

/// Valeur liée telle que saisie.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LinkedInput {
    pub unlocked: bool,
    pub text: String,
}

/// Éléments d'orbite saisis ; angles en degrés.
#[derive(Debug, Clone, PartialEq)]
pub struct OrbitTexts {
    pub semi_major: String,
    pub eccentricity: String,
    pub inclination: String,
    pub node: String,
    pub periapsis: String,
    pub anomaly: String,
}

impl Default for OrbitTexts {
    fn default() -> Self {
        let zero = || "0".to_owned();
        Self {
            semi_major: DEFAULT_PLANET_DISTANCE_AU.to_owned(),
            eccentricity: zero(),
            inclination: zero(),
            node: zero(),
            periapsis: zero(),
            anomaly: zero(),
        }
    }
}

/// Valeurs à l'ouverture d'une modification : un champ inchangé n'est pas envoyé.
#[derive(Debug, Clone, PartialEq, Default)]
struct Initial {
    mass: String,
    ice: String,
    gas: String,
    linked: LinkedMap<LinkedInput>,
    position: [String; 3],
    velocity: [String; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub struct CreatorState {
    /// Rubrique « Préréglages » affichée.
    pub aid: crate::creator::aid::Cache,
    /// Astre modifié ; `None` : création.
    pub modify: Option<ObjectId>,
    pub kind: CreatorKind,
    pub name: String,
    /// M☉ (étoile) ou M⊕ (planète).
    pub mass: String,
    /// Fractions en masse, %.
    pub ice: String,
    pub gas: String,
    pub linked: LinkedMap<LinkedInput>,
    pub placement: PlacementChoice,
    pub centre: Option<ObjectId>,
    /// Second corps d'une paire.
    pub pair: Option<ObjectId>,
    /// `None` : plan par défaut du centre (G-5).
    pub plane: Option<PlaneChoice>,
    pub orbit: OrbitTexts,
    /// Position et vitesse d'une création : corps de référence, `None` : origine de la région.
    pub reference: Option<ObjectId>,
    /// Repère d'une modification par position et vitesse.
    pub frame: FrameChoice,
    /// au, ou km par rapport à un corps qui n'est pas une étoile.
    pub position: [String; 3],
    /// km/s.
    pub velocity: [String; 3],
    /// Distance et direction d'un système isolé.
    pub isolated: isolated::IsolatedTexts,
    pub when: WhenState,
    /// Dernière réponse de l'hôte.
    pub assessment: Option<CreatorEvaluation>,
    /// « Créer » demandé avant la réponse : la saisie et la date d'alors. Toute autre saisie l'annule.
    pub(crate) pending: Option<(u64, WhenState)>,
    /// Avertissements dessinés par la dernière image, et par celle d'avant (ceux que l'utilisateur a pu lire).
    pub(crate) shown: Vec<Alert>,
    pub(crate) seen: Vec<Alert>,
    /// Le calcul de l'hôte ne répondra plus.
    pub(crate) evaluator_lost: bool,
    /// L'astre modifié n'est pas lié au centre choisi.
    pub(crate) unbound: bool,
    /// Centre à l'ouverture : un autre centre change l'orbite.
    opened_centre: Option<CentreChoice>,
    /// Valeurs actuelles d'un astre modifié, affichées tant que rien n'est changé.
    pub(crate) extrapolated: std::collections::BTreeSet<String>,
    pub(crate) equilibrium: Option<Option<f64>>,
    pub(crate) draft: Option<Draft>,
    initial: Initial,
    /// Centre déclaré de l'astre modifié.
    declared_centre: Option<CentreChoice>,
    /// Les éléments n'ont pas été touchés : ils suivent l'orbite actuelle rendue par l'hôte.
    orbit_prefilled: Option<OrbitTexts>,
    /// La distance affichée est en km.
    in_km: bool,
}

/// Masse, rayon, période, angle : texte lisible et relu à l'identique par [`parse_number`].
pub(crate) fn input_text(value: f64) -> String {
    if value == 0.0 {
        "0".to_owned()
    } else if (1.0e-4..1.0e9).contains(&value.abs()) {
        format!("{value}")
    } else {
        format!("{value:e}")
    }
}

/// Six chiffres significatifs : valeur proposée au déverrouillage et préremplissage d'une orbite.
pub(crate) fn rounded_text(value: f64) -> String {
    let rounded = format!("{value:.5e}").parse::<f64>().unwrap_or(value);
    input_text(rounded)
}

/// Douze chiffres significatifs : une fraction en % se relit comme elle a été saisie (7 et non 7,000000000000001).
fn percent_text(fraction: f64) -> String {
    let value = fraction * PERCENT;
    input_text(format!("{value:.11e}").parse::<f64>().unwrap_or(value))
}

/// Dix chiffres significatifs : un élément d'orbite repris déplace l'astre de moins de 10⁻⁹ de sa distance.
fn element_text(value: f64) -> String {
    let rounded = format!("{value:.9e}").parse::<f64>().unwrap_or(value);
    input_text(rounded)
}

fn value_of(object: &Object, key: &str) -> Option<f64> {
    object
        .properties
        .get(&PropertyKey::new(key))
        .map(|q| q.value_si)
}

impl CreatorKind {
    /// Le signe ⊕ manque aux polices d'egui : la masse et le rayon terrestres s'écrivent en toutes lettres.
    pub fn mass_unit(self, catalog: &Catalog) -> String {
        match self {
            Self::Star => catalog.tr(pandora_i18n::keys::creator::UNIT_SOLAR_MASS, &[]),
            Self::Planet => catalog.tr(pandora_i18n::keys::creator::UNIT_EARTH_MASS, &[]),
        }
    }

    /// Valeur en SI d'une unité de saisie ; la période d'une étoile est en jours, celle d'une planète en heures.
    pub fn unit_factor(self, linked: Linked) -> f64 {
        match (linked, self) {
            (Linked::Radius, Self::Star) => SOLAR_RADIUS_M,
            (Linked::Radius, Self::Planet) => EARTH_RADIUS_M,
            (Linked::Temperature | Linked::Albedo, _) => 1.0,
            (Linked::Rotation, Self::Star) => DAY_S,
            (Linked::Rotation, Self::Planet) => HOUR_S,
            (Linked::Obliquity, _) => DEG_RAD,
        }
    }

    /// Unité de saisie d'une valeur liée : son symbole et sa valeur en SI.
    pub fn unit(self, linked: Linked, catalog: &Catalog) -> (String, f64) {
        let symbol = match (linked, self) {
            (Linked::Radius, Self::Star) => {
                let solar = catalog.tr(pandora_i18n::keys::creator::UNIT_SOLAR_RADIUS, &[]);
                return (solar, self.unit_factor(linked));
            }
            (Linked::Radius, Self::Planet) => {
                let earth = catalog.tr(pandora_i18n::keys::creator::UNIT_EARTH_RADIUS, &[]);
                return (earth, self.unit_factor(linked));
            }
            (Linked::Temperature, _) => "K",
            (Linked::Albedo, _) => "",
            (Linked::Rotation, Self::Star) => {
                let days = catalog.tr(pandora_i18n::keys::creator::UNIT_DAYS, &[]);
                return (days, self.unit_factor(linked));
            }
            (Linked::Rotation, Self::Planet) => "h",
            (Linked::Obliquity, _) => "°",
        };
        (symbol.to_owned(), self.unit_factor(linked))
    }

    /// Masse en kg d'une unité saisie (M☉ = (GM)☉ / G : sert aux seules bornes de saisie).
    pub(crate) fn mass_kg_per_unit(self, g: f64) -> f64 {
        match self {
            Self::Star => GM_SUN_M3_PER_S2 / g,
            Self::Planet => EARTH_MASS_KG,
        }
    }
}

/// Un corps qui peut être le centre d'une orbite ou une référence : existant, et pas une masse-test.
fn is_massive(view: &UiView<'_>, object: &Object) -> bool {
    view.categories
        .get(&object.category)
        .is_none_or(|c| c.dynamics_role() != DynamicsRole::TestMass)
}

fn is_star(view: &UiView<'_>, id: ObjectId) -> bool {
    view.objects
        .get(id)
        .is_some_and(|o| o.category.0 == STAR_CATEGORY)
}

/// L'étoile d'une région : son primaire, sinon sa première étoile, sinon son premier corps massif.
fn star_of_region(view: &UiView<'_>, region: RegionId) -> Option<ObjectId> {
    let primary = view
        .regions
        .iter()
        .find(|r| r.id == region)
        .and_then(|r| r.primary)
        .filter(|id| view.objects.get(*id).is_some());
    let in_region = || view.objects.iter().filter(move |o| o.region == region);
    primary
        .or_else(|| {
            in_region()
                .find(|o| o.category.0 == STAR_CATEGORY)
                .map(|o| o.id)
        })
        .or_else(|| in_region().find(|o| is_massive(view, o)).map(|o| o.id))
}

/// Centre proposé : l'étoile sélectionnée ; l'étoile du système isolé de l'astre sélectionné ; sinon la première étoile.
fn default_centre(view: &UiView<'_>) -> Option<ObjectId> {
    let selected = match view.selected {
        Some(Selection::Object(id)) => view.objects.get(id),
        _ => None,
    };
    let of_selection = selected.and_then(|o| {
        if o.category.0 == STAR_CATEGORY {
            Some(o.id)
        } else {
            (o.region != SOLAR_SYSTEM)
                .then(|| star_of_region(view, o.region))
                .flatten()
        }
    });
    of_selection.or_else(|| {
        view.objects
            .iter()
            .find(|o| o.category.0 == STAR_CATEGORY)
            .or_else(|| view.objects.iter().find(|o| is_massive(view, o)))
            .map(|o| o.id)
    })
}

impl CreatorState {
    /// Formulaire de création, avec les valeurs proposées de la spec (1 M☉ ; 1 M⊕ tout en roche).
    pub fn create(view: &UiView<'_>, catalog: &Catalog, kind: CreatorKind) -> Self {
        let name_key = match kind {
            CreatorKind::Star => ui::FORM_SPAWN_KIND_STAR,
            CreatorKind::Planet => ui::FORM_SPAWN_KIND_PLANET,
        };
        let centre = default_centre(view);
        let mut orbit = OrbitTexts::default();
        if kind == CreatorKind::Star {
            orbit.semi_major = DEFAULT_STAR_DISTANCE_AU.to_owned();
        }
        let zero = || "0".to_owned();
        Self {
            aid: Default::default(),
            modify: None,
            kind,
            name: catalog.tr(name_key, &[]),
            mass: "1".to_owned(),
            ice: zero(),
            gas: zero(),
            linked: kind
                .linked()
                .iter()
                .map(|l| (*l, LinkedInput::default()))
                .collect(),
            placement: PlacementChoice::Orbit,
            centre,
            pair: None,
            plane: None,
            orbit,
            reference: centre,
            frame: FrameChoice::Primary,
            position: ["1".to_owned(), zero(), zero()],
            velocity: [zero(), zero(), zero()],
            isolated: Default::default(),
            when: WhenState::default(),
            assessment: None,
            pending: None,
            shown: Vec::new(),
            seen: Vec::new(),
            evaluator_lost: false,
            unbound: false,
            opened_centre: None,
            extrapolated: Default::default(),
            equilibrium: None,
            draft: None,
            initial: Initial::default(),
            declared_centre: None,
            orbit_prefilled: None,
            in_km: false,
        }
    }

    /// Formulaire de modification d'un astre créé, prérempli ; `None` si l'objet n'existe pas.
    pub fn modify(view: &UiView<'_>, catalog: &Catalog, info: &BodyInfo) -> Option<Self> {
        let object = view.objects.get(info.object)?;
        let kind = if object.category.0 == STAR_CATEGORY {
            CreatorKind::Star
        } else {
            CreatorKind::Planet
        };
        let mut state = Self::create(view, catalog, kind);
        let gm = value_of(object, keys::GM).unwrap_or(0.0);
        let mass = match kind {
            CreatorKind::Star => gm / GM_SUN_M3_PER_S2,
            CreatorKind::Planet => gm / view.g_m3_per_kg_s2 / EARTH_MASS_KG,
        };
        let fraction = |key: &str| percent_text(value_of(object, key).unwrap_or(0.0));
        state.modify = Some(info.object);
        state.name = object.name.clone();
        state.mass = rounded_text(mass);
        state.ice = fraction(keys::ICE_FRACTION);
        state.gas = fraction(keys::GAS_FRACTION);
        state.linked = kind
            .linked()
            .iter()
            .map(|&linked| {
                let (_, unit) = kind.unit(linked, catalog);
                let text = value_of(object, linked.key())
                    .map_or_else(String::new, |v| rounded_text(v / unit));
                let unlocked = info.user_set.contains(linked.key());
                (linked, LinkedInput { unlocked, text })
            })
            .collect();
        state.placement = PlacementChoice::Unchanged;
        state.declared_centre = info.centre;
        let exists = |id: &ObjectId| view.objects.get(*id).is_some();
        match info.centre.filter(|c| c.bodies().iter().all(exists)) {
            Some(CentreChoice::Body(a)) => state.centre = Some(a),
            Some(CentreChoice::Pair(a, b)) => {
                state.centre = Some(a);
                state.pair = Some(b);
            }
            None => {
                state.centre = default_centre(view).filter(|c| *c != info.object);
                state.declared_centre = None;
            }
        }
        state.in_km = state.wants_km(view);
        state.opened_centre = state.centre_choice();
        state.extrapolated = info.extrapolated.clone();
        state.equilibrium = info.equilibrium_temperature_k;
        state.initial = Initial {
            mass: state.mass.clone(),
            ice: state.ice.clone(),
            gas: state.gas.clone(),
            linked: state.linked.clone(),
            position: Default::default(),
            velocity: Default::default(),
        };
        Some(state)
    }

    /// Change le mode de placement ; en modification, « position et vitesse » part de l'état affiché.
    pub fn set_placement(&mut self, view: &UiView<'_>, placement: PlacementChoice) {
        self.placement = placement;
        if self.modify.is_some() && placement == PlacementChoice::State {
            self.prefill_state(view, self.frame);
        }
        self.sync_distance_unit(view);
        // Après la conversion d'unité : les éléments sont « intacts » tels qu'ils sont affichés.
        if placement == PlacementChoice::Orbit
            && self.modify.is_some()
            && self.orbit_prefilled.is_none()
        {
            self.orbit_prefilled = Some(self.orbit.clone());
        }
    }

    /// Position et vitesse de l'astre modifié dans `frame` (au, km/s), si l'état affiché est exact.
    pub fn prefill_state(&mut self, view: &UiView<'_>, frame: FrameChoice) {
        let selected = view
            .selected_state
            .filter(|_| view.selected == self.modify.map(Selection::Object))
            .filter(|_| view.selected_state_exact);
        let Some(selected) = selected else {
            return;
        };
        let frame = match selected.heliocentric {
            Some(_) => frame,
            None => FrameChoice::Barycentric,
        };
        let shown = match (frame, selected.heliocentric) {
            (FrameChoice::Primary, Some(state)) => state,
            _ => selected.local,
        };
        self.frame = frame;
        self.position = shown.position_m.map(|v| rounded_text(v / AU_M));
        self.velocity = shown.velocity_m_per_s.map(|v| rounded_text(v / KM_M));
        self.initial.position = self.position.clone();
        self.initial.velocity = self.velocity.clone();
    }

    /// Centre saisi : un corps, ou la paire.
    pub fn centre_choice(&self) -> Option<CentreChoice> {
        match (self.centre, self.pair) {
            (Some(a), Some(b)) if a != b => Some(CentreChoice::Pair(a, b)),
            (Some(a), _) => Some(CentreChoice::Body(a)),
            _ => None,
        }
    }

    /// Le corps de référence des distances est-il un corps qui n'est pas une étoile (lune) ?
    fn wants_km(&self, view: &UiView<'_>) -> bool {
        let reference = match self.placement {
            PlacementChoice::State if self.modify.is_none() => self.reference,
            PlacementChoice::State => None,
            _ if self.pair.is_some() => None,
            _ => self.centre,
        };
        reference.is_some_and(|id| view.objects.get(id).is_some() && !is_star(view, id))
    }

    /// Unité des distances saisies et sa valeur en m.
    pub fn distance_unit(&self) -> (&'static str, f64) {
        if self.in_km {
            ("km", KM_M)
        } else {
            ("au", AU_M)
        }
    }

    /// Le centre ou la référence a changé : la distance saisie garde sa valeur physique dans la nouvelle unité ; la
    /// valeur proposée, non touchée, prend celle de la nouvelle unité.
    pub fn sync_distance_unit(&mut self, view: &UiView<'_>) {
        let km = self.wants_km(view);
        if km == self.in_km {
            return;
        }
        let prefilled = self.orbit_prefilled.as_ref() == Some(&self.orbit);
        let (_, old) = self.distance_unit();
        self.in_km = km;
        let (_, new) = self.distance_unit();
        let convert = |text: &str| parse_number(text).map(|v| rounded_text(v * old / new));
        let untouched = [DEFAULT_PLANET_DISTANCE_AU, DEFAULT_MOON_DISTANCE_KM]
            .contains(&self.orbit.semi_major.as_str());
        if untouched && self.modify.is_none() {
            let text = if km {
                DEFAULT_MOON_DISTANCE_KM
            } else {
                DEFAULT_PLANET_DISTANCE_AU
            };
            self.orbit.semi_major = text.to_owned();
        } else if let Some(text) = convert(&self.orbit.semi_major) {
            self.orbit.semi_major = text;
        }
        if self.modify.is_none() {
            for i in 0..3 {
                if self.position[i] != "0"
                    && let Some(text) = convert(&self.position[i])
                {
                    self.position[i] = text;
                }
            }
        }
        if prefilled {
            self.orbit_prefilled = Some(self.orbit.clone());
        }
    }

    /// Préremplit les éléments avec l'orbite actuelle rendue par l'hôte, tant que l'utilisateur ne les a pas touchés.
    /// Le plan reste un choix de l'utilisateur : `None` tant qu'il n'en a pas fait.
    pub fn apply_current_orbit(&mut self, current: &CurrentAnswer) {
        if self.placement != PlacementChoice::Orbit
            || self.orbit_prefilled.as_ref() != Some(&self.orbit)
        {
            return;
        }
        match current {
            CurrentAnswer::Bound(current) => {
                if self.centre_choice() != Some(current.centre)
                    || self.plane.is_some_and(|p| p != current.plane)
                {
                    return;
                }
                let (_, unit) = self.distance_unit();
                let degrees = |rad: f64| element_text(rad / DEG_RAD);
                self.orbit = OrbitTexts {
                    semi_major: element_text(current.semi_major_axis_m / unit),
                    eccentricity: element_text(current.eccentricity),
                    inclination: degrees(current.inclination_rad),
                    node: degrees(current.ascending_node_rad),
                    periapsis: degrees(current.arg_periapsis_rad),
                    anomaly: degrees(current.mean_anomaly_rad),
                };
                self.unbound = false;
            }
            CurrentAnswer::Unbound(centre) => {
                if self.centre_choice() != Some(*centre) {
                    return;
                }
                // Aucun élément à montrer comme actuel : le demi-grand axe reste à saisir.
                self.orbit = OrbitTexts {
                    semi_major: String::new(),
                    ..OrbitTexts::default()
                };
                self.unbound = true;
            }
        }
        // Tant qu'ils restent intacts, les éléments suivent l'orbite (autre centre, temps qui passe).
        self.orbit_prefilled = Some(self.orbit.clone());
    }

    /// Demande-t-on encore l'orbite actuelle à l'hôte ?
    pub(crate) fn wanted_current_orbit(&self) -> Option<CentreChoice> {
        (self.modify.is_some()
            && self.placement == PlacementChoice::Orbit
            && self.orbit_prefilled.as_ref() == Some(&self.orbit))
        .then(|| self.centre_choice())
        .flatten()
    }

    /// Modification : l'orbite est envoyée si l'utilisateur a saisi des éléments, ou choisi un autre centre ou un plan.
    pub(crate) fn orbit_changed(&self) -> bool {
        if self.placement != PlacementChoice::Orbit {
            return false;
        }
        let typed = self
            .orbit_prefilled
            .as_ref()
            .is_some_and(|p| *p != self.orbit);
        typed
            || (!self.unbound
                && (self.plane.is_some() || self.centre_choice() != self.opened_centre))
    }

    /// Saisie courante à évaluer ; `None` tant qu'un champ est illisible.
    pub fn draft(&self) -> Option<&Draft> {
        self.draft.as_ref()
    }

    /// Recalcule la saisie ; un changement prend le numéro suivant de `counter`.
    pub fn refresh(&mut self, view: &UiView<'_>, counter: &mut u64) {
        // Un second corps resté dans une autre région que le centre ne fait pas une paire.
        let region = |id: ObjectId| view.objects.get(id).map(|o| o.region);
        if let Some((centre, pair)) = self.centre.and_then(region).zip(self.pair.and_then(region))
            && centre != pair
        {
            self.pair = None;
        }
        let (payload, unchanged) = match payload::build(self, view) {
            Ok(payload) => (payload, false),
            // Rien de changé : la saisie reste lisible, et l'hôte peut encore rendre l'orbite actuelle.
            Err(refusal) if refusal.reason == Reason::NothingChanged => {
                let object = self.modify.map(|id| id.0);
                (serde_json::json!({ "object": object }), true)
            }
            Err(_) => {
                self.draft = None;
                return;
            }
        };
        let current_orbit_of = self.wanted_current_orbit();
        let current_orbit_plane = self.plane.filter(|_| current_orbit_of.is_some());
        let same = self.draft.as_ref().is_some_and(|d| {
            d.payload == payload
                && d.unchanged == unchanged
                && d.current_orbit_of == current_orbit_of
                && d.current_orbit_plane == current_orbit_plane
        });
        if !same {
            *counter += 1;
            self.draft = Some(Draft {
                revision: *counter,
                modify: self.modify,
                payload,
                current_orbit_of,
                current_orbit_plane,
                unchanged,
            });
        }
    }

    /// La saisie ne change rien à l'astre modifié.
    pub(crate) fn unchanged(&self) -> bool {
        self.draft.as_ref().is_some_and(|d| d.unchanged)
    }

    /// La réponse de l'hôte à la saisie courante, si elle est arrivée.
    pub fn current_assessment(&self) -> Option<&CreatorEvaluation> {
        let revision = self.draft.as_ref()?.revision;
        self.assessment.as_ref().filter(|a| a.revision == revision)
    }

    /// Une validation attend-elle la réponse ?
    pub fn submit_pending(&self) -> bool {
        self.pending.is_some()
    }

    pub(crate) fn declared_centre(&self) -> Option<CentreChoice> {
        self.declared_centre
    }

    fn initial(&self) -> &Initial {
        &self.initial
    }
}
