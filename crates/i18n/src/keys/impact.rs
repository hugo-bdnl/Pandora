//! Clés de messages de `impact` (lot P6, complétées par U3b) : grandeurs (`ReportItem::key`) et mentions
//! (`Report::warnings`) des rapports d'impact et de marée de `content`. Les unités sont affichées par `ui` : aucun
//! de ces textes ne les contient. Textes : `locales/{en,fr}/impact.ftl`.

pub const IMPACT_SPEED: &str = "impact-speed";
pub const IMPACT_ANGLE: &str = "impact-angle";
pub const IMPACT_ENERGY: &str = "impact-energy";
pub const IMPACT_ENERGY_TNT: &str = "impact-energy-tnt";
pub const IMPACT_MUTUAL_POTENTIAL: &str = "impact-mutual-potential";
pub const IMPACT_THIRD_BODY_ENERGY: &str = "impact-third-body-energy";
pub const IMPACT_ANGULAR_MOMENTUM: &str = "impact-angular-momentum";
pub const CRATER_TRANSIENT_DIAMETER: &str = "crater-transient-diameter";
pub const CRATER_TRANSIENT_DEPTH: &str = "crater-transient-depth";
pub const CRATER_TRANSIENT_VOLUME: &str = "crater-transient-volume";
pub const CRATER_FINAL_DIAMETER: &str = "crater-final-diameter";
pub const CRATER_EXCAVATED_MASS: &str = "crater-excavated-mass";
pub const REGIME_SPECIFIC_ENERGY: &str = "regime-specific-energy";
pub const REGIME_DISRUPTION_ENERGY: &str = "regime-disruption-energy";
pub const REGIME_MERGE_SPEED: &str = "regime-merge-speed";
pub const DEBRIS_UNBOUND_MASS: &str = "debris-unbound-mass";
pub const DEBRIS_SECOND_REMNANT_MASS: &str = "debris-second-remnant-mass";
pub const ROCHE_FLUID_LIMIT: &str = "roche-fluid-limit";
pub const TIDAL_DISTANCE: &str = "tidal-distance";
pub const IMPACT_REGIME_PERFECT_MERGE: &str = "impact-regime-perfect-merge";
pub const IMPACT_REGIME_PARTIAL_ACCRETION: &str = "impact-regime-partial-accretion";
pub const IMPACT_REGIME_CRATERING: &str = "impact-regime-cratering";
pub const IMPACT_REGIME_HIT_AND_RUN: &str = "impact-regime-hit-and-run";
pub const IMPACT_REGIME_EROSION: &str = "impact-regime-erosion";
pub const IMPACT_REGIME_SUPER_CATASTROPHIC: &str = "impact-regime-super-catastrophic";
pub const IMPACT_REGIME_GASEOUS_OUT_OF_DOMAIN: &str = "impact-regime-gaseous-out-of-domain";
pub const IMPACT_REGIME_NOT_APPLICABLE_UNKNOWN_RADIUS: &str =
    "impact-regime-not-applicable-unknown-radius";
pub const IMPACT_REGIME_ESTIMATED_NOT_SIMULATED: &str = "impact-regime-estimated-not-simulated";
pub const IMPACT_CRATER_NOT_APPLICABLE_NO_SOLID_SURFACE: &str =
    "impact-crater-not-applicable-no-solid-surface";
pub const IMPACT_CRATER_NOT_APPLICABLE_GIANT: &str = "impact-crater-not-applicable-giant";
pub const IMPACT_CRATER_NOT_APPLICABLE_REGIME: &str = "impact-crater-not-applicable-regime";
pub const IMPACT_CRATER_NOT_APPLICABLE_LARGER_THAN_TARGET: &str =
    "impact-crater-not-applicable-larger-than-target";
pub const IMPACT_CRATER_NOT_APPLICABLE_UNKNOWN_MASS: &str =
    "impact-crater-not-applicable-unknown-mass";
pub const IMPACT_CRATER_NOT_APPLICABLE_UNKNOWN_RADIUS: &str =
    "impact-crater-not-applicable-unknown-radius";
pub const IMPACT_ATMOSPHERE_NOT_MODELLED: &str = "impact-atmosphere-not-modelled";
pub const IMPACT_ICY_TARGET_EXTRAPOLATION: &str = "impact-icy-target-extrapolation";
pub const IMPACT_GRAZING_UNRELIABLE: &str = "impact-grazing-unreliable";
pub const IMPACT_OUT_OF_LS_CALIBRATION: &str = "impact-out-of-ls-calibration";
pub const IMPACT_ESTIMATE: &str = "impact-estimate";
pub const IMPACT_TIDAL_DISRUPTION_NOT_SIMULATED: &str = "impact-tidal-disruption-not-simulated";
pub const IMPACT_TIDAL_STAR_MASS_LOSS_NOT_COMPUTED: &str =
    "impact-tidal-star-mass-loss-not-computed";
pub const IMPACT_MASS_UNKNOWN: &str = "impact-mass-unknown";
/// TX-63 : impact d'un visiteur interstellaire réel.
pub const IMPACT_VISITOR_MASS_UNKNOWN: &str = "impact-visitor-mass-unknown";
pub const IMPACT_SURVIVOR_LIGHTER: &str = "impact-survivor-lighter";
pub const SPAWN_AIM_MASSIVE_PROJECTILE_APPROXIMATE: &str =
    "spawn-aim-massive-projectile-approximate";

pub const ALL: &[&str] = &[
    IMPACT_SPEED,
    IMPACT_ANGLE,
    IMPACT_ENERGY,
    IMPACT_ENERGY_TNT,
    IMPACT_MUTUAL_POTENTIAL,
    IMPACT_THIRD_BODY_ENERGY,
    IMPACT_ANGULAR_MOMENTUM,
    CRATER_TRANSIENT_DIAMETER,
    CRATER_TRANSIENT_DEPTH,
    CRATER_TRANSIENT_VOLUME,
    CRATER_FINAL_DIAMETER,
    CRATER_EXCAVATED_MASS,
    REGIME_SPECIFIC_ENERGY,
    REGIME_DISRUPTION_ENERGY,
    REGIME_MERGE_SPEED,
    DEBRIS_UNBOUND_MASS,
    DEBRIS_SECOND_REMNANT_MASS,
    ROCHE_FLUID_LIMIT,
    TIDAL_DISTANCE,
    IMPACT_REGIME_PERFECT_MERGE,
    IMPACT_REGIME_PARTIAL_ACCRETION,
    IMPACT_REGIME_CRATERING,
    IMPACT_REGIME_HIT_AND_RUN,
    IMPACT_REGIME_EROSION,
    IMPACT_REGIME_SUPER_CATASTROPHIC,
    IMPACT_REGIME_GASEOUS_OUT_OF_DOMAIN,
    IMPACT_REGIME_NOT_APPLICABLE_UNKNOWN_RADIUS,
    IMPACT_REGIME_ESTIMATED_NOT_SIMULATED,
    IMPACT_CRATER_NOT_APPLICABLE_NO_SOLID_SURFACE,
    IMPACT_CRATER_NOT_APPLICABLE_GIANT,
    IMPACT_CRATER_NOT_APPLICABLE_REGIME,
    IMPACT_CRATER_NOT_APPLICABLE_LARGER_THAN_TARGET,
    IMPACT_CRATER_NOT_APPLICABLE_UNKNOWN_MASS,
    IMPACT_CRATER_NOT_APPLICABLE_UNKNOWN_RADIUS,
    IMPACT_ATMOSPHERE_NOT_MODELLED,
    IMPACT_ICY_TARGET_EXTRAPOLATION,
    IMPACT_GRAZING_UNRELIABLE,
    IMPACT_OUT_OF_LS_CALIBRATION,
    IMPACT_ESTIMATE,
    IMPACT_TIDAL_DISRUPTION_NOT_SIMULATED,
    IMPACT_TIDAL_STAR_MASS_LOSS_NOT_COMPUTED,
    IMPACT_MASS_UNKNOWN,
    IMPACT_VISITOR_MASS_UNKNOWN,
    IMPACT_SURVIVOR_LIGHTER,
    SPAWN_AIM_MASSIVE_PROJECTILE_APPROXIMATE,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_unique_and_sized() {
        assert_eq!(ALL.len(), 45, "19 grandeurs, 26 mentions");
        let mut sorted = ALL.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), ALL.len());
    }
}
