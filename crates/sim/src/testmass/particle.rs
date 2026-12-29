//! Pas d'une masse-test seule : IAS15 mono-particule en pas par blocs dyadiques (lot P3 ; ADR-0009 ;
//! masses-tests-pas-decouples.md § 2).
//!
//! - Chaque particule est intégrée seule par l'IAS15 mono-particule (mêmes `eps`, critère PRS23, prédicteur-correcteur,
//!   12 itérations, sommation compensée que les corps massifs ; Rein & Spiegel 2015, Pham et al. 2024), dans le repère
//!   barycentrique des corps massifs (§ 2.1).
//! - Les corps massifs sont lus dans l'anneau de polynômes : à chaque nœud de Gauss-Radau d'un sous-pas, le polynôme
//!   qui contient le nœud (§ 2.2). Un sous-pas peut couvrir plusieurs pas massifs ; il n'est jamais coupé à leurs
//!   frontières.
//! - Les sous-pas sont des pas par blocs dyadiques `dt_l = dt_max / 2^l` sur une grille ancrée en `t_g` (§ 2.3). Le
//!   niveau est le plus petit tel que `dt_l <= min(PRS23, limiteur de rencontre, dt_max)` ; le pas finit sur le
//!   prochain point de grille de ce niveau. Les positions massives aux nœuds forment une table par (niveau, début),
//!   partagée par les particules d'un même fragment (aux niveaux peu profonds) : fonction pure de l'anneau et de la
//!   grille, jamais de l'ensemble des particules.
//!
//! Mutation sur place (règle 5) : dans `propagate_particle` / `try_step`, l'état de la particule et les tampons du
//! fragment sont modifiés sur place (boucle chaude) ; la seule allocation en régime établi est la croissance du
//! tampon de sortie dense.
// Indices = arithmétique de pas dans des tableaux entrelacés ; `!(x > y)` volontairement sensible au NaN.
#![allow(clippy::needless_range_loop, clippy::neg_cmp_op_on_partial_ord)]

use crate::coefficients::{B_TO_G, G_TO_B, H, H_INV, R_INV};
use crate::compensated_sum::{kahan_add, two_product_error};
use crate::constants::{DAY_S, TEST_MASS_TRIAL_STEP_OVER_INVERSE_MEAN_MOTION};
use crate::forces::solar_post_newtonian_on_test_mass;
use crate::forces_zonal::{MAX_ZONAL_BODIES, Poles, ZonalField};
use crate::state::SimError;

use super::blocks::{Direction, choose_level, level_step_s, step_end_rel_s};
use super::contact::{
    Candidate, ParticleContact, ParticleTidalEntry, TestMassProps, detect_in_substep,
    detect_tidal_entries, freeze, freeze_in_place, scan_encounters,
};
use super::nongrav::NonGravity;
use super::pair_cap::PairCaps;
use super::pb::{PbConfig, fill_node, fill_poles, force_with_members, weights};
use super::ring::{PolynomialRing, eval_body_position_q, eval_body_q, eval_positions_q};
use super::work_meter::WorkMeter;

/// Nombre de `f64` d'un enregistrement de sous-pas : `t0, dt, x0 (3), v0 (3), a0 (3), b (21)`.
pub const RECORD_STRIDE: usize = 32;
/// Pas pour lequel un rejet répété est une panne numérique (une boucle sans fin indique un NaN ou une force cassée).
const MAX_REJECTIONS_PER_STEP: u32 = 200;
/// Rapport de pas au-delà duquel la prédiction de b est abandonnée.
const MAX_PREDICTION_RATIO: f64 = 20.0;
/// Pas d'essai quand il n'y a pas de primaire : 0,01 j (modele-dynamique.md, règle des corps massifs).
const DEFAULT_TRIAL_STEP_S: f64 = 0.01 * DAY_S;
const FINITE_ERROR: &str = "valeur non finie dans le pas d'une masse-test (masse-test sur un corps massif ou état invalide)";

/// État de reprise complet d'une masse-test : environ 60 `f64`. Tout ce qui passe d'un pas au suivant : position,
/// vitesse et leurs résidus compensés, `b` et `e` du prédicteur (21 + 21), pas suggéré, pas précédent, drapeau
/// « premier pas » (masses-tests-pas-decouples.md § 3), plus les propriétés lues par la détection de contact et le
/// drapeau de contact (lot P6b) : dans l'état de reprise, donc dans les snapshots.
#[derive(Debug, Clone, PartialEq)]
pub struct ParticleState {
    pub x: [f64; 3],
    pub v: [f64; 3],
    pub cs_x: [f64; 3],
    pub cs_v: [f64; 3],
    /// `b_prev[3 k + c]` : coefficient `b_k`, composante `c`, du dernier pas accepté.
    pub b_prev: [f64; 21],
    /// Correction `b - e` du dernier pas (partie « erreur » du prédicteur).
    pub be_prev: [f64; 21],
    /// Prochain pas suggéré par PRS23 (déjà borné) ; 0 = « pas encore choisi » (pas d'essai à calculer).
    pub dt_suggested_s: f64,
    pub dt_prev_s: f64,
    pub first_step: bool,
    /// Rayon et GM (0 = inconnu), lus par la détection de contact seulement.
    pub props: TestMassProps,
    /// `Some` : la particule est gelée dans son état au contact (`x`, `v` sont ceux du contact) et ne fait plus de pas.
    pub contact: Option<ParticleContact>,
    /// Entrées sous la limite de Roche du bloc courant (lot P6e1), dans l'état de reprise : lecture seule pour la
    /// trajectoire, jamais lues par l'intégration.
    pub tidal_entries: Vec<ParticleTidalEntry>,
    /// Force non gravitationnelle d'un visiteur réel (§ 3.1) ; `None` : gravité seule, bits d'avant.
    /// En boîte : 8 octets par particule au lieu de 88 dans les 10⁴ masses-tests de chaque snapshot (CA-96).
    pub ng: Option<Box<NonGravity>>,
}

impl ParticleState {
    /// Particule à l'état `(x, v)`, « premier pas », pas d'essai à choisir, propriétés inconnues, sans contact.
    pub fn new(x: [f64; 3], v: [f64; 3]) -> Self {
        Self::with_props(x, v, TestMassProps::default())
    }

    /// Comme [`Self::new`], avec les propriétés `props`.
    pub fn with_props(x: [f64; 3], v: [f64; 3], props: TestMassProps) -> Self {
        Self {
            x,
            v,
            cs_x: [0.0; 3],
            cs_v: [0.0; 3],
            b_prev: [0.0; 21],
            be_prev: [0.0; 21],
            dt_suggested_s: 0.0,
            dt_prev_s: 0.0,
            first_step: true,
            props,
            contact: None,
            tidal_entries: Vec::new(),
            ng: None,
        }
    }

    /// Réinitialisation du prédicteur (b = e = 0, « premier pas ») : les dérivées de la force sont discontinues
    /// (§ 3). L'état et le pas suggéré sont inchangés.
    pub fn reset_predictor(&mut self) {
        self.b_prev = [0.0; 21];
        self.be_prev = [0.0; 21];
        self.dt_prev_s = 0.0;
        self.first_step = true;
    }
}

/// Positions massives aux 8 nœuds d'un sous-pas (et vitesse du primaire pour le 1PN), lecture seule pour le code des
/// particules.
#[derive(Debug, Clone)]
pub struct NodeTable {
    /// `pos[24 * ... ]` : nœud `n`, corps `j`, composante `c` à `(n * bodies + j) * 3 + c`.
    pub(super) pos: Vec<f64>,
    pub(super) primary_vel: [[f64; 3]; 8],
    /// Règle P-B (prototype B0) : positions absolues des membres, nœud `n`, membre `m` (tous systèmes à la suite),
    /// composante `c` à `(n * total + m) * 3 + c`. Vide sans système.
    pub(super) members: Vec<f64>,
    /// Pôle de chaque système au début du sous-pas.
    pub(super) poles: [[f64; 3]; super::pb::MAX_PB_SYSTEMS],
    /// Piste (b) : `[M00, M01, M02, M11, M12, M22, Q_tot]` de chaque système au début du sous-pas.
    pub(super) quad: [[f64; 7]; super::pb::MAX_PB_SYSTEMS],
    /// Pôles des corps aplatis (J2 / J4, lot 1b) au début du sous-pas : fonction pure de l'instant, comme `poles`.
    pub(super) zonal_poles: Poles,
}

impl NodeTable {
    fn new(bodies: usize, pb_members: usize) -> Self {
        Self {
            pos: vec![0.0; 8 * 3 * bodies],
            primary_vel: [[0.0; 3]; 8],
            members: vec![0.0; 8 * 3 * pb_members],
            poles: [[0.0; 3]; super::pb::MAX_PB_SYSTEMS],
            quad: [[0.0; 7]; super::pb::MAX_PB_SYSTEMS],
            zonal_poles: [[0.0; 3]; MAX_ZONAL_BODIES],
        }
    }
}

/// Compteurs d'un fragment (diagnostic, mesures de coût).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShardStats {
    /// Sous-pas acceptés.
    pub steps: u64,
    /// Itérations du correcteur cumulées sur les sous-pas acceptés.
    pub iterations: u64,
    /// Évaluations de force d'une particule (tous les corps massifs).
    pub force_evals: u64,
    pub rejections: u64,
    /// Tables de nœuds construites (partagées et privées).
    pub table_builds: u64,
    /// Plus long sous-pas accepté, s.
    pub max_substep_s: f64,
    /// Plus court sous-pas accepté, s (infini tant qu'aucun n'est accepté) : le limiteur de rencontre agit quand il
    /// est très inférieur au pas naturel.
    pub min_substep_s: f64,
}

impl Default for ShardStats {
    fn default() -> Self {
        Self {
            steps: 0,
            iterations: 0,
            force_evals: 0,
            rejections: 0,
            table_builds: 0,
            max_substep_s: 0.0,
            min_substep_s: f64::INFINITY,
        }
    }
}

impl ShardStats {
    /// Cumule `other` (somme d'entiers : l'ordre n'importe pas).
    pub fn merge(&mut self, other: &ShardStats) {
        self.steps += other.steps;
        self.iterations += other.iterations;
        self.force_evals += other.force_evals;
        self.rejections += other.rejections;
        self.table_builds += other.table_builds;
        self.max_substep_s = self.max_substep_s.max(other.max_substep_s);
        self.min_substep_s = self.min_substep_s.min(other.min_substep_s);
    }
}

/// Tampons de travail d'un fragment : cache des tables partagées et table privée.
#[derive(Debug, Clone)]
pub struct ShardScratch {
    tables: Vec<NodeTable>,
    /// Époque de validité de chaque table partagée (invalidée quand l'anneau change).
    stamp: Vec<u64>,
    /// Bloc pour lequel la table a été construite.
    block: Vec<i64>,
    private: NodeTable,
    /// Corps candidats au contact au début du sous-pas courant (tampon réutilisé, jamais lu entre deux sous-pas).
    candidates: Vec<Candidate>,
}

impl ShardScratch {
    /// Tampons pour `bodies` corps massifs et des tables partagées jusqu'au niveau `shared_level_max`.
    pub fn new(bodies: usize, shared_level_max: u32) -> Self {
        Self::with_pb(bodies, shared_level_max, None)
    }

    /// Comme [`Self::new`], avec les tables de membres de la règle P-B (`pb`).
    pub fn with_pb(bodies: usize, shared_level_max: u32, pb: Option<&PbConfig>) -> Self {
        let slots = 2_usize << shared_level_max;
        let members = pb.map_or(0, PbConfig::total_members);
        Self {
            tables: vec![NodeTable::new(bodies, members); slots],
            stamp: vec![u64::MAX; slots],
            block: vec![0; slots],
            private: NodeTable::new(bodies, members),
            candidates: Vec::with_capacity(bodies),
        }
    }
}

/// Ce que lit le pas d'une particule : l'anneau, les masses, les paramètres numériques. Partagé en lecture seule par
/// tous les fragments.
#[derive(Debug)]
pub struct StepContext<'a> {
    pub ring: &'a PolynomialRing,
    /// Plafonds locaux des paires du tronçon propagé (§ 6.4, étoile compagne) ; `None` : chemin d'avant, bit à bit.
    pub pair_caps: Option<PairCaps>,
    pub gm_m3_per_s2: &'a [f64],
    pub radius_m: &'a [f64],
    pub primary: Option<usize>,
    pub solar_1pn: bool,
    /// Règle P-B (prototype B0) ; `None` : chemin d'E1.1, bit à bit.
    pub pb: Option<&'a PbConfig>,
    /// Corps aplatis (J2 / J4 des masses-tests, D113, lunes § 5.2) ; `None` : chemin d'avant, bit à bit.
    pub zonal: Option<&'a ZonalField>,
    /// Formes aplaties des corps (ellipsoïde de contact, lot 1f) ; vide : contacts sphériques, bit à bit.
    pub shapes: &'a [crate::ellipsoid::BodyShape],
    /// Points `delta_B` des systèmes (bac à sable de visée) ; vide : bit à bit comme avant.
    pub residual_points: &'a [super::propagator::ResidualPoint],
    pub grid_origin_tdb_s: f64,
    pub dt_max_s: f64,
    pub level_max: u32,
    pub limiter_eta: f64,
    /// `(7! eps)^(1/7)`.
    pub prs_factor: f64,
    pub safety_factor: f64,
    pub corrector_threshold: f64,
    pub corrector_max_iterations: u32,
    pub shared_level_max: u32,
    /// Changé à chaque modification de l'anneau ou début de propagation : invalide le cache des tables.
    pub epoch: u64,
    /// Compteur de travail d'un chargement de fichier (`work_meter.rs`) ; `None` : aucune limite, aucun bit changé.
    pub work: Option<&'a WorkMeter>,
}

/// Remplit `table` avec l'état massif aux 8 nœuds du sous-pas `[t_start, t_start + dt]` (temps relatifs à `t_g`).
/// Chaque nœud lit le polynôme qui contient son instant (§ 2.2).
fn fill_table(
    ctx: &StepContext,
    table: &mut NodeTable,
    t_start_rel_s: f64,
    dt_s: f64,
    stats: &mut ShardStats,
) -> Result<(), SimError> {
    stats.table_builds += 1;
    let bodies = ctx.gm_m3_per_s2.len();
    for n in 0..8 {
        let t_node = if n == 0 {
            t_start_rel_s
        } else {
            t_start_rel_s + H[n] * dt_s
        };
        let index = ctx.ring.index_at_rel(t_node, ctx.grid_origin_tdb_s)?;
        let entry = ctx
            .ring
            .entry(index)
            .ok_or_else(|| SimError::Invalid("anneau : entrée absente".into()))?;
        let h = PolynomialRing::h_in(entry, t_node, ctx.grid_origin_tdb_s);
        // Tous les corps d'un coup, sur les quotients de l'entrée : mêmes bits que `eval_body_position` par corps.
        if entry.poly.len() == 3 * bodies {
            eval_positions_q(
                entry,
                h,
                &mut table.pos[n * bodies * 3..(n + 1) * bodies * 3],
            );
        } else {
            for j in 0..bodies {
                let p = eval_body_position_q(entry, h, j);
                let base = (n * bodies + j) * 3;
                table.pos[base..base + 3].copy_from_slice(&p);
            }
        }
        if let Some(primary) = ctx.primary {
            table.primary_vel[n] = eval_body_q(entry, h, primary).1;
        }
        fill_node(ctx, table, n, t_node)?;
    }
    fill_poles(ctx, table, t_start_rel_s)?;
    if let Some(zonal) = ctx.zonal {
        table.zonal_poles = zonal.poles_at(ctx.grid_origin_tdb_s + t_start_rel_s);
    }
    Ok(())
}

/// Accélération d'une particule au nœud `n` de `table` : Newton des corps massifs, 1PN du primaire (`force_base`), puis le
/// zonal J2 / J4 des corps aplatis (D113) avec le poids `w_app` du raccord C² calculé à CE nœud (lunes § 5.2).
fn force(
    ctx: &StepContext,
    table: &NodeTable,
    n: usize,
    x: [f64; 3],
    v: [f64; 3],
    ng: Option<NonGravity>,
    stats: &mut ShardStats,
) -> [f64; 3] {
    let mut a = force_base(ctx, table, n, x, v, stats);
    if let (Some(ng), Some(primary)) = (ng, ctx.primary) {
        let at = (n * ctx.gm_m3_per_s2.len() + primary) * 3;
        let (o, ov) = (&table.pos[at..at + 3], table.primary_vel[n]);
        let extra = ng.acceleration_m_per_s2(
            [x[0] - o[0], x[1] - o[1], x[2] - o[2]],
            [v[0] - ov[0], v[1] - ov[1], v[2] - ov[2]],
            ctx.gm_m3_per_s2[primary],
        );
        for c in 0..3 {
            a[c] += extra[c];
        }
    }
    for point in ctx.residual_points {
        let bodies = ctx.gm_m3_per_s2.len();
        let base = n * bodies * 3;
        let (mut mu, mut c) = (0.0, [0.0; 3]);
        for &j in &point.bodies {
            let w = ctx.gm_m3_per_s2[j];
            mu += w;
            for k in 0..3 {
                c[k] += w * table.pos[base + 3 * j + k];
            }
        }
        let (dx, dy, dz) = (c[0] / mu - x[0], c[1] / mu - x[1], c[2] / mu - x[2]);
        let r2 = dx * dx + dy * dy + dz * dz;
        let f = point.gm_m3_per_s2 / (r2 * r2.sqrt());
        a[0] += f * dx;
        a[1] += f * dy;
        a[2] += f * dz;
    }
    if let Some(zonal) = ctx.zonal {
        let bodies = ctx.gm_m3_per_s2.len();
        let base = n * bodies * 3;
        let az = zonal.acceleration_on_test_mass(
            &table.zonal_poles,
            ctx.gm_m3_per_s2,
            &table.pos[base..base + 3 * bodies],
            x,
        );
        for c in 0..3 {
            a[c] += az[c];
        }
    }
    a
}

/// Accélération (Newton des corps massifs, plus 1PN du primaire) d'une particule au nœud `n` de `table`.
fn force_base(
    ctx: &StepContext,
    table: &NodeTable,
    n: usize,
    x: [f64; 3],
    v: [f64; 3],
    stats: &mut ShardStats,
) -> [f64; 3] {
    stats.force_evals += 1;
    if let Some(w) = weights(ctx, table, n, x) {
        return force_with_members(ctx, table, n, x, v, &w);
    }
    let bodies = ctx.gm_m3_per_s2.len();
    let base = n * bodies * 3;
    let (mut ax, mut ay, mut az) = (0.0, 0.0, 0.0);
    for j in 0..bodies {
        let p = &table.pos[base + 3 * j..base + 3 * j + 3];
        let (dx, dy, dz) = (p[0] - x[0], p[1] - x[1], p[2] - x[2]);
        let r2 = dx * dx + dy * dy + dz * dz;
        let s = 1.0 / (r2 * r2.sqrt());
        let f = ctx.gm_m3_per_s2[j] * s;
        ax += f * dx;
        ay += f * dy;
        az += f * dz;
    }
    let mut a = [ax, ay, az];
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

/// Pas d'essai initial : `0,05 / n_local`, `n_local = sqrt(mu / r^3)`, `r` HÉLIOCENTRIQUE (§ 2.3). 0,01 j sans primaire.
fn trial_step_s(ctx: &StepContext, p: &ParticleState, t_rel_s: f64) -> Result<f64, SimError> {
    let Some(primary) = ctx.primary else {
        return Ok(DEFAULT_TRIAL_STEP_S.min(ctx.dt_max_s));
    };
    let index = ctx.ring.index_at_rel(t_rel_s, ctx.grid_origin_tdb_s)?;
    let entry = ctx
        .ring
        .entry(index)
        .ok_or_else(|| SimError::Invalid("anneau : entrée absente".into()))?;
    let h = PolynomialRing::h_in(entry, t_rel_s, ctx.grid_origin_tdb_s);
    let o = eval_body_position_q(entry, h, primary);
    let (dx, dy, dz) = (p.x[0] - o[0], p.x[1] - o[1], p.x[2] - o[2]);
    let r = (dx * dx + dy * dy + dz * dz).sqrt();
    let mu = ctx.gm_m3_per_s2[primary];
    if !(r > 0.0 && mu > 0.0) {
        return Ok(DEFAULT_TRIAL_STEP_S.min(ctx.dt_max_s));
    }
    let dt = TEST_MASS_TRIAL_STEP_OVER_INVERSE_MEAN_MOTION * (r * r * r / mu).sqrt();
    Ok(if dt > 0.0 && dt.is_finite() {
        dt.min(ctx.dt_max_s)
    } else {
        DEFAULT_TRIAL_STEP_S.min(ctx.dt_max_s)
    })
}

/// Enregistrement d'un sous-pas accepté (`t0, dt, x0, v0, a0, b`) : sortie dense visuelle (jamais réinjectée dans la
/// physique) et entrée de la détection de contact.
fn fill_record(
    rec: &mut [f64; RECORD_STRIDE],
    t0_rel_s: f64,
    dt_s: f64,
    p: &ParticleState,
    a0: [f64; 3],
    b: &[f64; 21],
) {
    rec[0] = t0_rel_s;
    rec[1] = dt_s;
    rec[2..5].copy_from_slice(&p.x);
    rec[5..8].copy_from_slice(&p.v);
    rec[8..11].copy_from_slice(&a0);
    rec[11..].copy_from_slice(b);
}

/// Sortie dense (Rein & Spiegel 2015 éq. 6-7) de l'enregistrement `rec` au temps adimensionnel `h` :
/// position et vitesse.
pub fn eval_record(rec: &[f64], h: f64) -> ([f64; 3], [f64; 3]) {
    let dt = rec[1];
    let dth = dt * h;
    let (mut x, mut v) = ([0.0; 3], [0.0; 3]);
    for c in 0..3 {
        let (x0, v0, a) = (rec[2 + c], rec[5 + c], rec[8 + c]);
        let bb = &rec[11..32];
        let (b0, b1, b2, b3) = (bb[c], bb[3 + c], bb[6 + c], bb[9 + c]);
        let (b4, b5, b6) = (bb[12 + c], bb[15 + c], bb[18 + c]);
        let xs = a / 2.0
            + h * (b0 / 6.0
                + h * (b1 / 12.0
                    + h * (b2 / 20.0
                        + h * (b3 / 30.0 + h * (b4 / 42.0 + h * (b5 / 56.0 + h * (b6 / 72.0)))))));
        let vs = a + h
            * (b0 / 2.0
                + h * (b1 / 3.0
                    + h * (b2 / 4.0
                        + h * (b3 / 5.0 + h * (b4 / 6.0 + h * (b5 / 7.0 + h * (b6 / 8.0)))))));
        x[c] = x0 + dth * (v0 + dth * xs);
        v[c] = v0 + dth * vs;
    }
    (x, v)
}

/// Position seule de [`eval_record`] : même expression, donc mêmes bits, sans le calcul de la vitesse (D94, étape A).
pub fn eval_record_position(rec: &[f64], h: f64) -> [f64; 3] {
    let dth = rec[1] * h;
    let mut x = [0.0; 3];
    for c in 0..3 {
        let (x0, v0, a) = (rec[2 + c], rec[5 + c], rec[8 + c]);
        let bb = &rec[11..32];
        let (b0, b1, b2, b3) = (bb[c], bb[3 + c], bb[6 + c], bb[9 + c]);
        let (b4, b5, b6) = (bb[12 + c], bb[15 + c], bb[18 + c]);
        let xs = a / 2.0
            + h * (b0 / 6.0
                + h * (b1 / 12.0
                    + h * (b2 / 20.0
                        + h * (b3 / 30.0 + h * (b4 / 42.0 + h * (b5 / 56.0 + h * (b6 / 72.0)))))));
        x[c] = x0 + dth * (v0 + dth * xs);
    }
    x
}

/// Résultat d'un essai de pas : `Rejected(dt_proposé)` ou `Accepted` (l'enregistrement du sous-pas est alors dans le
/// tampon `record` de l'appelant).
enum Attempt {
    Rejected(f64),
    Accepted,
}

/// Un essai de pas de longueur signée `dt` depuis `t_rel_s`. `dt_plan` est la longueur PRÉVUE (>= |dt|) qui borne
/// la croissance du pas suivant : une coupe ne doit pas faire repartir la particule de pas minuscules (§ 2.3).
/// Contrôle de pas (PRS23, rejet, plafond de croissance, plafond `dt_max`) sur les modules : `dt` est négatif en
/// sens `Backward`.
#[allow(clippy::too_many_arguments)]
fn try_step(
    ctx: &StepContext,
    table: &NodeTable,
    p: &mut ParticleState,
    dt: f64,
    dt_plan: f64,
    t_rel_s: f64,
    records: Option<&mut Vec<f64>>,
    record_out: &mut [f64; RECORD_STRIDE],
    stats: &mut ShardStats,
) -> Result<Attempt, SimError> {
    let a0 = force(ctx, table, 0, p.x, p.v, p.ng.as_deref().copied(), stats);
    let mut b = [0.0_f64; 21];
    let mut e = [0.0_f64; 21];
    let mut g = [0.0_f64; 21];

    // Estimation initiale de b : ré-expansion du polynôme précédent plus la correction précédente.
    let q = if p.first_step {
        f64::INFINITY
    } else {
        dt / p.dt_prev_s
    };
    let predicted = !(p.first_step || !(q > 0.0 && q <= MAX_PREDICTION_RATIO));
    if predicted {
        let q2 = q * q;
        let q3 = q2 * q;
        let q4 = q2 * q2;
        let q5 = q4 * q;
        let q6 = q3 * q3;
        let q7 = q6 * q;
        for c in 0..3 {
            let bp = &p.b_prev;
            let (p0, p1, p2, p3) = (bp[c], bp[3 + c], bp[6 + c], bp[9 + c]);
            let (p4, p5, p6) = (bp[12 + c], bp[15 + c], bp[18 + c]);
            e[c] = q * (p6 * 7.0 + p5 * 6.0 + p4 * 5.0 + p3 * 4.0 + p2 * 3.0 + p1 * 2.0 + p0);
            e[3 + c] = q2 * (p6 * 21.0 + p5 * 15.0 + p4 * 10.0 + p3 * 6.0 + p2 * 3.0 + p1);
            e[6 + c] = q3 * (p6 * 35.0 + p5 * 20.0 + p4 * 10.0 + p3 * 4.0 + p2);
            e[9 + c] = q4 * (p6 * 35.0 + p5 * 15.0 + p4 * 5.0 + p3);
            e[12 + c] = q5 * (p6 * 21.0 + p5 * 6.0 + p4);
            e[15 + c] = q6 * (p6 * 7.0 + p5);
            e[18 + c] = q7 * p6;
        }
        for k in 0..21 {
            b[k] = e[k] + p.be_prev[k];
        }
        for k in 0..7 {
            for c in 0..3 {
                let mut s = 0.0;
                for j in k..7 {
                    s += B_TO_G[k * 7 + j] * b[3 * j + c];
                }
                g[3 * k + c] = s;
            }
        }
    }

    let mut previous_error = f64::INFINITY;
    let mut iterations = 0_u64;
    for iter in 1..=ctx.corrector_max_iterations {
        let error = iterate(ctx, table, p, dt, a0, &mut b, &mut g, stats);
        iterations = u64::from(iter);
        if !error.is_finite() {
            return Err(SimError::Integration(FINITE_ERROR.into()));
        }
        if iter >= 2 && error < ctx.corrector_threshold {
            break;
        }
        if iter >= 3 && error >= previous_error {
            break;
        }
        previous_error = error;
    }

    // PRS23 sur cette particule seule.
    let (mut s2, mut s3, mut s4) = (0.0, 0.0, 0.0);
    let inv_dt = 1.0 / dt;
    let inv_dt2 = inv_dt * inv_dt;
    for c in 0..3 {
        let (b0, b1, b2, b3) = (b[c], b[3 + c], b[6 + c], b[9 + c]);
        let (b4, b5, b6) = (b[12 + c], b[15 + c], b[18 + c]);
        let y2 = a0[c] + (b0 + b1 + b2 + b3 + b4 + b5 + b6);
        let y3 = (b0 + 2.0 * b1 + 3.0 * b2 + 4.0 * b3 + 5.0 * b4 + 6.0 * b5 + 7.0 * b6) * inv_dt;
        let y4 = (2.0 * b1 + 6.0 * b2 + 12.0 * b3 + 20.0 * b4 + 30.0 * b5 + 42.0 * b6) * inv_dt2;
        s2 += y2 * y2;
        s3 += y3 * y3;
        s4 += y4 * y4;
    }
    let dt_mag = dt.abs();
    let growth_cap = dt_plan.abs() / ctx.safety_factor;
    let dt_new = if s2 > 0.0 && s2.is_finite() {
        let tau2 = (2.0 * s2) / (s3 + s2.sqrt() * s4.sqrt());
        let d = (ctx.prs_factor * tau2.sqrt())
            .min(growth_cap)
            .min(ctx.dt_max_s);
        if !(d > 0.0) {
            return Err(SimError::Integration(FINITE_ERROR.into()));
        }
        d
    } else {
        growth_cap.min(ctx.dt_max_s)
    };
    // Le rejet est jugé sur le pas réellement fait ; la croissance est bornée sur le pas prévu.
    if dt_new < ctx.safety_factor * dt_mag {
        return Ok(Attempt::Rejected(dt_new));
    }

    // Accepter : enregistrer le sous-pas (avant que l'état ne bouge), puis avancer en sommation compensée.
    let v0 = p.v;
    fill_record(record_out, t_rel_s, dt, p, a0, &b);
    if let Some(records) = records {
        records.extend_from_slice(record_out);
    }
    for c in 0..3 {
        let a = a0[c];
        let (b0, b1, b2, b3) = (b[c], b[3 + c], b[6 + c], b[9 + c]);
        let (b4, b5, b6) = (b[12 + c], b[15 + c], b[18 + c]);
        let v_series = a
            + (b0 / 2.0
                + (b1 / 3.0 + (b2 / 4.0 + (b3 / 5.0 + (b4 / 6.0 + (b5 / 7.0 + b6 / 8.0))))));
        let x_series = a / 2.0
            + (b0 / 6.0
                + (b1 / 12.0 + (b2 / 20.0 + (b3 / 30.0 + (b4 / 42.0 + (b5 / 56.0 + b6 / 72.0))))));
        let dtv = dt * v0[c];
        kahan_add(&mut p.x[c], &mut p.cs_x[c], dtv);
        kahan_add(&mut p.x[c], &mut p.cs_x[c], dt * (dt * x_series));
        let correction = two_product_error(dt, v0[c], dtv) - dt * p.cs_v[c];
        kahan_add(&mut p.x[c], &mut p.cs_x[c], correction);
        kahan_add(&mut p.v[c], &mut p.cs_v[c], dt * v_series);
    }
    for k in 0..21 {
        p.be_prev[k] = if predicted { b[k] - e[k] } else { 0.0 };
        p.b_prev[k] = b[k];
    }
    p.dt_prev_s = dt;
    p.first_step = false;
    p.dt_suggested_s = dt_new;
    stats.steps += 1;
    stats.iterations += iterations;
    stats.max_substep_s = stats.max_substep_s.max(dt_mag);
    stats.min_substep_s = stats.min_substep_s.min(dt_mag);
    Ok(Attempt::Accepted)
}

/// Une passe prédicteur-correcteur sur les 7 nœuds ; renvoie `max|db_6| / max|a|` de cette particule.
#[allow(clippy::too_many_arguments)]
fn iterate(
    ctx: &StepContext,
    table: &NodeTable,
    p: &ParticleState,
    dt: f64,
    a0: [f64; 3],
    b: &mut [f64; 21],
    g: &mut [f64; 21],
    stats: &mut ShardStats,
) -> f64 {
    let mut max_db6 = 0.0_f64;
    let mut max_acc = 0.0_f64;
    for n in 1..=7 {
        let h = H[n];
        let dth = dt * h;
        let (mut xn, mut vn) = ([0.0; 3], [0.0; 3]);
        for c in 0..3 {
            let a = a0[c];
            let (b0, b1, b2, b3) = (b[c], b[3 + c], b[6 + c], b[9 + c]);
            let (b4, b5, b6) = (b[12 + c], b[15 + c], b[18 + c]);
            let v_series = a + h
                * (b0 / 2.0
                    + h * (b1 / 3.0
                        + h * (b2 / 4.0
                            + h * (b3 / 5.0 + h * (b4 / 6.0 + h * (b5 / 7.0 + h * (b6 / 8.0)))))));
            let x_series = a / 2.0
                + h * (b0 / 6.0
                    + h * (b1 / 12.0
                        + h * (b2 / 20.0
                            + h * (b3 / 30.0
                                + h * (b4 / 42.0 + h * (b5 / 56.0 + h * (b6 / 72.0)))))));
            vn[c] = p.v[c] + dth * v_series;
            xn[c] = p.x[c] + dth * (p.v[c] + dth * x_series);
        }
        let acc = force(ctx, table, n, xn, vn, p.ng.as_deref().copied(), stats);
        let h_inv = H_INV[n];
        for c in 0..3 {
            let mut t = (acc[c] - a0[c]) * h_inv;
            for m in 1..n {
                t = (t - g[3 * (m - 1) + c]) * R_INV[8 * n + m];
            }
            let dg = t - g[3 * (n - 1) + c];
            g[3 * (n - 1) + c] = t;
            for j in 0..n {
                b[3 * j + c] += dg * G_TO_B[j * 7 + (n - 1)];
            }
            if n == 7 {
                let adg = dg.abs();
                if !(adg <= max_db6) {
                    max_db6 = adg;
                }
                let aa = acc[c].abs();
                if !(aa <= max_acc) {
                    max_acc = aa;
                }
            }
        }
    }
    // Recalcul de b = c g depuis les différences divisées de la passe (même raisonnement que `Core::refresh_b`).
    for c in 0..3 {
        for j in 0..7 {
            let mut sum = 0.0;
            for k in j..7 {
                sum += G_TO_B[j * 7 + k] * g[3 * k + c];
            }
            b[3 * j + c] = sum;
        }
    }
    if max_acc > 0.0 {
        max_db6 / max_acc
    } else {
        max_db6
    }
}

/// Indice et validité de la table partagée d'un pas complet du niveau `level` partant du point de grille `t_rel_s`.
fn shared_slot(ctx: &StepContext, level: u32, t_rel_s: f64, dt_level_s: f64) -> (usize, i64) {
    let block = (t_rel_s / ctx.dt_max_s).floor();
    let k = ((t_rel_s - block * ctx.dt_max_s) / dt_level_s).round();
    ((1_usize << level) + k as usize, block as i64)
}

/// Table partagée du niveau `level` partant du point de grille `t_rel_s` : construite si elle n'est pas valide pour
/// l'époque et le bloc courants.
fn shared_table<'a>(
    ctx: &StepContext,
    scratch: &'a mut ShardScratch,
    level: u32,
    t_rel_s: f64,
    dt_level_s: f64,
    stats: &mut ShardStats,
) -> Result<&'a NodeTable, SimError> {
    let (slot, block) = shared_slot(ctx, level, t_rel_s, dt_level_s);
    if scratch.stamp[slot] != ctx.epoch || scratch.block[slot] != block {
        fill_table(ctx, &mut scratch.tables[slot], t_rel_s, dt_level_s, stats)?;
        scratch.stamp[slot] = ctx.epoch;
        scratch.block[slot] = block;
    }
    Ok(&scratch.tables[slot])
}

/// Gèle `p` à `t_rel_s` si sa sphère recouvre déjà celle d'un corps massif (départ en recouvrement, sans pas à faire :
/// apparition à l'instant commun). Sans effet si elle est déjà en contact.
///
/// # Errors
/// Anneau ne couvrant pas `t_rel_s`.
pub fn check_contact_at(
    ctx: &StepContext,
    scratch: &mut ShardScratch,
    p: &mut ParticleState,
    t_rel_s: f64,
) -> Result<(), SimError> {
    if p.contact.is_some() {
        return Ok(());
    }
    let scan = scan_encounters(ctx, p, t_rel_s, &mut scratch.candidates)?;
    if let Some(body) = scan.contact_body {
        freeze_in_place(p, t_rel_s, body);
    }
    Ok(())
}

/// Propage la particule `p` de `t_start_rel_s` à `t_end_rel_s` (temps relatifs à `t_g`) avec autant de sous-pas que
/// son propre critère l'exige, dans le sens `dir`. `records` reçoit la sortie dense visuelle (absente en sens
/// `Backward`).
///
/// Contacts (lot P6b), SENS AVANT seulement : au début de chaque sous-pas, un recouvrement `d <= R_j + R_p` gèle la
/// particule à cet instant ; après chaque sous-pas accepté, le premier franchissement de `R_j + R_p` dans le sous-pas
/// la gèle dans son état au contact ([`detect_in_substep`]). Une particule déjà gelée ne fait plus de pas. En sens
/// arrière la propagation ne s'arrête jamais (la visée remonte depuis une surface).
///
/// # Errors
/// Anneau ne couvrant pas un nœud, valeur non finie, trop de rejets.
#[allow(clippy::too_many_arguments)]
pub fn propagate_particle(
    ctx: &StepContext,
    scratch: &mut ShardScratch,
    p: &mut ParticleState,
    _index: usize,
    t_start_rel_s: f64,
    t_end_rel_s: f64,
    dir: Direction,
    mut records: Option<&mut Vec<f64>>,
    stats: &mut ShardStats,
) -> Result<(), SimError> {
    if p.contact.is_some() {
        return Ok(());
    }
    let forward = dir == Direction::Forward;
    let mut record = [0.0_f64; RECORD_STRIDE];
    let mut t = t_start_rel_s;
    let mut rejections = 0_u32;
    if p.dt_suggested_s == 0.0 {
        p.dt_suggested_s = trial_step_s(ctx, p, t)?;
    }
    let running = |t: f64| match dir {
        Direction::Forward => t < t_end_rel_s,
        Direction::Backward => t > t_end_rel_s,
    };
    while running(t) {
        // Une tentative de sous-pas, acceptée ou rejetée ; sans limite posée, rien n'est lu ni écrit.
        if let Some(work) = ctx.work {
            work.charge_substep()?;
        }
        let scan = scan_encounters(ctx, p, t, &mut scratch.candidates)?;
        if let (true, Some(body)) = (forward, scan.contact_body) {
            freeze_in_place(p, t, body);
            return Ok(());
        }
        let dt_vis = p.dt_suggested_s.min(scan.limit_s).min(ctx.dt_max_s);
        let mut level = choose_level(ctx.dt_max_s, dt_vis, ctx.level_max);
        if let Some(caps) = &ctx.pair_caps {
            level = caps.level(t, ctx.dt_max_s, level, ctx.level_max, dir);
        }
        let dt_level = level_step_s(ctx.dt_max_s, level);
        let t_natural = step_end_rel_s(t, dt_level, dir);
        let t_fin = match dir {
            Direction::Forward => t_natural.min(t_end_rel_s),
            Direction::Backward => t_natural.max(t_end_rel_s),
        };
        let (dt, dt_plan) = (t_fin - t, t_natural - t);
        let shared =
            forward && level <= ctx.shared_level_max && t_fin == t_natural && dt_plan == dt_level;
        let table = if shared {
            shared_table(ctx, scratch, level, t, dt_level, stats)?
        } else {
            fill_table(ctx, &mut scratch.private, t, dt, stats)?;
            &scratch.private
        };
        let attempt = try_step(
            ctx,
            table,
            p,
            dt,
            dt_plan,
            t,
            records.as_deref_mut(),
            &mut record,
            stats,
        )?;
        match attempt {
            Attempt::Accepted => {
                if forward
                    && let Some(found) =
                        detect_in_substep(ctx, &record, p.x, &p.props, &scratch.candidates)?
                {
                    freeze(p, &found);
                    return Ok(());
                }
                if forward {
                    detect_tidal_entries(
                        ctx,
                        &record,
                        p.x,
                        &p.props,
                        &scratch.candidates,
                        &mut p.tidal_entries,
                    )?;
                }
                t = t_fin;
                // La borne limite les rejets CONSÉCUTIFS d'un même sous-pas, pas leur total sur le bloc.
                rejections = 0;
            }
            Attempt::Rejected(proposed) => {
                rejections += 1;
                stats.rejections += 1;
                if rejections > MAX_REJECTIONS_PER_STEP {
                    return Err(SimError::Integration(
                        "sous-pas de masse-test rejeté trop de fois".into(),
                    ));
                }
                p.dt_suggested_s = proposed;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod position_only_tests {
    use super::{RECORD_STRIDE, eval_record, eval_record_position};

    /// D94 étape A : la position seule rend les bits de `eval_record` (même expression), sur des enregistrements et des
    /// `h` variés, y compris les bornes 0 et 1.
    #[test]
    fn position_only_is_bit_identical_to_eval_record() {
        let mut s = 0x9E37_79B9_7F4A_7C15_u64;
        let mut next = || {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s >> 11) as f64 / (1_u64 << 53) as f64
        };
        for _ in 0..2000 {
            let mut rec = [0.0; RECORD_STRIDE];
            for r in &mut rec {
                *r = (next() - 0.5) * 1e7;
            }
            rec[1] = 1.0 + next() * 1e5;
            for h in [0.0, 1.0, next(), next(), next()] {
                let (x, _) = eval_record(&rec, h);
                let p = eval_record_position(&rec, h);
                for c in 0..3 {
                    assert_eq!(x[c].to_bits(), p[c].to_bits());
                }
            }
        }
    }
}
