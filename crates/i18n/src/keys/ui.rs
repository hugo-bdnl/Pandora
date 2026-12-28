//! Clés de messages de `ui` (lot U2a) : panneaux, badges, temps, vue, recherche, notices, crédits. Textes :
//! `locales/{en,fr}/main.ftl`. Les clés `category-*` sont celles de `Category::label` (crate `content`). Les clés
//! `ui-model-<id>` rendent un `ModelId` ; un identifiant inconnu s'affiche tel quel. Les clés `ui-event-kind-<kind>`
//! rendent un `EventKind`. Les clés `event-*` et `impact-*` sont dans `events` et `impact` (U3b), `scenario-*` reste à U4.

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
pub const ROW_RADIUS: &str = "ui-row-radius";
pub const ROW_SPEED: &str = "ui-row-speed";
pub const ROW_DISTANCE_SUN: &str = "ui-row-distance-sun";
/// Vitesse et distance d'un corps d'un système isolé, à son étoile.
pub const ROW_SPEED_STAR: &str = "ui-row-speed-star";
pub const ROW_DISTANCE_STAR: &str = "ui-row-distance-star";
/// Ligne du bandeau d'un impact. Arguments : `parties`, `text`.
pub const NOTICE_IMPACT: &str = "ui-notice-impact";
/// Ligne de tête d'un rapport d'impact. Arguments : `projectile`, `target`.
pub const REPORT_PARTIES: &str = "ui-report-parties";
/// Nom d'un petit corps du catalogue sans nom.
pub const REPORT_CATALOG_BODY: &str = "ui-report-catalog-asteroid";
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
/// Arguments : `mass`, `moons`.
pub const DETAIL_MASS_EFFECTIVE: &str = "ui-detail-mass-effective";
pub const DETAIL_MASS_ORIGINAL_EFFECTIVE: &str = "ui-detail-mass-original-effective";
/// Arguments : `name`, `value`.
pub const DETAIL_INPUT_VALUE: &str = "ui-detail-input-value";
pub const INPUT_PLANET_ALONE: &str = "ui-input-planet-alone";
pub const MODEL_PLANET_EFFECTIVE_GM: &str = "ui-model-planet-effective-gm";
/// Motif de la provenance `Speculative` d'une étoile hors de 0,179 à 31 M☉ (`content::stellar::EXTRAPOLATED_REASON_KEY`).
pub const PROVENANCE_REASON_STAR_MASS_OUT_OF_RANGE: &str =
    "provenance-reason-star-mass-out-of-range";
/// Motif d'une valeur déverrouillée hors modèle (TX-01, `content::creator::OFF_MODEL_REASON_KEY`).
pub const PROVENANCE_REASON_OFF_MODEL: &str = "provenance-reason-off-model";
/// Motif d'un rayon de planète extrapolé (TX-02, `content::creator::PLANET_EXTRAPOLATED_REASON_KEY`).
pub const PROVENANCE_REASON_PLANET_RADIUS_EXTRAPOLATED: &str =
    "provenance-reason-planet-radius-extrapolated";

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
pub const CATEGORY_DEBRIS_CLUSTER: &str = "category-debris-cluster";
pub const CATEGORY_METEOR: &str = "category-meteor";
pub const CATEGORY_SMALL_BODY: &str = "category-small-body";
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
/// TX-33 (CA-138, CA-216) : borne de simulation atteinte ou dépassée.
pub const SIM_LIMIT: &str = "ui-time-sim-limit";
pub const TIME_RANGE_END_HINT: &str = "ui-time-range-end-hint";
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
/// TX-22, sous « Aller à la date ».
pub const TIME_GO_HINT: &str = "ui-time-go-hint";
/// TX-24. L'argument `advance_tdb_s` (date demandée, TDB en s) n'est pas affiché : le formulaire d'avance le reprendra.
pub const DATE_ADVANCE: &str = "ui-date-advance";
// Avance jusqu'à une date (A1.5 d'E2.2a) : TX-23, TX-25 à TX-28, TX-34 à TX-36.
pub const ADVANCE_BUTTON: &str = "ui-advance-button";
pub const ADVANCE_HINT: &str = "ui-advance-hint";
pub const ADVANCE_TITLE: &str = "ui-advance-title";
pub const ADVANCE_SUBMIT: &str = "ui-advance-submit";
pub const ADVANCE_SPAN: &str = "ui-advance-span";
pub const ADVANCE_SPAN_100: &str = "ui-advance-span-100";
pub const ADVANCE_SPAN_1000: &str = "ui-advance-span-1000";
pub const ADVANCE_SPAN_10000: &str = "ui-advance-span-10000";
pub const ADVANCE_DATE: &str = "ui-advance-date";
pub const ADVANCE_WAIT: &str = "ui-advance-wait";
pub const ADVANCE_WAIT_PENDING: &str = "ui-advance-wait-pending";
pub const ADVANCE_WAIT_UNKNOWN: &str = "ui-advance-wait-unknown";
pub const ADVANCE_FOLLOW_MOONS: &str = "ui-advance-follow-moons";
pub const ADVANCE_FOLLOW_MOONS_UNKNOWN: &str = "ui-advance-follow-moons-unknown";
pub const ADVANCE_GROUP_COMPUTED: &str = "ui-advance-group-computed";
pub const ADVANCE_GROUP_CREATED: &str = "ui-advance-group-created";
pub const ADVANCE_GROUP_MOONS: &str = "ui-advance-group-moons";
pub const ADVANCE_GROUP_ASTEROIDS: &str = "ui-advance-group-asteroids";
pub const ADVANCE_TRACKED: &str = "ui-advance-tracked";
pub const ADVANCE_KEPT: &str = "ui-advance-kept";
pub const ADVANCE_UNMEASURED: &str = "ui-advance-unmeasured";
pub const ADVANCE_NOT_TRACKED: &str = "ui-advance-not-tracked";
pub const ADVANCE_MOON_UNPREDICTED: &str = "ui-advance-moon-unpredicted";
pub const ADVANCE_RUNNING: &str = "ui-advance-running";
pub const ADVANCE_RUNNING_UNMEASURED: &str = "ui-advance-running-unmeasured";
pub const ADVANCE_STOP: &str = "ui-advance-stop";
pub const ADVANCE_RETURN: &str = "ui-advance-return";
pub const ADVANCE_SHORTER: &str = "ui-advance-shorter";
pub const DURATION_S: &str = "ui-duration-s";
pub const DURATION_MIN: &str = "ui-duration-min";
pub const DURATION_H: &str = "ui-duration-h";
pub const PRECISION_ERROR: &str = "ui-precision-error";
pub const PRECISION_MODIFIED: &str = "ui-precision-modified";
pub const PRECISION_ESTIMATED: &str = "ui-precision-estimated";
pub const PRECISION_UNPREDICTED: &str = "ui-precision-unpredicted";
pub const PRECISION_UNVERIFIED: &str = "ui-precision-unverified";
pub const PRECISION_FACE_ESTIMATED: &str = "ui-precision-face-estimated";
pub const PRECISION_FACE_UNPREDICTED: &str = "ui-precision-face-unpredicted";
pub const PRECISION_EARTH_AXIS: &str = "ui-precision-earth-axis";
pub const PRECISION_OTHER_AXIS: &str = "ui-precision-other-axis";
/// TX-37.
pub const DATE_EXTENDED: &str = "ui-date-extended";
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

// Libellés des marqueurs (lot 3c d'E1.2, EF-11) : un groupe de marqueurs proches porte le nom du corps principal et le
// nombre de corps masqués. Arguments : `name`, `count`.
pub const MARKER_GROUP: &str = "ui-marker-group";
/// Infobulle du groupe. Argument : `count` (nombre de corps du groupe, corps principal compris).
pub const MARKER_GROUP_HINT: &str = "ui-marker-group-hint";

// Cartes partielles (lot 3e d'E1.2, CA-136, D105) : ligne « Carte » du panneau et libellé sur le disque.
/// Libellé de la ligne.
pub const ROW_MAP: &str = "ui-row-map";
/// Valeur de la ligne. Argument : `percent` (part cartographiée, texte déjà formaté).
pub const MAP_MAPPED: &str = "ui-map-mapped";
/// Détail de la ligne. Arguments : `source` (crédit de la carte), `percent`.
pub const DETAIL_MAP_COVERAGE: &str = "ui-detail-map-coverage";
/// Libellé ancré sur la plus grande zone non cartographiée visible.
pub const UNMAPPED_LABEL: &str = "ui-unmapped-label";

// Crédits (EF-34)
pub const CREDITS_BUTTON: &str = "ui-credits-button";
pub const CREDITS_TITLE: &str = "ui-credits-title";
pub const CREDITS_MISSING: &str = "ui-credits-missing";
pub const CREDITS_CLOSE: &str = "ui-credits-close";

// Modèles de calcul des rapports d'événement (U3b)
pub const MODEL_IMPACT_GEOMETRY: &str = "ui-model-impact-geometry";
pub const MODEL_IMPACT_ENERGY_REDUCED_MASS: &str = "ui-model-impact-energy-reduced-mass";
pub const MODEL_COLLINS_2005_CRATER: &str = "ui-model-collins-2005-crater";
pub const MODEL_LEINHARDT_STEWART_2012_REGIME: &str = "ui-model-leinhardt-stewart-2012-regime";
pub const MODEL_ROCHE_FLUID_MURRAY_DERMOTT_1999: &str = "ui-model-roche-fluid-murray-dermott-1999";
pub const MODEL_IMPACT_PERFECT_MERGE: &str = "ui-model-impact-perfect-merge";
pub const MODEL_TIDAL_ENTRY_GEOMETRY: &str = "ui-model-tidal-entry-geometry";
pub const MODEL_DISRUPTION: &str = "ui-model-disruption-mp20";

// Types d'événement (U3b), un libellé par `EventKind` de `content`
pub const EVENT_KIND_MODIFY_BODY: &str = "ui-event-kind-modify-body";
pub const EVENT_KIND_SPAWN_BODY: &str = "ui-event-kind-spawn-body";
pub const EVENT_KIND_CREATE_BODY: &str = "ui-event-kind-create-body";
pub const EVENT_KIND_CREATE_SYSTEM: &str = "ui-event-kind-create-system";
pub const JOURNAL_CREATION_STAR: &str = "ui-journal-creation-star";
pub const JOURNAL_CREATION_PLANET: &str = "ui-journal-creation-planet";
pub const JOURNAL_CREATION_ASTEROID: &str = "ui-journal-creation-asteroid";
pub const JOURNAL_CREATION_METEOR: &str = "ui-journal-creation-meteor";
pub const EVENT_KIND_REMOVE_BODY: &str = "ui-event-kind-remove-body";
pub const EVENT_KIND_SET_FIDELITY: &str = "ui-event-kind-set-fidelity";
pub const EVENT_KIND_IMPACT: &str = "ui-event-kind-impact";
pub const EVENT_KIND_TIDAL_WARNING: &str = "ui-event-kind-tidal-warning";
pub const EVENT_KIND_LONG_ADVANCE: &str = "ui-event-kind-long-advance";
pub const EVENT_KIND_DISRUPTION: &str = "ui-event-kind-disruption";

// Événements : bouton, panneau, date, origine et statut (U3a, U3e)
// Panneau « Rapports » (lot 5c). Arguments : `type`, `date`, `bodies`, `body`, `count`.
pub const REPORTS_BUTTON: &str = "ui-reports-button";
pub const REPORTS_BUTTON_HINT: &str = "ui-reports-button-hint";
pub const REPORTS_TITLE: &str = "ui-reports-title";
pub const REPORTS_FILTER: &str = "ui-reports-filter";
pub const REPORTS_ALL_TYPES: &str = "ui-reports-all-types";
pub const REPORTS_EMPTY: &str = "ui-reports-empty";
pub const REPORTS_ROW: &str = "ui-reports-row";
pub const REPORTS_UNAVAILABLE: &str = "ui-reports-unavailable";
pub const REPORTS_ABSORBED: &str = "ui-reports-absorbed";

pub const EVENTS_BUTTON: &str = "ui-events-button";
pub const EVENTS_BUTTON_HINT: &str = "ui-events-button-hint";
pub const EVENTS_TITLE: &str = "ui-events-title";
pub const EVENTS_TAB_CREATE: &str = "ui-events-tab-create";
pub const EVENTS_TAB_JOURNAL: &str = "ui-events-tab-journal";
pub const EVENTS_CLOSE: &str = "ui-events-close";
pub const EVENTS_CREATE_PICK: &str = "ui-events-create-pick";
pub const EVENT_DATE_PAST: &str = "ui-event-date-past";
pub const EVENT_ORIGIN_USER: &str = "ui-event-origin-user";
pub const EVENT_ORIGIN_SIMULATION: &str = "ui-event-origin-simulation";
pub const EVENT_STATUS_SCHEDULED: &str = "ui-event-status-scheduled";
pub const EVENT_STATUS_APPLIED: &str = "ui-event-status-applied";
pub const EVENT_STATUS_SKIPPED: &str = "ui-event-status-skipped";

// Journal des événements (U3e)
pub const JOURNAL_TITLE: &str = "ui-journal-title";
pub const JOURNAL_EMPTY: &str = "ui-journal-empty";
pub const JOURNAL_COL_NUMBER: &str = "ui-journal-col-number";
pub const JOURNAL_COL_DATE: &str = "ui-journal-col-date";
pub const JOURNAL_COL_KIND: &str = "ui-journal-col-kind";
pub const JOURNAL_COL_OBJECT: &str = "ui-journal-col-object";
pub const JOURNAL_COL_ORIGIN: &str = "ui-journal-col-origin";
pub const JOURNAL_COL_STATUS: &str = "ui-journal-col-status";
pub const JOURNAL_CANCEL: &str = "ui-journal-cancel";
pub const JOURNAL_CANCEL_HINT: &str = "ui-journal-cancel-hint";
pub const JOURNAL_CANCEL_CAUSE_HINT: &str = "ui-journal-cancel-cause-hint";
pub const JOURNAL_REPORT: &str = "ui-journal-report";
pub const JOURNAL_GOTO: &str = "ui-journal-goto";
/// Arguments : reason (motif déjà traduit).
pub const JOURNAL_SKIP_REASON: &str = "ui-journal-skip-reason";
/// Arguments : reason (texte brut du noyau).
pub const JOURNAL_RAW_REASON: &str = "ui-journal-raw-reason";
/// Arguments : first, second (noms des corps).
pub const JOURNAL_OBJECT_PAIR: &str = "ui-journal-object-pair";
/// Arguments : body, primary, count, date.
pub const JOURNAL_TIDAL_GROUP: &str = "ui-journal-tidal-group";
/// Comme `ui-journal-tidal-group` quand le corps sous la limite est une étoile.
pub const JOURNAL_TIDAL_STAR_GROUP: &str = "ui-journal-tidal-star-group";
pub const JOURNAL_GROUP_EXPAND: &str = "ui-journal-group-expand";
pub const JOURNAL_GROUP_COLLAPSE: &str = "ui-journal-group-collapse";

// Rapport d'événement (U3f)
pub const REPORT_CLOSE: &str = "ui-report-close";
/// Arguments : event, date.
pub const REPORT_EVENT: &str = "ui-report-event";
pub const REPORT_COL_QUANTITY: &str = "ui-report-col-quantity";
pub const REPORT_COL_VALUE: &str = "ui-report-col-value";
pub const REPORT_COL_SOURCE: &str = "ui-report-col-source";
pub const REPORT_WARNINGS: &str = "ui-report-warnings";
pub const REPORT_NO_ITEMS: &str = "ui-report-no-items";
pub const REPORT_SOURCES: &str = "ui-report-sources";

// Notices d'événement (U3f)
pub const NOTICE_VIEW_REPORT: &str = "ui-notice-view-report";
pub const NOTICE_GOTO: &str = "ui-notice-goto";
/// Arguments : body, count, date.
pub const NOTICE_CATALOG_ABSORBED: &str = "ui-notice-catalog-absorbed";
/// Arguments : event, warnings (liste déjà traduite).
pub const NOTICE_EVENT_WARNINGS: &str = "ui-notice-event-warnings";
/// Arguments : body, primary, count, date.
pub const NOTICE_TIDAL_GROUP: &str = "ui-notice-tidal-group";
/// Comme `ui-notice-tidal-group` quand le corps sous la limite est une étoile.
pub const NOTICE_TIDAL_STAR_GROUP: &str = "ui-notice-tidal-star-group";

// Panneau du corps : grandeurs et boutons d'événement (U3f)
pub const ROW_LUMINOSITY: &str = "ui-row-luminosity";
pub const ROW_TEMPERATURE: &str = "ui-row-temperature";
pub const INSPECTOR_MODIFY: &str = "ui-inspector-modify";
pub const INSPECTOR_REMOVE: &str = "ui-inspector-remove";
pub const INSPECTOR_AIM: &str = "ui-inspector-aim";

// Formulaires d'événement : titres, actions, moment (U3c)
/// Arguments : name.
pub const FORM_TITLE_MODIFY: &str = "ui-form-title-modify";
pub const FORM_TITLE_SPAWN_ASTEROID: &str = "ui-form-title-spawn-asteroid";
pub const FORM_TITLE_SPAWN_METEOR: &str = "ui-form-title-spawn-meteor";
pub const FORM_TITLE_NEW_ASTEROID: &str = "ui-form-title-new-asteroid";
pub const FORM_TITLE_NEW_METEOR: &str = "ui-form-title-new-meteor";
pub const FORM_TRAJECTORY_FREE_HINT: &str = "ui-form-trajectory-free-hint";
/// Arguments : name.
pub const FORM_TITLE_LAUNCH: &str = "ui-form-title-launch";
/// Arguments : name.
pub const FORM_TITLE_REMOVE: &str = "ui-form-title-remove";
pub const FORM_TITLE_FIDELITY: &str = "ui-form-title-fidelity";
pub const FORM_APPLY: &str = "ui-form-apply";
pub const FORM_CREATE: &str = "ui-form-create";
pub const FORM_LAUNCH: &str = "ui-form-launch";
pub const FORM_REMOVE: &str = "ui-form-remove";
pub const FORM_CANCEL: &str = "ui-form-cancel";
pub const FORM_WHEN: &str = "ui-form-when";
pub const FORM_WHEN_NOW: &str = "ui-form-when-now";
pub const FORM_WHEN_DATE: &str = "ui-form-when-date";
pub const FORM_DATE_LABEL: &str = "ui-form-date-label";
pub const FORM_PAUSED_NOTE: &str = "ui-form-paused-note";
pub const FORM_PAUSE_AT_IMPACT: &str = "ui-form-pause-at-impact";

// Formulaires d'événement : champs (U3c)
pub const FORM_MASS: &str = "ui-form-mass";
pub const FORM_RADIUS: &str = "ui-form-radius";
pub const FORM_POSITION: &str = "ui-form-position";
pub const FORM_VELOCITY: &str = "ui-form-velocity";
pub const FORM_NAME: &str = "ui-form-name";
pub const FORM_KIND: &str = "ui-form-kind";
pub const FORM_FRAME: &str = "ui-form-frame";
pub const FORM_FRAME_PRIMARY: &str = "ui-form-frame-primary";
pub const FORM_FRAME_BARYCENTRIC: &str = "ui-form-frame-barycentric";
pub const FORM_RADIUS_LAW: &str = "ui-form-radius-law";
pub const FORM_RADIUS_LAW_HINT: &str = "ui-form-radius-law-hint";
pub const FORM_RADIUS_LAW_DEFAULT: &str = "ui-form-radius-law-default";
pub const FORM_RADIUS_LAW_CONSTANT_DENSITY: &str = "ui-form-radius-law-constant-density";
pub const FORM_RADIUS_LAW_CONSTANT_RADIUS: &str = "ui-form-radius-law-constant-radius";
pub const FORM_RADIUS_LAW_STELLAR: &str = "ui-form-radius-law-stellar";
pub const FORM_SPAWN_KIND_METEOR: &str = "ui-form-spawn-kind-meteor";
pub const FORM_SPAWN_KIND_ASTEROID: &str = "ui-form-spawn-kind-asteroid";
pub const FORM_SPAWN_KIND_PLANET: &str = "ui-form-spawn-kind-planet";
pub const FORM_SPAWN_KIND_STAR: &str = "ui-form-spawn-kind-star";
pub const FORM_TRAJECTORY: &str = "ui-form-trajectory";
pub const FORM_TRAJECTORY_FREE: &str = "ui-form-trajectory-free";
pub const FORM_TRAJECTORY_RELATIVE: &str = "ui-form-trajectory-relative";
pub const FORM_TRAJECTORY_AIMED: &str = "ui-form-trajectory-aimed";
pub const FORM_REFERENCE: &str = "ui-form-reference";
pub const FORM_AIM_TARGET: &str = "ui-form-aim-target";
pub const FORM_AIM_IMPACT_DAYS: &str = "ui-form-aim-impact-days";
pub const FORM_AIM_SPEED: &str = "ui-form-aim-speed";
pub const FORM_AIM_DIRECTION: &str = "ui-form-aim-direction";
pub const FORM_AIM_IMPACT_PARAMETER: &str = "ui-form-aim-impact-parameter";
/// Arguments : degrees.
pub const FORM_AIM_ANGLE: &str = "ui-form-aim-angle";
pub const FORM_AIM_AZIMUTH: &str = "ui-form-aim-azimuth";
/// Arguments : value (nombre relu, déjà formaté).
pub const FORM_READBACK: &str = "ui-form-readback";
/// Arguments : value (déjà formaté).
pub const FORM_READBACK_SOLAR_MASS: &str = "ui-form-readback-solar-mass";
pub const FORM_FIDELITY_REGION: &str = "ui-form-fidelity-region";
pub const FORM_FIDELITY_LEVEL: &str = "ui-form-fidelity-level";
pub const FORM_FIDELITY_ADVANCED: &str = "ui-form-fidelity-advanced";
pub const FORM_FIDELITY_HINT: &str = "ui-form-fidelity-hint";

// Formulaires d'événement : indications et refus (U3c)
pub const FORM_HINT_TEST_MASS: &str = "ui-form-hint-test-mass";
pub const FORM_HINT_MASSIVE: &str = "ui-form-hint-massive";
/// Arguments : min, max (masses solaires, de `EventLimits::star_domain_solar`).
pub const FORM_STAR_OUT_OF_DOMAIN: &str = "ui-form-star-out-of-domain";
pub const FORM_NOTHING_CHANGED: &str = "ui-form-nothing-changed";
/// Revue U3 (B1) : position et vitesse remplacent l'état complet, elles ne se modifient qu'en mode « maintenant ».
pub const FORM_STATE_NOW_ONLY: &str = "ui-form-state-now-only";
/// Revue U3 (seconde relecture, B1) : position, vitesse ou tir visé « maintenant » exigent le temps en pause.
pub const FORM_PAUSE_FOR_STATE: &str = "ui-form-pause-for-state";
/// Bouton qui met le temps en pause sans fermer le formulaire.
pub const FORM_PAUSE_BUTTON: &str = "ui-form-pause-button";
pub const FORM_ERROR_NUMBER: &str = "ui-form-error-number";
pub const FORM_ERROR_MASS_POSITIVE: &str = "ui-form-error-mass-positive";
pub const FORM_ERROR_RADIUS_POSITIVE: &str = "ui-form-error-radius-positive";
/// Arguments : max.
pub const FORM_ERROR_MASS_MAX: &str = "ui-form-error-mass-max";
/// Arguments : max.
pub const FORM_ERROR_RADIUS_MAX: &str = "ui-form-error-radius-max";
/// Arguments : max (km).
pub const FORM_ERROR_RADIUS_MAX_KM: &str = "ui-form-error-radius-max-km";
/// Arguments : max.
pub const FORM_ERROR_POSITION_MAX: &str = "ui-form-error-position-max";
/// Arguments : max.
pub const FORM_ERROR_SPEED_MAX: &str = "ui-form-error-speed-max";
pub const FORM_ERROR_SPEED_POSITIVE: &str = "ui-form-error-speed-positive";
/// Arguments : min.
pub const FORM_ERROR_MASS_MIN_MASSIVE: &str = "ui-form-error-mass-min-massive";
pub const FORM_ERROR_NAME_EMPTY: &str = "ui-form-error-name-empty";
/// Arguments : max.
pub const FORM_ERROR_NAME_TOO_LONG: &str = "ui-form-error-name-too-long";
/// Arguments : min, max.
pub const FORM_ERROR_IMPACT_PARAMETER: &str = "ui-form-error-impact-parameter";
/// Arguments : span (nombre de jours, déjà formaté).
pub const FORM_ERROR_IMPACT_WINDOW: &str = "ui-form-error-impact-window";
pub const FORM_ERROR_DIRECTION_ZERO: &str = "ui-form-error-direction-zero";
pub const FORM_ERROR_NO_TARGET: &str = "ui-form-error-no-target";
// Fichiers, démonstration et historique (U4b)
pub const FILE_MENU: &str = "ui-file-menu";
pub const FILE_SAVE_GAME: &str = "ui-file-save-game";
pub const FILE_LOAD_GAME: &str = "ui-file-load-game";
pub const FILE_EXPORT_SCENARIO: &str = "ui-file-export-scenario";
pub const FILE_IMPORT_SCENARIO: &str = "ui-file-import-scenario";
pub const FILE_DEMO: &str = "ui-file-demo";
/// Titres des boîtes de fichier.
pub const FILE_SAVE_GAME_TITLE: &str = "ui-file-save-game-title";
pub const FILE_LOAD_GAME_TITLE: &str = "ui-file-load-game-title";
pub const FILE_EXPORT_SCENARIO_TITLE: &str = "ui-file-export-scenario-title";
pub const FILE_IMPORT_SCENARIO_TITLE: &str = "ui-file-import-scenario-title";
/// Libellés des deux filtres (`.pandora-save`, `.pandora.json`).
pub const FILE_FILTER_GAME: &str = "ui-file-filter-game";
pub const FILE_FILTER_SCENARIO: &str = "ui-file-filter-scenario";
/// Confirmation : des événements de l'utilisateur ne sont pas enregistrés.
pub const FILE_CONFIRM_DISCARD: &str = "ui-file-confirm-discard";
pub const FILE_CONFIRM_CONTINUE: &str = "ui-file-confirm-continue";
pub const FILE_CONFIRM_CANCEL: &str = "ui-file-confirm-cancel";
/// Arguments : `file` (nom du fichier existant que la normalisation du suffixe désigne).
pub const FILE_OVERWRITE: &str = "ui-file-overwrite";
/// Arguments : `folder` (`data` ou `assets`).
pub const FILE_PATH_PROTECTED: &str = "ui-file-path-protected";
/// Fichier en cours de traitement : le menu est désactivé.
pub const FILE_BUSY: &str = "ui-file-busy";
/// Infobulle de « Démonstration » désactivée : la partie de démonstration livrée est absente.
pub const FILE_DEMO_MISSING: &str = "ui-file-demo-missing";
/// Arguments : `file`.
pub const NOTICE_SCENARIO_IMPORTED: &str = "ui-notice-scenario-imported";
/// Arguments : `file`.
pub const NOTICE_SCENARIO_EXPORTED: &str = "ui-notice-scenario-exported";
/// Arguments : `file`.
pub const NOTICE_GAME_SAVED: &str = "ui-notice-game-saved";
/// Arguments : `file`.
pub const NOTICE_GAME_LOADED: &str = "ui-notice-game-loaded";
/// Ligne secondaire d'une notice de refus (A-36). Arguments : `detail`.
pub const NOTICE_DETAIL: &str = "ui-notice-detail";
/// Démonstration (EF-30) : légendes des étapes du directeur.
pub const DEMO_LABEL: &str = "ui-demo-label";
pub const DEMO_LOADING: &str = "ui-demo-loading";
pub const DEMO_FLYING: &str = "ui-demo-flying";
pub const DEMO_FIRING: &str = "ui-demo-firing";
pub const DEMO_CRUISE: &str = "ui-demo-cruise";
pub const DEMO_APPROACH: &str = "ui-demo-approach";
pub const DEMO_REPORT: &str = "ui-demo-report";
pub const DEMO_DONE: &str = "ui-demo-done";
/// Badge d'un événement antérieur à la partie chargée (EF-31b).
pub const EVENT_HISTORICAL: &str = "ui-event-historical";
pub const EVENT_HISTORICAL_HINT: &str = "ui-event-historical-hint";

/// Valeurs de l'argument `what` des refus de fichier ; chacune a la clé `ui-what-<valeur>` (A-36).
pub const WHAT_VALUES: [&str; 15] = [
    "events",
    "data-digests",
    "generators",
    "regions",
    "text",
    "event-id",
    "event-seq",
    "object-id",
    "solar-1pn",
    "test-mass-set",
    "locals",
    "counters",
    "length",
    "digest",
    "codec",
];
pub const WHAT_EVENTS: &str = "ui-what-events";
pub const WHAT_DATA_DIGESTS: &str = "ui-what-data-digests";
pub const WHAT_GENERATORS: &str = "ui-what-generators";
pub const WHAT_REGIONS: &str = "ui-what-regions";
pub const WHAT_TEXT: &str = "ui-what-text";
pub const WHAT_EVENT_ID: &str = "ui-what-event-id";
pub const WHAT_EVENT_SEQ: &str = "ui-what-event-seq";
pub const WHAT_OBJECT_ID: &str = "ui-what-object-id";
pub const WHAT_SOLAR_1PN: &str = "ui-what-solar-1pn";
pub const WHAT_TEST_MASS_SET: &str = "ui-what-test-mass-set";
pub const WHAT_LOCALS: &str = "ui-what-locals";
pub const WHAT_COUNTERS: &str = "ui-what-counters";
pub const WHAT_LENGTH: &str = "ui-what-length";
pub const WHAT_DIGEST: &str = "ui-what-digest";
pub const WHAT_CODEC: &str = "ui-what-codec";

// Lunes (lot 3b d'E1.2, EF-45) : notifications regroupées et journal de la dissolution d'un système de lunes
/// Arguments : moon, planet, count, date.
pub const NOTICE_MOON_UNBOUND: &str = "ui-notice-moon-unbound";
/// Arguments : moon, count, date.
pub const NOTICE_MOON_COLLISION: &str = "ui-notice-moon-collision";
pub const EVENT_KIND_DISSOLVE_SUBSYSTEM: &str = "ui-event-kind-dissolve-subsystem";
/// Notification de lune libérée sans repli (lot 3h, D137).
pub const EVENT_KIND_MOON_UNBOUND: &str = "ui-event-kind-moon-unbound";
/// Arguments : planet, motif (déjà traduit).
pub const JOURNAL_DISSOLVE: &str = "ui-journal-dissolve";
/// Arguments : planet, moon, motif (déjà traduit).
pub const JOURNAL_DISSOLVE_MOON: &str = "ui-journal-dissolve-moon";
/// Motifs de rupture de `dissolve-subsystem` (`BreakMotif::label`) ; chacun a la clé `ui-dissolve-motif-<valeur>`.
pub const DISSOLVE_MOTIF_VALUES: [&str; 6] = [
    "unbound",
    "hill-exit",
    "intrusion",
    "planet-removed",
    "last-moon-removed",
    "disrupted",
];
pub const DISSOLVE_MOTIF_UNBOUND: &str = "ui-dissolve-motif-unbound";
pub const DISSOLVE_MOTIF_HILL_EXIT: &str = "ui-dissolve-motif-hill-exit";
pub const DISSOLVE_MOTIF_INTRUSION: &str = "ui-dissolve-motif-intrusion";
pub const DISSOLVE_MOTIF_PLANET_REMOVED: &str = "ui-dissolve-motif-planet-removed";
pub const DISSOLVE_MOTIF_LAST_MOON_REMOVED: &str = "ui-dissolve-motif-last-moon-removed";
pub const DISSOLVE_MOTIF_DISRUPTED: &str = "ui-dissolve-motif-disrupted";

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
    ROW_RADIUS,
    ROW_SPEED,
    ROW_DISTANCE_SUN,
    ROW_SPEED_STAR,
    ROW_DISTANCE_STAR,
    REPORT_PARTIES,
    NOTICE_IMPACT,
    REPORT_CATALOG_BODY,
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
    DETAIL_MASS_EFFECTIVE,
    DETAIL_MASS_ORIGINAL_EFFECTIVE,
    DETAIL_INPUT_VALUE,
    INPUT_PLANET_ALONE,
    MODEL_PLANET_EFFECTIVE_GM,
    PROVENANCE_REASON_STAR_MASS_OUT_OF_RANGE,
    PROVENANCE_REASON_OFF_MODEL,
    PROVENANCE_REASON_PLANET_RADIUS_EXTRAPOLATED,
    FIDELITY_NBODY,
    FIDELITY_ANALYTIC,
    FIDELITY_FROZEN,
    CATEGORY_STAR,
    CATEGORY_PLANET,
    CATEGORY_MOON,
    CATEGORY_DWARF_PLANET,
    CATEGORY_ASTEROID,
    CATEGORY_TEST_MASS,
    CATEGORY_DEBRIS_CLUSTER,
    CATEGORY_METEOR,
    CATEGORY_SMALL_BODY,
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
    SIM_LIMIT,
    TIME_RANGE_END_HINT,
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
    TIME_GO_HINT,
    DATE_ADVANCE,
    ADVANCE_BUTTON,
    ADVANCE_HINT,
    ADVANCE_TITLE,
    ADVANCE_SUBMIT,
    ADVANCE_SPAN,
    ADVANCE_SPAN_100,
    ADVANCE_SPAN_1000,
    ADVANCE_SPAN_10000,
    ADVANCE_DATE,
    ADVANCE_WAIT,
    ADVANCE_WAIT_PENDING,
    ADVANCE_WAIT_UNKNOWN,
    ADVANCE_FOLLOW_MOONS,
    ADVANCE_FOLLOW_MOONS_UNKNOWN,
    ADVANCE_GROUP_COMPUTED,
    ADVANCE_GROUP_CREATED,
    ADVANCE_GROUP_MOONS,
    ADVANCE_GROUP_ASTEROIDS,
    ADVANCE_TRACKED,
    ADVANCE_KEPT,
    ADVANCE_UNMEASURED,
    ADVANCE_NOT_TRACKED,
    ADVANCE_MOON_UNPREDICTED,
    ADVANCE_RUNNING,
    ADVANCE_RUNNING_UNMEASURED,
    ADVANCE_STOP,
    ADVANCE_RETURN,
    ADVANCE_SHORTER,
    DURATION_S,
    DURATION_MIN,
    DURATION_H,
    PRECISION_ERROR,
    PRECISION_MODIFIED,
    PRECISION_ESTIMATED,
    PRECISION_UNPREDICTED,
    PRECISION_UNVERIFIED,
    PRECISION_FACE_ESTIMATED,
    PRECISION_FACE_UNPREDICTED,
    PRECISION_EARTH_AXIS,
    PRECISION_OTHER_AXIS,
    DATE_EXTENDED,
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
    MARKER_GROUP,
    MARKER_GROUP_HINT,
    ROW_MAP,
    MAP_MAPPED,
    DETAIL_MAP_COVERAGE,
    UNMAPPED_LABEL,
    CREDITS_BUTTON,
    CREDITS_TITLE,
    CREDITS_MISSING,
    CREDITS_CLOSE,
    MODEL_IMPACT_GEOMETRY,
    MODEL_IMPACT_ENERGY_REDUCED_MASS,
    MODEL_COLLINS_2005_CRATER,
    MODEL_LEINHARDT_STEWART_2012_REGIME,
    MODEL_ROCHE_FLUID_MURRAY_DERMOTT_1999,
    MODEL_IMPACT_PERFECT_MERGE,
    MODEL_TIDAL_ENTRY_GEOMETRY,
    MODEL_DISRUPTION,
    EVENT_KIND_MODIFY_BODY,
    EVENT_KIND_SPAWN_BODY,
    EVENT_KIND_CREATE_BODY,
    EVENT_KIND_CREATE_SYSTEM,
    JOURNAL_CREATION_STAR,
    JOURNAL_CREATION_PLANET,
    JOURNAL_CREATION_ASTEROID,
    JOURNAL_CREATION_METEOR,
    EVENT_KIND_REMOVE_BODY,
    EVENT_KIND_SET_FIDELITY,
    EVENT_KIND_IMPACT,
    EVENT_KIND_TIDAL_WARNING,
    EVENT_KIND_LONG_ADVANCE,
    EVENT_KIND_DISRUPTION,
    EVENTS_BUTTON,
    REPORTS_BUTTON,
    REPORTS_BUTTON_HINT,
    REPORTS_TITLE,
    REPORTS_FILTER,
    REPORTS_ALL_TYPES,
    REPORTS_EMPTY,
    REPORTS_ROW,
    REPORTS_UNAVAILABLE,
    REPORTS_ABSORBED,
    EVENTS_BUTTON_HINT,
    EVENTS_TITLE,
    EVENTS_TAB_CREATE,
    EVENTS_TAB_JOURNAL,
    EVENTS_CLOSE,
    EVENTS_CREATE_PICK,
    EVENT_DATE_PAST,
    EVENT_ORIGIN_USER,
    EVENT_ORIGIN_SIMULATION,
    EVENT_STATUS_SCHEDULED,
    EVENT_STATUS_APPLIED,
    EVENT_STATUS_SKIPPED,
    JOURNAL_TITLE,
    JOURNAL_EMPTY,
    JOURNAL_COL_NUMBER,
    JOURNAL_COL_DATE,
    JOURNAL_COL_KIND,
    JOURNAL_COL_OBJECT,
    JOURNAL_COL_ORIGIN,
    JOURNAL_COL_STATUS,
    JOURNAL_CANCEL,
    JOURNAL_CANCEL_HINT,
    JOURNAL_CANCEL_CAUSE_HINT,
    JOURNAL_REPORT,
    JOURNAL_GOTO,
    JOURNAL_SKIP_REASON,
    JOURNAL_RAW_REASON,
    JOURNAL_OBJECT_PAIR,
    JOURNAL_TIDAL_GROUP,
    JOURNAL_TIDAL_STAR_GROUP,
    JOURNAL_GROUP_EXPAND,
    JOURNAL_GROUP_COLLAPSE,
    REPORT_CLOSE,
    REPORT_EVENT,
    REPORT_COL_QUANTITY,
    REPORT_COL_VALUE,
    REPORT_COL_SOURCE,
    REPORT_WARNINGS,
    REPORT_NO_ITEMS,
    REPORT_SOURCES,
    NOTICE_VIEW_REPORT,
    NOTICE_GOTO,
    NOTICE_CATALOG_ABSORBED,
    NOTICE_EVENT_WARNINGS,
    NOTICE_TIDAL_GROUP,
    NOTICE_TIDAL_STAR_GROUP,
    ROW_LUMINOSITY,
    ROW_TEMPERATURE,
    INSPECTOR_MODIFY,
    INSPECTOR_REMOVE,
    INSPECTOR_AIM,
    FORM_TITLE_MODIFY,
    FORM_TITLE_SPAWN_ASTEROID,
    FORM_TITLE_SPAWN_METEOR,
    FORM_TITLE_NEW_ASTEROID,
    FORM_TITLE_NEW_METEOR,
    FORM_TRAJECTORY_FREE_HINT,
    FORM_TITLE_LAUNCH,
    FORM_TITLE_REMOVE,
    FORM_TITLE_FIDELITY,
    FORM_APPLY,
    FORM_CREATE,
    FORM_LAUNCH,
    FORM_REMOVE,
    FORM_CANCEL,
    FORM_WHEN,
    FORM_WHEN_NOW,
    FORM_WHEN_DATE,
    FORM_DATE_LABEL,
    FORM_PAUSED_NOTE,
    FORM_PAUSE_AT_IMPACT,
    FORM_MASS,
    FORM_RADIUS,
    FORM_POSITION,
    FORM_VELOCITY,
    FORM_NAME,
    FORM_KIND,
    FORM_FRAME,
    FORM_FRAME_PRIMARY,
    FORM_FRAME_BARYCENTRIC,
    FORM_RADIUS_LAW,
    FORM_RADIUS_LAW_HINT,
    FORM_RADIUS_LAW_DEFAULT,
    FORM_RADIUS_LAW_CONSTANT_DENSITY,
    FORM_RADIUS_LAW_CONSTANT_RADIUS,
    FORM_RADIUS_LAW_STELLAR,
    FORM_SPAWN_KIND_METEOR,
    FORM_SPAWN_KIND_ASTEROID,
    FORM_SPAWN_KIND_PLANET,
    FORM_SPAWN_KIND_STAR,
    FORM_TRAJECTORY,
    FORM_TRAJECTORY_FREE,
    FORM_TRAJECTORY_RELATIVE,
    FORM_TRAJECTORY_AIMED,
    FORM_REFERENCE,
    FORM_AIM_TARGET,
    FORM_AIM_IMPACT_DAYS,
    FORM_AIM_SPEED,
    FORM_AIM_DIRECTION,
    FORM_AIM_IMPACT_PARAMETER,
    FORM_AIM_ANGLE,
    FORM_AIM_AZIMUTH,
    FORM_READBACK,
    FORM_READBACK_SOLAR_MASS,
    FORM_FIDELITY_REGION,
    FORM_FIDELITY_LEVEL,
    FORM_FIDELITY_ADVANCED,
    FORM_FIDELITY_HINT,
    FORM_HINT_TEST_MASS,
    FORM_HINT_MASSIVE,
    FORM_STAR_OUT_OF_DOMAIN,
    FORM_NOTHING_CHANGED,
    FORM_STATE_NOW_ONLY,
    FORM_PAUSE_FOR_STATE,
    FORM_PAUSE_BUTTON,
    FORM_ERROR_NUMBER,
    FORM_ERROR_MASS_POSITIVE,
    FORM_ERROR_RADIUS_POSITIVE,
    FORM_ERROR_MASS_MAX,
    FORM_ERROR_RADIUS_MAX,
    FORM_ERROR_RADIUS_MAX_KM,
    FORM_ERROR_POSITION_MAX,
    FORM_ERROR_SPEED_MAX,
    FORM_ERROR_SPEED_POSITIVE,
    FORM_ERROR_MASS_MIN_MASSIVE,
    FORM_ERROR_NAME_EMPTY,
    FORM_ERROR_NAME_TOO_LONG,
    FORM_ERROR_IMPACT_PARAMETER,
    FORM_ERROR_IMPACT_WINDOW,
    FORM_ERROR_DIRECTION_ZERO,
    FORM_ERROR_NO_TARGET,
    FILE_MENU,
    FILE_SAVE_GAME,
    FILE_LOAD_GAME,
    FILE_EXPORT_SCENARIO,
    FILE_IMPORT_SCENARIO,
    FILE_DEMO,
    FILE_SAVE_GAME_TITLE,
    FILE_LOAD_GAME_TITLE,
    FILE_EXPORT_SCENARIO_TITLE,
    FILE_IMPORT_SCENARIO_TITLE,
    FILE_FILTER_GAME,
    FILE_FILTER_SCENARIO,
    FILE_CONFIRM_DISCARD,
    FILE_CONFIRM_CONTINUE,
    FILE_CONFIRM_CANCEL,
    FILE_OVERWRITE,
    FILE_PATH_PROTECTED,
    FILE_BUSY,
    FILE_DEMO_MISSING,
    NOTICE_SCENARIO_IMPORTED,
    NOTICE_SCENARIO_EXPORTED,
    NOTICE_GAME_SAVED,
    NOTICE_GAME_LOADED,
    NOTICE_DETAIL,
    DEMO_LABEL,
    DEMO_LOADING,
    DEMO_FLYING,
    DEMO_FIRING,
    DEMO_CRUISE,
    DEMO_APPROACH,
    DEMO_REPORT,
    DEMO_DONE,
    EVENT_HISTORICAL,
    EVENT_HISTORICAL_HINT,
    WHAT_EVENTS,
    WHAT_DATA_DIGESTS,
    WHAT_GENERATORS,
    WHAT_REGIONS,
    WHAT_TEXT,
    WHAT_EVENT_ID,
    WHAT_EVENT_SEQ,
    WHAT_OBJECT_ID,
    WHAT_SOLAR_1PN,
    WHAT_TEST_MASS_SET,
    WHAT_LOCALS,
    WHAT_COUNTERS,
    WHAT_LENGTH,
    WHAT_DIGEST,
    WHAT_CODEC,
    NOTICE_MOON_UNBOUND,
    NOTICE_MOON_COLLISION,
    EVENT_KIND_DISSOLVE_SUBSYSTEM,
    EVENT_KIND_MOON_UNBOUND,
    JOURNAL_DISSOLVE,
    JOURNAL_DISSOLVE_MOON,
    DISSOLVE_MOTIF_UNBOUND,
    DISSOLVE_MOTIF_HILL_EXIT,
    DISSOLVE_MOTIF_INTRUSION,
    DISSOLVE_MOTIF_PLANET_REMOVED,
    DISSOLVE_MOTIF_LAST_MOON_REMOVED,
    DISSOLVE_MOTIF_DISRUPTED,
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
