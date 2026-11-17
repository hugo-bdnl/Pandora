//! Contrôles d'un snapshot N-corps décodé d'un fichier, AVANT tout rejeu (revue U4, point 1 ; ADR-0027 point 7).
//!
//! `restore` reprend `dt_max`, `epsilon` et l'origine de grille du snapshot, et `instantiate_region` construit la
//! configuration depuis `snapshot.params` : `check_snapshot` y compare donc le snapshot à lui-même. Sans ces contrôles,
//! un fichier au SHA-256 recalculé fait boucler le rejeu ou le fait durer des heures :
//! - `dt_max` absorbé par l'arrondi devant `t` (1e-290) : la fin de bloc `(floor(t/dt)+1)*dt` n'avance plus ;
//! - `dt_max` de 1 s, `level_max` de 52, origine de grille de 1e30 : un nombre énorme de blocs ou de niveaux ;
//! - un écart immense entre l'instant de la région et celui des masses-tests : des décennies de rejeu.
//!
//! Ce que le produit écrit est connu, donc exigé : les valeurs de [`default_step_params`] (l'origine et `epsilon` sont
//! libres, `epsilon` parce qu'une partie issue d'un scénario légitime reste lisible), un `dt_max` de la forme que
//! `test_mass_dt_max_s` peut rendre, les valeurs de production de `shared_level_max` et `retained_spans`, et des
//! instants cohérents entre eux. Un contrôle qui échoue refuse le fichier (`sim-invalid`).

use pandora_sim::constants::TEST_MASS_DT_MAX_S;
use pandora_sim::{Ias15, SimError, StepParams, TestMassConfig, is_test_mass_dt_max_s};

use super::default_step_params;
use super::snapshot::NBodySnapshot;
use crate::time::{RANGE_MAX_TDB_S, RANGE_MIN_TDB_S};

fn invalid(what: impl Into<String>) -> SimError {
    SimError::Invalid(what.into())
}

/// Les paramètres de pas autres que l'origine, `epsilon` et `dt_max` des masses-tests sont ceux du produit, au bit près.
fn same_fixed_params(file: &StepParams, product: &StepParams) -> bool {
    file.dt_max_massive_s.to_bits() == product.dt_max_massive_s.to_bits()
        && file.safety_factor.to_bits() == product.safety_factor.to_bits()
        && file.corrector_threshold.to_bits() == product.corrector_threshold.to_bits()
        && file.corrector_max_iterations == product.corrector_max_iterations
        && file.level_max == product.level_max
        && file.limiter_eta.to_bits() == product.limiter_eta.to_bits()
}

impl NBodySnapshot<Ias15> {
    /// Refuse un snapshot décodé dont un paramètre de bloc n'est pas une valeur que le produit écrit (voir le module).
    ///
    /// Fenêtres d'instants, avec `t_c` l'instant commun des masses-tests, `t_r` celui de la région, `dt` le `dt_max` :
    /// - `-retained_spans x dt <= t_r - t_c <= dt` : un snapshot pris au début du bloc qui contient `t_r` donne
    ///   `0 <= t_r - t_c < dt` ; le repli sur l'état commun courant (`NBodyRegion::snapshot`) peut le laisser en avance
    ///   d'au plus la fenêtre de balayage (`retained_spans` blocs). Le rejeu, lui, ne va que vers l'avant : l'écart
    ///   positif est borné à un bloc ;
    /// - `t_c - dt_max_massive_s <= t_massif <= t_c` : le massif repart du début du pas qui contient `t_c`, et un pas
    ///   massif ne dépasse pas `dt_max_massive_s` (une année julienne). Le pas massif peut être plus long que `dt` des
    ///   masses-tests (un corps léger en orbite serrée ne contraint pas `dt`), d'où cette borne et non `dt`.
    ///
    /// # Errors
    /// `SimError::Invalid` au premier contrôle qui échoue, message nommant le champ.
    pub(super) fn check_production_limits(&self) -> Result<(), SimError> {
        let (tm, p) = (&self.test_masses, &self.params);
        let dt_max_s = tm.dt_max_s();
        if !is_test_mass_dt_max_s(dt_max_s) {
            return Err(invalid(format!(
                "dt_max {dt_max_s} s : de la forme {TEST_MASS_DT_MAX_S} s / 2^k, 0 <= k <= 15 exigé"
            )));
        }
        if dt_max_s.to_bits() != p.dt_max_test_mass_s.to_bits() {
            return Err(invalid(
                "dt_max des masses-tests différent de celui des paramètres de pas",
            ));
        }
        if tm.grid_origin_tdb_s().to_bits() != p.grid_origin_tdb_s.to_bits() {
            return Err(invalid(
                "origine de grille des masses-tests différente de celle des paramètres de pas",
            ));
        }
        if !(RANGE_MIN_TDB_S..=RANGE_MAX_TDB_S).contains(&p.grid_origin_tdb_s) {
            return Err(invalid(format!(
                "origine de grille {} s TDB hors de la plage du monde",
                p.grid_origin_tdb_s
            )));
        }
        if tm.epsilon().to_bits() != p.epsilon.to_bits() || p.epsilon <= 0.0 {
            return Err(invalid(
                "epsilon des masses-tests différent de celui des paramètres de pas, ou non positif",
            ));
        }
        let product = default_step_params(p.grid_origin_tdb_s, p.epsilon);
        if !same_fixed_params(p, &product) {
            return Err(invalid(
                "paramètres de pas différents de ceux du produit (dt_max massif, facteur de sécurité, correcteur, level_max, limiteur)",
            ));
        }
        let config = TestMassConfig::new(Vec::new(), Vec::new(), None, false, product);
        if self.shared_level_max != config.shared_level_max
            || self.retained_spans != config.retained_spans
        {
            return Err(invalid(
                "shared_level_max ou retained_spans différents des valeurs du produit",
            ));
        }
        self.check_instants(dt_max_s)
    }

    fn check_instants(&self, dt_max_s: f64) -> Result<(), SimError> {
        let (t_region_s, t_common_s) = (self.time_tdb_s, self.test_masses.time_tdb_s());
        if !(RANGE_MIN_TDB_S..=RANGE_MAX_TDB_S).contains(&t_region_s) {
            return Err(invalid(format!(
                "instant de la région {t_region_s} s TDB hors de la plage du monde"
            )));
        }
        let gap_s = t_region_s - t_common_s;
        let lead_s = self.retained_spans as f64 * dt_max_s;
        if !(-lead_s..=dt_max_s).contains(&gap_s) {
            return Err(invalid(format!(
                "écart région / masses-tests {gap_s} s : de {} à {dt_max_s} s exigé",
                -lead_s
            )));
        }
        let massive_s = self.massive.time_tdb_s();
        let step_max_s = self.params.dt_max_massive_s;
        if !(t_common_s - step_max_s..=t_common_s).contains(&massive_s) {
            return Err(invalid(format!(
                "instant massif {massive_s} s hors de [{} ; {t_common_s}] s",
                t_common_s - step_max_s
            )));
        }
        Ok(())
    }
}
