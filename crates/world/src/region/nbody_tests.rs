//! Tests internes de `NBodyRegion` qui touchent à des champs privés (lot P5b).

use pandora_model::{DynamicsRole, ObjectId, StateVector};
use pandora_sim::constants::{AU_M, DAY_S, DEFAULT_EPS, GM_SUN_M3_PER_S2};
use pandora_sim::det_math::{cos, sin};
use pandora_sim::{ForceKernel, ForceModel, Ias15, Ias15Config};
use sha2::{Digest, Sha256};

use super::replay::{RESTORE_REPLAY_MAX_PAIR_EVALS, ReplayBudget};
use super::{LOCAL_MASSIVE_THREADS, NBodyRegion, NBodySnapshot, default_step_params};
use crate::region::RegionPropagator;
use crate::world::{RegionBody, RegionBuild};

fn circular(gm_sun: f64, a_m: f64, phase: f64) -> StateVector {
    let v = (gm_sun / a_m).sqrt();
    StateVector {
        position_m: [a_m * cos(phase), a_m * sin(phase), 0.0],
        velocity_m_per_s: [-v * sin(phase), v * cos(phase), 0.0],
    }
}

fn small_build() -> RegionBuild {
    let body = |id: u64, role, state, gm, radius_m| RegionBody {
        id: ObjectId(id),
        role,
        state,
        gm_m3_per_s2: gm,
        radius_m,
    };
    let at_rest = StateVector {
        position_m: [0.0; 3],
        velocity_m_per_s: [0.0; 3],
    };
    RegionBuild {
        non_gravity: Vec::new(),
        flat_planets: Default::default(),
        zonal: None,
        systems: None,
        t0_tdb_s: 0.0,
        grid_epoch_tdb_s: 0.0,
        primary: Some(ObjectId(0)),
        solar_1pn: true,
        test_mass_categories: Vec::new(),
        bodies: vec![
            body(0, DynamicsRole::Massive, at_rest, GM_SUN_M3_PER_S2, 7.0e8),
            body(
                1,
                DynamicsRole::Massive,
                circular(GM_SUN_M3_PER_S2, AU_M, 0.3),
                3.986e14,
                6.4e6,
            ),
            body(
                2,
                DynamicsRole::Massive,
                circular(GM_SUN_M3_PER_S2, 5.2 * AU_M, 2.0),
                1.267e17,
                7.0e7,
            ),
            body(
                3,
                DynamicsRole::TestMass,
                circular(GM_SUN_M3_PER_S2, 2.5 * AU_M, 1.0),
                0.0,
                0.0,
            ),
            body(
                4,
                DynamicsRole::TestMass,
                circular(GM_SUN_M3_PER_S2, 3.0 * AU_M, 4.0),
                0.0,
                0.0,
            ),
        ],
    }
}

fn region() -> NBodyRegion<Ias15> {
    let b = small_build();
    NBodyRegion::new(
        &b,
        Ias15::new(Ias15Config::default()).unwrap(),
        ForceModel {
            kernel: ForceKernel::Pairwise,
            solar_1pn: true,
        },
        default_step_params(0.0, DEFAULT_EPS),
        1,
    )
    .unwrap()
}

fn digest(r: &NBodyRegion<Ias15>) -> [u8; 32] {
    let mut h = Sha256::new();
    r.hash_into(&mut h);
    h.finalize().into()
}

/// Repli de `snapshot` (début de bloc non reprenable) : l'instant du snapshot reste celui de la région (ADR-0022,
/// preuve 10) et restaurer puis rejouer redonne les bits de la suite vécue.
///
/// Le début de bloc devient non reprenable quand les prédicteurs sont réinitialisés dans le bloc courant
/// (`reset_predictors`) ; l'hôte n'y arrive plus par `hard_sync` (qui ré-ancre), d'où l'appel direct.
#[test]
fn the_snapshot_fallback_is_reachable_and_replays_the_same_bits() {
    let mut r = region();
    r.advance_to(10.0 * DAY_S).unwrap();
    r.propagator.reset_predictors();
    let snapshot = r.snapshot();
    let s: &NBodySnapshot<Ias15> = snapshot.as_any().downcast_ref().unwrap();
    // Repli pris : l'état de reprise est au temps validé (fin du bloc de 32 j), pas au début du bloc.
    assert_eq!(s.test_masses.time_tdb_s(), 32.0 * DAY_S);
    assert_eq!(
        s.time_tdb_s,
        10.0 * DAY_S,
        "l'instant du snapshot est celui de la région"
    );
    r.advance_to(100.0 * DAY_S).unwrap();
    let lived = digest(&r);
    // Restaure dans la même région (aucun `check_advance` ne doit échouer) et rejoue.
    r.restore(snapshot.as_ref()).unwrap();
    assert_eq!(r.time_tdb_s(), 10.0 * DAY_S);
    r.advance_to(100.0 * DAY_S).unwrap();
    assert_eq!(digest(&r), lived);
    // Et dans une région neuve, plus ancienne.
    let mut fresh = region();
    fresh.advance_to(3.0 * DAY_S).unwrap();
    fresh.restore(snapshot.as_ref()).unwrap();
    fresh.advance_to(100.0 * DAY_S).unwrap();
    assert_eq!(digest(&fresh), lived);
}

/// Revue U4, point 1 et budget unique : seul un snapshot décodé d'un fichier porte un budget de rejeu pour `restore`,
/// celui du fichier (partagé : les sections d'un même chargement le reçoivent toutes). Un snapshot pris dans ce
/// processus n'en a pas (un retour arrière légitime n'est jamais refusé), et le budget du fichier, une fois épuisé,
/// refuse le rejeu avec `sim-invalid`.
#[test]
fn only_a_decoded_snapshot_carries_a_replay_budget() {
    use pandora_sim::codec::ByteReader;
    use std::sync::Arc;
    let mut r = region();
    r.advance_to(10.0 * DAY_S).unwrap();
    let snapshot = r.snapshot();
    let live: &NBodySnapshot<Ias15> = snapshot.as_any().downcast_ref().unwrap();
    assert!(live.replay_budget.is_none(), "snapshot du processus");
    let mut bytes = Vec::new();
    live.encode_ias15(&mut bytes);
    let decode = |budget: &Arc<ReplayBudget>| {
        NBodySnapshot::<Ias15>::decode_ias15(&mut ByteReader::new(&bytes), budget).unwrap()
    };
    let budget = ReplayBudget::for_file_load();
    assert_eq!(budget.remaining_units(), RESTORE_REPLAY_MAX_PAIR_EVALS);
    let from_file = decode(&budget);
    assert!(Arc::ptr_eq(
        from_file.replay_budget.as_ref().expect("budget du fichier"),
        &budget
    ));
    assert_eq!(from_file.integrator.threads, LOCAL_MASSIVE_THREADS);

    // Le rejeu prélève sur le budget partagé : deux restaurations laissent moins que la première seule.
    let mut fresh = region();
    fresh.restore(&from_file).unwrap();
    let after_one = budget.remaining_units();
    assert!(after_one < RESTORE_REPLAY_MAX_PAIR_EVALS, "rien prélevé");
    let mut fresh = region();
    fresh.restore(&from_file).unwrap();
    assert!(budget.remaining_units() < after_one, "budget non partagé");
    assert!(fresh.replay_budget.is_none(), "budget gardé après restore");

    let tiny = Arc::new(ReplayBudget::new(3));
    let err = region().restore(&decode(&tiny)).unwrap_err();
    assert!(
        format!("{err:?}").contains("budget"),
        "budget épuisé : {err:?}"
    );
    assert_eq!(tiny.remaining_units(), 0, "un refus vide le budget");
    let mut unbounded = decode(&budget);
    unbounded.replay_budget = None;
    let mut fresh = region();
    fresh.restore(&unbounded).unwrap();
    assert_eq!(fresh.time_tdb_s(), 10.0 * DAY_S);
}

/// Revue U4, passe 3 : `push_tidal` cherche l'entrée dans toute la liste (`contains`), et une liste décodée d'un fichier
/// peut compter des millions d'entrées. La recherche est prélevée sur le budget du fichier ; un dépassement, qui n'a pas
/// d'erreur à rendre à cet endroit, vide le budget et refuse le rejeu à son terme.
#[test]
fn a_tidal_search_in_a_huge_list_exhausts_the_replay_budget() {
    use std::sync::Arc;
    let mut r = region();
    assert!(r.replay_budget.is_none());
    r.charge_replay_tidal_search(10_000_000);
    let budget = Arc::new(ReplayBudget::new(1_000));
    r.replay_budget = Some(Arc::clone(&budget));
    r.charge_replay_tidal_search(100);
    assert!(
        budget.check().is_ok(),
        "une petite liste tient dans le budget"
    );
    assert!(
        budget.remaining_units() < 1_000,
        "la recherche est prélevée"
    );
    r.charge_replay_tidal_search(10_000_000);
    assert!(
        budget.check().is_err(),
        "dix millions d'entrées dépassent le budget"
    );
    assert_eq!(budget.remaining_units(), 0);
}
