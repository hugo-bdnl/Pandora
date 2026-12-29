//! Précision annoncée après 2076 dans la fiche d'un corps (lot A1.5, CA-224) : TX-34 à TX-36 et TX-26, valeurs des
//! tableaux d'EVA § 5.1 et § 5.2, pour la durée depuis le départ de la partie. Jusqu'à 2076 : rien (affichage d'E2.1).

use pandora_events::{EventOrigin, is_real_visitor};
use pandora_i18n::keys::ui;
use pandora_i18n::{Arg, Catalog};
use pandora_model::{BadgeKind, DynamicsRole, Object, ObjectId, Provenance};

use crate::format::plain_number;
use crate::panels::event_form::kinds;
use crate::ui::UiView;

/// Année julienne en secondes (`constantes.md`).
const YEAR_S: f64 = 31_557_600.0;
const LAST_REAL_SKY_YEAR: i32 = 2076;
/// Dernière année où l'heure et la face de la Terre sont « estimées » (EVA § 5.2).
const LAST_FACE_YEAR: i32 = 2885;
/// Catégorie des lunes.
const MOON_CATEGORY: &str = "moon";
const LONG_ADVANCE_KIND: &str = "long-advance";

/// Colonnes d'EVA § 5.1, années juliennes.
pub const TIERS_YEARS: [f64; 5] = [100.0, 300.0, 1_000.0, 3_000.0, 10_000.0];

/// Ligne du tableau d'EVA § 5.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorRow {
    Earth,
    Inner,
    Giant,
    Neptune,
    Pluto,
    Moon,
    Dwarf,
}

impl ErrorRow {
    /// km par colonne ; `None` : « position non prédite » (Lune) ou « non vérifié » (Cérès, Pallas, Vesta).
    pub fn km(self) -> [Option<u32>; 5] {
        let all = |v: [u32; 5]| v.map(Some);
        match self {
            Self::Earth => all([50, 200, 500, 2_000, 10_000]),
            Self::Inner => all([100, 250, 1_000, 5_000, 30_000]),
            Self::Giant => all([200, 500, 2_500, 5_000, 20_000]),
            Self::Neptune => all([1_500, 5_000, 20_000, 40_000, 50_000]),
            Self::Pluto => all([1_000, 8_000, 25_000, 200_000, 1_000_000]),
            Self::Moon => [Some(500), Some(2_000), Some(10_000), Some(50_000), None],
            Self::Dwarf => [Some(1_000), Some(10_000), None, None, None],
        }
    }

    /// Entre deux colonnes, celle de droite ; au-delà de la dernière, la dernière.
    pub fn error_km(self, years: f64) -> Option<u32> {
        let column = TIERS_YEARS.iter().position(|t| years <= *t).unwrap_or(4);
        self.km()[column]
    }

    /// Ligne d'un corps du catalogue d'après son identifiant Horizons ; le Soleil, origine des mesures, n'en a pas.
    pub fn of(horizons_id: &str) -> Option<Self> {
        Some(match horizons_id {
            "399" => Self::Earth,
            "301" => Self::Moon,
            "199" | "299" | "499" | "4" => Self::Inner,
            "599" | "5" | "699" | "6" | "799" | "7" => Self::Giant,
            "899" | "8" => Self::Neptune,
            "999" | "9" => Self::Pluto,
            "1;" | "2;" | "4;" => Self::Dwarf,
            _ => return None,
        })
    }
}

/// L'événement touche-t-il le système solaire ? Un système isolé créé, ou un corps d'un autre système, non.
fn in_solar_system(view: &UiView<'_>, payload: &serde_json::Value) -> bool {
    let id = |key: &str| payload.get(key).and_then(serde_json::Value::as_u64);
    // shortcut: un corps isolé déjà supprimé n'est plus reconnu, sa suppression déclenche TX-35.
    let elsewhere = id("object")
        .and_then(|o| view.objects.get(ObjectId(o)))
        .is_some_and(|o| o.region.0 != 0);
    !elsewhere && id("region").is_none_or(|r| r == 0)
}

/// Un événement de l'utilisateur, hors avance longue, a modifié le système à la date affichée.
pub(crate) fn system_modified(view: &UiView<'_>) -> bool {
    view.event_log.iter().any(|e| {
        e.origin == EventOrigin::User
            && e.kind.0 != LONG_ADVANCE_KIND
            && e.kind.0 != kinds::CREATE_SYSTEM
            && in_solar_system(view, &e.payload)
            && e.epoch_tdb_s <= view.t_tdb_s
            && !view.event_statuses.skipped.contains_key(&e.id)
    })
}

/// Avances longues commencées à la date affichée : `follow_moons` de chacune.
fn long_advances<'a>(view: &'a UiView<'_>) -> impl Iterator<Item = bool> + 'a {
    view.event_log
        .iter()
        .filter(|e| e.kind.0 == LONG_ADVANCE_KIND && e.epoch_tdb_s < view.t_tdb_s)
        .filter(|e| !view.event_statuses.skipped.contains_key(&e.id))
        .map(|e| e.payload.get("follow_moons") == Some(&serde_json::Value::Bool(true)))
}

fn modified(object: &Object) -> bool {
    matches!(object.state_provenance, Provenance::Modified { .. })
        || object
            .properties
            .values()
            .any(|q| q.provenance.badge() == BadgeKind::Modified)
}

fn error_lines(row: ErrorRow, years: f64, view: &UiView<'_>, catalog: &Catalog) -> Vec<String> {
    let tr = |key| catalog.tr(key, &[]);
    let Some(km) = row.error_km(years) else {
        return vec![tr(if row == ErrorRow::Moon {
            ui::PRECISION_UNPREDICTED
        } else {
            ui::PRECISION_UNVERIFIED
        })];
    };
    let km = plain_number(f64::from(km), 0, catalog.lang());
    let mut lines = vec![catalog.tr(ui::PRECISION_ERROR, &[("km", Arg::Str(&km))])];
    if row == ErrorRow::Moon && years > TIERS_YEARS[1] {
        lines.push(tr(ui::PRECISION_ESTIMATED));
    }
    if system_modified(view) {
        lines.push(tr(ui::PRECISION_MODIFIED));
    }
    lines
}

fn rotation_lines(row: ErrorRow, year: i32, catalog: &Catalog) -> Vec<String> {
    let keys: &[&str] = match row {
        ErrorRow::Earth if year <= LAST_FACE_YEAR => {
            &[ui::PRECISION_FACE_ESTIMATED, ui::PRECISION_EARTH_AXIS]
        }
        ErrorRow::Earth => &[ui::PRECISION_FACE_UNPREDICTED, ui::PRECISION_EARTH_AXIS],
        ErrorRow::Inner | ErrorRow::Giant | ErrorRow::Neptune => &[ui::PRECISION_OTHER_AXIS],
        _ => &[],
    };
    keys.iter().map(|k| catalog.tr(k, &[])).collect()
}

/// Lignes de la fiche de `object`, `departure_tdb_s` : départ de la partie (date de la grille de son état).
pub fn lines(
    view: &UiView<'_>,
    object: &Object,
    departure_tdb_s: f64,
    catalog: &Catalog,
) -> Vec<String> {
    let Some(year) = (view.utc_of)(view.t_tdb_s).map(|u| u.year) else {
        return Vec::new();
    };
    // Système solaire et corps des données seulement.
    if object.region.0 != 0 || object.id.0 >= pandora_data::FIRST_RUNTIME_OBJECT_ID {
        return Vec::new();
    }
    // Les paliers et les axes ne valent qu'après 2076 ; ce qu'une avance longue n'a pas suivi, dès son arrivée.
    let after_2076 = year > LAST_REAL_SKY_YEAR;
    let years = (view.t_tdb_s - departure_tdb_s).max(0.0) / YEAR_S;
    if let Some(row) = object.horizons_id.as_deref().and_then(ErrorRow::of) {
        if !after_2076 {
            return Vec::new();
        }
        let mut out = error_lines(row, years, view, catalog);
        out.extend(rotation_lines(row, year, catalog));
        return out;
    }
    let key = if object.category.0 == MOON_CATEGORY {
        // Figée par une seule avance, sa place n'est plus calculée, quoi que suivent les suivantes.
        // shortcut: un système dont un AUTRE membre est modifié reste suivi par le moteur ; la fiche ne le sait pas.
        if !modified(object) && long_advances(view).any(|followed| !followed) {
            Some(ui::ADVANCE_KEPT)
        } else {
            (after_2076 && years > TIERS_YEARS[0]).then_some(ui::ADVANCE_UNMEASURED)
        }
    } else {
        let test_mass = view
            .categories
            .get(&object.category)
            .is_some_and(|c| c.dynamics_role() == DynamicsRole::TestMass);
        // Un visiteur réel reste calculé avec sa force, quelle que soit la durée (EVA § 3.1).
        (test_mass
            && !is_real_visitor(object)
            && !modified(object)
            && long_advances(view).next().is_some())
        .then_some(ui::ADVANCE_NOT_TRACKED)
    };
    key.map(|k| catalog.tr(k, &[])).into_iter().collect()
}
