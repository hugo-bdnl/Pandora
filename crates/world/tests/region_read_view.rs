//! ADR-0028, étape 2 : vues de lecture des régions (`RegionReadView`).
//!
//! | Test | Invariant |
//! |---|---|
//! | `nbody_view_is_bit_identical_to_the_region_and_isolated` | I1/I2 N-corps : `state` et `positions_into` égaux bit à bit (lecture série), vue intacte après événement, avance et retrait |
//! | `nbody_view_parallel_batch_is_bit_identical` | I1 : lecture par lot sur le pool rayon (>= `PARALLEL_MIN_OBJECTS`) |
//! | `analytic_view_is_bit_identical_and_isolated` | I1/I2 région analytique |
//! | `frozen_view_is_bit_identical_and_isolated` | I1/I2 région figée |
//! | `regions_without_a_view_keep_the_default` | `read_view()` vaut `None` par défaut (doublures de test) |
//! | `views_are_send_and_sync` | I4 |

use std::sync::Arc;

use pandora_events::Change;
use pandora_model::{DynamicsRole, ObjectId, StateVector};
use pandora_sim::constants::{AU_M, DAY_S, DEFAULT_EPS, GM_SUN_M3_PER_S2};
use pandora_sim::det_math::{cos, sin};
use pandora_sim::{ForceKernel, ForceModel, Ias15, Ias15Config, Integrator};
use pandora_world::region::nbody::default_step_params;
use pandora_world::region::{
    AnalyticRegion, FrozenRegion, NBodyRegion, RegionPropagator, RegionReadView,
};
use pandora_world::world::{RegionBody, RegionBuild};

fn circular(a_m: f64, phase: f64) -> StateVector {
    let v = (GM_SUN_M3_PER_S2 / a_m).sqrt();
    StateVector {
        position_m: [a_m * cos(phase), a_m * sin(phase), 0.0],
        velocity_m_per_s: [-v * sin(phase), v * cos(phase), 0.0],
    }
}

fn nbody(test_masses: usize) -> NBodyRegion<Ias15> {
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
    let mut bodies = vec![
        body(0, DynamicsRole::Massive, at_rest, GM_SUN_M3_PER_S2, 7.0e8),
        body(
            1,
            DynamicsRole::Massive,
            circular(AU_M, 0.3),
            3.986e14,
            6.4e6,
        ),
        body(
            2,
            DynamicsRole::Massive,
            circular(5.2 * AU_M, 2.0),
            1.267e17,
            7.0e7,
        ),
    ];
    for k in 0..test_masses {
        let f = k as f64 / test_masses.max(1) as f64;
        bodies.push(body(
            10 + k as u64,
            DynamicsRole::TestMass,
            circular((2.0 + 2.0 * f) * AU_M, std::f64::consts::TAU * f * 7.0),
            0.0,
            0.0,
        ));
    }
    let build = RegionBuild {
        non_gravity: Vec::new(),
        flat_planets: Default::default(),
        zonal: None,
        systems: None,
        t0_tdb_s: 0.0,
        grid_epoch_tdb_s: 0.0,
        primary: Some(ObjectId(0)),
        solar_1pn: true,
        test_mass_categories: Vec::new(),
        bodies,
    };
    NBodyRegion::new(
        &build,
        Ias15::new(Ias15Config::default()).expect("intégrateur"),
        ForceModel {
            kernel: ForceKernel::Pairwise,
            solar_1pn: true,
        },
        default_step_params(0.0, DEFAULT_EPS),
        1,
    )
    .expect("région")
}

type Bits = Result<[u64; 6], String>;
type Batch = Vec<Option<[u64; 3]>>;
/// États un à un, puis positions par lot, pour chaque instant de la grille.
type Reads = (Vec<Bits>, Vec<Batch>);

fn state_bits(r: Result<StateVector, pandora_world::WorldError>) -> Bits {
    r.map(|s| {
        let [x, y, z] = s.position_m.map(f64::to_bits);
        let [vx, vy, vz] = s.velocity_m_per_s.map(f64::to_bits);
        [x, y, z, vx, vy, vz]
    })
    .map_err(|e| e.to_string())
}

fn pos_bits(p: &[Option<[f64; 3]>]) -> Vec<Option<[u64; 3]>> {
    p.iter().map(|o| o.map(|v| v.map(f64::to_bits))).collect()
}

/// Lectures de la région vivante.
fn live_reads(r: &dyn RegionPropagator, n: usize, grid: &[f64]) -> Reads {
    let states = grid
        .iter()
        .flat_map(|&t| (0..=n).map(move |l| (l, t)))
        .map(|(l, t)| state_bits(r.state(l, t)))
        .collect();
    let batches = grid
        .iter()
        .map(|&t| pos_bits(&r.positions_into(t, n)))
        .collect();
    (states, batches)
}

fn view_reads(v: &dyn RegionReadView, n: usize, grid: &[f64]) -> Reads {
    let states = grid
        .iter()
        .flat_map(|&t| (0..=n).map(move |l| (l, t)))
        .map(|(l, t)| state_bits(v.state(l, t)))
        .collect();
    let batches = grid
        .iter()
        .map(|&t| pos_bits(&v.positions_into(t, n)))
        .collect();
    (states, batches)
}

/// Instants : intérieur de la fenêtre lisible, bornes, instant du massif, hors fenêtre, non finis.
fn grid(r: &NBodyRegion<Ias15>) -> Vec<f64> {
    let from = r.earliest_readable_tdb_s().expect("fenêtre");
    let to = r.massive().time_tdb_s();
    let mut g: Vec<f64> = (0..=24)
        .map(|k| from + (to - from) * f64::from(k) / 24.0)
        .collect();
    g.extend([
        r.time_tdb_s(),
        r.propagator().validated_time_tdb_s(),
        to + 1.0e6,
        from - 10.0 * DAY_S,
        f64::NAN,
        f64::INFINITY,
    ]);
    g
}

#[test]
fn nbody_view_is_bit_identical_to_the_region_and_isolated() {
    let mut region = nbody(40);
    region.advance_to(40.0 * DAY_S).expect("avance");
    let n = 43;
    let g = grid(&region);
    let view = region.read_view().expect("vue");
    assert_eq!(view.time_tdb_s().to_bits(), region.time_tdb_s().to_bits());
    assert_eq!(view.fidelity(), region.fidelity());
    assert_eq!(view.model(), region.model());
    assert!(view.bytes() > 0);

    let live = live_reads(&region, n, &g);
    let seen = view_reads(view.as_ref(), n, &g);
    assert_eq!(seen, live);
    let ok = live.0.iter().filter(|s| s.is_ok()).count();
    assert!(
        ok > 500 && live.0.iter().any(Result::is_err),
        "valides {ok}"
    );
    // Mauvais effectif : tout `None`, comme la région.
    assert_eq!(
        pos_bits(&view.positions_into(g[3], n - 1)),
        pos_bits(&region.positions_into(g[3], n - 1))
    );

    // Isolation : modification, retrait (décalage des indices locaux), avance de deux blocs.
    let moved = StateVector {
        position_m: [2.2 * AU_M, 1.0e9, 0.0],
        velocity_m_per_s: [0.0, 2.0e4, 0.0],
    };
    region
        .apply(
            &Change::SetState {
                id: ObjectId(10),
                state: moved,
            },
            Some(3),
        )
        .expect("état");
    region
        .apply(&Change::RemoveObject { id: ObjectId(11) }, Some(4))
        .expect("retrait");
    region.advance_to(100.0 * DAY_S).expect("avance");
    assert_eq!(view_reads(view.as_ref(), n, &g), live, "vue inchangée");
    assert_ne!(live_reads(&region, n, &g), live, "la région a changé");

    // Une vue prise après reflète la région.
    let fresh = region.read_view().expect("vue");
    let g2 = grid(&region);
    assert_eq!(
        view_reads(fresh.as_ref(), n - 1, &g2),
        live_reads(&region, n - 1, &g2)
    );
}

#[test]
fn nbody_view_parallel_batch_is_bit_identical() {
    // Au moins `PARALLEL_MIN_OBJECTS` (2048) objets : la lecture par lot passe par le pool rayon, en plages de 512.
    let mut region = nbody(2100);
    region.advance_to(20.0 * DAY_S).expect("avance");
    let n = 2103;
    let from = region.earliest_readable_tdb_s().expect("fenêtre");
    let to = region.massive().time_tdb_s();
    let g = [from, 0.5 * (from + to), region.time_tdb_s(), to];
    let view = region.read_view().expect("vue");
    for &t in &g {
        let (a, b) = (region.positions_into(t, n), view.positions_into(t, n));
        assert_eq!(pos_bits(&a), pos_bits(&b), "t = {t}");
        // Jusqu'au temps validé tout est lisible ; au-delà (instant du massif, en avance) seuls les corps massifs.
        let readable = a.iter().filter(|p| p.is_some()).count();
        assert_eq!(
            readable,
            if t <= region.propagator().validated_time_tdb_s() {
                n
            } else {
                3
            }
        );
    }
    for l in [0, 1, 2, 3, 1000, 2102] {
        assert_eq!(
            state_bits(view.state(l, g[1])),
            state_bits(region.state(l, g[1]))
        );
    }
}

fn st(position_m: [f64; 3], velocity_m_per_s: [f64; 3]) -> StateVector {
    StateVector {
        position_m,
        velocity_m_per_s,
    }
}

#[test]
fn analytic_view_is_bit_identical_and_isolated() {
    let mu = GM_SUN_M3_PER_S2;
    let states = vec![
        st([5.0, 0.0, 0.0], [1.0, 0.0, 0.0]),
        circular(AU_M, 0.0),
        circular(2.5 * AU_M, 1.0),
        circular(0.7 * AU_M, 4.0),
    ];
    let mut region = AnalyticRegion::new(0.0, 0, mu, states)
        .expect("région")
        .readable_from(-50.0 * DAY_S);
    region.advance_to(30.0 * DAY_S).expect("avance");
    let n = 4;
    let g = [
        -50.0 * DAY_S,
        -1.0,
        0.0,
        10.0 * DAY_S,
        30.0 * DAY_S,
        400.0 * DAY_S,
        -60.0 * DAY_S, // avant `readable_from` : refusé
        f64::NAN,
    ];
    let view = region.read_view().expect("vue");
    assert_eq!(view.time_tdb_s().to_bits(), region.time_tdb_s().to_bits());
    assert_eq!(view.fidelity(), region.fidelity());
    assert_eq!(view.model(), region.model());
    let live = live_reads(&region, n, &g);
    assert_eq!(view_reads(view.as_ref(), n, &g), live);
    assert!(live.0.iter().any(Result::is_err));

    region
        .apply(
            &Change::SetState {
                id: ObjectId(2),
                state: circular(3.0 * AU_M, 2.0),
            },
            Some(2),
        )
        .expect("état");
    region.advance_to(60.0 * DAY_S).expect("avance");
    assert_eq!(view_reads(view.as_ref(), n, &g), live, "vue inchangée");
    assert_ne!(live_reads(&region, n, &g), live);
}

#[test]
fn frozen_view_is_bit_identical_and_isolated() {
    let states = vec![st([1.0, 2.0, 3.0], [4.0, 5.0, 6.0]), circular(AU_M, 1.0)];
    let mut region = FrozenRegion::new(0.0, states)
        .expect("région")
        .readable_from(-1.0e3);
    region.advance_to(1.0e5).expect("avance");
    let n = 2;
    let g = [-1.0e3, 0.0, 5.0e4, 1.0e9, -2.0e3, f64::INFINITY];
    let view = region.read_view().expect("vue");
    assert_eq!(view.time_tdb_s().to_bits(), region.time_tdb_s().to_bits());
    assert_eq!(view.fidelity(), region.fidelity());
    assert_eq!(view.model(), region.model());
    let live = live_reads(&region, n, &g);
    assert_eq!(view_reads(view.as_ref(), n, &g), live);
    assert!(live.0.iter().any(Result::is_err));

    region
        .apply(
            &Change::SetState {
                id: ObjectId(1),
                state: st([9.0; 3], [8.0; 3]),
            },
            Some(1),
        )
        .expect("état");
    region
        .apply(&Change::RemoveObject { id: ObjectId(0) }, Some(0))
        .expect("retrait");
    assert_eq!(view_reads(view.as_ref(), n, &g), live, "vue inchangée");
    assert_ne!(live_reads(&region, 1, &g), live_reads(&region, 2, &g));
}

#[test]
fn regions_without_a_view_keep_the_default() {
    struct Bare;
    impl RegionPropagator for Bare {
        fn fidelity(&self) -> pandora_model::Fidelity {
            pandora_model::Fidelity::Frozen
        }
        fn model(&self) -> pandora_model::ModelId {
            pandora_model::ModelId("bare".to_owned())
        }
        fn time_tdb_s(&self) -> f64 {
            0.0
        }
        fn advance_to(
            &mut self,
            _: f64,
        ) -> Result<Vec<pandora_sim::Contact>, pandora_world::WorldError> {
            Ok(Vec::new())
        }
        fn state(&self, _: usize, t: f64) -> Result<StateVector, pandora_world::WorldError> {
            Err(pandora_world::WorldError::OutOfRange(t))
        }
        fn apply(&mut self, _: &Change, _: Option<usize>) -> Result<(), pandora_world::WorldError> {
            Ok(())
        }
        fn snapshot(&self) -> Box<dyn pandora_world::PropagatorSnapshot> {
            unreachable!("non utilisé")
        }
        fn restore(
            &mut self,
            _: &dyn pandora_world::PropagatorSnapshot,
        ) -> Result<(), pandora_world::WorldError> {
            Ok(())
        }
        fn hash_into(&self, _: &mut sha2::Sha256) {}
    }
    assert!(Bare.read_view().is_none());
}

#[test]
fn views_are_send_and_sync() {
    fn check<T: Send + Sync + ?Sized>() {}
    check::<dyn RegionReadView>();
    let mut region = nbody(3);
    region.advance_to(5.0 * DAY_S).expect("avance");
    let view: Arc<dyn RegionReadView> = region.read_view().expect("vue");
    let t = region.time_tdb_s();
    let expected = state_bits(region.state(4, t));
    let got = std::thread::spawn(move || state_bits(view.state(4, t)))
        .join()
        .expect("fil");
    assert_eq!(got, expected);
}
