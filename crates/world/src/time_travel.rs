//! Temps du monde (lot P4) : retour arrière par snapshots (EF-08), saut de date (EF-07), cadence des snapshots
//! (ADR-0015). Méthodes de [`World`] ; le fichier est séparé de `world.rs` pour rester lisible.
//!
//! Journal d'événements (lot P5a, ADR-0021) : un snapshot du monde porte, en plus du magasin et d'un snapshot par
//! propagateur, le curseur du journal (`applied`), la correspondance indice local -> objet de chaque région (`locals`) et
//! les régions ; `index` est recalculé à la restauration. Le journal lui-même appartient au monde : `rewind_to` ne
//! change pas les événements de l'utilisateur, qui se rejouent à la ré-avance ; il retire les événements de simulation
//! d'après le curseur restauré (les impacts), que la ré-avance redétecte (lot P6c2). Seuls `cancel` et `submit` rétroactif (`world_events.rs`) et un
//! saut confirmé le modifient.

use std::sync::Arc;

use pandora_events::EventKey;

use pandora_data::{DataRoot, DataSet, FIRST_RUNTIME_OBJECT_ID};

use crate::error::WorldError;
use crate::event_status::JumpLoss;
use crate::region::{RebuildContext, RegionPropagator, invalid};
use crate::snapshots::{SnapshotClass, SnapshotStats, WorldSnapshot};
use crate::solar_build::SolarBuild;
use crate::time::{check_sim_range_tdb_s, check_start_range_tdb_s};
use crate::world::{Engine, SOLAR_SYSTEM_REGION, World};
use pandora_model::DynamicsRole;

impl World {
    /// Capture l'état courant : magasin, `locals` et régions (`Arc` partagés), curseur du journal et un snapshot par
    /// propagateur.
    pub(crate) fn capture(&self) -> WorldSnapshot {
        let mut snapshot = WorldSnapshot::new(
            self.time_tdb_s,
            self.applied,
            self.store.clone(),
            self.engines.iter().map(|e| Arc::clone(&e.locals)).collect(),
            Arc::clone(&self.regions),
            self.engines
                .iter()
                .map(|e| e.propagator.snapshot())
                .collect(),
        );
        snapshot.suspension.clone_from(&self.suspension);
        snapshot
    }

    /// Classe « événement » (ADR-0015) : snapshot pris juste avant chaque événement appliqué (`apply_event`, curseur
    /// avant l'événement) ; les 10 derniers sont gardés.
    pub fn snapshot_event_boundary(&mut self) {
        let snapshot = self.capture();
        self.snapshots.record_event(snapshot);
    }

    /// Compte `compute_s` secondes de temps de calcul d'intégration (mesurées par l'appelant, l'hôte) et prend le
    /// snapshot « récent », éventuellement promu « historique », que la cadence de la politique demande (ADR-0015
    /// point 2). Une durée non finie ou négative est ignorée. Ne change pas l'état physique.
    pub fn account_compute(&mut self, compute_s: f64) {
        if !(compute_s.is_finite() && compute_s > 0.0) {
            return;
        }
        let due = self.snapshots.due(compute_s);
        if due.recent {
            let snapshot = self.capture();
            self.snapshots.record_cadence(snapshot, due.history);
        }
    }

    /// Enregistre la durée murale de la dernière ré-intégration d'un retour arrière (mesurée par l'hôte, `run.json`).
    pub fn record_replay_wall_s(&mut self, wall_s: f64) {
        if wall_s.is_finite() && wall_s >= 0.0 {
            self.snapshots.set_last_replay_wall_s(wall_s);
        }
    }

    /// Instant de l'ancre : T0 ou dernier saut de date. On ne revient jamais avant.
    pub fn anchor_tdb_s(&self) -> f64 {
        self.snapshots.anchor_tdb_s()
    }

    /// Mesure des snapshots (octets, nombre par classe, dernière ré-intégration), CA-30, `run.json`.
    pub fn snapshot_stats(&self) -> SnapshotStats {
        self.snapshots.stats()
    }

    /// Classe et instant (s TDB) de chaque place de snapshot (diagnostic et tests).
    pub fn snapshot_times_tdb_s(&self) -> Vec<(SnapshotClass, f64)> {
        self.snapshots.times_tdb_s()
    }

    /// Valide un retour arrière sans rien changer : `t_tdb_s` fini et dans la plage (EF-07), pas avant l'ancre, pas
    /// dans le futur du monde. L'hôte l'appelle avant d'annoncer une ré-intégration.
    ///
    /// # Errors
    /// `OutOfRange` ; `RewindBeforeAnchor` (clé distincte : ce n'est pas un problème de plage) ; `RewindToFuture`
    /// (le futur passe par l'horloge de simulation ou par un saut, jamais par une avance synchrone ici).
    pub fn check_rewind(&self, t_tdb_s: f64) -> Result<(), WorldError> {
        check_sim_range_tdb_s(t_tdb_s)?;
        let anchor_tdb_s = self.anchor_tdb_s();
        if t_tdb_s < anchor_tdb_s {
            return Err(WorldError::RewindBeforeAnchor {
                t_tdb_s,
                anchor_tdb_s,
            });
        }
        if t_tdb_s > self.time_tdb_s {
            return Err(WorldError::RewindToFuture {
                t_tdb_s,
                time_tdb_s: self.time_tdb_s,
            });
        }
        self.check_outside_long_advance(t_tdb_s)
    }

    /// EF-08 : retour à `t_tdb_s` (entre l'ancre et l'instant courant) par snapshot. Prend le plus récent des snapshots
    /// d'instant <= `t_tdb_s`, le restaure, puis ré-intègre jusqu'à `t_tdb_s` ; l'état obtenu est bit-identique à celui
    /// qu'avait le monde à cet instant (hachage D7). Si un snapshot est refusé par un propagateur, repli sur le
    /// précédent puis sur l'ancre (modele-dynamique.md § Snapshots et reprise) : un cache évincé ralentit le retour,
    /// il ne le casse pas. Les snapshots postérieurs à `t_tdb_s` sont oubliés (la ligne du temps repart de là).
    /// `t_tdb_s` égal à l'instant courant ne fait rien. Aller vers le futur n'est pas un retour : refusé.
    ///
    /// Le journal de l'utilisateur n'est pas touché (ADR-0021, D53) ; les événements de simulation d'après le curseur
    /// restauré en sont retirés et redétectés (règle 8). Les événements d'époque <= `t_tdb_s` sont rejoués par la
    /// ré-intégration (l'état à `t_e` exact est donc APRÈS l'événement), ceux d'après restent planifiés.
    ///
    /// # Errors
    /// Celles de [`Self::check_rewind`] (rien n'a changé) ; erreur d'un propagateur sinon (la restauration d'un
    /// snapshot est toute ou rien : voir `restore_snapshot`).
    pub fn rewind_to(&mut self, t_tdb_s: f64) -> Result<(), WorldError> {
        self.check_rewind(t_tdb_s)?;
        // Retour au départ d'une avance longue ou avant : elle s'efface (exception à D53, D184).
        let erased: Vec<_> = self
            .long_advances()
            .filter(|(key, _)| t_tdb_s <= key.epoch_tdb_s)
            .collect();
        if t_tdb_s == self.time_tdb_s && erased.is_empty() {
            return Ok(());
        }
        let mut last_refusal = None;
        // État d'avant : rétabli si la ré-avance échoue (les snapshots oubliés sont un cache).
        let backup = self.capture();
        let old_log = self.log.clone();
        let old_statuses = self.statuses.clone();
        let old_creations = self.creations.clone();
        for (key, _) in &erased {
            let found = self
                .log
                .iter()
                .find(|e| EventKey::from(*e) == *key)
                .map(|e| e.id);
            if let Some(id) = found {
                self.log = self.log.without(id);
            }
        }
        if let Some((key, _)) = erased.first() {
            self.snapshots.invalidate_from(*key);
        }
        for snapshot in self.snapshots.candidates_before(t_tdb_s) {
            match self.restore_snapshot(&snapshot) {
                Ok(()) => {
                    self.snapshots.truncate_after(t_tdb_s);
                    // Les impacts d'après le curseur restauré sont des conséquences : retirés, la ré-avance les
                    // redétecte (ADR-0021 règle 8, ADR-0023 point 4).
                    self.prune_simulation_events();
                    self.prune_statuses();
                    // À l'arrivée d'une avance longue, l'état restauré est le bon : un balayage au-delà ferait avancer les
                    // intégrateurs réveillés plus loin qu'à l'arrivée.
                    let arrived = self.time_tdb_s == t_tdb_s
                        && !self.has_due_event()
                        && !self.has_contact_now()
                        && self.long_advances().any(|(_, until)| until == t_tdb_s);
                    let advanced = if arrived {
                        Ok(())
                    } else {
                        self.advance_to(t_tdb_s).map(drop)
                    };
                    let Err(e) = advanced else {
                        if let Some(until) = erased.iter().map(|(_, u)| *u).reduce(f64::max) {
                            self.erased_advance = Some(until);
                        }
                        return Ok(());
                    };
                    self.log = old_log;
                    let restored = self.restore_snapshot(&backup);
                    self.statuses = old_statuses;
                    self.creations = old_creations;
                    self.invalidate_read_plan();
                    self.snapshots.truncate_after(snapshot.t_tdb_s);
                    restored?;
                    return Err(e);
                }
                Err(e) => last_refusal = Some(e),
            }
        }
        self.log = old_log;
        // L'ancre existe toujours et t_tdb_s >= ancre : on n'arrive ici que si tous les snapshots ont été refusés.
        Err(last_refusal.unwrap_or(WorldError::RewindBeforeAnchor {
            t_tdb_s,
            anchor_tdb_s: self.anchor_tdb_s(),
        }))
    }

    /// Contexte de reconstruction d'un propagateur depuis un snapshot : ce qui vient de l'hôte (fils, catégories).
    /// Instant du monde et copie détachée de ses propagateurs (essai à blanc d'une avance) : les avancer ne change rien au
    /// monde. `None` : une région n'a pas de copie.
    pub(crate) fn detached_propagators(&self) -> Option<(f64, Vec<Box<dyn RegionPropagator>>)> {
        let ctx = self.rebuild_context();
        let copies = self
            .engines
            .iter()
            .map(|e| e.propagator.snapshot().instantiate(&ctx).ok())
            .collect::<Option<Vec<_>>>()?;
        Some((self.time_tdb_s, copies))
    }

    fn rebuild_context(&self) -> RebuildContext {
        RebuildContext {
            flat_planets: Arc::clone(&self.flat_planets),
            shards: self.cfg.threads,
            test_mass_categories: self
                .categories
                .iter()
                .filter(|c| c.dynamics_role() == DynamicsRole::TestMass)
                .map(|c| c.id())
                .collect(),
            oblate: Arc::default(),
            local_ids: Vec::new(),
            debris: std::collections::BTreeSet::new(),
            systems: self.systems.clone(),
        }
    }

    /// Restaure toutes les régions, ou aucune : le type et la cohérence du snapshot de chaque région sont vérifiés
    /// (`can_restore`), ou son instance neuve construite (`instantiate`), avant de restaurer la première. Rétablit aussi
    /// le magasin, les régions, `locals`, `index` (recalculé) et le curseur du journal ; les statuts d'événements de
    /// clé > curseur sont effacés. Le journal et les compteurs d'identifiants ne sont jamais restaurés (ADR-0021
    /// règle 1 et 7).
    ///
    /// Lot P5d (ADR-0021, préalables) : à niveau égal, le snapshot est restauré sur le propagateur vivant (chemin
    /// inchangé, mêmes bits) ; à niveau différent, le propagateur est REMPLACÉ par une instance neuve de la forme du
    /// snapshot (`PropagatorSnapshot::instantiate`). Toutes les instances sont construites et tous les refus connus
    /// avant le premier changement ; l'échange des propagateurs vient en dernier.
    pub(crate) fn restore_snapshot(&mut self, snapshot: &WorldSnapshot) -> Result<(), WorldError> {
        let count = snapshot.regions.len();
        if snapshot.propagators.len() != count || snapshot.locals.len() != count {
            return Err(invalid("snapshot du monde : régions incohérentes"));
        }
        // Appariement par `RegionId` (ADR-0030 point 3) : `None`, région à reconstruire.
        let live: Vec<Option<usize>> = snapshot
            .regions
            .iter()
            .map(|r| self.regions.iter().position(|l| l.id == r.id))
            .collect();
        let ctx = self.rebuild_context();
        let mut fresh = Vec::with_capacity(count);
        for (rank, saved) in snapshot.propagators.iter().enumerate() {
            let replaced = match (live[rank].map(|i| &self.engines[i]), saved.fidelity()) {
                (Some(engine), Some(level)) => {
                    level != engine.propagator.fidelity()
                        || engine.propagator.needs_instance_for(saved.as_ref())
                }
                (Some(_), None) => false,
                (None, _) => true,
            };
            fresh.push(if replaced {
                let instance = saved.instantiate(&ctx)?;
                let level = saved.fidelity();
                if level != Some(instance.fidelity())
                    || level != Some(snapshot.regions[rank].fidelity)
                {
                    return Err(invalid(format!(
                        "snapshot de la région de rang {rank} : niveau incohérent avec la région"
                    )));
                }
                Some(instance)
            } else {
                if let Some(i) = live[rank] {
                    self.engines[i].propagator.can_restore(saved.as_ref())?;
                }
                None
            });
        }
        // Restauration en place. Un échec après `can_restore` remet les régions déjà restaurées.
        let in_place: Vec<(usize, usize)> = (0..count)
            .filter(|rank| fresh[*rank].is_none())
            .filter_map(|rank| live[rank].map(|i| (rank, i)))
            .collect();
        let mut undo = Vec::new();
        for (k, &(rank, i)) in in_place.iter().enumerate() {
            let backup = (k + 1 < in_place.len()).then(|| self.engines[i].propagator.snapshot());
            if let Err(e) = self.engines[i]
                .propagator
                .restore(snapshot.propagators[rank].as_ref())
            {
                for (j, previous) in undo {
                    let engine: &mut Engine = &mut self.engines[j];
                    engine.propagator.restore(Box::as_ref(&previous))?;
                }
                return Err(e);
            }
            if let Some(backup) = backup {
                undo.push((i, backup));
            }
        }
        // Les régions absentes du snapshot sont retirées ; l'ordre est celui du snapshot.
        let mut old: Vec<Option<Engine>> = std::mem::take(&mut self.engines)
            .into_iter()
            .map(Some)
            .collect();
        for ((rank, instance), locals) in fresh.into_iter().enumerate().zip(&snapshot.locals) {
            let kept = live[rank].and_then(|i| old[i].take());
            let propagator = match (instance, kept) {
                (Some(instance), _) => instance,
                (None, Some(engine)) => engine.propagator,
                (None, None) => return Err(invalid("snapshot du monde : région sans propagateur")),
            };
            self.engines.push(Engine {
                propagator,
                locals: Arc::clone(locals),
            });
        }
        self.store = snapshot.store.clone();
        self.regions = Arc::clone(&snapshot.regions);
        self.rebuild_index();
        self.time_tdb_s = snapshot.t_tdb_s;
        self.applied = snapshot.applied;
        self.prune_statuses();
        self.suspension.clone_from(&snapshot.suspension);
        // Le rayon et la masse d'impact des masses-tests viennent du magasin (C4 du plan P6), que le snapshot du
        // propagateur ne porte pas : sans cette recopie, le rejeu détecterait les contacts d'un point sans rayon.
        for rank in 0..self.engines.len() {
            self.sync_contact_props(rank)?;
        }
        Ok(())
    }

    /// Ce qu'un saut de date perdrait (D57) : événements du journal (traités et planifiés) et objets ajoutés à
    /// l'exécution. Vide : le saut n'a besoin d'aucune confirmation.
    pub fn jump_loss(&self) -> JumpLoss {
        let treated = self.statuses.len();
        JumpLoss {
            applied_events: treated,
            pending_events: self.log.len().saturating_sub(treated),
            runtime_objects: self
                .store
                .iter()
                .filter(|o| o.id.0 >= FIRST_RUNTIME_OBJECT_ID)
                .count(),
            created_regions: self
                .regions
                .iter()
                .filter(|r| !self.origin.regions.iter().any(|o| o.id == r.id))
                .count(),
        }
    }

    /// EF-07 : saut à `t_tdb_s` (déjà converti de l'UTC saisi), SANS confirmation. Le saut démarre un nouveau scénario :
    /// il repart des données Horizons et perd donc le journal (ADR-0021 règle 1) et les objets ajoutés à l'exécution.
    /// Si le monde en contient (`jump_loss` non vide), le saut est refusé (`JumpDropsChanges`, qui nomme la perte) et
    /// le monde reste inchangé ; [`Self::jump_to_confirmed`] saute quand même (D57).
    ///
    /// Le saut passe par le constructeur de production ([`World::new_solar_with_categories`], le même que le
    /// démarrage) : conditions initiales de la grille Horizons au jour <= `t_tdb_s` intégrées jusqu'à l'instant exact
    /// (modele-dynamique.md), et, si le monde a été construit avec un index de masses-tests, ces masses-tests dérivées
    /// à la date cible ; nouvelle ancre, snapshots précédents oubliés. Seul le monde du système solaire (une région
    /// N-corps) peut sauter. I5 : un monde qui contient des masses-tests qu'aucun index ne sait recréer est refusé
    /// (`JumpWithTestMasses`). Les compteurs d'événements ne reculent pas (un `EventId` n'est jamais réutilisé).
    ///
    /// # Errors
    /// `OutOfRange` hors de la plage de DÉPART (1976-01-01 à 2076-12-31 TDB, bornes incluses) ou non fini ;
    /// `JumpDropsChanges` ; erreur de données ou de construction. Un refus laisse le monde inchangé.
    pub fn jump_to(
        &mut self,
        root: &DataRoot,
        ds: &DataSet,
        t_tdb_s: f64,
    ) -> Result<(), WorldError> {
        self.jump_to_with_progress(root, ds, t_tdb_s, &mut |_| {})
    }

    /// Comme [`Self::jump_to`], avec la progression de la reconstruction (voir `solar_initial_conditions`).
    ///
    /// # Errors
    /// Voir [`Self::jump_to`].
    pub fn jump_to_with_progress(
        &mut self,
        root: &DataRoot,
        ds: &DataSet,
        t_tdb_s: f64,
        progress: &mut dyn FnMut(f64),
    ) -> Result<(), WorldError> {
        check_start_range_tdb_s(t_tdb_s)?;
        let loss = self.jump_loss();
        if !loss.is_empty() {
            return Err(WorldError::JumpDropsChanges {
                loss,
                target_tdb_s: t_tdb_s,
            });
        }
        self.jump_unchecked(root, ds, t_tdb_s, progress).map(|_| ())
    }

    /// Saut confirmé (D57) : comme [`Self::jump_to`] mais le journal et les objets ajoutés sont abandonnés. Rend ce qui
    /// a été perdu, pour la notice.
    ///
    /// # Errors
    /// Celles de [`Self::jump_to`] sauf `JumpDropsChanges`.
    pub fn jump_to_confirmed(
        &mut self,
        root: &DataRoot,
        ds: &DataSet,
        t_tdb_s: f64,
    ) -> Result<JumpLoss, WorldError> {
        self.jump_to_confirmed_with_progress(root, ds, t_tdb_s, &mut |_| {})
    }

    /// Comme [`Self::jump_to_confirmed`], avec la progression de la reconstruction.
    ///
    /// # Errors
    /// Voir [`Self::jump_to_confirmed`].
    pub fn jump_to_confirmed_with_progress(
        &mut self,
        root: &DataRoot,
        ds: &DataSet,
        t_tdb_s: f64,
        progress: &mut dyn FnMut(f64),
    ) -> Result<JumpLoss, WorldError> {
        check_start_range_tdb_s(t_tdb_s)?;
        self.jump_unchecked(root, ds, t_tdb_s, progress)
    }

    fn jump_unchecked(
        &mut self,
        root: &DataRoot,
        ds: &DataSet,
        t_tdb_s: f64,
        progress: &mut dyn FnMut(f64),
    ) -> Result<JumpLoss, WorldError> {
        // La région 0 existe : la condition porte sur la structure, pas sur le niveau (après un `set-fidelity` le
        // niveau a pu changer ; le monde neuf est N-corps par construction, ADR-0020). Les régions créées sont perdues
        // comme les autres modifications (ADR-0030 point 4).
        if !self.regions.iter().any(|r| r.id == SOLAR_SYSTEM_REGION) {
            return Err(invalid(
                "saut de date : le monde n'a pas de région du système solaire",
            ));
        }
        // Les visiteurs réels se reconstruisent du jeu de données, sans index de masses-tests.
        let has_test_masses = self.store.iter().any(|o| {
            !(ds.visitors.is_some() && pandora_events::is_real_visitor(o))
                && self
                    .categories
                    .get(&o.category)
                    .is_some_and(|c| c.dynamics_role() == DynamicsRole::TestMass)
        });
        if has_test_masses && self.test_mass_index.is_none() {
            return Err(WorldError::JumpWithTestMasses);
        }
        let loss = self.jump_loss();
        let build = SolarBuild {
            root,
            ds,
            test_masses: self.test_mass_index.clone(),
            origin: self.regions[0].origin,
            cfg: self.cfg.clone(),
        };
        let mut fresh =
            World::new_solar_with_categories(self.categories.clone(), &build, t_tdb_s, progress)?;
        fresh.registries = self.registries.clone();
        // Les compteurs ne reculent jamais : un `EventId` ou un `ObjectId` d'avant le saut ne désigne rien après lui.
        fresh.next_event_id = self.next_event_id;
        fresh.next_seq = self.next_seq;
        fresh.next_simulation_seq = self.next_simulation_seq;
        fresh.next_runtime_object_id = fresh
            .next_runtime_object_id
            .max(self.next_runtime_object_id);
        fresh.next_region_id = fresh.next_region_id.max(self.next_region_id);
        *self = fresh;
        Ok(loss)
    }
}
