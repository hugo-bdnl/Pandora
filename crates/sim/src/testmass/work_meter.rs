//! Compteur de travail des masses-tests (revue U4, budget de rejeu d'un chargement de fichier).
//!
//! Un fichier hostile au SHA-256 recalculé peut porter une géométrie légitime en apparence (`epsilon` et `dt_max` du
//! produit) dont la propagation d'un bloc dure des heures : des dizaines de milliers de particules sur une orbite de
//! quelques minutes autour d'un corps massif léger donnent 10^10 sous-pas. Le chargeur pose donc une LIMITE de travail
//! au propagateur ([`TestMassPropagator::set_work_limit`](super::TestMassPropagator::set_work_limit)) ; sans limite
//! (le cas de toute exécution normale et de tout retour arrière), ce module n'est pas lu et aucun bit ne change.
//!
//! Unité : celle que choisit l'appelant. Chaque tentative de sous-pas, acceptée ou rejetée, coûte `units_per_substep`
//! (le coût d'un sous-pas croît avec le nombre de corps massifs vus par la particule : l'appelant le sait, pas ce
//! module). Aucune horloge (règle D5 de `static_rules.rs`) : la mesure est un entier.
//!
//! Déterminisme avec des fragments parallèles : chaque fragment ajoute ses tentatives à UN total partagé (somme
//! d'entiers, commutative). La partie exacte de la décision ne dépend donc pas de l'ordonnancement : la propagation est
//! refusée si et seulement si le total dépasse la limite (l'ajout qui franchit la limite le voit toujours, quel que
//! soit l'ordre ; une propagation qui ne dépasse pas ne s'interrompt jamais). Seule la quantité de travail faite avant
//! l'arrêt varie, et l'état d'une propagation refusée est de toute façon abandonné par l'appelant. L'interruption
//! tombe sur une tentative de sous-pas, donc à l'intérieur d'une particule, jamais au milieu d'un pas.

use std::sync::atomic::{AtomicU64, Ordering};

use crate::state::SimError;

/// Limite et total de travail d'une propagation (partagé en lecture et en `fetch_add` par tous les fragments).
#[derive(Debug)]
pub struct WorkMeter {
    limit_units: u64,
    units_per_substep: u64,
    units_per_exam: u64,
    spent_units: AtomicU64,
}

impl WorkMeter {
    pub(super) fn new(limit_units: u64, units_per_substep: u64, units_per_exam: u64) -> Self {
        Self {
            limit_units,
            units_per_substep,
            units_per_exam,
            spent_units: AtomicU64::new(0),
        }
    }

    /// Ajoute `units` au total.
    ///
    /// # Errors
    /// Le total dépasse la limite (ce fragment et tous les suivants s'arrêtent).
    pub(super) fn charge(&self, units: u64) -> Result<(), SimError> {
        let total = self
            .spent_units
            .fetch_add(units, Ordering::Relaxed)
            .saturating_add(units);
        if total > self.limit_units {
            Err(SimError::Integration(format!(
                "budget de travail des masses-tests dépassé ({total} unités pour {} permises)",
                self.limit_units
            )))
        } else {
            Ok(())
        }
    }

    /// Une tentative de sous-pas (acceptée ou rejetée).
    ///
    /// # Errors
    /// Voir [`Self::charge`].
    pub fn charge_substep(&self) -> Result<(), SimError> {
        self.charge(self.units_per_substep)
    }

    /// Coût d'une tentative de sous-pas, en unités.
    pub(super) fn units_per_substep(&self) -> u64 {
        self.units_per_substep
    }

    /// Coût de l'examen d'UNE particule contre tous les corps massifs (examen de Roche, recouvrement), en unités.
    pub(super) fn units_per_exam(&self) -> u64 {
        self.units_per_exam
    }

    /// Travail compté depuis la pose de la limite.
    pub(super) fn spent_units(&self) -> u64 {
        self.spent_units.load(Ordering::Relaxed)
    }

    /// La limite est dépassée.
    pub(super) fn exhausted(&self) -> bool {
        self.spent_units() > self.limit_units
    }
}

#[cfg(test)]
mod tests {
    use super::WorkMeter;

    #[test]
    fn the_limit_is_inclusive_and_the_overrun_is_sticky() {
        let meter = WorkMeter::new(10, 4, 1);
        assert!(meter.charge_substep().is_ok());
        assert!(meter.charge_substep().is_ok());
        assert_eq!(meter.spent_units(), 8);
        assert!(!meter.exhausted());
        assert!(meter.charge_substep().is_err(), "12 > 10");
        assert!(meter.exhausted());
        assert!(meter.charge_substep().is_err(), "le dépassement reste");
    }

    #[test]
    fn a_total_split_across_threads_is_refused_exactly_when_it_exceeds_the_limit() {
        // 4 fils x 250 tentatives de 3 unités = 3 000 : limite 3 000 acceptée, 2 999 refusée, quel que soit l'ordre.
        for (limit, refused) in [(3_000, false), (2_999, true)] {
            let meter = WorkMeter::new(limit, 3, 1);
            let failures: usize = std::thread::scope(|s| {
                let workers: Vec<_> = (0..4)
                    .map(|_| {
                        s.spawn(|| (0..250).filter(|_| meter.charge_substep().is_err()).count())
                    })
                    .collect();
                workers.into_iter().map(|w| w.join().unwrap()).sum()
            });
            assert_eq!(failures > 0, refused, "limite {limit}");
            assert_eq!(meter.exhausted(), refused);
            assert_eq!(meter.spent_units(), 3_000);
        }
    }
}
