//! Temps de lumière dans la vue de publication (EF-04b (3), CA-122 volet CPU, QO-2 d'ADR-0029, TOL-71 ;
//! `docs/physics/ombres-eclipses.md` § 2).
//!
//! # Contrat
//!
//! Le rendu des ombres ne recalcule rien : il demande à la vue ([`PublishView::retarded_positions_into`]) les positions
//! RETARDÉES de la source (le Soleil) et des occultants vus d'un récepteur, et les lit telles quelles. La caméra, elle, montre
//! les positions géométriques à `t` (ombres-eclipses.md § 2, « Rendu » : seul l'éclairement est retardé).
//!
//! Pour un récepteur `x` (position géométrique à `t`, point du récepteur : centre ou point de sa surface) et un corps `j` :
//!
//! ```text
//! tau_j = |x - r_j(t - tau_j)| / c          (point fixe, repère barycentrique de la simulation)
//! sortie : r_j(t - tau_j), tau_j, t - tau_j
//! ```
//!
//! Résolution (ombres-eclipses.md § 2 : « point fixe à partir de `tau = |x - r(t)| / c`, 2 itérations ») : `tau_0 = |x - r_j(t)| / c`,
//! puis [`LIGHT_TIME_ITERATIONS`] = 2 applications de `tau_k = |x - r_j(t - tau_{k-1})| / c`. La contraction vaut `v/c <= 3 10^-4`
//! (`v` : vitesse barycentrique du corps), d'où une erreur de `tau_k` d'au plus `(v/c)^(k+1) tau` : `tau_2` est exact à
//! `(v/c)^3 tau` (au plus 10^-7 s sur les 650 paires de la scène à 26 corps, mesuré : `tests/e12_1e_light_time.rs`) ; une seule
//! application ne suffit pas pour toutes les paires (Mercure vu d'Uranus : 2 10^-4 s) mais suffit pour la source solaire et les
//! lunes d'une planète. L'instant retardé retenu est `t - tau_2` et la position est lue à CET instant : le couple (instant,
//! position) est cohérent par construction. 0 itération est le contrôle négatif de CA-122 (aucun retard).
//!
//! Un objet créé par un événement APRÈS `t` ou après un instant retardé n'existait pas encore : `OutOfRange` (ADR-0022, preuve 9,
//! comme `state_at`).
//!
//! La lecture est celle de la vue (mêmes polynômes que `state_at` et `publish`, mêmes bits) : aucun verrou, aucun état propre.
//! Elle exige que `t - tau` soit lisible : un instant retardé antérieur à [`PublishView::earliest_readable_tdb_s`] (juste après
//! un événement massif : la sortie dense d'avant la coupe est abandonnée, ADR-0021/0022) est une ERREUR (`OutOfRange`), jamais
//! une position approchée en silence ; l'appelant choisit sa conduite (position géométrique, ou image précédente).

use pandora_coords::UniversePos;
use pandora_model::ObjectId;
use pandora_sim::constants::SPEED_OF_LIGHT_M_PER_S;

use crate::error::WorldError;
use crate::publish_view::{PublishView, Reading, RegionRead};
use crate::region::invalid;

/// Applications du point fixe de production après `tau_0` (ombres-eclipses.md § 2 : « 2 itérations »).
pub const LIGHT_TIME_ITERATIONS: usize = 2;

/// Position retardée d'un corps pour un récepteur.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Retarded {
    /// Le corps lu.
    pub id: ObjectId,
    /// Temps de lumière du corps au récepteur, s (0 si le récepteur est le corps lui-même).
    pub light_time_s: f64,
    /// Instant retardé `t - tau` auquel la position est lue, s TDB.
    pub retarded_tdb_s: f64,
    /// Position du corps à `retarded_tdb_s`, dans le même repère que `ObjectSample::position`.
    pub position: UniversePos,
}

/// Résultat du point fixe : temps de lumière et position (repère de la région) à l'instant `t - tau`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightTime {
    pub light_time_s: f64,
    pub position_m: [f64; 3],
}

fn distance_m(a: [f64; 3], b: [f64; 3]) -> f64 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

/// Point fixe `tau = |x - r(t - tau)| / c` : `tau_0 = |x - r(t)| / c`, puis `iterations` applications de
/// `tau <- |x - r(t - tau)| / c` ; la position est lue à `t - tau` (voir le module). `iterations == 0` : AUCUN retard (`tau = 0`,
/// position géométrique à `t`), le contrôle négatif de CA-122. `read(u)` rend la position du corps à l'instant `u`.
///
/// # Errors
/// La première erreur de `read`.
pub fn solve_light_time<E>(
    receiver_m: [f64; 3],
    t_tdb_s: f64,
    iterations: usize,
    mut read: impl FnMut(f64) -> Result<[f64; 3], E>,
) -> Result<LightTime, E> {
    if iterations == 0 {
        return Ok(LightTime {
            light_time_s: 0.0,
            position_m: read(t_tdb_s)?,
        });
    }
    let mut tau = distance_m(receiver_m, read(t_tdb_s)?) / SPEED_OF_LIGHT_M_PER_S;
    for _ in 0..iterations {
        tau = distance_m(receiver_m, read(t_tdb_s - tau)?) / SPEED_OF_LIGHT_M_PER_S;
    }
    Ok(LightTime {
        light_time_s: tau,
        position_m: read(t_tdb_s - tau)?,
    })
}

impl<R: RegionRead> Reading<'_, R> {
    /// Position retardée de `id` pour un récepteur placé en `receiver` à `t_tdb_s` (voir le module).
    pub(crate) fn retarded(
        &self,
        receiver: UniversePos,
        t_tdb_s: f64,
        id: ObjectId,
        iterations: usize,
    ) -> Result<Retarded, WorldError> {
        let (rank, _) = self.plan.locate(id).ok_or(WorldError::Model(
            pandora_model::ModelError::UnknownObject(id),
        ))?;
        let region = &self.regions[rank];
        // Le récepteur dans le repère de la région du corps (une soustraction de cellules : exacte hors de l'arrondi f64).
        let receiver_m = UniversePos::delta_m(region.origin, receiver).to_array();
        // Un objet créé par un événement après l'instant lu (`t`, ou un instant retardé `t - tau_k`) n'existait pas : `OutOfRange`
        // comme `state_at` (ADR-0022, preuve 9), jamais une position lue avant sa création (m1 de la revue du lot 1e).
        let solved = solve_light_time(receiver_m, t_tdb_s, iterations, |u| {
            if self.created_after(id, u) {
                return Err(WorldError::OutOfRange(u));
            }
            self.local_state(id, u).map(|(_, state)| state.position_m)
        })?;
        Ok(Retarded {
            id,
            light_time_s: solved.light_time_s,
            retarded_tdb_s: t_tdb_s - solved.light_time_s,
            position: self.universe_position(rank, solved.position_m)?,
        })
    }
}

impl PublishView {
    /// Positions retardées de `ids` pour un récepteur placé en `receiver` à l'instant géométrique `t_tdb_s` : une entrée de
    /// `out` par identifiant, dans l'ordre de `ids` (`out` est vidé d'abord, sa capacité réutilisée : aucune allocation au
    /// régime établi). Contrat et modèle : voir [`crate::light_time`].
    ///
    /// À appeler pour la source de lumière (le Soleil) et pour chaque occultant des ombres de l'image, depuis le fil de rendu,
    /// sur la vue de l'image (même vue que `publish`) : le résultat ne dépend que de la vue, de `receiver`, de `t_tdb_s` et de
    /// `ids`.
    ///
    /// # Errors
    /// `t_tdb_s` ou `receiver` non fini, objet inconnu, instant `t_tdb_s` ou retardé illisible dans la vue (par exemple antérieur
    /// à [`Self::earliest_readable_tdb_s`]) : la première erreur ; `out` n'est alors pas garanti.
    pub fn retarded_positions_into(
        &self,
        receiver: UniversePos,
        t_tdb_s: f64,
        ids: &[ObjectId],
        out: &mut Vec<Retarded>,
    ) -> Result<(), WorldError> {
        self.retarded_with(receiver, t_tdb_s, ids, LIGHT_TIME_ITERATIONS, out)
    }

    /// Comme [`Self::retarded_positions_into`] pour un seul corps.
    ///
    /// # Errors
    /// Voir [`Self::retarded_positions_into`].
    pub fn retarded_position(
        &self,
        receiver: UniversePos,
        t_tdb_s: f64,
        id: ObjectId,
    ) -> Result<Retarded, WorldError> {
        let mut out = Vec::with_capacity(1);
        self.retarded_positions_into(receiver, t_tdb_s, &[id], &mut out)?;
        out.pop()
            .ok_or_else(|| invalid("temps de lumière : aucune position rendue"))
    }

    /// Le calcul avec un nombre d'itérations donné : 0 est le contrôle négatif de CA-122 (aucun retard), un grand nombre est la
    /// solution « itérée à convergence » de `TOL-71`. Hors production : le rendu passe par [`Self::retarded_positions_into`].
    ///
    /// # Errors
    /// Voir [`Self::retarded_positions_into`].
    pub fn retarded_with(
        &self,
        receiver: UniversePos,
        t_tdb_s: f64,
        ids: &[ObjectId],
        iterations: usize,
        out: &mut Vec<Retarded>,
    ) -> Result<(), WorldError> {
        out.clear();
        if !t_tdb_s.is_finite() {
            return Err(invalid("temps de lumière : instant non fini"));
        }
        self.with_reading(|r| {
            for id in ids {
                out.push(r.retarded(receiver, t_tdb_s, *id, iterations)?);
            }
            Ok(())
        })
    }
}
