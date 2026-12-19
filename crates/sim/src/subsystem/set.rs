//! Ensemble des sous-systèmes d'une région : avance en parallèle SANS réduction (ADR-0029 § 3, D4).
//!
//! Chaque sous-système lit des polynômes immuables (l'anneau du global, partagé en lecture seule) et n'écrit que son
//! état : le résultat ne dépend pas du nombre de fils. Le pool a `threads` fils quand `threads > 1` (le fil appelant
//! attend) ; avec 1 fil, tout est séquentiel sur le fil appelant. Les erreurs sont rendues dans l'ordre des systèmes.

use std::sync::Arc;

use sha2::{Digest, Sha256};

use crate::fp_env;
use crate::state::SimError;

use super::integrator::SubsystemIntegrator;
use super::tide::TideField;

/// Les sous-systèmes d'une région, par indice croissant (l'ordre du hachage D7).
#[derive(Debug)]
pub struct SubsystemSet {
    systems: Vec<SubsystemIntegrator>,
    pool: Option<Arc<rayon::ThreadPool>>,
}

impl SubsystemSet {
    /// Ensemble de `systems` avancés sur `threads` fils (1 = séquentiel).
    ///
    /// # Errors
    /// `threads` nul, création du pool impossible, D6 violé sur un fil du pool.
    pub fn new(systems: Vec<SubsystemIntegrator>, threads: usize) -> Result<Self, SimError> {
        if threads == 0 {
            return Err(SimError::Invalid("threads doit être >= 1".into()));
        }
        let pool = if threads > 1 {
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .thread_name(|i| format!("pandora-subsystem-{i}"))
                .build()
                .map_err(|e| {
                    SimError::Integration(format!("création du pool des sous-systèmes : {e}"))
                })?;
            pool.broadcast(|_| fp_env::check())
                .into_iter()
                .collect::<Result<Vec<()>, SimError>>()?;
            Some(Arc::new(pool))
        } else {
            None
        };
        Ok(Self { systems, pool })
    }

    /// Contrôle l'invariant d'ADR-0029 § 1 sans résidu : pour chaque système, le GM de son barycentre dans le global est la somme
    /// des GM de ses membres (`mu_S`). Voir [`Self::check_global_gm_with_residual`] pour le global d'E1.2 (GM système de DE440).
    ///
    /// # Errors
    /// Barycentre hors du global, barycentre partagé, GM du barycentre différent de la somme.
    pub fn check_global_gm(&self, global_gm_m3_per_s2: &[f64]) -> Result<(), SimError> {
        self.check_global_gm_with_residual(global_gm_m3_per_s2, &[])
    }

    /// Contrôle l'invariant de `lunes-et-aplatissement.md` § 4.2 (révisé le 2026-12-18) : pour chaque système `k`, le GM de son
    /// barycentre dans le global vaut `mu_S + δ_B` (`residual_gm_m3_per_s2[k]`, 0 si la liste est plus courte), et deux systèmes
    /// n'ont jamais le même barycentre. Tolérance relative `8 EPSILON` : les sommes de `pandora-data` sont faites de gauche à
    /// droite en binaire64 sur 7 termes au plus, soit 3,5 `EPSILON` au plus (`subsystem_bodies.rs`, tolérance des sommes de GM) ;
    /// pour le global de production, `mu_S + δ_B` est le GM de DE440 à un arrondi près.
    ///
    /// # Errors
    /// Barycentre hors du global, barycentre partagé, GM du barycentre différent de `mu_S + δ_B`.
    pub fn check_global_gm_with_residual(
        &self,
        global_gm_m3_per_s2: &[f64],
        residual_gm_m3_per_s2: &[f64],
    ) -> Result<(), SimError> {
        for (k, s) in self.systems.iter().enumerate() {
            let b = s.barycentre();
            let gm_b = global_gm_m3_per_s2.get(b).copied().ok_or_else(|| {
                SimError::Invalid(format!("sous-système {k} : barycentre {b} hors du global"))
            })?;
            let mu_s: f64 = s.gm().iter().sum();
            let want = mu_s + residual_gm_m3_per_s2.get(k).copied().unwrap_or(0.0);
            // Écart exprimé en positif : un NaN ne passe jamais le contrôle.
            let within = (gm_b - want).abs() <= 8.0 * f64::EPSILON * mu_s;
            if !within {
                return Err(SimError::Invalid(format!(
                    "sous-système {k} : GM du barycentre {gm_b} différent de la somme des membres {mu_s} plus le résidu {}",
                    want - mu_s
                )));
            }
            if self.systems[..k].iter().any(|o| o.barycentre() == b) {
                return Err(SimError::Invalid(format!(
                    "sous-système {k} : barycentre {b} déjà porté par un autre système"
                )));
            }
        }
        Ok(())
    }

    /// Les systèmes, dans l'ordre.
    pub fn systems(&self) -> &[SubsystemIntegrator] {
        &self.systems
    }

    /// Les systèmes, en écriture (coupes et dissolution par l'appelant).
    pub fn systems_mut(&mut self) -> &mut [SubsystemIntegrator] {
        &mut self.systems
    }

    /// Retire et rend le système `index` (dissolution).
    pub fn remove(&mut self, index: usize) -> SubsystemIntegrator {
        self.systems.remove(index)
    }

    /// Plus ancien des instants courants : ce que l'anneau de chaque système couvre au moins.
    pub fn min_time_tdb_s(&self) -> f64 {
        self.systems
            .iter()
            .map(SubsystemIntegrator::time_tdb_s)
            .fold(f64::INFINITY, f64::min)
    }

    /// Avance chaque système par des pas naturels qui finissent avant `t_limit_tdb_s` (ADR-0029 § 2, étape 2). Renvoie
    /// le nombre total de pas faits (somme d'entiers : l'ordre n'importe pas).
    ///
    /// # Errors
    /// La première erreur dans l'ordre des systèmes.
    pub fn advance_within(
        &mut self,
        tide: &TideField,
        t_limit_tdb_s: f64,
    ) -> Result<u64, SimError> {
        self.for_each_system(|system| system.advance_within(tide, t_limit_tdb_s))
            .map(|steps| steps.iter().sum())
    }

    /// Comme [`Self::advance_within`], chaque système s'arrêtant après `max_steps` pas
    /// ([`SubsystemIntegrator::advance_within_limited`]). Renvoie le nombre total de pas faits et si l'un des systèmes a été
    /// arrêté par la borne (lot 1g, budget de rejeu d'un fichier).
    ///
    /// # Errors
    /// La première erreur dans l'ordre des systèmes.
    pub fn advance_within_limited(
        &mut self,
        tide: &TideField,
        t_limit_tdb_s: f64,
        max_steps: u64,
    ) -> Result<(u64, bool), SimError> {
        let per_system = self.for_each_system(|system| {
            system.advance_within_limited(tide, t_limit_tdb_s, max_steps)
        })?;
        Ok((
            per_system.iter().map(|(steps, _)| steps).sum(),
            per_system.iter().any(|(_, capped)| *capped),
        ))
    }

    /// Avance chaque système par des pas naturels jusqu'à `t_target_tdb_s` ou son contact interne, tant que le pas tient dans
    /// l'anneau du global ([`SubsystemIntegrator::advance_covering`]). Renvoie le nombre total de pas faits.
    ///
    /// # Errors
    /// La première erreur dans l'ordre des systèmes.
    pub fn advance_covering(
        &mut self,
        tide: &TideField,
        t_target_tdb_s: f64,
    ) -> Result<u64, SimError> {
        self.for_each_system(|system| system.advance_covering(tide, t_target_tdb_s))
            .map(|steps| steps.iter().sum())
    }

    /// Comme [`Self::advance_covering`], avec la borne de pas de [`Self::advance_within_limited`] (lot 1g).
    ///
    /// # Errors
    /// La première erreur dans l'ordre des systèmes.
    pub fn advance_covering_limited(
        &mut self,
        tide: &TideField,
        t_target_tdb_s: f64,
        max_steps: u64,
    ) -> Result<(u64, bool), SimError> {
        let per_system = self.for_each_system(|system| {
            system.advance_covering_limited(tide, t_target_tdb_s, max_steps)
        })?;
        Ok((
            per_system.iter().map(|(steps, _)| steps).sum(),
            per_system.iter().any(|(_, capped)| *capped),
        ))
    }

    /// Exécute `run` sur chaque système (en parallèle si le jeu a un pool : les systèmes sont indépendants, chacun ne lit que le
    /// global), rend les résultats dans l'ordre des systèmes, première erreur dans l'ordre des systèmes.
    fn for_each_system<T: Send>(
        &mut self,
        run: impl Fn(&mut SubsystemIntegrator) -> Result<T, SimError> + Sync,
    ) -> Result<Vec<T>, SimError> {
        let mut results: Vec<Option<Result<T, SimError>>> =
            (0..self.systems.len()).map(|_| None).collect();
        match self.pool.as_deref() {
            Some(pool) if self.systems.len() > 1 => {
                let run = &run;
                pool.scope(|scope| {
                    for (system, slot) in self.systems.iter_mut().zip(results.iter_mut()) {
                        scope.spawn(move |_| {
                            *slot = Some(run(system));
                        });
                    }
                });
            }
            _ => {
                for (system, slot) in self.systems.iter_mut().zip(results.iter_mut()) {
                    *slot = Some(run(system));
                }
            }
        }
        let mut out = Vec::with_capacity(results.len());
        for r in results {
            match r {
                Some(Ok(n)) => out.push(n),
                Some(Err(e)) => return Err(e),
                None => {
                    return Err(SimError::Integration(
                        "un sous-système n'a pas rendu de résultat".into(),
                    ));
                }
            }
        }
        Ok(out)
    }

    /// Libère des anneaux tout ce qui finit avant `t_tdb_s` (ne change aucun résultat).
    pub fn drop_rings_before(&mut self, t_tdb_s: f64) {
        for s in &mut self.systems {
            s.drop_ring_before(t_tdb_s);
        }
    }

    /// Ajoute à `hasher` l'état de chaque système, par indice croissant (D7, ADR-0029 § 3).
    pub fn hash_into(&self, hasher: &mut Sha256) {
        for s in &self.systems {
            s.hash_into(hasher);
        }
    }

    /// SHA-256 des seuls sous-systèmes.
    pub fn hash(&self) -> [u8; 32] {
        let mut h = Sha256::new();
        self.hash_into(&mut h);
        h.finalize().into()
    }

    /// Octets des états IAS15 de tous les systèmes (une place de snapshot, hors anneaux).
    pub fn snapshot_bytes(&self) -> usize {
        self.systems
            .iter()
            .map(SubsystemIntegrator::snapshot_bytes)
            .sum()
    }
}
