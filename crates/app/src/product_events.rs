//! Vue des événements pour l'interface (lot U3, plan U3 § 2.3 et § 2.4) : `EventsCache` relit `HostHandle::events()` au
//! plus quatre fois par seconde et aussitôt après une notice d'événement ; `event_limits` et `spawn_presets` tirent les
//! bornes et les préréglages de `content`, de `sim` et de `data`, jamais de valeurs écrites de mémoire (`ui` ne dépend
//! ni de `content` ni de `sim`). `product.rs` n'est plus modifié depuis la couture d'U3a : tout passe par ici.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use pandora_content::events::spawn::{MASSIVE_THRESHOLD_KG, NAME_MAX_CHARS};
use pandora_content::{bounds, stellar};
use pandora_data::DataSet;
use pandora_events::{EventKey, EventLog};
use pandora_i18n::keys::ui as ui_keys;
use pandora_model::{EventId, MessageKey};
use pandora_sim::aim::{AIM_IMPACT_PARAMETER_MAX, AIM_SPAN_MAX_S};
use pandora_sim::constants::{
    GM_SUN_NOMINAL_M3_PER_S2, GRAVITATIONAL_CONSTANT_M3_PER_KG_S2, SPEED_OF_LIGHT_M_PER_S,
};
use pandora_ui::{DateInput, EventLimits, EventStatusesView, SkipView, SpawnKindView, SpawnPreset};
use pandora_world::host::NOTICE_JUMP_CHANGES_DROPPED;
use pandora_world::time::SIM_MAX_TDB_S;
use pandora_world::{EventsView, HostHandle, HostNotice, SkipReason};

use crate::dispatch::resolve_date;
use crate::system_report::expected_reports;

/// Période minimale entre deux lectures du journal (4 lectures par seconde au plus, hors notice d'événement).
pub const EVENTS_REFRESH_PERIOD: Duration = Duration::from_millis(250);

/// Identifiant Horizons de la Terre dans `data/bodies/bodies.json` (préréglage « planète »).
const EARTH_HORIZONS_ID: &str = "399";
/// Masse volumique des préréglages « météore » et « astéroïde », kg/m³ : celle du scénario de démonstration EF-30
/// (`data/scenarios/demo-meteor-moon.pandora.json`). Plausibilité : densité moyenne des astéroïdes de type S,
/// 2,72 ± 0,54 g/cm³ (Carry 2012, Planet. Space Sci. 73, 98, Table 3 ; `docs/physics/impacts.md`, « Préréglages de
/// l'interface »).
const PRESET_DENSITY_KG_PER_M3: f64 = 3_000.0;
/// Rayon du préréglage « météore », m (scénario de démonstration EF-30).
const METEOR_RADIUS_M: f64 = 10.0;
/// Rayon du préréglage « astéroïde », m (`impacts.md`, « Préréglages de l'interface », validé le 2026-11-15).
const ASTEROID_RADIUS_M: f64 = 1_000.0;

/// Ce que `UiView` emprunte chaque image : journal, statuts, limites, préréglages. Valeurs remplacées, jamais mutées.
#[derive(Debug, Default)]
pub struct EventsCache {
    pub log: EventLog,
    pub statuses: EventStatusesView,
    pub limits: EventLimits,
    pub presets: Vec<SpawnPreset>,
    /// Événements dont le journal attend un rapport de système ; recalculé quand le journal change.
    pub expected_reports: Arc<BTreeSet<EventId>>,
    /// Instant de la dernière lecture de `HostHandle::events`.
    last_read: Option<Instant>,
}

/// Bornes des formulaires : celles de `content::bounds`, du seuil masse-test / corps massif de `spawn-body`, de
/// `sim::aim` et du domaine de `content::stellar` (test d2 `event_limits_equal_content_bounds`).
pub fn event_limits() -> EventLimits {
    EventLimits {
        mass_max_kg: bounds::MASS_MAX_KG,
        massive_mass_min_kg: bounds::MASSIVE_MASS_MIN_KG,
        radius_max_m: bounds::RADIUS_MAX_M,
        position_max_m: bounds::POSITION_MAX_M,
        speed_max_m_per_s: bounds::VELOCITY_MAX_OVER_C * SPEED_OF_LIGHT_M_PER_S,
        massive_threshold_kg: MASSIVE_THRESHOLD_KG,
        impact_parameter_max: AIM_IMPACT_PARAMETER_MAX,
        aim_span_max_s: AIM_SPAN_MAX_S,
        star_domain_solar: (stellar::DOMAIN_MIN_SOLAR, stellar::DOMAIN_MAX_SOLAR),
        solar_mass_kg: GM_SUN_NOMINAL_M3_PER_S2 / GRAVITATIONAL_CONSTANT_M3_PER_KG_S2,
        name_max_chars: NAME_MAX_CHARS,
    }
}

/// Masse d'une boule homogène des préréglages, kg.
fn ball_mass_kg(radius_m: f64) -> f64 {
    4.0 / 3.0 * std::f64::consts::PI * radius_m * radius_m * radius_m * PRESET_DENSITY_KG_PER_M3
}

/// Préréglages des quatre types de corps créés (plan U3 § 2.4) :
/// - météore : R = 10 m, rho = 3 000 kg/m³ (scénario EF-30) ;
/// - astéroïde : R = 1 km, rho = 3 000 kg/m³ (Carry 2012 ; `impacts.md`) ;
/// - planète : GM / G et rayon de la Terre de `bodies.json` ;
/// - étoile : GM☉ᴺ / G et R☉ᴺ nominales (IAU 2015 B3, `content::stellar`).
///
/// La planète manque si la Terre est absente des données : le formulaire garde alors ses champs vides, et l'absence est
/// journalisée.
pub fn spawn_presets(data: &DataSet) -> Vec<SpawnPreset> {
    let g = GRAVITATIONAL_CONSTANT_M3_PER_KG_S2;
    let mut presets = vec![
        SpawnPreset {
            kind: SpawnKindView::Meteor,
            mass_kg: ball_mass_kg(METEOR_RADIUS_M),
            radius_m: METEOR_RADIUS_M,
        },
        SpawnPreset {
            kind: SpawnKindView::Asteroid,
            mass_kg: ball_mass_kg(ASTEROID_RADIUS_M),
            radius_m: ASTEROID_RADIUS_M,
        },
    ];
    match data
        .bodies
        .iter()
        .find(|b| b.horizons_id == EARTH_HORIZONS_ID)
    {
        Some(earth) => presets.push(SpawnPreset {
            kind: SpawnKindView::Planet,
            mass_kg: earth.gm_m3_per_s2.value_si / g,
            radius_m: earth.radius_m.value_si,
        }),
        None => log::warn!("préréglage « planète » absent : la Terre n'est pas dans les données"),
    }
    presets.push(SpawnPreset {
        kind: SpawnKindView::Star,
        mass_kg: GM_SUN_NOMINAL_M3_PER_S2 / g,
        radius_m: stellar::RADIUS_SUN_NOMINAL_M,
    });
    presets
}

/// Cette notice change-t-elle le journal ou les statuts ? Événement appliqué, ignoré ou refusé, rapport, recalcul
/// terminé, saut qui a perdu des changements, import.
fn changes_events(notice: &HostNotice) -> bool {
    match notice {
        HostNotice::EventApplied(_)
        | HostNotice::EventSkipped { .. }
        | HostNotice::Rejected { .. }
        | HostNotice::Report(..)
        | HostNotice::Imported(_)
        | HostNotice::GameLoaded(_) => true,
        HostNotice::Progress { replay_fraction } => *replay_fraction >= 1.0,
        HostNotice::Notice { key, .. } => key.0 == NOTICE_JUMP_CHANGES_DROPPED,
        HostNotice::Fatal { .. }
        | HostNotice::Exported(_)
        | HostNotice::GameSaved(_)
        | HostNotice::SystemReport(_) => false,
    }
}

/// Curseur et événements ignorés de l'hôte ; le motif devient une clé que l'interface traduit.
fn statuses_of(
    applied: Option<EventKey>,
    skipped: BTreeMap<EventId, SkipReason>,
    history_until: Option<EventKey>,
) -> EventStatusesView {
    EventStatusesView {
        applied,
        skipped: skipped
            .into_iter()
            .map(|(id, reason)| {
                let view = SkipView {
                    key: MessageKey::from_static(reason.key),
                    args: reason.args,
                };
                (id, view)
            })
            .collect(),
        // A-44 : limite des événements d'une partie chargée, visibles mais non annulables.
        history_until,
    }
}

impl EventsCache {
    /// Cache dont les limites et les préréglages sont déjà remplis (journal vide, aucune lecture faite).
    pub fn ready(data: &DataSet) -> Self {
        Self {
            limits: event_limits(),
            presets: spawn_presets(data),
            ..Self::default()
        }
    }

    /// Rafraîchit la vue après les notices de l'image : relecture de `HostHandle::events` au plus 4 fois par seconde, et
    /// aussitôt après une notice qui change le journal ; limites et préréglages remplis à la première image.
    pub fn refreshed(self, host: &HostHandle, data: &DataSet, notices: &[HostNotice]) -> Self {
        self.refreshed_with(Instant::now(), data, notices, host.history_until(), || {
            host.events()
        })
    }

    /// Relit le journal tout de suite, hors cadence (`survivor::lost_body`). L'hôte publie le journal avant la vue : il
    /// contient alors tout ce que l'image montre.
    pub fn reread(self, host: &HostHandle, data: &DataSet) -> Self {
        let due = Self {
            last_read: None,
            ..self
        };
        due.refreshed(host, data, &[])
    }

    /// Comme [`Self::refreshed`], avec l'instant de l'image, la limite d'historique (`HostHandle::history_until`, relue
    /// à chaque image : un verrou, et elle change au chargement d'une partie) et la lecture injectés (test de cadence
    /// d5).
    pub fn refreshed_with(
        self,
        now: Instant,
        data: &DataSet,
        notices: &[HostNotice],
        history_until: Option<EventKey>,
        read: impl FnOnce() -> EventsView,
    ) -> Self {
        let (limits, presets) = if self.limits == EventLimits::default() {
            (event_limits(), spawn_presets(data))
        } else {
            (self.limits, self.presets)
        };
        let due = self
            .last_read
            .is_none_or(|last| now.saturating_duration_since(last) >= EVENTS_REFRESH_PERIOD)
            || notices.iter().any(changes_events);
        if !due {
            return Self {
                log: self.log,
                statuses: EventStatusesView {
                    history_until,
                    ..self.statuses
                },
                limits,
                presets,
                expected_reports: self.expected_reports,
                last_read: self.last_read,
            };
        }
        let view = read();
        let expected_reports = if view.log == self.log {
            self.expected_reports
        } else {
            Arc::new(expected_reports(&view.log))
        };
        Self {
            expected_reports,
            log: view.log,
            statuses: statuses_of(view.applied, view.skipped, history_until),
            limits,
            presets,
            last_read: Some(now),
        }
    }
}

/// Date UTC saisie d'un formulaire d'événement vers un instant TDB de la plage de simulation (`dispatch::resolve_date`).
pub fn tdb_of_text(text: &str) -> DateInput {
    let notice = match resolve_date(text, SIM_MAX_TDB_S) {
        Ok(t) => return DateInput::Tdb(t),
        Err(notice) => notice,
    };
    let arg = |name: &str| {
        notice
            .args
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    };
    match notice.key.0.as_ref() {
        ui_keys::DATE_FORMAT => DateInput::Format,
        ui_keys::SIM_LIMIT => DateInput::BeyondLimit,
        ui_keys::DATE_OUT_OF_RANGE => DateInput::OutOfRange {
            min: arg("min"),
            max: arg("max"),
        },
        _ => DateInput::Invalid,
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::path::Path;

    use super::*;

    fn data() -> DataSet {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let root = pandora_data::locate_root(Some(&dir), Path::new(".")).expect("racine");
        pandora_data::load(&root).expect("données")
    }

    fn empty_view() -> EventsView {
        EventsView {
            log: EventLog::default(),
            applied: None,
            skipped: BTreeMap::new(),
        }
    }

    /// Durée d'une image à 60 Hz, arrondie par excès (15 images = 250,5 ms).
    const FRAME: Duration = Duration::from_micros(16_700);

    /// Joue `frames` images de `FRAME`, avec `notices_at(k)` pour l'image `k` ; rend le nombre de lectures.
    fn reads_over(frames: u32, notices_at: impl Fn(u32) -> Vec<HostNotice>) -> u32 {
        let data = data();
        let base = Instant::now();
        let reads = Cell::new(0_u32);
        let mut cache = EventsCache::default();
        for k in 0..frames {
            cache = cache.refreshed_with(base + FRAME * k, &data, &notices_at(k), None, || {
                reads.set(reads.get() + 1);
                empty_view()
            });
        }
        reads.get()
    }

    #[test]
    fn the_events_view_is_read_at_most_four_times_per_second_and_after_event_notices() {
        // 60 images (un peu moins d'une seconde) sans notice : une lecture à l'image 0, puis toutes les 250 ms.
        let quiet = reads_over(60, |_| Vec::new());
        assert!((3..=4).contains(&quiet), "{quiet} lectures sur 60 images");
        // Une notice d'événement à l'image 7 : lecture dans la même image, en plus de la cadence.
        let with_notice = reads_over(7, |_| Vec::new());
        assert_eq!(with_notice, 1, "une seule lecture avant l'image 7");
        let after = reads_over(8, |k| {
            if k == 7 {
                vec![HostNotice::EventApplied(EventId(1))]
            } else {
                Vec::new()
            }
        });
        assert_eq!(after, 2, "la notice force la lecture de l'image 7");
    }

    #[test]
    fn every_event_notice_forces_a_read_and_other_notices_do_not() {
        let key = |text: &'static str| pandora_model::MessageKey::from_static(text);
        let forcing = [
            HostNotice::EventApplied(EventId(1)),
            HostNotice::EventSkipped {
                event: EventId(2),
                key: key("world-event-not-found"),
                args: Vec::new(),
            },
            HostNotice::Rejected {
                key: key("world-event-not-found"),
                args: Vec::new(),
            },
            HostNotice::Progress {
                replay_fraction: 1.0,
            },
            HostNotice::Notice {
                key: key(pandora_world::host::NOTICE_JUMP_CHANGES_DROPPED),
                args: Vec::new(),
            },
        ];
        let silent = [
            HostNotice::Progress {
                replay_fraction: 0.5,
            },
            HostNotice::Notice {
                key: key("world-publish-failed"),
                args: Vec::new(),
            },
        ];
        let data = data();
        let probe = |notice: HostNotice| {
            let base = Instant::now();
            let reads = Cell::new(0_u32);
            let cache = EventsCache::default().refreshed_with(base, &data, &[], None, || {
                reads.set(reads.get() + 1);
                empty_view()
            });
            // 10 ms plus tard : la cadence n'autorise pas de lecture, seule la notice peut la forcer.
            let _ = cache.refreshed_with(
                base + Duration::from_millis(10),
                &data,
                std::slice::from_ref(&notice),
                None,
                || {
                    reads.set(reads.get() + 1);
                    empty_view()
                },
            );
            reads.get()
        };
        for notice in forcing {
            assert_eq!(probe(notice.clone()), 2, "{notice:?}");
        }
        for notice in silent {
            assert_eq!(probe(notice.clone()), 1, "{notice:?}");
        }
    }

    #[test]
    fn the_cursor_and_skip_reasons_reach_the_ui_view_with_their_arguments() {
        let data = data();
        let mut view = empty_view();
        view.applied = Some(EventKey {
            epoch_tdb_s: 5.0,
            seq: 3,
        });
        view.skipped.insert(
            EventId(7),
            SkipReason {
                key: "world-event-not-found",
                args: vec![("event".to_owned(), "7".to_owned())],
            },
        );
        let cache =
            EventsCache::default().refreshed_with(Instant::now(), &data, &[], None, || view);
        assert_eq!(
            cache.statuses.applied,
            Some(EventKey {
                epoch_tdb_s: 5.0,
                seq: 3
            })
        );
        let skipped = &cache.statuses.skipped[&EventId(7)];
        assert_eq!(skipped.key.0.as_ref(), "world-event-not-found");
        assert_eq!(skipped.args, vec![("event".to_owned(), "7".to_owned())]);
    }

    #[test]
    fn the_history_bound_reaches_the_statuses_even_between_two_reads() {
        let data = data();
        let bound = EventKey {
            epoch_tdb_s: 9.0,
            seq: 2,
        };
        let base = Instant::now();
        let cache = EventsCache::default().refreshed_with(base, &data, &[], None, empty_view);
        assert_eq!(cache.statuses.history_until, None);
        // 10 ms plus tard : pas de relecture du journal, mais la limite nouvelle est reprise.
        let cache = cache.refreshed_with(
            base + Duration::from_millis(10),
            &data,
            &[],
            Some(bound),
            || panic!("aucune relecture"),
        );
        assert_eq!(cache.statuses.history_until, Some(bound));
        // Une lecture ne l'efface pas non plus.
        let cache = cache.refreshed_with(
            base + Duration::from_secs(1),
            &data,
            &[],
            Some(bound),
            empty_view,
        );
        assert_eq!(cache.statuses.history_until, Some(bound));
    }

    #[test]
    fn limits_and_presets_are_filled_on_the_first_refresh_and_kept() {
        let data = data();
        let cache =
            EventsCache::default().refreshed_with(Instant::now(), &data, &[], None, empty_view);
        assert_eq!(cache.limits, event_limits());
        assert_eq!(cache.presets.len(), 4);
        let again = cache.refreshed_with(Instant::now(), &data, &[], None, empty_view);
        assert_eq!(again.presets.len(), 4);
    }

    #[test]
    fn ca230_the_expected_reports_follow_the_journal_and_are_kept_while_it_does_not_change() {
        let data = data();
        let log = || {
            let mut view = empty_view();
            view.log = EventLog::from_envelopes(vec![pandora_events::EventEnvelope {
                id: EventId(1),
                seq: 1,
                epoch_tdb_s: 1.0,
                kind: pandora_events::EventKind(pandora_content::events::remove::KIND.to_owned()),
                schema_version: 1,
                origin: pandora_events::EventOrigin::User,
                payload: serde_json::json!({"object": 0}),
            }])
            .expect("journal");
            view
        };
        let base = Instant::now();
        let first = EventsCache::default().refreshed_with(base, &data, &[], None, log);
        assert!(first.expected_reports.contains(&EventId(1)));
        let kept = Arc::clone(&first.expected_reports);
        let next = first.refreshed_with(base + Duration::from_secs(1), &data, &[], None, log);
        assert!(Arc::ptr_eq(&kept, &next.expected_reports));
    }

    #[test]
    fn the_default_cache_is_an_empty_journal() {
        let cache = EventsCache::default();
        assert!(cache.log.is_empty() && cache.presets.is_empty());
        assert!(cache.statuses.skipped.is_empty());
    }

    #[test]
    fn tdb_of_text_follows_the_simulation_range() {
        assert!(matches!(
            tdb_of_text("2026-01-01 00:00:00"),
            DateInput::Tdb(t) if t.is_finite()
        ));
        assert_eq!(tdb_of_text("demain"), DateInput::Format);
        assert_eq!(tdb_of_text("2026-02-30 00:00:00"), DateInput::Invalid);
        // CA-216 : planifier après 2076, jusqu'à la borne.
        for ok in ["2100-01-01 00:00:00", "12077-03-15 00:00:00"] {
            assert!(matches!(tdb_of_text(ok), DateInput::Tdb(_)), "{ok}");
        }
        for beyond in ["12077-03-17 00:00:00", "99999-01-01 00:00:00"] {
            assert_eq!(tdb_of_text(beyond), DateInput::BeyondLimit, "{beyond}");
        }
        // Avant 1976 : le refus d'E2.1, dont la borne haute citée est acceptée.
        let DateInput::OutOfRange { min, max } = tdb_of_text("1970-01-01 00:00:00") else {
            panic!("refus attendu");
        };
        assert!(max.starts_with("12077-03-1"), "{max}");
        for bound in [min, max] {
            assert!(matches!(tdb_of_text(&bound), DateInput::Tdb(_)), "{bound}");
        }
    }
}
