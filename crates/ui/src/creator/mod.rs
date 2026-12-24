//! Créateur d'astres (E2.1, lot 3) : les données échangées entre l'interface et l'hôte. `ui` ne dépend pas de `content`
//! (graphe de dépendances) : aucune loi ne s'écrit ici. L'interface rend une saisie ([`Draft`]) ; `app` l'évalue avec
//! `pandora_content::creator` (les fonctions de l'événement, G-6) et rend des données ([`CreatorEvaluation`]).

pub mod aid;
pub mod texts;
pub mod units;

use std::collections::{BTreeMap, BTreeSet};

use pandora_model::{ObjectId, keys};
use serde_json::Value;

/// Étoile ou planète (D154).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreatorKind {
    Star,
    Planet,
}

impl CreatorKind {
    /// Texte de la charge utile de `create-body`.
    pub fn payload_text(self) -> &'static str {
        match self {
            Self::Star => "star",
            Self::Planet => "planet",
        }
    }

    /// Valeurs liées, dans l'ordre d'affichage.
    pub fn linked(self) -> &'static [Linked] {
        match self {
            Self::Star => &[Linked::Radius, Linked::Temperature, Linked::Rotation],
            Self::Planet => &[
                Linked::Radius,
                Linked::Albedo,
                Linked::Rotation,
                Linked::Obliquity,
            ],
        }
    }
}

/// Valeur liée : calculée (verrouillée) ou fixée par l'utilisateur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Linked {
    Radius,
    Temperature,
    Albedo,
    Rotation,
    Obliquity,
}

impl Linked {
    /// Clé de la grandeur au magasin.
    pub fn key(self) -> &'static str {
        match self {
            Self::Radius => keys::RADIUS,
            Self::Temperature => keys::EFFECTIVE_TEMPERATURE,
            Self::Albedo => keys::BOND_ALBEDO,
            Self::Rotation => keys::ROTATION_PERIOD,
            Self::Obliquity => keys::OBLIQUITY,
        }
    }

    /// Une loi la prédit : déverrouillée, elle est « hors modèle » (TX-01), sinon « choisie par vous » (TX-20, D162).
    pub fn has_law(self) -> bool {
        matches!(self, Self::Radius | Self::Temperature)
    }
}

/// Centre d'une orbite : un corps, ou le barycentre d'une paire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CentreChoice {
    Body(ObjectId),
    Pair(ObjectId, ObjectId),
}

impl CentreChoice {
    pub fn bodies(self) -> Vec<ObjectId> {
        match self {
            Self::Body(a) => vec![a],
            Self::Pair(a, b) => vec![a, b],
        }
    }
}

/// Plan de référence des éléments (G-5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaneChoice {
    EclipticJ2000,
    CenterEquator,
    Icrf,
}

impl PlaneChoice {
    pub fn payload_text(self) -> &'static str {
        match self {
            Self::EclipticJ2000 => "ecliptic_j2000",
            Self::CenterEquator => "center_equator",
            Self::Icrf => "icrf",
        }
    }
}

/// Ce qu'est la valeur que la loi donnerait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefaultMark {
    Law,
    Extrapolated,
    Convention,
}

/// Une valeur liée telle que l'évaluation la pose.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinkedValue {
    pub linked: Linked,
    /// Valeur en vigueur (calculée ou saisie), SI.
    pub value_si: f64,
    /// Marque de la valeur que la loi donnerait.
    pub mark: DefaultMark,
}

/// Éléments de l'orbite actuelle d'un astre, pour préremplir une modification.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurrentOrbit {
    pub centre: CentreChoice,
    pub plane: PlaneChoice,
    pub semi_major_axis_m: f64,
    pub eccentricity: f64,
    pub inclination_rad: f64,
    pub ascending_node_rad: f64,
    pub arg_periapsis_rad: f64,
    pub mean_anomaly_rad: f64,
}

/// Orbite actuelle de l'astre modifié autour du centre demandé, ou son absence.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CurrentAnswer {
    Bound(CurrentOrbit),
    /// L'astre n'est pas lié à ce centre : aucun élément ne décrit sa trajectoire.
    Unbound(CentreChoice),
}

/// Système isolé tel que l'hôte le pose (spec 005 P5).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IsolatedPlacement {
    /// Distance au Soleil retenue, m.
    pub distance_m: f64,
    /// `d_min(M)` de la masse saisie, m, sans écrêtage.
    pub minimum_distance_m: f64,
    /// Au-delà de cette distance au Soleil, rien n'est placé, m.
    pub maximum_distance_m: f64,
    /// Direction retenue : celle saisie, sinon celle que l'hôte propose, rad.
    pub longitude_rad: f64,
    /// TX-13.
    pub neglected_above_threshold: bool,
}

impl IsolatedPlacement {
    /// La masse porte le minimum au-delà du maximum : la distance n'est plus un choix.
    pub fn distance_fixed(&self) -> bool {
        self.minimum_distance_m > self.maximum_distance_m
    }
}

/// Ce que le formulaire affiche avant validation : des données, aucun texte.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Assessed {
    /// Charge utile complète (plans écrits) : exactement celle qui sera envoyée.
    pub payload: Value,
    /// Plan employé par l'orbite ou l'axe.
    pub plane: Option<PlaneChoice>,
    pub values: Vec<LinkedValue>,
    pub luminosity_w: Option<f64>,
    /// sRGB linéaire de l'astre, calculé par l'hôte (comparaison dessinée) : corps noir ou teinte d'ADR-0032.
    pub colour_linear_srgb: Option<[f32; 3]>,
    /// Étoile : la couleur du Soleil (5 772 K), à laquelle elle se compare.
    pub reference_colour_linear_srgb: Option<[f32; 3]>,
    pub equilibrium_temperature_k: Option<f64>,
    /// Étoiles de la région dont le rayon ou la température est hors modèle (TX-03).
    pub off_model_stars: Vec<ObjectId>,
    /// Critères atteints (1 à 7) et astres cités.
    pub warnings: Vec<(u8, Vec<ObjectId>)>,
    pub not_evaluated: Vec<ObjectId>,
    pub years_per_s: f64,
    pub warns_slowdown: bool,
    pub intruded_systems: Vec<ObjectId>,
    pub exceeds_cohesion_limit: bool,
    pub temperature_outside_photometry_table: bool,
    /// Un aperçu 3D existe pour cette saisie (TX-06).
    pub preview: bool,
    /// Identifiant de l'astre évalué : celui qu'il aurait, pour une création.
    pub body: Option<ObjectId>,
    /// Système isolé à créer.
    pub isolated: Option<IsolatedPlacement>,
    /// TX-13 : l'ajout ou la modification porte un système isolé au-delà du seuil.
    pub neglected_attraction: bool,
}

impl Assessed {
    pub fn value(&self, linked: Linked) -> Option<LinkedValue> {
        self.values.iter().copied().find(|v| v.linked == linked)
    }
}

/// Refus du noyau : le champ et la valeur ; l'interface formule la règle (TX-19).
#[derive(Debug, Clone, PartialEq)]
pub enum CoreRefusal {
    OutOfBounds {
        quantity: String,
        value: f64,
    },
    /// Glace et gaz au-delà de 100 %.
    FractionSum,
    /// Distance au Soleil hors de l'intervalle admis pour cette masse, m.
    Distance {
        value_m: f64,
        min_m: f64,
        max_m: f64,
    },
    /// Nombre maximal de systèmes isolés atteint.
    TooManyRegions {
        max: usize,
    },
    /// Autre refus, texte technique (journalisé, non affiché).
    Other(String),
}

/// Réponse de l'hôte à la saisie de numéro `revision`.
#[derive(Debug, Clone, PartialEq)]
pub struct CreatorEvaluation {
    pub revision: u64,
    pub result: Result<Assessed, CoreRefusal>,
    /// Réponse à [`Draft::current_orbit_of`], même quand la saisie est refusée.
    pub current_orbit: Option<CurrentAnswer>,
}

/// Saisie à évaluer.
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    /// Change à chaque changement de la saisie, unique pour la session.
    pub revision: u64,
    /// Astre modifié ; `None` : création.
    pub modify: Option<ObjectId>,
    /// Charge utile de `create-body` ou `modify-body` ; un `plane` omis est celui par défaut.
    pub payload: Value,
    /// Centre autour duquel rendre l'orbite actuelle de l'astre modifié.
    pub current_orbit_of: Option<CentreChoice>,
    /// Plan choisi par l'utilisateur, dans lequel rendre cette orbite ; `None` : plan par défaut.
    pub current_orbit_plane: Option<PlaneChoice>,
    /// Modification sans rien de changé : rien à évaluer ni à envoyer.
    pub unchanged: bool,
}

/// Ce que l'hôte sait du corps sélectionné, pour le panneau et le formulaire de modification.
#[derive(Debug, Clone, PartialEq)]
pub struct BodyInfo {
    pub object: ObjectId,
    /// Astre du créateur (`creator::is_creator_body`) : liste de D154 ; sinon les paramètres d'EF-16.
    pub creator: bool,
    /// Valeurs liées déverrouillées, par clé.
    pub user_set: BTreeSet<String>,
    /// Valeurs hors du domaine publié, par clé (TX-02).
    pub extrapolated: BTreeSet<String>,
    /// Température d'équilibre ; `None` : pas encore calculée ou sans objet ; `Some(None)` : aucune étoile.
    pub equilibrium_temperature_k: Option<Option<f64>>,
    /// Entrées hors modèle de la température d'équilibre (TX-03) : étoile et clé.
    pub off_model_inputs: Vec<(ObjectId, String)>,
    pub exceeds_cohesion_limit: bool,
    pub temperature_outside_photometry_table: bool,
    /// Centre déclaré de l'orbite (journal), s'il y en a un.
    pub centre: Option<CentreChoice>,
    /// Corps éclairé par deux étoiles ou plus de sa région (TX-11).
    pub lit_by_two_stars: bool,
}

impl BodyInfo {
    /// Rien de connu de `object` : ni astre créé, ni marque.
    pub fn unknown(object: ObjectId) -> Self {
        Self {
            object,
            creator: false,
            user_set: BTreeSet::new(),
            extrapolated: BTreeSet::new(),
            equilibrium_temperature_k: None,
            off_model_inputs: Vec::new(),
            exceeds_cohesion_limit: false,
            temperature_outside_photometry_table: false,
            centre: None,
            lit_by_two_stars: false,
        }
    }
}

/// Ce que l'hôte fournit avant chaque image, en plus de `UiView`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HostFeed {
    pub evaluation: Option<CreatorEvaluation>,
    pub body: Option<BodyInfo>,
    /// Vitesse que le temps présenté tient (D163), `None` en pause.
    pub actual_warp_s_per_s: Option<f64>,
    /// Le calcul du créateur ne répondra plus.
    pub evaluator_lost: bool,
}

/// Valeurs d'un formulaire, par grandeur.
pub type LinkedMap<T> = BTreeMap<Linked, T>;
