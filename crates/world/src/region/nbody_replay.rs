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

fn exhausted() -> WorldError {
    invalid("restore : rejeu au-delà du budget de calcul du chargement (partie corrompue)")
}

/// Budget de rejeu d'UN chargement de fichier, en unités d'évaluation de paire (voir [`replay_step_cost`] et
/// [`replay_substep_cost`]). Pas de budget hors fichier.
///
/// Le rejeu va du pas massif qui contient le début du bloc de masses-tests à la fin de ce bloc : au plus 32 j
/// (`TEST_MASS_DT_MAX_S`, les contrôles de `nbody_load_check.rs` l'exigent avant tout rejeu). Le coût d'un pas massif
/// croît avec le nombre de corps (un budget en pas laissait 7 min à 300 corps massifs, revue U4 N2), celui d'un
/// sous-pas de masse-test aussi (une particule voit tous les corps massifs).
///
/// Calibrage (mesuré, profil de test, poste chargé ; `u4_replay_budget_measure.rs` pour le sous-pas) :
/// - pas massif : `0,19 us x paires + 2,75 us x corps + 1 us`, soit `paires + 15 x corps` unités ;
/// - sous-pas de masse-test : 2,3 us à 2 corps, 5,1 us à 14, 15,7 us à 60, 29 us à 120 corps (orbite de 560 s autour
///   d'un corps léger, tables privées, le cas le plus cher) ; mêmes coûts, à 15 % près, avec 400 particules en orbite
///   solaire (tables partagées) : `10 + 1,2 x corps` unités de 0,19 us. La formule retenue, `12 + 1,5 x corps`, majore
///   ces mesures de 0 à 25 % ;
/// - jeu complet du produit (scénario de démo `--set full`, `data/saves/demo-meteor-moon.pandora-save`) : 14 corps
///   massifs (301 unités par pas), 10 000 masses-tests, rejeu de 783 400 unités (513 500 à 524 100 aux douze autres
///   dates, de 8 j en 8 j jusqu'à +96 j) : 4,6 % du budget, marge de 21 ;
/// - pire bloc légitime : un corps massif léger sur une orbite rasante du corps le plus dense du produit, période
///   `sqrt(3 pi / (G rho))` = 84,4 min pour la Terre (5 514 kg/m3). `dt_max` reste alors à 32 j et l'IAS15 fait 35,9 pas
///   par orbite (mesuré sur deux corps, eps 1e-9, limiteur ou non) : environ 19 500 pas par bloc de 32 j, soit
///   19 500 x 301 = 5 869 500 unités au N du produit, auxquelles s'ajoute, dans le même fichier, le rejeu des
///   masses-tests du jeu complet : 6 652 900 unités ;
/// - 17 000 000 / 6 652 900 = 2,56 : au-dessus du minimum de 2,5 exigé (test
///   `n2_the_budget_keeps_a_margin_over_the_worst_legitimate_block`). Le budget précédent (15 000 000, pas massifs
///   seuls) laissait 2,56 sans les masses-tests ; les compter exige 2 000 000 unités de plus ;
/// - durée d'un refus : au pire le budget est consommé à environ 0,29 us par unité sur le poste chargé (pas massifs à
///   14 corps : 50 000 pas de 85 us pour 15 000 000 unités, 4,3 s), soit 4,9 s pour 17 000 000 ; les sous-pas coûtent
///   0,15 a 0,19 us par unité. Quelle que soit la répartition entre régions, pas massifs et sous-pas : c'est le même
///   compteur. Un budget plus large ferait approcher les 10 s du chien de garde de U4f ;
/// - la marge de 2,5 vaut au N du produit : à N plus grand le même budget laisse moins de pas (30 corps : 27 700 pas
///   massifs au lieu de 56 000 à 14 corps, soit 1,4 fois le pire bloc) ;
/// - ce que le budget ne permet pas, par construction : plus de 28 masses-tests légitimes en orbite basse (90 min,
///   18 400 sous-pas par bloc, soit 0,6 million d'unités chacune au N du produit) dans un même fichier ; plus de
///   500 000 tentatives de sous-pas à 14 corps. Un fichier au-delà est refusé (`sim-invalid`).
///
/// `eps` du massif reste libre (`j3d`, `f4` : 1e-20 est lu) : il ne change que le nombre de pas massifs, compté ici.
pub(super) const RESTORE_REPLAY_MAX_PAIR_EVALS: u64 = 17_000_000;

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
