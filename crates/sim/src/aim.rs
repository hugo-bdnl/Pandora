//! Bac à sable du tir visé (lot P6d1, EF-23, CA-43 ; modele-dynamique.md § Tir visé et § Domaine du tir visé et tenue
//! de `TOL-24`, réponse A4 de l'astrophysicist).
//!
//! Méthode : on intègre le champ massif de `t_s` (instant de création) à `t_i + AIM_TIME_TOLERANCE_S` par pas naturels
//! (limiteur de rencontre actif), on pose le projectile au contact à `t_i`, on le rétropropage jusqu'à `t_s` sur les
//! mêmes polynômes, puis on VÉRIFIE en marche avant, avec la détection de contact du lot P6b : la visée n'est acceptée
//! que si le premier contact est la cible, à `AIM_TIME_TOLERANCE_S` de `t_i`. Sinon `AimError::Failed`.
//!
//! Le bac à sable est une fonction pure : même requête, mêmes bits. Il ne lit ni n'écrit le monde ; la rétropropagation
//! n'a aucune détection de contact (la marche avant la remplace, un seul chemin de détection). Le projectile est une
//! masse-test dans le bac à sable, même s'il est massif : son attraction sur la cible est ignorée (A4, `TOL-24` n'est
//! garanti que pour `mu_p <= AIM_MASSIVE_PROJECTILE_RATIO_MAX mu_T`, avertissement côté `content`).
//!
//! # Écart au plan
//! Le plan nomme `SimError::AimFailed(AimFailure)` ; `SimError` vit dans `state.rs` (hors du périmètre de P6d1) et sa
//! clé i18n dans `pandora_i18n`. Ici : [`AimError`], qui sépare l'échec de visée (résultat physique) de l'erreur du
//! calcul (`Sim`).

use std::fmt;
use std::sync::Arc;

use crate::ZonalField;
use crate::constants::JULIAN_YEAR_S;
use crate::det_math::{cos, sin};
use crate::forces::ForceModel;
use crate::ias15::{Ias15, Ias15Config};
use crate::integrator::{Integrator, StepParams, step_natural};
use crate::state::{SimError, State};
use crate::step_polynomial::StepPolynomial;
use crate::subsystem::BlockSystem;
use crate::testmass::{
    TestMassConfig, TestMassContact, TestMassPropagator, TestMassProps, TestMassSet,
};

/// Forces propres des planètes aplaties et de leurs systèmes dans le bac à sable (lot 1f, suivi « Lot 1b → 1f » : le tir visé
/// ignorait le J2). Les indices sont ceux de l'état `start` du bac à sable. Le projectile et les corps massifs ressentent les
/// mêmes termes qu'en production (`ZonalField` ; figure propre et 1PN de la planète d'un système, `BlockSystem`) : sans eux, la
/// cible (une lune, ou la Terre) s'écarte de plusieurs rayons de sa position réelle en quelques jours (Io : 1 900 km en 2 j,
/// phase de la précession). Vide : le modèle d'avant (aucun aplatissement).
#[derive(Debug, Clone, Default)]
pub struct AimModel {
    /// Corps aplatis (J2 / J4, `delta J_n` des membres de leur système).
    pub zonal: Option<Arc<ZonalField>>,
    /// Systèmes planète + lunes dont la figure propre et le 1PN de la planète s'appliquent (ceux d'un bloc).
    pub dissolved: Vec<BlockSystem>,
    /// Formes aplaties des corps (indices `ShapeBody::Global` de l'état `start`) : le contact du projectile avec une planète
    /// est celui de son ellipsoïde (EF-04 (4), `TOL-78`), et le tir visé sur elle est posé à la surface de l'ellipsoïde.
    pub shapes: Vec<crate::ellipsoid::BodyShape>,
    /// `delta_B` du système de la cible (`lunes-et-aplatissement.md` § 4.2, règles 4 et 8) : un point de GM `delta_B` au centroïde courant
    /// `Somme mu_i r_i / Somme mu_i` des corps du système (indices de l'état start, planète d'abord ; poids : leur GM), qui attire le
    /// projectile seul (loi du produit : `delta_B` agit sur les masses-tests, jamais sur les membres, que l'intégrateur massif du bac à
    /// sable laisse à `mu_S`). Vide : bit à bit comme avant.
    pub projectile_residuals: Vec<crate::testmass::ResidualPoint>,
}

/// Écart de départ relatif : le projectile part à `(1 + AIM_CLEARANCE)(R_T + R_p) n̂` (modele-dynamique.md § Point de
/// départ ; évite un départ en recouvrement).
pub const AIM_CLEARANCE: f64 = 1.0e-3;
/// Paramètre d'impact visé maximal `b_vis`, en unités de `R_T + R_p` (`theta_C >= 25,8°`).
pub const AIM_IMPACT_PARAMETER_MAX: f64 = 0.9;
/// Durée maximale `t_i - t_s` : une année julienne (A4).
pub const AIM_SPAN_MAX_S: f64 = JULIAN_YEAR_S;
/// `TOL-24` : écart toléré entre l'instant d'impact visé et celui de la marche avant, s.
pub const AIM_TIME_TOLERANCE_S: f64 = 10.0;
/// Sous ce seuil de `|ẑ x û|`, repli de Gram-Schmidt sur `x̂` (A4, modele-dynamique.md § Direction).
pub const AIM_FALLBACK_CROSS_MIN: f64 = 1.0e-3;
/// Au-delà de `mu_p / mu_T`, `TOL-24` n'est plus garanti pour un projectile massif (A4).
pub const AIM_MASSIVE_PROJECTILE_RATIO_MAX: f64 = 1.0e-4;

/// Une visée, dans le repère de l'état massif `start`.
#[derive(Debug, Clone, PartialEq)]
pub struct AimRequest {
    /// Indice de la cible dans l'état massif.
    pub target: usize,
    /// Instant du contact `t_i`, s TDB (strictement après `start.t_tdb_s`, au plus une année julienne).
    pub t_impact_tdb_s: f64,
    /// Vitesse relative au contact `v_imp`, m/s (au moins la libération mutuelle).
    pub impact_speed_m_per_s: f64,
    /// Direction de la vitesse relative au contact `û` (non nulle ; normée ici).
    pub arrival_direction: [f64; 3],
    /// Paramètre d'impact visé `b_vis`, dans `[0 ; AIM_IMPACT_PARAMETER_MAX]`.
    pub impact_parameter: f64,
    /// Azimut `phi` du point de contact autour de `û`, rad.
    pub azimuth_rad: f64,
    /// Rayon du projectile `R_p`, m.
    pub projectile_radius_m: f64,
    /// `mu_p,dyn` : 0 pour une masse-test, `G m` pour un projectile massif (libération mutuelle seulement).
    pub projectile_gm_m3_per_s2: f64,
}

/// Pourquoi une visée n'aboutit pas : un résultat physique, pas une panne.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AimFailure {
    /// `v_imp` sous `sqrt(2 (mu_T + mu_p) / (R_T + R_p))` : l'orbite relative est liée, son périastre est sous la surface.
    BelowMutualEscapeSpeed,
    /// En marche avant, le projectile touche d'abord ce corps (indice de l'état massif).
    OtherBodyFirst { body: usize },
    /// Contact avec la cible, mais à `dt_s` de `t_i` (`|dt_s| > AIM_TIME_TOLERANCE_S`).
    OutOfTolerance { dt_s: f64 },
    /// Aucun contact avant `t_i + AIM_TIME_TOLERANCE_S`.
    NoContact,
    /// La rétropropagation ne converge pas : la trajectoire passe au centre d'un corps (singularité d'une masse
    /// ponctuelle, pas rejetés sous le pas minimal). Le projectile toucherait ce corps ; l'indice n'est pas connu.
    /// Écart au plan (motifs d'A4) : sans ce motif, ce cas serait une erreur de calcul au lieu d'un échec de visée.
    SingularBackPropagation,
}

impl fmt::Display for AimFailure {
    /// Motif en clair (porté par `EventError::AimFailed`).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BelowMutualEscapeSpeed => {
                write!(
                    f,
                    "vitesse d'impact sous la libération mutuelle des deux corps"
                )
            }
            Self::OtherBodyFirst { body } => {
                write!(f, "le projectile touche d'abord le corps {body}")
            }
            Self::OutOfTolerance { dt_s } => {
                write!(f, "contact hors tolérance : {dt_s} s de l'instant visé")
            }
            Self::NoContact => write!(f, "aucun contact avec la cible"),
            Self::SingularBackPropagation => write!(
                f,
                "la trajectoire rétrograde passe au centre d'un corps (singularité)"
            ),
        }
    }
}

/// Erreur du bac à sable : échec de visée, ou erreur de calcul / d'entrée.
#[derive(Debug, Clone, PartialEq)]
pub enum AimError {
    /// La visée n'aboutit pas.
    Failed(AimFailure),
    /// Entrée hors domaine (`SimError::Invalid`) ou échec numérique de l'intégration.
    Sim(SimError),
}

impl fmt::Display for AimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Failed(failure) => failure.fmt(f),
            Self::Sim(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for AimError {}

impl From<SimError> for AimError {
    fn from(e: SimError) -> Self {
        Self::Sim(e)
    }
}

/// Repère de visée : `û`, `ê` (azimut) et `n̂` (du centre de la cible vers le point de départ du projectile).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AimGeometry {
    /// `û`, unitaire : direction de la vitesse relative au contact.
    pub arrival: [f64; 3],
    /// `ê = cos phi ê₁ + sin phi ê₂`, unitaire et orthogonal à `û`.
    pub azimuth_axis: [f64; 3],
    /// `n̂ = -sqrt(1 - b²) û + b ê`, unitaire, `|û x n̂| = b`.
    pub normal: [f64; 3],
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// `a - s b`.
fn sub_scaled(a: [f64; 3], s: f64, b: [f64; 3]) -> [f64; 3] {
    [a[0] - s * b[0], a[1] - s * b[1], a[2] - s * b[2]]
}

/// Vecteur unitaire, mis à l'échelle avant la norme (pas de dépassement) ; `None` si nul ou non fini.
fn unit(v: [f64; 3]) -> Option<[f64; 3]> {
    let scale = v.iter().fold(0.0_f64, |m, c| m.max(c.abs()));
    if !(scale > 0.0 && scale.is_finite()) {
        return None;
    }
    let w = v.map(|c| c / scale);
    let n = dot(w, w).sqrt();
    Some(w.map(|c| c / n))
}

/// Un vecteur de la base orthogonal à `u` (déjà unitaire) : `x` moins sa part sur `u`, renormalisé (Gram-Schmidt).
fn orthogonal_to(u: [f64; 3], x: [f64; 3]) -> Option<[f64; 3]> {
    unit(sub_scaled(x, dot(x, u), u))
}

/// `ê₁ = unit(ẑ x û)` ; repli `unit(x̂ - (x̂·û) û)` si `|ẑ x û| < AIM_FALLBACK_CROSS_MIN` (A4). Une seconde passe de
/// Gram-Schmidt ramène `ê₁·û` à l'arrondi.
fn first_axis(u: [f64; 3]) -> Option<[f64; 3]> {
    let z_cross_u = cross([0.0, 0.0, 1.0], u);
    let raw = if dot(z_cross_u, z_cross_u).sqrt() < AIM_FALLBACK_CROSS_MIN {
        orthogonal_to(u, [1.0, 0.0, 0.0])?
    } else {
        unit(z_cross_u)?
    };
    orthogonal_to(u, raw)
}

/// Repère de visée de `direction` (non nulle), du paramètre d'impact `b` dans `[0 ; 1]` et de l'azimut `phi`.
///
/// `None` : direction nulle ou non finie, `b` hors de `[0 ; 1]`, `phi` non fini.
pub fn aim_geometry(
    direction: [f64; 3],
    impact_parameter: f64,
    azimuth_rad: f64,
) -> Option<AimGeometry> {
    if !((0.0..=1.0).contains(&impact_parameter) && azimuth_rad.is_finite()) {
        return None;
    }
    let u = unit(direction)?;
    let e1 = first_axis(u)?;
    let e2 = unit(cross(u, e1))?;
    let (c, s) = (cos(azimuth_rad), sin(azimuth_rad));
    let e = unit([
        c * e1[0] + s * e2[0],
        c * e1[1] + s * e2[1],
        c * e1[2] + s * e2[2],
    ])?;
    let along = -(1.0 - impact_parameter * impact_parameter).sqrt();
    let n = unit([
        along * u[0] + impact_parameter * e[0],
        along * u[1] + impact_parameter * e[1],
        along * u[2] + impact_parameter * e[2],
    ])?;
    Some(AimGeometry {
        arrival: u,
        azimuth_axis: e,
        normal: n,
    })
}

/// Vitesse de libération mutuelle `sqrt(2 mu / (R_T + R_p))`, m/s, `mu = mu_T + mu_p,dyn`.
pub fn mutual_escape_speed_m_per_s(mu_total_m3_per_s2: f64, radius_sum_m: f64) -> f64 {
    (2.0 * mu_total_m3_per_s2 / radius_sum_m).sqrt()
}

fn invalid(reason: &str) -> AimError {
    AimError::Sim(SimError::Invalid(format!("tir visé : {reason}")))
}

/// Contrôle de la requête contre l'état massif (domaine d'A4) : rien n'est lu au-delà de `start` et de `req`.
fn check_request(start: &State, req: &AimRequest) -> Result<(), AimError> {
    let Some(target) = start.bodies.get(req.target) else {
        return Err(invalid("cible hors de l'état massif"));
    };
    let span_s = req.t_impact_tdb_s - start.t_tdb_s;
    if !(span_s > 0.0 && span_s <= AIM_SPAN_MAX_S) {
        return Err(invalid("0 < t_i - t_s <= 1 année julienne exigé"));
    }
    if !(req.impact_speed_m_per_s.is_finite() && req.impact_speed_m_per_s > 0.0) {
        return Err(invalid("vitesse d'impact finie et > 0 exigée"));
    }
    if !(0.0..=AIM_IMPACT_PARAMETER_MAX).contains(&req.impact_parameter) {
        return Err(invalid("paramètre d'impact dans [0 ; 0,9] exigé"));
    }
    let radius_ok = req.projectile_radius_m.is_finite() && req.projectile_radius_m >= 0.0;
    let gm_ok = req.projectile_gm_m3_per_s2.is_finite() && req.projectile_gm_m3_per_s2 >= 0.0;
    if !(radius_ok && gm_ok && target.radius_m + req.projectile_radius_m > 0.0) {
        return Err(invalid(
            "rayon et GM du projectile finis et >= 0, rayon de contact > 0",
        ));
    }
    aim_geometry(req.arrival_direction, req.impact_parameter, req.azimuth_rad)
        .map(|_| ())
        .ok_or_else(|| invalid("direction d'arrivée non nulle et azimut fini exigés"))
}

/// Pas massifs naturels de `start` jusqu'à couvrir `t_end` (limiteur de rencontre actif, comme le monde).
fn massive_polynomials(
    start: &State,
    forces: ForceModel,
    params: &StepParams,
    t_end_tdb_s: f64,
    model: &AimModel,
) -> Result<Vec<StepPolynomial>, SimError> {
    let mut massive = Ias15::new(Ias15Config {
        eps: params.epsilon,
        threads: 1,
        encounter_limiter: true,
    })?;
    massive.set_zonal_field(model.zonal.clone())?;
    massive.set_dissolved_systems(model.dissolved.clone())?;
    massive.reset(start, forces)?;
    let mut polynomials = Vec::new();
    while massive.time_tdb_s() < t_end_tdb_s {
        step_natural(&mut massive)?;
        polynomials.push(massive.step_polynomial().clone());
    }
    Ok(polynomials)
}

/// Propagateur de masses-tests de grille `grid_origin_tdb_s` dont l'anneau porte `polynomials`.
#[allow(clippy::too_many_arguments)] // lot 1f : le modèle de forces propres s'ajoute aux sept entrées d'avant
fn propagator_over(
    start: &State,
    forces: ForceModel,
    primary: Option<usize>,
    params: &StepParams,
    grid_origin_tdb_s: f64,
    set: TestMassSet,
    polynomials: &[StepPolynomial],
    model: &AimModel,
) -> Result<TestMassPropagator, SimError> {
    let mut config = TestMassConfig::new(
        start.bodies.iter().map(|b| b.gm_m3_per_s2).collect(),
        start.bodies.iter().map(|b| b.radius_m).collect(),
        primary,
        forces.solar_1pn,
        StepParams {
            grid_origin_tdb_s,
            ..params.clone()
        },
    );
    if let Some(zonal) = &model.zonal {
        zonal.validate_for(start.bodies.len())?;
    }
    for point in &model.projectile_residuals {
        if point.bodies.is_empty() || point.bodies.iter().any(|&b| b >= start.bodies.len()) {
            return Err(SimError::Invalid(
                "résidu de GM du projectile : corps hors de l'état de départ".into(),
            ));
        }
    }
    config.residual_points = model.projectile_residuals.clone();
    config.zonal = model.zonal.clone();
    config.shapes = model.shapes.clone();
    let mut propagator = TestMassPropagator::new(set, config)?;
    for p in polynomials {
        propagator.push_polynomial(p)?;
    }
    Ok(propagator)
}

/// Une rétropropagation qui ne converge pas est un passage au centre d'un corps (échec de visée), pas une panne.
fn back_propagation_error(e: SimError) -> AimError {
    match e {
        SimError::Integration(_) => AimError::Failed(AimFailure::SingularBackPropagation),
        other => AimError::Sim(other),
    }
}

/// Premier contact de `contacts` jugé contre la cible visée à `t_i`.
fn judge(
    contacts: &[TestMassContact],
    target: usize,
    t_impact_tdb_s: f64,
) -> Result<(), AimFailure> {
    match contacts.first() {
        None => Err(AimFailure::NoContact),
        Some(c) if c.body != target => Err(AimFailure::OtherBodyFirst { body: c.body }),
        Some(c) => {
            let dt_s = c.t_tdb_s - t_impact_tdb_s;
            if dt_s.abs() <= AIM_TIME_TOLERANCE_S {
                Ok(())
            } else {
                Err(AimFailure::OutOfTolerance { dt_s })
            }
        }
    }
}

/// Propriétés de contact du projectile dans le bac à sable : son rayon ; GM nul (masse-test, A4).
fn projectile_props(req: &AimRequest) -> TestMassProps {
    TestMassProps {
        radius_m: req.projectile_radius_m,
        gm_m3_per_s2: 0.0,
    }
}

/// État du projectile au contact élargi : `(r_T + (1 + AIM_CLEARANCE)(R_T + R_p) n̂, v_T + v_imp û)` à `t_i`.
fn launch_state(
    back: &TestMassPropagator,
    req: &AimRequest,
    radius_sum_m: f64,
    model: &AimModel,
) -> Result<([f64; 3], [f64; 3]), AimError> {
    let g = aim_geometry(req.arrival_direction, req.impact_parameter, req.azimuth_rad)
        .ok_or_else(|| invalid("repère de visée"))?;
    let (r_t, v_t) = back.ring().body_state_at(req.t_impact_tdb_s, req.target)?;
    // Cible aplatie : le projectile est posé à `(1 + AIM_CLEARANCE)` fois la distance de contact SUR LA DIRECTION `n̂` (rayon de
    // l'ellipsoïde dans cette direction plus `R_p`), au lieu de la sphère de rayon moyen.
    let contact_m = match model
        .shapes
        .iter()
        .find(|s| s.body == crate::ellipsoid::ShapeBody::Global(req.target))
    {
        Some(shape) => {
            let radius_p_m = req.projectile_radius_m;
            let pole = shape.pole.direction_at(req.t_impact_tdb_s);
            shape.ellipsoid.radius_along(g.normal, pole) + radius_p_m
        }
        None => radius_sum_m,
    };
    let distance_m = (1.0 + AIM_CLEARANCE) * contact_m;
    let x = std::array::from_fn(|k| r_t[k] + distance_m * g.normal[k]);
    let v = std::array::from_fn(|k| v_t[k] + req.impact_speed_m_per_s * g.arrival[k]);
    Ok((x, v))
}

/// État initial `(position, vitesse)` du projectile à `start.t_tdb_s`, dans le repère de `start`, tel que le projectile
/// touche `req.target` à `req.t_impact_tdb_s` à `TOL-24` près (modele-dynamique.md § Tir visé). `primary` : indice du
/// primaire de `start` (centre des coquilles de rencontre ; 1PN si `forces.solar_1pn`) ; `params` : paramètres de pas en
/// vigueur du monde (`dt_max_test_mass_s`, `epsilon`, ...), l'origine de grille est réglée ici.
///
/// Étapes : (1) refus sous la libération mutuelle ; (2) massif de `t_s` à `t_i + AIM_TIME_TOLERANCE_S` ; (3) projectile
/// au contact élargi ; (4) rétropropagation jusqu'à `t_s` ; (5) vérification en marche avant avec détection.
///
/// # Errors
/// `Failed(..)` si la visée n'aboutit pas, `Sim(..)` pour une entrée hors domaine ou un échec numérique.
pub fn aimed_initial_state(
    start: &State,
    forces: ForceModel,
    primary: Option<usize>,
    params: &StepParams,
    req: &AimRequest,
) -> Result<([f64; 3], [f64; 3]), AimError> {
    aimed_initial_state_with(start, forces, primary, params, req, &AimModel::default())
}

/// Comme [`aimed_initial_state`], avec les forces propres des planètes aplaties et de leurs systèmes (`model`, lot 1f).
///
/// # Errors
/// Celles de [`aimed_initial_state`] ; un champ zonal dont un indice sort de `start` est une erreur d'entrée.
pub fn aimed_initial_state_with(
    start: &State,
    forces: ForceModel,
    primary: Option<usize>,
    params: &StepParams,
    req: &AimRequest,
    model: &AimModel,
) -> Result<([f64; 3], [f64; 3]), AimError> {
    check_request(start, req)?;
    let target = &start.bodies[req.target];
    let radius_sum_m = target.radius_m + req.projectile_radius_m;
    let mu_total = target.gm_m3_per_s2 + req.projectile_gm_m3_per_s2;
    if req.impact_speed_m_per_s < mutual_escape_speed_m_per_s(mu_total, radius_sum_m) {
        return Err(AimError::Failed(AimFailure::BelowMutualEscapeSpeed));
    }
    let t_end_s = req.t_impact_tdb_s + AIM_TIME_TOLERANCE_S;
    let polynomials = massive_polynomials(start, forces, params, t_end_s, model)?;
    let props = projectile_props(req);

    let mut back = propagator_over(
        start,
        forces,
        primary,
        params,
        req.t_impact_tdb_s,
        TestMassSet::empty(),
        &polynomials,
        model,
    )?;
    let (x_i, v_i) = launch_state(&back, req, radius_sum_m, model)?;
    back.add_particle_with(req.t_impact_tdb_s, x_i, v_i, props)?;
    if let Some(c) = back.contacts().first() {
        return Err(AimError::Failed(AimFailure::OtherBodyFirst {
            body: c.body,
        }));
    }
    back.propagate_back_to(start.t_tdb_s)
        .map_err(back_propagation_error)?;
    let (x_s, v_s) = back.validated_state(0);

    let set = TestMassSet::from_states_with_props(&[x_s], &[v_s], &[props])?;
    let mut forward = propagator_over(
        start,
        forces,
        primary,
        params,
        start.t_tdb_s,
        set,
        &polynomials,
        model,
    )?;
    forward.propagate_exact_to(t_end_s)?;
    judge(&forward.contacts(), req.target, req.t_impact_tdb_s).map_err(AimError::Failed)?;
    Ok((x_s, v_s))
}
