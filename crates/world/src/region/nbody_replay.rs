//! Budget de rejeu du chargement d'un fichier `.pandora-save` (revue U4 : N2, puis budget unique).
//!
//! `restore` rejoue la région du début du pas massif qui contient le début du bloc de masses-tests jusqu'à l'instant du
//! monde. Pour un snapshot DÉCODÉ D'UN FICHIER, ce rejeu doit rester fini quoi que le fichier contienne (SHA-256
//! recalculé comprise) : EF-31b exige qu'un fichier refusé ne fige pas l'application plus de 10 s. Un snapshot pris dans
//! ce processus (retour arrière, `time_travel.rs`) n'a JAMAIS de budget : un retour arrière légitime ne doit pas être
//! refusé. Déterministe : des entiers, aucune horloge (règle D5).
//!
//! Il y a UN budget par chargement de fichier ([`ReplayBudget`], posé par `world_save::slots_of`, passé au décodeur de
//! chaque section) : toutes les régions le partagent, et il compte tout le travail du rejeu, pas massifs comme
//! sous-pas des masses-tests. Deux contournements des budgets précédents en sont la raison : un budget par région
//! laissait 64 régions (`MAX_REGIONS`) consommer chacune 99 % du budget (2,5 à 4,5 min sans refus), et les sous-pas des
//! masses-tests n'étaient pas comptés (50 000 particules sur une orbite de 560 s autour d'un corps massif léger :
//! environ 10^10 sous-pas, des heures).
//!
//! Unité : une évaluation de paire de corps massifs (0,19 us mesuré, profil de test).
//!
//! - Un pas massif coûte [`replay_step_cost`] ;
//! - une tentative de sous-pas d'une masse-test (acceptée ou rejetée) coûte [`replay_substep_cost`], comptée par le
//!   propagateur de masses-tests (`TestMassPropagator::set_work_limit`, `sim/src/testmass/work_meter.rs`) ; chaque bloc
//!   propagé coûte aussi une tentative (un bloc sans particule n'est pas gratuit).
//!
//! - le reste du rejeu des masses-tests est prélevé par le même compteur (revue U4, passe 3) : un examen de Roche armé
//!   coûte [`replay_exam_cost`] par particule visée (plus les termes de liste), un événement de bloc rejoué
//!   (ajout, état, retrait, propriétés) coûte un examen plus `n / 2` unités de tableaux déplacés et ce que la
//!   particule désignée traîne avec elle (voir `sim/src/testmass/propagator_events.rs`) ; `push_tidal` prélève sa
//!   recherche dans la liste des entrées de Roche ([`NBodyRegion::charge_replay_tidal_search`]).
//!
//! Ce qui n'est pas prélevé est borné au décodage par une constante indépendante du fichier : au plus 50 000
//! masses-tests, 170 000 événements de bloc, 65 536 examens armés, 65 536 corps massifs (`MAX_*` de
//! `sim/src/testmass/propagator_codec.rs` et `sim/src/codec.rs`).
//!
//! L'interruption tombe à une tentative de sous-pas (dans une particule) ou à un pas massif ; le refus lui-même est
//! reproductible : la propagation d'un bloc est refusée si et seulement si son total dépasse ce qui reste, que les
//! fragments tournent en parallèle ou non.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use pandora_sim::{Integrator, SimError, TestMassPropagator};

use super::{NBodyRegion, invalid, sim};
use crate::error::WorldError;

/// Budget de rejeu d'UN chargement de fichier, en unités d'évaluation de paire (voir le module). Partagé par toutes les
/// régions du fichier (`Arc`) : chaque `restore` y prélève ce qu'il consomme.
///
/// Valeur : [`RESTORE_REPLAY_MAX_PAIR_EVALS`].
#[derive(Debug)]
pub struct ReplayBudget {
    left_units: AtomicU64,
    /// Un prélèvement `charge_soft` a dépassé ce qui restait : le rejeu est à refuser à son terme.
    overrun: AtomicBool,
}

impl ReplayBudget {
    /// Budget neuf de `units` unités.
    pub fn new(units: u64) -> Self {
        Self {
            left_units: AtomicU64::new(units),
            overrun: AtomicBool::new(false),
        }
    }

    /// Budget d'un chargement de fichier ([`RESTORE_REPLAY_MAX_PAIR_EVALS`]).
    pub fn for_file_load() -> Arc<Self> {
        Arc::new(Self::new(RESTORE_REPLAY_MAX_PAIR_EVALS))
    }

    /// Unités restantes.
    pub fn remaining_units(&self) -> u64 {
        self.left_units.load(Ordering::Relaxed)
    }

    /// Prélève `units`.
    ///
    /// # Errors
    /// `units` dépasse ce qui reste : le budget est alors vidé (toute région suivante est refusée aussi).
    pub fn charge(&self, units: u64) -> Result<(), WorldError> {
        let taken = self
            .left_units
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |left| {
                left.checked_sub(units)
            });
        if taken.is_ok() {
            Ok(())
        } else {
            self.drain();
            Err(exhausted())
        }
    }

    /// Prélève `units` depuis un endroit qui ne sait pas rendre d'erreur (`push_tidal`) : un dépassement vide le
    /// budget et lève `overrun`, que [`Self::check`] refuse à la fin du rejeu ; tout prélèvement suivant échoue aussi.
    pub(super) fn charge_soft(&self, units: u64) {
        if self.charge(units).is_err() {
            self.overrun.store(true, Ordering::Relaxed);
        }
    }

    /// Refuse un rejeu dont un prélèvement `charge_soft` a dépassé le budget.
    ///
    /// # Errors
    /// Un prélèvement a dépassé le budget.
    pub(super) fn check(&self) -> Result<(), WorldError> {
        if self.overrun.load(Ordering::Relaxed) {
            Err(exhausted())
        } else {
            Ok(())
        }
    }

    /// Vide le budget : toute région suivante du même fichier est refusée.
    pub(super) fn drain(&self) {
        self.left_units.store(0, Ordering::Relaxed);
        self.overrun.store(true, Ordering::Relaxed);
    }
}

pub(super) fn exhausted() -> WorldError {
    invalid("restore : rejeu au-delà du budget de calcul du chargement (partie corrompue)")
}

/// Budget de rejeu d'UN chargement de fichier, en unités d'évaluation de paire (voir [`replay_step_cost`] et
/// [`replay_substep_cost`]). Pas de budget hors fichier.
///
/// Le rejeu va du pas massif qui contient le début du bloc de masses-tests à la fin de ce bloc : au plus 32 j
/// (`TEST_MASS_DT_MAX_S`, les contrôles de `nbody_load_check.rs` l'exigent avant tout rejeu). Le coût d'un pas massif
/// croît avec le nombre de corps (un budget en pas laissait 7 min à 300 corps massifs, revue U4 N2), celui d'un
/// sous-pas de masse-test aussi (une particule voit tous les corps massifs). Depuis le lot 1g, les pas des sous-systèmes sont
/// prélevés aussi ([`NBodyRegion::advance_subsystems_with`]) : un `eps` de 1e-100 dans l'état d'un sous-système ne rendait pas la
/// main au chargement (test `a_tiny_subsystem_eps_does_not_hang_the_load`).
///
/// Calibrage d'E1.1 (poste chargé, `u4_replay_budget_measure.rs` pour le sous-pas), toujours valable :
/// - pas massif : `0,19 us x paires + 2,75 us x corps + 1 us`, soit `paires + 15 x corps` unités ;
/// - sous-pas de masse-test : `12 + 1,5 x corps` unités de 0,19 us, qui majore les mesures de 0 à 25 % (2,3 us à 2 corps, 5,1 us à
///   14, 15,7 us à 60, 29 us à 120 corps).
///
/// Recalibrage d'E1.2 (lot 1g, R29, scène à 26 corps ; poste de test, `replay_tests::replay_units_measure`) :
/// - corps massifs du global : 14 avec les sous-systèmes vivants (301 unités par pas), 15 avec un système dissous (330), 26 quand
///   tous le sont (715), 36 avec 10 corps ajoutés (1 170) ;
/// - rejeu d'une partie légitime avec le jeu complet de 10 000 masses-tests, à treize dates de 8 j en 8 j jusqu'à +104 j :
///   0,75 à 1,03 million d'unités avec les systèmes vivants, 1,36 à 1,78 million en un bloc de 26 corps, 0,79 à 1,40 million avec
///   10 corps ajoutés ; chargement complet (`World::from_game`, jeu complet, mesuré lors de ce calibrage) de 0,02 à 0,28 s ;
/// - pire bloc légitime : un corps massif léger sur une orbite rasante du corps le plus dense (Terre, 5 514 kg/m3, période
///   `sqrt(3 pi / (G rho))` = 84,4 min), 35,9 pas par orbite, soit environ 19 500 pas par bloc de 32 j, plus le rejeu des
///   masses-tests dans le même fichier (1,78 million) : 8,2 millions d'unités à 15 corps (un système dissous : la lune rasante
///   entre dans le système de la Terre et le dissout), 15,7 millions à 26 corps, 24,6 millions à 36 ;
/// - **refus d'un fichier hostile** (EF-31b : jamais plus de 10 s) : mesuré à 0,19 us par unité à 26 corps et jusqu'à 0,23 us par
///   unité à 2 corps (petit N : le terme constant du pas). Un budget de 39,5 millions donnait 9,2 s à 2 corps, 8,4 s pour un `eps`
///   de sous-système à 1e-100 : sans marge sous charge. Avec 25 millions : 4,8 s (300 corps, `eps` massif à 1e-60), 5,5 s (2 corps),
///   5,9 s (`eps` de sous-système), à poste de test peu chargé (sur un poste 1,4 fois plus lent : environ 8 s, extrapolé) ;
/// - **compromis** : la marge de 2,5 de l'étape E1.1 sur le pire bloc légitime ne tient plus à 26 corps avec la borne de 10 s
///   (2,5 x 15,7 millions = 39,3 millions : 9 s de refus). Le budget retenu, 25 millions, laisse 3,0 fois le pire bloc à 15 corps
///   (2,5 exigés), 1,6 fois à 26 corps (1,5 exigés) et environ 1 à 36 corps ; une partie réelle en consomme au plus 1,78 million
///   (14 fois moins), y compris avec 10 corps ajoutés aux 26. Ce qui est refusé à tort : une partie qui cumule les 26 corps au
///   global, un corps ajouté sur une orbite rasante de la Terre et une sauvegarde à la fin d'un bloc de 32 j, soit quelques
///   milliers de pas de plus que ne le permet le budget. Piste notée (R29) : enregistrer à frontière de bloc supprime le rejeu ;
/// - quelle que soit la répartition entre régions, pas massifs, pas de sous-systèmes et sous-pas (0,15 à 0,19 us par unité) : c'est
///   le même compteur ;
/// - ce que le budget ne permet pas, par construction : plus de 26 masses-tests légitimes en orbite basse (90 min, 18 400 sous-pas
///   par bloc, soit 0,94 million d'unités chacune à 26 corps) dans un même fichier. Un fichier au-delà est refusé (`sim-invalid`).
///
/// `eps` du massif reste libre (`j3d`, `f4` : 1e-20 est lu) : il ne change que le nombre de pas massifs, compté ici.
pub(super) const RESTORE_REPLAY_MAX_PAIR_EVALS: u64 = 25_000_000;

/// Unités d'évaluation de paire que coûte un pas IAS15 de `n_bodies` corps massifs au rejeu : `n (n - 1) / 2` paires
/// du calcul des forces (les itérations du correcteur multiplient ce terme d'un facteur qui ne dépend pas de N) plus un
/// terme par corps (prédicteur, coefficients, polynôme copié dans l'anneau, instantané de reprise, recherche de contact).
/// Mesuré en temps par pas, profil de test : `0,19 us x paires + 2,75 us x corps + 1 us` pour 2 à 300 corps
/// (6,6 us à 2 corps, 50 us à 14, 450 us à 60, 8,9 ms à 300), soit `paires + 15 x corps` en unités de 0,19 us. Le
/// terme linéaire empêche qu'un petit N (peu de paires) obtienne un nombre de pas hors de proportion avec sa durée.
pub(super) fn replay_step_cost(n_bodies: usize) -> u64 {
    let n = n_bodies as u64;
    n * n.saturating_sub(1) / 2 + REPLAY_COST_PER_BODY * n
}

/// Coût par corps d'un pas massif de rejeu, en unités d'évaluation de paire (voir [`replay_step_cost`]).
const REPLAY_COST_PER_BODY: u64 = 15;

/// Unités que coûte une tentative de sous-pas d'une masse-test qui voit `n_bodies` corps massifs : `12 + 1,5 n`, en
/// unités de 0,19 us (voir [`RESTORE_REPLAY_MAX_PAIR_EVALS`] pour les mesures). Le terme constant couvre la recherche de
/// rencontre, la sortie dense et la comptabilité du pas ; le terme par corps, les nœuds de la table et les évaluations
/// de force.
pub(super) fn replay_substep_cost(n_bodies: usize) -> u64 {
    let n = n_bodies as u64;
    SUBSTEP_COST_BASE + n + n / 2
}

/// Terme constant du coût d'une tentative de sous-pas, en unités d'évaluation de paire.
const SUBSTEP_COST_BASE: u64 = 12;

/// Unités que coûte l'examen d'UNE masse-test contre `n_bodies` corps massifs (examen armé de Roche, recouvrement à
/// l'apparition, détection d'un événement de bloc) : `EXAM_COST_BASE + n`, en unités de 0,19 us (voir
/// [`RESTORE_REPLAY_MAX_PAIR_EVALS`] pour la mesure).
pub(super) fn replay_exam_cost(n_bodies: usize) -> u64 {
    EXAM_COST_BASE + n_bodies as u64
}

/// Mesuré (profil de test) : 0,09 us par particule à 2 corps massifs avec rayon et GM non nuls (0,015 us sans), soit
/// 0,47 unité ; `2 + n` majore de 5 à 6 fois, par prudence (le coût par corps n'a pas été mesuré au-delà de 2).
/// Terme constant du coût d'un examen, en unités d'évaluation de paire.
const EXAM_COST_BASE: u64 = 2;

impl<I: Integrator> NBodyRegion<I> {
    /// Prélève sur le budget de rejeu (s'il y en a un) le coût d'un pas massif.
    pub(super) fn charge_replay_massive_step(&self) -> Result<(), WorldError> {
        match &self.replay_budget {
            Some(budget) => budget.charge(replay_step_cost(self.massive_template.len())),
            None => Ok(()),
        }
    }

    /// Prélève sur le budget de rejeu (s'il y en a un) le coût d'une recherche d'entrée de Roche déjà connue dans une
    /// liste de `len` entrées (`push_tidal`, `contains` : une comparaison de 24 octets, environ 2 ns, `len / 8` unités
    /// de 0,19 us majorent de 10 fois).
    pub(super) fn charge_replay_tidal_search(&self, len: usize) {
        if let Some(budget) = &self.replay_budget {
            budget.charge_soft(1 + len as u64 / 8);
        }
    }

    /// Exécute une propagation de masses-tests sous le budget de rejeu : sans budget (toute exécution normale, tout
    /// retour arrière) c'est `run` tel quel ; avec, le propagateur reçoit ce qui reste comme limite de travail, et ce
    /// qu'il a compté est prélevé ensuite, que `run` réussisse ou non. Une propagation refusée par la limite rend
    /// l'erreur du budget (la région est à abandonner : `restore` a échoué).
    pub(super) fn with_test_mass_work<T>(
        &mut self,
        run: impl FnOnce(&mut TestMassPropagator) -> Result<T, SimError>,
    ) -> Result<T, WorldError> {
        let Some(budget) = self.replay_budget.clone() else {
            return run(&mut self.propagator).map_err(sim);
        };
        let per_substep = replay_substep_cost(self.massive_template.len());
        self.propagator.set_work_limit(
            Some(budget.remaining_units()),
            per_substep,
            replay_exam_cost(self.massive_template.len()),
        );
        let outcome = run(&mut self.propagator);
        let (spent, over) = (
            self.propagator.work_spent_units(),
            self.propagator.work_exhausted(),
        );
        self.propagator.set_work_limit(None, 0, 0);
        if over {
            budget.drain();
            return Err(exhausted());
        }
        budget.charge(spent)?;
        outcome.map_err(sim)
    }
}
