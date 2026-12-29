//! Clés de messages de `events` et des rapports d'événement (lot P5, complétées par U3b) : erreurs d'`EventError`
//! (`message_key` de `pandora-events`), titres et avertissements des rapports de `content` et `world`. Textes :
//! `locales/{en,fr}/errors-events.ftl`.

/// Arguments : kind.
pub const UNKNOWN_KIND: &str = "event-unknown-kind";
/// Arguments : kind, version.
pub const UNSUPPORTED_VERSION: &str = "event-unsupported-version";
/// Arguments : reason (texte français du noyau, affiché tel quel).
pub const INVALID_PAYLOAD: &str = "event-invalid-payload";
/// Arguments : event.
pub const DUPLICATE_ID: &str = "event-duplicate-id";
/// Arguments : seq.
pub const DUPLICATE_SEQ: &str = "event-duplicate-seq";
/// Arguments : kind.
pub const DUPLICATE_KIND: &str = "event-duplicate-kind";
/// Arguments : object.
pub const NOT_A_TEST_MASS: &str = "event-not-a-test-mass";
/// Arguments : quantity (`mass`, `radius`, `gm`, `position`, `velocity`), value (SI, `{:e}`).
pub const OUT_OF_BOUNDS: &str = "event-out-of-bounds";
pub const AIM_UNAVAILABLE: &str = "event-aim-unavailable";
/// Arguments : reason (texte français du noyau, affiché tel quel).
pub const AIM_FAILED: &str = "event-aim-failed";
/// Arguments : object.
pub const REQUIRES_N_BODY: &str = "event-requires-n-body";
/// Arguments : speed (m/s). TX-59.
pub const VISITOR_TOO_SLOW: &str = "event-visitor-too-slow";
/// TX-61, pour le formulaire du visiteur. Arguments : body.
pub const VISITOR_IMPACT_EXPECTED: &str = "event-visitor-impact-expected";
pub const WARNING_FIDELITY_NON_GRAVITY: &str = "event-warning-fidelity-non-gravity";
/// Fiche d'un visiteur inventé au niveau analytique (EVA § 3.1), pour l'interface.
pub const VISITOR_NOT_MODELLED: &str = "event-visitor-not-modelled";
pub const REPORT_IMPACT: &str = "event-report-impact";
pub const REPORT_SPAWN: &str = "event-report-spawn";
pub const REPORT_SYSTEM: &str = "event-report-system";
pub const REPORT_TIDAL: &str = "event-report-tidal";
pub const REPORT_MASSIVE: &str = "event-report-massive";
pub const REPORT_SET_FIDELITY: &str = "event-report-set-fidelity";
pub const REPORT_DISRUPTION: &str = "event-report-disruption";
pub const WARNING_DISRUPTION_DISPERSAL: &str = "event-warning-disruption-dispersal";
pub const WARNING_DISRUPTION_TWO_CLUSTERS: &str = "event-warning-disruption-two-clusters";
pub const WARNING_DISRUPTION_OFF_MODEL: &str = "event-warning-disruption-off-model";
pub const WARNING_STAR_MASS_RANGE: &str = "event-warning-star-mass-range";
pub const WARNING_NONSTELLAR_GIANT: &str = "event-warning-nonstellar-giant";
pub const WARNING_RADIUS_BELOW_SCHWARZSCHILD: &str = "event-warning-radius-below-schwarzschild";
pub const WARNING_1PN_TERMS_OMITTED: &str = "event-warning-1pn-terms-omitted";
pub const WARNING_1PN_OUT_OF_DOMAIN: &str = "event-warning-1pn-out-of-domain";
pub const WARNING_TEST_MASS_ACCURACY: &str = "event-warning-test-mass-accuracy";
pub const WARNING_FIDELITY_NOT_MODELLED: &str = "event-warning-fidelity-not-modelled";

pub const ALL: &[&str] = &[
    UNKNOWN_KIND,
    UNSUPPORTED_VERSION,
    INVALID_PAYLOAD,
    DUPLICATE_ID,
    DUPLICATE_SEQ,
    DUPLICATE_KIND,
    NOT_A_TEST_MASS,
    OUT_OF_BOUNDS,
    AIM_UNAVAILABLE,
    AIM_FAILED,
    REQUIRES_N_BODY,
    VISITOR_TOO_SLOW,
    VISITOR_IMPACT_EXPECTED,
    VISITOR_NOT_MODELLED,
    REPORT_IMPACT,
    REPORT_SPAWN,
    REPORT_SYSTEM,
    REPORT_TIDAL,
    REPORT_MASSIVE,
    REPORT_SET_FIDELITY,
    REPORT_DISRUPTION,
    WARNING_DISRUPTION_DISPERSAL,
    WARNING_DISRUPTION_TWO_CLUSTERS,
    WARNING_DISRUPTION_OFF_MODEL,
    WARNING_STAR_MASS_RANGE,
    WARNING_NONSTELLAR_GIANT,
    WARNING_RADIUS_BELOW_SCHWARZSCHILD,
    WARNING_1PN_TERMS_OMITTED,
    WARNING_1PN_OUT_OF_DOMAIN,
    WARNING_TEST_MASS_ACCURACY,
    WARNING_FIDELITY_NOT_MODELLED,
    WARNING_FIDELITY_NON_GRAVITY,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_unique_and_prefixed() {
        assert!(ALL.iter().all(|k| k.starts_with("event-")));
        assert_eq!(ALL.len(), 32);
        let mut sorted = ALL.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), ALL.len());
    }
}
