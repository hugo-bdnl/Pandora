//! Clés de messages de `ui` (lot U2a) : panneaux, badges, temps, vue, recherche, notices, crédits. Textes :
//! `locales/{en,fr}/main.ftl`. Les clés `category-*` sont celles de `Category::label` (crate `content`). Les clés
//! `ui-model-<id>` rendent un `ModelId` ; un identifiant inconnu s'affiche tel quel. Les clés `event-*`, `impact-*`...
//! restent à U3 et `scenario-*` à U4.

// Langue et erreurs
pub const LANG_LABEL: &str = "ui-lang-label";
pub const LANG_EN: &str = "ui-lang-en";
pub const LANG_FR: &str = "ui-lang-fr";
pub const LANG_HINT: &str = "ui-lang-hint";
/// Arguments : `lang`, `message`.
pub const I18N_PARSE: &str = "ui-i18n-parse";

// Panneau du corps
pub const INSPECTOR_TITLE: &str = "ui-inspector-title";
pub const INSPECTOR_EMPTY: &str = "ui-inspector-empty";
pub const INSPECTOR_CLOSE: &str = "ui-inspector-close";
pub const ROW_NAME: &str = "ui-row-name";
pub const ROW_CATEGORY: &str = "ui-row-category";
pub const ROW_REGION: &str = "ui-row-region";
pub const ROW_FIDELITY: &str = "ui-row-fidelity";
pub const ROW_MASS: &str = "ui-row-mass";
pub const ROW_MASS_SYSTEM: &str = "ui-row-mass-system";
pub const ROW_RADIUS: &str = "ui-row-radius";
pub const ROW_SPEED: &str = "ui-row-speed";
pub const ROW_DISTANCE_SUN: &str = "ui-row-distance-sun";
/// Nom d'une région : `ui-region-<nom>` si la clé existe, le nom brut sinon (comme `ui-model-<id>`).
pub const REGION_SOLAR_SYSTEM: &str = "ui-region-solar-system";
pub const VALUE_UNAVAILABLE: &str = "ui-value-unavailable";
pub const STATE_APPROXIMATE: &str = "ui-state-approximate";

// Badges de provenance (EF-44)
pub const BADGE_REAL: &str = "ui-badge-real";
pub const BADGE_DERIVED: &str = "ui-badge-derived";
pub const BADGE_GENERATED: &str = "ui-badge-generated";
pub const BADGE_CREATED: &str = "ui-badge-created";
pub const BADGE_MODIFIED: &str = "ui-badge-modified";
pub const BADGE_ESTIMATED: &str = "ui-badge-estimated";
pub const BADGE_SPECULATIVE: &str = "ui-badge-speculative";
/// Arguments : `citation`, `url`, `date`, `license`.
pub const DETAIL_REAL: &str = "ui-detail-real";
/// Arguments : `model`, `inputs`.
pub const DETAIL_DERIVED: &str = "ui-detail-derived";
/// Arguments : `epoch`, `anchor`.
pub const DETAIL_DERIVED_STATE: &str = "ui-detail-derived-state";
/// Arguments : `model`, `anchor`.
pub const DETAIL_STATE_MODEL: &str = "ui-detail-state-model";
/// Arguments : `name`, `quantity`.
pub const DETAIL_INPUT_QUANTITY: &str = "ui-detail-input-quantity";
/// Arguments : `generator`, `version`, `seed`.
pub const DETAIL_GENERATED: &str = "ui-detail-generated";
/// Arguments : `event`.
pub const DETAIL_CREATED: &str = "ui-detail-created";
/// Arguments : `event`.
pub const DETAIL_MODIFIED: &str = "ui-detail-modified";
/// Arguments : `rule`.
pub const DETAIL_MODIFIED_RULE: &str = "ui-detail-modified-rule";
/// Arguments : `value`, `origin`.
pub const DETAIL_MODIFIED_ORIGINAL: &str = "ui-detail-modified-original";
/// Arguments : `model`.
pub const DETAIL_ESTIMATED: &str = "ui-detail-estimated";
/// Arguments : `model`, `reason`.
pub const DETAIL_SPECULATIVE: &str = "ui-detail-speculative";
/// Arguments : `g`.
pub const DETAIL_MASS_FROM_GM: &str = "ui-detail-mass-from-gm";
pub const DETAIL_SYSTEM_GM: &str = "ui-detail-system-gm";
/// Motif de la provenance `Speculative` d'une étoile hors de 0,179 à 31 M☉ (`content::stellar::EXTRAPOLATED_REASON_KEY`).
pub const PROVENANCE_REASON_STAR_MASS_OUT_OF_RANGE: &str =
    "provenance-reason-star-mass-out-of-range";

// Fidélités, catégories et modèles
pub const FIDELITY_NBODY: &str = "ui-fidelity-nbody";
pub const FIDELITY_ANALYTIC: &str = "ui-fidelity-analytic";
pub const FIDELITY_FROZEN: &str = "ui-fidelity-frozen";
pub const CATEGORY_STAR: &str = "category-star";
pub const CATEGORY_PLANET: &str = "category-planet";
pub const CATEGORY_MOON: &str = "category-moon";
pub const CATEGORY_DWARF_PLANET: &str = "category-dwarf-planet";
pub const CATEGORY_ASTEROID: &str = "category-asteroid";
pub const CATEGORY_TEST_MASS: &str = "category-test-mass";
pub const MODEL_KEPLER_CONIC: &str = "ui-model-kepler-conic";
pub const MODEL_FROZEN_STATE: &str = "ui-model-frozen-state";
pub const MODEL_IAS15_NBODY: &str = "ui-model-ias15-nbody";
pub const MODEL_RADIUS_CONSTANT_DENSITY: &str = "ui-model-radius-constant-density";
pub const MODEL_STELLAR_EKER_2018: &str = "ui-model-stellar-eker-2018";

// Unités
pub const UNIT_KG: &str = "ui-unit-kg";
pub const UNIT_KM: &str = "ui-unit-km";
pub const UNIT_KM_S: &str = "ui-unit-km-s";
pub const UNIT_AU: &str = "ui-unit-au";
pub const UNIT_UTC: &str = "ui-unit-utc";

// Temps (EF-05 à EF-08)
pub const TIME_TITLE: &str = "ui-time-title";
pub const TIME_PAUSE: &str = "ui-time-pause";
pub const TIME_RESUME: &str = "ui-time-resume";
pub const TIME_SPEED: &str = "ui-time-speed";
pub const TIME_SPEED_HINT: &str = "ui-time-speed-hint";
pub const TIME_DATE_LABEL: &str = "ui-time-date-label";
pub const TIME_DATE_HINT: &str = "ui-time-date-hint";
pub const TIME_GO: &str = "ui-time-go";
pub const TIME_REWIND_HOUR: &str = "ui-time-rewind-hour";
pub const TIME_REWIND_DAY: &str = "ui-time-rewind-day";
pub const TIME_REWIND_MONTH: &str = "ui-time-rewind-month";
pub const TIME_REWIND_HINT: &str = "ui-time-rewind-hint";
/// Arguments : `date`.
pub const TIME_SHOWN: &str = "ui-time-shown";
pub const TIME_CLAMPED: &str = "ui-time-clamped";
pub const TIME_CLAMPED_HINT: &str = "ui-time-clamped-hint";
pub const TIME_CONFIRM_JUMP: &str = "ui-time-confirm-jump";
pub const TIME_CONFIRM_JUMP_HINT: &str = "ui-time-confirm-jump-hint";
/// Arguments : `value`.
pub const WARP_S: &str = "ui-warp-s";
/// Arguments : `value`.
pub const WARP_MIN: &str = "ui-warp-min";
/// Arguments : `value`.
pub const WARP_HOUR: &str = "ui-warp-hour";
/// Arguments : `value`.
pub const WARP_DAY: &str = "ui-warp-day";
/// Arguments : `value`.
pub const WARP_WEEK: &str = "ui-warp-week";
/// Arguments : `value`.
pub const WARP_YEAR: &str = "ui-warp-year";
/// Arguments : `percent`.
pub const PROGRESS_REPLAY: &str = "ui-progress-replay";
pub const DATE_FORMAT: &str = "ui-date-format";
/// Arguments : `date`, `min`, `max`.
pub const DATE_OUT_OF_RANGE: &str = "ui-date-out-of-range";

// Notices
pub const NOTICE_TITLE: &str = "ui-notice-title";
pub const NOTICE_DISMISS: &str = "ui-notice-dismiss";
pub const NOTICE_INFO: &str = "ui-notice-info";
pub const NOTICE_WARNING: &str = "ui-notice-warning";
pub const NOTICE_ERROR: &str = "ui-notice-error";
/// Arguments : `event`.
pub const NOTICE_EVENT_APPLIED: &str = "ui-notice-event-applied";

// Vue
pub const VIEW_TITLE: &str = "ui-view-title";
pub const VIEW_CAMERA: &str = "ui-view-camera";
pub const VIEW_CAMERA_ORBIT: &str = "ui-view-camera-orbit";
pub const VIEW_CAMERA_FOLLOW: &str = "ui-view-camera-follow";
pub const VIEW_CAMERA_FREE: &str = "ui-view-camera-free";
pub const VIEW_SCALE: &str = "ui-view-scale";
pub const VIEW_SCALE_REAL: &str = "ui-view-scale-real";
pub const VIEW_SCALE_ENLARGED: &str = "ui-view-scale-enlarged";
pub const VIEW_EXPOSURE: &str = "ui-view-exposure";

// Recherche
pub const SEARCH_LABEL: &str = "ui-search-label";
pub const SEARCH_HINT: &str = "ui-search-hint";
pub const SEARCH_NO_RESULT: &str = "ui-search-no-result";

// Crédits (EF-34)
pub const CREDITS_BUTTON: &str = "ui-credits-button";
pub const CREDITS_TITLE: &str = "ui-credits-title";
pub const CREDITS_MISSING: &str = "ui-credits-missing";
pub const CREDITS_CLOSE: &str = "ui-credits-close";

pub const ALL: &[&str] = &[
    LANG_LABEL,
    LANG_EN,
    LANG_FR,
    LANG_HINT,
    I18N_PARSE,
    INSPECTOR_TITLE,
    INSPECTOR_EMPTY,
    INSPECTOR_CLOSE,
    ROW_NAME,
    ROW_CATEGORY,
    ROW_REGION,
    ROW_FIDELITY,
    ROW_MASS,
    ROW_MASS_SYSTEM,
    ROW_RADIUS,
    ROW_SPEED,
    ROW_DISTANCE_SUN,
    REGION_SOLAR_SYSTEM,
    VALUE_UNAVAILABLE,
    STATE_APPROXIMATE,
    BADGE_REAL,
    BADGE_DERIVED,
    BADGE_GENERATED,
    BADGE_CREATED,
    BADGE_MODIFIED,
    BADGE_ESTIMATED,
    BADGE_SPECULATIVE,
    DETAIL_REAL,
    DETAIL_DERIVED,
    DETAIL_DERIVED_STATE,
    DETAIL_STATE_MODEL,
    DETAIL_INPUT_QUANTITY,
    DETAIL_GENERATED,
    DETAIL_CREATED,
    DETAIL_MODIFIED,
    DETAIL_MODIFIED_RULE,
    DETAIL_MODIFIED_ORIGINAL,
    DETAIL_ESTIMATED,
    DETAIL_SPECULATIVE,
    DETAIL_MASS_FROM_GM,
    DETAIL_SYSTEM_GM,
    PROVENANCE_REASON_STAR_MASS_OUT_OF_RANGE,
    FIDELITY_NBODY,
    FIDELITY_ANALYTIC,
    FIDELITY_FROZEN,
    CATEGORY_STAR,
    CATEGORY_PLANET,
    CATEGORY_MOON,
    CATEGORY_DWARF_PLANET,
    CATEGORY_ASTEROID,
    CATEGORY_TEST_MASS,
    MODEL_KEPLER_CONIC,
    MODEL_FROZEN_STATE,
    MODEL_IAS15_NBODY,
    MODEL_RADIUS_CONSTANT_DENSITY,
    MODEL_STELLAR_EKER_2018,
    UNIT_KG,
    UNIT_KM,
    UNIT_KM_S,
    UNIT_AU,
    UNIT_UTC,
    TIME_TITLE,
    TIME_PAUSE,
    TIME_RESUME,
    TIME_SPEED,
    TIME_SPEED_HINT,
    TIME_DATE_LABEL,
    TIME_DATE_HINT,
    TIME_GO,
    TIME_REWIND_HOUR,
    TIME_REWIND_DAY,
    TIME_REWIND_MONTH,
    TIME_REWIND_HINT,
    TIME_SHOWN,
    TIME_CLAMPED,
    TIME_CLAMPED_HINT,
    TIME_CONFIRM_JUMP,
    TIME_CONFIRM_JUMP_HINT,
    WARP_S,
    WARP_MIN,
    WARP_HOUR,
    WARP_DAY,
    WARP_WEEK,
    WARP_YEAR,
    PROGRESS_REPLAY,
    DATE_FORMAT,
    DATE_OUT_OF_RANGE,
    NOTICE_TITLE,
    NOTICE_DISMISS,
    NOTICE_INFO,
    NOTICE_WARNING,
    NOTICE_ERROR,
    NOTICE_EVENT_APPLIED,
    VIEW_TITLE,
    VIEW_CAMERA,
    VIEW_CAMERA_ORBIT,
    VIEW_CAMERA_FOLLOW,
    VIEW_CAMERA_FREE,
    VIEW_SCALE,
    VIEW_SCALE_REAL,
    VIEW_SCALE_ENLARGED,
    VIEW_EXPOSURE,
    SEARCH_LABEL,
    SEARCH_HINT,
    SEARCH_NO_RESULT,
    CREDITS_BUTTON,
    CREDITS_TITLE,
    CREDITS_MISSING,
    CREDITS_CLOSE,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_unique_and_prefixed() {
        assert!(ALL.iter().all(|k| k.starts_with("ui-")
            || k.starts_with("category-")
            || k.starts_with("provenance-reason-")));
        let mut sorted = ALL.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), ALL.len());
    }
}
