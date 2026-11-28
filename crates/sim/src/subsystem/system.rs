//! Construction d'un sous-système de production (ADR-0029 § 1, lunes-et-aplatissement.md § 3 et § 4) : [`SubsystemSpec`]
//! réunit ce que le global et les données fournissent, [`SubsystemSpec::into_init`] le valide et le range dans un
//! [`SubsystemInit`] que `SubsystemIntegrator::new` consomme.
//!
//! # Ce que porte une spécification
//!
//! - l'indice du barycentre B dans l'état global (le sous-système n'en copie ni la position ni la vitesse : il les lit sur
//!   le polynôme du global, en sens unique) ;
//! - les états `rho`, `drho` des membres dans le repère barycentrique du système (planète effective en tête, puis les
//!   lunes dans l'ordre du hachage D7), avec `sum mu_k rho_k = 0` à l'arrondi (`TOL-60`) ;
//! - les GM : planète seule (amplitude du zonal et de la figure), planète effective (planète et lunes repliées : masse du
//!   point qui encaisse les réactions) et lunes ;
//! - `R_ref`, `J2`, `J4` de la planète et `ΔJ2`, `ΔJ4` des lunes repliées (§ 3.5), vus par les seuls membres ;
//! - le pôle IAU ([`IauPole`], le même type que celui du global), la figure propre des lunes (§ 3.4), le 1PN de la planète
//!   (§ 3.6).
//!
//! Les valeurs viennent de `pandora-data` (`SubsystemBodies`, grille `ephemeris-subsystems`) : `sim` ne les connaît pas et
//! n'en invente aucune.

use std::sync::Arc;

use crate::iau_pole::IauPole;
use crate::state::SimError;

use super::integrator::SubsystemInit;
use super::model::SystemModel;

/// Nombre maximal de lunes d'un système (le noyau d'un sous-système a 8 corps au plus, planète comprise).
pub const MAX_MOONS: usize = 7;

/// Données de construction d'un sous-système à l'instant `t0_tdb_s`.
#[derive(Debug, Clone, PartialEq)]
pub struct SubsystemSpec {
    /// Nom du système (diagnostic).
    pub name: String,
    /// Indice du barycentre B dans l'état global.
    pub barycentre: usize,
    /// GM de la planète seule, m^3/s^2 : amplitude du zonal et de la figure (§ 3.3, § 3.4).
    pub mu_planet_alone_m3_per_s2: f64,
    /// GM de la planète effective (planète et lunes repliées), m^3/s^2 : masse de la planète dans l'intégration.
    pub mu_planet_effective_m3_per_s2: f64,
    /// GM des lunes membres, m^3/s^2, dans l'ordre du hachage.
    pub member_gm_m3_per_s2: Vec<f64>,
    /// Rayon de référence des harmoniques, m.
    pub r_ref_m: f64,
    /// J2 et J4 de la planète (non normalisés).
    pub j2: f64,
    pub j4: f64,
    /// `ΔJ2`, `ΔJ4` des lunes repliées retenues (§ 3.5) : ajoutés à J2, J4 pour les membres seulement.
    pub delta_j2: f64,
    pub delta_j4: f64,
    /// Pôle de la planète, évalué au début de chaque pas du sous-système (§ 3.7).
    pub pole: IauPole,
    /// Par lune membre : `K_s = R_s^2 (J2_s / 2 + 3 C22_s)`, m^2, 0 sans figure propre (§ 3.4).
    pub figure_k_m2: Vec<f64>,
    /// 1PN de la planète sur ses lunes (§ 3.6).
    pub planet_1pn: bool,
    /// États barycentriques des membres, planète effective d'abord : positions m, vitesses m/s.
    pub rho_m: Vec<[f64; 3]>,
    pub drho_m_per_s: Vec<[f64; 3]>,
    /// Instant des états, s TDB.
    pub t0_tdb_s: f64,
    /// Tolérance IAS15 (`constants::DEFAULT_EPS` en production).
    pub eps: f64,
}

impl SubsystemSpec {
    /// GM du système, `mu_S` : somme de gauche à droite de la planète effective puis des lunes. C'est le GM que le global
    /// donne à B (ADR-0029 § 1) ; l'ordre est celui de `SubsystemSet::check_global_gm`.
    pub fn system_gm_m3_per_s2(&self) -> f64 {
        let mut sum = self.mu_planet_effective_m3_per_s2;
        for mu in &self.member_gm_m3_per_s2 {
            sum += mu;
        }
        sum
    }

    /// `sum mu_k rho_k = 0` et `sum mu_k drho_k = 0` à l'arrondi : `TOL-60` (b), `|Σ μ_k ρ_k| / μ_S <= 4 ulp(max_k |ρ_k|)` par
    /// composante, idem en vitesse (`docs/physics/tolerances.md`). Le barycentre du système est l'origine du repère
    /// (lunes-et-aplatissement.md § 3.1) : un décalage plus grand fausserait le forçage et l'invariant de `TOL-79`.
    fn check_barycentre_at_origin(&self) -> Result<(), SimError> {
        let mut gm = vec![self.mu_planet_effective_m3_per_s2];
        gm.extend_from_slice(&self.member_gm_m3_per_s2);
        let mu_s: f64 = gm.iter().sum();
        for (what, states) in [("positions", &self.rho_m), ("vitesses", &self.drho_m_per_s)] {
            let max = states
                .iter()
                .map(|s| (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]).sqrt())
                .fold(0.0_f64, f64::max);
            let bound = 4.0 * (f64::from_bits(max.to_bits() + 1) - max);
            for c in 0..3 {
                let mut sum = 0.0;
                for (m, s) in states.iter().enumerate() {
                    sum += gm[m] * s[c];
                }
                let offset = (sum / mu_s).abs();
                // Écrit en positif : un NaN ne passe jamais.
                let ok = offset <= bound;
                if !ok {
                    return Err(invalid(
                        &self.name,
                        &format!(
                            "barycentre hors de l'origine (TOL-60 b) : {what}, composante {c}, {offset:e} > {bound:e}"
                        ),
                    ));
                }
            }
        }
        Ok(())
    }

    /// Valide la spécification et la range pour [`SubsystemIntegrator::new`](super::SubsystemIntegrator::new).
    ///
    /// # Errors
    /// `SimError::Invalid` : nombre de lunes hors de `1..=7`, longueurs incohérentes, valeur non finie, GM négatif ou
    /// planète effective plus légère que la planète seule, `R_ref` non positif, `eps` ou `t0` invalide, barycentre du système
    /// hors de l'origine au-delà de `TOL-60` (b).
    pub fn into_init(self) -> Result<SubsystemInit, SimError> {
        let moons = self.member_gm_m3_per_s2.len();
        if !(1..=MAX_MOONS).contains(&moons) {
            return Err(invalid(&self.name, "de 1 à 7 lunes"));
        }
        if self.rho_m.len() != moons + 1
            || self.drho_m_per_s.len() != moons + 1
            || self.figure_k_m2.len() != moons
        {
            return Err(invalid(
                &self.name,
                "un état par membre (planète comprise) et une figure par lune",
            ));
        }
        let finite = |v: &[f64]| v.iter().all(|x| x.is_finite());
        let scalars = [
            self.mu_planet_alone_m3_per_s2,
            self.mu_planet_effective_m3_per_s2,
            self.r_ref_m,
            self.j2,
            self.j4,
            self.delta_j2,
            self.delta_j4,
        ];
        let states_finite = self
            .rho_m
            .iter()
            .chain(&self.drho_m_per_s)
            .all(|s| finite(s));
        if !(finite(&scalars)
            && finite(&self.member_gm_m3_per_s2)
            && finite(&self.figure_k_m2)
            && states_finite)
        {
            return Err(invalid(&self.name, "valeur non finie"));
        }
        if !(self.mu_planet_alone_m3_per_s2 > 0.0
            && self.mu_planet_effective_m3_per_s2 >= self.mu_planet_alone_m3_per_s2
            && self.member_gm_m3_per_s2.iter().all(|mu| *mu >= 0.0)
            && self.r_ref_m > 0.0)
        {
            return Err(invalid(
                &self.name,
                "GM positifs, planète effective au moins aussi lourde que la planète seule, R_ref > 0",
            ));
        }
        if !(self.eps.is_finite() && self.eps > 0.0 && self.t0_tdb_s.is_finite()) {
            return Err(invalid(&self.name, "eps ou t0 invalide"));
        }
        self.check_barycentre_at_origin()?;
        let mut gm = Vec::with_capacity(moons + 1);
        gm.push(self.mu_planet_effective_m3_per_s2);
        gm.extend_from_slice(&self.member_gm_m3_per_s2);
        // Figure : pas de slot pour la planète dans la spécification, un slot nul en tête dans le modèle.
        let mut figure_k_m2 = Vec::with_capacity(moons + 1);
        figure_k_m2.push(0.0);
        figure_k_m2.extend_from_slice(&self.figure_k_m2);
        let model = Arc::new(SystemModel {
            name: self.name,
            mu_planet_alone_m3_per_s2: self.mu_planet_alone_m3_per_s2,
            r_ref_m: self.r_ref_m,
            // Membres : J_n de la planète plus ΔJ_n des repliées (§ 3.5). Les masses-tests ne les voient pas : la règle P-B
            // du monde (lot 1d) lit J2, J4 de la planète seule.
            j2_members: self.j2 + self.delta_j2,
            j4_members: self.j4 + self.delta_j4,
            pole: self.pole,
            figure_k_m2,
            planet_1pn: self.planet_1pn,
        });
        Ok(SubsystemInit {
            model,
            barycentre: self.barycentre,
            gm_m3_per_s2: gm,
            rho_m: self.rho_m,
            drho_m_per_s: self.drho_m_per_s,
            t0_tdb_s: self.t0_tdb_s,
            eps: self.eps,
        })
    }
}

fn invalid(name: &str, what: &str) -> SimError {
    SimError::Invalid(format!("sous-système {name} : {what}"))
}
