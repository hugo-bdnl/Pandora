//! Lot A5a d'E2.2a : les visiteurs gardent leurs bits à travers la sauvegarde, le scénario, le retour arrière,
//! l'annulation et l'avance longue ; force selon le Soleil ; impact à énergie inconnue (CA-249, CA-250 ; TX-62, TX-63).

mod e22a_visitors_common;
mod p8b_common;

use e22a_visitors_common::*;
use p8b_common::*;
use pandora_data::visitors::FIRST_VISITOR_OBJECT_ID;
use pandora_model::ObjectId;
use pandora_sim::constants::{DAY_S, JULIAN_YEAR_S};
use pandora_world::{EventStatus, LONG_ADVANCE_KIND, World};
use serde_json::json;

const OUMUAMUA: ObjectId = ObjectId(FIRST_VISITOR_OBJECT_ID);
/// Au-dessous : masse-test ; au-dessus : corps massif.
const LIGHT_KG: f64 = 1.0e9;
const HEAVY_KG: f64 = 2.0e20;

/// Le monde avec les trois réels et un inventé de chaque sorte, après 100 jours.
fn busy(env: &Env, threads: usize) -> World {
    let mut w = env.world(threads);
    spawn(&mut w, LINE, LIGHT_KG);
    let heavy = Line {
        longitude_deg: 250.0,
        q_au: 8.0,
        ..LINE
    };
    spawn(&mut w, heavy, HEAVY_KG);
    run(&mut w, t0() + 100.0 * DAY_S);
    w
}

fn everything(w: &World) -> Vec<(ObjectId, [u64; 6])> {
    all_bits(w, &[])
}

#[test]
fn a_saved_game_continues_like_the_uninterrupted_one() {
    let env = env();
    let mut w = busy(&env, 4);
    let mut loaded = reload(&env, &mut w, 1);
    assert_eq!(loaded.real_visitors().len(), 3);
    assert_eq!(loaded.non_gravity_scale(OUMUAMUA), Some(1.0));
    assert_eq!(loaded.state_hash(), w.state_hash());
    assert_eq!(everything(&loaded), everything(&w));
    let later = t0() + 900.0 * DAY_S;
    run(&mut w, later);
    run(&mut loaded, later);
    assert_eq!(
        loaded.state_hash(),
        w.state_hash(),
        "après rechargement, 4 fils puis 1"
    );
    assert_eq!(everything(&loaded), everything(&w));
    let again = reload(&env, &mut loaded, 4);
    assert_eq!(everything(&again), everything(&w));
}

/// La solution de 3I est temporaire : une partie d'avant son remplacement se charge, avec un avertissement.
#[test]
fn a_changed_visitor_file_is_reported_when_a_game_that_has_them_is_loaded() {
    let mut env = env();
    let w = env.world(4);
    let file = w.to_game(&game_meta()).expect("partie");
    let mut set = env.ds.visitors.as_deref().expect("visiteurs").clone();
    set.digest.sha256[0] ^= 1;
    env.ds.visitors = Some(std::sync::Arc::new(set));
    let build = env.build(4, pandora_world::snapshots::SnapshotPolicy::default());
    let (loaded, warnings) =
        World::from_game(registries(), &build, &file, &[]).expect("chargement");
    assert!(
        matches!(&warnings[..], [pandora_scenario::ImportWarning::DataDigestMismatch { path }]
            if path == pandora_data::visitors::VISITORS_PATH),
        "{warnings:?}"
    );
    assert_eq!(everything(&loaded), everything(&w));
}

#[test]
fn tx62_a_game_saved_before_the_visitors_has_none_and_keeps_its_bits() {
    let (old, new) = (Env::load(), env());
    let mut w = old.world(4);
    run(&mut w, t0() + 100.0 * DAY_S);
    let mut loaded = reload(&new, &mut w, 4);
    assert!(loaded.real_visitors().is_empty(), "absents de cette partie");
    assert_eq!(loaded.state_hash(), w.state_hash());
    let later = t0() + 400.0 * DAY_S;
    run(&mut w, later);
    run(&mut loaded, later);
    assert_eq!(everything(&loaded), everything(&w));

    let (scenario, _) = through_file(&w, later, "visiteurs-ancien");
    let (imported, _) = import(&new, &scenario, 4);
    assert!(imported.real_visitors().is_empty());
}

#[test]
fn a_scenario_keeps_its_visitors() {
    let env = env();
    let w = busy(&env, 4);
    let (scenario, warnings) = through_file(&w, w.time_tdb_s(), "visiteurs");
    assert!(warnings.is_empty(), "{warnings:?}");
    let (mut imported, warnings) = import(&env, &scenario, 1);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(imported.real_visitors().len(), 3);
    run(&mut imported, w.time_tdb_s());
    assert_eq!(imported.state_hash(), w.state_hash());
    assert_eq!(everything(&imported), everything(&w));
}

#[test]
fn rewinding_and_replaying_gives_the_same_visitors() {
    let env = env();
    let mut w = busy(&env, 4);
    let end = t0() + 2_000.0 * DAY_S;
    run(&mut w, end);
    let (hash, states) = (w.state_hash(), everything(&w));
    for back in [1_500.0, 100.5, 3.0, 0.0] {
        w.rewind_to(t0() + back * DAY_S).expect("retour");
        assert_eq!(w.real_visitors().len(), 3);
        run(&mut w, end);
        assert_eq!(w.state_hash(), hash, "depuis {back} j");
        assert_eq!(everything(&w), states);
    }
}

#[test]
fn removing_a_real_visitor_then_cancelling_restores_it() {
    let env = env();
    let (mut w, mut plain) = (env.world(4), env.world(4));
    run(&mut w, t0() + 50.0 * DAY_S);
    let remove = w
        .submit(
            kind("remove-body"),
            w.time_tdb_s(),
            json!({ "object": OUMUAMUA.0 }),
        )
        .expect("saisie");
    run(&mut w, t0() + 200.0 * DAY_S);
    assert_eq!(w.real_visitors().len(), 2);
    assert_eq!(reload(&env, &mut w, 4).real_visitors().len(), 2);
    w.cancel(remove).expect("annulation");
    run(&mut plain, w.time_tdb_s());
    assert_eq!(w.real_visitors().len(), 3);
    assert_eq!(everything(&w), everything(&plain));
}

#[test]
fn a_long_advance_follows_the_visitors_and_can_be_saved_and_undone() {
    let env = env();
    let mut w = busy(&env, 4);
    let start = w.time_tdb_s();
    let (hash, states) = (w.state_hash(), everything(&w));
    let until = start + 120.0 * JULIAN_YEAR_S;
    let long = w
        .submit(
            kind(LONG_ADVANCE_KIND),
            start,
            json!({ "until_tdb_s": until, "follow_moons": false }),
        )
        .expect("saisie");
    let middle = start + 60.0 * JULIAN_YEAR_S;
    run(&mut w, middle);
    assert_eq!(w.event_status(long), Some(EventStatus::Applied));
    assert_eq!(w.real_visitors().len(), 3);
    for id in w.real_visitors() {
        assert!(w.local_state_of(id, middle).is_some(), "jamais en suspens");
        assert_eq!(w.non_gravity_scale(id), Some(1.0));
    }
    run(&mut w, until);
    let end = (w.state_hash(), everything(&w));
    let later = until + 2.0 * JULIAN_YEAR_S;
    let mut after = reload(&env, &mut w, 1);
    assert_eq!(after.real_visitors().len(), 3);
    // Le hachage juste après relecture n'est pas comparé : après une avance longue, les lunes intégrées restent en avance
    // d'une durée qui dépend de l'historique, avec ou sans visiteur (constaté avec un astéroïde créé seul).
    assert_eq!(everything(&after), everything(&w));
    let (scenario, _) = through_file(&w, until, "visiteurs-longs");
    let (mut imported, _) = import(&env, &scenario, 4);
    run(&mut imported, until);
    assert_eq!(imported.state_hash(), w.state_hash(), "rejeu du scénario");
    let mut twin = reload(&env, &mut w, 4);
    run(&mut twin, later);
    run(&mut after, later);
    run(&mut w, later);
    assert_eq!(everything(&twin), everything(&after));
    assert_eq!(
        everything(&w),
        everything(&after),
        "deux ans après la relecture"
    );
    assert_eq!(after.state_hash(), w.state_hash());

    // Pas de retour à l'intérieur d'une avance longue ; revenir au départ l'efface (CA-222).
    assert!(w.rewind_to(middle).is_err());
    w.rewind_to(start).expect("retour au départ");
    assert_eq!(w.state_hash(), hash);
    assert_eq!(everything(&w), states);
    w.submit(
        kind(LONG_ADVANCE_KIND),
        start,
        json!({ "until_tdb_s": until, "follow_moons": false }),
    )
    .expect("saisie");
    run(&mut w, until);
    let again = everything(&w);
    assert_eq!(again.len(), states.len());
    assert_eq!(again, end.1, "les {} objets aux mêmes bits", again.len());
    w.rewind_to(start).expect("retour au départ");
    assert_eq!(w.state_hash(), hash);
}

#[test]
fn the_force_follows_the_luminosity_of_the_sun_and_stops_without_it() {
    let env = env();
    let mut w = env.world(4);
    let gm = w.objects().get(ObjectId(SUN)).unwrap().properties
        [&pandora_model::PropertyKey::new("gm")]
        .value_si;
    let mass = gm / pandora_sim::constants::GRAVITATIONAL_CONSTANT_M3_PER_KG_S2;
    run(&mut w, t0() + 10.0 * DAY_S);
    w.submit(
        kind("modify-body"),
        w.time_tdb_s(),
        json!({ "object": SUN, "properties": [{ "key": "mass", "value_si": 2.0 * mass, "unit": "Kg" }] }),
    )
    .expect("saisie");
    run(&mut w, t0() + 40.0 * DAY_S);
    let luminosity = w.objects().get(ObjectId(SUN)).unwrap().properties
        [&pandora_model::PropertyKey::new("luminosity")]
        .value_si;
    let want = luminosity / pandora_model::emission::LUMINOSITY_SUN_NOMINAL_W;
    assert!(want > 2.0, "{want}");
    assert_eq!(w.non_gravity_scale(OUMUAMUA), Some(want));
    let mut loaded = reload(&env, &mut w, 4);
    assert_eq!(loaded.non_gravity_scale(OUMUAMUA), Some(want));
    run(&mut w, t0() + 300.0 * DAY_S);
    run(&mut loaded, t0() + 300.0 * DAY_S);
    assert_eq!(everything(&loaded), everything(&w));
    let end = everything(&w);
    w.rewind_to(t0()).expect("retour");
    assert_eq!(w.non_gravity_scale(OUMUAMUA), Some(1.0));
    run(&mut w, t0() + 300.0 * DAY_S);
    assert_eq!(everything(&w), end);

    let remove = w
        .submit(
            kind("remove-body"),
            w.time_tdb_s(),
            json!({ "object": SUN }),
        )
        .expect("saisie");
    run(&mut w, t0() + 340.0 * DAY_S);
    assert_eq!(w.event_status(remove), Some(EventStatus::Applied));
    assert_eq!(
        w.non_gravity_scale(OUMUAMUA),
        Some(0.0),
        "Soleil retiré : aucune force"
    );
    assert_eq!(w.real_visitors().len(), 3);
    let loaded = reload(&env, &mut w, 4);
    assert_eq!(loaded.non_gravity_scale(OUMUAMUA), Some(0.0));
}

#[test]
fn the_force_follows_the_remnant_of_the_sun() {
    let env = env();
    for solar in [10.0, 40.0] {
        let mut w = env.world(4);
        let gm = solar * pandora_sim::constants::GM_SUN_M3_PER_S2;
        w.submit(
            kind("modify-body"),
            w.time_tdb_s(),
            json!({ "object": SUN, "properties": [{ "key": "gm", "value_si": gm, "unit": "M3PerS2" }] }),
        )
        .expect("saisie");
        run(&mut w, t0() + DAY_S);
        let id = w
            .submit(
                kind("supernova"),
                w.time_tdb_s(),
                json!({ "object": SUN, "seed": 5 }),
            )
            .expect("saisie");
        let end = w.time_tdb_s() + 5.0 * DAY_S;
        run(&mut w, end);
        assert_eq!(w.event_status(id), Some(EventStatus::Applied), "{solar}");
        let sun = w.objects().get(ObjectId(SUN)).expect("reste");
        let luminosity = sun.properties[&pandora_model::PropertyKey::new("luminosity")].value_si;
        let want = luminosity / pandora_model::emission::LUMINOSITY_SUN_NOMINAL_W;
        println!("supernova {solar} M : {}, facteur {want:e}", sun.category.0);
        assert_eq!(w.non_gravity_scale(OUMUAMUA), Some(want));
        if sun.category.0 == "black_hole" {
            assert_eq!(want, 0.0);
        }
    }
}

#[test]
fn tx63_an_impact_of_a_real_visitor_has_an_unknown_energy() {
    let env = env();
    let mut w = env.world(2);
    let target = w
        .objects()
        .iter()
        .find(|o| o.horizons_id.as_deref() == Some("399"))
        .expect("Terre")
        .id;
    let earth = w.local_state_of(target, w.time_tdb_s()).unwrap();
    let position: [f64; 3] = [
        earth.position_m[0] + 1.0e8,
        earth.position_m[1],
        earth.position_m[2],
    ];
    let velocity: [f64; 3] = [
        earth.velocity_m_per_s[0] - 3.0e4,
        earth.velocity_m_per_s[1],
        earth.velocity_m_per_s[2],
    ];
    w.submit(
        kind("modify-body"),
        w.time_tdb_s(),
        json!({ "object": OUMUAMUA.0, "state": { "position_m": position, "velocity_m_per_s": velocity } }),
    )
    .expect("saisie");
    let mut warnings = Vec::new();
    for day in 1..=3 {
        let report = w.advance_to(t0() + f64::from(day) * DAY_S).expect("avance");
        warnings.extend(report.reports.into_iter().flat_map(|(_, r)| r.warnings));
    }
    let keys: Vec<String> = warnings.iter().map(|k| format!("{k:?}")).collect();
    println!("avertissements : {keys:?}");
    assert!(
        keys.iter()
            .any(|k| k.contains("impact-visitor-mass-unknown"))
    );
    assert!(!keys.iter().any(|k| k.contains("\"impact-mass-unknown\"")));
}
