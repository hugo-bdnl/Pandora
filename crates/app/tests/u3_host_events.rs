//! Lot U3d, tests en temps réel sur un hôte réel (plan U3 § 4, d7 et d8) : un formulaire d'`ui` construit les commandes,
//! `dispatch` les route comme le produit, l'hôte les applique, `EventsCache` relit le journal.
//!
//! Ces tests mesurent du temps réel : l'orchestrateur les isole dans `.config/nextest.toml` (plan U3 § 2.2 point 6).
//!
//! | Test | Critère du plan |
//! |---|---|
//! | `ef19_the_out_of_domain_warning_reaches_the_ui_within_one_second` | d7 |
//! | `a_created_body_appears_in_the_journal_and_can_be_cancelled` | d8 |

mod support;

use std::path::Path;
use std::time::{Duration, Instant};

use pandora_app::dispatch::{DispatchState, TimeContext, dispatch};
use pandora_app::product_events::EventsCache;
use pandora_app::product_ui::read_with_patience;
use pandora_events::{EventEnvelope, EventKey};
use pandora_i18n::{Catalog, Lang};
use pandora_model::{EventId, ObjectId};
use pandora_ui::panels::event_form::modify;
use pandora_ui::panels::event_form::modify::ModifyState;
use pandora_ui::panels::event_form::spawn::{self, SpawnState, TrajectoryChoice};
use pandora_ui::panels::event_form::when::PauseInfo;
use pandora_ui::{UiCommand, UiView};
use pandora_world::{HostHandle, HostNotice};
use support::{EARTH, Fixture, SUN, Scene};

const TIMEOUT: Duration = Duration::from_secs(120);
const WARNING_BUDGET: Duration = Duration::from_secs(1);
const TRIALS: u32 = 5;
const STAR_MASS_RANGE: &str = "event-warning-star-mass-range";

fn until(what: &str, mut condition: impl FnMut() -> bool) {
    let begun = Instant::now();
    while begun.elapsed() < TIMEOUT {
        if condition() {
            return;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("condition jamais atteinte : {what}");
}

/// Route une commande d'interface comme `ProductSource::apply_commands` : `dispatch`, puis les ordres à l'hôte.
fn route(host: &HostHandle, command: UiCommand) {
    let time = TimeContext {
        present_tdb_s: host.present_tdb_s().0,
        earliest_tdb_s: host.earliest_tdb_s(),
    };
    let done = dispatch(&DispatchState::default(), command, Path::new("user"), &time);
    assert!(done.notices.is_empty(), "refus local : {:?}", done.notices);
    for order in done.host {
        host.send(order).expect("ordre à l'hôte");
    }
}

/// Met le temps en pause comme l'utilisateur le fait en cours de route : le monde calcule en avance sur la date
/// affichée (jusqu'à 0,25 s en marche), et `SubmitNow` en pause s'applique à la date affichée, donc dans ce passé
/// proche du monde. Pause immédiate au démarrage : la date affichée dépasserait le monde, l'événement resterait planifié.
fn pause(host: &HostHandle) {
    until("le monde calcule en avance", || {
        host.time_tdb_s() > host.present_tdb_s().0 + 0.05
    });
    route(host, UiCommand::Pause(true));
    until("horloge en pause", || host.clock().is_paused());
}

/// Scène lue sur l'hôte, comme `run_ui` : objets, régions, état exact de l'objet choisi (relu jusqu'à ce que l'hôte
/// rende le verrou).
fn scene<'a>(fx: &'a Fixture, host: &HostHandle, selected: Option<ObjectId>) -> Scene<'a> {
    let (t, _) = host.present_tdb_s();
    let mut scene = Scene::new(fx, host.objects(), host.regions(), t);
    scene.paused = host.clock().is_paused();
    scene.selected_state = selected.and_then(|id| {
        read_with_patience(Duration::from_secs(5), || host.state_of(id, t)).map(|(s, _)| s)
    });
    scene
}

const NOT_RUNNING: PauseInfo = PauseInfo {
    running: false,
    paused_by_form: false,
};

fn commands_of(
    result: Result<Vec<UiCommand>, pandora_ui::panels::event_form::FormRefusal>,
) -> Vec<UiCommand> {
    result.expect("le formulaire accepte la saisie")
}

#[test]
fn ef19_the_out_of_domain_warning_reaches_the_ui_within_one_second() {
    let fx = Fixture::load();
    // Monde du produit : 14 corps et l'échantillon de masses-tests.
    let host = fx.host(true);
    pause(&host);
    let mut worst = Duration::ZERO;
    for trial in 0..TRIALS {
        let scene = scene(&fx, &host, Some(SUN));
        let view: UiView<'_> = scene.view(Some(SUN));
        // Soleil x (40 + essai) : au-dessus de 31 masses solaires, donc hors du domaine de la relation d'Eker (EF-19).
        let mut form = ModifyState::new(&view, SUN).expect("formulaire du Soleil");
        let solar_masses = f64::from(40 + trial);
        form.mass = format!("{}", solar_masses * view.event_limits.solar_mass_kg);
        let commands = commands_of(modify::commands(&form, &view, NOT_RUNNING));
        assert!(
            matches!(commands.as_slice(), [UiCommand::SubmitNow { .. }]),
            "{commands:?}"
        );
        host.notices();
        let begun = Instant::now();
        for command in commands {
            route(&host, command);
        }
        let mut seen: Vec<String> = Vec::new();
        let mut found = false;
        while !found && begun.elapsed() < TIMEOUT {
            for notice in host.notices() {
                match notice {
                    HostNotice::Report(_, report)
                        if report.warnings.iter().any(|w| w.0 == STAR_MASS_RANGE) =>
                    {
                        found = true;
                    }
                    other => seen.push(format!("{other:?}")),
                }
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        let elapsed = begun.elapsed();
        assert!(found, "essai {trial} : aucun avertissement ; vu : {seen:?}");
        worst = worst.max(elapsed);
        eprintln!("essai {trial} : avertissement après {elapsed:?}");
    }
    host.stop().expect("arrêt");
    assert!(
        worst < WARNING_BUDGET,
        "le plus lent : {worst:?}, budget {WARNING_BUDGET:?}"
    );
}

fn envelope_of(cache: &EventsCache) -> Option<&EventEnvelope> {
    cache.log.iter().next()
}

fn is_applied(cache: &EventsCache, event: &EventEnvelope) -> bool {
    !cache.statuses.skipped.contains_key(&event.id)
        && cache
            .statuses
            .applied
            .is_some_and(|cursor| EventKey::from(event) <= cursor)
}

#[test]
fn a_created_body_appears_in_the_journal_and_can_be_cancelled() {
    let fx = Fixture::load();
    let host = fx.host(true);
    pause(&host);
    let catalog = Catalog::new(Lang::En).expect("catalogue");

    // Un météore (préréglage), relatif à la Terre : même chemin que le formulaire « Créer un météore ».
    let scene = scene(&fx, &host, Some(EARTH));
    let view = scene.view(Some(EARTH));
    let mut form = SpawnState::new(&view, Some(EARTH)).with_default_name(&catalog);
    form.trajectory = TrajectoryChoice::Relative;
    form.reference = Some(EARTH);
    // Autour d'une planète, les distances se saisissent en km.
    form.sync_distance_unit(&view);
    form.position = ["1.0e5", "0", "0"].map(str::to_owned);
    let commands = commands_of(spawn::commands(&form, &view, NOT_RUNNING));
    assert!(matches!(commands.as_slice(), [UiCommand::SubmitNow { .. }]));
    let before = host.objects().len();

    for command in commands {
        route(&host, command);
    }
    let mut cache = EventsCache::ready(&fx.data);
    let mut created: Option<(EventId, ObjectId)> = None;
    until("ligne « appliqué » au journal", || {
        cache = std::mem::take(&mut cache).refreshed(&host, &fx.data, &host.notices());
        let Some(event) = envelope_of(&cache) else {
            return false;
        };
        created = event.payload["object"]
            .as_u64()
            .map(|object| (event.id, ObjectId(object)));
        is_applied(&cache, event)
    });
    let (event, object) = created.expect("événement créé");
    assert_eq!(cache.log.len(), 1, "une seule ligne au journal");
    until("objet créé visible", || {
        host.objects().get(object).is_some()
    });
    assert_eq!(host.objects().len(), before + 1);

    // Annuler : la ligne disparaît et l'objet avec elle.
    route(&host, UiCommand::Cancel(event));
    until("ligne retirée du journal", || {
        cache = std::mem::take(&mut cache).refreshed(&host, &fx.data, &host.notices());
        cache.log.is_empty()
    });
    until("objet retiré", || host.objects().get(object).is_none());
    assert_eq!(host.objects().len(), before);
    assert!(cache.statuses.skipped.is_empty());
    host.stop().expect("arrêt");
}
