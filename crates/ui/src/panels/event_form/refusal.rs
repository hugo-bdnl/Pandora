//! Refus locaux des formulaires (plan U3 § 2.4) : un champ et un motif typés, traduits à l'affichage. Aucune commande
//! n'est émise quand un formulaire est refusé ; les bornes du motif viennent d'`EventLimits`.

use pandora_i18n::keys::{ui, visitor as visitor_tx};
use pandora_i18n::{Arg, Catalog, Lang};

use crate::format::{plain_number, scientific};

use super::creator::refusal::CreatorRefusal;

/// Au-dessus de ce module, une borne s'écrit en notation scientifique.
const PLAIN_BOUND_MAX: f64 = 1.0e6;
const BOUND_DIGITS: usize = 4;
const BOUND_DECIMALS: usize = 3;
const SPAN_DECIMALS: usize = 2;
/// Noms des composantes d'un vecteur (symboles, identiques dans les deux langues).
const AXES: [&str; 3] = ["x", "y", "z"];

/// Champ en cause.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    /// Le formulaire entier (aucun champ en particulier).
    Form,
    Mass,
    Radius,
    Position(usize),
    Velocity(usize),
    Name,
    Reference,
    Target,
    ImpactDays,
    ImpactSpeed,
    Direction(usize),
    ImpactParameter,
    Azimuth,
    Date,
}

/// Motif du refus.
#[derive(Debug, Clone, PartialEq)]
pub enum Reason {
    NotANumber,
    MassNotPositive,
    RadiusNotPositive,
    MassMax {
        max: f64,
    },
    RadiusMax {
        max: f64,
    },
    /// Même borne pour un rayon saisi en km, `max` en km.
    RadiusMaxKm {
        max: f64,
    },
    PositionMax {
        max: f64,
    },
    SpeedMax {
        max: f64,
    },
    SpeedNotPositive,
    MassMinMassive {
        min: f64,
    },
    NameEmpty,
    NameTooLong {
        max: usize,
    },
    ImpactParameter {
        min: f64,
        max: f64,
    },
    /// Plage admise de la durée avant l'impact, en jours.
    ImpactWindow {
        span_days: f64,
    },
    DirectionZero,
    NoTarget,
    NothingChanged,
    /// Position ou vitesse modifiées pour un événement daté : l'événement remplace l'état complet (revue U3, B1).
    StateNowOnly,
    /// Position, vitesse ou tir visé « maintenant » alors que le temps défile : à appliquer en pause.
    PauseForState,
    /// Orbite sans centre choisi.
    NoCentre,
    /// Le centre ou la référence désigné a quitté le monde pendant la saisie.
    CentreGone,
    /// La réponse attendue apporte un avertissement jamais affiché : un nouvel appui est demandé.
    NewWarning,
    /// Le calcul du créateur ne répondra plus.
    EvaluatorLost,
    /// Saisie du créateur refusée (TX-19).
    Creator(CreatorRefusal),
    /// La réponse de l'hôte à la saisie n'est pas arrivée : la commande partira avec elle.
    Pending,
    /// Vitesse d'impulsion saisie illisible, négative ou trop grande.
    SupernovaSpeed,
    /// Direction d'impulsion illisible ou nulle.
    SupernovaDirection,
    /// Champ d'un visiteur illisible ; `field` : clé de son libellé.
    VisitorNumber {
        field: &'static str,
    },
    VisitorPositive {
        field: &'static str,
    },
    VisitorAngle {
        field: &'static str,
        limit: f64,
    },
    /// TX-59.
    VisitorTooSlow,
    VisitorBounds,
    VisitorUnavailable,
    DatePast,
    DateFormat,
    /// Date inexistante (30 février).
    DateInvalid,
    /// Avance vers une date qui n'est pas après la date présentée ; dates UTC prêtes à afficher.
    AdvanceNotFuture {
        t_tdb_s: String,
        present: String,
    },
    /// Après la borne de simulation (TX-33).
    BeyondLimit,
    DateOutOfRange {
        /// Texte saisi.
        date: String,
        min: String,
        max: String,
    },
}

/// Refus d'un formulaire.
#[derive(Debug, Clone, PartialEq)]
pub struct FormRefusal {
    pub field: Field,
    pub reason: Reason,
}

impl FormRefusal {
    pub fn new(field: Field, reason: Reason) -> Self {
        Self { field, reason }
    }

    /// Message traduit : « Masse : La masse doit être strictement positive. » ; le champ est nommé.
    pub fn message(&self, catalog: &Catalog) -> String {
        let reason = reason_text(&self.reason, catalog);
        match field_label(self.field, catalog) {
            None => reason,
            Some(label) => {
                let separator = match catalog.lang() {
                    Lang::En => ": ",
                    Lang::Fr => " : ",
                };
                format!("{label}{separator}{reason}")
            }
        }
    }
}

/// Nom du champ, `None` pour le formulaire entier.
pub fn field_label(field: Field, catalog: &Catalog) -> Option<String> {
    let axis = |key: &str, i: usize| format!("{} {}", catalog.tr(key, &[]), AXES[i.min(2)]);
    Some(match field {
        Field::Form => return None,
        Field::Mass => catalog.tr(ui::FORM_MASS, &[]),
        Field::Radius => catalog.tr(ui::FORM_RADIUS, &[]),
        Field::Position(i) => axis(ui::FORM_POSITION, i),
        Field::Velocity(i) => axis(ui::FORM_VELOCITY, i),
        Field::Name => catalog.tr(ui::FORM_NAME, &[]),
        Field::Reference => catalog.tr(ui::FORM_REFERENCE, &[]),
        Field::Target => catalog.tr(ui::FORM_AIM_TARGET, &[]),
        Field::ImpactDays => catalog.tr(ui::FORM_AIM_IMPACT_DAYS, &[]),
        Field::ImpactSpeed => catalog.tr(ui::FORM_AIM_SPEED, &[]),
        Field::Direction(i) => axis(ui::FORM_AIM_DIRECTION, i),
        Field::ImpactParameter => catalog.tr(ui::FORM_AIM_IMPACT_PARAMETER, &[]),
        Field::Azimuth => catalog.tr(ui::FORM_AIM_AZIMUTH, &[]),
        Field::Date => catalog.tr(ui::FORM_DATE_LABEL, &[]),
    })
}

/// Borne physique lisible : décimale sous 10⁶, scientifique au-delà.
fn bound(value: f64, lang: Lang) -> String {
    if value.abs() < PLAIN_BOUND_MAX {
        plain_number(value, BOUND_DECIMALS, lang)
    } else {
        scientific(value, BOUND_DIGITS, lang)
    }
}

fn reason_text(reason: &Reason, catalog: &Catalog) -> String {
    let lang = catalog.lang();
    let with = |key: &str, name: &str, value: &str| catalog.tr(key, &[(name, Arg::Str(value))]);
    match reason {
        Reason::NotANumber => catalog.tr(ui::FORM_ERROR_NUMBER, &[]),
        Reason::MassNotPositive => catalog.tr(ui::FORM_ERROR_MASS_POSITIVE, &[]),
        Reason::RadiusNotPositive => catalog.tr(ui::FORM_ERROR_RADIUS_POSITIVE, &[]),
        Reason::MassMax { max } => with(ui::FORM_ERROR_MASS_MAX, "max", &bound(*max, lang)),
        Reason::RadiusMax { max } => with(ui::FORM_ERROR_RADIUS_MAX, "max", &bound(*max, lang)),
        Reason::RadiusMaxKm { max } => {
            with(ui::FORM_ERROR_RADIUS_MAX_KM, "max", &bound(*max, lang))
        }
        Reason::PositionMax { max } => with(ui::FORM_ERROR_POSITION_MAX, "max", &bound(*max, lang)),
        Reason::SpeedMax { max } => with(ui::FORM_ERROR_SPEED_MAX, "max", &bound(*max, lang)),
        Reason::SpeedNotPositive => catalog.tr(ui::FORM_ERROR_SPEED_POSITIVE, &[]),
        Reason::MassMinMassive { min } => {
            with(ui::FORM_ERROR_MASS_MIN_MASSIVE, "min", &bound(*min, lang))
        }
        Reason::NameEmpty => catalog.tr(ui::FORM_ERROR_NAME_EMPTY, &[]),
        Reason::NameTooLong { max } => catalog.tr(
            ui::FORM_ERROR_NAME_TOO_LONG,
            &[("max", Arg::Int(i64::try_from(*max).unwrap_or(i64::MAX)))],
        ),
        // Les bornes de `b` se lisent comme des angles, arrondis vers l'intérieur de l'intervalle.
        Reason::ImpactParameter { min, max } => catalog.tr(
            ui::FORM_ERROR_IMPACT_PARAMETER,
            &[
                (
                    "min",
                    Arg::Str(&bound((min.asin().to_degrees() * 10.0).ceil() / 10.0, lang)),
                ),
                (
                    "max",
                    Arg::Str(&bound(
                        (max.asin().to_degrees() * 10.0).floor() / 10.0,
                        lang,
                    )),
                ),
            ],
        ),
        Reason::ImpactWindow { span_days } => with(
            ui::FORM_ERROR_IMPACT_WINDOW,
            "span",
            &plain_number(*span_days, SPAN_DECIMALS, lang),
        ),
        Reason::DirectionZero => catalog.tr(ui::FORM_ERROR_DIRECTION_ZERO, &[]),
        Reason::NoTarget => catalog.tr(ui::FORM_ERROR_NO_TARGET, &[]),
        Reason::NothingChanged => catalog.tr(ui::FORM_NOTHING_CHANGED, &[]),
        Reason::StateNowOnly => catalog.tr(ui::FORM_STATE_NOW_ONLY, &[]),
        Reason::PauseForState => catalog.tr(ui::FORM_PAUSE_FOR_STATE, &[]),
        Reason::NoCentre => catalog.tr(pandora_i18n::keys::creator::NO_CENTRE, &[]),
        Reason::CentreGone => catalog.tr(pandora_i18n::keys::creator::CENTRE_GONE, &[]),
        Reason::NewWarning => catalog.tr(pandora_i18n::keys::creator::NEW_WARNING, &[]),
        Reason::EvaluatorLost => catalog.tr(pandora_i18n::keys::creator::EVALUATOR_LOST, &[]),
        Reason::Creator(refusal) => refusal.message(catalog),
        Reason::Pending => catalog.tr(pandora_i18n::keys::creator::PENDING, &[]),
        Reason::VisitorNumber { field } => {
            with(visitor_tx::ERROR_NUMBER, "field", &catalog.tr(field, &[]))
        }
        Reason::VisitorPositive { field } => {
            with(visitor_tx::ERROR_POSITIVE, "field", &catalog.tr(field, &[]))
        }
        Reason::VisitorAngle { field, limit } => {
            let name = catalog.tr(field, &[]);
            let (min, max) = (format!("−{limit}"), format!("{limit}"));
            catalog.tr(
                visitor_tx::ERROR_ANGLE,
                &[
                    ("field", Arg::Str(&name)),
                    ("min", Arg::Str(&min)),
                    ("max", Arg::Str(&max)),
                ],
            )
        }
        Reason::VisitorTooSlow => catalog.tr(pandora_i18n::keys::events::VISITOR_TOO_SLOW, &[]),
        Reason::VisitorBounds => catalog.tr(visitor_tx::ERROR_BOUNDS, &[]),
        Reason::VisitorUnavailable => catalog.tr(visitor_tx::ERROR_UNAVAILABLE, &[]),
        Reason::SupernovaSpeed => catalog.tr(pandora_i18n::keys::supernova::ERROR_SPEED, &[]),
        Reason::SupernovaDirection => {
            catalog.tr(pandora_i18n::keys::supernova::ERROR_DIRECTION, &[])
        }
        Reason::DatePast => catalog.tr(ui::EVENT_DATE_PAST, &[]),
        Reason::DateFormat => catalog.tr(ui::DATE_FORMAT, &[]),
        Reason::DateInvalid => catalog.tr(pandora_i18n::keys::time::INVALID_DATE, &[]),
        Reason::AdvanceNotFuture { t_tdb_s, present } => catalog.tr(
            pandora_i18n::keys::world::ADVANCE_NOT_FUTURE,
            &[
                ("t_tdb_s", Arg::Str(t_tdb_s)),
                ("present_tdb_s", Arg::Str(present)),
            ],
        ),
        Reason::BeyondLimit => catalog.tr(ui::SIM_LIMIT, &[]),
        Reason::DateOutOfRange { date, min, max } => catalog.tr(
            ui::DATE_OUT_OF_RANGE,
            &[
                ("date", Arg::Str(date)),
                ("min", Arg::Str(min)),
                ("max", Arg::Str(max)),
            ],
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_form_wide_refusal_names_no_field() {
        let c = Catalog::new(Lang::En).expect("catalogue");
        let refusal = FormRefusal::new(Field::Form, Reason::NothingChanged);
        assert_eq!(refusal.message(&c), c.tr(ui::FORM_NOTHING_CHANGED, &[]));
    }

    #[test]
    fn bounds_switch_to_scientific_notation() {
        assert_eq!(bound(1.0, Lang::En), "1");
        assert_eq!(bound(0.9, Lang::Fr), "0,9");
        assert!(bound(1.0e33, Lang::En).contains("10³³"));
    }
}
