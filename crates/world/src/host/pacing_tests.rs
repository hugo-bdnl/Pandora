//! Cadence de présentation (D163, CA-202) avec une horloge et une production simulées : rien ne dépend de la machine.
//!
//! Modèle de la production, celui du propagateur des masses-tests : le calcul se paie par bloc de `dt_max` entier, la
//! sortie relisible couvre les 3 derniers blocs validés, et une synchronisation dure la vide. Le présentateur lit
//! l'horloge et la vue publiée 170 fois par seconde, y compris pendant qu'une tranche calcule, comme le fil de rendu.
//!
//! | Test | Cas |
//! |---|---|
//! | `ca202_tight_scene_never_steps_back_nor_freezes` | variante serrée à 1 an/s demandé |
//! | `reference_scene_keeps_one_year_per_second` | scène de référence, inchangée |
//! | `a_tight_window_does_not_speed_up_a_kept_speed` | fenêtre étroite, vitesse tenue : ni bond ni accélération |
//! | `late_then_on_time_then_late_has_no_jerk` | passage en retard / à l'heure et retour |
//! | `speed_change_and_pause_do_not_catch_up` | changement de vitesse, pause |
//! | `jump_rewind_and_load_restart_cleanly` | saut de date, retour arrière, chargement |
//! | `a_massive_event_jumps_forward_only` | bond légitime (ADR-0022) |
//! | `the_range_end_is_reached_and_pauses` | borne `SIM_MAX_TDB_S` (CA-138, CA-214) |
//! | `an_immediate_event_is_visible_within_half_a_second` | `SubmitNow` (CA-159, CA-193) |
//! | `very_slow_blocks_still_move_continuously` | un bloc plus long que 50 ms |
//! | `a_kept_speed_is_presented_in_full_whatever_the_sleeps_last` | calcul qui suit : vitesse tenue et affichée |
//! | `tight_scene_keeps_the_throughput_margin` | débit présenté >= 95 % du calcul seul |
//! | `a_stall_does_not_slow_what_follows` | à-coup de 1 s, 60 s, 1 h |
//! | `speeding_up_a_heavy_scene_does_not_freeze` | scène lourde de 0,08 à 1 an/s |
//! | `a_fast_scene_regains_its_speed_at_once` | scène rapide de 1 s/s à 1 an/s |
//! | `a_halted_world_reports_no_speed` | monde en erreur : vitesse réelle nulle |

use super::*;

const DAY_S: f64 = 86_400.0;
const YEAR_S: f64 = 365.25 * DAY_S;
const FRAME_S: f64 = 1.0 / 170.0;
/// Coût d'une publication : 0,15 ms mesurées sur la variante serrée (release, 10^4 masses-tests), arrondi au-dessus.
const PUBLISH_COST_S: f64 = 0.0002;
/// Pipeline d'une image (D95) : l'horloge est lue à la demande, la vue un peu plus tard.
const SAMPLE_DELAY_S: f64 = 0.002;
/// Débordement de `recv_timeout` au-delà de son échéance. Mesuré sur la machine de référence (Windows 11) :
/// `recv_timeout(1 ms)` dure 15,1 ms en médiane ; zéro sur une machine à l'horloge système fine.
const RECV_OVERSHOOT_S: f64 = 0.0141;
/// Débordement de `thread::sleep`, mesuré : 200 µs durent 0,52 ms, 1 ms dure 1,52 ms.
const NAP_OVERSHOOT_S: f64 = 0.0004;
/// Variante serrée mesurée au banc d'entrée : `dt_max` 2 j, 0,37 an/s tenu.
const TIGHT: (f64, f64) = (2.0 * DAY_S, 0.37 * YEAR_S);
/// Scène de référence : `dt_max` 16 j, débit maximal 1,5 an/s.
const REFERENCE: (f64, f64) = (16.0 * DAY_S, 1.5 * YEAR_S);
/// Blocs de 16 j payés 0,8 s chacun.
const SLOW: (f64, f64) = (16.0 * DAY_S, 20.0 * DAY_S);

#[derive(Debug, Clone, Copy)]
struct Frame {
    wall_s: f64,
    shown_tdb_s: f64,
    present_tdb_s: f64,
}

struct Sim {
    wall_s: f64,
    next_frame_s: f64,
    clock: SimClock,
    dt_s: f64,
    block_cost_s: f64,
    time_tdb_s: f64,
    validated_end_s: f64,
    synced_at_s: f64,
    hard_sync_at_s: Option<f64>,
    view: (f64, f64),
    recv_overshoot_s: f64,
    /// Durée d'un à-coup que la prochaine tranche subit (machine suspendue : aucune image).
    stall_s: f64,
    /// L'avance suivante échoue.
    fails: bool,
    halted: bool,
    /// Demande en cours : (heure d'échantillonnage, instant demandé).
    requested: Option<(f64, f64)>,
    frames: Vec<Frame>,
}

impl Sim {
    fn earliest(&self) -> f64 {
        (self.validated_end_s - 3.0 * self.dt_s).max(self.synced_at_s)
    }

    /// Laisse passer `d` secondes réelles : une demande d'image à chaque tic, échantillonnée `SAMPLE_DELAY_S` plus tard.
    fn elapse(&mut self, d: f64) {
        let end = self.wall_s + d;
        loop {
            match self.requested {
                Some((at, requested)) if at <= end => {
                    let (now, _) = self.clock.bounded_target_tdb_s(at);
                    let (world, earliest) = self.view;
                    // La règle de `sampler` puis celle de `sample` : un instant illisible donne celui du monde.
                    let t = sampled_tdb_s(requested, now, Some(earliest));
                    let readable = (earliest..=world).contains(&t);
                    self.frames.push(Frame {
                        wall_s: at,
                        shown_tdb_s: if readable { t } else { world },
                        present_tdb_s: requested,
                    });
                    self.requested = None;
                }
                None if self.next_frame_s <= end => {
                    let (present, _) = self.clock.bounded_target_tdb_s(self.next_frame_s);
                    self.requested = Some((self.next_frame_s + SAMPLE_DELAY_S, present));
                    self.next_frame_s += FRAME_S;
                }
                _ => break,
            }
        }
        self.wall_s = end;
    }

    fn rebuild_at(&mut self, t: f64) {
        self.time_tdb_s = t;
        self.validated_end_s = t;
        self.synced_at_s = t;
        self.view = (t, t);
    }
}

impl PacedWorld for Sim {
    fn wall_s(&self) -> f64 {
        self.wall_s
    }
    fn clock(&self) -> SimClock {
        self.clock
    }
    fn event_due(&self) -> bool {
        false
    }
    fn set_clock(&mut self, clock: SimClock) {
        self.clock = clock;
    }
    fn time_tdb_s(&self) -> f64 {
        self.time_tdb_s
    }
    fn earliest_readable_tdb_s(&self) -> Option<f64> {
        Some(self.earliest())
    }
    fn sweep_window_s(&self) -> Option<f64> {
        Some(3.0 * self.dt_s)
    }
    fn advance(&mut self, t: f64) -> bool {
        if self.fails {
            self.halted = true;
            return false;
        }
        if self.stall_s > 0.0 {
            self.wall_s += self.stall_s;
            self.next_frame_s += self.stall_s;
            self.stall_s = 0.0;
        }
        while self.validated_end_s < t {
            self.elapse(self.block_cost_s);
            self.validated_end_s += self.dt_s;
        }
        if let Some(te) = self.hard_sync_at_s.filter(|te| *te <= t) {
            self.synced_at_s = te;
            self.hard_sync_at_s = None;
        }
        self.time_tdb_s = t;
        true
    }
    fn publish(&mut self) {
        self.elapse(PUBLISH_COST_S);
        self.view = (self.time_tdb_s, self.earliest());
    }
    fn announce(&mut self) {}
    fn halted(&self) -> bool {
        self.halted
    }
}

struct Host {
    sim: Sim,
    pacer: Pacer,
}

impl Host {
    /// `capacity` : s simulées par seconde réelle que le calcul seul tient.
    fn new((dt_s, capacity): (f64, f64), warp: f64) -> Self {
        let t0 = 1.0e8;
        let mut host = Self {
            sim: Sim {
                wall_s: 0.0,
                next_frame_s: 0.0,
                clock: SimClock::new(t0, 0.0).set_warp(0.0, warp).unwrap(),
                dt_s,
                block_cost_s: dt_s / capacity,
                time_tdb_s: t0,
                validated_end_s: t0,
                synced_at_s: t0,
                hard_sync_at_s: None,
                view: (t0, t0),
                requested: None,
                recv_overshoot_s: RECV_OVERSHOOT_S,
                stall_s: 0.0,
                fails: false,
                halted: false,
                frames: Vec::new(),
            },
            pacer: Pacer::default(),
        };
        // Comme l'hôte au démarrage : plafond posé sur le monde construit.
        host.pacer.settle(&mut host.sim, Change::Other);
        host
    }

    fn run(&mut self, seconds: f64) {
        let end = self.sim.wall_s + seconds;
        while self.sim.wall_s < end {
            // Comme `Worker::run` : plus de production après un échec, et la même attente.
            if self.sim.halted || !self.pacer.step(&mut self.sim) {
                let waited = match self.pacer.wait(&self.sim) {
                    Wait::Nap(d) => d.as_secs_f64() + NAP_OVERSHOOT_S,
                    Wait::Command(d) => d.as_secs_f64() + self.sim.recv_overshoot_s,
                };
                self.sim.elapse(waited);
            }
        }
    }

    fn set_capacity(&mut self, capacity: f64) {
        self.sim.block_cost_s = self.sim.dt_s / capacity;
    }

    fn set_warp(&mut self, warp: f64) {
        self.sim.clock = self.sim.clock.set_warp(self.sim.wall_s, warp).unwrap();
        self.pacer.settle(&mut self.sim, Change::Warp);
    }

    fn pause(&mut self, paused: bool) {
        self.sim.clock = self.sim.clock.paused(self.sim.wall_s, paused);
        self.pacer.settle(&mut self.sim, Change::Other);
    }

    /// Saut, retour arrière ou chargement : monde reconstruit à `t`, puis horloge reposée, comme l'hôte.
    fn jump(&mut self, t: f64) {
        self.sim.rebuild_at(t);
        self.sim.clock = self.sim.clock.jumped_to(self.sim.wall_s, t);
        self.pacer.settle(&mut self.sim, Change::Timeline);
    }

    fn present(&self) -> f64 {
        self.sim.clock.bounded_target_tdb_s(self.sim.wall_s).0
    }

    fn since(&self, wall_s: f64) -> Measure {
        Measure::of(&self.sim.frames, wall_s, self.sim.wall_s)
    }
}

#[derive(Debug)]
struct Measure {
    backwards: usize,
    worst_back_s: f64,
    longest_freeze_s: f64,
    /// Temps affiché par seconde réelle.
    rate: f64,
    stale: usize,
    largest_step_s: f64,
}

impl Measure {
    fn of(frames: &[Frame], from_s: f64, to_s: f64) -> Self {
        let kept: Vec<&Frame> = frames
            .iter()
            .filter(|f| f.wall_s >= from_s && f.wall_s <= to_s)
            .collect();
        let mut m = Self {
            backwards: 0,
            worst_back_s: 0.0,
            longest_freeze_s: 0.0,
            rate: 0.0,
            stale: 0,
            largest_step_s: 0.0,
        };
        let mut changed_at = kept[0].wall_s;
        for pair in kept.windows(2) {
            let step = pair[1].shown_tdb_s - pair[0].shown_tdb_s;
            if step < 0.0 {
                m.backwards += 1;
                m.worst_back_s = m.worst_back_s.max(-step);
            }
            m.largest_step_s = m.largest_step_s.max(step);
            if step != 0.0 {
                changed_at = pair[1].wall_s;
            }
            m.longest_freeze_s = m.longest_freeze_s.max(pair[1].wall_s - changed_at);
        }
        m.stale = kept
            .iter()
            .filter(|f| f.shown_tdb_s != f.present_tdb_s)
            .count();
        let (first, last) = (kept[0], kept[kept.len() - 1]);
        m.rate = (last.shown_tdb_s - first.shown_tdb_s) / (last.wall_s - first.wall_s);
        println!(
            "PACE reculs={} pire_recul_j={:.3} arret_ms={:.1} debit_an_s={:.4} perimees={} saut_j={:.3}",
            m.backwards,
            m.worst_back_s / DAY_S,
            m.longest_freeze_s * 1e3,
            m.rate / YEAR_S,
            m.stale,
            m.largest_step_s / DAY_S
        );
        m
    }

    fn assert_smooth(&self) {
        assert_eq!(self.backwards, 0, "{self:?}");
        assert!(self.longest_freeze_s <= 0.050, "{self:?}");
    }
}

/// Vitesses affichées par tranches de 100 ms à partir de `from_s`, s par s.
fn rates(frames: &[Frame], from_s: f64, to_s: f64) -> Vec<f64> {
    const BIN_S: f64 = 0.1;
    let bins = ((to_s - from_s) / BIN_S).floor() as usize;
    let at = |wall: f64| {
        frames
            .iter()
            .find(|f| f.wall_s >= wall)
            .expect("image après la borne")
    };
    (0..bins)
        .map(|k| {
            let a = at(from_s + k as f64 * BIN_S);
            let b = at(from_s + (k + 1) as f64 * BIN_S);
            (b.shown_tdb_s - a.shown_tdb_s) / (b.wall_s - a.wall_s)
        })
        .collect()
}

#[test]
fn ca202_tight_scene_never_steps_back_nor_freezes() {
    let mut host = Host::new(TIGHT, YEAR_S);
    host.run(12.0);
    let m = host.since(2.0);
    m.assert_smooth();
    assert_eq!(m.stale, 0, "{m:?}");
    assert!(m.rate >= 0.9 * TIGHT.1, "{m:?}");
    let actual = host.sim.clock.actual_warp_s_per_s();
    assert!(
        (actual / m.rate - 1.0).abs() < 0.1,
        "affichée {actual}, {m:?}"
    );
}

#[test]
fn reference_scene_keeps_one_year_per_second() {
    let mut host = Host::new(REFERENCE, YEAR_S);
    host.run(10.0);
    let m = host.since(1.0);
    m.assert_smooth();
    assert_eq!(m.stale, 0, "{m:?}");
    assert!((m.rate / YEAR_S - 1.0).abs() < 0.005, "{m:?}");
    assert_eq!(host.sim.clock.actual_warp_s_per_s(), YEAR_S);
}

#[test]
fn a_tight_window_does_not_speed_up_a_kept_speed() {
    let mut host = Host::new(TIGHT, 0.1 * YEAR_S);
    host.run(10.0);
    let m = host.since(1.0);
    m.assert_smooth();
    assert_eq!(m.stale, 0, "{m:?}");
    assert!((m.rate / (0.1 * YEAR_S) - 1.0).abs() < 0.005, "{m:?}");
    assert!(m.largest_step_s < 3.0 * 0.1 * YEAR_S * FRAME_S, "{m:?}");
}

#[test]
fn late_then_on_time_then_late_has_no_jerk() {
    let mut host = Host::new(TIGHT, YEAR_S);
    host.run(3.0);
    let fast_from = host.sim.wall_s;
    host.set_capacity(3.0 * YEAR_S);
    host.run(4.0);
    let slow_from = host.sim.wall_s;
    host.set_capacity(TIGHT.1);
    host.run(4.0);

    host.since(1.0).assert_smooth();
    let settled = Measure::of(&host.sim.frames, fast_from + 2.0, slow_from);
    assert!((settled.rate / YEAR_S - 1.0).abs() < 0.01, "{settled:?}");
    let up = rates(&host.sim.frames, fast_from, slow_from - 0.1);
    // Retour à la vitesse demandée : atteinte en 1,5 s, sans la dépasser (aucun rattrapage) ni osciller.
    assert!(up.iter().all(|r| *r <= 1.02 * YEAR_S), "{up:?}");
    assert!(up.windows(2).all(|w| w[1] >= 0.97 * w[0]), "{up:?}");
    assert!(
        up[15..].iter().all(|r| (r / YEAR_S - 1.0).abs() < 0.01),
        "{up:?}"
    );
    let down = rates(&host.sim.frames, slow_from, host.sim.wall_s - 0.1);
    assert!(down.windows(2).all(|w| w[1] <= 1.1 * w[0]), "{down:?}");
    assert!(
        down[15..].iter().all(|r| (r / TIGHT.1 - 1.0).abs() < 0.1),
        "{down:?}"
    );
}

#[test]
fn speed_change_and_pause_do_not_catch_up() {
    let mut host = Host::new(TIGHT, YEAR_S);
    host.run(2.0);
    let from = host.sim.wall_s;
    host.set_warp(0.1 * YEAR_S);
    host.run(2.0);
    let m = host.since(from);
    m.assert_smooth();
    assert!((m.rate / (0.1 * YEAR_S) - 1.0).abs() < 0.02, "{m:?}");
    assert_eq!(host.sim.clock.actual_warp_s_per_s(), 0.1 * YEAR_S);
    // Retour à 1 an/s : de nouveau en retard.
    let from = host.sim.wall_s;
    host.set_warp(YEAR_S);
    host.run(3.0);
    host.since(from).assert_smooth();
    assert!(host.since(from + 1.0).rate >= 0.9 * TIGHT.1);
    // Pause : l'instant est figé ; reprise sans bond.
    host.pause(true);
    let frozen = host.present();
    host.run(1.0);
    assert_eq!(host.present(), frozen);
    host.pause(false);
    assert_eq!(host.present(), frozen);
    let from = host.sim.wall_s;
    host.run(3.0);
    let m = host.since(from);
    m.assert_smooth();
    assert!(m.largest_step_s <= 2.0 * YEAR_S * FRAME_S, "{m:?}");
}

#[test]
fn jump_rewind_and_load_restart_cleanly() {
    for offset in [500.0 * DAY_S, -300.0 * DAY_S, -5000.0 * DAY_S] {
        let mut host = Host::new(TIGHT, YEAR_S);
        host.run(3.0);
        let target = host.present() + offset;
        host.jump(target);
        assert_eq!(host.present(), target);
        // La demande déjà en vol au moment de la commande est écartée (pipeline d'une image).
        let from = host.sim.wall_s + FRAME_S;
        host.run(3.0);
        // Aucune image avant la date demandée, aucun recul, mouvement repris tout de suite.
        assert!(
            host.sim
                .frames
                .iter()
                .filter(|f| f.wall_s >= from)
                .all(|f| f.shown_tdb_s >= target)
        );
        let m = host.since(from);
        m.assert_smooth();
        assert_eq!(m.stale, 0, "{m:?}");
        assert!(host.since(from + 1.0).rate >= 0.9 * TIGHT.1);
    }
}

#[test]
fn a_massive_event_jumps_forward_only() {
    for (scene, warp) in [(TIGHT, YEAR_S), (REFERENCE, YEAR_S)] {
        let mut host = Host::new(scene, warp);
        host.run(2.0);
        let from = host.sim.wall_s;
        let te = host.sim.time_tdb_s + 40.0 * DAY_S;
        host.sim.hard_sync_at_s = Some(te);
        host.run(3.0);
        assert!(host.present() > te);
        let m = host.since(from);
        m.assert_smooth();
        // Le bond ne dépasse pas l'avance : une fenêtre et demie de bloc au plus, jamais plus de 32 j.
        assert!(
            m.largest_step_s <= (1.5 * scene.0).min(32.0 * DAY_S) + DAY_S,
            "{m:?}"
        );
    }
}

#[test]
fn the_range_end_is_reached_and_pauses() {
    for scene in [TIGHT, REFERENCE] {
        let mut host = Host::new(scene, YEAR_S);
        host.jump(SIM_MAX_TDB_S - 100.0 * DAY_S);
        host.run(3.0);
        assert!(host.sim.clock.is_paused());
        assert_eq!(host.present(), SIM_MAX_TDB_S);
        assert_eq!(host.sim.frames.last().unwrap().shown_tdb_s, SIM_MAX_TDB_S);
        assert_eq!(host.since(0.1).backwards, 0);
    }
}

#[test]
fn an_immediate_event_is_visible_within_half_a_second() {
    for (scene, warp) in [
        (TIGHT, YEAR_S),
        (TIGHT, DAY_S),
        (REFERENCE, YEAR_S),
        (REFERENCE, 30.0 * DAY_S),
        (REFERENCE, 1.0),
    ] {
        let mut host = Host::new(scene, warp);
        host.run(3.0);
        for _ in 0..20 {
            host.run(0.037);
            // `SubmitNow` en marche : `t_e` est l'instant du monde.
            let te = host.sim.time_tdb_s;
            let asked = host.sim.wall_s;
            while host.sim.frames.last().unwrap().shown_tdb_s < te {
                host.run(0.001);
                assert!(host.sim.wall_s - asked < 0.5, "warp {warp} : {te}");
            }
        }
    }
}

#[test]
fn very_slow_blocks_still_move_continuously() {
    // Un bloc de 16 j en 0,8 s : bien plus long que 50 ms.
    let mut host = Host::new((16.0 * DAY_S, 20.0 * DAY_S), YEAR_S);
    host.run(12.0);
    let m = host.since(4.0);
    m.assert_smooth();
    assert_eq!(m.stale, 0, "{m:?}");
    assert!(m.rate >= 0.9 * 20.0 * DAY_S, "{m:?}");
}

/// (bloc j, capacité an/s, demandé an/s) : le tableau de la revue.
const KEPT: [(f64, f64, f64); 5] = [
    (2.0, 1.5, 1.0),
    (4.0, 1.5, 1.0),
    (2.0, 0.37, 0.35),
    (16.0, 1.2, 1.0),
    (32.0, 1.37, 1.0),
];

#[test]
fn a_kept_speed_is_presented_in_full_whatever_the_sleeps_last() {
    let mut failures = Vec::new();
    for overshoot in [0.0, RECV_OVERSHOOT_S] {
        for (dt_days, capacity, asked) in KEPT {
            let mut host = Host::new((dt_days * DAY_S, capacity * YEAR_S), asked * YEAR_S);
            host.sim.recv_overshoot_s = overshoot;
            host.run(14.0);
            let m = host.since(4.0);
            let ratio = m.rate / (asked * YEAR_S);
            let actual = host.sim.clock.actual_warp_s_per_s() / m.rate;
            let floor = if capacity >= 1.2 * asked { 0.99 } else { 0.90 };
            println!(
                "KEPT sommeil_ms={:.0} bloc_j={dt_days} capacite={capacity} demande={asked} tenu={ratio:.3} affichee/presentee={actual:.3}",
                1.0 + overshoot * 1e3
            );
            m.assert_smooth();
            if ratio < floor || (actual - 1.0).abs() > 0.05 {
                failures.push((overshoot, dt_days, capacity, asked, ratio, actual));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}

#[test]
fn tight_scene_keeps_the_throughput_margin() {
    let mut host = Host::new(TIGHT, YEAR_S);
    host.run(14.0);
    let m = host.since(4.0);
    m.assert_smooth();
    let actual = host.sim.clock.actual_warp_s_per_s();
    println!("MARGIN tenu={:.3}", m.rate / TIGHT.1);
    assert!(m.rate >= 0.95 * TIGHT.1, "{m:?}");
    assert!((actual / m.rate - 1.0).abs() <= 0.05, "{actual} {m:?}");
}

/// Part de la vitesse d'avant un à-coup de `stall_s`, tenue de 0,2 à 1 s après lui.
fn recovery(scene: (f64, f64), stall_s: f64, settle_s: f64) -> (f64, f64) {
    let mut host = Host::new(scene, YEAR_S);
    host.run(settle_s);
    let before = host.since(host.sim.wall_s - settle_s / 2.0).rate;
    host.sim.stall_s = stall_s;
    let from = host.sim.wall_s;
    while host.sim.stall_s > 0.0 {
        host.run(0.001);
    }
    let resumed = host.sim.wall_s;
    host.run(1.0);
    let early = host.since(resumed + 0.2).rate / before;
    host.run(9.0);
    let late = rates(&host.sim.frames, resumed + 1.0, host.sim.wall_s - 0.1);
    let worst = late.iter().map(|r| r / before).fold(f64::MAX, f64::min);
    println!(
        "STALL bloc_j={} a_coup_s={stall_s} de={from:.0} apres_0.2a1s={early:.3} pire_apres_1s={worst:.3}",
        scene.0 / DAY_S
    );
    host.since(resumed + FRAME_S).assert_smooth();
    (early, worst)
}

#[test]
fn a_stall_does_not_slow_what_follows() {
    let mut failures = Vec::new();
    for stall in [1.0, 60.0, 3600.0] {
        for (scene, settle) in [(TIGHT, 5.0), (REFERENCE, 5.0), (SLOW, 16.0)] {
            let (early, worst) = recovery(scene, stall, settle);
            // L'à-coup a vidé la réserve : le premier bloc qui suit n'offre que sa part déjà calculée. Un bloc de 0,8 s
            // occupe toute la première seconde ; le critère (90 % en 1 s au plus) se lit à partir de 1 s pour lui.
            if (scene != SLOW && early < 0.9) || worst < 0.9 {
                failures.push((scene.0 / DAY_S, stall, early, worst));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}

#[test]
fn speeding_up_a_heavy_scene_does_not_freeze() {
    // Scène de charge : blocs de 16 j, 0,165 an/s ; 0,08 puis 1 an/s demandé.
    let mut host = Host::new((16.0 * DAY_S, 0.165 * YEAR_S), 0.08 * YEAR_S);
    host.run(10.0);
    let from = host.sim.wall_s;
    host.set_warp(YEAR_S);
    host.run(6.0);
    let m = host.since(from);
    m.assert_smooth();
    assert!(m.rate >= 0.9 * 0.165 * YEAR_S, "{m:?}");
}

#[test]
fn a_fast_scene_regains_its_speed_at_once() {
    let mut host = Host::new(REFERENCE, 1.0);
    host.run(10.0);
    host.set_warp(YEAR_S);
    let from = host.sim.wall_s;
    host.run(2.0);
    let m = host.since(from + 0.3);
    m.assert_smooth();
    assert!(m.rate >= 0.99 * YEAR_S, "{m:?}");
}

#[test]
fn a_halted_world_reports_no_speed() {
    let mut host = Host::new(TIGHT, YEAR_S);
    host.run(2.0);
    host.sim.fails = true;
    host.run(1.0);
    assert!(host.sim.halted);
    assert_eq!(host.sim.clock.actual_warp_s_per_s(), 0.0);
    host.set_warp(0.5 * YEAR_S);
    assert_eq!(host.sim.clock.actual_warp_s_per_s(), 0.0);
}
