//! Lot P4, CA-29 et CA-30 : le temps de la simulation (EF-05 à EF-08), UTC -> TDB (ENF-11, `TOL-30`), sources (ENF-12) et
//! snapshots dans le budget ENF-04 (ADR-0015).
//!
//! | Test | Critère |
//! |---|---|
//! | `ca29_utc_to_tdb_matches_horizons_on_ten_dates` | ENF-11 : 10 dates UTC contre Horizons (`TDB-UT`), <= `TOL-30` |
//! | `ca29_leap_seconds_are_handled_at_both_ends_and_inside` | seconde intercalaire 2016-12-31 23:59:60 : continuité à 1 s |
//! | `ca29_invalid_dates_are_refused_with_a_reason` | dates inexistantes, avant 1972, seconde 60 hors seconde intercalaire |
//! | `ca29_tdb_to_utc_round_trips` | affichage : TDB -> UTC -> TDB <= 1 us, dont l'intérieur d'une seconde intercalaire |
//! | `ca29_every_data_entry_has_a_source` | ENF-12 : source non vide pour 100 % des entrées (table des secondes intercalaires, corps, sources) |
//! | `ef05_a_paused_clock_does_not_move_for_ten_wall_seconds` | EF-05 : horloge injectée, 10 s réelles de pause |
//! | `ef05_a_paused_world_changes_no_bit` | EF-05 : `World` piloté par l'horloge en pause |
//! | `ef05_the_host_does_not_advance_while_paused` | EF-05 : fil de simulation réel |
//! | `ef06_warp_at_both_bounds_is_within_five_percent` | EF-06 : 1 s/s et 1 an/s sur 10 s d'horloge injectée, `World` réellement avancé |
//! | `ef06_warp_outside_the_bounds_or_backward_is_refused` | EF-06 : sens avant, bornes |
//! | `ef07_jump_shows_the_requested_date_and_starts_a_new_anchor` | EF-07 : temps affiché = date saisie |
//! | `ef07_dates_outside_the_range_are_refused_and_change_nothing` | EF-07 : bornes 1976-01-01 et 2076-12-31 00:00 TDB |
//! | `ef08_rewind_to_a_snapshot_is_bit_identical` | EF-08 : retour à S = état de S, hachage D7 |
//! | `ef08_rewind_to_any_date_matches_a_straight_run` | EF-08 : retour à t quelconque, puis suite |
//! | `ef08_rewind_with_test_masses_is_bit_identical` | EF-08 avec masses-tests (échantillon) |
//! | `ef08_rewinding_before_the_anchor_or_out_of_range_is_refused` | retour avant l'ancre = clé distincte |
//! | `ef08_the_host_rewinds_and_rejects_with_distinct_keys` | l'hôte : `Rewind`, `Jump`, refus |
//! | `ca30_snapshot_memory_fits_the_budget_with_ten_thousand_test_masses` | ADR-0015 + ENF-04 : 81 places, 10^4 masses-tests |
//! | `i1_the_object_panel_reads_the_displayed_instant_not_the_world_instant` | revue I1 : `state_at` / `HostHandle::state_of(id, t)` |
//! | `i2_at_five_years_per_second_the_presented_instant_stays_published` | revue I2 : avance bornée dans la fenêtre retenue |
//! | `i3_the_host_clock_is_the_single_authority` | revue I3 : Jump puis Rewind dans la même image, Jump refusé, durée d'un retour |
//! | `i4_rewinding_to_the_future_is_refused_with_its_own_key` | revue I4 |
//! | `i5_a_world_with_test_masses_refuses_to_jump` | revue I5 |
//! | `minor_a_failing_region_restore_changes_nothing_and_the_host_closes_the_progress` | revue mineurs 3 et 4 |

mod support;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use pandora_data::testmasses::FIRST_TESTMASS_OBJECT_ID;
// Scène d'E1.1 (`load_e11_scene`, 14 corps) : EF-06 (1 an/s) est mesuré sur la région massive à 14 corps ; le bloc à 26 corps coûte ~60 fois plus (lot 1d : sous-systèmes).
use pandora_data::{
    DataRoot, DataSet, T0_MAX_TDB_S, T0_MIN_TDB_S, calendar, initial_conditions,
    load_e11_scene as load, locate_root,
};
use pandora_model::galactic::solar_system_origin;
use pandora_model::{
    Category, CategoryId, CategoryRegistry, DynamicsRole, ModelId, Object, ObjectId, Provenance,
    RegionId, RenderHint, StateVector,
};
use pandora_sim::constants::{DAY_S, JULIAN_YEAR_S};
use pandora_sim::det_math;
use pandora_world::host::{HostCommand, HostNotice, spawn};
use pandora_world::snapshots::{SnapshotClass, SnapshotPolicy};
use pandora_world::time::{
    LEAP_SECONDS, SimClock, TimeError, UtcDateTime, WARP_MAX_S_PER_S, WARP_MIN_S_PER_S,
    tdb_s_to_utc, utc_to_tdb_s,
};
use pandora_world::world::{RegionBuild, World, WorldConfig, solar_nbody_region};
use pandora_world::{FrameState, WorldError};
use support::{TestCategory, empty_frame};

/// `TOL-30` (tolerances.md) : 20 microsecondes.
const TOL_30_S: f64 = 20.0e-6;

fn real() -> (DataRoot, DataSet) {
    let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = locate_root(Some(&dir), Path::new(".")).expect("racine des données");
    let ds = load(&root).expect("chargement");
    (root, ds)
}

fn tdb(year: i32, days: f64) -> f64 {
    calendar::jan_1_tdb_s(year) + days * DAY_S
}

fn config(policy: SnapshotPolicy) -> WorldConfig {
    WorldConfig {
        snapshot_policy: policy,
        threads: 2,
    }
}

/// Le monde du système solaire du produit, sans masse-test : 14 corps massifs réels à `t0`, construit comme
/// `World::new` (région N-corps de `solar_nbody_region`) mais avec les catégories de test (les registres de `content`
/// ne sont pas encore livrés : lots P5 et P6).
fn product_world(root: &DataRoot, ds: &DataSet, t0: f64, policy: SnapshotPolicy) -> World {
    let init = initial_conditions(root, ds, t0).expect("conditions initiales");
    World::new_with_factory(
        registry(),
        init,
        solar_system_origin(),
        config(policy),
        |build: &RegionBuild| solar_nbody_region(build, 2),
    )
    .expect("monde")
}

fn utc(year: i32, month: u8, day: u8, hour: u8, minute: u8, second: f64) -> UtcDateTime {
    UtcDateTime {
        year,
        month,
        day,
        hour,
        minute,
        second,
    }
}

/// Secondes écoulées depuis J2000 (2000-01-01 12:00:00) sur l'échelle de l'étiquette calendaire, sans correction :
/// calculées avec le calendrier de `data`, indépendamment du convertisseur testé.
fn calendar_seconds_since_j2000(d: &UtcDateTime) -> f64 {
    let days = calendar::days_from_civil(d.year, u32::from(d.month), u32::from(d.day)) - 10_957;
    (days * 86_400 - 43_200) as f64
        + f64::from(d.hour) * 3600.0
        + f64::from(d.minute) * 60.0
        + d.second
}

fn parse_fixture_date(text: &str) -> UtcDateTime {
    let (date, time) = text.split_once(' ').expect("date et heure");
    let d: Vec<i64> = date.split('-').map(|x| x.parse().unwrap()).collect();
    let t: Vec<&str> = time.split(':').collect();
    utc(
        d[0] as i32,
        d[1] as u8,
        d[2] as u8,
        t[0].parse().unwrap(),
        t[1].parse().unwrap(),
        t[2].parse().unwrap(),
    )
}

// ---------------------------------------------------------------------------------------------------- CA-29

#[test]
fn ca29_utc_to_tdb_matches_horizons_on_ten_dates() {
    let text = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/horizons_utc_tdb.txt"),
    )
    .expect("fixture Horizons");
    let rows: Vec<(UtcDateTime, f64)> = text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| {
            let (date, offset) = l.rsplit_once(' ').expect("colonnes");
            (parse_fixture_date(date), offset.parse::<f64>().unwrap())
        })
        .collect();
    assert_eq!(rows.len(), 10, "10 dates de référence");
    let mut worst_s: f64 = 0.0;
    for (date, tdb_minus_ut_s) in &rows {
        let expected_tdb_s = calendar_seconds_since_j2000(date) + tdb_minus_ut_s;
        let got = utc_to_tdb_s(date).expect("conversion");
        let error_s = (got - expected_tdb_s).abs();
        worst_s = worst_s.max(error_s);
        assert!(
            error_s <= TOL_30_S,
            "{date:?} : écart {error_s:e} s > TOL-30 ({TOL_30_S:e} s)"
        );
    }
    eprintln!(
        "CA-29 : pire écart UTC -> TDB sur 10 dates = {worst_s:.3e} s (TOL-30 = {TOL_30_S:e} s)"
    );
}

#[test]
fn ca29_leap_seconds_are_handled_at_both_ends_and_inside() {
    let before = utc_to_tdb_s(&utc(2016, 12, 31, 23, 59, 59.0)).unwrap();
    let inside = utc_to_tdb_s(&utc(2016, 12, 31, 23, 59, 60.0)).unwrap();
    let inside_half = utc_to_tdb_s(&utc(2016, 12, 31, 23, 59, 60.5)).unwrap();
    let after = utc_to_tdb_s(&utc(2017, 1, 1, 0, 0, 0.0)).unwrap();
    // Chaque seconde de l'UTC dure 1 s SI, seconde intercalaire comprise (à 1 us près : terme TT -> TDB).
    assert!(
        (inside - before - 1.0).abs() < 1.0e-6,
        "{}",
        inside - before
    );
    assert!((inside_half - inside - 0.5).abs() < 1.0e-6);
    assert!((after - inside - 1.0).abs() < 1.0e-6, "{}", after - inside);
    // Une journée sans seconde intercalaire : 86 400 s SI.
    let day = utc_to_tdb_s(&utc(2016, 12, 30, 0, 0, 0.0)).unwrap();
    let next = utc_to_tdb_s(&utc(2016, 12, 31, 0, 0, 0.0)).unwrap();
    // TDB - TT varie de ~28 us par jour (terme annuel de 1,657 ms) : la tolérance d'un jour est celle de ce terme.
    assert!((next - day - 86_400.0).abs() < 1.0e-4);
    // La journée de la seconde intercalaire : 86 401 s.
    let end = utc_to_tdb_s(&utc(2017, 1, 1, 0, 0, 0.0)).unwrap();
    assert!((end - next - 86_401.0).abs() < 1.0e-4);
}

#[test]
fn ca29_invalid_dates_are_refused_with_a_reason() {
    let invalid = |d: UtcDateTime| match utc_to_tdb_s(&d) {
        Err(TimeError::InvalidDate { reason }) => reason,
        other => panic!("{d:?} : {other:?}"),
    };
    assert_eq!(invalid(utc(2026, 13, 1, 0, 0, 0.0)), "month");
    assert_eq!(invalid(utc(2026, 0, 1, 0, 0, 0.0)), "month");
    assert_eq!(invalid(utc(2026, 2, 29, 0, 0, 0.0)), "day");
    assert_eq!(invalid(utc(2024, 2, 30, 0, 0, 0.0)), "day");
    assert_eq!(invalid(utc(2026, 4, 31, 0, 0, 0.0)), "day");
    assert_eq!(invalid(utc(2026, 1, 1, 24, 0, 0.0)), "hour");
    assert_eq!(invalid(utc(2026, 1, 1, 0, 60, 0.0)), "minute");
    assert_eq!(invalid(utc(2026, 1, 1, 0, 0, -1.0)), "second");
    assert_eq!(invalid(utc(2026, 1, 1, 0, 0, f64::NAN)), "second");
    // La seconde 60 n'existe que le dernier jour d'une seconde intercalaire, à 23:59.
    assert_eq!(invalid(utc(2026, 1, 1, 0, 0, 60.0)), "leap-second");
    assert_eq!(invalid(utc(2016, 12, 30, 23, 59, 60.0)), "leap-second");
    assert_eq!(invalid(utc(2016, 12, 31, 12, 0, 60.0)), "leap-second");
    assert_eq!(invalid(utc(2016, 12, 31, 23, 59, 61.0)), "second");
    assert!(utc_to_tdb_s(&utc(2016, 12, 31, 23, 59, 60.0)).is_ok());
    assert!(utc_to_tdb_s(&utc(2012, 6, 30, 23, 59, 60.0)).is_ok());
    assert!(utc_to_tdb_s(&utc(2024, 2, 29, 12, 0, 0.0)).is_ok());
    // Avant 1972 : pas de table (UTC élastique).
    assert!(matches!(
        utc_to_tdb_s(&utc(1971, 12, 31, 23, 59, 59.0)),
        Err(TimeError::BeforeLeapTable { year: 1971 })
    ));
    assert!(tdb_s_to_utc(f64::NAN).is_err());
    assert!(tdb_s_to_utc(f64::INFINITY).is_err());
    // Clés de message distinctes, arguments présents.
    let e = TimeError::InvalidDate { reason: "day" };
    assert_eq!(e.message_key(), "time-invalid-date");
    assert_eq!(e.message_args(), vec![("reason".into(), "day".into())]);
    assert_eq!(
        TimeError::BeforeLeapTable { year: 1971 }.message_key(),
        "time-before-leap-table"
    );
    assert_eq!(
        TimeError::InvalidWarp { s_per_s: 0.0 }.message_key(),
        "time-invalid-warp"
    );
}

#[test]
fn ca29_tdb_to_utc_round_trips() {
    for t in [
        T0_MIN_TDB_S,
        tdb(1981, 180.0),
        tdb(2012, 181.0) - 1.5,
        tdb(2016, 365.0) + 85_399.75,
        tdb(2017, 0.0) + 69.0,
        tdb(2026, 0.0),
        0.0,
        T0_MAX_TDB_S,
    ] {
        let d = tdb_s_to_utc(t).expect("affichage");
        let back = utc_to_tdb_s(&d).expect("aller-retour");
        assert!((back - t).abs() < 1.0e-6, "{t} -> {d:?} -> {back}");
    }
    // Seconde intercalaire : 23:59:60 s'affiche avec second = 60,x.
    let leap = utc_to_tdb_s(&utc(2016, 12, 31, 23, 59, 60.25)).unwrap();
    let d = tdb_s_to_utc(leap).unwrap();
    assert_eq!(
        (d.year, d.month, d.day, d.hour, d.minute),
        (2016, 12, 31, 23, 59)
    );
    assert!((d.second - 60.25).abs() < 1.0e-6, "{}", d.second);
    // J2000 TDB = 2000-01-01 11:58:55.816 UTC (TT - UTC = 64,184 s, IERS) à quelques ms près (terme TDB - TT).
    let j2000 = tdb_s_to_utc(0.0).unwrap();
    assert_eq!(
        (j2000.year, j2000.month, j2000.day, j2000.hour),
        (2000, 1, 1, 11)
    );
    assert_eq!(j2000.minute, 58);
    assert!((j2000.second - 55.816).abs() < 0.01, "{}", j2000.second);
}

#[test]
fn ca29_every_data_entry_has_a_source() {
    // Table des secondes intercalaires : 28 entrées, source non vide, dates croissantes, sauts de +1 s.
    assert_eq!(LEAP_SECONDS.len(), 28);
    for pair in LEAP_SECONDS.windows(2) {
        assert!(
            (pair[0].year, pair[0].month, pair[0].day) < (pair[1].year, pair[1].month, pair[1].day)
        );
        assert_eq!(pair[1].tai_minus_utc_s, pair[0].tai_minus_utc_s + 1);
    }
    assert_eq!(LEAP_SECONDS[0].tai_minus_utc_s, 10);
    assert_eq!(LEAP_SECONDS.last().unwrap().tai_minus_utc_s, 37);
    for e in LEAP_SECONDS {
        assert!(!e.source.trim().is_empty(), "{e:?}");
    }
    // Données du produit : chaque objet et chaque grandeur du monde initial porte une source présente dans la table ;
    // chaque source a citation, URL, date et licence non vides.
    let (root, ds) = real();
    assert!(!ds.sources.is_empty());
    for s in ds.sources.iter() {
        for (name, value) in [
            ("citation", &s.citation),
            ("url", &s.url),
            ("retrieved_utc", &s.retrieved_utc),
            ("licence", &s.licence),
        ] {
            assert!(!value.trim().is_empty(), "source {} : {name} vide", s.id.0);
        }
    }
    let world = product_world(&root, &ds, tdb(2026, 0.0), SnapshotPolicy::default());
    assert_eq!(world.objects().len(), 14);
    assert!(
        world.objects().provenance_gaps(&ds.sources).is_empty(),
        "objets ou grandeurs sans source"
    );
}

// ---------------------------------------------------------------------------------------------------- EF-05

#[test]
fn ef05_a_paused_clock_does_not_move_for_ten_wall_seconds() {
    let t0 = tdb(2026, 0.0);
    let running = SimClock::new(t0, 100.0).set_warp(100.0, 86_400.0).unwrap();
    let after_3s = running.target_tdb_s(103.0);
    assert!((after_3s - (t0 + 3.0 * 86_400.0)).abs() < 1.0e-6);
    let paused = running.paused(103.0, true);
    assert!(paused.is_paused());
    for k in 0..=100 {
        let wall = 103.0 + 0.1 * f64::from(k);
        assert_eq!(
            paused.target_tdb_s(wall).to_bits(),
            after_3s.to_bits(),
            "10 s réelles de pause, t = {wall}"
        );
    }
    // Reprise : repart de l'instant figé, sans rattraper le temps de la pause.
    let resumed = paused.paused(113.0, false);
    assert_eq!(resumed.target_tdb_s(113.0).to_bits(), after_3s.to_bits());
    assert!((resumed.target_tdb_s(114.0) - (after_3s + 86_400.0)).abs() < 1.0e-6);
    // Changer le facteur pendant la pause ne bouge rien non plus.
    let still = paused.set_warp(110.0, 3600.0).unwrap();
    assert_eq!(still.target_tdb_s(120.0).to_bits(), after_3s.to_bits());
}

#[test]
fn ef05_a_paused_world_changes_no_bit() {
    let (root, ds) = real();
    let t0 = tdb(2030, 10.5);
    let mut world = product_world(&root, &ds, t0, SnapshotPolicy::default());
    let mut clock = SimClock::new(t0, 0.0).set_warp(0.0, 86_400.0).unwrap();
    for k in 1..=20 {
        let wall = 0.1 * f64::from(k);
        world.advance_to(clock.target_tdb_s(wall)).expect("avance");
    }
    clock = clock.paused(2.0, true);
    let frozen = (world.state_hash(), world.time_tdb_s());
    let mut frame_before = empty_frame();
    world.publish(frozen.1, &mut frame_before).unwrap();
    // 10 s réelles de pause : l'application demande la cible à chaque image.
    for k in 0..=100 {
        let wall = 2.0 + 0.1 * f64::from(k);
        world.advance_to(clock.target_tdb_s(wall)).expect("avance");
    }
    assert_eq!((world.state_hash(), world.time_tdb_s()), frozen);
    let mut frame_after = empty_frame();
    world.publish(frozen.1, &mut frame_after).unwrap();
    assert_eq!(frame_before, frame_after);
}

fn wait_until(what: &str, limit: Duration, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < limit, "délai dépassé : {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn ef05_the_host_does_not_advance_while_paused() {
    let (root, ds) = real();
    let t0 = tdb(2026, 0.0);
    let world = product_world(&root, &ds, t0, SnapshotPolicy::default());
    let host = spawn(world, root, Arc::new(ds)).expect("hôte");
    host.send(HostCommand::SetWarp(JULIAN_YEAR_S)).unwrap();
    let hash_at_start = host.state_hash();
    wait_until("l'hôte avance", Duration::from_secs(20), || {
        host.state_hash() != hash_at_start
    });
    host.send(HostCommand::Pause(true)).unwrap();
    // Laisse l'hôte traiter l'ordre, puis plus rien ne doit changer.
    std::thread::sleep(Duration::from_millis(300));
    let frozen = host.state_hash();
    let mut frame_a = empty_frame();
    let t_present = t0 + 0.05 * JULIAN_YEAR_S;
    assert!(host.latest_into(t_present, &mut frame_a));
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(host.state_hash(), frozen, "l'état change en pause");
    let mut frame_b = empty_frame();
    assert!(host.latest_into(t_present, &mut frame_b));
    assert_eq!(frame_a, frame_b);
    // Reprise : l'hôte repart.
    host.send(HostCommand::Pause(false)).unwrap();
    wait_until("l'hôte repart", Duration::from_secs(20), || {
        host.state_hash() != frozen
    });
    host.stop().expect("arrêt");
}

// ---------------------------------------------------------------------------------------------------- EF-06

#[test]
fn ef06_warp_at_both_bounds_is_within_five_percent() {
    let (root, ds) = real();
    let t0 = tdb(2030, 0.0);
    for (warp, label) in [(WARP_MIN_S_PER_S, "1 s/s"), (JULIAN_YEAR_S, "1 an/s")] {
        let mut world = product_world(&root, &ds, t0, SnapshotPolicy::default());
        let clock = SimClock::new(t0, 50.0).set_warp(50.0, warp).unwrap();
        // 10 s d'horloge murale injectée, une image toutes les 16,7 ms.
        let frames = 600;
        for k in 1..=frames {
            let wall = 50.0 + 10.0 * f64::from(k) / f64::from(frames);
            world.advance_to(clock.target_tdb_s(wall)).expect("avance");
        }
        let elapsed_s = world.time_tdb_s() - t0;
        let expected_s = 10.0 * warp;
        let ratio = elapsed_s / expected_s;
        eprintln!(
            "EF-06 {label} : {elapsed_s:.6e} s simulées en 10 s réelles (consigne {expected_s:.6e}), rapport {ratio:.6}"
        );
        assert!((ratio - 1.0).abs() <= 0.05, "{label} : rapport {ratio}");
    }
    // Les bornes sont celles de la spec : 1 s/s au minimum, au moins 1 an/s au maximum.
    assert_eq!(WARP_MIN_S_PER_S, 1.0);
    const { assert!(WARP_MAX_S_PER_S >= JULIAN_YEAR_S) };
}

#[test]
fn ef06_warp_outside_the_bounds_or_backward_is_refused() {
    let clock = SimClock::new(0.0, 0.0);
    for bad in [
        0.0,
        -1.0,
        -JULIAN_YEAR_S,
        0.999,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        WARP_MAX_S_PER_S * 1.01,
    ] {
        assert!(
            matches!(clock.set_warp(1.0, bad), Err(TimeError::InvalidWarp { .. })),
            "{bad}"
        );
    }
    for good in [1.0, 60.0, 86_400.0, JULIAN_YEAR_S, WARP_MAX_S_PER_S] {
        let c = clock.set_warp(1.0, good).expect("accepté");
        assert_eq!(c.warp_s_per_s(), good);
    }
    // Changer de facteur en cours de route ne saute pas : le temps est continu.
    let a = SimClock::new(1000.0, 0.0).set_warp(0.0, 10.0).unwrap();
    let before = a.target_tdb_s(5.0);
    let b = a.set_warp(5.0, 1000.0).unwrap();
    assert_eq!(b.target_tdb_s(5.0).to_bits(), before.to_bits());
    assert!((b.target_tdb_s(6.0) - before - 1000.0).abs() < 1.0e-9);
    // Le temps ne recule jamais, même si l'horloge murale injectée recule.
    assert!(a.target_tdb_s(4.0) <= a.target_tdb_s(5.0));
    assert!(a.target_tdb_s(-3.0) >= 1000.0);
}

// ---------------------------------------------------------------------------------------------------- EF-07

#[test]
fn ef07_jump_shows_the_requested_date_and_starts_a_new_anchor() {
    let (root, ds) = real();
    let mut world = product_world(&root, &ds, tdb(2026, 0.0), SnapshotPolicy::default());
    world.advance_to(tdb(2026, 400.0)).unwrap();
    let wanted = utc(2045, 7, 14, 6, 30, 15.25);
    let t = utc_to_tdb_s(&wanted).unwrap();
    world.jump_to(&root, &ds, t).expect("saut");
    assert_eq!(world.time_tdb_s().to_bits(), t.to_bits());
    let shown = tdb_s_to_utc(world.time_tdb_s()).unwrap();
    assert_eq!(
        (shown.year, shown.month, shown.day, shown.hour, shown.minute),
        (2045, 7, 14, 6, 30)
    );
    assert!((shown.second - 15.25).abs() < 1.0e-6);
    // Le saut démarre un nouveau scénario : l'état est celui d'un monde neuf à cette date, bit à bit.
    let fresh = product_world(&root, &ds, t, SnapshotPolicy::default());
    assert_eq!(world.state_hash(), fresh.state_hash());
    // L'ancre est l'instant du saut : on ne revient pas avant.
    assert_eq!(world.anchor_tdb_s().to_bits(), t.to_bits());
    assert!(matches!(
        world.rewind_to(t - DAY_S),
        Err(WorldError::RewindBeforeAnchor { .. })
    ));
    // Saut en arrière dans le temps, puis en avant : permis (nouvelle ancre à chaque fois).
    world.jump_to(&root, &ds, tdb(1990, 3.5)).expect("saut");
    assert_eq!(world.time_tdb_s().to_bits(), tdb(1990, 3.5).to_bits());
    // Et la simulation continue normalement après un saut.
    world.advance_to(tdb(1990, 90.0)).expect("avance");
}

#[test]
fn ef07_dates_outside_the_range_are_refused_and_change_nothing() {
    let (root, ds) = real();
    let t0 = tdb(2026, 100.0);
    let mut world = product_world(&root, &ds, t0, SnapshotPolicy::default());
    let hash = world.state_hash();
    assert_eq!(T0_MIN_TDB_S, tdb(1976, 0.0));
    assert_eq!(T0_MAX_TDB_S, tdb(2076, 365.0));
    for bad in [
        T0_MIN_TDB_S - 1.0,
        T0_MIN_TDB_S - 1.0e-3,
        T0_MAX_TDB_S + 1.0,
        T0_MAX_TDB_S + 1.0e-3,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        tdb(1975, 0.0),
        tdb(2100, 0.0),
    ] {
        match world.jump_to(&root, &ds, bad) {
            Err(WorldError::OutOfRange(t)) => assert!(t == bad || (t.is_nan() && bad.is_nan())),
            other => panic!("{bad} : {other:?}"),
        }
        // Le retour arrière vit dans la plage de SIMULATION (ADR-0033 § 2) : après 2076, c'est « le futur », pas la plage.
        match world.rewind_to(bad) {
            Err(WorldError::OutOfRange(_)) => {
                assert!(pandora_world::time::check_sim_range_tdb_s(bad).is_err());
            }
            Err(WorldError::RewindToFuture { .. }) => assert!(bad > T0_MAX_TDB_S),
            other => panic!("{bad} : {other:?}"),
        }
        assert_eq!(world.state_hash(), hash, "{bad} : le monde a changé");
    }
    assert_eq!(
        pandora_world::time::check_start_range_tdb_s(T0_MIN_TDB_S).unwrap(),
        T0_MIN_TDB_S
    );
    assert!(pandora_world::time::check_start_range_tdb_s(T0_MAX_TDB_S).is_ok());
    // Les bornes elles-mêmes sont valides (inclusives).
    world
        .jump_to(&root, &ds, T0_MIN_TDB_S)
        .expect("borne basse");
    assert_eq!(world.time_tdb_s(), T0_MIN_TDB_S);
    world
        .jump_to(&root, &ds, T0_MAX_TDB_S)
        .expect("borne haute");
    assert_eq!(world.time_tdb_s(), T0_MAX_TDB_S);
}

// ---------------------------------------------------------------------------------------------------- EF-08

#[test]
fn ef08_rewind_to_a_snapshot_is_bit_identical() {
    let (root, ds) = real();
    let t0 = tdb(2033, 10.25);
    let mut world = product_world(&root, &ds, t0, SnapshotPolicy::default());
    let mut recorded = Vec::new();
    for k in 1..=6 {
        world.advance_to(t0 + 70.0 * f64::from(k) * DAY_S).unwrap();
        world.snapshot_event_boundary();
        recorded.push((world.time_tdb_s(), world.state_hash()));
    }
    world.advance_to(t0 + 900.0 * DAY_S).unwrap();
    let end_hash = world.state_hash();
    // Retour à chaque snapshot, dans le désordre : état bit-identique à l'état enregistré.
    for &(t, hash) in recorded.iter().rev() {
        world.rewind_to(t).expect("retour");
        assert_eq!(world.time_tdb_s().to_bits(), t.to_bits());
        assert_eq!(world.state_hash(), hash, "retour à {}", (t - t0) / DAY_S);
        world
            .advance_to(t0 + 900.0 * DAY_S)
            .expect("avance après retour");
        assert_eq!(world.state_hash(), end_hash, "suite après le retour");
    }
}

#[test]
fn ef08_rewind_to_any_date_matches_a_straight_run() {
    let (root, ds) = real();
    let t0 = tdb(2041, 77.0);
    let policy = SnapshotPolicy::default();
    // Référence : un monde neuf avancé tout droit jusqu'à chaque date, hachage relevé.
    let dates: Vec<f64> = [3.0, 40.0, 123.456, 365.0, 777.7]
        .map(|d| t0 + d * DAY_S)
        .to_vec();
    let reference: Vec<[u8; 32]> = dates
        .iter()
        .map(|&t| {
            let mut w = product_world(&root, &ds, t0, policy);
            w.advance_to(t).unwrap();
            w.state_hash()
        })
        .collect();
    let mut world = product_world(&root, &ds, t0, policy);
    // Cadence de snapshots forcée : un « récent » à chaque seconde de calcul comptée.
    for k in 1..=40 {
        world.advance_to(t0 + 25.0 * f64::from(k) * DAY_S).unwrap();
        world.account_compute(1.0);
    }
    assert!(world.snapshot_stats().count_by_class[SnapshotClass::Recent as usize] > 10);
    for (i, &t) in dates.iter().enumerate().rev() {
        world.rewind_to(t).expect("retour");
        assert_eq!(world.time_tdb_s().to_bits(), t.to_bits());
        assert_eq!(world.state_hash(), reference[i], "retour à la date {i}");
        // Le retour précédent a supprimé les snapshots postérieurs : on remonte la ligne du temps de la même façon.
        world.advance_to(t0 + 1000.0 * DAY_S).unwrap();
    }
}

fn registry() -> CategoryRegistry {
    let massive = |id| {
        Arc::new(TestCategory::new(
            id,
            DynamicsRole::Massive,
            RenderHint::Sphere { texture: None },
        )) as Arc<dyn Category>
    };
    let mut r = CategoryRegistry::new();
    for id in ["star", "planet", "moon", "dwarf_planet", "asteroid"] {
        r = r.register(massive(id)).unwrap();
    }
    r.register(Arc::new(TestCategory::new(
        "speck",
        DynamicsRole::TestMass,
        RenderHint::Point,
    )))
    .unwrap()
}

/// `count` masses-tests synthétiques sur des orbites circulaires de 1,5 à 4 au (dans le plan XY), déterministes.
fn synthetic_test_masses(
    sun: StateVector,
    sun_gm: f64,
    count: usize,
) -> Vec<(Object, StateVector)> {
    let mut seed: u64 = 0x2545_F491_4F6C_DD1D;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1_u64 << 53) as f64
    };
    (0..count)
        .map(|i| {
            let r = (1.5 + 2.5 * next()) * pandora_sim::constants::AU_M;
            let phi = std::f64::consts::TAU * next();
            let v = (sun_gm / r).sqrt();
            let (s, c) = (det_math::sin(phi), det_math::cos(phi));
            let provenance = Provenance::Derived {
                model: ModelId("ias15-nbody".into()),
                inputs: Vec::new(),
            };
            let object = Object {
                id: ObjectId(FIRST_TESTMASS_OBJECT_ID + i as u64),
                category: CategoryId::new("speck"),
                name: format!("synthetic-{i}"),
                horizons_id: None,
                region: RegionId(0),
                provenance: provenance.clone(),
                state_provenance: provenance,
                properties: Default::default(),
            };
            let state = StateVector {
                position_m: [
                    sun.position_m[0] + r * c,
                    sun.position_m[1] + r * s,
                    sun.position_m[2],
                ],
                velocity_m_per_s: [
                    sun.velocity_m_per_s[0] - v * s,
                    sun.velocity_m_per_s[1] + v * c,
                    sun.velocity_m_per_s[2],
                ],
            };
            (object, state)
        })
        .collect()
}

fn world_with_synthetic_test_masses(
    root: &DataRoot,
    ds: &DataSet,
    t0: f64,
    count: usize,
    policy: SnapshotPolicy,
) -> World {
    let mut init = initial_conditions(root, ds, t0).expect("conditions initiales");
    let sun = init.objects[0].1;
    let sun_gm = init.objects[0]
        .0
        .properties
        .get(&pandora_model::PropertyKey::new("gm"))
        .unwrap()
        .value_si;
    init.objects
        .extend(synthetic_test_masses(sun, sun_gm, count));
    World::new_with_factory(
        registry(),
        init,
        solar_system_origin(),
        config(policy),
        |build: &RegionBuild| solar_nbody_region(build, 2),
    )
    .expect("monde")
}

#[test]
fn ef08_rewind_with_test_masses_is_bit_identical() {
    let (root, ds) = real();
    let t0 = tdb(2035, 20.5);
    let mut world =
        world_with_synthetic_test_masses(&root, &ds, t0, 200, SnapshotPolicy::default());
    let mut recorded = Vec::new();
    for k in 1..=5 {
        world.advance_to(t0 + 37.3 * f64::from(k) * DAY_S).unwrap();
        world.snapshot_event_boundary();
        recorded.push((world.time_tdb_s(), world.state_hash()));
    }
    world.advance_to(t0 + 400.0 * DAY_S).unwrap();
    let end = world.state_hash();
    for &(t, hash) in recorded.iter().rev() {
        world.rewind_to(t).expect("retour");
        assert_eq!(world.state_hash(), hash);
        world.advance_to(t0 + 400.0 * DAY_S).unwrap();
        assert_eq!(world.state_hash(), end);
    }
    // Retour à une date qui n'est pas celle d'un snapshot, au milieu d'un bloc de masses-tests.
    let mut straight =
        world_with_synthetic_test_masses(&root, &ds, t0, 200, SnapshotPolicy::default());
    let t = t0 + 111.111 * DAY_S;
    straight.advance_to(t).unwrap();
    world.rewind_to(t).unwrap();
    assert_eq!(world.state_hash(), straight.state_hash());
}

#[test]
fn ef08_rewinding_before_the_anchor_or_out_of_range_is_refused() {
    let (root, ds) = real();
    let t0 = tdb(2026, 0.0);
    let mut world = product_world(&root, &ds, t0, SnapshotPolicy::default());
    world.advance_to(t0 + 30.0 * DAY_S).unwrap();
    let hash = world.state_hash();
    let err = world.rewind_to(t0 - 1.0).expect_err("avant l'ancre");
    assert!(matches!(err, WorldError::RewindBeforeAnchor { .. }));
    assert_eq!(err.message_key(), "world-rewind-before-anchor");
    let args = err.message_args();
    assert_eq!(args[0].0, "t_tdb_s");
    assert_eq!(args[1].0, "anchor_tdb_s");
    assert_ne!(err.message_key(), WorldError::OutOfRange(0.0).message_key());
    assert_eq!(world.state_hash(), hash, "un refus ne change rien");
    // Hors plage : la clé du refus de saut.
    assert!(matches!(
        world.rewind_to(T0_MIN_TDB_S - 1.0),
        Err(WorldError::OutOfRange(_))
    ));
    // Retour à l'ancre elle-même : permis, bit-identique à l'état initial.
    let fresh = product_world(&root, &ds, t0, SnapshotPolicy::default());
    world.rewind_to(t0).expect("retour à l'ancre");
    assert_eq!(world.state_hash(), fresh.state_hash());
    // Vers le futur (t > instant courant) : ce n'est pas un retour, refusé (revue I4).
    let before = world.state_hash();
    assert!(matches!(
        world.rewind_to(t0 + 10.0 * DAY_S),
        Err(WorldError::RewindToFuture { .. })
    ));
    assert_eq!(world.state_hash(), before);
    // L'instant courant lui-même : sans effet.
    world
        .rewind_to(world.time_tdb_s())
        .expect("instant courant");
    assert_eq!(world.state_hash(), before);
}

fn notices_until(
    host: &pandora_world::host::HostHandle,
    what: &str,
    mut found: impl FnMut(&HostNotice) -> bool,
) -> Vec<HostNotice> {
    let mut all = Vec::new();
    wait_until(what, Duration::from_secs(30), || {
        all.extend(host.notices());
        all.iter().any(&mut found)
    });
    all
}

#[test]
fn ef08_the_host_rewinds_and_rejects_with_distinct_keys() {
    let (root, ds) = real();
    let t0 = tdb(2026, 0.0);
    let world = product_world(&root, &ds, t0, SnapshotPolicy::default());
    let host = spawn(world, root, Arc::new(ds)).expect("hôte");
    assert_eq!(host.earliest_tdb_s().to_bits(), t0.to_bits());
    // Retour avant l'ancre : clé propre au retour arrière.
    host.send(HostCommand::Rewind(t0 - DAY_S)).unwrap();
    let got = notices_until(&host, "refus du retour", |n| {
        matches!(n, HostNotice::Rejected { .. })
    });
    let key = got
        .iter()
        .find_map(|n| match n {
            HostNotice::Rejected { key, .. } => Some(key.0.to_string()),
            _ => None,
        })
        .unwrap();
    assert_eq!(key, "world-rewind-before-anchor");
    // Saut hors plage : clé de plage. Saut valide : accepté, l'hôte repart de cette date.
    host.send(HostCommand::Jump(T0_MAX_TDB_S + 1.0)).unwrap();
    let got = notices_until(&host, "refus du saut", |n| {
        matches!(n, HostNotice::Rejected { .. })
    });
    assert!(
        got.iter().any(
            |n| matches!(n, HostNotice::Rejected { key, .. } if key.0 == "world-out-of-range")
        )
    );
    host.send(HostCommand::SetWarp(0.5)).unwrap();
    let got = notices_until(&host, "refus du facteur", |n| {
        matches!(n, HostNotice::Rejected { .. })
    });
    assert!(
        got.iter()
            .any(|n| matches!(n, HostNotice::Rejected { key, .. } if key.0 == "time-invalid-warp"))
    );
    let t_jump = tdb(2050, 12.5);
    host.send(HostCommand::Pause(true)).unwrap();
    host.send(HostCommand::Jump(t_jump)).unwrap();
    wait_until("saut appliqué", Duration::from_secs(30), || {
        host.earliest_tdb_s().to_bits() == t_jump.to_bits()
    });
    let mut frame = FrameState {
        t_tdb_s: 0.0,
        objects: Vec::new(),
        test_mass_positions: Vec::new(),
        fidelity_by_region: Vec::new(),
    };
    assert!(host.latest_into(t_jump, &mut frame));
    assert_eq!(frame.t_tdb_s.to_bits(), t_jump.to_bits());
    assert_eq!(frame.objects.len(), 14);
    // Le monde tourne un moment (1 an/s), puis s'arrête ; retour à une date entre l'ancre et l'instant atteint : l'état
    // est celui d'un monde neuf avancé tout droit jusque-là (bit à bit), et l'hôte en rend l'image.
    host.send(HostCommand::SetWarp(JULIAN_YEAR_S)).unwrap();
    host.send(HostCommand::Pause(false)).unwrap();
    wait_until(
        "l'hôte avance après le saut",
        Duration::from_secs(30),
        || host.time_tdb_s() > t_jump + 0.5 * JULIAN_YEAR_S,
    );
    host.send(HostCommand::Pause(true)).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let reached = host.time_tdb_s();
    let t_back = t_jump + 3.5 * DAY_S;
    assert!(t_back < reached);
    host.send(HostCommand::Rewind(t_back)).unwrap();
    wait_until("retour exécuté", Duration::from_secs(30), || {
        host.time_tdb_s().to_bits() == t_back.to_bits()
    });
    let (root2, ds2) = real();
    let mut straight = product_world(&root2, &ds2, t_jump, SnapshotPolicy::default());
    straight.advance_to(t_back).unwrap();
    assert_eq!(host.state_hash(), straight.state_hash());
    assert!(host.latest_into(t_back, &mut frame));
    assert_eq!(frame.t_tdb_s.to_bits(), t_back.to_bits());
    assert_eq!(host.present_tdb_s().0.to_bits(), t_back.to_bits());
    let got = notices_until(
        &host,
        "progression du retour",
        |n| matches!(n, HostNotice::Progress { replay_fraction } if *replay_fraction == 1.0),
    );
    assert!(!got.iter().any(|n| matches!(n, HostNotice::Fatal { .. })));
    let stats = host.snapshot_stats();
    assert!(stats.count_by_class[SnapshotClass::Anchor as usize] == 1);
    host.stop().expect("arrêt");
}

// ---------------------------------------------------------------------------------------------------- CA-30

#[test]
fn ca30_snapshot_memory_fits_the_budget_with_ten_thousand_test_masses() {
    let (root, ds) = real();
    let t0 = tdb(2026, 0.0);
    let policy = SnapshotPolicy::default();
    let mut world = world_with_synthetic_test_masses(&root, &ds, t0, 10_000, policy);
    let one = world.snapshot_stats();
    assert_eq!(one.count_by_class, [1, 0, 0, 0], "l'ancre seule");
    // 10 événements, puis assez de calcul compté pour saturer « récent » (40) et « historique » (30) : 10 s de
    // calcul par promotion, 30 promotions, soit 300 s ; on compte 1 s à chaque image.
    for _ in 0..10 {
        world.advance_to(world.time_tdb_s() + 0.5 * DAY_S).unwrap();
        world.snapshot_event_boundary();
    }
    for _ in 0..300 {
        world.advance_to(world.time_tdb_s() + 0.5 * DAY_S).unwrap();
        world.account_compute(1.0);
    }
    let stats = world.snapshot_stats();
    let per_snapshot = stats.bytes / stats.count_by_class.iter().sum::<usize>().max(1);
    eprintln!(
        "CA-30 : 10 000 masses-tests, {} places (ancre {}, événement {}, récent {}, historique {}) = {} o ({:.1} Mio) ; \
         {} o par snapshot ; plafond {} o ; budget ENF-04 4e9 o -> {:.1} %",
        stats.count_by_class.iter().sum::<usize>(),
        stats.count_by_class[0],
        stats.count_by_class[1],
        stats.count_by_class[2],
        stats.count_by_class[3],
        stats.bytes,
        stats.bytes as f64 / (1024.0 * 1024.0),
        per_snapshot,
        policy.hard_cap_bytes,
        100.0 * stats.bytes as f64 / 4.0e9
    );
    assert_eq!(stats.count_by_class[SnapshotClass::Anchor as usize], 1);
    assert_eq!(stats.count_by_class[SnapshotClass::Event as usize], 10);
    assert_eq!(stats.count_by_class[SnapshotClass::Recent as usize], 40);
    assert_eq!(stats.count_by_class[SnapshotClass::History as usize], 30);
    assert!(stats.bytes <= policy.hard_cap_bytes, "plafond ADR-0015");
    assert!(stats.bytes <= 4_000_000_000 / 5, "part du budget ENF-04");
    // Un état de reprise de masse-test pèse de l'ordre de 52 f64 (ADR-0015) : la mesure est du bon ordre.
    assert!(per_snapshot >= 10_000 * 40 * 8, "{per_snapshot}");
    assert!(per_snapshot <= 10_000 * 80 * 8, "{per_snapshot}");

    // Plafond dur : avec un plafond bas, l'historique puis le récent cèdent, l'ancre et les événements restent.
    let capped = SnapshotPolicy {
        hard_cap_bytes: 12 * per_snapshot,
        ..policy
    };
    let mut small = world_with_synthetic_test_masses(&root, &ds, t0, 10_000, capped);
    for _ in 0..10 {
        small.advance_to(small.time_tdb_s() + 0.5 * DAY_S).unwrap();
        small.snapshot_event_boundary();
    }
    for _ in 0..120 {
        small.advance_to(small.time_tdb_s() + 0.5 * DAY_S).unwrap();
        small.account_compute(1.0);
    }
    let s = small.snapshot_stats();
    assert!(
        s.bytes <= capped.hard_cap_bytes,
        "{} > {}",
        s.bytes,
        capped.hard_cap_bytes
    );
    assert_eq!(s.count_by_class[SnapshotClass::Anchor as usize], 1);
    assert_eq!(s.count_by_class[SnapshotClass::Event as usize], 10);
    assert_eq!(s.count_by_class[SnapshotClass::History as usize], 0);
    // Un cache : évincer ralentit le retour, ne le casse pas. Retour à une date ancienne, repli sur l'ancre.
    let mut straight = world_with_synthetic_test_masses(&root, &ds, t0, 10_000, capped);
    let t = t0 + 2.2 * DAY_S;
    straight.advance_to(t).unwrap();
    small.rewind_to(t).expect("repli sur un snapshot antérieur");
    assert_eq!(small.state_hash(), straight.state_hash());
}

// ---------------------------------------------------------------------------------------------------- revue P4

#[test]
fn i1_the_object_panel_reads_the_displayed_instant_not_the_world_instant() {
    let (root, ds) = real();
    let t0 = tdb(2030, 0.0);
    let t_shown = t0 + 20.0 * DAY_S;
    let mut ahead = product_world(&root, &ds, t0, SnapshotPolicy::default());
    ahead.advance_to(t_shown + 30.0 * DAY_S).unwrap();
    let mut at_shown = product_world(&root, &ds, t0, SnapshotPolicy::default());
    at_shown.advance_to(t_shown).unwrap();
    let earth = ObjectId(3);
    let reference = at_shown.state_of(earth).expect("référence");
    let read = ahead
        .state_at(earth, t_shown)
        .expect("lu à la date affichée");
    let world_instant = ahead.state_of(earth).expect("instant du monde");
    let gap = |a: &pandora_model::SelectedState, b: &pandora_model::SelectedState| {
        (0..3)
            .map(|k| {
                let d =
                    a.heliocentric.unwrap().position_m[k] - b.heliocentric.unwrap().position_m[k];
                d * d
            })
            .sum::<f64>()
            .sqrt()
    };
    // Même instant : accord à la précision de la sortie dense ; instant du monde : 30 jours d'orbite plus loin.
    assert!(gap(&read, &reference) < 1.0, "{} m", gap(&read, &reference));
    assert!(gap(&world_instant, &reference) > 1.0e9);
    // Instant pas encore produit : pas d'état (l'appelant se replie et le signale).
    assert!(ahead.state_at(earth, t_shown + 1000.0 * DAY_S).is_none());
    // Même chemin côté hôte : le booléen dit si c'est bien la date demandée.
    let world = product_world(&root, &ds, t0, SnapshotPolicy::default());
    let host = spawn(world, root, Arc::new(ds)).expect("hôte");
    host.send(HostCommand::Pause(true)).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    let (_, exact) = host.state_of(earth, t0).expect("à T0");
    assert!(exact);
    let (_, exact) = host
        .state_of(earth, t0 + 5.0 * JULIAN_YEAR_S)
        .expect("repli");
    assert!(!exact, "date non produite : repli signalé");
    host.stop().unwrap();
}

#[test]
fn i2_at_five_years_per_second_the_presented_instant_stays_published() {
    for with_test_masses in [false, true] {
        let (root, ds) = real();
        let t0 = tdb(2030, 0.0);
        let world = if with_test_masses {
            world_with_synthetic_test_masses(&root, &ds, t0, 200, SnapshotPolicy::default())
        } else {
            product_world(&root, &ds, t0, SnapshotPolicy::default())
        };
        let host = spawn(world, root, Arc::new(ds)).expect("hôte");
        host.send(HostCommand::SetWarp(5.0 * JULIAN_YEAR_S))
            .unwrap();
        wait_until("l'hôte avance", Duration::from_secs(60), || {
            host.time_tdb_s() > t0 + 1.0 * JULIAN_YEAR_S
        });
        let (mut frame, mut hits, samples) = (empty_frame(), 0, 100);
        for _ in 0..samples {
            let (t, _) = host.present_tdb_s();
            hits += usize::from(host.latest_into(t, &mut frame));
            std::thread::sleep(Duration::from_millis(5));
        }
        eprintln!(
            "I2 : masses-tests {with_test_masses}, 5 ans/s en marche : {hits}/{samples} images à la date présentée"
        );
        assert!(
            hits * 10 >= samples * 9,
            "au moins 90 % des images à la date présentée à 5 ans/s : {hits}/{samples}"
        );
        host.send(HostCommand::Pause(true)).unwrap();
        std::thread::sleep(Duration::from_millis(200));
        let (t_present, _) = host.present_tdb_s();
        wait_until("date présentée publiée", Duration::from_secs(60), || {
            host.latest_into(t_present, &mut frame)
        });
        assert_eq!(frame.t_tdb_s.to_bits(), t_present.to_bits());
        assert!(host.state_of(ObjectId(3), t_present).expect("état").1);
        host.stop().unwrap();
    }
}

fn rejected_keys(notices: &[HostNotice]) -> Vec<String> {
    notices
        .iter()
        .filter_map(|n| match n {
            HostNotice::Rejected { key, .. } => Some(key.0.to_string()),
            _ => None,
        })
        .collect()
}

#[test]
fn i3_the_host_clock_is_the_single_authority() {
    let (root, ds) = real();
    let t0 = tdb(2026, 0.0);
    let world = product_world(&root, &ds, t0, SnapshotPolicy::default());
    let host = spawn(world, root, Arc::new(ds)).expect("hôte");
    host.send(HostCommand::Pause(true)).unwrap();
    wait_until("pause prise", Duration::from_secs(5), || {
        host.clock().is_paused()
    });
    // Jump refusé : l'horloge ne bouge pas, le refus est notifié.
    let before = host.present_tdb_s().0;
    host.send(HostCommand::Jump(T0_MAX_TDB_S + 1.0)).unwrap();
    let got = notices_until(&host, "refus du saut", |n| {
        matches!(n, HostNotice::Rejected { .. })
    });
    assert_eq!(rejected_keys(&got), vec!["world-out-of-range"]);
    assert_eq!(host.present_tdb_s().0.to_bits(), before.to_bits());
    // Jump puis Rewind dans la même image : traités dans l'ordre ; le retour avant la nouvelle ancre est refusé et
    // l'horloge reste à la date du saut. Aucune progression annoncée pour un retour refusé (revue, mineur 3).
    let t_jump = tdb(2050, 10.0);
    host.send(HostCommand::Jump(t_jump)).unwrap();
    host.send(HostCommand::Rewind(t_jump - DAY_S)).unwrap();
    let got = notices_until(&host, "refus du retour", |n| {
        matches!(n, HostNotice::Rejected { .. })
    });
    assert_eq!(rejected_keys(&got), vec!["world-rewind-before-anchor"]);
    assert!(!got.iter().any(|n| matches!(n, HostNotice::Progress { .. })));
    assert_eq!(host.present_tdb_s().0.to_bits(), t_jump.to_bits());
    assert_eq!(host.earliest_tdb_s().to_bits(), t_jump.to_bits());
    // Retour vers le futur : refusé avec sa propre clé, l'horloge ne bouge pas.
    host.send(HostCommand::Rewind(t_jump + JULIAN_YEAR_S))
        .unwrap();
    let got = notices_until(&host, "refus du futur", |n| {
        matches!(n, HostNotice::Rejected { .. })
    });
    assert_eq!(rejected_keys(&got), vec!["world-rewind-to-future"]);
    assert_eq!(host.present_tdb_s().0.to_bits(), t_jump.to_bits());
    // Pause et facteur : l'horloge lue est celle de l'hôte.
    assert!(host.clock().is_paused());
    host.send(HostCommand::SetWarp(0.5)).unwrap();
    notices_until(&host, "refus du facteur", |n| {
        matches!(n, HostNotice::Rejected { .. })
    });
    assert_eq!(host.clock().warp_s_per_s(), 1.0);
    host.stop().unwrap();
}

#[test]
fn i3_a_long_rewind_does_not_shift_the_clock_by_its_own_duration() {
    let (root, ds) = real();
    let t0 = tdb(2026, 0.0);
    let world = world_with_synthetic_test_masses(&root, &ds, t0, 10_000, SnapshotPolicy::default());
    let host = spawn(world, root, Arc::new(ds)).expect("hôte");
    let warp = 10.0 * DAY_S;
    host.send(HostCommand::SetWarp(warp)).unwrap();
    wait_until(
        "le monde avance de 25 jours",
        Duration::from_secs(120),
        || host.time_tdb_s() > t0 + 25.0 * DAY_S,
    );
    let t_back = t0 + 3.0 * DAY_S;
    host.send(HostCommand::Rewind(t_back)).unwrap();
    // Le monde est remis à t_back puis repart : on détecte la fin du retour par la notice de clôture.
    let got = notices_until(
        &host,
        "retour terminé",
        |n| matches!(n, HostNotice::Progress { replay_fraction } if *replay_fraction == 1.0),
    );
    let done = Instant::now();
    assert!(rejected_keys(&got).is_empty(), "{got:?}");
    let drift_s = host.present_tdb_s().0 - t_back;
    let allowed_s = warp * (done.elapsed().as_secs_f64() + 0.25);
    assert!(
        (0.0..=allowed_s).contains(&drift_s),
        "l'horloge a dérivé de {drift_s} s simulées (permis {allowed_s})"
    );
    host.stop().unwrap();
}

#[test]
fn i4_rewinding_to_the_future_is_refused_with_its_own_key() {
    let (root, ds) = real();
    let t0 = tdb(2026, 0.0);
    let mut world = product_world(&root, &ds, t0, SnapshotPolicy::default());
    world.advance_to(t0 + 10.0 * DAY_S).unwrap();
    let hash = world.state_hash();
    let err = world.rewind_to(t0 + 11.0 * DAY_S).expect_err("futur");
    assert!(matches!(err, WorldError::RewindToFuture { .. }));
    assert_eq!(err.message_key(), "world-rewind-to-future");
    assert_eq!(err.message_args()[0].0, "t_tdb_s");
    assert_eq!(err.message_args()[1].0, "time_tdb_s");
    assert_eq!(world.state_hash(), hash);
    assert!(world.check_rewind(t0 + 5.0 * DAY_S).is_ok());
    assert!(world.check_rewind(t0 - 1.0).is_err());
}

#[test]
fn i5_a_world_with_test_masses_refuses_to_jump() {
    let (root, ds) = real();
    let t0 = tdb(2035, 0.0);
    let mut world = world_with_synthetic_test_masses(&root, &ds, t0, 5, SnapshotPolicy::default());
    let hash = world.state_hash();
    let err = world
        .jump_to(&root, &ds, tdb(2040, 0.0))
        .expect_err("masses-tests");
    assert!(matches!(err, WorldError::JumpWithTestMasses));
    assert_eq!(err.message_key(), "world-jump-with-test-masses");
    assert_eq!(world.state_hash(), hash, "un refus ne change rien");
    assert_eq!(world.time_tdb_s().to_bits(), t0.to_bits());
}

/// Région de test dont la restauration est toujours refusée (type de snapshot inconnu).
struct Refusing(support::DriftNBody);

impl pandora_world::region::RegionPropagator for Refusing {
    fn fidelity(&self) -> pandora_model::Fidelity {
        self.0.fidelity()
    }
    fn model(&self) -> ModelId {
        self.0.model()
    }
    fn time_tdb_s(&self) -> f64 {
        self.0.time_tdb_s()
    }
    fn advance_to(&mut self, t_tdb_s: f64) -> Result<Vec<pandora_sim::Contact>, WorldError> {
        self.0.advance_to(t_tdb_s)
    }
    fn state(&self, local: usize, t_tdb_s: f64) -> Result<StateVector, WorldError> {
        self.0.state(local, t_tdb_s)
    }
    fn apply(
        &mut self,
        change: &pandora_events::Change,
        local: Option<usize>,
    ) -> Result<(), WorldError> {
        self.0.apply(change, local)
    }
    fn snapshot(&self) -> Box<dyn pandora_world::region::PropagatorSnapshot> {
        self.0.snapshot()
    }
    fn can_restore(
        &self,
        _s: &dyn pandora_world::region::PropagatorSnapshot,
    ) -> Result<(), WorldError> {
        Err(WorldError::Sim(pandora_sim::SimError::Invalid(
            "refus de test".into(),
        )))
    }
    fn restore(
        &mut self,
        _s: &dyn pandora_world::region::PropagatorSnapshot,
    ) -> Result<(), WorldError> {
        Err(WorldError::Sim(pandora_sim::SimError::Invalid(
            "refus de test".into(),
        )))
    }
    fn hash_into(&self, h: &mut sha2::Sha256) {
        self.0.hash_into(h);
    }
}

use pandora_world::region::RegionPropagator;

/// Monde de deux régions de dérive : la 0 restaure normalement, la 1 refuse toujours.
fn world_with_a_refusing_region(t0: f64) -> World {
    use pandora_model::{ObjectStore, Region};
    use pandora_world::world::RegionSlot;
    let reg = support::registry();
    let store = ObjectStore::empty()
        .with_object(support::object(1, "planet", "a", 0, 1.0e14, 1.0), &reg)
        .unwrap()
        .with_object(support::object(2, "planet", "b", 1, 1.0e14, 1.0), &reg)
        .unwrap();
    let slot = |id: u32, object: u64, boxed: Box<dyn RegionPropagator>| RegionSlot {
        region: Region {
            id: RegionId(id),
            name: format!("drift-{id}"),
            origin: solar_system_origin(),
            fidelity: pandora_model::Fidelity::NBody,
            primary: None,
        },
        propagator: boxed,
        locals: vec![ObjectId(object)],
    };
    let state = StateVector {
        position_m: [1.0e9, 0.0, 0.0],
        velocity_m_per_s: [0.0, 10.0, 0.0],
    };
    World::from_parts(
        reg,
        store,
        vec![
            slot(0, 1, Box::new(support::DriftNBody::new(t0, vec![state]))),
            slot(
                1,
                2,
                Box::new(Refusing(support::DriftNBody::new(t0, vec![state]))),
            ),
        ],
        t0,
        config(SnapshotPolicy::default()),
    )
    .expect("monde")
}

#[test]
fn minor_a_failing_region_restore_changes_nothing_and_the_host_closes_the_progress() {
    let t0 = tdb(2030, 0.0);
    // Mineur 4 : la région 1 refuse ; la région 0 ne doit pas avoir été restaurée avant le refus.
    let mut world = world_with_a_refusing_region(t0);
    world.advance_to(t0 + 5000.0).unwrap();
    world.snapshot_event_boundary();
    world.advance_to(t0 + 9000.0).unwrap();
    let hash = world.state_hash();
    assert!(world.rewind_to(t0 + 6000.0).is_err());
    assert_eq!(world.state_hash(), hash, "aucune région n'a été restaurée");
    assert_eq!(world.time_tdb_s().to_bits(), (t0 + 9000.0).to_bits());
    // Mineur 3 : à l'hôte, un retour valide mais refusé en route annonce 0,0 puis clôt à 1,0, avec le refus.
    let (root, ds) = real();
    let host = spawn(world_with_a_refusing_region(t0), root, Arc::new(ds)).expect("hôte");
    wait_until("le monde avance", Duration::from_secs(20), || {
        host.time_tdb_s() > t0 + 0.2
    });
    host.send(HostCommand::Rewind(t0 + 0.1)).unwrap();
    let got = notices_until(
        &host,
        "clôture",
        |n| matches!(n, HostNotice::Progress { replay_fraction } if *replay_fraction == 1.0),
    );
    let fractions: Vec<f64> = got
        .iter()
        .filter_map(|n| match n {
            HostNotice::Progress { replay_fraction } => Some(*replay_fraction),
            _ => None,
        })
        .collect();
    assert_eq!(fractions, vec![0.0, 1.0]);
    assert_eq!(rejected_keys(&got).len(), 1);
    host.stop().unwrap();
}

#[test]
fn minor_snapshot_times_carry_their_unit() {
    let (root, ds) = real();
    let world = product_world(&root, &ds, tdb(2026, 0.0), SnapshotPolicy::default());
    assert_eq!(
        world.snapshot_times_tdb_s(),
        vec![(SnapshotClass::Anchor, tdb(2026, 0.0))]
    );
}
