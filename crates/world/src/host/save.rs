//! Enregistrement et chargement d'une partie par l'hôte (D82, ADR-0027, A-38 à A-40).
//!
//! **Enregistrement** : le monde vivant n'est jamais avancé ni modifié. Sous le verrou, une capture détachée
//! (`World::game_source` : snapshot partagé, journal, statuts, compteurs clonés) ; verrou relâché, un monde temporaire
//! est reconstruit de cette capture, avancé jusqu'à la date présentée par tranches (arrêt testé entre deux), puis
//! `to_game` et écriture atomique. La partie est celle de la date présentée, quelle que soit l'avance du monde vivant.
//!
//! **Chargement** : lecture et construction hors verrou ; le monde courant n'est tenu que pour lire les registres et
//! pour l'échange final. Un refus laisse monde, journal, horloge et vue intacts. Le monde chargé est à la date
//! enregistrée, sans rejeu (reprise bit-identique pour le même binaire) ; `history_until` publie la limite de
//! l'historique.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use pandora_scenario::save::{read_save, write_save};
use pandora_scenario::{ImportWarning, Settings, ViewState};

use super::{HostNotice, SLICE_MAX_S, Worker, lock};
use crate::error::WorldError;
use crate::solar_build::SolarBuild;
use crate::world::World;
use crate::world_save::GameMeta;

impl Worker {
    /// `SaveGame` : `GameSaved(path)` ou `Rejected`. `Progress(1.0)` clôt toute progression annoncée.
    pub(super) fn save_game(&mut self, path: &Path, view: Option<ViewState>) {
        let mut announced = false;
        match self.try_save_game(path, view, &mut announced) {
            Ok(()) => self.push(HostNotice::GameSaved(path.to_path_buf())),
            Err(e) => self.reject(&e),
        }
        if announced {
            self.push(HostNotice::Progress {
                replay_fraction: 1.0,
            });
        }
    }

    fn try_save_game(
        &mut self,
        path: &Path,
        view: Option<ViewState>,
        announced: &mut bool,
    ) -> Result<(), WorldError> {
        // ADR-0027 point 4 : un hôte arrêté sur une erreur `Fatal` n'enregistre pas (son monde est celui d'avant
        // l'échec, mais l'utilisateur ne doit pas croire sauvegardé un état que l'application juge irrécupérable).
        if self.halted {
            return Err(WorldError::SaveHalted);
        }
        let ctx = self.import_context()?;
        let config = lock(&self.shared.scenario_config).clone();
        let meta = GameMeta {
            app_version: config.app_version,
            build_id: config.build_id,
            settings: Settings {
                solar_1pn: true,
                warp_s_per_s: self.clock.warp_s_per_s(),
                paused: self.clock.is_paused(),
            },
            view,
        };
        let (source, index, present_tdb_s) = {
            let world = lock(&self.shared.world);
            let present_tdb_s = self
                .clock
                .bounded_target_tdb_s(self.wall_s())
                .0
                .max(world.anchor_tdb_s())
                .min(world.time_tdb_s());
            (
                world.game_source(present_tdb_s)?,
                world.test_mass_index.clone(),
                present_tdb_s,
            )
        };
        let build = SolarBuild {
            root: &self.root,
            ds: &self.ds,
            test_masses: index,
            origin: ctx.origin,
            cfg: ctx.cfg,
        };
        let mut temp = source.into_world(ctx.reg, &build, &meta)?;
        if temp.time_tdb_s() < present_tdb_s {
            *announced = true;
            self.push(HostNotice::Progress {
                replay_fraction: 0.0,
            });
            self.advance_temp(&mut temp, present_tdb_s)?;
        } else {
            // Capture à la date même : si c'est le snapshot d'avant un événement de cette date (curseur avant
            // l'événement), le monde vivant l'a déjà appliqué. L'appliquer ici rend la partie conforme à ce que
            // l'utilisateur voit et fixe sa limite d'historique (EF-31b, D82). Sans événement dû : sans effet.
            temp.advance_to(present_tdb_s)?;
        }
        let file = temp.to_game(&meta)?;
        write_save(path, &file).map_err(WorldError::Save)
    }

    /// Avance le monde temporaire par tranches, hors verrou ; `shared.stop` est testé entre deux tranches.
    fn advance_temp(&self, temp: &mut World, present_tdb_s: f64) -> Result<(), WorldError> {
        let from_tdb_s = temp.time_tdb_s();
        let span_s = present_tdb_s - from_tdb_s;
        while temp.time_tdb_s() < present_tdb_s {
            if self.shared.stop.load(Ordering::Acquire) {
                return Err(WorldError::ReplayStopped);
            }
            let end_tdb_s = present_tdb_s.min(temp.time_tdb_s() + SLICE_MAX_S);
            temp.advance_to(end_tdb_s)?;
            let fraction = (end_tdb_s - from_tdb_s) / span_s;
            if fraction < 1.0 {
                self.push(HostNotice::Progress {
                    replay_fraction: fraction,
                });
            }
        }
        Ok(())
    }

    /// `LoadGame` : `GameLoaded(avertissements)` ou `Rejected`, le monde courant intact.
    pub(super) fn load_game(&mut self, path: &Path) {
        match self.try_load_game(path) {
            Ok(warnings) => self.push(HostNotice::GameLoaded(warnings)),
            Err(e) => self.reject(&e),
        }
    }

    fn try_load_game(&mut self, path: &Path) -> Result<Vec<ImportWarning>, WorldError> {
        let ctx = self.import_context()?;
        let config = lock(&self.shared.scenario_config).clone();
        let file = read_save(path).map_err(WorldError::Save)?;
        let h = &file.header;
        // Le facteur de temps du fichier est contrôlé avant tout calcul long (`time-invalid-warp`).
        self.clock
            .set_warp(self.wall_s(), h.settings.warp_s_per_s)
            .map_err(WorldError::Time)?;
        let index = self.load_test_masses(h.test_mass_set)?;
        let build = SolarBuild {
            root: &self.root,
            ds: &self.ds,
            test_masses: index,
            origin: ctx.origin,
            cfg: ctx.cfg,
        };
        let (fresh, mut warnings) = World::from_game(
            Arc::clone(&ctx.reg),
            &build,
            &file,
            config.known_message_keys,
        )?;
        if !h.build_id.is_empty() && h.build_id != config.build_id {
            warnings.push(ImportWarning::OtherBuild {
                saved: h.build_id.clone(),
            });
        }
        self.swap_in_game(fresh, h.present_tdb_s, h.settings, h.view);
        Ok(warnings)
    }

    /// Échange final sous le verrou, comme `swap_in` d'un import : monde, horloge (date, vitesse et pause du fichier),
    /// ancre, image de secours, vue mémorisée, limite de l'historique.
    fn swap_in_game(
        &mut self,
        fresh: World,
        present_tdb_s: f64,
        settings: Settings,
        view: Option<ViewState>,
    ) {
        let shared = Arc::clone(&self.shared);
        let mut world = lock(&shared.world);
        *world = fresh;
        let resume_tdb_s = match world.earliest_readable_tdb_s() {
            Some(earliest) if present_tdb_s < earliest => earliest,
            _ => present_tdb_s,
        };
        let wall_s = self.wall_s();
        let at_date = self.clock.jumped_to(wall_s, resume_tdb_s);
        let clock = at_date
            .set_warp(wall_s, settings.warp_s_per_s)
            .unwrap_or(at_date)
            .paused(wall_s, settings.paused);
        self.set_clock(clock);
        self.halted = false;
        shared
            .earliest_bits
            .store(world.anchor_tdb_s().to_bits(), Ordering::Release);
        *lock(&shared.imported_view) = view;
        self.refresh(&world);
    }
}
