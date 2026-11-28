//! Cœur de l'intégrateur IAS15 : état, tampons de travail et pas (prédicteur, correcteur, contrôle PRS23).
//! Voir `ias15.rs` pour le schéma, les références et la règle de mutation sur place (règle 5).
//! Lot P1, porté du prototype (`feat/proto-departage`) ; seul le modèle de forces change (`ForceModel` du contrat).
// Comparaisons `!(x > y)` volontairement sensibles au NaN (parité avec le TS) ; indices = arithmétique de pas.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use crate::coefficients::{B_TO_G, G_TO_B, H, H_INV, R_INV};
use crate::compensated_sum::{kahan_add, two_product_error};
use crate::constants::{DAY_S, JULIAN_YEAR_S};
use crate::det_math;
use crate::forces::{ForceModel, ForceScratch, accelerations};
use crate::forces_zonal::{MAX_ZONAL_BODIES, Poles, ZonalField};
use std::sync::Arc;

use crate::state::SimError;
use crate::step_polynomial::StepPolynomial;

/// Pas d'essai initial : 0,01 j (modele-dynamique.md, proposition).
const DEFAULT_DT_TRIAL_S: f64 = 0.01 * DAY_S;
/// Itérations maximales du correcteur (R&S 2015 § 2.2).
const MAX_ITERATIONS: usize = 12;
/// Seuil de convergence de `max|db_6| / max|a|` (R&S 2015 éq. 8).
const CONVERGENCE_THRESHOLD: f64 = 1e-16;
/// Facteur de sécurité du contrôle de pas : rejet en dessous, croissance bornée par 1/facteur (PRS23, note 4).
const STEP_SAFETY_FACTOR: f64 = 0.25;
/// Pas de prédiction de b si le pas croît de plus que ce rapport.
const MAX_PREDICTION_RATIO: f64 = 20.0;
/// 7!
const FACTORIAL_7: f64 = 5040.0;
/// Pas maximal : une année julienne (jamais contraignant pour le système solaire).
const DT_MAX_S: f64 = JULIAN_YEAR_S;

const FINITE_ERROR: &str =
    "valeur non finie dans l'itération du correcteur (corps confondus ou état invalide)";

/// Accélération supplémentaire ajoutée à celle du noyau (`ForceModel`) : prototype B0 des sous-systèmes (ADR-0029 § 1,
/// `subsystem/`). L'objet vit le temps d'un pas (il emprunte l'anneau global et fixe le pôle au début du pas) ; sans lui
/// (`None`), le chemin est celui d'avant, bit à bit.
pub(crate) trait ExtraForce {
    /// Ajoute à `acc` (entrelacé, déjà rempli par le noyau) l'accélération supplémentaire des corps `pos`, `vel`
    /// à l'instant `t_tdb_s`. Une valeur non finie dans `acc` fait échouer le correcteur (`FINITE_ERROR`).
    fn add(&self, t_tdb_s: f64, gm: &[f64], pos: &[f64], vel: &[f64], acc: &mut [f64]);
}

/// État intégrateur complet et tampons de travail (clonable : c'est le contenu d'un `Ias15Snapshot`).
#[derive(Debug, Clone)]
pub(crate) struct Core {
    pub(crate) eps: f64,
    /// Noyau et 1PN, fixés au `reset` (le primaire est le corps `PRIMARY_BODY_INDEX`).
    pub(crate) model: ForceModel,
    pub(crate) prs_factor: f64,
    pub(crate) len: usize,
    pub(crate) gm: Vec<f64>,
    pub(crate) pos: Vec<f64>,
    pub(crate) vel: Vec<f64>,
    pub(crate) cs_pos: Vec<f64>,
    pub(crate) cs_vel: Vec<f64>,
    /// Polynôme du pas (dernier ou en cours) ; `poly.b` sert aussi de tableau de travail du correcteur.
    pub(crate) poly: StepPolynomial,
    pub(crate) b_prev: Vec<f64>,
    pub(crate) be_prev: Vec<f64>,
    pub(crate) e_work: Vec<f64>,
    pub(crate) g: Vec<f64>,
    pub(crate) xn: Vec<f64>,
    pub(crate) vn: Vec<f64>,
    pub(crate) acc_n: Vec<f64>,
    pub(crate) scratch: ForceScratch,
    /// Pool de fils du noyau `per-target` (partagé avec l'`Ias15` propriétaire ; absent : calcul séquentiel).
    pub(crate) pool: Option<Arc<rayon::ThreadPool>>,
    pub(crate) t_hi: f64,
    pub(crate) t_lo: f64,
    pub(crate) step_count: u64,
    pub(crate) iteration_count: u64,
    pub(crate) force_eval_count: u64,
    pub(crate) rejection_count: u64,
    pub(crate) dt_next: f64,
    pub(crate) dt_prev: f64,
    pub(crate) first_step: bool,
    pub(crate) has_poly: bool,
    pub(crate) a0_valid: bool,
    pub(crate) last_iterations: usize,
    pub(crate) proposed_dt: f64,
    pub(crate) predicted: bool,
    /// Corps aplatis (J2 / J4, lot 1b d'E1.2) : `None` = chemin d'avant, bit à bit. Partagé par `Arc` avec l'`Ias15`
    /// propriétaire et les snapshots (immuable). Pas dans le codec : voir `Ias15::set_zonal`.
    pub(crate) zonal: Option<Arc<ZonalField>>,
    /// Pôles du début du pas courant (recalculés à chaque `attempt_with`, fonction pure de l'instant de début : pas un état).
    pub(crate) zonal_poles: Poles,
}

impl Core {
    /// Octets de tas des tampons `f64` de l'état (capacités) : positions, vitesses, résidus, coefficients, polynôme
    /// du pas et tampons de travail des forces.
    pub(crate) fn heap_bytes(&self) -> usize {
        let vecs = [
            &self.gm,
            &self.pos,
            &self.vel,
            &self.cs_pos,
            &self.cs_vel,
            &self.b_prev,
            &self.be_prev,
            &self.e_work,
            &self.g,
            &self.xn,
            &self.vn,
            &self.acc_n,
            &self.poly.position_m,
            &self.poly.velocity_m_per_s,
            &self.poly.acceleration_m_per_s2,
            &self.poly.b,
        ];
        let floats: usize = vecs.iter().map(|v| v.capacity()).sum();
        (floats + self.scratch.capacity_f64()) * std::mem::size_of::<f64>()
    }

    pub(crate) fn new(
        eps: f64,
        model: ForceModel,
        len: usize,
        pool: Option<Arc<rayon::ThreadPool>>,
    ) -> Self {
        Self {
            eps,
            model,
            prs_factor: det_math::pow(FACTORIAL_7 * eps, 1.0 / 7.0),
            len,
            gm: vec![0.0; len / 3],
            pos: vec![0.0; len],
            vel: vec![0.0; len],
            cs_pos: vec![0.0; len],
            cs_vel: vec![0.0; len],
            poly: StepPolynomial::zeroed(len),
            b_prev: vec![0.0; 7 * len],
            be_prev: vec![0.0; 7 * len],
            e_work: vec![0.0; 7 * len],
            g: vec![0.0; 7 * len],
            xn: vec![0.0; len],
            vn: vec![0.0; len],
            acc_n: vec![0.0; len],
            scratch: ForceScratch::new(len / 3),
            pool,
            t_hi: 0.0,
            t_lo: 0.0,
            step_count: 0,
            iteration_count: 0,
            force_eval_count: 0,
            rejection_count: 0,
            dt_next: DEFAULT_DT_TRIAL_S,
            dt_prev: 0.0,
            first_step: true,
            has_poly: false,
            a0_valid: false,
            last_iterations: 0,
            proposed_dt: 0.0,
            predicted: false,
            zonal: None,
            zonal_poles: [[0.0; 3]; MAX_ZONAL_BODIES],
        }
    }

    /// Un essai de pas de longueur `dt`. `Ok(false)` : rejeté par PRS23 (`proposed_dt` donne le nouvel essai,
    /// seuls les tableaux de travail ont changé) ; `Ok(true)` : accepté. `exact_end` : le pas accepté finit
    /// exactement là (dernier pas raccourci de `step_to`).
    pub(crate) fn attempt(&mut self, dt: f64, exact_end: Option<f64>) -> Result<bool, SimError> {
        self.attempt_with(dt, exact_end, None)
    }

    /// [`Self::attempt`] avec une accélération supplémentaire (`extra`), évaluée au temps de chaque nœud.
    pub(crate) fn attempt_with(
        &mut self,
        dt: f64,
        exact_end: Option<f64>,
        extra: Option<&dyn ExtraForce>,
    ) -> Result<bool, SimError> {
        let len = self.len;
        if let Some(zonal) = &self.zonal {
            // Pôles évalués UNE fois au début du pas (lunes § 3.7) : pur en l'instant de début, rejets compris.
            self.zonal_poles = zonal.poles_at(self.t_hi - self.t_lo);
        }
        if !self.a0_valid {
            self.poly.position_m.copy_from_slice(&self.pos);
            self.poly.velocity_m_per_s.copy_from_slice(&self.vel);
            let model = self.model;
            accelerations(
                &mut self.scratch,
                model,
                self.pool.as_deref(),
                &self.gm,
                &self.pos,
                &self.vel,
                &mut self.poly.acceleration_m_per_s2,
            );
            if let Some(zonal) = &self.zonal {
                zonal.add_to_massive(
                    &self.zonal_poles,
                    &self.gm,
                    &self.pos,
                    &mut self.poly.acceleration_m_per_s2,
                );
            }
            if let Some(extra) = extra {
                extra.add(
                    self.t_hi - self.t_lo,
                    &self.gm,
                    &self.pos,
                    &self.vel,
                    &mut self.poly.acceleration_m_per_s2,
                );
            }
            self.force_eval_count += 1;
            self.a0_valid = true;
        }
        self.predict_coefficients(dt);

        let mut previous_error = f64::INFINITY;
        let mut iterations = 0;
        for iter in 1..=MAX_ITERATIONS {
            let error = self.iterate(dt, extra);
            iterations = iter;
            if !error.is_finite() {
                return Err(SimError::Integration(FINITE_ERROR.into()));
            }
            if iter >= 2 && error < CONVERGENCE_THRESHOLD {
                break;
            }
            if iter >= 3 && error >= previous_error {
                break;
            }
            previous_error = error;
        }
        self.last_iterations = iterations;

        let dt_new = self.next_step_size(dt)?;
        if dt_new < STEP_SAFETY_FACTOR * dt {
            self.proposed_dt = dt_new;
            return Ok(false);
        }

        // Accepter : avance positions et vitesses en sommation compensée (h = 1 des éq. 6-7 de R&S).
        let b = &self.poly.b;
        let a0 = &self.poly.acceleration_m_per_s2;
        let v0 = &self.poly.velocity_m_per_s;
        for i in 0..len {
            let a = a0[i];
            let (b0, b1, b2, b3) = (b[i], b[len + i], b[2 * len + i], b[3 * len + i]);
            let (b4, b5, b6) = (b[4 * len + i], b[5 * len + i], b[6 * len + i]);
            let v_series = a
                + (b0 / 2.0
                    + (b1 / 3.0 + (b2 / 4.0 + (b3 / 5.0 + (b4 / 6.0 + (b5 / 7.0 + b6 / 8.0))))));
            let x_series = a / 2.0
                + (b0 / 6.0
                    + (b1 / 12.0
                        + (b2 / 20.0 + (b3 / 30.0 + (b4 / 42.0 + (b5 / 56.0 + b6 / 72.0))))));
            // x += dt v0 + dt^2 x_series, avec dt v0 scindé exactement (TwoProduct) et le terme de compensation de
            // la vitesse inclus, chaque partie ajoutée avec compensation de Kahan.
            let dtv = dt * v0[i];
            kahan_add(&mut self.pos[i], &mut self.cs_pos[i], dtv);
            kahan_add(&mut self.pos[i], &mut self.cs_pos[i], dt * (dt * x_series));
            let correction = two_product_error(dt, v0[i], dtv) - dt * self.cs_vel[i];
            kahan_add(&mut self.pos[i], &mut self.cs_pos[i], correction);
            kahan_add(&mut self.vel[i], &mut self.cs_vel[i], dt * v_series);
        }
        self.poly.t0_tdb_s = self.t_hi;
        self.poly.dt_s = dt;
        if let Some(t_end) = exact_end {
            self.t_hi = t_end;
            self.t_lo = 0.0;
        } else {
            let y = dt - self.t_lo;
            let s = self.t_hi + y;
            self.t_lo = s - self.t_hi - y;
            self.t_hi = s;
        }
        self.poly.t1_tdb_s = self.t_hi;

        // Valider l'état du prédicteur pour le pas suivant.
        if self.predicted {
            for i in 0..7 * len {
                self.be_prev[i] = self.poly.b[i] - self.e_work[i];
            }
        } else {
            self.be_prev.fill(0.0);
        }
        self.b_prev.copy_from_slice(&self.poly.b);
        self.dt_prev = dt;
        self.first_step = false;
        self.has_poly = true;
        self.a0_valid = false;
        self.step_count += 1;
        self.iteration_count += iterations as u64;
        self.dt_next = dt_new;
        Ok(true)
    }

    /// Estimation initiale de b (et de g) pour un pas de longueur `dt` : ré-expansion du polynôme précédent sur
    /// le nouveau pas plus la correction précédente ; zéros au premier pas ou pour un rapport de pas énorme.
    fn predict_coefficients(&mut self, dt: f64) {
        let len = self.len;
        let q = if self.dt_prev > 0.0 {
            dt / self.dt_prev
        } else {
            f64::INFINITY
        };
        if self.first_step || !(q <= MAX_PREDICTION_RATIO) {
            self.poly.b.fill(0.0);
            self.e_work.fill(0.0);
            self.g.fill(0.0);
            self.predicted = false;
            return;
        }
        self.predicted = true;
        let (bp, be) = (&self.b_prev, &self.be_prev);
        let (b, e) = (&mut self.poly.b, &mut self.e_work);
        let q2 = q * q;
        let q3 = q2 * q;
        let q4 = q2 * q2;
        let q5 = q4 * q;
        let q6 = q3 * q3;
        let q7 = q6 * q;
        for i in 0..len {
            let (p0, p1, p2, p3) = (bp[i], bp[len + i], bp[2 * len + i], bp[3 * len + i]);
            let (p4, p5, p6) = (bp[4 * len + i], bp[5 * len + i], bp[6 * len + i]);
            // Coefficients de F(1 + q h) en puissances de h : ré-expansion binomiale de sum b_k h^(k+1).
            let e0 = q * (p6 * 7.0 + p5 * 6.0 + p4 * 5.0 + p3 * 4.0 + p2 * 3.0 + p1 * 2.0 + p0);
            let e1 = q2 * (p6 * 21.0 + p5 * 15.0 + p4 * 10.0 + p3 * 6.0 + p2 * 3.0 + p1);
            let e2 = q3 * (p6 * 35.0 + p5 * 20.0 + p4 * 10.0 + p3 * 4.0 + p2);
            let e3 = q4 * (p6 * 35.0 + p5 * 15.0 + p4 * 5.0 + p3);
            let e4 = q5 * (p6 * 21.0 + p5 * 6.0 + p4);
            let e5 = q6 * (p6 * 7.0 + p5);
            let e6 = q7 * p6;
            e[i] = e0;
            e[len + i] = e1;
            e[2 * len + i] = e2;
            e[3 * len + i] = e3;
            e[4 * len + i] = e4;
            e[5 * len + i] = e5;
            e[6 * len + i] = e6;
            b[i] = e0 + be[i];
            b[len + i] = e1 + be[len + i];
            b[2 * len + i] = e2 + be[2 * len + i];
            b[3 * len + i] = e3 + be[3 * len + i];
            b[4 * len + i] = e4 + be[4 * len + i];
            b[5 * len + i] = e5 + be[5 * len + i];
            b[6 * len + i] = e6 + be[6 * len + i];
        }
        // g = (b -> g) b
        let g = &mut self.g;
        for k in 0..7 {
            for i in 0..len {
                let mut s = 0.0;
                for j in k..7 {
                    s += B_TO_G[k * 7 + j] * b[j * len + i];
                }
                g[k * len + i] = s;
            }
        }
    }

    /// Une passe prédicteur-correcteur sur les 7 nœuds. Renvoie `max|db_6| / max|a|` (R&S éq. 8, estimateur
    /// global), la quantité comparée au seuil de convergence.
    fn iterate(&mut self, dt: f64, extra: Option<&dyn ExtraForce>) -> f64 {
        let len = self.len;
        let mut max_db6 = 0.0_f64;
        let mut max_acc = 0.0_f64;
        for n in 1..=7 {
            let h = H[n];
            let dth = dt * h;
            {
                let b = &self.poly.b;
                let a0 = &self.poly.acceleration_m_per_s2;
                let (x0, v0) = (&self.poly.position_m, &self.poly.velocity_m_per_s);
                for i in 0..len {
                    let a = a0[i];
                    let (b0, b1, b2, b3) = (b[i], b[len + i], b[2 * len + i], b[3 * len + i]);
                    let (b4, b5, b6) = (b[4 * len + i], b[5 * len + i], b[6 * len + i]);
                    let v_series = a + h
                        * (b0 / 2.0
                            + h * (b1 / 3.0
                                + h * (b2 / 4.0
                                    + h * (b3 / 5.0
                                        + h * (b4 / 6.0 + h * (b5 / 7.0 + h * (b6 / 8.0)))))));
                    let x_series = a / 2.0
                        + h * (b0 / 6.0
                            + h * (b1 / 12.0
                                + h * (b2 / 20.0
                                    + h * (b3 / 30.0
                                        + h * (b4 / 42.0 + h * (b5 / 56.0 + h * (b6 / 72.0)))))));
                    self.vn[i] = v0[i] + dth * v_series;
                    self.xn[i] = x0[i] + dth * (v0[i] + dth * x_series);
                }
            }
            let model = self.model;
            accelerations(
                &mut self.scratch,
                model,
                self.pool.as_deref(),
                &self.gm,
                &self.xn,
                &self.vn,
                &mut self.acc_n,
            );
            if let Some(zonal) = &self.zonal {
                zonal.add_to_massive(&self.zonal_poles, &self.gm, &self.xn, &mut self.acc_n);
            }
            if let Some(extra) = extra {
                extra.add(
                    (self.t_hi - self.t_lo) + dth,
                    &self.gm,
                    &self.xn,
                    &self.vn,
                    &mut self.acc_n,
                );
            }
            self.force_eval_count += 1;
            let h_inv = H_INV[n];
            let row = (n - 1) * len;
            let a0 = &self.poly.acceleration_m_per_s2;
            let (b, g) = (&mut self.poly.b, &mut self.g);
            for i in 0..len {
                // Différence divisée g_n depuis les forces aux nœuds 0..n (R&S éq. 5).
                let mut t = (self.acc_n[i] - a0[i]) * h_inv;
                for m in 1..n {
                    t = (t - g[(m - 1) * len + i]) * R_INV[8 * n + m];
                }
                let dg = t - g[row + i];
                g[row + i] = t;
                for j in 0..n {
                    b[j * len + i] += dg * G_TO_B[j * 7 + (n - 1)];
                }
                if n == 7 {
                    let adg = dg.abs();
                    // `!(<=)` : un NaN se propage (sinon `>` l'ignorerait et un pas NaN serait accepté).
                    if !(adg <= max_db6) {
                        max_db6 = adg;
                    }
                    let aa = self.acc_n[i].abs();
                    if !(aa <= max_acc) {
                        max_acc = aa;
                    }
                }
            }
        }
        self.refresh_b();
        if max_acc > 0.0 {
            max_db6 / max_acc
        } else {
            max_db6
        }
    }

    /// Reconstruit `b_j = sum_k c_jk g_k` depuis les différences divisées de la passe (les sept g_k viennent
    /// d'être recalculés). La mise à jour incrémentale conserve `b - c g` ; l'estimation initiale (b prédit,
    /// g = d b arrondi) laisserait un résidu b0 - c g0 ~ 1e-16 |b|, identique à chaque pas sur une orbite
    /// circulaire : erreur de vitesse cohérente (modele-dynamique.md, « Recalcul de b en fin de passe »).
    fn refresh_b(&mut self) {
        let len = self.len;
        let (b, g) = (&mut self.poly.b, &self.g);
        for i in 0..len {
            for j in 0..7 {
                let mut sum = 0.0;
                for k in j..7 {
                    sum += G_TO_B[j * 7 + k] * g[k * len + i];
                }
                b[j * len + i] = sum;
            }
        }
    }

    /// Pas PRS23 depuis le polynôme convergé (modele-dynamique.md, Pham et al. 2024 éq. 15-17) : dérivées de
    /// l'accélération en fin de pas, par corps, minimum de tau sur les corps.
    fn next_step_size(&self, dt: f64) -> Result<f64, SimError> {
        let len = self.len;
        let b = &self.poly.b;
        let a0 = &self.poly.acceleration_m_per_s2;
        let inv_dt = 1.0 / dt;
        let inv_dt2 = inv_dt * inv_dt;
        let mut min_tau2 = f64::INFINITY;
        for body in (0..len).step_by(3) {
            let (mut s2, mut s3, mut s4) = (0.0, 0.0, 0.0);
            for c in 0..3 {
                let i = body + c;
                let (b0, b1, b2, b3) = (b[i], b[len + i], b[2 * len + i], b[3 * len + i]);
                let (b4, b5, b6) = (b[4 * len + i], b[5 * len + i], b[6 * len + i]);
                let y2 = a0[i] + (b0 + b1 + b2 + b3 + b4 + b5 + b6);
                let y3 =
                    (b0 + 2.0 * b1 + 3.0 * b2 + 4.0 * b3 + 5.0 * b4 + 6.0 * b5 + 7.0 * b6) * inv_dt;
                let y4 =
                    (2.0 * b1 + 6.0 * b2 + 12.0 * b3 + 20.0 * b4 + 30.0 * b5 + 42.0 * b6) * inv_dt2;
                s2 += y2 * y2;
                s3 += y3 * y3;
                s4 += y4 * y4;
            }
            if !(s2 > 0.0) || !s2.is_finite() {
                continue;
            }
            let tau2 = (2.0 * s2) / (s3 + s2.sqrt() * s4.sqrt());
            if tau2 < min_tau2 {
                min_tau2 = tau2;
            }
        }
        if min_tau2 == f64::INFINITY {
            return Ok((dt / STEP_SAFETY_FACTOR).min(DT_MAX_S));
        }
        let dt_new = self.prs_factor * min_tau2.sqrt();
        if !(dt_new > 0.0) {
            return Err(SimError::Integration(FINITE_ERROR.into()));
        }
        Ok(dt_new.min(dt / STEP_SAFETY_FACTOR).min(DT_MAX_S))
    }
}
