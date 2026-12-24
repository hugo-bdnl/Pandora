//! E2.1 lot 5a (ADR-0030, CA-199, CA-200) : système isolé créé pendant la partie, dans le monde du produit.

mod e21_common;
mod p8b_common;

use e21_common::*;
use p8b_common::{Env, TempFile, import, kind, registries, through_file};
use pandora_content::creator::{
    ISOLATED_MAX_DISTANCE_M, NEGLECTED_ATTRACTION_WARNING, isolated_minimum_distance_m,
};
use pandora_content::events::{NewSystem, evaluate_new_system};
use pandora_coords::UniversePos;
use pandora_model::{EventId, ObjectId, RegionId};
use pandora_scenario::save::{read_save, write_save};
use pandora_scenario::{ImportError, Settings, ViewState};
use pandora_sim::constants::{DAY_S, JULIAN_YEAR_S};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{
    AdvanceReport, EventStatus, FrameState, GameMeta, ReplaySlice, World, WorldError,
};
use serde_json::{Value, json};

const R1: RegionId = RegionId(1);

fn system(name: &str, solar: f64) -> Value {
    json!({ "name": name, "mass_solar": solar })
}

/// Saisit `create-system` à `te()` puis avance jusqu'à lui ; rend l'événement et le rapport.
fn found(w: &mut World, payload: Value) -> (EventId, AdvanceReport) {
    let t = te().max(w.time_tdb_s());
    let id = w
        .submit(kind("create-system"), t, payload.clone())
        .unwrap_or_else(|e| panic!("saisie {payload} : {e:?}"));
    let report = w.advance_to(t).expect("avance");
    (id, report)
}

fn found_ok(w: &mut World, payload: Value) -> EventId {
    let (id, _) = found(w, payload);
    assert_eq!(w.event_status(id), Some(EventStatus::Applied));
    id
}

fn planet_of(w: &World, region: u32, name: &str, a_au: f64) -> Value {
    let star = w
        .regions()
        .iter()
        .find(|r| r.id.0 == region)
        .and_then(|r| r.primary)
        .expect("étoile");
    with(
        planet(
            name,
            MEARTH_KG,
            0.0,
            0.0,
            orbital(star, "ecliptic_j2000", elements(a_au * AU, 0.05, 1.0, 0.0)),
        ),
        json!({ "region": region }),
    )
}

fn distance_from_sun_m(w: &World, region: RegionId) -> f64 {
    let origin = |id: RegionId| {
        w.regions()
            .iter()
            .find(|r| r.id == id)
            .expect("région")
            .origin
    };
    UniversePos::delta_m(origin(RegionId(0)), origin(region)).length()
}

fn warned(report: &AdvanceReport) -> bool {
    report.reports.iter().any(|(_, r)| {
        r.warnings
            .iter()
            .any(|w| w.0 == NEGLECTED_ATTRACTION_WARNING)
    })
}

fn meta_game() -> GameMeta {
    GameMeta {
        app_version: "0.0.0-test".to_owned(),
        build_id: String::new(),
        settings: Settings {
            solar_1pn: true,
            warp_s_per_s: 86_400.0,
            paused: true,
        },
        view: None::<ViewState>,
    }
}

fn save_and_load(env: &Env, w: &World, name: &str) -> World {
    let build = env.build(2, SnapshotPolicy::default());
    let file = w.to_game(&meta_game()).expect("partie");
    let path = TempFile::new(name);
    write_save(&path.0, &file).expect("écriture");
    let read = read_save(&path.0).expect("lecture");
    World::from_game(
        registries(),
        &build,
        &read,
        &["model-unknown-object", "world-event-removes-last-massive"],
    )
    .expect("chargement")
    .0
}

// ------------------------------------------------------------------------------------------------ CA-199

#[test]
fn ca_199_distance_bounds_placement_and_warnings() {
    let env = Env::load();
    let mut w = env.world(2);
    w.advance_to(te()).expect("avance");
    let before = w.state_hash();
    let d_min = isolated_minimum_distance_m(20.0);
    for d in [
        d_min * (1.0 - 1.0e-9),
        ISOLATED_MAX_DISTANCE_M * (1.0 + 1.0e-9),
    ] {
        let payload = with(system("Refusé", 20.0), json!({ "distance_m": d }));
        let refused = w.submit(kind("create-system"), te(), payload);
        assert!(refused.is_err(), "{d} accepté");
    }
    assert_eq!(w.state_hash(), before);
    assert_eq!(w.regions().len(), 1);

    let (_, report) = found(
        &mut w,
        with(system("Alpha", 20.0), json!({ "distance_m": d_min })),
    );
    assert!(!warned(&report));
    assert_eq!(w.regions().len(), 2);
    let error = (distance_from_sun_m(&w, R1) / d_min - 1.0).abs();
    println!("CA-199 : distance posée contre d_min, écart relatif {error:e}");
    assert!(error <= 1.0e-12);
    let star = id_of(&w, "Alpha");
    assert_eq!(w.regions()[1].primary, Some(star));
    assert_eq!(w.regions()[1].name, "Alpha");
    assert_eq!(object(&w, star).region, R1);
    assert_eq!(state(&w, star).position_m, [0.0; 3]);
    assert_eq!(state(&w, star).velocity_m_per_s, [0.0; 3]);

    // Au-delà de 69,98 M☉ : placée à 9e4 au, avec TX-13.
    let input: NewSystem = serde_json::from_value(with(
        system("Géante", 80.0),
        json!({ "longitude_rad": std::f64::consts::PI }),
    ))
    .expect("saisie");
    let preview = with_ctx(&w, |ctx| evaluate_new_system(&input, ctx)).expect("aperçu");
    assert!(preview.neglected_above_threshold);
    assert_eq!(preview.distance_m, ISOLATED_MAX_DISTANCE_M);
    let (_, report) = found(
        &mut w,
        with(
            system("Géante", 80.0),
            json!({ "longitude_rad": std::f64::consts::PI }),
        ),
    );
    assert!(warned(&report), "{report:?}");
    assert!((distance_from_sun_m(&w, RegionId(2)) / ISOLATED_MAX_DISTANCE_M - 1.0).abs() < 1e-12);
}

#[test]
fn ca_199_a_body_that_exceeds_the_minimum_warns_without_refusal() {
    let env = Env::load();
    let mut w = env.world(2);
    found_ok(&mut w, system("Alpha", 11.9));
    let light = planet_of(&w, 1, "Beta", 30.0);
    let id = w.submit(kind("create-body"), te(), light).expect("planète");
    assert!(!warned(&w.advance_to(te()).expect("avance")));
    assert_eq!(w.event_status(id), Some(EventStatus::Applied));
    let star = id_of(&w, "Alpha");
    let heavy = with(common_star("Gamma", 1.0, star), json!({ "region": 1 }));
    let id = w.submit(kind("create-body"), te(), heavy).expect("étoile");
    let report = w.advance_to(te()).expect("avance");
    assert_eq!(w.event_status(id), Some(EventStatus::Applied));
    assert!(warned(&report), "{report:?}");
}

fn common_star(name: &str, solar: f64, centre: ObjectId) -> Value {
    e21_common::star(
        name,
        solar,
        orbital(
            centre,
            "ecliptic_j2000",
            elements(100.0 * AU, 0.0, 0.0, 0.0),
        ),
    )
}

#[test]
fn two_systems_keep_the_same_minimum_and_a_fifth_region_is_refused() {
    let env = Env::load();
    let mut w = env.world(2);
    found_ok(&mut w, system("A", 1.0));
    let (close, _) = found(&mut w, system("Trop près", 1.0));
    assert!(
        matches!(w.event_status(close), Some(EventStatus::Skipped(_))),
        "{:?}",
        w.event_status(close)
    );
    assert_eq!(w.regions().len(), 2);
    for (k, name) in ["B", "C", "D"].into_iter().enumerate() {
        let lon = (k + 1) as f64 * std::f64::consts::FRAC_PI_2;
        found_ok(
            &mut w,
            with(system(name, 1.0), json!({ "longitude_rad": lon })),
        );
    }
    assert_eq!(w.regions().len(), 5);
    let before = w.state_hash();
    let fifth = with(system("E", 1.0), json!({ "latitude_rad": 1.5 }));
    let refused = w.submit(kind("create-system"), te(), fifth);
    assert!(
        matches!(refused, Err(WorldError::TooManyRegions { max: 4 })),
        "{refused:?}"
    );
    assert_eq!(w.state_hash(), before);
}

// ------------------------------------------------------------------------------------------------ CA-200

/// Système solaire seul, puis avec une étoile isolée et deux planètes, avancés d'un an.
fn run(env: &Env, threads: usize, isolated: bool) -> World {
    let mut w = env.world(threads);
    w.advance_to(te()).expect("avance");
    if isolated {
        found_ok(&mut w, system("Alpha", 1.0));
        for (name, a) in [("Beta", 0.5), ("Gamma", 1.5)] {
            let p = planet_of(&w, 1, name, a);
            create(&mut w, p);
        }
    }
    w.advance_to(te() + JULIAN_YEAR_S).expect("avance");
    w
}

#[test]
fn ca_200_the_solar_region_is_bit_identical_with_and_without_the_system() {
    let env = Env::load();
    let mut hashes = Vec::new();
    for threads in [1, 6] {
        let without = run(&env, threads, false);
        let with_system = run(&env, threads, true);
        assert_eq!(
            without.region_hash(RegionId(0)),
            with_system.region_hash(RegionId(0))
        );
        for o in without.objects().iter() {
            assert_eq!(
                bits(&state(&without, o.id)),
                bits(&state(&with_system, o.id))
            );
        }
        hashes.push(with_system.state_hash());
    }
    assert_eq!(hashes[0], hashes[1]);
}

#[test]
fn ca_200_rewind_replay_cancel_save_and_scenario() {
    let env = Env::load();
    let direct = run(&env, 2, true);
    let end = te() + JULIAN_YEAR_S;

    // Retour avant la création (région absente du snapshot, présente dans le monde) puis rejeu.
    let mut w = run(&env, 2, true);
    w.rewind_to(te() - 3600.0).expect("retour");
    assert_eq!(w.regions().len(), 1);
    assert_eq!(w.objects().iter().filter(|o| o.region == R1).count(), 0);
    w.advance_to(end).expect("rejeu");
    assert_eq!(w.state_hash(), direct.state_hash());

    // Retour au milieu, les deux régions des deux côtés.
    w.rewind_to(te() + 100.0 * DAY_S).expect("retour");
    w.advance_to(end).expect("rejeu");
    assert_eq!(w.state_hash(), direct.state_hash());

    // Partie enregistrée, chargée, avancée.
    let mut game = save_and_load(&env, &direct, "e21-5a");
    assert_eq!(game.state_hash(), direct.state_hash());
    assert_eq!(game.next_region_id(), 2);
    let mut unbroken = run(&env, 2, true);
    for world in [&mut game, &mut unbroken] {
        world.advance_to(end + JULIAN_YEAR_S).expect("avance");
    }
    assert_eq!(game.state_hash(), unbroken.state_hash());

    // Scénario exporté puis rejoué.
    let (scenario, _) = through_file(&direct, end, "e21-5a-scenario");
    let (mut replayed, _) = import(&env, &scenario, 2);
    assert_eq!(replayed.next_region_id(), 2);
    replayed.advance_to(end).expect("rejeu");
    assert_eq!(replayed.state_hash(), direct.state_hash());

    // Annulation : égale à l'exécution sans l'événement ; l'identifiant n'est pas réutilisé.
    let creation = w.event_log().iter().next().expect("événement").id;
    w.cancel(creation).expect("annulation");
    assert_eq!(w.regions().len(), 1);
    assert_eq!(w.state_hash(), run(&env, 2, false).state_hash());
    assert_eq!(w.next_region_id(), 2);
    let empty = save_and_load(&env, &w, "e21-5a-cancelled");
    assert_eq!(empty.next_region_id(), 2);
}

#[test]
fn a_game_without_created_region_writes_no_counter() {
    let env = Env::load();
    let w = env.world(2);
    let file = w.to_game(&meta_game()).expect("partie");
    assert_eq!(file.header.next_region_id, None);
}

#[test]
fn ca_200_a_jump_announces_the_lost_system() {
    let env = Env::load();
    let mut w = run(&env, 2, true);
    let target = te() + 30.0 * DAY_S;
    let refused = w.jump_to(&env.root, &env.ds, target).unwrap_err();
    assert!(
        matches!(refused, WorldError::JumpDropsChanges { loss, .. } if loss.created_regions == 1),
        "{refused:?}"
    );
    assert_eq!(w.regions().len(), 2);
    let loss = w
        .jump_to_confirmed(&env.root, &env.ds, target)
        .expect("saut");
    assert_eq!(loss.created_regions, 1);
    assert_eq!(w.regions().len(), 1);
    assert_eq!(w.next_region_id(), 2);
}

// ------------------------------------------------------------------------------------------------ cas durs

#[test]
fn a_failed_cancel_rebuilds_the_region_the_live_world_had_dropped() {
    let env = Env::load();
    let mut w = run(&env, 2, true);
    let before = w.state_hash();
    let creation = w.event_log().iter().next().expect("événement").id;
    let stopped = w.cancel_with_progress(creation, &mut |_| ReplaySlice {
        compute_s: 0.0,
        stop: true,
    });
    assert!(
        matches!(stopped, Err(WorldError::ReplayStopped)),
        "{stopped:?}"
    );
    assert_eq!(w.regions().len(), 2);
    assert_eq!(w.state_hash(), before);
    w.advance_to(te() + 1.5 * JULIAN_YEAR_S).expect("avance");
    let mut direct = run(&env, 2, true);
    direct
        .advance_to(te() + 1.5 * JULIAN_YEAR_S)
        .expect("avance");
    assert_eq!(w.state_hash(), direct.state_hash());
}

fn frame() -> FrameState {
    FrameState {
        t_tdb_s: 0.0,
        objects: Vec::new(),
        test_mass_positions: Vec::new(),
        fidelity_by_region: Vec::new(),
    }
}

#[test]
fn an_image_before_the_creation_omits_the_region_without_error() {
    let env = Env::load();
    let mut w = env.world(2);
    w.advance_to(te()).expect("avance");
    let earliest = w.earliest_readable_tdb_s();
    found_ok(&mut w, system("Alpha", 1.0));
    let star = id_of(&w, "Alpha");
    let after = w.earliest_readable_tdb_s();
    assert_eq!(
        after, earliest,
        "la création ne borne pas les lectures d'avant elle"
    );
    let t = te() - 60.0;
    let view = w.publication_view().expect("vue");
    for (label, result) in [
        ("monde", {
            let mut f = frame();
            w.publish_reporting(t, &mut f).map(|o| (o, f))
        }),
        ("vue", {
            let mut f = frame();
            view.publish_reporting(t, &mut f).map(|o| (o, f))
        }),
    ] {
        let (omitted, f) = result.unwrap_or_else(|e| panic!("{label} : {e:?}"));
        assert!(omitted.is_empty(), "{label} : {omitted:?}");
        assert!(f.objects.iter().all(|o| o.id != star), "{label}");
        assert_eq!(f.fidelity_by_region.len(), 1, "{label}");
    }
    assert!(w.state_at(star, t).is_none());
    let mut f = frame();
    w.publish(te(), &mut f).expect("image");
    assert_eq!(f.fidelity_by_region.len(), 2);
    assert!(f.objects.iter().any(|o| o.id == star));
}

#[test]
fn the_primary_of_a_created_region_is_removed_only_with_another_body_left() {
    let env = Env::load();
    let mut w = env.world(2);
    found_ok(&mut w, system("Alpha", 1.0));
    let star = id_of(&w, "Alpha");
    let before = w.state_hash();
    let lone = w
        .submit(kind("remove-body"), te(), json!({ "object": star.0 }))
        .expect("saisie");
    w.advance_to(te()).expect("avance");
    assert!(
        matches!(w.event_status(lone), Some(EventStatus::Skipped(_))),
        "jamais de région vide"
    );
    assert_eq!(w.state_hash(), before);

    let p = planet_of(&w, 1, "Beta", 1.0);
    create(&mut w, p);
    let t = w.time_tdb_s() + DAY_S;
    w.advance_to(t).expect("avance");
    apply_at(&mut w, t, "remove-body", json!({ "object": star.0 }));
    assert_eq!(w.regions()[1].primary, None);
    let end = t + 30.0 * DAY_S;
    w.advance_to(end).expect("avance");
    let direct = w.state_hash();
    assert_eq!(
        save_and_load(&env, &w, "e21-5a-noprimary").state_hash(),
        direct
    );
    w.rewind_to(te() + 100.0).expect("retour");
    w.advance_to(end).expect("rejeu");
    assert_eq!(w.state_hash(), direct);
}

#[test]
fn a_creation_in_the_past_rebuilds_with_the_region() {
    let env = Env::load();
    let mut w = env.world(2);
    w.advance_to(te() + JULIAN_YEAR_S).expect("avance");
    w.submit(kind("create-system"), te(), system("Alpha", 1.0))
        .expect("saisie rétroactive");
    assert_eq!(w.regions().len(), 2);
    let mut direct = env.world(2);
    direct.advance_to(te()).expect("avance");
    found_ok(&mut direct, system("Alpha", 1.0));
    direct.advance_to(te() + JULIAN_YEAR_S).expect("avance");
    assert_eq!(w.state_hash(), direct.state_hash());
}

/// Les identifiants suivent l'ordre de saisie, l'application celui des dates : la région la plus ancienne peut porter le
/// plus grand identifiant.
#[test]
fn regions_created_out_of_order_stay_sorted_through_rewind_and_save() {
    let env = Env::load();
    let mut w = env.world(2);
    let west = with(
        system("Tardive", 1.0),
        json!({ "longitude_rad": std::f64::consts::PI }),
    );
    w.submit(kind("create-system"), te() + 10.0 * DAY_S, west)
        .expect("saisie tardive");
    w.submit(kind("create-system"), te(), system("Précoce", 1.0))
        .expect("saisie précoce");
    w.advance_to(te()).expect("avance");
    assert_eq!(
        w.regions().iter().map(|r| r.id.0).collect::<Vec<_>>(),
        [0, 2]
    );
    w.advance_to(te() + 20.0 * DAY_S).expect("avance");
    assert_eq!(
        w.regions().iter().map(|r| r.id.0).collect::<Vec<_>>(),
        [0, 1, 2]
    );
    let direct = w.state_hash();
    assert_eq!(save_and_load(&env, &w, "e21-5a-order").state_hash(), direct);
    w.rewind_to(te() + 5.0 * DAY_S).expect("retour");
    assert_eq!(w.regions().len(), 2);
    w.advance_to(te() + 20.0 * DAY_S).expect("rejeu");
    assert_eq!(w.state_hash(), direct);
}

/// Un `RegionId` importé est borné comme les autres identifiants : sinon la partie enregistrée ne se recharge plus.
#[test]
fn an_imported_region_identifier_is_bounded() {
    let env = Env::load();
    let w = run(&env, 2, true);
    let (scenario, _) = through_file(&w, te() + JULIAN_YEAR_S, "e21-5a-region-bound");
    let import_with = |region: u32| {
        let mut s = scenario.clone();
        // La création et les corps qui visent la région 1.
        for e in s.events.iter_mut() {
            if e.payload["region"] == json!(1) {
                e.payload["region"] = json!(region);
            }
        }
        World::from_scenario(
            registries(),
            &env.build(2, SnapshotPolicy::default()),
            &s,
            &mut |_| {},
        )
    };
    for region in [u32::MAX, u32::MAX - 1, 1 << 31] {
        let refused = import_with(region).map(|_| ());
        assert!(
            matches!(
                refused,
                Err(WorldError::Scenario(ImportError::LimitExceeded {
                    what: "region-id",
                    ..
                }))
            ),
            "{region} : {refused:?}"
        );
    }
    // Le plus grand identifiant admis : la partie se recharge, et aucun identifiant au-delà n'est attribué.
    let (mut last, _) = import_with((1 << 31) - 1).expect("borne admise");
    last.advance_to(te()).expect("avance");
    assert_eq!(
        save_and_load(&env, &last, "e21-5a-last-region")
            .regions()
            .len(),
        2
    );
    let next = with(system("Suivante", 1.0), json!({ "longitude_rad": 2.0 }));
    let refused = last.submit(kind("create-system"), te(), next);
    assert!(refused.is_err(), "{refused:?}");
}

/// Le minimum que l'aperçu affiche se ressaisit tel quel, à toute masse (pas de 0,01 M☉).
#[test]
fn ca_199_the_shown_minimum_distance_is_always_accepted() {
    let env = Env::load();
    let mut w = env.world(1);
    w.advance_to(te()).expect("avance");
    let refused: Vec<String> = with_ctx(&w, |ctx| {
        (1..=50_000_u32)
            .flat_map(|k| {
                let solar = f64::from(k) * 0.01;
                let kg = solar * MSUN / G;
                [(Some(solar), None), (None, Some(kg))]
            })
            .filter_map(|(mass_solar, mass_kg)| {
                let mut input: NewSystem =
                    serde_json::from_value(json!({ "name": "A" })).expect("saisie");
                (input.mass_solar, input.mass_kg) = (mass_solar, mass_kg);
                let shown = evaluate_new_system(&input, ctx).expect("aperçu");
                input.distance_m = Some(shown.minimum_distance_m);
                evaluate_new_system(&input, ctx)
                    .err()
                    .map(|_| format!("{mass_solar:?} {mass_kg:?}"))
            })
            .collect()
    });
    assert!(
        refused.is_empty(),
        "{} refus, dont {:?}",
        refused.len(),
        &refused[..refused.len().min(3)]
    );
}

/// Direction écliptique J2000 (obliquité 84 381,448″, `constantes.md`) vers l'ICRF : `x = cos β cos λ`,
/// `y = cos β sin λ cos ε − sin β sin ε`, `z = cos β sin λ sin ε + sin β cos ε`.
#[test]
fn ca_199_the_system_is_placed_in_the_ecliptic_j2000_direction() {
    // ε = 23,439 291 111…°.
    const COS_E: f64 = 0.917_482_062_069_181_8;
    const SIN_E: f64 = 0.397_777_155_931_913_7;
    let h = 3.0_f64.sqrt() / 2.0;
    let env = Env::load();
    for (lon_deg, lat_deg, expected) in [
        (0.0, 0.0, [1.0, 0.0, 0.0]),
        (90.0, 0.0, [0.0, COS_E, SIN_E]),
        (0.0, 90.0, [0.0, -SIN_E, COS_E]),
        // cos β = 1/2, sin β = √3/2, cos λ = √3/2, sin λ = 1/2.
        (
            30.0,
            60.0,
            [0.5 * h, 0.25 * COS_E - h * SIN_E, 0.25 * SIN_E + h * COS_E],
        ),
    ] {
        let mut w = env.world(1);
        found_ok(
            &mut w,
            with(
                system("A", 1.0),
                json!({ "longitude_rad": lon_deg * DEG, "latitude_rad": lat_deg * DEG }),
            ),
        );
        let origin = |k: usize| w.regions()[k].origin;
        let measured = UniversePos::delta_m(origin(0), origin(1))
            .normalize()
            .to_array();
        for k in 0..3 {
            assert!(
                (measured[k] - expected[k]).abs() <= 1.0e-12,
                "({lon_deg}, {lat_deg}) : {measured:?} au lieu de {expected:?}"
            );
        }
    }
}
