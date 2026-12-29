//! Export et import d'un scénario (lot P8b, EF-31, ADR-0014, ADR-0021 règle 8, ADR-0023 point 4).
//!
//! `to_scenario` décrit l'état REJOUABLE : ancre, date affichée, jeu de masses-tests, empreintes de données, réglages,
//! régions de l'ancre et événements de l'UTILISATEUR seuls (les impacts et les `tidal-warning` se redétectent au rejeu).
//! `from_scenario` est un constructeur : il ne touche aucun monde existant, donc un refus laisse tout intact (ENF-19).
//! Aucun chemin lu dans un fichier de scénario n'est ouvert (ENF-19) : les empreintes ne servent que de chaînes à comparer.

use std::collections::BTreeMap;
use std::sync::Arc;

use pandora_events::{EventEnvelope, EventError, EventLog, EventOrigin, Registries};
use pandora_model::{FileDigest, Region};
use pandora_scenario::{
    CURRENT_VERSION, FORMAT_ID, ImportError, ImportWarning, Scenario, Settings, TestMassSetName,
    ViewState, check_identifier,
};

use crate::error::WorldError;
use crate::solar_build::SolarBuild;
use crate::visitors::built_with_visitors;
use crate::world::{SOLAR_SYSTEM_REGION, World};
use crate::world_suspend::LONG_ADVANCE_KIND;

/// Ce que le monde ne connaît pas et que l'hôte ou la CLI fournit à l'export.
#[derive(Debug, Clone)]
pub struct ScenarioMeta {
    pub app_version: String,
    pub build_id: String,
    /// Date affichée à l'export, s TDB (`t0 <= present <= fin de plage`).
    pub present_tdb_s: f64,
    /// `solar_1pn` est écrit à `true` quel que soit ce champ : le monde l'impose en E1.1 (1PN tant qu'un primaire existe,
    /// modele-dynamique.md). `warp_s_per_s` et `paused` sont ceux de l'horloge de l'hôte.
    pub settings: Settings,
    pub view: Option<ViewState>,
}

pub(crate) fn set_name(set: pandora_data::testmasses::TestMassSet) -> TestMassSetName {
    match set {
        pandora_data::testmasses::TestMassSet::Full => TestMassSetName::Full,
        pandora_data::testmasses::TestMassSet::Sample => TestMassSetName::Sample,
    }
}

/// Une seule région solaire à l'ancre : la seule forme que `from_scenario` sait reconstruire en E1.1.
fn is_single_solar_region(regions: &[Region]) -> bool {
    regions.len() == 1 && regions[0].id == SOLAR_SYSTEM_REGION
}

/// Borne exclusive d'un `RegionId` créé : la moitié de `u32`, comme `MAX_USER_IDENTIFIER` pour `u64`. Sans elle
/// `next_region_id` sature et la partie enregistrée ne se recharge plus.
const MAX_REGION_ID: u32 = 1 << 31;

/// # Errors
/// `Scenario(LimitExceeded)` si `id >= MAX_REGION_ID`.
pub(crate) fn check_region_identifier(id: u32) -> Result<(), WorldError> {
    if id >= MAX_REGION_ID {
        return Err(WorldError::Scenario(ImportError::LimitExceeded {
            what: "region-id",
            max: (MAX_REGION_ID - 1) as usize,
        }));
    }
    Ok(())
}

/// Les `EventId`, les `seq`, les `RegionId` et les `ObjectId` créés (si les registres sont connus) sont sous `MAX_USER_IDENTIFIER`
/// (revue P8, M1) : au-delà, `next_event_id` / `next_seq` saturent ou rejoignent la bande des `seq` de simulation
/// (`SIMULATION_SEQ_BASE`), et le monde importé échoue à son premier impact (`event-duplicate-*`) ou refuse toute saisie.
/// Seuls les événements d'origine `User` sont contrôlés. Appelé par `with_event_log` (public) et, plus tôt, par `from_scenario`.
pub(crate) fn check_log_identifiers(
    log: &EventLog,
    reg: Option<&Registries>,
) -> Result<(), WorldError> {
    // Un événement de simulation a un `seq` dans la bande haute par construction : l'appelant le refuse sous son propre
    // nom (`SimulationEventImported`), il n'est pas contrôlé ici.
    for e in log.iter().filter(|e| e.origin == EventOrigin::User) {
        check_identifier("event-id", e.id.0).map_err(WorldError::Scenario)?;
        check_identifier("event-seq", e.seq).map_err(WorldError::Scenario)?;
        let Some(t) = reg.and_then(|r| r.events.get(&e.kind)) else {
            continue;
        };
        for id in t.created_object_ids(&e.payload) {
            check_identifier("object-id", id).map_err(WorldError::Scenario)?;
        }
        for id in t.created_region_ids(&e.payload) {
            check_region_identifier(id)?;
        }
    }
    Ok(())
}

/// Chaque événement a un type des registres (d9) : au rejeu, un type absent serait seulement ignoré (`Skipped`), ce qui
/// ferait d'un fichier incohérent un monde silencieusement différent. `parse` le refuse déjà ; `from_scenario` est public.
fn check_event_kinds(log: &EventLog, reg: &Registries) -> Result<(), WorldError> {
    match log.iter().find(|e| reg.events.get(&e.kind).is_none()) {
        Some(e) => Err(EventError::UnknownKind(e.kind.clone()).into()),
        None => Ok(()),
    }
}

/// Avertissements `DataDigestMismatch` : chaque chemin de l'union dont l'empreinte diffère ou manque d'un côté, triés par
/// chemin (ordre des listes indifférent).
fn digest_warnings(saved: &[FileDigest], current: &[FileDigest]) -> Vec<ImportWarning> {
    let by_path = |list: &[FileDigest]| -> BTreeMap<String, [u8; 32]> {
        list.iter().map(|d| (d.path.clone(), d.sha256)).collect()
    };
    let (saved, current) = (by_path(saved), by_path(current));
    let mut paths: Vec<&String> = saved.keys().chain(current.keys()).collect();
    paths.sort();
    paths.dedup();
    paths
        .into_iter()
        .filter(|p| saved.get(*p) != current.get(*p))
        .map(|p| ImportWarning::DataDigestMismatch { path: p.clone() })
        .collect()
}

impl World {
    /// Exporte l'état rejouable du monde (§ 2.1 et 2.2 du plan P8) : journal de l'utilisateur seul, passé et futur, dans
    /// l'ordre des clés ; régions et ancre ; empreintes et jeu de masses-tests du monde. Lecture seule.
    ///
    /// # Errors
    /// `ScenarioUnsupported` : monde qui n'a pas été construit depuis `data/` (empreintes vides) ou dont l'ancre n'a pas
    /// exactement une région solaire. Un nombre non fini n'est refusé qu'à l'écriture (`ExportError::NonFinite`).
    pub fn to_scenario(&self, meta: &ScenarioMeta) -> Result<Scenario, WorldError> {
        let regions = Arc::clone(&self.origin.regions);
        if self.data_digests.is_empty() || !is_single_solar_region(&regions) {
            return Err(WorldError::ScenarioUnsupported);
        }
        let events: Vec<EventEnvelope> = self
            .log
            .iter()
            .filter(|e| e.origin == EventOrigin::User)
            .cloned()
            .collect();
        Ok(Scenario {
            format: FORMAT_ID.to_owned(),
            version: CURRENT_VERSION,
            app_version: meta.app_version.clone(),
            build_id: meta.build_id.clone(),
            t0_tdb_s: self.origin.t0_tdb_s,
            present_tdb_s: meta.present_tdb_s,
            data_digests: self.data_digests.clone(),
            test_mass_set: self.test_mass_index.as_ref().map(|i| set_name(i.set)),
            universe_seed: 0,
            generators: Vec::new(),
            settings: Settings {
                solar_1pn: true,
                ..meta.settings
            },
            regions: regions.as_ref().clone(),
            events,
            view: meta.view,
        })
    }

    /// EF-31. `build.test_masses` est l'index du jeu `s.test_mass_set`, chargé par l'appelant SANS repli. Contrôles :
    /// jeu, `solar_1pn`, régions (égalité exacte avec celles du monde neuf) ; puis construction à `s.t0_tdb_s`, journal
    /// (`EventLog::from_envelopes` en O(n log n)), comparaison des empreintes. Le monde rendu est à son ancre : l'appelant
    /// l'avance jusqu'à `s.present_tdb_s` (D64). Ne touche aucun monde existant.
    ///
    /// # Errors
    /// `ScenarioMismatch` (`test-mass-set`, `solar-1pn`, `regions`) ; `Data` (date hors des données) ; `Event` (journal
    /// invalide, type d'événement absent des registres) ; `Scenario(LimitExceeded)` (identifiant hors borne) ; `EventBeforeAnchor` ; `SimulationEventImported`.
    pub fn from_scenario(
        reg: Arc<Registries>,
        build: &SolarBuild<'_>,
        s: &Scenario,
        progress: &mut dyn FnMut(f64),
    ) -> Result<(World, Vec<ImportWarning>), WorldError> {
        let built_set = build.test_masses.as_ref().map(|i| set_name(i.set));
        if s.test_mass_set != built_set {
            return Err(WorldError::ScenarioMismatch {
                what: "test-mass-set",
            });
        }
        if !s.settings.solar_1pn {
            return Err(WorldError::ScenarioMismatch { what: "solar-1pn" });
        }
        // Contrôles du journal avant la construction (longue) : un fichier hostile est refusé tout de suite.
        let log = EventLog::from_envelopes(s.events.clone())?;
        check_event_kinds(&log, &reg)?;
        check_log_identifiers(&log, Some(&reg))?;
        check_long_advances(log.iter(), s.present_tdb_s)?;
        let world = World::new_solar_replayed(
            reg,
            build,
            s.t0_tdb_s,
            progress,
            built_with_visitors(&s.data_digests),
        )?;
        if s.regions.as_slice() != world.snapshots.anchor_regions().as_slice() {
            return Err(WorldError::ScenarioMismatch { what: "regions" });
        }
        let world = world.with_event_log(log)?;
        let warnings = digest_warnings(&s.data_digests, world.data_digests());
        Ok((world, warnings))
    }
}

/// Aucune avance longue d'un fichier ne finit après l'instant du monde qu'il décrit : lue, elle installerait un monde
/// suspendu ou lancerait une suspension en lecture normale (ADR-0033 § 3). Aucun export n'en produit : l'hôte refuse tout
/// enregistrement pendant une avance, et une avance finie, arrêtée ou effacée finit avant la date présentée.
pub(crate) fn check_long_advances<'a>(
    events: impl IntoIterator<Item = &'a EventEnvelope>,
    present_tdb_s: f64,
) -> Result<(), WorldError> {
    for e in events.into_iter().filter(|e| e.kind.0 == LONG_ADVANCE_KIND) {
        let Some(until_tdb_s) = e.payload.get("until_tdb_s").and_then(|v| v.as_f64()) else {
            continue;
        };
        if until_tdb_s > present_tdb_s {
            return Err(WorldError::InsideLongAdvance {
                start_tdb_s: e.epoch_tdb_s,
                until_tdb_s,
            });
        }
    }
    Ok(())
}
