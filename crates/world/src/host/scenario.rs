//! Export et import d'un scénario par l'hôte (lot P8d, EF-31, EF-32, ENF-19, ADR-0014 point 2, décision D64).
//!
//! **Export** : sous le verrou du monde, `World::to_scenario` (lecture seule) ; verrou relâché, puis `write_file`
//! (écriture atomique par fichier temporaire et renommage) : un échec laisse le fichier cible intact.
//!
//! **Import**, sur le fil de l'hôte, jamais celui du rendu. Le monde courant est tenu au plus deux fois, brièvement :
//! une lecture (registres, configuration, origine de la région) et l'échange final. Tout le reste se fait sur un monde
//! NEUF (lecture et analyse du fichier, construction, rejeu de l'ancre `t0` à la date enregistrée par tranches de
//! `SLICE_MAX_S`, arrêt testé entre deux tranches), si bien qu'une erreur à n'importe quelle étape laisse le monde, le
//! journal, l'horloge, l'ancre et l'image de secours exactement comme avant, et que la présentation n'attend jamais.
//!
//! Rejeu (D64) : le monde importé est à son ancre `t0` ; l'hôte l'avance jusqu'à `present_tdb_s` (les événements
//! `Skipped` du rejeu sont signalés, les événements appliqués et leurs rapports ne le sont pas : ils appartiennent à un
//! passé déjà vu ; les notices `EventSkipped` sont gardées dans un tampon et poussées avant `Imported` (la file évince les plus anciennes), jamais si
//! l'import échoue : un monde jamais installé n'annonce rien), puis restaure vitesse du temps et pause du fichier. Aucune variante de `HostNotice` n'est ajoutée.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use pandora_coords::UniversePos;
use pandora_data::FIRST_RUNTIME_OBJECT_ID;
use pandora_data::testmasses::{TestMassIndex, TestMassSet, load_index_of};
use pandora_events::Registries;
use pandora_model::MessageKey;
use pandora_scenario::{
    ImportLimits, ImportWarning, Scenario, Settings, TestMassSetName, ViewState, read_file,
    write_file,
};

use super::{HostNotice, SLICE_MAX_S, ScenarioConfig, Worker, lock, push_shared};
use crate::error::WorldError;
use crate::solar_build::SolarBuild;
use crate::time::{SIM_MAX_TDB_S, T0_MAX_TDB_S, T0_MIN_TDB_S};
use crate::world::{AdvanceReport, World, WorldConfig};
use crate::world_scenario::ScenarioMeta;

/// Part de la progression annoncée pour la construction du monde neuf quand un rejeu suit ; le rejeu occupe le reste.
/// Sans rejeu (date enregistrée = ancre), la construction occupe tout l'intervalle.
const BUILD_SHARE: f64 = 0.25;

/// Résultat d'un import réussi : avertissements, et notices `EventSkipped` du rejeu à pousser avant `Imported`.
struct Imported {
    warnings: Vec<ImportWarning>,
    skipped: Vec<HostNotice>,
}

/// Ce que l'import lit brièvement sur le monde courant.
pub(super) struct Context {
    pub(super) reg: Arc<Registries>,
    pub(super) cfg: WorldConfig,
    pub(super) origin: UniversePos,
}

impl Worker {
    /// `Export` et `ExportWithView` : `Exported(path)` ou `Rejected { key, args }`.
    pub(super) fn export(&mut self, path: &Path, view: Option<ViewState>) {
        let result = self
            .snapshot_scenario(view)
            .and_then(|s| write_file(path, &s).map_err(WorldError::Export));
        match result {
            Ok(()) => self.push(HostNotice::Exported(path.to_path_buf())),
            Err(e) => self.reject(&e),
        }
    }

    /// Le scénario du monde courant, pris sous le verrou (lecture seule). La date enregistrée est la date présentée de
    /// l'horloge, au plus tôt l'ancre ; vitesse du temps et pause sont celles de l'horloge.
    fn snapshot_scenario(&self, view: Option<ViewState>) -> Result<Scenario, WorldError> {
        let config = lock(&self.shared.scenario_config).clone();
        let world = lock(&self.shared.world);
        let present_tdb_s = self
            .clock
            .bounded_target_tdb_s(self.wall_s())
            .0
            .max(world.anchor_tdb_s());
        world.to_scenario(&ScenarioMeta {
            app_version: config.app_version,
            build_id: config.build_id,
            present_tdb_s,
            settings: Settings {
                solar_1pn: true,
                warp_s_per_s: self.clock.warp_s_per_s(),
                paused: self.clock.is_paused(),
            },
            view,
        })
    }

    /// `Import` : `Imported(avertissements)` ou `Rejected`. `Progress(1.0)` clôt toujours une progression annoncée.
    pub(super) fn import(&mut self, path: &Path) {
        let mut announced = false;
        match self.try_import(path, &mut announced) {
            Ok(done) => {
                // `Imported` en dernier : la file bornée évince les plus anciennes notices, jamais celle qui ferme le flux.
                done.skipped.into_iter().for_each(|n| self.push(n));
                self.push(HostNotice::Imported(done.warnings));
            }
            Err(e) => self.reject(&e),
        }
        if announced {
            self.push(HostNotice::Progress {
                replay_fraction: 1.0,
            });
        }
    }

    fn try_import(&mut self, path: &Path, announced: &mut bool) -> Result<Imported, WorldError> {
        let ctx = self.import_context()?;
        let config = lock(&self.shared.scenario_config).clone();
        let (scenario, mut warnings) = read_scenario(path, &ctx.reg, &config)?;
        // Le facteur de temps du fichier est contrôlé avant tout calcul long (`time-invalid-warp`).
        self.clock
            .set_warp(self.wall_s(), scenario.settings.warp_s_per_s)
            .map_err(WorldError::Time)?;
        let index = self.load_test_masses(scenario.test_mass_set)?;
        *announced = true;
        self.push(HostNotice::Progress {
            replay_fraction: 0.0,
        });
        let mut skipped = Vec::new();
        let fresh = self.build_and_replay(&ctx, index, &scenario, &mut warnings, &mut skipped)?;
        self.swap_in(fresh, &scenario);
        Ok(Imported { warnings, skipped })
    }

    /// Lecture brève du monde courant : registres, configuration, origine de la région de l'ancre.
    pub(super) fn import_context(&self) -> Result<Context, WorldError> {
        let world = lock(&self.shared.world);
        let reg = world
            .registries
            .clone()
            .ok_or(WorldError::EventsUnavailable)?;
        let origin = world
            .regions
            .first()
            .map(|r| r.origin)
            .ok_or(WorldError::ScenarioUnsupported)?;
        Ok(Context {
            reg,
            cfg: world.cfg.clone(),
            origin,
        })
    }

    /// Index du jeu désigné, SANS repli : un jeu complet absent est une erreur de données, jamais l'échantillon (ENF-23).
    pub(super) fn load_test_masses(
        &self,
        set: Option<TestMassSetName>,
    ) -> Result<Option<Arc<TestMassIndex>>, WorldError> {
        let set = match set {
            None => return Ok(None),
            Some(TestMassSetName::Full) => TestMassSet::Full,
            Some(TestMassSetName::Sample) => TestMassSet::Sample,
        };
        load_index_of(&self.root, &self.ds.sources, set)
            .map(|index| Some(Arc::new(index)))
            .map_err(WorldError::Data)
    }

    /// Construit le monde neuf (progression de construction mise à l'échelle) puis le rejoue jusqu'à la date enregistrée.
    fn build_and_replay(
        &mut self,
        ctx: &Context,
        index: Option<Arc<TestMassIndex>>,
        s: &Scenario,
        warnings: &mut Vec<ImportWarning>,
        skipped: &mut Vec<HostNotice>,
    ) -> Result<World, WorldError> {
        let build = SolarBuild {
            root: &self.root,
            ds: &self.ds,
            test_masses: index,
            origin: ctx.origin,
            cfg: ctx.cfg.clone(),
        };
        let share = if s.present_tdb_s > s.t0_tdb_s {
            BUILD_SHARE
        } else {
            1.0
        };
        let shared = Arc::clone(&self.shared);
        let (mut fresh, built) =
            World::from_scenario(Arc::clone(&ctx.reg), &build, s, &mut |fraction| {
                // 0 et 1 sont annoncés par l'hôte, autour de l'opération entière.
                if fraction > 0.0 && fraction < 1.0 {
                    push_shared(
                        &shared,
                        HostNotice::Progress {
                            replay_fraction: fraction * share,
                        },
                    );
                }
            })?;
        warnings.extend(built);
        self.replay_to(&mut fresh, share, s.present_tdb_s, skipped)?;
        Ok(fresh)
    }

    /// Avance le monde neuf de son ancre à `present_tdb_s` par tranches, hors verrou. `share` : part de progression
    /// déjà consommée par la construction. L'arrêt (`Worker::stop_requested`) est testé avant chaque tranche et une
    /// dernière fois avant l'échange : `ReplayStopped`.
    /// Les notices `EventSkipped` sont rendues dans `skipped`, pas poussées.
    fn replay_to(
        &mut self,
        fresh: &mut World,
        share: f64,
        present_tdb_s: f64,
        skipped: &mut Vec<HostNotice>,
    ) -> Result<(), WorldError> {
        let from_tdb_s = fresh.time_tdb_s();
        let span_s = present_tdb_s - from_tdb_s;
        loop {
            if self.stop_requested() {
                return Err(WorldError::ReplayStopped);
            }
            if fresh.time_tdb_s() >= present_tdb_s {
                return Ok(());
            }
            let end_tdb_s = present_tdb_s.min(fresh.time_tdb_s() + SLICE_MAX_S);
            let report = fresh.advance_to(end_tdb_s)?;
            skipped.extend(skipped_notices(&report));
            let fraction = share + (1.0 - share) * ((end_tdb_s - from_tdb_s) / span_s);
            if fraction < 1.0 {
                self.push(HostNotice::Progress {
                    replay_fraction: fraction,
                });
            }
        }
    }

    /// Échange final sous le verrou : monde, horloge (date enregistrée, puis vitesse et pause du fichier), ancre, image
    /// de secours, vue mémorisée. La date est relevée au premier instant lisible si un événement massif a vidé l'anneau
    /// derrière elle (comme `resume_clock`).
    fn swap_in(&mut self, fresh: World, s: &Scenario) {
        let shared = Arc::clone(&self.shared);
        let mut world = lock(&shared.world);
        *world = fresh;
        let resume_tdb_s = match world.earliest_readable_tdb_s() {
            Some(earliest) if s.present_tdb_s < earliest => earliest,
            _ => s.present_tdb_s,
        };
        let wall_s = self.wall_s();
        let at_date = self.clock.jumped_to(wall_s, resume_tdb_s);
        // Le facteur a été contrôlé avant la construction ; le repli ne sert qu'à ne jamais paniquer.
        let clock = at_date
            .set_warp(wall_s, s.settings.warp_s_per_s)
            .unwrap_or(at_date)
            .paused(wall_s, s.settings.paused);
        self.set_clock(clock);
        self.halted = false;
        shared
            .earliest_bits
            .store(world.anchor_tdb_s().to_bits(), Ordering::Release);
        *lock(&shared.imported_view) = s.view;
        self.refresh(&world);
    }
}

/// Un événement devenu inapplicable pendant le rejeu reste au journal : il est signalé comme en production, mais
/// seulement une fois le monde installé (`import` pousse ces notices avant `Imported`).
fn skipped_notices(report: &AdvanceReport) -> impl Iterator<Item = HostNotice> + '_ {
    report
        .skipped
        .iter()
        .map(|(id, reason)| HostNotice::EventSkipped {
            event: *id,
            key: MessageKey::from_static(reason.key),
            args: reason.args.clone(),
        })
}

/// `read_file` puis `parse` (limites tirées de la configuration et des constantes du monde) ; sans verrou.
fn read_scenario(
    path: &Path,
    reg: &Registries,
    config: &ScenarioConfig,
) -> Result<(Scenario, Vec<ImportWarning>), WorldError> {
    let generators: Vec<(&str, u32)> = config
        .known_generators
        .iter()
        .map(|(name, version)| (name.as_str(), *version))
        .collect();
    let limits = ImportLimits {
        t_min_tdb_s: T0_MIN_TDB_S,
        t0_max_tdb_s: T0_MAX_TDB_S,
        t_max_tdb_s: SIM_MAX_TDB_S,
        first_runtime_object_id: FIRST_RUNTIME_OBJECT_ID,
        known_message_keys: config.known_message_keys,
        known_generators: &generators,
        current_build_id: &config.build_id,
    };
    read_file(path, reg, &limits).map_err(WorldError::Scenario)
}
