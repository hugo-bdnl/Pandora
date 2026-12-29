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
//! **Recalage du massif (CA-26, décision owner D59 R2, restreinte par D60 ; `docs/physics/arbitrage-ca26-fermeture.md`
//! § 2.3).** Un modèle peut demander que le massif soit recalé sur la grille Horizons tous les
//! [`MASSIVE_RESYNC_INTERVAL_D`] jours ([`MassiveExtension::resync_interval_d`]) : la propagation est alors découpée en
//! tronçons de cette durée au plus, chacun repartant de l'état Horizons des corps massifs au nœud de grille qui en est la
//! borne la plus ancienne et de l'état des masses-tests au bout du tronçon précédent. Sans cela, le massif est intégré
//! depuis `lo` sur tout l'intervalle et la Lune a déjà dérivé de quelques kilomètres quand une masse-test part de `hi`.
//! **D60 : R2 reste réservé au contrôle.** Le modèle du PRODUIT ([`ProductModel`]) ne recale pas (un seul tronçon) : son
//! chemin est bit-identique à celui du commit `f6f77f6` (test `p4b_product_path_golden`). Seul le modèle de référence à
//! 27 corps des tests de fermeture recale à 16 j. Les tronçons partent de `from` vers l'avant, de `from` (l'instant le
//! plus récent) vers le passé à l'arrière. Résultat : fonction pure des données, indépendante du nombre de fils.
//!
//! `propagate_test_masses` sert aussi de contrôle de FERMETURE du § 3.4 (point 2) : propager l'état d'une époque stockée
//! jusqu'à la suivante et comparer à l'état stocké.

use std::sync::Arc;

use pandora_data::testmasses::{TestMassIndex, TestMassYear, load_year, start_epoch};
use pandora_data::{DataError, DataRoot, DataSet, InitialConditions, calendar, initial_conditions};
use pandora_model::{FileDigest, ObjectId, PropertyKey, StateVector, keys};
use pandora_sim::constants::{DAY_S, DEFAULT_EPS};
use pandora_sim::integrator::{Integrator, step_natural};
use pandora_sim::testmass::NonGravity;
use pandora_sim::{
    BodyState, ForceKernel, ForceModel, Ias15, Ias15Config, State, TestMassConfig,
    TestMassPropagator, TestMassSet, ZonalField,
};

use super::invalid;
use super::nbody::default_step_params;
use crate::error::WorldError;

/// Intervalle de recalage du massif sur la grille Horizons, en jours : 16 j, soit le seul pas testé par
/// l'astrophysicist (arbitrage CA-26 § 2.3 et § 9 : « pas de recalage testé autre que 16 j »). Les bornes de tronçon
/// sont des nœuds de la grille journalière dès que `from` en est un.
pub const MASSIVE_RESYNC_INTERVAL_D: f64 = 16.0;

/// Corps additionnels du massif à un nœud de grille : point d'extension du MODÈLE DE RÉFÉRENCE des contrôles de
/// données (CA-26, option E : modèle à 27 corps des tests `--ignored`). Le produit n'en passe aucun
/// ([`ProductModel`], EF-02 : 14 corps) ; seuls les tests de fermeture fournissent une autre implémentation.
pub trait MassiveExtension: Sync {
    /// Ajoute à `massive`, état des corps massifs au nœud `node_tdb_s`, les corps du modèle (à la suite des 14).
    ///
    /// # Errors
    /// Données du modèle indisponibles à ce nœud.
    fn extend(&self, node_tdb_s: f64, massive: &mut State) -> Result<(), WorldError>;

    /// Intervalle de recalage du massif, en jours : au moins 1 (nœuds journaliers), ou `f64::INFINITY` (un seul tronçon).
    /// Défaut : aucun recalage, le comportement du produit (D60).
    fn resync_interval_d(&self) -> f64 {
        f64::INFINITY
    }

    /// Corps aplatis imposés par le modèle (J2 terrestre, D113, lot 1b d'E1.2) : indices de l'état massif, corps ajoutés
    /// par [`Self::extend`] à la suite. Défaut : `None` ; le produit prend alors ceux des conditions initiales du jeu de
    /// données (vides dans la scène d'E1.1 : le chemin de `f6f77f6` reste bit-identique).
    fn zonal(&self) -> Option<Arc<ZonalField>> {
        None
    }
}

/// Modèle du produit : aucun corps de plus (14 corps massifs, EF-02).
#[derive(Debug, Clone, Copy, Default)]
pub struct ProductModel;

impl MassiveExtension for ProductModel {
    fn extend(&self, _node_tdb_s: f64, _massive: &mut State) -> Result<(), WorldError> {
        Ok(())
    }
}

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

/// Corps massifs à un nœud de la grille Horizons : `(état, forces)` pour l'intégrateur. L'empreinte du fichier
/// d'éphémérides lu (la dernière de `ic.digests`, `data/ephemeris/<année>.json`) est ajoutée à `digests` (P8b0).
fn massive_state_at(
    root: &DataRoot,
    ds: &DataSet,
    node_tdb_s: f64,
    digests: &mut Vec<FileDigest>,
) -> Result<(State, Option<Arc<ZonalField>>), WorldError> {
    let ic = initial_conditions(root, ds, node_tdb_s).map_err(data)?;
    // Les deux fichiers d'année lus : sous-systèmes d'E1.2 puis éphémérides d'E1.1 (le dernier), ADR-0019 (P8b0).
    let year_files = ic.digests.len().saturating_sub(2);
    digests.extend(ic.digests[year_files..].iter().cloned());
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
    // Corps aplatis des conditions initiales (vides dans la scène d'E1.1) : les corps de l'état sont ceux de `ic.objects`.
    let ids: Vec<ObjectId> = ic.objects.iter().map(|(o, _)| o.id).collect();
    let zonal = crate::zonal::zonal_field_for_ids(&ids, &ic.oblate)?;
    let mut bodies: Vec<BodyState> = ic
        .objects
        .iter()
        .map(|(o, s)| BodyState {
            position_m: s.position_m,
            velocity_m_per_s: s.velocity_m_per_s,
            gm_m3_per_s2: property(o, keys::GM),
            radius_m: property(o, keys::RADIUS),
        })
        .collect();
    // Référence à un seul bloc, sans point B : `delta_B` de chaque système est porté par sa planète (règle 8 du § 4.2, lot 4b), comme
    // le monde du produit le porte au point B. Écart résiduel sur une masse-test lointaine : dipolaire, `delta_B |rho_P| / d^3`.
    for system in &ic.systems {
        let Some((planet, _)) = system.rho.first() else {
            continue;
        };
        if let Some(at) = ids.iter().position(|id| id == planet) {
            bodies[at].gm_m3_per_s2 += system.residual_gm_m3_per_s2;
        }
    }
    let state = State {
        t_tdb_s: node_tdb_s,
        bodies,
    };
    Ok((state, zonal))
}

/// Intervalle de recalage minimal, jours : les bornes de tronçon sont des nœuds de la grille journalière.
const MIN_RESYNC_INTERVAL_D: f64 = 1.0;

/// Refuse, en tête de toute fonction publique, ce qui ferait boucler ou fausserait le découpage : instants non finis,
/// intervalle de recalage NaN ou inférieur à un jour (un pas qui ne ferait pas avancer `t`).
fn check_span(from_tdb_s: f64, to_tdb_s: f64, interval_d: f64) -> Result<(), WorldError> {
    if !from_tdb_s.is_finite() || !to_tdb_s.is_finite() {
        return Err(invalid(format!(
            "propagation : instants non finis ({from_tdb_s}, {to_tdb_s})"
        )));
    }
    if interval_d.is_nan() || interval_d < MIN_RESYNC_INTERVAL_D {
        return Err(invalid(format!(
            "intervalle de recalage du massif {interval_d} j : au moins {MIN_RESYNC_INTERVAL_D} j (ou infini)"
        )));
    }
    Ok(())
}

/// Les tronçons `(départ, arrivée)` de la propagation de `from_tdb_s` à `to_tdb_s` : au plus `interval_d` jours chacun,
/// en partant de `from_tdb_s` (vers l'avant ou vers l'arrière). `interval_d` infini : un seul tronçon.
///
/// # Errors
/// Arguments refusés par [`check_span`], ou pas qui ne ferait pas avancer l'instant.
fn resync_legs(
    from_tdb_s: f64,
    to_tdb_s: f64,
    interval_d: f64,
) -> Result<Vec<(f64, f64)>, WorldError> {
    check_span(from_tdb_s, to_tdb_s, interval_d)?;
    let step = interval_d * DAY_S;
    let forward = to_tdb_s >= from_tdb_s;
    let mut legs = Vec::new();
    let mut t = from_tdb_s;
    while t != to_tdb_s {
        let next = if forward {
            (t + step).min(to_tdb_s)
        } else {
            (t - step).max(to_tdb_s)
        };
        if next == t {
            return Err(invalid(
                "recalage du massif : le pas n'avance pas l'instant",
            ));
        }
        legs.push((t, next));
        t = next;
    }
    Ok(legs)
}

/// Propage des états de masses-tests (barycentriques, à `from_tdb_s`) jusqu'à `to_tdb_s`, avec les corps massifs
/// intégrés d'un seul tenant (modèle du produit, D60 : pas de recalage, voir l'en-tête du module).
/// `from_tdb_s` et `to_tdb_s` doivent être des nœuds de la grille journalière (00:00 TDB). Résultat déterministe
/// (ENF-08) ; fonction pure des données et de l'ordre des états, indépendante de `threads` (nombre de fragments de
/// masses-tests, `WorldConfig::threads`).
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
    propagate_test_masses_with(
        root,
        ds,
        from_tdb_s,
        states,
        to_tdb_s,
        threads,
        &ProductModel,
    )
}

/// Comme [`propagate_test_masses`] avec un autre modèle de massif (`model` : corps de plus, voir
/// [`MassiveExtension`]). `propagate_test_masses` est cet appel avec [`ProductModel`].
///
/// # Errors
/// Celles de [`propagate_test_masses`], ou du modèle.
pub fn propagate_test_masses_with(
    root: &DataRoot,
    ds: &DataSet,
    from_tdb_s: f64,
    states: &[StateVector],
    to_tdb_s: f64,
    threads: usize,
    model: &dyn MassiveExtension,
) -> Result<Vec<StateVector>, WorldError> {
    propagate_test_masses_with_interval(
        root,
        ds,
        from_tdb_s,
        states,
        to_tdb_s,
        threads,
        model,
        model.resync_interval_d(),
    )
}

/// Comme [`propagate_test_masses_with`] avec un autre intervalle de recalage du massif (`resync_interval_d`, jours ;
/// `f64::INFINITY` : un seul tronçon). Sert aux contrôles et à la mesure de l'effet du recalage ; le produit ne recale pas.
///
/// # Errors
/// Celles de [`propagate_test_masses_with`], ou un intervalle qui n'est pas strictement positif.
#[allow(clippy::too_many_arguments)]
pub fn propagate_test_masses_with_interval(
    root: &DataRoot,
    ds: &DataSet,
    from_tdb_s: f64,
    states: &[StateVector],
    to_tdb_s: f64,
    threads: usize,
    model: &dyn MassiveExtension,
    resync_interval_d: f64,
) -> Result<Vec<StateVector>, WorldError> {
    let mut discarded = Vec::new();
    propagate_collecting(
        root,
        ds,
        from_tdb_s,
        states,
        to_tdb_s,
        threads,
        model,
        resync_interval_d,
        &[],
        &mut discarded,
    )
}

/// Comme [`propagate_test_masses`] pour des masses-tests soumises à une force non gravitationnelle (visiteurs réels,
/// § 3.1) : `forces[i]` agit sur `states[i]`. `digests` : voir [`propagate_collecting`].
///
/// # Errors
/// Celles de [`propagate_test_masses`], ou des listes de longueurs différentes.
#[allow(clippy::too_many_arguments)]
pub fn propagate_with_non_gravity(
    root: &DataRoot,
    ds: &DataSet,
    from_tdb_s: f64,
    states: &[StateVector],
    forces: &[NonGravity],
    to_tdb_s: f64,
    threads: usize,
    digests: &mut Vec<FileDigest>,
) -> Result<Vec<StateVector>, WorldError> {
    if states.len() != forces.len() {
        return Err(invalid("une force par masse-test exigée"));
    }
    propagate_collecting(
        root,
        ds,
        from_tdb_s,
        states,
        to_tdb_s,
        threads,
        &ProductModel,
        f64::INFINITY,
        forces,
        digests,
    )
}

/// Corps de [`propagate_test_masses_with_interval`] : ajoute à `digests` l'empreinte de chaque fichier d'éphémérides lu
/// par les tronçons (avec doublons : l'appelant dédoublonne par chemin).
#[allow(clippy::too_many_arguments)]
pub(crate) fn propagate_collecting(
    root: &DataRoot,
    ds: &DataSet,
    from_tdb_s: f64,
    states: &[StateVector],
    to_tdb_s: f64,
    threads: usize,
    model: &dyn MassiveExtension,
    resync_interval_d: f64,
    forces: &[NonGravity],
    digests: &mut Vec<FileDigest>,
) -> Result<Vec<StateVector>, WorldError> {
    check_span(from_tdb_s, to_tdb_s, resync_interval_d)?;
    if from_tdb_s == to_tdb_s || states.is_empty() {
        return Ok(states.to_vec());
    }
    let mut current = states.to_vec();
    for (leg_from, leg_to) in resync_legs(from_tdb_s, to_tdb_s, resync_interval_d)? {
        let mut propagator = ring_propagator(
            root, ds, leg_from, &current, leg_to, threads, model, digests,
        )?;
        for (i, force) in forces.iter().enumerate() {
            propagator
                .set_particle_non_gravity(i, Some(*force))
                .map_err(sim)?;
        }
        if leg_to > leg_from {
            propagator.propagate_exact_to(leg_to).map_err(sim)?;
        } else {
            propagator.propagate_back_to(leg_to).map_err(sim)?;
        }
        current = final_states(&propagator);
    }
    Ok(current)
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
/// primaire sur la sortie dense (bloc par bloc : la propagation est celle d'un seul tenant par tronçon de recalage,
/// les blocs étant alignés sur la grille de pas). Mêmes tronçons de recalage que [`propagate_test_masses`] : les états
/// sont identiques bit à bit.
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
    propagate_test_masses_tracked_with(
        root,
        ds,
        from_tdb_s,
        states,
        to_tdb_s,
        threads,
        &ProductModel,
    )
}

/// Comme [`propagate_test_masses_tracked`] avec un autre modèle de massif (voir [`MassiveExtension`]).
///
/// # Errors
/// Celles de [`propagate_test_masses_tracked`], ou du modèle.
pub fn propagate_test_masses_tracked_with(
    root: &DataRoot,
    ds: &DataSet,
    from_tdb_s: f64,
    states: &[StateVector],
    to_tdb_s: f64,
    threads: usize,
    model: &dyn MassiveExtension,
) -> Result<TrackedPropagation, WorldError> {
    if !to_tdb_s.is_finite() || !from_tdb_s.is_finite() || to_tdb_s <= from_tdb_s {
        return Err(invalid(
            "propagation relevée : l'instant d'arrivée doit suivre le départ",
        ));
    }
    let n = states.len();
    let mut closest = vec![f64::INFINITY; n];
    let mut current = states.to_vec();
    let mut discarded = Vec::new();
    for (leg_from, leg_to) in resync_legs(from_tdb_s, to_tdb_s, model.resync_interval_d())? {
        let mut propagator = ring_propagator(
            root,
            ds,
            leg_from,
            &current,
            leg_to,
            threads,
            model,
            &mut discarded,
        )?;
        track_leg(&mut propagator, leg_from, leg_to, &mut closest)?;
        current = final_states(&propagator);
    }
    Ok(TrackedPropagation {
        states: current,
        min_primary_distance_m: closest,
    })
}

/// Propage un tronçon vers l'avant en relevant, dans `closest`, la plus petite distance au primaire (Soleil).
fn track_leg(
    propagator: &mut TestMassPropagator,
    from_tdb_s: f64,
    to_tdb_s: f64,
    closest: &mut [f64],
) -> Result<(), WorldError> {
    let n = closest.len();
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
    observe(propagator, from_tdb_s, closest)?;
    let mut block_start = from_tdb_s;
    while block_start < to_tdb_s {
        let block_end = propagator.next_block_end_tdb_s().min(to_tdb_s);
        propagator.propagate_exact_to(block_end).map_err(sim)?;
        let mut t = block_start + CLOSEST_APPROACH_SAMPLE_S;
        while t < block_end {
            observe(propagator, t, closest)?;
            t += CLOSEST_APPROACH_SAMPLE_S;
        }
        observe(propagator, block_end, closest)?;
        block_start = block_end;
    }
    Ok(())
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

/// Le propagateur des masses-tests `states` (à `from_tdb_s`) dont l'anneau couvre l'intervalle jusqu'à `to_tdb_s`
/// (un tronçon de recalage : le massif part de l'état Horizons du nœud le plus ancien, plus les corps de `model`).
/// `digests` reçoit l'empreinte du fichier d'éphémérides de ce nœud.
#[allow(clippy::too_many_arguments)]
fn ring_propagator(
    root: &DataRoot,
    ds: &DataSet,
    from_tdb_s: f64,
    states: &[StateVector],
    to_tdb_s: f64,
    threads: usize,
    model: &dyn MassiveExtension,
    digests: &mut Vec<FileDigest>,
) -> Result<TestMassPropagator, WorldError> {
    let (lo, hi) = (from_tdb_s.min(to_tdb_s), from_tdb_s.max(to_tdb_s));
    let (mut massive, ic_zonal) = massive_state_at(root, ds, lo, digests)?;
    model.extend(lo, &mut massive)?;
    // J2 des masses-tests : celui du modèle s'il en impose un, sinon celui de la scène (D113).
    let zonal = model.zonal().or(ic_zonal);
    let forces = ForceModel {
        kernel: ForceKernel::Pairwise,
        solar_1pn: true,
    };
    let mut integrator = Ias15::new(Ias15Config {
        eps: DEFAULT_EPS,
        threads: 1,
        ..Ias15Config::default()
    })
    .map_err(sim)?;
    integrator.set_zonal(zonal.clone()).map_err(sim)?;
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
    config.zonal = zonal;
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
    derive_from_year(root, ds, index, init, &year, threads, &mut |_| {}).map(|(derived, _)| derived)
}

/// Comme [`derive_test_mass_states`] à partir du fichier de l'année déjà chargé (`year` doit être celui de T0 : le
/// constructeur de production en garde l'empreinte) et avec une progression : `progress(f)` reçoit 0 au début puis la
/// fraction de groupes d'époque de départ propagés (chaque groupe est une intégration du massif plus la propagation de
/// ses masses-tests), 1 à la fin ; croissante, au plus `1 + groupes` appels. Rend aussi les empreintes des fichiers
/// d'éphémérides lus par la propagation (avec doublons, dans l'ordre de lecture ; P8b0).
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
) -> Result<(Vec<DerivedTestMass>, Vec<FileDigest>), WorldError> {
    let mut digests = Vec::new();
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
        let derived = propagate_collecting(
            root,
            ds,
            epoch,
            &stored,
            anchor,
            threads,
            &ProductModel,
            ProductModel.resync_interval_d(),
            &[],
            &mut digests,
        )?;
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
    let derived = out
        .into_iter()
        .map(|o| o.ok_or_else(|| invalid("masse-test sans état dérivé")))
        .collect::<Result<Vec<_>, _>>()?;
    Ok((derived, digests))
}
