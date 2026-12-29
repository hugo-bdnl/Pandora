//! Lot 4b (`lunes-et-aplatissement.md` § 4.2 règle 6, § 8) : le résidu `delta_B` d'un système, écrit par le codec analytique version 2,
//! fait l'aller-retour au bit près et est confronté au jeu de données courant à l'instanciation ; la version 1 est refusée.

use std::sync::Arc;

use pandora_model::{ObjectId, StateVector};
use pandora_sim::codec::ByteReader;

use super::{AnalyticSnapshot, decode_snapshot};
use crate::region::codec::decode_snapshot as decode_any;
use crate::region::{
    AnalyticGroup, AnalyticRegion, RebuildContext, RegionPropagator, ReplayBudget,
};
use crate::solar_systems::{SystemsContext, systems_context};

const T0: f64 = 8.2e8;
const GM_SUN: f64 = 1.327_124_400_18e20;

/// Contexte du jeu de données réel, ses constantes de systèmes, et la région analytique Soleil + Jupiter + ses lunes sur des
/// orbites circulaires, avec le résidu `residual` donné au système.
fn scene(residual: f64) -> (Arc<SystemsContext>, Vec<ObjectId>, AnalyticRegion) {
    let root = pandora_data::locate_root(
        Some(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")),
        std::path::Path::new("."),
    )
    .expect("racine des données");
    let ds = pandora_data::load(&root).expect("chargement");
    let ctx = systems_context(&ds).expect("contexte").expect("systèmes");
    let def = ctx
        .defs
        .iter()
        .find(|d| d.member_count() == 5)
        .expect("Jupiter");
    assert!(
        def.residual_gm_m3_per_s2.abs() > 1.0e8,
        "Jupiter porte un résidu"
    );
    let mut ids = vec![ObjectId(0), def.planet];
    ids.extend(def.members.iter().copied());
    let mut gm = vec![GM_SUN, def.mu_planet_effective_m3_per_s2];
    gm.extend(def.member_gm_m3_per_s2.iter().copied());
    let planet = StateVector {
        position_m: [7.78e11, 0.0, 0.0],
        velocity_m_per_s: [0.0, 1.3e4, 0.0],
    };
    let mut states = vec![
        StateVector {
            position_m: [0.0; 3],
            velocity_m_per_s: [0.0; 3],
        },
        planet,
    ];
    for k in 1..def.member_count() {
        let d = 4.0e8 * k as f64;
        let v = ((gm[1] + gm[1 + k]) / d).sqrt();
        states.push(StateVector {
            position_m: [planet.position_m[0] + d, 0.0, 0.0],
            velocity_m_per_s: [0.0, planet.velocity_m_per_s[1] + v, 0.0],
        });
    }
    let moons: Vec<usize> = (2..ids.len()).collect();
    let region = AnalyticRegion::with_groups(
        T0,
        0,
        gm,
        states,
        &[AnalyticGroup {
            planet: 1,
            moons,
            residual_gm_m3_per_s2: residual,
        }],
    )
    .expect("région");
    (ctx, ids, region)
}

fn rebuild(systems: &Arc<SystemsContext>, ids: Vec<ObjectId>) -> RebuildContext {
    RebuildContext {
        shards: 1,
        test_mass_categories: Vec::new(),
        oblate: Arc::default(),
        local_ids: ids,
        debris: std::collections::BTreeSet::new(),
        systems: Some(Arc::clone(systems)),
        flat_planets: Arc::default(),
    }
}

fn encoded(region: &AnalyticRegion) -> Vec<u8> {
    let snapshot = RegionPropagator::snapshot(region);
    let mut bytes = Vec::new();
    snapshot.encode(&mut bytes);
    bytes
}

#[test]
fn a_group_with_a_residual_round_trips_bit_for_bit_and_instantiates() {
    let (systems, ids, _) = scene(0.0);
    let residual = systems
        .defs
        .iter()
        .find(|d| d.member_count() == 5)
        .unwrap()
        .residual_gm_m3_per_s2;
    let (_, _, region) = scene(residual);
    let bytes = encoded(&region);
    let decoded =
        AnalyticSnapshot::decode_from(&mut ByteReader::new(&bytes), false).expect("décodage");
    assert_eq!(
        decoded.0.groups[0].layout.residual_gm_m3_per_s2.to_bits(),
        residual.to_bits()
    );
    assert_eq!(decoded.0, region);
    let snapshot = decode_snapshot(&mut ByteReader::new(&bytes)).expect("décodage");
    snapshot
        .instantiate(&rebuild(&systems, ids))
        .expect("le résidu du fichier est celui des données");
}

#[test]
fn a_falsified_residual_is_refused_at_instantiation() {
    let (systems, ids, _) = scene(0.0);
    let residual = systems
        .defs
        .iter()
        .find(|d| d.member_count() == 5)
        .unwrap()
        .residual_gm_m3_per_s2;
    for falsified in [0.0, residual * 1.000_001, -residual] {
        let (_, _, region) = scene(falsified);
        let bytes = encoded(&region);
        let snapshot = decode_snapshot(&mut ByteReader::new(&bytes)).expect("décodage");
        let refused = snapshot.instantiate(&rebuild(&systems, ids.clone()));
        assert!(refused.is_err(), "résidu {falsified} : refusé");
    }
}

#[test]
fn version_one_of_the_analytic_codec_is_refused_with_a_clear_message() {
    let (_, _, region) = scene(1.0e9);
    let bytes = encoded(&region);
    assert!(matches!(
        decode_any("analytic-region", 1, &bytes, &ReplayBudget::for_file_load()),
        Err(crate::error::WorldError::Save(
            pandora_scenario::save::SaveError::PreBarycentreGm
        ))
    ));
    assert!(decode_any("analytic-region", 2, &bytes, &ReplayBudget::for_file_load()).is_ok());
}
