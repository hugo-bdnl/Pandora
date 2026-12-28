//! Règle P-B des masses-tests (ADR-0029 § 5 remplacé par l'amendement 2, D118, D119 ; lunes-et-aplatissement.md § 5) :
//! PROTOTYPE du banc B0.
//!
//! **Champ vu : raccord C² seul.** La force ne dépend que de la position de la masse-test, nœud par nœud, jamais d'un choix
//! par sous-pas. Au nœud `n`, `d = |x_n - r_B(t_n)|` et `w(d)` est le poids quintique `1 - s^3 (10 - 15 s + 6 s^2)`,
//! `s = (d - R_PB) / (0,25 R_PB)` ([`blend_weight`]) : 1 sous `R_PB`, 0 au-delà de `R_out = 1,25 R_PB`. La force est
//! `a = a_E1.1 + w (a_membres + a_Z - a_B)` (`force_with_members`) : `a_E1.1` contient le point barycentre `a_B` ; `a_membres`
//! est l'attraction de la planète effective et des lunes, positions lues sur l'anneau annexe du sous-système (`fill_node`) ;
//! `a_Z` est le zonal J2, J4 de la planète seule, avec le pôle du début du sous-pas (`fill_poles`). À `w = 1` le barycentre
//! est retiré de la somme et les membres entrent dans l'ordre d'un bloc (mêmes corps, même ordre). Le 1PN solaire s'ajoute
//! ensuite. Poids calculés à chaque nœud par `weights` : aucun état par masse-test, résultat indépendant du nombre de fils
//! (D2, D4). Où le poids est nul à tous les nœuds, ou sans `PbConfig`, la force est celle d'E1.1, bit à bit.
//!
//! **Pas intérieur `dt_in` (D118).** `retention` choisit, en début de sous-pas, les systèmes retenus : ceux dont la plus petite
//! distance atteignable en ligne droite pendant le pas candidat (`d_min = max(d - |v - v_B| delta, d_plancher)`, plancher
//! `0,1 R_H`) est sous `R_out`. Le plafond de pas `dt_in(d)` ([`PbSystem::inner_step_cap_s`]) est le terme de paire de D61
//! évalué à cette distance (orbites osculatrices des lunes, [`MemberOrbit`], figées avec `dt_max`), arrondi à la puissance
//! de deux de jours inférieure ou égale, et itéré jusqu'au point fixe (au plus 16 tours, avec anticipation : le pas candidat
//! décroît, donc `d_min` aussi). Le pas reste inférieur ou égal à `dt_max` : la grille d'ADR-0009 ne change pas.
//! `PbConfig.inner_cap_scale` ne sert qu'au rejeu de `TOL-53` (facteur un quart).
//!
//! **Limiteur de rencontre des membres retenus.** Dans un système retenu, les membres (planète effective et lunes, avec leur
//! GM et leur rayon) remplacent le barycentre comme candidats du limiteur (`member_encounter_limit_s`) ; le barycentre d'un
//! système retenu est écarté par le masque `skip` de [`Retention`].
//!
//! **Piste (b), désactivée (D119).** `PbConfig.quadrupole_far` (faux par défaut) ajoute au-delà de `R_PB` le quadripôle moyen du
//! système (tenseur `M` et `Q_tot`, `quadrupole_moments`, lunes repliées comprises), raccordé par `w_far` de portée `R_far`
//! (lunes-et-aplatissement.md § 5.3). Mesurée, non retenue : environ 30 fois plus précise, mais B0-5 à ×1,19 à ×1,24, au-dessus
//! de D111. Sans elle, l'erreur de modèle du barycentre seul au-delà de `R_PB` (borne `a_lim (R_PB/d)^4`, `TOL-72`) est
//! publiée dans precision-annoncee.md § 8.
//!
//! Écarts restants du prototype (consignés au rapport B0, à lever avant le code de production, lot 1d) :
//! - la détection de contact EF-24 voit le barycentre retenu comme écarté mais n'ajoute ni la planète ni les lunes aux
//!   candidats de contact près d'un système retenu ;
//! - les `member_orbits` (donc `dt_in` et le limiteur) ne sont pas recalculées après un événement, et `R_PB` reste constant ;
//! - pas de J2 pour une planète de système dissous ;
//! - l'amendement d'ADR-0009 (ligne « Champ vu par une masse-test ») reste à faire.

use crate::det_math;
use crate::forces::solar_post_newtonian_on_test_mass;
use crate::iau_pole::IauPole;
use crate::state::SimError;
use crate::subsystem::terms::zonal_acceleration;

use super::dt_max::{
    DT_MAX_ERROR_EXPONENT, DT_MAX_PAIR_REFERENCE_XI_M, DT_MAX_PERIOD_DIVISOR, pericentre_factor,
};
use super::encounter::step_limit_s;
use super::particle::{NodeTable, ParticleState, StepContext};
use super::ring::{PolynomialRing, eval_body_position_q, eval_body_q};

/// Nombre maximal de systèmes (largeur du masque).
pub const MAX_PB_SYSTEMS: usize = 8;
/// Plafond de corps massifs du global tant qu'un système est vivant.
pub const MAX_PB_BODIES: usize = 64;

/// Orbite d'un membre (lune) autour de la planète effective : constantes figées avec `dt_max` (lunes-et-aplatissement.md
/// § 5.1, D118), pour le plafond de pas intérieur et le limiteur de rencontre des membres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MemberOrbit {
    /// Demi-grand axe osculateur, m (fonction `osc` de D61 sur le couple planète effective - lune).
    pub a_m: f64,
    /// Excentricité osculatrice.
    pub eccentricity: f64,
    /// Période osculatrice, s ; NaN ou nulle : lune non liée, sautée par le plafond.
    pub period_s: f64,
    /// Rayon du membre, m (0 : inconnu).
    pub radius_m: f64,
}

/// Un système vu par les masses-tests.
#[derive(Debug, Clone, PartialEq)]
pub struct PbSystem {
    /// Indice du barycentre dans les corps massifs de l'anneau.
    pub barycentre: usize,
    /// Rayon de bascule `R_PB`, m (constante, lunes-et-aplatissement.md § 5.1).
    pub r_pb_m: f64,
    /// GM des membres, planète effective en tête.
    pub member_gm_m3_per_s2: Vec<f64>,
    /// Résidu `δ_B = GM_B^glob - μ_S`, m^3/s^2 (lunes-et-aplatissement.md § 4.2, lot 4b ; peut être négatif) : le global donne au
    /// barycentre le GM système de DE440 `GM_B^glob`, `a_B` l'utilise, et `a_membres` inclut un point de GM `δ_B` en `r_B`, de sorte
    /// que `a_membres + a_Z - a_B` ne dépend pas de `δ_B` et que le raccord reste continu. 0 : sans résidu, bit à bit comme avant.
    pub residual_gm_m3_per_s2: f64,
    /// GM de la planète seule (zonal).
    pub mu_planet_alone_m3_per_s2: f64,
    pub r_ref_m: f64,
    /// J2 et J4 vus par une masse-test (sans `Delta J_n` des repliées).
    pub j2: f64,
    pub j4: f64,
    pub pole: IauPole,
    /// Orbites des membres, dans l'ordre de `member_gm_m3_per_s2` (la planète effective en tête : entrée ignorée).
    /// Vide : pas de plafond de pas intérieur ni de limiteur de rencontre des membres.
    pub member_orbits: Vec<MemberOrbit>,
    /// Plancher de distance du plafond de pas `0,1 R_H`, m (en deçà, le limiteur de rencontre fixe le pas).
    pub d_floor_m: f64,
    /// Quadripôle des lunes repliées `sum 1/2 mu_f a_f^2`, m^5 s^-2 (piste (b), axe : le pôle de la planète).
    pub folded_quadrupole_m5_per_s2: f64,
    /// `R_far = (3 Q_tot / 1e-15)^(1/4)`, m : portée du quadripôle moyen de la piste (b), figée à T0.
    pub r_far_m: f64,
}

/// Rapport de la couronne du raccord (`R_out = 1,25 R_PB`, lunes-et-aplatissement.md § 5.1).
pub const BLEND_RATIO: f64 = 1.25;

/// Poids quintique C2 : 1 sous `r_in`, 0 au-delà de `1,25 r_in`, `1 - s^3 (10 - 15 s + 6 s^2)` entre les deux.
pub fn blend_weight(d_m: f64, r_in_m: f64) -> f64 {
    let s = (d_m - r_in_m) / ((BLEND_RATIO - 1.0) * r_in_m);
    if s <= 0.0 {
        1.0
    } else if s >= 1.0 {
        0.0
    } else {
        1.0 - s * s * s * (10.0 - 15.0 * s + 6.0 * s * s)
    }
}

impl PbSystem {
    /// Rayon extérieur de la couronne `1,25 R_PB`, m.
    pub fn r_out_m(&self) -> f64 {
        BLEND_RATIO * self.r_pb_m
    }

    /// Plafond de pas intérieur (D118), s : terme de paire de D61 évalué à la distance réelle `d` au barycentre,
    /// `min_m P_m/2,7 F(e_m) (xi_0/xi_m(d))^(1/8,5)`, `xi_m(d) = mu_P mu_m/(mu_P+mu_m)^2 a_m (a_m/d)^4`. Infini sans orbites. Le niveau dyadique
    /// est choisi par l'appelant (`choose_level` : plus grande puissance de deux de `dt_max` inférieure ou égale).
    pub fn inner_step_cap_s(&self, d_m: f64) -> f64 {
        let mu_p = self.member_gm_m3_per_s2[0];
        let ratio4 = |a: f64| {
            let q = a / d_m;
            let q2 = q * q;
            q2 * q2
        };
        let mut cap = f64::INFINITY;
        for (m, orbit) in self.member_orbits.iter().enumerate().skip(1) {
            if orbit.period_s.is_nan() || orbit.period_s <= 0.0 {
                continue; // non liée (NaN comprise)
            }
            let mu_m = self.member_gm_m3_per_s2[m];
            let pair = mu_p * mu_m / ((mu_p + mu_m) * (mu_p + mu_m));
            let xi = pair * orbit.a_m * ratio4(orbit.a_m);
            let step = orbit.period_s / DT_MAX_PERIOD_DIVISOR
                * pericentre_factor(orbit.eccentricity)
                * det_math::pow(DT_MAX_PAIR_REFERENCE_XI_M / xi, 1.0 / DT_MAX_ERROR_EXPONENT);
            cap = cap.min(step); // `min` ignore un NaN
        }
        cap
    }
}

/// Configuration P-B du propagateur.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PbConfig {
    pub systems: Vec<PbSystem>,
    /// Facteur appliqué au plafond de pas intérieur (référence de `TOL-53` : un quart). `None` : 1.
    pub inner_cap_scale: Option<f64>,
    /// Piste (b) (§ 5.3, option d'essai désactivée par défaut) : quadripôle moyen du système au-delà de `R_PB`.
    pub quadrupole_far: bool,
}

impl PbConfig {
    /// Nombre de membres de chaque système (tailles des anneaux annexes).
    pub fn member_counts(&self) -> Vec<usize> {
        self.systems
            .iter()
            .map(|s| s.member_gm_m3_per_s2.len())
            .collect()
    }

    /// Nombre total de membres.
    pub fn total_members(&self) -> usize {
        self.systems
            .iter()
            .map(|s| s.member_gm_m3_per_s2.len())
            .sum()
    }

    /// Contrôle de cohérence.
    ///
    /// # Errors
    /// Trop de systèmes, valeurs invalides, indice de barycentre hors de `bodies`.
    pub fn validate(&self, bodies: usize) -> Result<(), SimError> {
        if self.systems.len() > MAX_PB_SYSTEMS || bodies > MAX_PB_BODIES {
            return Err(SimError::Invalid(
                "P-B : au plus 8 systèmes et 64 corps massifs".into(),
            ));
        }
        for s in &self.systems {
            let ok = s.barycentre < bodies
                && s.r_pb_m.is_finite()
                && s.r_pb_m > 0.0
                && s.member_gm_m3_per_s2.len() >= 2
                && s.member_gm_m3_per_s2
                    .iter()
                    .all(|g| g.is_finite() && *g >= 0.0);
            if !ok {
                return Err(SimError::Invalid("P-B : système invalide".into()));
            }
        }
        Ok(())
    }
}

/// Vrai si le corps `j` est marqué dans le masque `mask` (bit `j`). Un indice ≥ 64 n'est jamais marqué : une région sans
/// règle P-B peut compter plus de 64 corps (le décalage déborderait).
#[inline]
pub(super) fn is_skipped(mask: u64, j: usize) -> bool {
    j < 64 && (mask >> j) & 1 == 1
}

/// Borne de la vitesse de tout barycentre de système dans le repère de l'anneau, m/s. Source : NASA Planetary Fact Sheet,
/// Mercury (https://nssdc.gsfc.nasa.gov/planetary/factsheet/mercuryfact.html, page du 11 janvier 2024, consultée le
/// 2026-11-25), « Max. orbital velocity » = 58,97 km/s ; c'est la plus grande vitesse orbitale des planètes, atteinte au
/// périhélie. Vitesse héliocentrique ; le mouvement du Soleil dans le repère de l'anneau est négligeable devant la marge : 1e5 m/s laisse un facteur
/// 1,7 sur 58,97 km/s. Ne sert qu'au préfiltre (résultat inchangé : borne trop large = test exact plus souvent).
const V_B_BOUND_M_PER_S: f64 = 1.0e5;

/// Systèmes retenus au début d'un sous-pas et plafond de pas intérieur (D118, lunes-et-aplatissement.md § 5.1).
#[derive(Debug, Clone, Copy)]
pub(super) struct Retention {
    /// Bit `s` : le système `s` est retenu (ses membres sont candidats du limiteur).
    pub mask: u32,
    /// Bit `j` : le corps massif `j` est le barycentre d'un système retenu (il ne compte pas pour le limiteur).
    pub skip: u64,
    /// Plafond de pas `dt_in`, s (infini si aucun système n'est retenu).
    pub dt_in_s: f64,
}

/// Boucle de rétention de `dt_in` : pour un pas candidat `delta`, `d_min = max(d - |v - v_B| delta, d_plancher)`, systèmes
/// retenus si `d_min <= R_out`, `c = min(delta, D_m(d_min))`, `delta <- floor(c)` jusqu'au point fixe (au plus 16 tours).
///
/// # Errors
/// Jamais ; le `Result` laisse la place à une lecture d'anneau.
pub(super) fn retention(
    ctx: &StepContext,
    entry: &super::ring::RingEntry,
    h: f64,
    p: &ParticleState,
) -> Retention {
    let none = Retention {
        mask: 0,
        skip: 0,
        dt_in_s: f64::INFINITY,
    };
    let Some(pb) = ctx.pb else {
        return none;
    };
    // (distance, vitesse relative) des systèmes que le préfiltre garde.
    let mut near: [(f64, f64); MAX_PB_SYSTEMS] = [(f64::INFINITY, 0.0); MAX_PB_SYSTEMS];
    let mut any = false;
    let p_speed = (p.v[0] * p.v[0] + p.v[1] * p.v[1] + p.v[2] * p.v[2]).sqrt();
    for (s, sys) in pb.systems.iter().enumerate() {
        if sys.member_orbits.is_empty() {
            continue;
        }
        let b = eval_body_position_q(entry, h, sys.barycentre);
        let (dx, dy, dz) = (p.x[0] - b[0], p.x[1] - b[1], p.x[2] - b[2]);
        let d = (dx * dx + dy * dy + dz * dz).sqrt();
        // Premier test, sans vitesse du barycentre : `|v - v_B| <= |v_p| + |v_B| <= |v_p| + V_B_BOUND`, donc ce test n'écarte
        // que des systèmes que le test exact écarte aussi.
        if d > sys.r_out_m() + (p_speed + V_B_BOUND_M_PER_S) * ctx.dt_max_s {
            continue;
        }
        let bv = eval_body_q(entry, h, sys.barycentre).1;
        let w: [f64; 3] = std::array::from_fn(|c| p.v[c] - bv[c]);
        let speed = (w[0] * w[0] + w[1] * w[1] + w[2] * w[2]).sqrt();
        // Test exact à la vitesse relative réelle : hors de la couronne même en la traversant à pleine vitesse pendant
        // `dt_max`, le système n'est pas retenu.
        if d > sys.r_out_m() + speed * ctx.dt_max_s {
            continue;
        }
        near[s] = (d, speed);
        any = true;
    }
    if !any {
        return none;
    }
    let scale = pb.inner_cap_scale.unwrap_or(1.0);
    let mut delta = ctx.dt_max_s;
    let mut mask = 0_u32;
    for _ in 0..16 {
        let mut cap = delta;
        mask = 0;
        for (s, sys) in pb.systems.iter().enumerate() {
            let (d, speed) = near[s];
            if !d.is_finite() {
                continue;
            }
            let d_min = (d - speed * delta).max(sys.d_floor_m);
            if d_min <= sys.r_out_m() {
                mask |= 1 << s;
                cap = cap.min(sys.inner_step_cap_s(d_min) * scale);
            }
        }
        let floored = super::dt_max::floor_power_of_two_days(cap);
        if floored >= delta {
            break;
        }
        delta = floored;
    }
    if mask == 0 {
        return none;
    }
    let skip = pb
        .systems
        .iter()
        .enumerate()
        .filter(|(s, _)| (mask >> s) & 1 == 1)
        .fold(0_u64, |acc, (_, sys)| acc | (1 << sys.barycentre));
    Retention {
        mask,
        skip,
        dt_in_s: delta,
    }
}

/// Limiteur de rencontre des membres des systèmes retenus (`eta (d - R) / v`, tous candidats avec leur GM et leur rayon,
/// planète effective comprise), au début du sous-pas `t_rel_s`.
///
/// # Errors
/// Anneau annexe ne couvrant pas `t_rel_s`.
pub(super) fn member_encounter_limit_s(
    ctx: &StepContext,
    retained: u32,
    entry: &super::ring::RingEntry,
    h: f64,
    p: &ParticleState,
    t_rel_s: f64,
) -> Result<f64, SimError> {
    let Some(pb) = ctx.pb else {
        return Ok(f64::INFINITY);
    };
    let mut limit = f64::INFINITY;
    for (s, sys) in pb.systems.iter().enumerate() {
        if (retained >> s) & 1 == 0 {
            continue;
        }
        let (b, bv) = eval_body_q(entry, h, sys.barycentre);
        let ring = ctx
            .ring
            .attached(s)
            .ok_or_else(|| SimError::Invalid("P-B : anneau annexe absent".into()))?;
        let index = ring.index_at_rel(t_rel_s, ctx.grid_origin_tdb_s)?;
        let sub = ring
            .entry(index)
            .ok_or_else(|| SimError::Invalid("P-B : entrée annexe absente".into()))?;
        let hs = PolynomialRing::h_in(sub, t_rel_s, ctx.grid_origin_tdb_s);
        for (m, orbit) in sys.member_orbits.iter().enumerate() {
            let (rho, drho) = eval_body_q(sub, hs, m);
            let pos: [f64; 3] = std::array::from_fn(|c| b[c] + rho[c]);
            let vel: [f64; 3] = std::array::from_fn(|c| bv[c] + drho[c]);
            let rel: [f64; 3] = std::array::from_fn(|c| p.x[c] - pos[c]);
            let d = (rel[0] * rel[0] + rel[1] * rel[1] + rel[2] * rel[2]).sqrt();
            let w: [f64; 3] = std::array::from_fn(|c| p.v[c] - vel[c]);
            let speed = (w[0] * w[0] + w[1] * w[1] + w[2] * w[2]).sqrt();
            limit = limit.min(step_limit_s(d, orbit.radius_m, speed, ctx.limiter_eta));
        }
    }
    Ok(limit)
}

/// Positions absolues des membres (barycentre + `rho`) au nœud `n`, lues sur les anneaux annexes au temps `t_node_rel_s`
/// (relatif à `t_g`). Appelé par `fill_table` après les positions du global du même nœud.
pub(super) fn fill_node(
    ctx: &StepContext,
    table: &mut NodeTable,
    n: usize,
    t_node_rel_s: f64,
) -> Result<(), SimError> {
    let Some(pb) = ctx.pb else {
        return Ok(());
    };
    let bodies = ctx.gm_m3_per_s2.len();
    let total = pb.total_members();
    let mut offset = 0;
    for (s, sys) in pb.systems.iter().enumerate() {
        let ring = ctx
            .ring
            .attached(s)
            .ok_or_else(|| SimError::Invalid("P-B : anneau annexe absent".into()))?;
        let index = ring.index_at_rel(t_node_rel_s, ctx.grid_origin_tdb_s)?;
        let entry = ring
            .entry(index)
            .ok_or_else(|| SimError::Invalid("P-B : entrée annexe absente".into()))?;
        let h = PolynomialRing::h_in(entry, t_node_rel_s, ctx.grid_origin_tdb_s);
        let b_base = (n * bodies + sys.barycentre) * 3;
        let b = [
            table.pos[b_base],
            table.pos[b_base + 1],
            table.pos[b_base + 2],
        ];
        for m in 0..sys.member_gm_m3_per_s2.len() {
            let rho = eval_body_position_q(entry, h, m);
            let base = (n * total + offset + m) * 3;
            for c in 0..3 {
                table.members[base + c] = b[c] + rho[c];
            }
        }
        offset += sys.member_gm_m3_per_s2.len();
    }
    Ok(())
}

/// Pôles des systèmes au début du sous-pas (évalués une fois, lunes-et-aplatissement.md § 3.7) et, avec la piste (b), tenseur
/// quadripolaire moyen `M` et `Q_tot` de chaque système (§ 5.3), tenus pendant le sous-pas.
///
/// # Errors
/// Anneau annexe ne couvrant pas `t_start_rel_s` (piste (b) seulement).
pub(super) fn fill_poles(
    ctx: &StepContext,
    table: &mut NodeTable,
    t_start_rel_s: f64,
) -> Result<(), SimError> {
    let Some(pb) = ctx.pb else {
        return Ok(());
    };
    for (s, sys) in pb.systems.iter().enumerate() {
        table.poles[s] = sys.pole.direction_at(ctx.grid_origin_tdb_s + t_start_rel_s);
        if pb.quadrupole_far {
            table.quad[s] = quadrupole_tensor(ctx, s, sys, table.poles[s], t_start_rel_s)?;
        }
    }
    Ok(())
}

/// Tenseur de la piste (b) du système `s` à `t_rel_s` : états des membres lus sur l'anneau annexe.
fn quadrupole_tensor(
    ctx: &StepContext,
    s: usize,
    sys: &PbSystem,
    pole: [f64; 3],
    t_rel_s: f64,
) -> Result<[f64; 7], SimError> {
    let ring = ctx
        .ring
        .attached(s)
        .ok_or_else(|| SimError::Invalid("P-B : anneau annexe absent".into()))?;
    let index = ring.index_at_rel(t_rel_s, ctx.grid_origin_tdb_s)?;
    let entry = ring
        .entry(index)
        .ok_or_else(|| SimError::Invalid("P-B : entrée annexe absente".into()))?;
    let h = PolynomialRing::h_in(entry, t_rel_s, ctx.grid_origin_tdb_s);
    let states: Vec<([f64; 3], [f64; 3])> = (0..sys.member_gm_m3_per_s2.len())
        .map(|m| eval_body_q(entry, h, m))
        .collect();
    let rho: Vec<[f64; 3]> = states.iter().map(|s| s.0).collect();
    let drho: Vec<[f64; 3]> = states.iter().map(|s| s.1).collect();
    Ok(quadrupole_moments(sys, pole, &rho, &drho))
}

/// `[M00, M01, M02, M11, M12, M22, Q_tot]` du système (§ 5.3) à partir des états `rho`, `drho` des membres relatifs au
/// barycentre : planète (`mu_P J2 R_ref^2`, pôle), lunes liées (`1/2 mu_red a^2`, normale de l'orbite osculatrice), lunes
/// repliées (`1/2 mu_f a_f^2`, pôle).
pub fn quadrupole_moments(
    sys: &PbSystem,
    pole: [f64; 3],
    rho: &[[f64; 3]],
    drho: &[[f64; 3]],
) -> [f64; 7] {
    let mut t = [0.0_f64; 7];
    let mut add = |q: f64, k: [f64; 3]| {
        t[0] += q * k[0] * k[0];
        t[1] += q * k[0] * k[1];
        t[2] += q * k[0] * k[2];
        t[3] += q * k[1] * k[1];
        t[4] += q * k[1] * k[2];
        t[5] += q * k[2] * k[2];
        t[6] += q;
    };
    add(
        sys.mu_planet_alone_m3_per_s2 * sys.j2 * sys.r_ref_m * sys.r_ref_m,
        pole,
    );
    add(sys.folded_quadrupole_m5_per_s2, pole);
    let mu_p = sys.member_gm_m3_per_s2[0];
    for m in 1..sys.member_gm_m3_per_s2.len() {
        let r: [f64; 3] = std::array::from_fn(|c| rho[m][c] - rho[0][c]);
        let v: [f64; 3] = std::array::from_fn(|c| drho[m][c] - drho[0][c]);
        let mu_m = sys.member_gm_m3_per_s2[m];
        let d = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt();
        let energy = 0.5 * (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]) - (mu_p + mu_m) / d;
        if energy.is_nan() || energy >= 0.0 {
            continue; // non liée : aucun terme
        }
        let a = -(mu_p + mu_m) / (2.0 * energy);
        let hv = [
            r[1] * v[2] - r[2] * v[1],
            r[2] * v[0] - r[0] * v[2],
            r[0] * v[1] - r[1] * v[0],
        ];
        let hn = (hv[0] * hv[0] + hv[1] * hv[1] + hv[2] * hv[2]).sqrt();
        if hn > 0.0 {
            add(
                0.5 * (mu_p * mu_m / (mu_p + mu_m)) * a * a,
                [hv[0] / hn, hv[1] / hn, hv[2] / hn],
            );
        }
    }
    t
}

/// Poids du raccord C2 de chaque système au nœud `n` (position `x`) : `w` (membres) et `w_far` (quadripôle moyen).
pub(super) struct Weights {
    pub w: [f64; MAX_PB_SYSTEMS],
    pub w_far: [f64; MAX_PB_SYSTEMS],
    /// Bit `j` : le barycentre `j` d'un système à `w = 1` ne compte pas dans la somme.
    pub skip: u64,
}

/// Vrai si `|x - center|^2 < reach^2` (le test complet : `d2 = dx^2 + dy^2 + dz^2`, arrondi à chaque opération), décidé par un seul axe
/// quand c'est possible (D102). `|dx| >= reach` entraîne `d2 >= reach * reach` (`fl(dx * dx) >= fl(reach * reach)` par monotonie de
/// l'arrondi, et ajouter des termes positifs ne diminue pas la somme arrondie) : le test complet est faux, sans `dy`, `dz` ni la
/// somme. Pour un `dy` ou un `dz` NaN le test complet est faux aussi (comparaison avec un NaN) : même issue dans tous les cas. Un
/// `dx` NaN ne rejette rien (comparaison fausse) et suit le test complet.
#[inline]
fn within_reach(x: [f64; 3], center: &[f64], reach: f64) -> bool {
    let dx = x[0] - center[0];
    if dx.abs() >= reach {
        return false;
    }
    let (dy, dz) = (x[1] - center[1], x[2] - center[2]);
    dx * dx + dy * dy + dz * dz < reach * reach
}

/// Poids des systèmes au nœud `n`. `None` quand aucun système n'a de poids : la force est alors celle d'E1.1, bit à bit.
pub(super) fn weights(
    ctx: &StepContext,
    table: &NodeTable,
    n: usize,
    x: [f64; 3],
) -> Option<Weights> {
    let pb = ctx.pb?;
    let bodies = ctx.gm_m3_per_s2.len();
    let base = n * bodies * 3;
    // Rejet rapide (cas du jeu d'E1.1 presque partout) : aucun système à portée du raccord ni de (b).
    let mut near = false;
    for sys in &pb.systems {
        let at = base + sys.barycentre * 3;
        let reach = if pb.quadrupole_far {
            sys.r_out_m().max(BLEND_RATIO * sys.r_far_m)
        } else {
            sys.r_out_m()
        };
        if within_reach(x, &table.pos[at..at + 3], reach) {
            near = true;
            break;
        }
    }
    if !near {
        return None;
    }
    let mut out = Weights {
        w: [0.0; MAX_PB_SYSTEMS],
        w_far: [0.0; MAX_PB_SYSTEMS],
        skip: 0,
    };
    let mut any = false;
    for (s, sys) in pb.systems.iter().enumerate() {
        let at = base + sys.barycentre * 3;
        let (dx, dy, dz) = (
            x[0] - table.pos[at],
            x[1] - table.pos[at + 1],
            x[2] - table.pos[at + 2],
        );
        let d = (dx * dx + dy * dy + dz * dz).sqrt();
        if d < sys.r_out_m() {
            out.w[s] = blend_weight(d, sys.r_pb_m);
            if out.w[s] >= 1.0 {
                out.skip |= 1 << sys.barycentre;
            }
        }
        if pb.quadrupole_far {
            out.w_far[s] = blend_weight(d, sys.r_far_m);
        }
        any = any || out.w[s] > 0.0 || out.w_far[s] > 0.0;
    }
    any.then_some(out)
}

/// Quadripôle moyen de la piste (b) moins le monopôle : `a_{B,Q} - a_B` au point `r` (relatif au barycentre).
fn quadrupole_delta(m: &[f64; 7], r: [f64; 3]) -> [f64; 3] {
    let mr = [
        m[0] * r[0] + m[1] * r[1] + m[2] * r[2],
        m[1] * r[0] + m[3] * r[1] + m[4] * r[2],
        m[2] * r[0] + m[4] * r[1] + m[5] * r[2],
    ];
    let r2 = r[0] * r[0] + r[1] * r[1] + r[2] * r[2];
    let rn = r2.sqrt();
    let r5 = r2 * r2 * rn;
    let r7 = r5 * r2;
    let rmr = r[0] * mr[0] + r[1] * mr[1] + r[2] * mr[2];
    let k = 15.0 * rmr / (2.0 * r7) - 3.0 * m[6] / (2.0 * r5);
    std::array::from_fn(|c| -3.0 / r5 * mr[c] + k * r[c])
}

/// Accélération (b) du quadripôle moyen au nœud `n`, par système (diagnostic du contrôle de TOL-72) : `a_{B,Q} - a_B`.
pub fn quadrupole_acceleration_delta(m: &[f64; 7], r: [f64; 3]) -> [f64; 3] {
    quadrupole_delta(m, r)
}

/// Accélération d'une masse-test dans la zone d'un raccord (§ 5.1, § 5.2, § 5.3) : somme de E1.1 sans les barycentres à
/// `w = 1`, puis pour chaque système la correction `dq + w (a_membres + a_Z - a_B - dq)` avec `dq = w_far (a_BQ - a_B)` (le
/// monopôle `a_B` est déjà dans la somme sauf à `w = 1`), enfin le 1PN solaire.
pub(super) fn force_with_members(
    ctx: &StepContext,
    table: &NodeTable,
    n: usize,
    x: [f64; 3],
    v: [f64; 3],
    wts: &Weights,
) -> [f64; 3] {
    let bodies = ctx.gm_m3_per_s2.len();
    let base = n * bodies * 3;
    let (mut ax, mut ay, mut az) = (0.0, 0.0, 0.0);
    for j in 0..bodies {
        if is_skipped(wts.skip, j) {
            continue;
        }
        let p = &table.pos[base + 3 * j..base + 3 * j + 3];
        let (dx, dy, dz) = (p[0] - x[0], p[1] - x[1], p[2] - x[2]);
        let r2 = dx * dx + dy * dy + dz * dz;
        let s = 1.0 / (r2 * r2.sqrt());
        let f = ctx.gm_m3_per_s2[j] * s;
        ax += f * dx;
        ay += f * dy;
        az += f * dz;
    }
    let pb = ctx.pb.map(|p| p.systems.as_slice()).unwrap_or_default();
    let total = ctx.pb.map_or(0, PbConfig::total_members);
    let mut offset = 0;
    let mut a_zonal = [0.0_f64; 3];
    let mut a_part = [0.0_f64; 3];
    for (s, sys) in pb.iter().enumerate() {
        let members = sys.member_gm_m3_per_s2.len();
        let (w, wf) = (wts.w[s], wts.w_far[s]);
        if w >= 1.0 {
            // Membres et zonal en pleine force : somme dans l'ordre d'un bloc (mêmes corps, même ordre).
            for m in 0..members {
                let at = (n * total + offset + m) * 3;
                let p = &table.members[at..at + 3];
                let (dx, dy, dz) = (p[0] - x[0], p[1] - x[1], p[2] - x[2]);
                let r2 = dx * dx + dy * dy + dz * dz;
                let sv = 1.0 / (r2 * r2.sqrt());
                let f = sys.member_gm_m3_per_s2[m] * sv;
                ax += f * dx;
                ay += f * dy;
                az += f * dz;
            }
            if sys.residual_gm_m3_per_s2 != 0.0 {
                // `δ_B` : point de GM `δ_B` en `r_B`, après les membres (§ 4.2 règle 4).
                let at_b = (n * bodies + sys.barycentre) * 3;
                let p = &table.pos[at_b..at_b + 3];
                let (dx, dy, dz) = (p[0] - x[0], p[1] - x[1], p[2] - x[2]);
                let r2 = dx * dx + dy * dy + dz * dz;
                let f = sys.residual_gm_m3_per_s2 / (r2 * r2.sqrt());
                ax += f * dx;
                ay += f * dy;
                az += f * dz;
            }
            let at = (n * total + offset) * 3;
            let planet = &table.members[at..at + 3];
            let z = zonal_acceleration(
                [x[0] - planet[0], x[1] - planet[1], x[2] - planet[2]],
                table.poles[s],
                sys.mu_planet_alone_m3_per_s2,
                sys.r_ref_m,
                sys.j2,
                sys.j4,
            );
            for c in 0..3 {
                a_zonal[c] += z[c];
            }
        } else if w > 0.0 || wf > 0.0 {
            // Couronne ou quadripôle moyen : le monopôle `a_B` est dans la somme ; on y ajoute la correction.
            let at_b = (n * bodies + sys.barycentre) * 3;
            let pb_pos = &table.pos[at_b..at_b + 3];
            let r: [f64; 3] = std::array::from_fn(|c| x[c] - pb_pos[c]);
            let mut dq = [0.0_f64; 3];
            if wf > 0.0 {
                let q = quadrupole_delta(&table.quad[s], r);
                dq = std::array::from_fn(|c| wf * q[c]);
            }
            let mut corr = dq;
            if w > 0.0 {
                let mu_b = ctx.gm_m3_per_s2[sys.barycentre];
                let r2 = r[0] * r[0] + r[1] * r[1] + r[2] * r[2];
                let kb = mu_b / (r2 * r2.sqrt());
                let mut mem = [0.0_f64; 3];
                for m in 0..members {
                    let at = (n * total + offset + m) * 3;
                    let p = &table.members[at..at + 3];
                    let (dx, dy, dz) = (p[0] - x[0], p[1] - x[1], p[2] - x[2]);
                    let r2m = dx * dx + dy * dy + dz * dz;
                    let f = sys.member_gm_m3_per_s2[m] / (r2m * r2m.sqrt());
                    mem[0] += f * dx;
                    mem[1] += f * dy;
                    mem[2] += f * dz;
                }
                if sys.residual_gm_m3_per_s2 != 0.0 {
                    // `δ_B` en `r_B` (= `-r`), comme au bloc de `w = 1` ; `a_B` porte `GM_B^glob = μ_S + δ_B`.
                    let f = sys.residual_gm_m3_per_s2 / (r2 * r2.sqrt());
                    mem[0] -= f * r[0];
                    mem[1] -= f * r[1];
                    mem[2] -= f * r[2];
                }
                let at = (n * total + offset) * 3;
                let planet = &table.members[at..at + 3];
                let z = zonal_acceleration(
                    [x[0] - planet[0], x[1] - planet[1], x[2] - planet[2]],
                    table.poles[s],
                    sys.mu_planet_alone_m3_per_s2,
                    sys.r_ref_m,
                    sys.j2,
                    sys.j4,
                );
                for c in 0..3 {
                    // a_B = - mu_B r / |r|^3 (attraction vers le barycentre).
                    let a_b = -kb * r[c];
                    corr[c] += w * (mem[c] + z[c] - a_b - dq[c]);
                }
            }
            for c in 0..3 {
                a_part[c] += corr[c];
            }
        }
        offset += members;
    }
    let mut a = [
        ax + a_zonal[0] + a_part[0],
        ay + a_zonal[1] + a_part[1],
        az + a_zonal[2] + a_part[2],
    ];
    if let (true, Some(primary)) = (ctx.solar_1pn, ctx.primary) {
        let pp = &table.pos[base + 3 * primary..base + 3 * primary + 3];
        let pv = table.primary_vel[n];
        let da = solar_post_newtonian_on_test_mass(
            [x[0] - pp[0], x[1] - pp[1], x[2] - pp[2]],
            [v[0] - pv[0], v[1] - pv[1], v[2] - pv[2]],
            ctx.gm_m3_per_s2[primary],
        );
        for c in 0..3 {
            a[c] += da[c];
        }
    }
    a
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::subsystem::PoleModel;

    /// Le rejet d'un seul axe de `within_reach` rend l'issue du test complet `d2 < reach * reach` : points loin, à un ulp du bord sur
    /// chaque axe, dedans, avec NaN et infinis sur chaque coordonnée.
    #[test]
    fn the_single_axis_rejection_gives_the_outcome_of_the_full_test() {
        let center = [1.0e9, -2.0e9, 3.0e8];
        let reach = 2.5e8;
        let full = |x: [f64; 3]| {
            let (dx, dy, dz) = (x[0] - center[0], x[1] - center[1], x[2] - center[2]);
            dx * dx + dy * dy + dz * dz < reach * reach
        };
        let mut state = 0x1234_5678_9ABC_DEF1_u64;
        let mut next = || {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 11) as f64 / (1_u64 << 53) as f64 - 0.5
        };
        let mut inside = 0;
        for k in 0..60_000 {
            let scale = reach * crate::det_math::pow(10.0, 1.5 * next());
            let mut x = [
                center[0] + scale * next(),
                center[1] + scale * next(),
                center[2] + scale * next(),
            ];
            match k % 9 {
                0 => x[0] = center[0] + reach,
                1 => x[0] = center[0] - reach.next_down(),
                2 => x[1] = center[1] + reach.next_up(),
                3 => x[2] = f64::NAN,
                4 => x[0] = f64::NAN,
                5 => x[1] = f64::INFINITY,
                6 => x[0] = f64::NEG_INFINITY,
                _ => {}
            }
            assert_eq!(
                within_reach(x, &center, reach),
                full(x),
                "cas {k}, x = {x:?}"
            );
            inside += usize::from(full(x));
        }
        assert!(inside > 1_000, "points dedans : {inside}");
    }

    fn system(orbits: Vec<MemberOrbit>) -> PbSystem {
        PbSystem {
            barycentre: 0,
            r_pb_m: 2.0e11,
            member_gm_m3_per_s2: vec![1.26e17, 5.96e12, 3.2e12],
            residual_gm_m3_per_s2: 0.0,
            mu_planet_alone_m3_per_s2: 1.26e17,
            r_ref_m: 7.1e7,
            j2: 0.0,
            j4: 0.0,
            pole: PoleModel::JUPITER.to_iau_pole(),
            member_orbits: orbits,
            d_floor_m: 0.0,
            folded_quadrupole_m5_per_s2: 0.0,
            r_far_m: 0.0,
        }
    }

    fn orbit(a_m: f64, period_s: f64) -> MemberOrbit {
        MemberOrbit {
            a_m,
            eccentricity: 0.0,
            period_s,
            radius_m: 0.0,
        }
    }

    /// Rétention d'une masse-test à `speed_m_per_s` vers le barycentre (immobile en 0) depuis `d_m`, `dt_max` de 32 j.
    fn retention_of(d_m: f64, speed_m_per_s: f64) -> Retention {
        use crate::step_polynomial::StepPolynomial;
        let mut poly = StepPolynomial::zeroed(3);
        poly.dt_s = 1.0e8;
        poly.t1_tdb_s = 1.0e8;
        let mut ring = PolynomialRing::new(1);
        ring.push(&poly, vec![[0.0; 3]]).unwrap();
        let pb = PbConfig {
            systems: vec![PbSystem {
                d_floor_m: 5.0e8,
                ..system(vec![
                    orbit(0.0, 0.0),
                    orbit(4.2e8, 1.53e5),
                    orbit(6.7e8, 3.07e5),
                ])
            }],
            ..PbConfig::default()
        };
        let gm = [1.26e17];
        let ctx = StepContext {
            pair_caps: None,
            ring: &ring,
            gm_m3_per_s2: &gm,
            radius_m: &[7.1e7],
            primary: None,
            solar_1pn: false,
            pb: Some(&pb),
            zonal: None,
            shapes: &[],
            residual_points: &[],
            grid_origin_tdb_s: 0.0,
            dt_max_s: crate::constants::TEST_MASS_DT_MAX_S,
            level_max: 31,
            limiter_eta: 0.1,
            prs_factor: 1.0,
            safety_factor: 0.5,
            corrector_threshold: 1.0e-6,
            corrector_max_iterations: 10,
            shared_level_max: 6,
            epoch: 0,
            work: None,
        };
        let p = ParticleState::new([d_m, 0.0, 0.0], [-speed_m_per_s, 0.0, 0.0]);
        retention(&ctx, ring.entry(0).unwrap(), 0.0, &p)
    }

    #[test]
    fn a_test_mass_faster_than_the_old_prefilter_speed_is_retained_when_it_can_enter_the_crown() {
        // R_out = 2,5e11 m ; dt_max = 2,76e6 s ; ancien préfiltre : 2,5e11 + 1e5 * 2,76e6 = 5,26e11 m, quelle que soit la
        // vitesse. À 6e11 m, une masse-test à 2e4 km/s entre dans la couronne pendant le pas intérieur (6 h : 4,3e11 m).
        let fast = retention_of(6.0e11, 2.0e7);
        assert_eq!((fast.mask, fast.skip), (1, 1), "{fast:?}");
        assert!(fast.dt_in_s.is_finite() && fast.dt_in_s < 2.76e6);
        // Même distance, 100 km/s : ne peut pas y entrer, non retenue ; trop loin même pour la rapide : non retenue.
        assert_eq!(retention_of(6.0e11, 1.0e5).mask, 0);
        assert_eq!(retention_of(1.0e13, 2.0e7).mask, 0);
    }

    #[test]
    fn inner_cap_shrinks_toward_the_planet_and_is_infinite_without_orbits() {
        let s = system(vec![
            orbit(0.0, 0.0),
            orbit(4.2e8, 1.53e5),
            orbit(6.7e8, 3.07e5),
        ]);
        let far = s.inner_step_cap_s(1.9e11);
        let near = s.inner_step_cap_s(1.5e10);
        assert!(near < far && near > 0.0, "{near} {far}");
        assert_eq!(system(Vec::new()).inner_step_cap_s(1.0e10), f64::INFINITY);
    }

    #[test]
    fn an_unbound_member_is_skipped() {
        let bound = system(vec![
            orbit(0.0, 0.0),
            orbit(4.2e8, 1.53e5),
            orbit(6.7e8, f64::NAN),
        ]);
        let only_io = system(vec![
            orbit(0.0, 0.0),
            orbit(4.2e8, 1.53e5),
            orbit(6.7e8, 0.0),
        ]);
        assert_eq!(
            bound.inner_step_cap_s(5.0e10),
            only_io.inner_step_cap_s(5.0e10)
        );
    }

    /// Force d'une masse-test en `x` pour un système `[planète, lune]` autour du barycentre B (origine, indice massif 0) de GM
    /// global `gm_b`, résidu `residual` : `force_with_members` au nœud 0, poids `w` imposé (hors du calcul de position).
    fn force_at(x: [f64; 3], gm_b: f64, residual: f64, w: f64) -> [f64; 3] {
        use crate::step_polynomial::StepPolynomial;
        let mut poly = StepPolynomial::zeroed(3);
        poly.dt_s = 1.0e8;
        poly.t1_tdb_s = 1.0e8;
        let mut ring = PolynomialRing::new(1);
        ring.push(&poly, vec![[0.0; 3]]).unwrap();
        let sys = PbSystem {
            member_gm_m3_per_s2: vec![1.26e17, 5.96e12],
            residual_gm_m3_per_s2: residual,
            ..system(Vec::new())
        };
        let pb = PbConfig {
            systems: vec![sys],
            ..PbConfig::default()
        };
        let gm = [gm_b];
        let ctx = StepContext {
            pair_caps: None,
            ring: &ring,
            gm_m3_per_s2: &gm,
            radius_m: &[7.1e7],
            primary: None,
            solar_1pn: false,
            pb: Some(&pb),
            zonal: None,
            shapes: &[],
            residual_points: &[],
            grid_origin_tdb_s: 0.0,
            dt_max_s: crate::constants::TEST_MASS_DT_MAX_S,
            level_max: 31,
            limiter_eta: 0.1,
            prs_factor: 1.0,
            safety_factor: 0.5,
            corrector_threshold: 1.0e-6,
            corrector_max_iterations: 10,
            shared_level_max: 6,
            epoch: 0,
            work: None,
        };
        let mut members = vec![0.0; 8 * 3 * 2];
        members[..6].copy_from_slice(&[-1.0e5, 2.0e4, 0.0, 4.2e8, 0.0, 1.0e6]);
        let table = NodeTable {
            pos: vec![0.0; 8 * 3],
            primary_vel: [[0.0; 3]; 8],
            members,
            poles: [PoleModel::JUPITER.to_iau_pole().direction_at(0.0); MAX_PB_SYSTEMS],
            quad: [[0.0; 7]; MAX_PB_SYSTEMS],
            zonal_poles: [[0.0; 3]; crate::forces_zonal::MAX_ZONAL_BODIES],
        };
        let mut wts = Weights {
            w: [0.0; MAX_PB_SYSTEMS],
            w_far: [0.0; MAX_PB_SYSTEMS],
            skip: 0,
        };
        wts.w[0] = w;
        if w >= 1.0 {
            wts.skip = 1;
        }
        force_with_members(&ctx, &table, 0, x, [0.0; 3], &wts)
    }

    fn point_pull(gm: f64, x: [f64; 3]) -> [f64; 3] {
        let r2 = x[0] * x[0] + x[1] * x[1] + x[2] * x[2];
        let k = -gm / (r2 * r2.sqrt());
        [k * x[0], k * x[1], k * x[2]]
    }

    /// Lot 4b (§ 4.2 règle 4) : à `w = 1`, `a_membres` contient un point de GM `δ_B` en `r_B` ; dans la couronne, le global porte
    /// `GM_B^glob = μ_S + δ_B` et `a_membres + a_Z - a_B` ne dépend pas de `δ_B` : la force totale ne change que de l'attraction
    /// directe de `δ_B` en `r_B`, quel que soit le poids (raccord continu).
    #[test]
    fn the_residual_point_is_in_the_members_sum_and_the_handover_stays_continuous() {
        let mu_s = 1.26e17 + 5.96e12;
        let delta = 3.0e12;
        let x = [4.0e10, -2.0e10, 5.0e9];
        for w in [1.0, 0.75, 0.3] {
            let with = force_at(x, mu_s + delta, delta, w);
            let without = force_at(x, mu_s, 0.0, w);
            let want = point_pull(delta, x);
            for c in 0..3 {
                let got = with[c] - without[c];
                assert!(
                    (got - want[c]).abs() <= 1.0e-8 * want[c].abs(),
                    "w = {w}, composante {c} : {got:e} contre {:e}",
                    want[c]
                );
            }
        }
    }

    /// Un résidu négatif (Uranus, Neptune) se comporte de même : le point de GM `δ_B < 0` repousse.
    #[test]
    fn a_negative_residual_acts_the_same_way() {
        let mu_s = 1.26e17 + 5.96e12;
        let delta = -4.0e12;
        let x = [4.0e10, -2.0e10, 5.0e9];
        let diff = force_at(x, mu_s + delta, delta, 1.0)[0] - force_at(x, mu_s, 0.0, 1.0)[0];
        assert!(
            (diff / point_pull(delta, x)[0] - 1.0).abs() < 1.0e-8,
            "{diff:e}"
        );
    }

    #[test]
    fn blend_weight_is_one_inside_zero_outside_and_c2_at_both_ends() {
        let r = 1.0e11;
        assert_eq!(blend_weight(0.9 * r, r), 1.0);
        assert_eq!(blend_weight(r, r), 1.0);
        assert_eq!(blend_weight(1.25 * r, r), 0.0);
        assert_eq!(blend_weight(2.0 * r, r), 0.0);
        assert!((blend_weight(1.125 * r, r) - 0.5).abs() < 1e-12);
        // Monotone décroissant, dérivées première et seconde nulles aux deux bords (différences finies).
        let h = 1.0e-4 * r;
        let mut previous = 1.0;
        for k in 1..100 {
            let w = blend_weight(r * (1.0 + 0.0025 * f64::from(k)), r);
            assert!(w <= previous);
            previous = w;
        }
        for edge in [r, 1.25 * r] {
            let (a, b, c) = (
                blend_weight(edge - h, r),
                blend_weight(edge, r),
                blend_weight(edge + h, r),
            );
            assert!(((c - a) / (2.0 * h)).abs() * r < 1e-3);
            assert!(((a - 2.0 * b + c) / (h * h)).abs() * r * r < 0.5);
        }
    }

    #[test]
    fn a_single_ring_gives_the_textbook_quadrupole_at_the_equator_and_the_pole() {
        // Un terme `Q` d'axe z : equateur `-(3/2) Q/r^4`, pôle `+3 Q/r^4` (lunes-et-aplatissement.md § 5.3).
        let (q, r) = (4.9e31, 2.0e11);
        let m = [0.0, 0.0, 0.0, 0.0, 0.0, q, q];
        let eq = quadrupole_delta(&m, [r, 0.0, 0.0]);
        assert!(
            (eq[0] / (-1.5 * q / (r * r * r * r)) - 1.0).abs() < 1e-12,
            "{eq:?}"
        );
        assert!(eq[1] == 0.0 && eq[2] == 0.0);
        let pole = quadrupole_delta(&m, [0.0, 0.0, r]);
        assert!(
            (pole[2] / (3.0 * q / (r * r * r * r)) - 1.0).abs() < 1e-12,
            "{pole:?}"
        );
    }
}
