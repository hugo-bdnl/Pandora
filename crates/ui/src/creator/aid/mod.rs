//! Aide à la création (E2.1, lot 3b, D169, CA-203 à CA-207) : préréglages, comparaison dessinée à l'échelle, phrase de
//! résultat et curseur. Ce module est pur, hors [`draw`] ; les formulaires lui donnent les valeurs en vigueur et
//! appliquent ses actions à leurs champs de saisie. Rien ici n'entre dans la charge utile ni dans la sauvegarde.

pub mod data;
pub mod draw;
pub mod sentence;
pub mod shapes;
pub mod slider;
pub mod visitor;

use pandora_i18n::keys::aid as tx;
use pandora_i18n::{Arg, Catalog, Lang};

use crate::format::plain_number;

pub use self::data::{AidKind, Landmark, Preset, PresetValues, Shape};

/// Hauteur des formes et largeur d'une des deux colonnes de la comparaison, points.
pub const SHAPE_HEIGHT: f32 = 58.0;
pub const COLUMN_WIDTH: f32 = 200.0;
/// En dessous, une forme ne se voit pas : elle est signalée, jamais grossie.
pub const VISIBLE_MIN: f32 = 2.0;
/// Chiffres significatifs d'une phrase, et des températures.
const DIGITS: usize = 2;
pub const TEMPERATURE_DIGITS: usize = 3;
/// Chiffres des tailles des repères : celles du document, sans arrondi.
const REFERENCE_DIGITS: usize = 5;
const KM: f64 = 1_000.0;

/// Nombre à `digits` chiffres significatifs, sans puissance de dix ni zéros inutiles.
pub fn number(value: f64, digits: usize, lang: Lang) -> String {
    let rounded = format!("{value:.*e}", digits - 1)
        .parse::<f64>()
        .unwrap_or(value);
    if rounded == 0.0 || !rounded.is_finite() {
        return "0".to_owned();
    }
    let exponent = rounded.abs().log10().floor() as i32;
    let decimals = usize::try_from(digits as i32 - 1 - exponent).unwrap_or(0);
    let text = plain_number(rounded, decimals, lang);
    let separator = if lang == Lang::Fr { ',' } else { '.' };
    if text.contains(separator) {
        text.trim_end_matches('0')
            .trim_end_matches(separator)
            .to_owned()
    } else {
        text
    }
}

/// Longueur avec son unité : km à partir de `km_from_m`.
fn length(metres: f64, digits: usize, km_from_m: f64, lang: Lang) -> String {
    if metres >= km_from_m {
        format!("{} km", number(metres / KM, digits, lang))
    } else {
        format!("{} m", number(metres, digits, lang))
    }
}

/// Diamètre d'un petit corps dans une phrase : « 480 m », « 17 km ».
pub fn body_length(metres: f64, lang: Lang) -> String {
    length(metres, DIGITS, KM, lang)
}

/// Le diamètre du corps et la grandeur citée du repère à la même échelle, points.
pub fn scaled(body_m: f64, reference: Landmark) -> (f32, f32) {
    let size = reference.size_m;
    let (wide, tall) = reference.shape.extent();
    let scale = (f64::from(SHAPE_HEIGHT) / body_m.max(tall * size))
        .min(f64::from(COLUMN_WIDTH) / body_m.max(wide * size));
    ((body_m * scale) as f32, (size * scale) as f32)
}

/// Couleurs calculées par l'hôte (sRGB linéaire) ; sans elles, le dessin prend ses teintes propres.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Colours {
    pub body: Option<[f32; 3]>,
    pub reference: Option<[f32; 3]>,
}

/// Comparaison à dessiner, avec ses textes.
#[derive(Debug, Clone, PartialEq)]
pub struct Comparison {
    pub body_px: f32,
    pub reference_px: f32,
    pub shape: Shape,
    pub colours: Colours,
    /// Le repère est la Terre : elle se dessine en bleu.
    pub earth: bool,
    /// Nom puis taille, sous chaque objet.
    pub body: (String, String),
    pub reference: (String, String),
    pub ratio: String,
    pub too_small: Vec<String>,
}

/// Compare un corps de diamètre `body_m`, nommé `name`, au repère.
pub fn compare(
    name: &str,
    body_m: f64,
    reference: Landmark,
    colours: Colours,
    catalog: &Catalog,
) -> Option<Comparison> {
    if !(body_m.is_finite() && body_m > 0.0) {
        return None;
    }
    let lang = catalog.lang();
    let (body_px, reference_px) = scaled(body_m, reference);
    let reference_name = catalog.tr(reference.name_key, &[]);
    // Un astre se lit en km ; un repère terrestre reste en mètres jusqu'à 10 km (« 8 849 m »).
    let body_size = if reference.size_m >= data::EARTH.size_m {
        length(body_m, DIGITS + 1, KM, lang)
    } else {
        body_length(body_m, lang)
    };
    let reference_size = length(reference.size_m, REFERENCE_DIGITS, 10.0 * KM, lang);
    let ratio = number(body_m / reference.size_m, DIGITS, lang);
    let too_small = [(body_px, name), (reference_px, reference_name.as_str())]
        .into_iter()
        .filter(|(px, _)| *px < VISIBLE_MIN)
        .map(|(_, hidden)| catalog.tr(tx::TOO_SMALL, &[("name", Arg::Str(hidden))]))
        .collect();
    Some(Comparison {
        body_px,
        reference_px,
        shape: reference.shape,
        colours,
        earth: reference.name_key == data::EARTH.name_key,
        body: (name.to_owned(), body_size),
        ratio: catalog.tr(reference.ratio_key, &[("ratio", Arg::Str(&ratio))]),
        reference: (reference_name, reference_size),
        too_small,
    })
}

/// Curseur : son libellé, la valeur écrite et sa position.
#[derive(Debug, Clone, PartialEq)]
pub struct SliderModel {
    pub accessible: String,
    pub caption: String,
    pub position: f64,
}

/// La rubrique telle qu'elle se dessine.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AidModel {
    pub heading: String,
    /// Nom et « choix actif ».
    pub presets: Vec<(String, bool)>,
    pub comparison: Option<Comparison>,
    /// Phrase de résultat, puis mention sur l'atmosphère.
    pub sentences: Vec<String>,
    pub slider: Option<SliderModel>,
}

/// Rubrique avec ses préréglages ; `active` dit si les valeurs en vigueur sont celles d'un préréglage.
pub fn presets_of(
    kind: AidKind,
    active: impl Fn(PresetValues) -> bool,
    catalog: &Catalog,
) -> AidModel {
    AidModel {
        heading: catalog.tr(tx::PRESETS, &[]),
        presets: kind
            .presets()
            .iter()
            .map(|p| (catalog.tr(p.name_key, &[]), active(p.values)))
            .collect(),
        ..AidModel::default()
    }
}

/// Dernière rubrique construite et ce dont elle dépend : rien n'est recalculé tant que les valeurs ne changent pas.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Cache {
    /// En boîte : la rubrique est grosse au regard de l'état du formulaire qui la porte.
    built: Option<Box<(Vec<String>, AidModel)>>,
    builds: u64,
}

impl Cache {
    pub fn get(&mut self, key: Vec<String>, build: impl FnOnce() -> AidModel) -> &AidModel {
        if self.built.as_ref().is_none_or(|b| b.0 != key) {
            self.builds += 1;
            self.built = None;
        }
        &self.built.get_or_insert_with(|| Box::new((key, build()))).1
    }

    /// Nombre de constructions (mesure de performance).
    pub fn builds(&self) -> u64 {
        self.builds
    }

    pub fn model(&self) -> Option<&AidModel> {
        self.built.as_ref().map(|b| &b.1)
    }
}
