//! Lot 1e d'E1.2 : vue de publication (ADR-0028) avec les membres de sous-systèmes ; CA-96 (B0-7) rejoué au produit.
//!
//! | Test | Contrôle |
//! |---|---|
//! | `a_published_member_is_the_barycentre_plus_the_system_offset` | position publiée d'un membre = `r_B + rho`, une addition par composante, bits de la lecture par objet |
//! | `the_view_after_a_member_event_matches_the_per_object_reads` | vue prise après un événement sur un membre : mêmes bits que le monde et que les lectures par objet |
//! | `ca96_a_snapshot_place_fits_the_cap` | CA-96 : taille d'une place de snapshot (26 corps, 10⁴ masses-tests), 81 places <= 512 Mio |
//! | `ca96_view_publish_median_with_26_bodies` | CA-96 (mesure `#[ignore]`, release, NON OFFICIELLE) : `PublishView::publish` en boucle serrée, médiane <= 0,45 ms |
//!
//! Mesures : `cargo nextest run -p pandora-world --release --locked --run-ignored ignored-only -E 'binary(/e12_1e_publish_members/)'
//! --no-capture`, et `d93_host_presenter` (`d93_publish_state.rs`) pour le fil de rendu complet.

mod e12_1d_common;

use std::time::Instant;

use e12_1d_common::region::{concrete_region, product_region_build};
use e12_1d_common::{IO, JUPITER, T0_TDB_S, hash_hex, product_world};
use pandora_events::EventKind;
use pandora_model::ObjectId;
use pandora_sim::Integrator;
use pandora_sim::constants::DAY_S;
use pandora_world::region::RegionPropagator;
use pandora_world::{FrameState, World};
use serde_json::json;

const EUROPA_ID: ObjectId = ObjectId(15);

fn t(days: f64) -> f64 {
    T0_TDB_S + days * DAY_S
}

fn empty_frame() -> FrameState {
    FrameState {
        t_tdb_s: 0.0,
        objects: Vec::new(),
        test_mass_positions: Vec::new(),
        fidelity_by_region: Vec::new(),
    }
}

#[test]
fn a_published_member_is_the_barycentre_plus_the_system_offset() {
    let build = product_region_build();
    let mut region = concrete_region(&build);
    region.advance_to(t(3.0)).expect("avance");
    region.exact_states_at(t(3.0)).expect("coupe exacte");
    let view = region.read_view().expect("vue de la région");
    let bodies = region.massive().state().bodies;
    let mut checked = 0;
    let systems = build.systems.as_ref().expect("sous-systèmes du produit");
    for (sys, system_build) in region.subsystem_integrators().iter().zip(&systems.systems) {
        let def = &systems.context.defs[system_build.system];
        let b = &bodies[sys.barycentre()];
        let (rho, drho) = sys.current_state();
        // Membres dans l'ordre du système : la planète, puis les lunes du jeu de données.
        let ids: Vec<ObjectId> = std::iter::once(def.planet)
            .chain(def.members.iter().copied())
            .collect();
        assert_eq!(ids.len(), sys.members());
        for (m, id) in ids.iter().enumerate() {
            let expected_position: [f64; 3] = std::array::from_fn(|c| b.position_m[c] + rho[m][c]);
            let expected_velocity: [f64; 3] =
                std::array::from_fn(|c| b.velocity_m_per_s[c] + drho[m][c]);
            let local = build
                .bodies
                .iter()
                .position(|body| body.id == *id)
                .expect("membre de la région");
            let read = region.state(local, t(3.0)).expect("lecture du membre");
            assert_eq!(read.position_m, expected_position, "{id:?} position");
            assert_eq!(read.velocity_m_per_s, expected_velocity, "{id:?} vitesse");
            let published = view.state(local, t(3.0)).expect("lecture de la vue");
            assert_eq!(published, read, "la vue lit les mêmes bits que la région");
            checked += 1;
        }
    }
    // 5 systèmes : Jupiter (5 membres), Saturne (2), Uranus (6), Neptune (2), Pluton (2) = 17 membres, dont 12 lunes.
    assert_eq!(checked, 17, "membres lus");
}

#[test]
fn the_view_after_a_member_event_matches_the_per_object_reads() {
    let mut world = product_world(true, false, 1);
    world.advance_to(t(5.0)).expect("avance");
    let io = world.local_state_of(IO, t(5.0)).expect("Io");
    let velocity: Vec<f64> = io.velocity_m_per_s.iter().map(|c| c * 1.02).collect();
    world
        .submit(
            EventKind("modify-body".to_owned()),
            t(5.0),
            json!({ "object": IO.0, "state": { "position_m": io.position_m, "velocity_m_per_s": velocity } }),
        )
        .expect("événement");
    let gm = world.objects().get(EUROPA_ID).expect("Europe").properties
        [&pandora_model::PropertyKey::new("gm")]
        .value_si;
    world
        .submit(
            EventKind("modify-body".to_owned()),
            t(6.0),
            json!({ "object": EUROPA_ID.0, "properties": [{ "key": "gm", "value_si": 3.0 * gm, "unit": "M3PerS2" }] }),
        )
        .expect("événement");
    world.advance_to(t(8.0)).expect("avance");
    let view = world.publication_view().expect("vue");
    let at = t(7.5);
    let mut from_world = empty_frame();
    let mut from_view = empty_frame();
    world
        .publish(at, &mut from_world)
        .expect("publication du monde");
    view.publish(at, &mut from_view)
        .expect("publication de la vue");
    assert_eq!(from_world.objects.len(), 26);
    for (a, b) in from_world.objects.iter().zip(&from_view.objects) {
        assert_eq!(a.id, b.id);
        assert_eq!(a.position, b.position, "{:?}", a.id);
        let per_object = world.state_at(a.id, at).expect("état");
        assert_eq!(a.position, per_object.position, "{:?}", a.id);
    }
    // Les lunes ont bien bougé de leur place d'avant l'événement : le monde ne publie pas l'état d'un système périmé.
    let io_published = from_view
        .objects
        .iter()
        .find(|o| o.id == IO)
        .expect("Io publiée");
    let jupiter_published = from_view
        .objects
        .iter()
        .find(|o| o.id == JUPITER)
        .expect("Jupiter publiée");
    let d = pandora_coords::UniversePos::delta_m(jupiter_published.position, io_published.position)
        .length();
    assert!((3.0e8..6.0e8).contains(&d), "distance Io-Jupiter {d} m");
}

/// CA-96 : taille d'une place de snapshot du produit (26 corps, sous-systèmes, 10⁴ masses-tests) et plafond d'ADR-0015.
#[test]
fn ca96_a_snapshot_place_fits_the_cap() {
    const PLACES: usize = 81;
    const CAP_BYTES: usize = 512 * 1024 * 1024;
    let mut world = product_world(true, true, 1);
    let at_anchor = world.snapshot_stats();
    assert_eq!(at_anchor.count_by_class[0], 1, "l'ancre seule au départ");
    // Une place « événement » : un événement sur un membre (GM d'Io) à +10 j, puis l'avance de 0,3 an.
    let gm = world.objects().get(IO).expect("Io").properties
        [&pandora_model::PropertyKey::new("gm")]
        .value_si;
    world
        .submit(
            EventKind("modify-body".to_owned()),
            t(10.0),
            json!({ "object": IO.0, "properties": [{ "key": "gm", "value_si": 1.1 * gm, "unit": "M3PerS2" }] }),
        )
        .expect("événement");
    world.advance_to(t(0.3 * 365.25)).expect("avance de 0,3 an");
    let stats = world.snapshot_stats();
    assert!(stats.count_by_class[1] >= 1, "une place d'événement");
    let place = at_anchor.bytes;
    let event_place = stats.bytes - at_anchor.bytes;
    let distinct: usize = stats.count_by_class.iter().sum();
    println!(
        "CA96 place de snapshot (ancre, 26 corps, 10 000 masses-tests) : {place} octets ({:.2} Mio) ; place d'événement : {event_place} octets ({:.2} Mio) ; {PLACES} places d'ancre : {:.1} Mio (plafond {} Mio) ; après 0,3 an : {} octets pour {:?} places",
        place as f64 / 1_048_576.0,
        event_place as f64 / 1_048_576.0,
        (place * PLACES) as f64 / 1_048_576.0,
        CAP_BYTES / 1_048_576,
        stats.bytes,
        stats.count_by_class
    );
    assert!(
        place * PLACES <= CAP_BYTES,
        "81 places : {} octets",
        place * PLACES
    );
    // Une place d'événement ne dépasse pas celle de l'ancre de plus de 10 % (les parties partagées ne sont comptées qu'une fois).
    assert!(
        event_place * 10 <= place * 11,
        "place d'événement {event_place} octets contre l'ancre {place}"
    );
    assert!(stats.bytes <= CAP_BYTES && distinct >= 2);
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

/// CA-96 : projection de `latest_into` = `PublishView::publish` en boucle serrée, 26 corps lus et 10⁴ masses-tests. NON OFFICIELLE
/// (machine non au repos, une campagne PC au repos suit). Seuil : 0,45 ms en médiane (ADR-0028, ADR-0029 § 7).
#[test]
#[ignore = "mesure : profil release, voir l'en-tête"]
fn ca96_view_publish_median_with_26_bodies() {
    let mut world = product_world(true, true, 1);
    world.advance_to(t(40.0)).expect("avance");
    let view = world.publication_view().expect("vue");
    let at = t(30.0);
    let mut frame = empty_frame();
    let mut samples = Vec::new();
    for round in 0..620 {
        let started = Instant::now();
        view.publish(at, &mut frame).expect("publication");
        if round >= 20 {
            samples.push(started.elapsed().as_secs_f64() * 1e3);
        }
    }
    let median_ms = median(samples.clone());
    samples.sort_by(f64::total_cmp);
    let p99 = samples[samples.len() * 99 / 100];
    println!(
        "CA96 (NON OFFICIELLE) objets={} masses_tests={} publish médiane={median_ms:.3} ms p99={p99:.3} ms min={:.3} ms (seuil 0,45 ms)",
        frame.objects.len(),
        frame.test_mass_positions.len(),
        samples[0]
    );
    let _ = (hash_hex(&world), ObjectId(0));
    assert!(median_ms <= 0.45, "médiane {median_ms} ms");
}

#[allow(dead_code)]
fn unused(_: &World) {}
