//! États de départ des masses-tests : propagation depuis l'époque stockée (lot P3 ; masses-tests-donnees.md § 3.2 et § 3.4).
//!
//! Les données stockent un état Horizons des masses-tests à quelques époques de référence (une par an pour les
//! astéroïdes, tous les 32 j pour les comètes, plus les fenêtres de rencontre). L'état à la date demandée est DÉRIVÉ par
//! propagation avec le schéma de production (ADR-0009), en avant ou en arrière :
//! - les corps massifs partent de leur état Horizons au nœud de la grille journalière qui est la borne la plus ancienne
//!   de l'intervalle, et sont intégrés vers l'avant (l'IAS15 massif n'a pas de temps négatif) ;
//! - les masses-tests partent de l'état stocké et sont propagées sur les polynômes de ce massif : vers l'avant pour une
//!   époque antérieure à la cible, vers l'arrière (pas négatifs sur la grille prolongée vers le passé, CA-12) pour une
//!   époque postérieure ;
//! - les masses-tests de départs différents sont propagées par groupes d'époque de départ.
//!
//! Le choix de l'époque de départ (`start_epoch`) est celui du § 3.2, appelé avec le SEUL fichier de l'année de la date
//! de départ de la scène ; un jour de fenêtre ou une époque égale à la cible est exact (aucune propagation).
//!
//! `propagate_test_masses` sert aussi de contrôle de FERMETURE du § 3.4 (point 2) : propager l'état d'une époque stockée
//! jusqu'à la suivante et comparer à l'état stocké.

use pandora_data::testmasses::{TestMassIndex, TestMassYear, load_year, start_epoch};
use pandora_data::{DataError, DataRoot, DataSet, InitialConditions, calendar, initial_conditions};
use pandora_model::{ObjectId, PropertyKey, StateVector, keys};
use pandora_sim::constants::DEFAULT_EPS;
use pandora_sim::integrator::{Integrator, step_natural};
use pandora_sim::{
    BodyState, ForceKernel, ForceModel, Ias15, Ias15Config, State, TestMassConfig,
    TestMassPropagator, TestMassSet,
};

use super::invalid;
use super::nbody::default_step_params;
use crate::error::WorldError;

/// Un état dérivé à l'ancre d'une scène.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DerivedTestMass {
    pub id: ObjectId,
    /// État barycentrique ICRF à l'ancre (`InitialConditions::grid_epoch_tdb_s`).
    pub state: StateVector,
    /// Époque stockée dont l'état dérive.
    pub start_epoch_tdb_s: f64,
    /// Vrai si l'état est celui de Horizons à l'ancre (aucune propagation, provenance « réel »).
    pub exact: bool,
}

fn data(e: DataError) -> WorldError {
    WorldError::Data(e)
}

fn sim(e: pandora_sim::SimError) -> WorldError {
    WorldError::Sim(e)
}

/// Corps massifs à un nœud de la grille Horizons : `(état, forces)` pour l'intégrateur.
fn massive_state_at(root: &DataRoot, ds: &DataSet, node_tdb_s: f64) -> Result<State, WorldError> {
    let ic = initial_conditions(root, ds, node_tdb_s).map_err(data)?;
    if ic.grid_epoch_tdb_s != node_tdb_s {
        return Err(invalid(format!(
            "l'instant {node_tdb_s} s TDB n'est pas un nœud de la grille Horizons des corps massifs"
        )));
    }
    let property = |o: &pandora_model::Object, key: &str| {
        o.properties
            .get(&PropertyKey::new(key))
            .map_or(0.0, |q| q.value_si)
    };
    Ok(State {
        t_tdb_s: node_tdb_s,
        bodies: ic
            .objects
            .iter()
            .map(|(o, s)| BodyState {
                position_m: s.position_m,
                velocity_m_per_s: s.velocity_m_per_s,
                gm_m3_per_s2: property(o, keys::GM),
                radius_m: property(o, keys::RADIUS),
            })
            .collect(),
    })
}

/// Propage des états de masses-tests (barycentriques, à `from_tdb_s`) jusqu'à `to_tdb_s`, avec les corps massifs
/// intégrés depuis leur état Horizons au plus ancien des deux instants (qui doivent être des nœuds de la grille
/// journalière, 00:00 TDB). Résultat déterministe (ENF-08) ; fonction pure des données et de l'ordre des états,
/// indépendante de `threads` (nombre de fragments de masses-tests, `WorldConfig::threads`).
///
/// # Errors
/// Instant qui n'est pas un nœud ou hors de la plage de T0, état non fini, échec de l'intégration.
pub fn propagate_test_masses(
    root: &DataRoot,
    ds: &DataSet,
    from_tdb_s: f64,
    states: &[StateVector],
    to_tdb_s: f64,
    threads: usize,
) -> Result<Vec<StateVector>, WorldError> {
    if from_tdb_s == to_tdb_s || states.is_empty() {
        return Ok(states.to_vec());
    }
    let mut propagator = ring_propagator(root, ds, from_tdb_s, states, to_tdb_s, threads)?;
    if to_tdb_s > from_tdb_s {
        propagator.propagate_exact_to(to_tdb_s).map_err(sim)?;
    } else {
        propagator.propagate_back_to(to_tdb_s).map_err(sim)?;
    }
    Ok(final_states(&propagator))
}

/// Pas d'échantillonnage de la sortie dense pour la plus petite distance au Soleil, s (6 h : à 40 km/s, 0,0016 au).
const CLOSEST_APPROACH_SAMPLE_S: f64 = 21_600.0;

/// Résultat de [`propagate_test_masses_tracked`].
#[derive(Debug, Clone, PartialEq)]
pub struct TrackedPropagation {
    /// États à l'instant d'arrivée (mêmes bits que [`propagate_test_masses`]).
    pub states: Vec<StateVector>,
    /// Plus petite distance au primaire (Soleil) de chaque masse-test sur l'intervalle, m, lue sur la sortie dense
    /// (sous-pas de la propagation, un échantillon toutes les 6 h) : le `r_min` de `TOL-39`.
    pub min_primary_distance_m: Vec<f64>,
}

/// Comme [`propagate_test_masses`] vers l'AVANT (`to_tdb_s > from_tdb_s`), en relevant la plus petite distance au
/// primaire sur la sortie dense (bloc par bloc : la propagation est celle d'un seul tenant, les blocs étant alignés
/// sur la grille de pas).
///
/// # Errors
/// Mêmes cas que [`propagate_test_masses`], ou `to_tdb_s` qui ne suit pas `from_tdb_s`.
pub fn propagate_test_masses_tracked(
    root: &DataRoot,
    ds: &DataSet,
    from_tdb_s: f64,
    states: &[StateVector],
    to_tdb_s: f64,
    threads: usize,
) -> Result<TrackedPropagation, WorldError> {
    if !to_tdb_s.is_finite() || !from_tdb_s.is_finite() || to_tdb_s <= from_tdb_s {
        return Err(invalid(
            "propagation relevée : l'instant d'arrivée doit suivre le départ",
        ));
    }
    let mut propagator = ring_propagator(root, ds, from_tdb_s, states, to_tdb_s, threads)?;
    let n = states.len();
    let mut closest = vec![f64::INFINITY; n];
    let (mut x, mut v) = (vec![[0.0; 3]; n], vec![[0.0; 3]; n]);
    let mut observe =
        |p: &TestMassPropagator, t: f64, closest: &mut [f64]| -> Result<(), WorldError> {
            p.sample_state_into(t, &mut x, &mut v).map_err(sim)?;
            let (sun, _) = p
                .ring()
                .body_state_at(t, 0)
                .map_err(|e| invalid(format!("anneau : {e}")))?;
            for (c, q) in closest.iter_mut().zip(&x) {
                let d = [q[0] - sun[0], q[1] - sun[1], q[2] - sun[2]];
                *c = c.min((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt());
            }
            Ok(())
        };
    observe(&propagator, from_tdb_s, &mut closest)?;
    let mut block_start = from_tdb_s;
    while block_start < to_tdb_s {
        let block_end = propagator.next_block_end_tdb_s().min(to_tdb_s);
        propagator.propagate_exact_to(block_end).map_err(sim)?;
        let mut t = block_start + CLOSEST_APPROACH_SAMPLE_S;
        while t < block_end {
            observe(&propagator, t, &mut closest)?;
            t += CLOSEST_APPROACH_SAMPLE_S;
        }
        observe(&propagator, block_end, &mut closest)?;
        block_start = block_end;
    }
    Ok(TrackedPropagation {
        states: final_states(&propagator),
        min_primary_distance_m: closest,
    })
}

fn final_states(propagator: &TestMassPropagator) -> Vec<StateVector> {
    (0..propagator.len())
        .map(|i| {
            let (position_m, velocity_m_per_s) = propagator.validated_state(i);
            StateVector {
                position_m,
                velocity_m_per_s,
            }
        })
        .collect()
}

/// Le propagateur des masses-tests `states` (à `from_tdb_s`) dont l'anneau couvre l'intervalle jusqu'à `to_tdb_s`.
fn ring_propagator(
    root: &DataRoot,
    ds: &DataSet,
    from_tdb_s: f64,
    states: &[StateVector],
    to_tdb_s: f64,
    threads: usize,
) -> Result<TestMassPropagator, WorldError> {
    let (lo, hi) = (from_tdb_s.min(to_tdb_s), from_tdb_s.max(to_tdb_s));
    let massive = massive_state_at(root, ds, lo)?;
    let forces = ForceModel {
        kernel: ForceKernel::Pairwise,
        solar_1pn: true,
    };
    let mut integrator = Ias15::new(Ias15Config {
        eps: DEFAULT_EPS,
        threads: 1,
    })
    .map_err(sim)?;
    integrator.reset(&massive, forces).map_err(sim)?;
    let positions: Vec<_> = states.iter().map(|s| s.position_m).collect();
    let velocities: Vec<_> = states.iter().map(|s| s.velocity_m_per_s).collect();
    let set = TestMassSet::from_states(&positions, &velocities).map_err(sim)?;
    let mut config = TestMassConfig::new(
        massive.bodies.iter().map(|b| b.gm_m3_per_s2).collect(),
        massive.bodies.iter().map(|b| b.radius_m).collect(),
        Some(0),
        true,
        default_step_params(from_tdb_s, DEFAULT_EPS),
    );
    config.shards = threads.max(1);
    config.retained_spans = 1;
    let mut propagator = TestMassPropagator::new(set, config).map_err(sim)?;
    // Le massif est produit de `lo` jusqu'à couvrir `hi` (pas naturels) ; l'anneau couvre toute la propagation.
    while integrator.time_tdb_s() < hi {
        step_natural(&mut integrator).map_err(sim)?;
        propagator
            .push_polynomial(integrator.step_polynomial())
            .map_err(sim)?;
    }
    Ok(propagator)
}

/// États à l'ancre `init.grid_epoch_tdb_s` des masses-tests de `index`, dans l'ordre de l'index (ids croissants) :
/// époque de départ du § 3.2 (fichier de l'année de T0 seul), propagation par groupes d'époque de départ. Les
/// masses-tests dont l'époque est l'ancre sont exactes. `threads` : fragments de la propagation (`WorldConfig::threads`).
///
/// # Errors
/// Fichier de l'année illisible, objet sans époque de départ admissible, échec de la propagation.
pub fn derive_test_mass_states(
    root: &DataRoot,
    ds: &DataSet,
    index: &TestMassIndex,
    init: &InitialConditions,
    threads: usize,
) -> Result<Vec<DerivedTestMass>, WorldError> {
    let year = load_year(root, calendar::year_of_tdb_s(init.t0_tdb_s), index).map_err(data)?;
    derive_from_year(root, ds, index, init, &year, threads, &mut |_| {})
}

/// Comme [`derive_test_mass_states`] à partir du fichier de l'année déjà chargé (`year` doit être celui de T0 : le
/// constructeur de production en garde l'empreinte) et avec une progression : `progress(f)` reçoit 0 au début puis la
/// fraction de groupes d'époque de départ propagés (chaque groupe est une intégration du massif plus la propagation de
/// ses masses-tests), 1 à la fin ; croissante, au plus `1 + groupes` appels.
///
/// # Errors
/// Celles de [`derive_test_mass_states`].
pub(crate) fn derive_from_year(
    root: &DataRoot,
    ds: &DataSet,
    index: &TestMassIndex,
    init: &InitialConditions,
    year: &TestMassYear,
    threads: usize,
    progress: &mut dyn FnMut(f64),
) -> Result<Vec<DerivedTestMass>, WorldError> {
    let anchor = init.grid_epoch_tdb_s;
    progress(0.0);
    let mut out: Vec<Option<DerivedTestMass>> = vec![None; index.entries.len()];
    // Groupes d'époque de départ : (époque, indices dans l'index, états stockés).
    let mut groups: Vec<(f64, Vec<usize>, Vec<StateVector>)> = Vec::new();
    for (k, entry) in index.entries.iter().enumerate() {
        let epochs = year.objects.get(&entry.id).ok_or_else(|| {
            invalid(format!(
                "masse-test {} absente du fichier de l'année",
                entry.id.0
            ))
        })?;
        let start = start_epoch(entry, epochs, anchor).ok_or_else(|| {
            invalid(format!(
                "masse-test {} : aucune époque de départ sans rencontre traversée",
                entry.designation
            ))
        })?;
        let (e, stored) = (start.epoch.t_tdb_s, start.epoch.state);
        if start.is_exact(anchor) {
            out[k] = Some(DerivedTestMass {
                id: entry.id,
                state: stored,
                start_epoch_tdb_s: e,
                exact: true,
            });
            continue;
        }
        match groups.iter_mut().find(|g| g.0 == e) {
            Some(g) => {
                g.1.push(k);
                g.2.push(stored);
            }
            None => groups.push((e, vec![k], vec![stored])),
        }
    }
    groups.sort_by(|a, b| a.0.total_cmp(&b.0));
    let total = groups.len();
    for (done, (epoch, members, stored)) in groups.into_iter().enumerate() {
        let derived = propagate_test_masses(root, ds, epoch, &stored, anchor, threads)?;
        for (k, state) in members.into_iter().zip(derived) {
            out[k] = Some(DerivedTestMass {
                id: index.entries[k].id,
                state,
                start_epoch_tdb_s: epoch,
                exact: false,
            });
        }
        progress((done + 1) as f64 / total as f64);
    }
    if total == 0 {
        progress(1.0);
    }
    out.into_iter()
        .map(|o| o.ok_or_else(|| invalid("masse-test sans état dérivé")))
        .collect()
}
