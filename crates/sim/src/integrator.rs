//! Interface commune des intégrateurs (ENF-10, CA-28), lot P1.
//!
//! Tout ce qui consomme un intégrateur (`runner`, `bench`, `world::NBodyRegion<I>`) est générique sur
//! [`Integrator`] : brancher un second intégrateur = écrire un `impl Integrator`, sans toucher au reste (CA-28,
//! preuve : `tests/second_integrator.rs`).

use std::sync::Arc;

use crate::forces::ForceModel;
use crate::forces_zonal::ZonalField;
use crate::ias15::StepResult;
use crate::state::{SimError, State};
use crate::step_polynomial::StepPolynomial;
use crate::subsystem::BlockSystem;

/// Interface commune ENF-10 / CA-28.
pub trait Integrator: Send {
    /// État interne complet (t, x, v et résidus, b, e, dt, compteurs, premier pas).
    type Snapshot: Clone + Send + 'static;
    /// Initialise l'intégrateur à l'état `initial` (le corps 0 est l'étoile primaire) avec le modèle de forces.
    fn reset(&mut self, initial: &State, forces: ForceModel) -> Result<(), SimError>;
    /// Un pas accepté, qui ne dépasse jamais `t_tdb_s` (EF-14). Une cible lointaine (`+inf` compris) donne le pas
    /// naturel de l'intégrateur : c'est ainsi que le `runner` et [`step_natural`] avancent sans couper de pas.
    fn step_toward(&mut self, t_tdb_s: f64) -> Result<StepResult, SimError>;
    fn time_tdb_s(&self) -> f64;
    fn state(&self) -> State;
    /// Sortie dense du dernier pas (ADR-0009).
    fn step_polynomial(&self) -> &StepPolynomial;
    /// État de reprise au DÉBUT du pas courant (ADR-0009 règle 7).
    fn snapshot(&self) -> Self::Snapshot;
    fn restore(&mut self, s: &Self::Snapshot);
    /// Octets occupés par un snapshot, tas compris (mesure de la politique ADR-0015 : le plafond de 512 Mio se
    /// compare à cette valeur). Par défaut la taille en pile, valable pour un snapshot sans allocation ; un
    /// intégrateur dont le snapshot possède des tampons doit surcharger.
    fn snapshot_bytes(_s: &Self::Snapshot) -> usize {
        std::mem::size_of::<Self::Snapshot>()
    }
    /// Fils de calcul des forces offerts par l'appelant (lot 0 d'E2.1), sans effet sur un seul bit du résultat : réglage
    /// d'exécution, ni dans la configuration ni dans un snapshot. Par défaut, ignoré.
    ///
    /// # Errors
    /// Zéro fil, échec de création du pool ou environnement flottant D6 violé sur un de ses fils.
    fn set_force_threads(&mut self, _threads: usize) -> Result<(), SimError> {
        Ok(())
    }
    /// Fils que le noyau de forces emploie réellement pour l'effectif courant (1 : séquentiel) : diagnostic et tests.
    fn active_force_threads(&self) -> usize {
        1
    }
    /// Corps aplatis (J2 / J4, lot 1b d'E1.2) appliqués à chaque `reset` suivant, à poser AVANT `reset`. Par défaut, un
    /// intégrateur sans terme zonal refuse un champ non vide (jamais d'abandon silencieux) et accepte `None`.
    ///
    /// # Errors
    /// Intégrateur sans terme zonal et champ donné, ou indice hors de l'état courant.
    fn set_zonal(&mut self, zonal: Option<Arc<ZonalField>>) -> Result<(), SimError> {
        match zonal {
            None => Ok(()),
            Some(_) => Err(SimError::Invalid(
                "cet intégrateur ne porte pas de terme zonal".into(),
            )),
        }
    }
    /// Corps aplatis en vigueur (`None` par défaut).
    fn zonal(&self) -> Option<Arc<ZonalField>> {
        None
    }
    /// Rayons équatoriaux `(indice, m)` des corps qui ont une forme, pour le limiteur de rencontre massif (lot 1f, passe 5). Par
    /// défaut, un intégrateur sans limiteur les ignore.
    fn set_equatorial_radii(&mut self, _radii: Vec<(usize, f64)>) {}
    /// Systèmes dissous (lot 1d d'E1.2, lunes-et-aplatissement.md § 7) : figure propre et 1PN de la planète sur ses anciens
    /// membres, à poser AVANT `reset` ou `restore`. Par défaut, un intégrateur qui ne porte pas ces termes refuse une liste non
    /// vide (jamais d'abandon silencieux).
    ///
    /// # Errors
    /// Intégrateur sans ces termes et liste non vide ; indice hors de l'état.
    fn set_dissolved(&mut self, systems: Vec<BlockSystem>) -> Result<(), SimError> {
        if systems.is_empty() {
            Ok(())
        } else {
            Err(SimError::Invalid(
                "cet intégrateur ne porte pas de système dissous".into(),
            ))
        }
    }
    /// Systèmes dissous en vigueur (vide par défaut).
    fn dissolved(&self) -> Arc<Vec<BlockSystem>> {
        Arc::new(Vec::new())
    }
}

/// Un pas naturel (non coupé) de l'intégrateur.
///
/// # Errors
/// Celles de [`Integrator::step_toward`].
pub fn step_natural<I: Integrator>(integrator: &mut I) -> Result<StepResult, SimError> {
    integrator.step_toward(f64::INFINITY)
}

/// Enchaîne des pas naturels tant que l'instant courant est strictement avant `t_tdb_s` ; ensuite `t_tdb_s`
/// appartient au dernier pas (échantillonnage par sortie dense, la suite de pas n'étant jamais coupée).
///
/// # Errors
/// Celles de [`Integrator::step_toward`].
pub fn advance_past<I: Integrator>(integrator: &mut I, t_tdb_s: f64) -> Result<(), SimError> {
    while integrator.time_tdb_s() < t_tdb_s {
        step_natural(integrator)?;
    }
    Ok(())
}

/// Paramètres de pas EN VIGUEUR (modele-dynamique.md § Snapshots et reprise) : champs obligatoires, sans `Option`
/// ni `Default` utilisé à la restauration ; un snapshot sans eux ne peut pas exister (refus par le type).
#[derive(Debug, Clone, PartialEq)]
pub struct StepParams {
    pub dt_max_massive_s: f64,
    pub dt_max_test_mass_s: f64,
    pub epsilon: f64,
    pub safety_factor: f64,
    pub corrector_threshold: f64,
    pub corrector_max_iterations: u32,
    pub level_max: u32,
    pub limiter_eta: f64,
    /// `t_g` : origine de la grille.
    pub grid_origin_tdb_s: f64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forces::ForceKernel;
    use crate::ias15::{Ias15, Ias15Config};
    use crate::state::BodyState;

    fn two_bodies() -> State {
        let body = |gm, p, v| BodyState {
            gm_m3_per_s2: gm,
            radius_m: 0.0,
            position_m: p,
            velocity_m_per_s: v,
        };
        State {
            t_tdb_s: 0.0,
            bodies: vec![
                body(1.32712440041279e20, [0.0; 3], [0.0; 3]),
                body(0.0, [1.4959787e11, 0.0, 0.0], [0.0, 29_784.0, 0.0]),
            ],
        }
    }

    fn started() -> Ias15 {
        let mut it = Ias15::new(Ias15Config::default()).expect("config");
        let forces = ForceModel {
            kernel: ForceKernel::Pairwise,
            solar_1pn: true,
        };
        it.reset(&two_bodies(), forces).expect("reset");
        it
    }

    #[test]
    fn generic_helpers_match_the_inherent_natural_stepping() {
        let (mut generic, mut inherent) = (started(), started());
        let target = 40.0 * 86_400.0;
        advance_past(&mut generic, target).expect("générique");
        inherent.advance_past(target).expect("propre");
        assert_eq!(generic.state(), inherent.state());
        assert_eq!(
            generic.accepted_step_count(),
            inherent.accepted_step_count()
        );
        assert!(generic.time_tdb_s() >= target);
    }

    #[test]
    fn step_params_have_no_default_and_compare_by_value() {
        let p = StepParams {
            dt_max_massive_s: 1.0,
            dt_max_test_mass_s: 2.0,
            epsilon: 1e-9,
            safety_factor: 0.25,
            corrector_threshold: 1e-16,
            corrector_max_iterations: 12,
            level_max: 20,
            limiter_eta: 0.5,
            grid_origin_tdb_s: 0.0,
        };
        assert_eq!(p.clone(), p);
    }
}
