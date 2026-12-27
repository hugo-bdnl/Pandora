//! Vues de lecture immuables des régions (ADR-0028, étape 2 ; D94).
//!
//! Une [`RegionReadView`] est une copie logique d'une région à un instant de l'hôte (entre deux opérations complètes,
//! sous le verrou du monde) : elle se lit sans ce verrou, depuis un autre fil, et rend EXACTEMENT les bits que la
//! région rendait alors. Les lectures partagent le code de la région (fonctions de ce module, appelées par
//! `NBodyRegion` et par [`NBodyView`] ; `AnalyticRegion` et `FrozenRegion` : la vue est une copie de la région et
//! délègue à sa propre lecture) : l'égalité des bits est vraie par construction, et testée
//! (`tests/region_read_view.rs`).

use std::sync::Arc;

use pandora_model::{Fidelity, ModelId, StateVector};
use pandora_sim::testmass::PolynomialRing;
use pandora_sim::testmass::TestMassReadView;
use pandora_sim::{BodyState, SimError};
use rayon::prelude::*;

use super::invalid;
use super::nbody::Local;
use crate::error::WorldError;

/// Taille des plages de `positions_into` réparties sur le pool rayon.
const POSITIONS_CHUNK: usize = 512;

/// Lecteur de positions locales à un instant fixé (voir [`RegionReadView::position_reader`]).
pub type PositionReader<'a> = Box<dyn Fn(usize) -> Option<[f64; 3]> + Send + Sync + 'a>;

/// Lecture seule d'une région à un instant figé, sans le verrou du monde. `Send + Sync` : le fil de rendu la tient.
///
/// Les noms sont ceux de [`super::RegionPropagator`] (mêmes contrats) ; aucune région n'implémente les deux traits
/// sur le même type (les vues sont des types à part), donc aucun appel n'est ambigu.
pub trait RegionReadView: Send + Sync {
    fn fidelity(&self) -> Fidelity;
    /// Pour `Provenance::Derived` des états.
    fn model(&self) -> ModelId;
    /// Instant de la région quand la vue a été prise, s TDB.
    fn time_tdb_s(&self) -> f64;
    /// Repère local de la région : mêmes bits que `RegionPropagator::state` au moment de la vue.
    ///
    /// # Errors
    /// Mêmes erreurs que `RegionPropagator::state`.
    fn state(&self, local: usize, t_tdb_s: f64) -> Result<StateVector, WorldError>;
    /// Positions des objets locaux `0..n_locals`, chacune bit à bit `state(local, t).position_m` ; `None` : illisible.
    /// Par défaut : une lecture `state` par objet (comme `RegionPropagator::positions_into`).
    fn positions_into(&self, t_tdb_s: f64, n_locals: usize) -> Vec<Option<[f64; 3]>> {
        (0..n_locals)
            .map(|local| self.state(local, t_tdb_s).ok().map(|s| s.position_m))
            .collect()
    }
    /// Lecteur d'une position locale à `t_tdb_s` (D94, étape A) : `reader(local)` rend BIT À BIT
    /// `positions_into(t, n_locals)[local]`, sans lot intermédiaire ni calcul de vitesse, et peut être appelé depuis
    /// plusieurs fils. `None` : la région n'en offre pas (ou le lot serait refusé) ; l'appelant retombe sur
    /// [`Self::positions_into`]. Par défaut : `None`.
    fn position_reader(&self, t_tdb_s: f64, n_locals: usize) -> Option<PositionReader<'_>> {
        let _ = (t_tdb_s, n_locals);
        None
    }
    /// Octets qu'occupe la vue elle-même (ce qu'elle copie ; ce qu'elle partage par `Arc` n'est compté qu'une fois
    /// côté propagateur : voir `TestMassReadView::dense_bytes`), ADR-0028 I5.
    fn bytes(&self) -> usize;
    /// Octets de sortie dense des masses-tests que la vue partage avec le propagateur (ADR-0028 I5) ; 0 hors N-corps.
    fn shared_bytes(&self) -> usize {
        0
    }
}

const fn assert_send_sync<T: Send + Sync + ?Sized>() {}
const _: () = assert_send_sync::<dyn RegionReadView>();

// ---------------------------------------------------------------------------------------------------------
// Lecture N-corps, commune à la région vivante et à sa vue

/// État d'un corps massif à `t_tdb_s` : l'état courant de l'intégrateur à son instant (`current`, lu seulement dans ce
/// cas), sinon le polynôme de l'anneau qui le contient.
pub(super) fn massive_state(
    massive_time_tdb_s: f64,
    current: impl FnOnce() -> ([f64; 3], [f64; 3]),
    ring: &PolynomialRing,
    index: usize,
    t_tdb_s: f64,
) -> Result<StateVector, WorldError> {
    if t_tdb_s == massive_time_tdb_s {
        let (position_m, velocity_m_per_s) = current();
        return Ok(StateVector {
            position_m,
            velocity_m_per_s,
        });
    }
    let (position_m, velocity_m_per_s) = ring
        .body_state_at(t_tdb_s, index)
        .map_err(|_| WorldError::OutOfRange(t_tdb_s))?;
    Ok(StateVector {
        position_m,
        velocity_m_per_s,
    })
}

/// État de l'objet local `local` : massif par `massive(indice massif)`, masse-test par `test(indice de particule)`.
pub(super) fn local_state(
    locals: &[Local],
    local: usize,
    t_tdb_s: f64,
    massive: impl FnOnce(usize) -> Result<StateVector, WorldError>,
    member: impl FnOnce(usize, usize) -> Result<StateVector, WorldError>,
    test: impl FnOnce(usize) -> Result<([f64; 3], [f64; 3]), SimError>,
) -> Result<StateVector, WorldError> {
    if !t_tdb_s.is_finite() {
        return Err(WorldError::OutOfRange(t_tdb_s));
    }
    match locals.get(local) {
        Some(Local::Massive(i)) => massive(*i),
        Some(Local::Member { system, member: m }) => member(*system, *m),
        Some(Local::TestMass(j)) => {
            let (position_m, velocity_m_per_s) =
                test(*j).map_err(|_| WorldError::OutOfRange(t_tdb_s))?;
            Ok(StateVector {
                position_m,
                velocity_m_per_s,
            })
        }
        Some(Local::Parked) => Err(invalid("région N-corps : masse-test non suivie")),
        None => Err(invalid(format!(
            "région N-corps : indice local {local} absent"
        ))),
    }
}

/// Lecture par lot (D93) : chaque objet est lu comme par [`local_state`] (mêmes bits), les masses-tests réparties sur
/// le pool rayon global par plages contiguës (résultat indépendant du nombre de fils : chaque objet est une fonction
/// pure de `(t, indice)`, écrite à sa place). Les corps massifs sont lus en série. Un objet illisible donne `None`.
pub(super) fn local_positions(
    locals: &[Local],
    t_tdb_s: f64,
    n_locals: usize,
    massive: impl Fn(usize) -> Result<StateVector, WorldError>,
    member: impl Fn(usize, usize) -> Result<StateVector, WorldError>,
    test: impl Fn(usize) -> Result<([f64; 3], [f64; 3]), SimError> + Sync,
) -> Vec<Option<[f64; 3]>> {
    if !t_tdb_s.is_finite() || n_locals != locals.len() {
        return vec![None; n_locals];
    }
    let read = |first: usize, chunk: &mut [Option<[f64; 3]>]| {
        for (slot, local) in chunk.iter_mut().zip(&locals[first..]) {
            if let Local::TestMass(j) = local {
                *slot = test(*j).ok().map(|(position_m, _)| position_m);
            }
        }
    };
    let mut positions = vec![None; n_locals];
    for (slot, local) in positions.iter_mut().zip(locals) {
        match local {
            Local::Massive(i) => *slot = massive(*i).ok().map(|s| s.position_m),
            Local::Member { system, member: m } => {
                *slot = member(*system, *m).ok().map(|s| s.position_m);
            }
            Local::TestMass(_) | Local::Parked => {}
        }
    }
    if n_locals >= crate::publish_view::PARALLEL_MIN_OBJECTS {
        positions
            .par_chunks_mut(POSITIONS_CHUNK)
            .enumerate()
            .for_each(|(k, chunk)| read(k * POSITIONS_CHUNK, chunk));
    } else {
        read(0, &mut positions);
    }
    positions
}

/// Vue d'une région N-corps : état massif à l'instant du massif, copie de l'anneau (environ 0,35 Mo, ADR-0009),
/// indices locaux (copiés : `Vec<Local>` de 16 octets par objet, voir le rapport d'étape 2 ; le partage par `Arc` à
/// copie sur écriture exige de toucher `nbody_snapshot.rs` et `nbody_massive.rs`, hors du périmètre) et vue du
/// propagateur de masses-tests.
pub(super) struct NBodyView {
    pub(super) time_tdb_s: f64,
    pub(super) massive_time_tdb_s: f64,
    pub(super) massive_bodies: Vec<BodyState>,
    pub(super) ring: PolynomialRing,
    pub(super) locals: Arc<Vec<Local>>,
    pub(super) test_masses: TestMassReadView,
    /// Anneaux des sous-systèmes vivants (copies) : lecture des membres. Vide sans sous-système.
    pub(super) member_rings: Vec<MemberRing>,
}

/// Copie de l'anneau d'un sous-système vivant, de quoi lire ses membres : `r_B(t) + rho(t)`.
pub(super) struct MemberRing {
    pub(super) system: usize,
    pub(super) barycentre: usize,
    pub(super) members: usize,
    pub(super) ring: PolynomialRing,
    /// Instant courant du sous-système et état de ses membres à cet instant (`rho`, `drho`) : comme `NBodyRegion::member_state`,
    /// l'instant courant se lit sur l'état et non sur l'anneau (juste après une coupe dure l'anneau est vide : lot 1e).
    pub(super) time_tdb_s: f64,
    pub(super) current: (Vec<[f64; 3]>, Vec<[f64; 3]>),
}

impl NBodyView {
    fn member_state(
        &self,
        system: usize,
        member: usize,
        t_tdb_s: f64,
    ) -> Result<StateVector, WorldError> {
        let ring = self
            .member_rings
            .iter()
            .find(|r| r.system == system)
            .ok_or_else(|| {
                invalid(format!(
                    "région N-corps : système {system} absent de la vue"
                ))
            })?;
        // Même règle que `NBodyRegion::member_state` : à l'instant courant du système, son état ; sinon son anneau. Aucun `Vec`
        // (lecture du chemin chaud du temps de lumière, M2 de la revue du lot 1e).
        if member >= ring.members {
            return Err(invalid("région N-corps : membre absent de la vue"));
        }
        let (r, v) = if t_tdb_s == ring.time_tdb_s {
            match (ring.current.0.get(member), ring.current.1.get(member)) {
                (Some(r), Some(v)) => (*r, *v),
                _ => return Err(invalid("région N-corps : membre absent de la vue")),
            }
        } else {
            pandora_sim::subsystem::ring_member_rho_at(&ring.ring, member, t_tdb_s)
                .map_err(|_| WorldError::OutOfRange(t_tdb_s))?
        };
        let b = self.massive_state(ring.barycentre, t_tdb_s)?;
        Ok(StateVector {
            position_m: std::array::from_fn(|c| b.position_m[c] + r[c]),
            velocity_m_per_s: std::array::from_fn(|c| b.velocity_m_per_s[c] + v[c]),
        })
    }

    fn massive_state(&self, index: usize, t_tdb_s: f64) -> Result<StateVector, WorldError> {
        massive_state(
            self.massive_time_tdb_s,
            || {
                let b = &self.massive_bodies[index];
                (b.position_m, b.velocity_m_per_s)
            },
            &self.ring,
            index,
            t_tdb_s,
        )
    }
}

/// Estimation des octets de l'anneau copié : par entrée, polynôme (position, vitesse, accélération et 7 jeux de
/// coefficients : 30 `f64` par corps et par composante-ligne) et coquilles (3 `f64` par corps).
fn ring_bytes(ring: &PolynomialRing) -> usize {
    ring.len()
        * (ring.bodies() * (30 + 3) * std::mem::size_of::<f64>() + 3 * std::mem::size_of::<f64>())
}

impl RegionReadView for NBodyView {
    fn fidelity(&self) -> Fidelity {
        Fidelity::NBody
    }

    fn model(&self) -> ModelId {
        ModelId(super::nbody::MODEL_ID.to_owned())
    }

    fn time_tdb_s(&self) -> f64 {
        self.time_tdb_s
    }

    fn state(&self, local: usize, t_tdb_s: f64) -> Result<StateVector, WorldError> {
        local_state(
            &self.locals,
            local,
            t_tdb_s,
            |i| self.massive_state(i, t_tdb_s),
            |s, m| self.member_state(s, m, t_tdb_s),
            |j| self.test_masses.sample_particle(t_tdb_s, j),
        )
    }

    fn positions_into(&self, t_tdb_s: f64, n_locals: usize) -> Vec<Option<[f64; 3]>> {
        local_positions(
            &self.locals,
            t_tdb_s,
            n_locals,
            |i| self.massive_state(i, t_tdb_s),
            |s, m| self.member_state(s, m, t_tdb_s),
            |j| self.test_masses.sample_particle(t_tdb_s, j),
        )
    }

    fn position_reader(&self, t_tdb_s: f64, n_locals: usize) -> Option<PositionReader<'_>> {
        // Mêmes refus que `local_positions` : le lot entier est illisible.
        if !t_tdb_s.is_finite() || n_locals != self.locals.len() {
            return None;
        }
        let sampler = self.test_masses.position_sampler(t_tdb_s).ok()?;
        Some(Box::new(move |local| match self.locals.get(local)? {
            Local::TestMass(j) => sampler.position(*j).ok(),
            Local::Massive(i) => self.massive_state(*i, t_tdb_s).ok().map(|s| s.position_m),
            Local::Member { system, member } => self
                .member_state(*system, *member, t_tdb_s)
                .ok()
                .map(|s| s.position_m),
            Local::Parked => None,
        }))
    }

    fn bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.massive_bodies.len() * std::mem::size_of::<BodyState>()
            + self.locals.len() * std::mem::size_of::<Local>()
            + ring_bytes(&self.ring)
            + self.member_rings.iter().fold(0, |acc, r| {
                acc + r.ring.len() * (r.members * 33 + 3) * 8 + r.members * 6 * 8
            })
    }

    fn shared_bytes(&self) -> usize {
        self.test_masses.dense_bytes()
    }
}

// ---------------------------------------------------------------------------------------------------------
// Régions analytique et figée : la vue est une copie de la région

/// Vue d'une région qui se lit seule (analytique, figée) : copie de la région, lue par son propre `state`.
pub(super) struct CopyView<R> {
    pub(super) region: R,
    pub(super) bytes: usize,
}

impl<R: super::RegionPropagator + Sync> RegionReadView for CopyView<R> {
    fn fidelity(&self) -> Fidelity {
        self.region.fidelity()
    }

    fn model(&self) -> ModelId {
        self.region.model()
    }

    fn time_tdb_s(&self) -> f64 {
        self.region.time_tdb_s()
    }

    fn state(&self, local: usize, t_tdb_s: f64) -> Result<StateVector, WorldError> {
        self.region.state(local, t_tdb_s)
    }

    fn positions_into(&self, t_tdb_s: f64, n_locals: usize) -> Vec<Option<[f64; 3]>> {
        self.region.positions_into(t_tdb_s, n_locals)
    }

    fn bytes(&self) -> usize {
        self.bytes
    }
}
