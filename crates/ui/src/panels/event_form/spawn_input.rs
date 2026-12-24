//! Saisie de `spawn-body` : unités affichées, conversion vers le SI, orbite proposée à l'ouverture. Un champ prérempli
//! et non touché rend la valeur SI exacte d'origine : l'affichage arrondi ne change pas la charge utile.

use pandora_i18n::Lang;
use pandora_model::{ObjectId, PropertyKey, RegionId, keys};

use crate::creator::units::{AU_M, DEG_RAD, KM_M};
use crate::events_view::SpawnKindView;
use crate::ui::UiView;

use super::creator::input_text;
use super::number::parse_number;
use super::spawn::{
    AIM_DEFAULT_AZIMUTH_RAD, AIM_DEFAULT_IMPACT_PARAMETER, SpawnState, TrajectoryChoice,
};

/// Chiffres significatifs des grandeurs préremplies, et des angles.
const DIGITS: usize = 6;
const ANGLE_DIGITS: usize = 3;
/// Distance au Soleil de l'orbite proposée, au : choix d'interface, au milieu de la ceinture d'astéroïdes.
const BELT_DISTANCE_AU: f64 = 2.7;
/// Obliquité de l'écliptique J2000, seconde d'arc (`pandora_sim::constants`, JPL) : l'orbite proposée est dans
/// l'écliptique, le repère de la région est équatorial (ICRF).
const OBLIQUITY_ARCSEC: f64 = 84_381.448;
const STAR_CATEGORY: &str = "star";

/// Texte d'une valeur SI dans l'unité de facteur `factor`.
pub(super) fn shown(value_si: f64, factor: f64, digits: usize) -> String {
    let value = value_si / factor;
    let text = format!("{value:.*e}", digits - 1);
    input_text(text.parse().unwrap_or(value))
}

pub(super) fn quantity(value_si: f64, factor: f64) -> String {
    shown(value_si, factor, DIGITS)
}

pub(super) fn angle(value_rad: f64) -> String {
    shown(value_rad, DEG_RAD, ANGLE_DIGITS)
}

/// Valeur SI d'un champ. `exact` est la valeur proposée : si le champ la montre encore, elle est rendue telle quelle.
fn value(text: &str, factor: f64, exact: Option<f64>, digits: usize) -> Option<f64> {
    let typed = parse_number(text)?;
    match exact {
        Some(exact) if parse_number(&shown(exact, factor, digits)) == Some(typed) => Some(exact),
        _ => Some(typed * factor),
    }
}

/// Unité du rayon : le mètre pour un météore, le kilomètre au-delà.
pub(super) fn radius_unit(kind: SpawnKindView) -> (&'static str, f64) {
    match kind {
        SpawnKindView::Meteor => ("m", 1.0),
        _ => ("km", KM_M),
    }
}

fn is_star(view: &UiView<'_>, id: ObjectId) -> bool {
    view.objects
        .get(id)
        .is_some_and(|o| o.category.0 == STAR_CATEGORY)
}

/// `GM` de la première étoile de la région.
fn star_gm(view: &UiView<'_>, region: Option<RegionId>) -> Option<f64> {
    view.objects
        .iter()
        .find(|o| o.category.0 == STAR_CATEGORY && Some(o.region) == region)
        .and_then(|o| o.properties.get(&PropertyKey::new(keys::GM)))
        .map(|q| q.value_si)
        .filter(|gm| gm.is_finite() && *gm > 0.0)
}

impl SpawnState {
    fn preset<'a>(&self, view: &UiView<'a>) -> Option<&'a crate::events_view::SpawnPreset> {
        view.spawn_presets.iter().find(|p| p.kind == self.kind)
    }

    pub(super) fn mass_kg(&self, view: &UiView<'_>) -> Option<f64> {
        value(
            &self.mass,
            1.0,
            self.preset(view).map(|p| p.mass_kg),
            DIGITS,
        )
    }

    pub(super) fn radius_m(&self, view: &UiView<'_>) -> Option<f64> {
        let exact = self.preset(view).map(|p| p.radius_m);
        value(&self.radius, radius_unit(self.kind).1, exact, DIGITS)
    }

    pub(super) fn speed_m_per_s(&self) -> Option<f64> {
        value(&self.speed, KM_M, None, DIGITS)
    }

    /// Paramètre d'impact `b = sin(angle)` ; `None` hors de 0 à 90°.
    pub(super) fn impact_parameter_of(&self) -> Option<f64> {
        let typed = parse_number(&self.impact_angle_deg)?;
        let exact = AIM_DEFAULT_IMPACT_PARAMETER;
        if parse_number(&angle(exact.asin())) == Some(typed) {
            return Some(exact);
        }
        (0.0..=90.0)
            .contains(&typed)
            .then(|| (typed * DEG_RAD).sin())
    }

    pub(super) fn azimuth_rad(&self) -> Option<f64> {
        value(
            &self.azimuth_deg,
            DEG_RAD,
            Some(AIM_DEFAULT_AZIMUTH_RAD),
            ANGLE_DIGITS,
        )
    }

    /// Unité des distances saisies et sa valeur en m.
    pub fn distance_unit(&self) -> (&'static str, f64) {
        if self.in_km {
            ("km", KM_M)
        } else {
            ("au", AU_M)
        }
    }

    /// Comme le créateur : km autour d'un corps qui n'est pas une étoile, au sinon. La distance déjà saisie garde sa
    /// valeur physique.
    pub fn sync_distance_unit(&mut self, view: &UiView<'_>) {
        let km = self.trajectory == TrajectoryChoice::Relative
            && self
                .reference
                .is_some_and(|id| view.objects.get(id).is_some() && !is_star(view, id));
        if km == self.in_km {
            return;
        }
        let old = self.distance_unit().1;
        self.in_km = km;
        let new = self.distance_unit().1;
        for text in &mut self.position {
            if let Some(typed) = parse_number(text).filter(|v| *v != 0.0) {
                let converted = quantity(typed * old, new);
                *text = if text.contains(',') {
                    converted.replace('.', ",")
                } else {
                    converted
                };
            }
        }
    }

    /// Orbite circulaire dans l'écliptique, dans la ceinture, autour du centre de masse : sans elle, l'astre naîtrait
    /// au centre du Soleil. Sans étoile, les champs restent à zéro.
    pub(super) fn propose_belt_orbit(&mut self, view: &UiView<'_>) {
        let Some(gm) = star_gm(view, self.region) else {
            return;
        };
        let radius_m = BELT_DISTANCE_AU * AU_M;
        let speed = (gm / radius_m).sqrt();
        let obliquity = OBLIQUITY_ARCSEC / 3600.0 * DEG_RAD;
        self.position = [
            quantity(radius_m, AU_M),
            quantity(0.0, 1.0),
            quantity(0.0, 1.0),
        ];
        self.velocity = [
            quantity(0.0, 1.0),
            quantity(speed * obliquity.cos(), KM_M),
            quantity(speed * obliquity.sin(), KM_M),
        ];
    }

    /// Change de région : l'orbite de ceinture proposée et non touchée se recalcule autour de la nouvelle étoile.
    pub fn set_region(&mut self, view: &UiView<'_>, region: RegionId, lang: Lang) {
        let mut proposed = self.clone();
        proposed.propose_belt_orbit(view);
        // Les nombres lus, non les textes : le français écrit une virgule.
        let same = |a: &[String; 3], b: &[String; 3]| {
            a.iter()
                .zip(b)
                .all(|(a, b)| parse_number(a) == parse_number(b))
        };
        let untouched =
            same(&proposed.position, &self.position) && same(&proposed.velocity, &self.velocity);
        self.region = Some(region);
        if matches!(self.kind, SpawnKindView::Asteroid | SpawnKindView::Meteor) && untouched {
            self.propose_belt_orbit(view);
            self.localize(lang);
        }
    }

    /// Écrit les nombres préremplis avec le séparateur décimal de la langue.
    pub(super) fn localize(&mut self, lang: Lang) {
        if lang != Lang::Fr {
            return;
        }
        let single = [
            &mut self.mass,
            &mut self.radius,
            &mut self.impact_days,
            &mut self.speed,
            &mut self.impact_angle_deg,
            &mut self.azimuth_deg,
        ];
        let vectors = self
            .position
            .iter_mut()
            .chain(self.velocity.iter_mut())
            .chain(self.direction.iter_mut());
        for text in single.into_iter().chain(vectors) {
            *text = text.replace('.', ",");
        }
    }
}
