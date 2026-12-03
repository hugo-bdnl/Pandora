//! Contrôles de cohérence des sous-systèmes d'un snapshot décodé d'un fichier (lot 1d d'E1.2, revue M1).
//!
//! Un fichier est une entrée non fiable : ce que `restore`, `zonal_with_dissolved` ou `block_systems` indexeraient sans le
//! vérifier (rang de système, indice massif d'un membre, nombre de membres) est refusé ici par une erreur, jamais par une
//! panique. Deux temps : [`SubsystemsSnapshot::check_structure`] au décodage (sans constantes de système), puis
//! [`SubsystemsSnapshot::check_against`] dès que les constantes du jeu de données sont connues (restauration, instanciation).

use std::collections::BTreeSet;

use pandora_sim::SimError;

use super::Local;
use super::subsystems::SubsystemsSnapshot;
use crate::solar_systems::SystemsContext;

fn invalid(what: impl Into<String>) -> SimError {
    SimError::Invalid(format!("snapshot : {}", what.into()))
}

impl SubsystemsSnapshot {
    /// Cohérence interne, sans les constantes des systèmes : `massive_count` est le nombre de corps massifs du gabarit.
    ///
    /// # Errors
    /// Rang de système répété, barycentre ou membre dissous hors de l'état ou répété, membres dissous en nombre ou en rangs
    /// invalides, orbites incohérentes avec l'état du système, `Local::Member` d'un système ou d'un membre inconnu.
    pub(super) fn check_structure(
        &self,
        massive_count: usize,
        locals: &[Local],
    ) -> Result<(), SimError> {
        let mut systems = BTreeSet::new();
        let mut places = BTreeSet::new();
        for l in &self.live {
            if !systems.insert(l.system) {
                return Err(invalid(format!("système {} vivant en double", l.system)));
            }
            if l.barycentre >= massive_count || !places.insert(l.barycentre) {
                return Err(invalid(format!(
                    "barycentre {} du système {} hors de l'état ou répété",
                    l.barycentre, l.system
                )));
            }
            let ordered = l.ranks.first() == Some(&0) && l.ranks.windows(2).all(|w| w[0] < w[1]);
            if l.ranks.len() != l.state.members() || !ordered {
                return Err(invalid(format!(
                    "système {} : autant de rangs d'origine croissants que de membres (planète en tête) exigés",
                    l.system
                )));
            }
            if l.orbits.len() != l.state.members() {
                return Err(invalid(format!(
                    "système {} : {} orbites pour {} membres",
                    l.system,
                    l.orbits.len(),
                    l.state.members()
                )));
            }
        }
        for d in &self.dissolved {
            if !systems.insert(d.system) {
                return Err(invalid(format!(
                    "système {} à la fois vivant ou dissous plusieurs fois",
                    d.system
                )));
            }
            let ordered = d.ranks.first() == Some(&0) && d.ranks.windows(2).all(|w| w[0] < w[1]);
            if d.members.len() < 2 || d.ranks.len() != d.members.len() || !ordered {
                return Err(invalid(format!(
                    "système dissous {} : au moins deux membres et autant de rangs croissants (planète en tête) exigés",
                    d.system
                )));
            }
            for &m in &d.members {
                if m >= massive_count || !places.insert(m) {
                    return Err(invalid(format!(
                        "système dissous {} : membre {m} hors de l'état ou répété",
                        d.system
                    )));
                }
            }
        }
        for local in locals {
            if let Local::Member { system, member } = *local {
                let known = self
                    .live
                    .iter()
                    .find(|l| l.system == system)
                    .is_some_and(|l| member < l.state.members());
                if !known {
                    return Err(invalid(format!(
                        "membre {member} du système {system} : système non vivant ou membre absent"
                    )));
                }
            }
        }
        Ok(())
    }

    /// Cohérence avec les constantes des systèmes du jeu de données.
    ///
    /// # Errors
    /// Rang de système inconnu, nombre de membres d'un système vivant différent de celui du jeu de données, rang d'origine
    /// d'un membre dissous hors du système.
    pub(super) fn check_against(&self, context: &SystemsContext) -> Result<(), SimError> {
        let count = context.defs.len();
        for l in &self.live {
            let def = context.defs.get(l.system).ok_or_else(|| {
                invalid(format!(
                    "système {} inconnu ({count} systèmes dans le jeu de données)",
                    l.system
                ))
            })?;
            // Un système vivant peut avoir perdu des lunes (lot 1f) : ses rangs d'origine restent dans le système.
            if l.state.members() > def.member_count()
                || l.ranks.last().is_some_and(|&r| r >= def.member_count())
            {
                return Err(invalid(format!(
                    "système {} : {} membres dans l'état, {} dans le jeu de données",
                    l.system,
                    l.state.members(),
                    def.member_count()
                )));
            }
        }
        for d in &self.dissolved {
            let def = context.defs.get(d.system).ok_or_else(|| {
                invalid(format!(
                    "système dissous {} inconnu ({count} systèmes dans le jeu de données)",
                    d.system
                ))
            })?;
            if d.ranks.last().is_some_and(|&r| r >= def.member_count()) {
                return Err(invalid(format!(
                    "système dissous {} : rang de membre hors du système ({} membres)",
                    d.system,
                    def.member_count()
                )));
            }
        }
        Ok(())
    }
}
