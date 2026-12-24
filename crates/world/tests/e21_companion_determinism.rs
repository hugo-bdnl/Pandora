//! T19 (e) (evenements-corps-massifs.md § 10.2, D165) : déterminisme de la règle de l'étoile compagne sur la scène du
//! produit (lunes réelles) avec une planète et une étoile à 2 au. L'étoile à 45° dissout le système de Jupiter (et en
//! délie les lunes) au cours de l'année : plafonds `dt_in` / `R_PB` et règle nouvelle agissent ensemble. Le § 10.2
//! demande 200 masses-tests ; le chargeur exige le jeu entier, donc les 10^4 du produit.

mod e21_common;
mod p8b_common;

use std::sync::Arc;

use e21_common::*;
use p8b_common::Env;
use pandora_data::testmasses::{TestMassSet, load_index_of};
use pandora_events::{EventEnvelope, EventOrigin};
use pandora_sim::constants::{DAY_S, JULIAN_YEAR_S};
use pandora_sim::to_hex;
use pandora_world::World;

/// Planète (1 M⊕, 2,5 au, e = 0,4) et étoile de 1 M☉ à 2 au (anomalie moyenne 45°), créées à `te()`, sur le monde du
/// produit complet (10^4 masses-tests).
fn scene(env: &Env, threads: usize) -> World {
    let mut w = env.world(threads);
    let sun = id_of(&w, "Sun");
    let orbit = |a_au: f64, e: f64, m_deg: f64| {
        orbital(sun, "ecliptic_j2000", elements(a_au * AU, e, 0.0, m_deg))
    };
    create(
        &mut w,
        planet("Sonde", MEARTH_KG, 0.0, 0.0, orbit(2.5, 0.4, 0.0)),
    );
    create(&mut w, star("Voisine", 1.0, orbit(2.0, 0.0, 45.0)));
    w
}

fn end() -> f64 {
    te() + JULIAN_YEAR_S
}

fn advance_in_slices(w: &mut World, slice_s: f64) {
    let mut t = w.time_tdb_s();
    while t < end() {
        t = (t + slice_s).min(end());
        w.advance_to(t).expect("avance");
    }
}

fn simulation_events(w: &World, kind: &str) -> Vec<EventEnvelope> {
    w.event_log()
        .iter()
        .filter(|e| e.origin == EventOrigin::Simulation && e.kind.0 == kind)
        .cloned()
        .collect()
}

fn hash(w: &World) -> String {
    to_hex(w.state_hash())
}

#[test]
fn t19_e_same_hash_for_every_fragment_count_slicing_and_replay_with_dissolved_moons() {
    let mut env = Env::load();
    let index = load_index_of(&env.root, &env.ds.sources, TestMassSet::Full)
        .expect("jeu complet data/testmasses/full/ requis");
    env.index = Arc::new(index);

    let mut reference = scene(&env, 1);
    advance_in_slices(&mut reference, 8.0 * DAY_S);
    let expected = hash(&reference);
    let impacts = simulation_events(&reference, "impact");
    let dissolved = simulation_events(&reference, "dissolve-subsystem");
    println!(
        "T19e référence {expected} ; impacts {} ; dissolutions {}",
        impacts.len(),
        dissolved.len()
    );
    assert!(
        !impacts.is_empty(),
        "aucun impact : le rejeu ne prouve rien"
    );
    assert!(!dissolved.is_empty(), "aucun système dissous");
    assert!(reference.time_tdb_s() >= end(), "un an");

    for threads in [2, 3, 6] {
        let mut w = scene(&env, threads);
        advance_in_slices(&mut w, 8.0 * DAY_S);
        assert_eq!(hash(&w), expected, "{threads} fils");
    }
    for slice_s in [3600.0, JULIAN_YEAR_S] {
        let mut w = scene(&env, 6);
        advance_in_slices(&mut w, slice_s);
        assert_eq!(hash(&w), expected, "tranches de {slice_s} s");
    }
    // Retour avant la première dissolution, puis rejeu à travers elle et les impacts qui la suivent.
    let back = dissolved[0].epoch_tdb_s - DAY_S;
    reference.rewind_to(back).expect("retour arrière");
    assert!(simulation_events(&reference, "dissolve-subsystem").is_empty());
    assert!(simulation_events(&reference, "impact").len() < impacts.len());
    advance_in_slices(&mut reference, 8.0 * DAY_S);
    assert_eq!(hash(&reference), expected, "rejeu");
}
