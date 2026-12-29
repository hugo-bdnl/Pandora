//! Rapport d'impact (EF-26 à EF-29b, EF-44), lot P6a. Assemble les lois pures (`energy`, `crater`, `regime`, `roche`)
//! en un `Report` : clés i18n du plan P6 § 10, unité et provenance (ADR-0012) de chaque grandeur.
//!
//! Deux rôles (A3, impacts.md § Rôles et masse d'impact) : le **survivant** (`Payload.target`) est fixé par l'appelant ;
//! la **cible des lois** `t` est le corps de plus grande masse d'impact, à égalité le survivant. Les mentions de
//! surface, `g_t`, la densité de surface et le matériau se lisent sur `t`.

use pandora_events::Report;
use pandora_events::is_real_visitor;
use pandora_model::{
    DerivedInput, EventId, MessageKey, ModelId, Object, Provenance, Quantity, QuantityRef,
    StateVector, Unit, keys,
};
use pandora_sim::constants::GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 as G;
use pandora_sim::tidal;

use crate::categories::debris_cluster::DEBRIS_CLUSTER_ID;

use crate::categories::{Star, is_remnant};
use crate::impact::crater::{Crater, CraterInput, CraterNotApplicable, crater};
use crate::impact::energy::{
    dissipated_energy_j, mutual_potential_energy_j, tnt_equivalent_kg, transferred_angular_momentum,
};
use crate::impact::geometry::{ImpactGeometry, impact_geometry};
use crate::impact::regime::{
    Regime, RegimeInput, RegimeResult, material_for_target_radius, regime,
};
use crate::impact::roche::fluid_roche_limit_m;
use crate::impact::targets::{
    atmosphere_not_modelled, has_solid_surface, icy_target, mean_density_kg_m3,
    surface_density_kg_m3,
};
use pandora_model::Category;

const PI: f64 = std::f64::consts::PI;
/// `γ` au-delà duquel le cratère est sans objet : 10⁻³ (proposition de l'astrophysicist, impacts.md § Cratère).
const CRATER_GAMMA_MAX: f64 = 1.0e-3;
/// Angle à l'horizontale sous lequel l'estimation est signalée peu fiable : 15 degrés (impacts.md § Cratère).
const GRAZING_ANGLE_RAD: f64 = 15.0 * PI / 180.0;

/// Modèles des provenances (ADR-0012).
const MODEL_GEOMETRY: &str = "impact-geometry";
const MODEL_ENERGY: &str = "impact-energy-reduced-mass";
const MODEL_CRATER: &str = "collins-2005-crater";
const MODEL_REGIME: &str = "leinhardt-stewart-2012-regime";
/// Modèle de la provenance de `a_fluide` : définition unique, partagée par le rapport d'impact et `tidal-warning`.
pub const MODEL_ROCHE: &str = "roche-fluid-murray-dermott-1999";

/// Entrées par rôle de SURVIE (A3) : `survivor` = `Payload.target`, `absorbed` = `Payload.projectile`. Masse d'impact :
/// μ du corps massif ; masse-test : `impact_mass_m3_per_s2` (A5), `None` = inconnue (D62). Un rayon non fini ou
/// non positif est inconnu.
pub struct ImpactInputs<'a> {
    pub survivor: &'a Object,
    pub absorbed: &'a Object,
    pub survivor_state: StateVector,
    pub absorbed_state: StateVector,
    pub mu_survivor_m3_per_s2: Option<f64>,
    pub mu_absorbed_m3_per_s2: Option<f64>,
    pub r_survivor_m: f64,
    pub r_absorbed_m: f64,
    pub third_body_energy_j: f64,
    pub event: EventId,
}

/// Masse d'impact d'un objet : lit `gm` et `mass` du magasin et délègue à `pandora_sim::tidal`.
pub fn impact_mass_m3_per_s2(object: &Object) -> Option<f64> {
    let read = |key: &str| {
        object
            .properties
            .iter()
            .find(|(k, _)| k.0 == key)
            .map_or(0.0, |(_, q)| q.value_si)
    };
    tidal::impact_mass_m3_per_s2(read(keys::GM), read(keys::MASS))
}

/// Un corps dans son rôle pour les lois.
struct Body<'a> {
    object: &'a Object,
    state: StateVector,
    mu: f64,
    radius_m: f64,
}

fn msg(key: &'static str) -> MessageKey {
    MessageKey::from_static(key)
}

fn mass_ref(object: &Object) -> DerivedInput {
    let has_gm = object
        .properties
        .iter()
        .any(|(k, q)| k.0 == keys::GM && q.value_si > 0.0);
    DerivedInput::Quantity(QuantityRef {
        object: object.id,
        key: pandora_model::PropertyKey::new(if has_gm { keys::GM } else { keys::MASS }),
    })
}

struct Builder {
    items: Vec<(MessageKey, Quantity)>,
    warnings: Vec<MessageKey>,
    inputs: Vec<DerivedInput>,
}

impl Builder {
    fn push(&mut self, key: &'static str, value_si: f64, unit: Unit, provenance: Provenance) {
        self.items.push((
            msg(key),
            Quantity {
                value_si,
                unit,
                provenance,
            },
        ));
    }

    fn derived(&mut self, key: &'static str, value: f64, unit: Unit, model: &str) {
        let provenance = Provenance::Derived {
            model: ModelId(model.to_owned()),
            inputs: self.inputs.clone(),
        };
        self.push(key, value, unit, provenance);
    }

    fn estimated(&mut self, key: &'static str, value: f64, unit: Unit, model: &str) {
        let provenance = Provenance::Estimated {
            model: ModelId(model.to_owned()),
        };
        self.push(key, value, unit, provenance);
    }

    fn warn(&mut self, key: &'static str) {
        self.warnings.push(msg(key));
    }

    fn geometry_items(&mut self, g: &ImpactGeometry) {
        self.derived("impact-speed", g.speed_m_per_s, Unit::MPerS, MODEL_GEOMETRY);
        let angle = g.angle_from_horizontal_rad;
        self.derived("impact-angle", angle, Unit::Rad, MODEL_GEOMETRY);
    }
}

fn is_known(radius_m: f64) -> bool {
    radius_m.is_finite() && radius_m > 0.0
}

/// Ordonne les corps pour les lois : `t` = plus grande masse d'impact, à égalité le survivant.
fn order<'a>(inputs: &ImpactInputs<'a>, mu_s: f64, mu_a: f64) -> (Body<'a>, Body<'a>, bool) {
    let survivor = Body {
        object: inputs.survivor,
        state: inputs.survivor_state,
        mu: mu_s,
        radius_m: inputs.r_survivor_m,
    };
    let absorbed = Body {
        object: inputs.absorbed,
        state: inputs.absorbed_state,
        mu: mu_a,
        radius_m: inputs.r_absorbed_m,
    };
    if mu_a > mu_s {
        (absorbed, survivor, true)
    } else {
        (survivor, absorbed, false)
    }
}

fn energy_items(
    b: &mut Builder,
    t: &Body<'_>,
    p: &Body<'_>,
    g: &ImpactGeometry,
    third_body_j: f64,
) {
    let (m_t, m_p) = (t.mu / G, p.mu / G);
    let q = dissipated_energy_j(m_t, m_p, g.speed_m_per_s);
    b.derived("impact-energy", q, Unit::J, MODEL_ENERGY);
    b.derived(
        "impact-energy-tnt",
        tnt_equivalent_kg(q),
        Unit::Kg,
        MODEL_ENERGY,
    );
    if is_known(t.radius_m) && is_known(p.radius_m) {
        let potential = mutual_potential_energy_j(t.mu, p.mu, t.radius_m, p.radius_m);
        b.derived("impact-mutual-potential", potential, Unit::J, MODEL_ENERGY);
    }
    b.derived(
        "impact-third-body-energy",
        third_body_j,
        Unit::J,
        MODEL_ENERGY,
    );
    let r_rel = [0, 1, 2].map(|k| p.state.position_m[k] - t.state.position_m[k]);
    let l = transferred_angular_momentum(m_t, m_p, r_rel, g.relative_velocity_m_per_s);
    let norm = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
    b.derived(
        "impact-angular-momentum",
        norm,
        Unit::KgM2PerS,
        MODEL_ENERGY,
    );
}

fn regime_warning(regime: Regime) -> &'static str {
    match regime {
        Regime::PerfectMerge => "impact-regime-perfect-merge",
        Regime::PartialAccretion => "impact-regime-partial-accretion",
        Regime::Cratering => "impact-regime-cratering",
        Regime::HitAndRun => "impact-regime-hit-and-run",
        Regime::Erosion => "impact-regime-erosion",
        Regime::SuperCatastrophic => "impact-regime-super-catastrophic",
        Regime::GaseousOutOfDomain => "impact-regime-gaseous-out-of-domain",
    }
}

fn not_applicable_warning(reason: CraterNotApplicable) -> &'static str {
    match reason {
        CraterNotApplicable::NoSolidSurface => "impact-crater-not-applicable-no-solid-surface",
        CraterNotApplicable::GiantImpact => "impact-crater-not-applicable-giant",
        CraterNotApplicable::Regime => "impact-crater-not-applicable-regime",
        CraterNotApplicable::LargerThanTarget => "impact-crater-not-applicable-larger-than-target",
        CraterNotApplicable::UnknownMass => "impact-crater-not-applicable-unknown-mass",
        CraterNotApplicable::UnknownRadius => "impact-crater-not-applicable-unknown-radius",
    }
}

fn crater_items(b: &mut Builder, c: &Crater, density_kg_m3: f64) {
    b.estimated(
        "crater-transient-diameter",
        c.transient_diameter_m,
        Unit::M,
        MODEL_CRATER,
    );
    b.estimated(
        "crater-transient-depth",
        c.transient_depth_m,
        Unit::M,
        MODEL_CRATER,
    );
    b.estimated(
        "crater-transient-volume",
        c.transient_volume_m3,
        Unit::M3,
        MODEL_CRATER,
    );
    b.estimated(
        "crater-final-diameter",
        c.final_diameter_m,
        Unit::M,
        MODEL_CRATER,
    );
    let ejected = density_kg_m3 * c.transient_volume_m3;
    b.estimated("crater-excavated-mass", ejected, Unit::Kg, MODEL_CRATER);
}

/// Cratère ou motif « sans objet » (ordre d'impacts.md § Cratère).
fn crater_or_reason(
    t: &Body<'_>,
    p: &Body<'_>,
    g: &ImpactGeometry,
    result: &RegimeResult,
) -> Result<(Crater, f64), CraterNotApplicable> {
    if !has_solid_surface(t.object) {
        return Err(CraterNotApplicable::NoSolidSurface);
    }
    if p.mu / t.mu > CRATER_GAMMA_MAX {
        return Err(CraterNotApplicable::GiantImpact);
    }
    if !matches!(
        result.regime,
        Regime::PerfectMerge | Regime::PartialAccretion | Regime::Cratering
    ) {
        return Err(CraterNotApplicable::Regime);
    }
    let target_density =
        surface_density_kg_m3(t.object).unwrap_or_else(|| mean_density_kg_m3(t.mu, t.radius_m));
    let c = crater(&CraterInput {
        projectile_density_kg_m3: mean_density_kg_m3(p.mu, p.radius_m),
        target_density_kg_m3: target_density,
        projectile_diameter_m: 2.0 * p.radius_m,
        speed_m_per_s: g.speed_m_per_s,
        surface_gravity_m_per_s2: t.mu / (t.radius_m * t.radius_m),
        angle_from_horizontal_rad: g.angle_from_horizontal_rad,
    });
    if c.final_diameter_m > t.radius_m {
        return Err(CraterNotApplicable::LargerThanTarget);
    }
    Ok((c, target_density))
}

/// Élément de régime émis seulement s'il est fini (contact tangent : `α = 0`, énergies de disruption infinies).
fn regime_items(b: &mut Builder, r: &RegimeResult, total_mass_kg: f64) {
    let mut put = |key: &'static str, value: f64, unit: Unit| {
        if value.is_finite() {
            b.estimated(key, value, unit, MODEL_REGIME);
        }
    };
    put(
        "regime-specific-energy",
        r.specific_energy_j_per_kg,
        Unit::JPerKg,
    );
    if r.alpha > 0.0 {
        put(
            "regime-disruption-energy",
            r.disruption_energy_j_per_kg,
            Unit::JPerKg,
        );
    }
    put("regime-merge-speed", r.merge_speed_m_per_s, Unit::MPerS);
    put(
        "debris-unbound-mass",
        total_mass_kg * (1.0 - r.largest_remnant_fraction),
        Unit::Kg,
    );
    if let Some(second) = r.second_remnant_fraction {
        put(
            "debris-second-remnant-mass",
            total_mass_kg * second,
            Unit::Kg,
        );
    }
}

fn surface_mentions(b: &mut Builder, t: &Body<'_>, g: &ImpactGeometry) {
    if atmosphere_not_modelled(t.object) {
        b.warn("impact-atmosphere-not-modelled");
    }
    if icy_target(t.object) {
        b.warn("impact-icy-target-extrapolation");
    }
    if g.angle_from_horizontal_rad < GRAZING_ANGLE_RAD {
        b.warn("impact-grazing-unreliable");
    }
}

fn roche_items(b: &mut Builder, t: &Body<'_>, p: &Body<'_>) {
    // Un amas de débris n'est plus ni rompu ni averti (EVA § 2.4), un reste de supernova non plus (§ 2.1).
    if p.object.category.0 == DEBRIS_CLUSTER_ID
        || is_remnant(&p.object.category)
        || !tidal::roche_applies(t.mu, p.mu)
    {
        return;
    }
    let limit = fluid_roche_limit_m(p.radius_m, t.mu, p.mu);
    b.estimated("roche-fluid-limit", limit, Unit::M, MODEL_ROCHE);
    if limit > t.radius_m + p.radius_m {
        // EVA § 2.1 : une étoile a son propre texte, jamais celui des petits corps.
        b.warn(if p.object.category == Star.id() {
            crate::events::tidal_warning::STAR_MENTION
        } else {
            "impact-tidal-disruption-not-simulated"
        });
    }
}

fn law_items(b: &mut Builder, t: &Body<'_>, p: &Body<'_>, g: &ImpactGeometry) {
    if !(is_known(t.radius_m) && is_known(p.radius_m)) {
        b.warn("impact-regime-not-applicable-unknown-radius");
        b.warn(not_applicable_warning(CraterNotApplicable::UnknownRadius));
        return;
    }
    let gaseous = !has_solid_surface(t.object);
    let result = regime(&RegimeInput {
        m_t_kg: t.mu / G,
        m_p_kg: p.mu / G,
        r_t_m: t.radius_m,
        r_p_m: p.radius_m,
        target_mean_density_kg_m3: mean_density_kg_m3(t.mu, t.radius_m),
        speed_m_per_s: g.speed_m_per_s,
        impact_parameter: g.impact_parameter,
        material: material_for_target_radius(t.radius_m),
        gaseous_target: gaseous,
    });
    b.warn(regime_warning(result.regime));
    b.warn("impact-regime-estimated-not-simulated");
    surface_mentions(b, t, g);
    if result.out_of_calibration {
        b.warn("impact-out-of-ls-calibration");
    }
    match crater_or_reason(t, p, g, &result) {
        Ok((c, density)) => crater_items(b, &c, density),
        Err(reason) => b.warn(not_applicable_warning(reason)),
    }
    if !gaseous {
        regime_items(b, &result, (t.mu + p.mu) / G);
        b.warn("impact-estimate");
    }
    roche_items(b, t, p);
}

/// Rapport d'impact : vitesse, angle, bilan d'énergie, puis cratère, régime, débris et Roche estimés. Masse inconnue
/// (D62) : seulement vitesse, angle et `impact-mass-unknown`. Corps sans géométrie (positions confondues) : aucune
/// grandeur de contact.
pub fn impact_report(inputs: &ImpactInputs<'_>) -> Report {
    let mut b = Builder {
        items: Vec::new(),
        warnings: Vec::new(),
        inputs: vec![mass_ref(inputs.survivor), mass_ref(inputs.absorbed)],
    };
    let title = msg("event-report-impact");
    let valid_mu = |mu: Option<f64>| mu.filter(|m| m.is_finite() && *m > 0.0);
    let (Some(mu_s), Some(mu_a)) = (
        valid_mu(inputs.mu_survivor_m3_per_s2),
        valid_mu(inputs.mu_absorbed_m3_per_s2),
    ) else {
        if let Some(g) = impact_geometry(&inputs.survivor_state, &inputs.absorbed_state) {
            b.geometry_items(&g);
        }
        // Visiteur interstellaire réel : sa masse n'est pas mesurée (TX-63).
        let visitor = is_real_visitor(inputs.survivor) || is_real_visitor(inputs.absorbed);
        b.warn(if visitor {
            "impact-visitor-mass-unknown"
        } else {
            "impact-mass-unknown"
        });
        return Report {
            title,
            items: b.items,
            warnings: b.warnings,
            system: None,
        };
    };
    let (t, p, lighter) = order(inputs, mu_s, mu_a);
    if let Some(g) = impact_geometry(&t.state, &p.state) {
        b.geometry_items(&g);
        energy_items(&mut b, &t, &p, &g, inputs.third_body_energy_j);
        law_items(&mut b, &t, &p, &g);
    }
    if lighter {
        b.warn("impact-survivor-lighter");
    }
    Report {
        title,
        items: b.items,
        warnings: b.warnings,
        system: None,
    }
}
