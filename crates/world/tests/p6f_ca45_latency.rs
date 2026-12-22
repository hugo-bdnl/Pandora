//! P6f, CA-45 : latence d'un événement immédiat à 1 an/s sur la scène de référence (plan-p6.md § 6.1, ADR-0009 règle 6).
//!
//! Scène : le monde du PRODUIT d'E1.2 (26 corps massifs dont 12 lunes en 5 sous-systèmes, `Fixture::load`) et le jeu COMPLET de 10^4 masses-tests (absent : échec explicite, jamais de repli sur
//! l'échantillon), `WorldConfig::threads` = 6, `host::spawn`, `SetWarp(31 557 600)`, 3 s de chauffe. Date de départ :
//! 1976-01-01 par défaut (`T0_YEAR_DEFAULT`, variable `PANDORA_CA45_T0_YEAR`), la date des mesures consignées, et non
//! 2026 : 60 essais de ~1,7 an consomment ~100 ans simulés (d'où un hôte neuf par classe), la plage du monde s'arrête en 2076 ; le coût du monde ne
//! dépend pas de la date (même scène, mêmes 10 000 masses-tests).
//!
//! Un hôte NEUF par classe (3 x 20 essais, ~1,7 an simulé chacun, ~34 ans par classe depuis 1976 : la dernière date reste avant 2070,
//! assertion en fin de classe) ; le CSV garde son format, les essais sont rangés par classe.
//!
//! 20 essais `Lune` (lot 4c, CA-159) : `SubmitNow` d'un `modify-body` du GM d'Io (x 1,001 puis retour au GM d'origine, en alternance),
//! événement sur un membre qui coupe le sous-système de Jupiter à `t_e` (ADR-0029 § 4) sans le dissoudre : le même essai se rejoue 20 fois.
//!
//! 20 essais `MasseTest` : `SubmitNow` d'un `spawn-body` de météore de 10^7 kg à 3 au du Soleil. 20 essais `Massif` :
//! `SubmitNow` alternant `spawn-body` d'un astéroïde de 10^17 kg à 3 au et `remove-body` de ce même corps. Classes
//! jouées l'une après l'autre (`MasseTest`, `Massif`, `Lune`), 1,5 s entre deux essais (`GAP`, protocole CA-45). Présentation simulée à 60 Hz (`present_tdb_s()` puis `latest_into`).
//!
//! Latence : heure murale entre l'envoi de la commande et la première image exacte (`latest_into` vrai) dont l'instant est
//! au moins `t_e`, reçue après la notice `EventApplied` de l'événement ; `t_e` est lu au journal (après la fenêtre de
//! mesure, jamais pendant : cette lecture prend le verrou du monde). Une seconde latence, « image quelconque » (exacte ou
//! non), est consignée à titre indicatif.
//!
//! Période de présentation : 60 Hz (16 667 us, cadence du produit) par défaut, protocole révisé du plan § 6.1 ;
//! `PANDORA_CA45_TICK_US` la remplace. Avec le jeu complet une image coûte ~4,6 ms sous le verrou du monde : à 1 ms
//! (`PANDORA_CA45_TICK_US=1000`, variante conservée, fichiers suffixés `-1ms`) la présentation affame le simulateur, le
//! monde prend des centaines de jours de retard et plus aucune image n'est exacte (voir
//! `measurements/p6/ca45-lecture.md`).
//!
//! Sorties : sans variable, `measurements/p6/ca45-latency.csv` et `measurements/p6/ca45-summary.md` (dossier
//! surchargeable par `PANDORA_CA45_OUT_DIR`, suffixe par `PANDORA_CA45_SUFFIX`). Machine et état de charge :
//! `PANDORA_CA45_MACHINE`, `PANDORA_CA45_NOTE`.
//!
//! `cargo nextest run -p pandora-world --release --locked --run-ignored ignored-only -E 'test(ca45)' --no-capture`

mod p5a_common;

use std::fmt::Write as _;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

use p5a_common::Fixture;
use pandora_data::calendar;
use pandora_data::testmasses::{TestMassSet, load_index_of};
use pandora_events::{EventKind, EventOrigin};
use pandora_model::galactic::solar_system_origin;
use pandora_model::{EventId, ObjectId, PropertyKey, RegionId};
use pandora_sim::constants::{AU_M, DAY_S, GM_SUN_M3_PER_S2, JULIAN_YEAR_S};
use pandora_world::host::{HostCommand, HostHandle, HostNotice, spawn};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{EventStatus, FrameState, SolarBuild, World, WorldConfig};
use serde_json::{Value, json};

const THREADS: usize = 6;
const TRIALS_PER_CLASS: usize = 20;
const WARP_S_PER_S: f64 = JULIAN_YEAR_S;
const WARMUP: Duration = Duration::from_secs(3);
const GAP: Duration = Duration::from_millis(1500);
/// Période de présentation du protocole révisé (60 Hz, 16 667 us) ; `PANDORA_CA45_TICK_US` la remplace (variante : 1000).
const TICK_PROTOCOL_US: u64 = 16_667;
/// Période de la variante à 1 ms, dont les fichiers de sortie portent le suffixe `-1ms`.
const TICK_1MS_US: u64 = 1000;
/// Année de départ par défaut (1er janvier), celle des mesures consignées.
const T0_YEAR_DEFAULT: i32 = 1976;
/// Chaque classe (hôte neuf) doit finir avant le 1er janvier de cette année : marge sur la plage du monde (2076-12-31).
const LAST_YEAR_MARGIN: i32 = 2070;
/// Marge d'un essai complet au-delà de `GAP` et du délai (relève des notices, arrêt de fenêtre).
const TRIAL_SLACK: Duration = Duration::from_secs(1);
const TRIAL_TIMEOUT: Duration = Duration::from_secs(10);
/// Attente maximale après la notice quand aucune image exacte n'arrive (monde en retard sur l'horloge).
const AFTER_NOTICE_MAX: Duration = Duration::from_millis(300);
/// Borne haute sûre de `t_e - (date présentée avant l'envoi)` : le monde a au plus 32 j d'avance sur la date présentée
/// (`MAX_LEAD_S`) et l'hôte relève ses ordres entre deux tranches de 32 j ; la fenêtre se ferme quand l'image exacte
/// présentée passe cette borne.
const WINDOW_SIM_S: f64 = 64.0 * DAY_S;
const CRITERION_S: f64 = 0.5;
const METEOR_MASS_KG: f64 = 1.0e7;
const METEOR_RADIUS_M: f64 = 9.27;
const ASTEROID_MASS_KG: f64 = 1.0e17;
const ASTEROID_RADIUS_M: f64 = 30_000.0;
/// Classes jouées, une par hôte neuf.
const CLASSES: [Class; 3] = [Class::TestMass, Class::Massive, Class::Moon];
/// Io (premier membre de sous-système du monde du produit, `data/bodies/`) : la lune des essais `Lune`.
const IO: u64 = 14;
/// Facteur de GM d'Io appliqué un essai `Lune` sur deux (l'autre le remet au GM d'origine) : un `modify-body` de propriété sur un
/// membre, sans état saisi (la date `t_e` d'un `SubmitNow` n'est connue qu'à l'application), qui coupe le système de Jupiter.
const MOON_GM_FACTOR: f64 = 1.001;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Class {
    TestMass,
    Massive,
    /// Événement sur un membre de sous-système (une lune) : coupe dure du global et du système (CA-159, lot 4c d'E1.2).
    Moon,
}

impl Class {
    fn label(self) -> &'static str {
        match self {
            Self::TestMass => "MasseTest",
            Self::Massive => "Massif",
            Self::Moon => "Lune",
        }
    }
}

/// Une image présentée : instant mural, instant simulé demandé, exactitude, instant simulé de l'image rendue.
struct Sample {
    wall: Instant,
    t_present_tdb_s: f64,
    exact: bool,
    frame_tdb_s: f64,
}

/// Présentation simulée : un `latest_into` par tick (60 Hz par défaut).
struct Presenter<'a> {
    host: &'a HostHandle,
    frame: FrameState,
    bounded: usize,
    next_tick: Instant,
    tick: Duration,
}

impl<'a> Presenter<'a> {
    fn new(host: &'a HostHandle) -> Self {
        Self {
            host,
            frame: FrameState {
                t_tdb_s: 0.0,
                objects: Vec::new(),
                test_mass_positions: Vec::new(),
                fidelity_by_region: Vec::new(),
            },
            bounded: 0,
            next_tick: Instant::now(),
            tick: Duration::from_micros(tick_us()),
        }
    }

    /// Attend le prochain tick (attente active : `sleep` a la granularité du minuteur de Windows), relève les
    /// notices puis présente une image.
    fn tick(&mut self) -> (Vec<(Instant, HostNotice)>, Sample) {
        self.next_tick += self.tick;
        while Instant::now() < self.next_tick {
            std::thread::yield_now();
        }
        let polled = Instant::now();
        let notices = self
            .host
            .notices()
            .into_iter()
            .map(|n| (polled, n))
            .collect();
        let (t_present_tdb_s, bounded) = self.host.present_tdb_s();
        self.bounded += usize::from(bounded);
        let exact = self.host.latest_into(t_present_tdb_s, &mut self.frame);
        let sample = Sample {
            wall: Instant::now(),
            t_present_tdb_s,
            exact,
            frame_tdb_s: self.frame.t_tdb_s,
        };
        (notices, sample)
    }

    fn run_for(&mut self, duration: Duration) {
        let end = Instant::now() + duration;
        while Instant::now() < end {
            for (_, n) in self.tick().0 {
                refuse_failure(&n);
            }
        }
        self.next_tick = Instant::now();
    }
}

fn refuse_failure(n: &HostNotice) {
    if let HostNotice::Rejected { .. }
    | HostNotice::Fatal { .. }
    | HostNotice::EventSkipped { .. } = n
    {
        panic!("notice d'échec : {n:?}");
    }
}

/// Position et vitesse circulaires à 3 au, au point de phase `phase_rad`.
fn orbit_state(phase_rad: f64) -> Value {
    let r = 3.0 * AU_M;
    let v = (GM_SUN_M3_PER_S2 / r).sqrt();
    let (s, c) = (
        pandora_sim::det_math::sin(phase_rad),
        pandora_sim::det_math::cos(phase_rad),
    );
    json!({ "position_m": [r * c, r * s, 0.4 * AU_M], "velocity_m_per_s": [-v * s, v * c, 0.0] })
}

fn spawn_payload(class: Class, trial: usize) -> Value {
    let (kind, name, mass, radius) = match class {
        Class::Moon => unreachable!("l'événement Lune est un modify-body, voir `moon_payload`"),
        Class::TestMass => ("meteor", "CA-45 météore", METEOR_MASS_KG, METEOR_RADIUS_M),
        Class::Massive => (
            "asteroid",
            "CA-45 astéroïde",
            ASTEROID_MASS_KG,
            ASTEROID_RADIUS_M,
        ),
    };
    json!({
        "object": 4_294_967_296_u64, "kind": kind, "name": name, "region": 0,
        "mass_kg": mass, "radius_m": radius,
        "trajectory": { "frame": "barycentric", "state": orbit_state(0.3 + 0.7 * trial as f64) },
    })
}

/// `modify-body` du GM d'Io : `gm_io_m3_per_s2 * MOON_GM_FACTOR` aux essais `Lune` pairs, le GM d'origine aux impairs.
fn moon_payload(gm_io_m3_per_s2: f64, moon_trial: usize) -> Value {
    let gm = if moon_trial.is_multiple_of(2) {
        gm_io_m3_per_s2 * MOON_GM_FACTOR
    } else {
        gm_io_m3_per_s2
    };
    json!({ "object": IO, "properties": [{ "key": "gm", "value_si": gm, "unit": "M3PerS2" }] })
}

fn kind(k: &str) -> EventKind {
    EventKind(k.to_owned())
}

/// Mesures brutes d'un essai.
struct Trial {
    index: usize,
    class: Class,
    operation: &'static str,
    t_e_tdb_s: f64,
    /// Protocole du plan (§ 6.1) : première image EXACTE d'instant >= `t_e` ; `None` si aucune avant la fermeture.
    latency_exact_s: Option<f64>,
    /// Première image, exacte ou non, dont l'instant simulé est >= `t_e` (ce que l'utilisateur voit du monde après).
    latency_any_s: Option<f64>,
    apply_notice_s: f64,
    /// Présentation bloquée pendant l'essai ou événement introuvable : essai écrit avec l'opération `INVALID`, latences à ne pas lire.
    invalid: bool,
    /// `t_e` moins la date présentée à l'envoi : positif, le monde a de l'avance (au plus 32 j) ; négatif, le monde est
    /// en retard sur l'horloge de présentation (la présentation lui est alors arrimée à ce retard).
    lead_at_submit_s: f64,
    clock_jump_s: f64,
}

/// Opération d'un essai non joué (plage épuisée) : ligne du CSV à latences vides, lue comme infinie par `tools/q4c/parsers.py`.
/// Opération d'un essai joué dont la présentation a été bloquée plus de `MAX_TICK_GAP` (ou dont l'événement n'a pas été retrouvé).
const INVALID: &str = "invalide-presentation-bloquee";
/// Écart maximal toléré entre deux ticks de présentation d'un essai.
const MAX_TICK_GAP: Duration = Duration::from_secs(1);
const UNPLAYED: &str = "non-joue-plage-epuisee";

/// Essai non joué : aucune notice, aucune image, latence infinie (colonnes vides du CSV, `NaN` pour les dates).
fn unplayed(index: usize, class: Class) -> Trial {
    Trial {
        index,
        class,
        operation: UNPLAYED,
        t_e_tdb_s: f64::NAN,
        latency_exact_s: None,
        latency_any_s: None,
        apply_notice_s: f64::NAN,
        invalid: false,
        lead_at_submit_s: f64::NAN,
        clock_jump_s: 0.0,
    }
}

/// Fenêtre fermée : notice reçue et, soit une image exacte au-delà de la borne `t_e`, soit `AFTER_NOTICE_MAX` écoulé depuis
/// la notice (le monde ne rattrape pas l'horloge : aucune image exacte n'arrive).
fn window_closed(applied: &[(Instant, EventId)], s: &Sample, present_before: f64) -> bool {
    let Some((notice_at, _)) = applied.first() else {
        return false;
    };
    let exact_ok = s.exact && s.t_present_tdb_s >= present_before + WINDOW_SIM_S;
    exact_ok || s.wall.duration_since(*notice_at) >= AFTER_NOTICE_MAX
}

/// Envoie `command`, présente au rythme du tick jusqu'à fermeture de la fenêtre, puis calcule les latences après coup.
fn measure(p: &mut Presenter<'_>, command: HostCommand) -> Trial {
    let host = p.host;
    let _ = host.notices();
    let id_before = newest_user_event(host).map(|(id, _)| id.0);
    let present_before = host.present_tdb_s().0;
    let t_send = Instant::now();
    host.send(command).expect("commande");
    let (mut samples, mut applied) = (Vec::new(), Vec::new());
    loop {
        let (notices, sample) = p.tick();
        for (at, n) in notices {
            refuse_failure(&n);
            if let HostNotice::EventApplied(id) = n {
                applied.push((at, id));
            }
        }
        let closed = window_closed(&applied, &sample, present_before);
        samples.push(sample);
        if closed || t_send.elapsed() >= TRIAL_TIMEOUT {
            break;
        }
    }
    p.next_tick = Instant::now();
    // Présentation bloquée (deux ticks espacés de plus de `MAX_TICK_GAP`) : les latences de l'essai ne sont pas celles du produit.
    let blocked = samples
        .windows(2)
        .any(|w| w[1].wall.duration_since(w[0].wall) > MAX_TICK_GAP);
    // Événement soumis par cet essai : le plus récent de l'utilisateur, d'identifiant supérieur à celui d'avant l'envoi. Lecture par
    // `host.events()` (`try_lock`, sinon la vue publiée) : jamais le verrou bloquant du monde (famine du banc, monde en retard).
    let newest =
        newest_user_event(host).filter(|(id, _)| id_before.is_none_or(|before| id.0 > before));
    let (id, t_e, event_missing) =
        newest.map_or((EventId(0), f64::NAN, true), |(id, t)| (id, t, false));
    let notice_at = applied.iter().find(|(_, a)| *a == id).map(|(at, _)| *at);
    let after = |pred: &dyn Fn(&Sample) -> bool| {
        let notice_at = notice_at?;
        samples
            .iter()
            .find(|s| s.wall >= notice_at && pred(s))
            .map(|s| s.wall.duration_since(t_send).as_secs_f64())
    };
    Trial {
        index: 0,
        class: Class::TestMass,
        operation: "",
        t_e_tdb_s: t_e,
        latency_exact_s: after(&|s| s.exact && s.t_present_tdb_s >= t_e),
        latency_any_s: after(&|s| s.frame_tdb_s >= t_e),
        apply_notice_s: notice_at.map_or(f64::NAN, |at| at.duration_since(t_send).as_secs_f64()),
        invalid: blocked || event_missing,
        lead_at_submit_s: t_e - present_before,
        clock_jump_s: samples
            .windows(2)
            .map(|w| w[0].t_present_tdb_s - w[1].t_present_tdb_s)
            .fold(0.0_f64, f64::max),
    }
}

/// Identifiant et époque du dernier événement de l'utilisateur au journal.
fn newest_user_event(host: &HostHandle) -> Option<(EventId, f64)> {
    host.events()
        .log
        .iter()
        .filter(|e| e.origin == EventOrigin::User)
        .max_by_key(|e| e.id)
        .map(|e| (e.id, e.epoch_tdb_s))
}

/// Identifiant d'objet attribué au dernier `spawn-body` du journal.
fn last_spawned_object(host: &HostHandle) -> Option<u64> {
    host.events()
        .log
        .iter()
        .filter(|e| e.kind.0 == "spawn-body")
        .max_by_key(|e| e.id)
        .and_then(|e| e.payload["object"].as_u64())
}

fn build_world(fx: &Fixture, t0_tdb_s: f64) -> World {
    let index = load_index_of(&fx.root, &fx.ds.sources, TestMassSet::Full)
        .expect("jeu complet data/testmasses/full/ requis : jamais de repli sur l'échantillon");
    assert_eq!(index.entries.len(), 10_000);
    let build = SolarBuild {
        root: &fx.root,
        ds: &fx.ds,
        test_masses: Some(Arc::new(index)),
        origin: solar_system_origin(),
        cfg: WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads: THREADS,
        },
    };
    let registries = Arc::new(pandora_content::builtin().expect("registres livrés"));
    let world = World::new_solar(registries, &build, t0_tdb_s, &mut |_| {}).expect("monde");
    // Le monde du produit (lot 4c d'E1.2, CA-159) : 26 corps massifs, 5 sous-systèmes vivants (donc des lunes à couper).
    assert_eq!(fx.ds.bodies.len(), 26, "monde du produit à 26 corps");
    assert_eq!(world.live_subsystems(RegionId(0)), Some(5));
    world
}

/// Les essais d'UNE classe sur un hôte neuf, démarré en `t0_year` : chaque classe repart de 1976, jamais d'enchaînement des 60 essais
/// sur un même monde (~1,7 an simulé par essai : 60 essais dépasseraient la plage de 2076). Rend les essais et la date présentée finale.
fn run_class(
    host: &HostHandle,
    class: Class,
    first_index: usize,
    gm_io_m3_per_s2: f64,
) -> (Vec<Trial>, f64) {
    let mut p = Presenter::new(host);
    host.send(HostCommand::SetWarp(warp_s_per_s()))
        .expect("facteur");
    p.run_for(WARMUP);
    let (mut trials, mut massive_object): (Vec<Trial>, Option<u64>) = (Vec::new(), None);
    for in_class in 0..TRIALS_PER_CLASS {
        let index = first_index + in_class;
        // Plage épuisée : le monde ne tient pas l'horloge (chaque essai attend son délai), la date présentée court. Un essai complet
        // (GAP + délai + marge) ne doit pas franchir `LAST_YEAR_MARGIN` : les essais restants ne sont pas joués, latence infinie.
        let (present_s, _) = host.present_tdb_s();
        let trial_span_s = (GAP + TRIAL_TIMEOUT + TRIAL_SLACK).as_secs_f64() * warp_s_per_s();
        if present_s + trial_span_s >= calendar::jan_1_tdb_s(LAST_YEAR_MARGIN) {
            host.latest_into(present_s, &mut p.frame);
            let lag_s = (present_s - p.frame.t_tdb_s).max(0.0);
            for skipped in in_class..TRIALS_PER_CLASS {
                trials.push(unplayed(first_index + skipped, class));
            }
            println!(
                "CA-159 {} : {} essais non joués, plage épuisée (monde en retard de {:.1} j)",
                class.label(),
                TRIALS_PER_CLASS - in_class,
                lag_s / DAY_S
            );
            break;
        }
        let (operation, command) = match (class, massive_object) {
            (Class::Moon, _) => (
                "modify-body",
                HostCommand::SubmitNow {
                    kind: kind("modify-body"),
                    payload: moon_payload(gm_io_m3_per_s2, in_class),
                },
            ),
            (Class::TestMass, _) | (Class::Massive, None) => (
                "spawn-body",
                HostCommand::SubmitNow {
                    kind: kind("spawn-body"),
                    payload: spawn_payload(class, index),
                },
            ),
            (Class::Massive, Some(object)) => (
                "remove-body",
                HostCommand::SubmitNow {
                    kind: kind("remove-body"),
                    payload: json!({ "object": object }),
                },
            ),
        };
        p.run_for(GAP);
        let mut trial = measure(&mut p, command);
        (trial.index, trial.class, trial.operation) = (index, class, operation);
        let operation = if trial.invalid { INVALID } else { operation };
        if class == Class::Massive {
            massive_object = if operation == "spawn-body" {
                last_spawned_object(host)
            } else {
                None
            };
        }
        if trial.invalid {
            trial.operation = INVALID;
        }
        println!(
            "essai {index:2} {:9} {operation:11} exacte {} ; quelconque {} ; notice {:.4} s ; avance du monde à l'envoi {:.1} j ; saut d'horloge {:.1} j",
            class.label(),
            show(trial.latency_exact_s),
            show(trial.latency_any_s),
            trial.apply_notice_s,
            trial.lead_at_submit_s / DAY_S,
            trial.clock_jump_s / DAY_S
        );
        trials.push(trial);
    }
    assert_eq!(trials.len(), TRIALS_PER_CLASS);
    let played: Vec<&Trial> = trials
        .iter()
        .filter(|t| t.operation != UNPLAYED && t.operation != INVALID)
        .collect();
    assert_eq!(
        p.bounded,
        0,
        "l'horloge a été bornée (classe {}) : date de départ trop tardive",
        class.label()
    );
    let last_present_tdb_s = host.present_tdb_s().0;
    if class == Class::Moon {
        assert_moon_events_cut_the_subsystem(host, &played);
    }
    (trials, last_present_tdb_s)
}

/// Les 20 événements `Lune` sont des `modify-body` d'Io (membre du système de Jupiter) tous appliqués (statut `Applied`, notice
/// `EventApplied` reçue) et aucun ignoré : or tout événement sur un membre coupe le sous-système à `t_e` (ADR-0029 § 4), et le monde
/// n'expose pas de compteur de coupes. Le système n'est pas dissous (5 sous-systèmes vivants : `build_world`, inchangé par ces
/// événements qui ne retirent rien).
fn assert_moon_events_cut_the_subsystem(host: &HostHandle, trials: &[&Trial]) {
    if trials.is_empty() {
        return;
    }
    let view = host.events();
    let on_io: Vec<EventId> = view
        .log
        .iter()
        .filter(|e| e.origin == EventOrigin::User && e.kind.0 == "modify-body")
        .filter(|e| e.payload["object"].as_u64() == Some(IO))
        .map(|e| e.id)
        .collect();
    assert!(
        on_io.len()
            >= trials
                .iter()
                .filter(|t| t.apply_notice_s.is_finite())
                .count(),
        "classe Lune : {} événement(s) modify-body sur Io au journal, {} notice(s) reçue(s)",
        on_io.len(),
        trials
            .iter()
            .filter(|t| t.apply_notice_s.is_finite())
            .count()
    );
    assert!(
        on_io
            .iter()
            .filter(|id| view.status(**id) == Some(EventStatus::Applied))
            .count()
            >= trials
                .iter()
                .filter(|t| t.apply_notice_s.is_finite())
                .count()
            && on_io
                .iter()
                .all(|id| !matches!(view.status(*id), Some(EventStatus::Skipped(_)))),
        "classe Lune : des modify-body d'Io n'ont pas été appliqués (coupe du sous-système non effectuée)"
    );
    println!(
        "CA-159 Lune : {} coupe(s) du sous-système de Jupiter (modify-body d'Io appliqués)",
        on_io.len()
    );
}

/// Les trois classes, chacune sur un hôte neuf. Rend les essais (dans l'ordre des classes) et la dernière date présentée atteinte.
fn run_trials(t0_year: i32) -> (Vec<Trial>, f64) {
    let (mut trials, mut last_s) = (Vec::new(), f64::NEG_INFINITY);
    for (rank, class) in CLASSES.into_iter().enumerate() {
        let fx = Fixture::load();
        let world = build_world(&fx, calendar::jan_1_tdb_s(t0_year));
        let gm_io = world.objects().get(ObjectId(IO)).expect("Io").properties
            [&PropertyKey::new("gm")]
            .value_si;
        let host = spawn(world, fx.root, Arc::new(fx.ds)).expect("hôte");
        let (mut done, last) = run_class(&host, class, rank * TRIALS_PER_CLASS, gm_io);
        host.stop().expect("arrêt");
        println!(
            "classe {} : dernière date atteinte : année {:.2}",
            class.label(),
            2000.0 + last / JULIAN_YEAR_S
        );
        if last >= calendar::jan_1_tdb_s(LAST_YEAR_MARGIN) {
            // Résultat de mesure, pas une erreur : le monde en retard laisse l'horloge de présentation courir (voir `run_class`).
            println!(
                "CA-159 {} : date finale au-delà de {LAST_YEAR_MARGIN} (plage du monde : 2076), essais restants non joués",
                class.label()
            );
        }
        last_s = last_s.max(last);
        trials.append(&mut done);
    }
    (trials, last_s)
}

fn show(v: Option<f64>) -> String {
    v.map_or_else(|| "aucune".to_owned(), |v| format!("{v:.4} s"))
}

/// Médiane, minimum, maximum ; un essai sans image (`None`) compte comme `+inf`.
fn statistics(trials: &[Trial], class: Class, pick: fn(&Trial) -> Option<f64>) -> (f64, f64, f64) {
    let mut v: Vec<f64> = trials
        .iter()
        .filter(|t| t.class == class)
        .map(|t| pick(t).unwrap_or(f64::INFINITY))
        .collect();
    v.sort_by(f64::total_cmp);
    let median = 0.5 * (v[(v.len() - 1) / 2] + v[v.len() / 2]);
    (median, v[0], v[v.len() - 1])
}

fn exact(t: &Trial) -> Option<f64> {
    t.latency_exact_s
}

fn any(t: &Trial) -> Option<f64> {
    t.latency_any_s
}

/// Facteur de temps : 1 an/s du critère, ou `PANDORA_CA45_WARP_YEARS_PER_S` (diagnostic d'une machine chargée : jamais posé par la
/// campagne, sa mesure officielle reste à 1 an/s).
fn warp_s_per_s() -> f64 {
    std::env::var("PANDORA_CA45_WARP_YEARS_PER_S")
        .ok()
        .and_then(|v| v.parse::<f64>().ok())
        .map_or(WARP_S_PER_S, |years| years * JULIAN_YEAR_S)
}

/// Période de présentation en us : `PANDORA_CA45_TICK_US` ou le protocole (60 Hz).
fn tick_us() -> u64 {
    std::env::var("PANDORA_CA45_TICK_US")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(TICK_PROTOCOL_US)
}

/// Année de départ : `PANDORA_CA45_T0_YEAR` ou `T0_YEAR_DEFAULT`.
fn t0_year() -> i32 {
    std::env::var("PANDORA_CA45_T0_YEAR")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(T0_YEAR_DEFAULT)
}

/// Suffixe des fichiers de sortie : `PANDORA_CA45_SUFFIX` s'il est posé ; sinon vide au protocole (60 Hz), `-1ms` pour la
/// variante à 1 ms, `-<n>us` pour toute autre période (jamais d'écrasement des fichiers canoniques).
fn suffix() -> String {
    std::env::var("PANDORA_CA45_SUFFIX").unwrap_or_else(|_| suffix_for_tick(tick_us()))
}

fn suffix_for_tick(tick_us: u64) -> String {
    match tick_us {
        TICK_PROTOCOL_US => String::new(),
        TICK_1MS_US => "-1ms".to_owned(),
        other => format!("-{other}us"),
    }
}

fn git(args: &[&str]) -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_default()
}

fn write_outputs(trials: &[Trial], t0_year: i32) {
    let dir = std::env::var("PANDORA_CA45_OUT_DIR").map_or_else(
        |_| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../measurements/p6"),
        PathBuf::from,
    );
    let commit = git(&["rev-parse", "HEAD"]);
    let dirty = git(&["status", "--porcelain"]).lines().count();
    let mut csv = String::from(
        "essai,classe,operation,t_e_tdb_s,latence_exacte_s,latence_quelconque_s,notice_s,avance_monde_envoi_s,saut_horloge_s,fils,commit
",
    );
    let cell = |v: Option<f64>| v.map_or_else(String::new, |v| v.to_string());
    for t in trials {
        let _ = writeln!(
            csv,
            "{},{},{},{},{},{},{},{},{},{THREADS},{commit}",
            t.index,
            t.class.label(),
            t.operation,
            t.t_e_tdb_s,
            cell(t.latency_exact_s),
            cell(t.latency_any_s),
            t.apply_notice_s,
            t.lead_at_submit_s,
            t.clock_jump_s
        );
    }
    std::fs::write(dir.join(format!("ca45-latency{}.csv", suffix())), csv)
        .expect("écriture du CSV");
    std::fs::write(
        dir.join(format!("ca45-summary{}.md", suffix())),
        summary(trials, t0_year, &commit, dirty),
    )
    .expect("écriture du résumé");
}

fn summary(trials: &[Trial], t0_year: i32, commit: &str, dirty: usize) -> String {
    let suffix_value = suffix();
    let tick_us = tick_us();
    let machine =
        std::env::var("PANDORA_CA45_MACHINE").unwrap_or_else(|_| "non renseignée".to_owned());
    let note = std::env::var("PANDORA_CA45_NOTE").unwrap_or_else(|_| "non renseigné".to_owned());
    let mut md = String::from("# CA-45 : latence d'un événement immédiat à 1 an/s\n\n");
    let _ = writeln!(md, "- Machine : {machine}.\n- État de la machine : {note}.");
    let _ = writeln!(
        md,
        "- Commit : `{commit}`, {dirty} fichier(s) modifié(s) ou non suivi(s) dans l'arbre (fichiers de P6f non commités).\n\
         - Commande : `PANDORA_CA45_TICK_US={tick_us} PANDORA_CA45_T0_YEAR={t0_year} PANDORA_CA45_SUFFIX='{suffix_value}' cargo nextest run -p pandora-world --release --locked --run-ignored ignored-only -E 'test(ca45)' --no-capture`.\n\
         - Scène : monde du produit (26 corps massifs dont 12 lunes) et jeu complet de 10 000 masses-tests, {THREADS} fils, départ au 1er janvier {t0_year} \
         (plage du monde : voir l'en-tête du test), `SetWarp({})`, 3 s de chauffe, présentation toutes les {tick_us} us, 1,5 s entre essais.\n",
        warp_s_per_s()
    );
    md.push_str(
        "## Résultats (secondes ; un essai sans image compte comme infini)

| Classe | Métrique | Médiane | Minimum | Maximum | Critère (médiane) |
|---|---|---|---|---|---|
",
    );
    for class in CLASSES {
        for (name, pick, criterion) in [
            (
                "image EXACTE (protocole § 6.1)",
                exact as fn(&Trial) -> Option<f64>,
                true,
            ),
            ("image quelconque", any, false),
        ] {
            let (median, min, max) = statistics(trials, class, pick);
            let verdict = match (criterion, median <= CRITERION_S) {
                (true, true) => format!("<= {CRITERION_S} : TENU"),
                (true, false) => format!("<= {CRITERION_S} : NON TENU"),
                (false, _) => "indicatif".to_owned(),
            };
            let _ = writeln!(
                md,
                "| {} | {name} | {median:.4} | {min:.4} | {max:.4} | {verdict} |",
                class.label()
            );
        }
    }
    md.push_str("
## Les 60 essais

| Essai | Classe | Opération | Exacte | Quelconque | Notice | Avance du monde à l'envoi (j) | Saut d'horloge (j) |
|---|---|---|---|---|---|---|---|
");
    for t in trials {
        let _ = writeln!(
            md,
            "| {} | {} | {} | {} | {} | {:.4} | {:.2} | {:.2} |",
            t.index,
            t.class.label(),
            t.operation,
            show(t.latency_exact_s),
            show(t.latency_any_s),
            t.apply_notice_s,
            t.lead_at_submit_s / DAY_S,
            t.clock_jump_s / DAY_S
        );
    }
    md
}

#[test]
#[ignore = "mesure CA-45 : jeu complet hors git, machine au repos, voir l'en-tête du fichier"]
fn ca45_immediate_event_latency_at_one_year_per_second() {
    let t0_year = t0_year();
    let (trials, last_s) = run_trials(t0_year);
    println!(
        "CA-159 dernière date atteinte : année {:.2} (exigée avant {LAST_YEAR_MARGIN}, plage du monde 2076)",
        2000.0 + last_s / JULIAN_YEAR_S
    );
    for class in CLASSES {
        let (median, min, max) = statistics(&trials, class, exact);
        println!(
            "CA-45 {} (image exacte) : médiane {median:.4} s, min {min:.4} s, max {max:.4} s (critère {CRITERION_S} s)",
            class.label()
        );
    }
    write_outputs(&trials, t0_year);
}

// ------------------------------------------------------------------------------------------------ décomposition

/// Durée d'une avance de `world` de `span_s` par tranches de 32 j (le motif de l'hôte), s.
fn timed_advance(world: &mut World, span_s: f64) -> f64 {
    let end_s = world.time_tdb_s() + span_s;
    let begun = Instant::now();
    while world.time_tdb_s() < end_s {
        let next = end_s.min(world.time_tdb_s() + 32.0 * DAY_S);
        world.advance_to(next).expect("avance");
    }
    begun.elapsed().as_secs_f64()
}

fn median_min_max(mut v: Vec<f64>) -> (f64, f64, f64) {
    v.sort_by(f64::total_cmp);
    (
        0.5 * (v[(v.len() - 1) / 2] + v[v.len() / 2]),
        v[0],
        v[v.len() - 1],
    )
}

/// Coût direct d'un événement dans le monde (sans hôte, sans présentation) : `submit` à l'instant du monde, avance de
/// 1 s (l'événement est appliqué), puis avance jusqu'à 32 j après (la tranche qui suit). Rend (s, s).
fn event_cost(world: &mut World, kind_name: &str, payload: Value) -> (f64, f64) {
    let t = world.time_tdb_s();
    let begun = Instant::now();
    world.submit(kind(kind_name), t, payload).expect("saisie");
    world.advance_to(t + 1.0).expect("application");
    let apply_s = begun.elapsed().as_secs_f64();
    (apply_s, timed_advance(world, 32.0 * DAY_S - 1.0))
}

/// Débit du monde seul (1 an par tranches de 32 j, 3 fois) et coût direct de chaque classe d'événement (10 fois) :
/// où part la latence de `ca45_immediate_event_latency_at_one_year_per_second`. Sortie : `ca45-decomposition.md`.
#[test]
#[ignore = "mesure : jeu complet hors git, machine au repos ; voir l'en-tête du fichier"]
fn decomposition_of_event_cost_and_world_throughput() {
    let fx = Fixture::load();
    let t0_year = t0_year();
    let mut world = build_world(&fx, calendar::jan_1_tdb_s(t0_year));
    timed_advance(&mut world, 0.1 * JULIAN_YEAR_S);
    let mut md =
        String::from("# CA-45 : décomposition (monde seul, sans hôte ni présentation)\n\n");
    let machine =
        std::env::var("PANDORA_CA45_MACHINE").unwrap_or_else(|_| "non renseignée".to_owned());
    let note = std::env::var("PANDORA_CA45_NOTE").unwrap_or_else(|_| "non renseigné".to_owned());
    let _ = writeln!(
        md,
        "- Machine : {machine}.
- État de la machine : {note}.
- Commit : `{}` ({} fichier(s) modifié(s) ou non suivi(s) : fichiers de P6f).
- Commande : `cargo nextest run -p pandora-world --release --locked --run-ignored ignored-only -E 'test(decomposition_of_event)' --no-capture`.
- Scène : monde du produit (26 corps massifs dont 12 lunes) et jeu complet de 10 000 masses-tests, {THREADS} fils, départ au 1er janvier {t0_year}.
",
        git(&["rev-parse", "HEAD"]),
        git(&["status", "--porcelain"]).lines().count()
    );
    let years: Vec<f64> = (0..3)
        .map(|_| timed_advance(&mut world, JULIAN_YEAR_S))
        .collect();
    let (_, fastest, slowest) = median_min_max(years.clone());
    let _ = writeln!(
        md,
        "Débit du monde, 6 fils, tranches de 32 j : 3 années en {years:.3?} s ; {:.3} à {:.3} an/s.\n",
        1.0 / slowest,
        1.0 / fastest
    );
    let mut frame = FrameState {
        t_tdb_s: 0.0,
        objects: Vec::new(),
        test_mass_positions: Vec::new(),
        fidelity_by_region: Vec::new(),
    };
    let t_read = world.time_tdb_s() - 10.0 * DAY_S;
    let publish_s: Vec<f64> = (0..500)
        .map(|_| {
            let begun = Instant::now();
            world
                .publish_reporting(t_read, &mut frame)
                .expect("lecture");
            begun.elapsed().as_secs_f64()
        })
        .collect();
    let (m, lo, hi) = median_min_max(publish_s);
    let _ = writeln!(md, "Une image (`publish_reporting`, 14 corps et 10 000 masses-tests, verrou du monde tenu), 500 lectures : {:.3} / {:.3} / {:.3} ms (médiane / min / max).
", 1e3 * m, 1e3 * lo, 1e3 * hi);
    md.push_str("| Événement | Application + 1 s (médiane / min / max, s) | Tranche de 32 j suivante (médiane / min / max, s) |\n|---|---|---|\n");
    let mut baseline = Vec::new();
    for _ in 0..10 {
        baseline.push(timed_advance(&mut world, 32.0 * DAY_S));
    }
    let (m, lo, hi) = median_min_max(baseline);
    let _ = writeln!(
        md,
        "| (aucun : tranche de 32 j) | | {m:.4} / {lo:.4} / {hi:.4} |"
    );
    let (mut tm, mut spawn_m, mut remove_m) =
        ((vec![], vec![]), (vec![], vec![]), (vec![], vec![]));
    for i in 0..10 {
        let c = event_cost(&mut world, "spawn-body", spawn_payload(Class::TestMass, i));
        tm.0.push(c.0);
        tm.1.push(c.1);
        let c = event_cost(&mut world, "spawn-body", spawn_payload(Class::Massive, i));
        spawn_m.0.push(c.0);
        spawn_m.1.push(c.1);
        let object = world
            .event_log()
            .iter()
            .filter(|e| e.kind.0 == "spawn-body")
            .max_by_key(|e| e.id)
            .and_then(|e| e.payload["object"].as_u64())
            .expect("objet");
        let c = event_cost(&mut world, "remove-body", json!({ "object": object }));
        remove_m.0.push(c.0);
        remove_m.1.push(c.1);
    }
    for (name, (apply, next)) in [
        ("spawn-body MasseTest", tm),
        ("spawn-body Massif", spawn_m),
        ("remove-body Massif", remove_m),
    ] {
        let (a, b) = (median_min_max(apply), median_min_max(next));
        let _ = writeln!(
            md,
            "| {name} | {:.4} / {:.4} / {:.4} | {:.4} / {:.4} / {:.4} |",
            a.0, a.1, a.2, b.0, b.1, b.2
        );
    }
    println!("{md}");
    let dir = std::env::var("PANDORA_CA45_OUT_DIR").map_or_else(
        |_| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../measurements/p6"),
        PathBuf::from,
    );
    std::fs::write(dir.join("ca45-decomposition.md"), md).expect("écriture");
}
