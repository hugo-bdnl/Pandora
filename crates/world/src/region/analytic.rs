//! Région analytique : `ConicElements` par objet autour du primaire (lot P7, ADR-0013, ENF-22).
//!
//! Règles (`docs/physics/modele-dynamique.md`, section régions analytiques) :
//! - chaque orbiteur décrit une **conique relative au primaire** de GM `GM_primaire + GM_objet` (mouvement relatif
//!   exact du problème à deux corps) ; aucune interaction mutuelle, aucune force entre régions (ADR-0013 option A) ;
//! - le primaire se déplace en ligne droite à la vitesse du **barycentre de la région** `Σ GMᵢ vᵢ / Σ GMᵢ` (calculée à
//!   la construction), pas à sa vitesse instantanée, qui contient son mouvement de reflet : ce reflet est ignoré
//!   (limite documentée) ;
//! - un orbiteur direct du primaire non lié suit son hyperbole (`unbound.rs`) ; lune, barycentre de système, parabole et
//!   trajectoire rectiligne sont refusés, jamais convertis en silence ;
//! - **systèmes planète + lunes** (lot 1d d'E1.2, ADR-0029 § 1, `lunes-et-aplatissement.md` § 8) : le primaire d'une lune est
//!   sa planète, pas le Soleil. Le barycentre `B` du système suit sa conique autour du Soleil (GM `GM_☉ + mu_S`), chaque lune
//!   sa conique planétocentrique (GM `mu_P' + mu_m`), et la planète `rho_P = - Somme (mu_m / mu_S) d_m` : `B` reste en
//!   `r_B(t)` exactement (à l'arrondi). Ni J2, ni marée solaire, ni 1PN (limites à afficher « non modélisé »).
//!
//! Indices locaux : ceux du monde (un indice par objet de la région, dans l'ordre fourni). `AddObject` ajoute en fin ;
//! `RemoveObject` décale les suivants comme `Vec::remove`. Tout changement (`SetState`, `SetProperty` de GM,
//! `AddObject`, `RemoveObject`) **ré-ancre** la région à son instant courant, tout ou rien : l'état absolu de chaque
//! objet est conservé, les éléments sont recalculés (saut <= TOL-41), erreur explicite et aucune modification si une
//! orbite devient non liée.

use std::sync::Arc;

use pandora_events::Change;
use pandora_model::{Fidelity, ModelId, StateVector, keys};
use pandora_sim::{ConicElements, Contact, elements_from_state, state_from_elements};

use super::read_view::CopyView;
use super::{
    PropagatorSnapshot, RegionPropagator, RegionReadView, check_advance, check_finite_state,
    hash_f64, hash_state, hash_u64, invalid,
};
use crate::error::WorldError;

/// Identifiant de modèle publié dans `SelectedState::model` (badge « dérivé »).
mod group;
mod snapshot;
mod unbound;

pub use group::AnalyticGroup;
pub(crate) use group::group_barycentre;
use group::{GroupState, check_layout, group_mu, weighted_state};
use snapshot::AnalyticSnapshot;
pub(crate) use snapshot::{
    CODEC, CODEC_VERSION, VERSION_BEFORE_4B, VERSION_WITH_UNBOUND, decode_snapshot,
    decode_snapshot_with_unbound,
};
use unbound::{DirectOrbit, Hyperbola, direct_orbit};

pub const MODEL_ID: &str = "kepler-conic";

#[derive(Debug, Clone, PartialEq)]
enum Slot {
    /// Primaire : mouvement rectiligne uniforme depuis `epoch_tdb_s`, à la vitesse `state.velocity_m_per_s` (celle du
    /// barycentre de la région).
    Primary {
        state: StateVector,
        epoch_tdb_s: f64,
    },
    Orbiter(ConicElements),
    /// Orbiteur direct non lié.
    Unbound(Hyperbola),
    /// Planète d'un système (groupe `group`) : `r_B + rho_P`, sans éléments propres.
    Planet {
        group: usize,
    },
    /// Lune d'un système (groupe `group`) : conique planétocentrique de GM `mu_P' + mu_m`.
    Moon {
        group: usize,
        elements: ConicElements,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct AnalyticRegion {
    time_tdb_s: f64,
    primary: usize,
    /// GM de chaque objet local (m³/s²) ; celui du primaire est strictement positif.
    gm_m3_per_s2: Vec<f64>,
    slots: Vec<Slot>,
    /// Systèmes planète + lunes (vide : aucune hiérarchie, bits d'avant le lot 1d d'E1.2).
    groups: Vec<GroupState>,
    /// Instant avant lequel la région ne sait rien rendre (région née d'un changement de niveau à `t_e`, ADR-0013 :
    /// pas de lecture à rebours du nouveau modèle). Hors du hachage D7 ; fait partie de la valeur, donc du snapshot.
    readable_from_tdb_s: Option<f64>,
}

fn sim_error(e: pandora_sim::SimError) -> WorldError {
    WorldError::Sim(e)
}

fn subtract(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn around(primary: StateVector, (r, v): ([f64; 3], [f64; 3])) -> StateVector {
    StateVector {
        position_m: add(primary.position_m, r),
        velocity_m_per_s: add(primary.velocity_m_per_s, v),
    }
}

/// GM d'un objet : refus d'une valeur non finie ou négative.
fn checked_gm(value: f64) -> Result<f64, WorldError> {
    if value.is_finite() && value >= 0.0 {
        Ok(value)
    } else {
        Err(invalid("région analytique : GM négatif ou non fini"))
    }
}

/// Nouveaux emplacements à partir des états absolus à l'instant `t` : primaire à `abs[primary]` avec la vitesse
/// `drift_velocity`, orbiteurs en éléments relatifs de GM `GM_primaire + GM_objet` ; pour chaque système de `layout`, le
/// barycentre en conique autour du primaire (GM `GM_primaire + mu_S + delta_B`, § 4.2 et § 8) et chaque lune en conique planétocentrique
/// (`mu_P' + mu_m`, éléments tirés de `r_m - r_P`).
fn anchor(
    t_tdb_s: f64,
    primary: usize,
    gm: &[f64],
    abs: &[StateVector],
    drift_velocity: [f64; 3],
    layout: &[AnalyticGroup],
) -> Result<(Vec<Slot>, Vec<GroupState>), WorldError> {
    let gm_primary = gm[primary];
    if !(gm_primary.is_finite() && gm_primary > 0.0) {
        return Err(invalid(
            "région analytique : GM du primaire non strictement positif",
        ));
    }
    check_layout(primary, gm, layout)?;
    let primary_position = abs[primary].position_m;
    let mut placed: Vec<Option<Slot>> = vec![None; abs.len()];
    let mut groups = Vec::with_capacity(layout.len());
    for (index, g) in layout.iter().enumerate() {
        let mu_s = group_mu(gm, g);
        let members: Vec<usize> = std::iter::once(g.planet)
            .chain(g.moons.iter().copied())
            .collect();
        let b = weighted_state(gm, abs, &members, mu_s);
        let barycentre = elements_from_state(
            subtract(b.position_m, primary_position),
            subtract(b.velocity_m_per_s, abs[primary].velocity_m_per_s),
            gm_primary + mu_s + g.residual_gm_m3_per_s2,
            t_tdb_s,
        )
        .map_err(sim_error)?;
        placed[g.planet] = Some(Slot::Planet { group: index });
        for m in &g.moons {
            let elements = elements_from_state(
                subtract(abs[*m].position_m, abs[g.planet].position_m),
                subtract(abs[*m].velocity_m_per_s, abs[g.planet].velocity_m_per_s),
                gm[g.planet] + gm[*m],
                t_tdb_s,
            )
            .map_err(sim_error)?;
            placed[*m] = Some(Slot::Moon {
                group: index,
                elements,
            });
        }
        groups.push(GroupState {
            layout: g.clone(),
            barycentre,
        });
    }
    let mut slots = Vec::with_capacity(abs.len());
    for (i, s) in abs.iter().enumerate() {
        slots.push(match placed[i].take() {
            Some(slot) => slot,
            None if i == primary => Slot::Primary {
                state: StateVector {
                    position_m: primary_position,
                    velocity_m_per_s: drift_velocity,
                },
                epoch_tdb_s: t_tdb_s,
            },
            None => match direct_orbit(
                subtract(s.position_m, primary_position),
                subtract(s.velocity_m_per_s, abs[primary].velocity_m_per_s),
                gm_primary + gm[i],
                t_tdb_s,
            )
            .map_err(sim_error)?
            {
                DirectOrbit::Ellipse(elements) => Slot::Orbiter(elements),
                DirectOrbit::Hyperbola(hyperbola) => Slot::Unbound(hyperbola),
            },
        });
    }
    Ok((slots, groups))
}

impl AnalyticRegion {
    /// Un orbiteur direct d'état relatif `(r, v)` au primaire a-t-il une orbite que la région sait porter ?
    pub(crate) fn carries_direct_orbit(
        r_m: [f64; 3],
        v_m_per_s: [f64; 3],
        mu_m3_per_s2: f64,
        t_tdb_s: f64,
    ) -> bool {
        direct_orbit(r_m, v_m_per_s, mu_m3_per_s2, t_tdb_s).is_ok()
    }

    /// Région dont les orbiteurs sont sans masse : équivaut à `with_masses` avec un GM nul pour chacun.
    pub fn new(
        t0_tdb_s: f64,
        primary_local: usize,
        mu_primary_m3_per_s2: f64,
        states: Vec<StateVector>,
    ) -> Result<Self, WorldError> {
        let mut gm = vec![0.0; states.len()];
        if let Some(slot) = gm.get_mut(primary_local) {
            *slot = mu_primary_m3_per_s2;
        }
        Self::with_masses(t0_tdb_s, primary_local, gm, states)
    }

    /// Région à l'instant `t0_tdb_s`. `gm_m3_per_s2[i]` et `states[i]` décrivent l'objet local `i` ; `primary_local`
    /// est le primaire (GM > 0). Chaque autre objet devient une orbite osculatrice de GM `GM_primaire + GM_objet` ;
    /// la vitesse du mouvement rectiligne du primaire est celle du barycentre `Σ GMᵢ vᵢ / Σ GMᵢ`. Erreur : entrée non
    /// finie, GM négatif, GM du primaire non strictement positif, primaire hors liste, tailles différentes, objet
    /// confondu avec le primaire, orbite non liée.
    pub fn with_masses(
        t0_tdb_s: f64,
        primary_local: usize,
        gm_m3_per_s2: Vec<f64>,
        states: Vec<StateVector>,
    ) -> Result<Self, WorldError> {
        Self::with_groups(t0_tdb_s, primary_local, gm_m3_per_s2, states, &[])
    }

    /// Comme [`Self::with_masses`], avec des systèmes planète + lunes (`groups`, indices locaux) : la conique d'une lune est
    /// planétocentrique et celle du barycentre du système héliocentrique (voir le module). Erreur supplémentaire : structure
    /// de système invalide (indice absent ou répété, planète sans GM, système sans lune).
    pub fn with_groups(
        t0_tdb_s: f64,
        primary_local: usize,
        gm_m3_per_s2: Vec<f64>,
        states: Vec<StateVector>,
        groups: &[AnalyticGroup],
    ) -> Result<Self, WorldError> {
        if !t0_tdb_s.is_finite() {
            return Err(WorldError::OutOfRange(t0_tdb_s));
        }
        if gm_m3_per_s2.len() != states.len() {
            return Err(invalid("région analytique : un GM par objet est requis"));
        }
        if primary_local >= states.len() {
            return Err(invalid(
                "région analytique : primaire absent de la liste d'objets",
            ));
        }
        states.iter().try_for_each(check_finite_state)?;
        gm_m3_per_s2
            .iter()
            .try_for_each(|g| checked_gm(*g).map(drop))?;
        if gm_m3_per_s2[primary_local] <= 0.0 {
            return Err(invalid(
                "région analytique : GM du primaire non strictement positif",
            ));
        }
        let total: f64 = gm_m3_per_s2.iter().sum();
        let mut momentum = [0.0; 3];
        for (g, s) in gm_m3_per_s2.iter().zip(&states) {
            for (p, v) in momentum.iter_mut().zip(s.velocity_m_per_s) {
                *p += g * v;
            }
        }
        let drift = momentum.map(|p| p / total);
        let (slots, groups) = anchor(
            t0_tdb_s,
            primary_local,
            &gm_m3_per_s2,
            &states,
            drift,
            groups,
        )?;
        Ok(Self {
            time_tdb_s: t0_tdb_s,
            primary: primary_local,
            gm_m3_per_s2,
            slots,
            groups,
            readable_from_tdb_s: None,
        })
    }

    /// La région née d'un changement de niveau à `t_e` n'est lisible qu'à partir de `t_e` (`earliest_readable_tdb_s`).
    #[must_use]
    pub fn readable_from(mut self, t_tdb_s: f64) -> Self {
        self.readable_from_tdb_s = Some(t_tdb_s);
        self
    }

    fn primary_state_at(&self, t_tdb_s: f64) -> StateVector {
        match &self.slots[self.primary] {
            Slot::Primary { state, epoch_tdb_s } => {
                let dt = t_tdb_s - epoch_tdb_s;
                StateVector {
                    position_m: [0, 1, 2]
                        .map(|k| state.position_m[k] + state.velocity_m_per_s[k] * dt),
                    velocity_m_per_s: state.velocity_m_per_s,
                }
            }
            // L'invariant « `slots[primary]` est `Primary` » est tenu par tous les constructeurs et `apply`.
            Slot::Orbiter(_) | Slot::Unbound(_) | Slot::Planet { .. } | Slot::Moon { .. } => {
                StateVector {
                    position_m: [0.0; 3],
                    velocity_m_per_s: [0.0; 3],
                }
            }
        }
    }

    fn slot(&self, local: usize) -> Result<&Slot, WorldError> {
        self.slots
            .get(local)
            .ok_or_else(|| invalid(format!("région analytique : indice local {local} absent")))
    }

    fn require_local(&self, local: Option<usize>) -> Result<usize, WorldError> {
        let i = local.ok_or_else(|| invalid("région analytique : indice local requis"))?;
        self.slot(i)?;
        Ok(i)
    }

    /// États absolus de tous les objets à l'instant courant de la région.
    fn absolute_states(&self) -> Result<Vec<StateVector>, WorldError> {
        (0..self.slots.len())
            .map(|k| self.state(k, self.time_tdb_s))
            .collect()
    }

    /// Ré-ancre la région à l'instant courant (tout ou rien) : rien n'est modifié si une orbite devient non liée.
    fn reanchor(
        &mut self,
        abs: Vec<StateVector>,
        gm: Vec<f64>,
        primary: usize,
        drift_velocity: [f64; 3],
        layout: &[AnalyticGroup],
    ) -> Result<(), WorldError> {
        let (slots, groups) = anchor(self.time_tdb_s, primary, &gm, &abs, drift_velocity, layout)?;
        (self.slots, self.groups, self.gm_m3_per_s2, self.primary) = (slots, groups, gm, primary);
        Ok(())
    }

    fn drift_velocity(&self) -> [f64; 3] {
        self.primary_state_at(self.time_tdb_s).velocity_m_per_s
    }

    /// Les systèmes planète + lunes de la région (indices locaux).
    #[must_use]
    pub fn layout(&self) -> Vec<AnalyticGroup> {
        self.groups.iter().map(|g| g.layout.clone()).collect()
    }

    /// État du barycentre du système `group` à `t_tdb_s` : le primaire en mouvement rectiligne plus la conique du barycentre.
    ///
    /// # Errors
    /// Système absent, instant non lisible ou non fini, échec de la conique.
    pub fn barycentre_state(&self, group: usize, t_tdb_s: f64) -> Result<StateVector, WorldError> {
        self.check_readable(t_tdb_s)?;
        self.barycentre_at(self.group(group)?, t_tdb_s)
    }

    fn group(&self, group: usize) -> Result<&GroupState, WorldError> {
        self.groups
            .get(group)
            .ok_or_else(|| invalid(format!("région analytique : système {group} absent")))
    }

    fn check_readable(&self, t_tdb_s: f64) -> Result<(), WorldError> {
        // Région née d'un changement de niveau : pas de lecture avant `t_e` (comme l'anneau d'une région N-corps).
        if !t_tdb_s.is_finite() || self.readable_from_tdb_s.is_some_and(|from| t_tdb_s < from) {
            return Err(WorldError::OutOfRange(t_tdb_s));
        }
        Ok(())
    }

    fn barycentre_at(&self, g: &GroupState, t_tdb_s: f64) -> Result<StateVector, WorldError> {
        let primary = self.primary_state_at(t_tdb_s);
        let (r, v) = state_from_elements(&g.barycentre, t_tdb_s).map_err(sim_error)?;
        Ok(StateVector {
            position_m: add(primary.position_m, r),
            velocity_m_per_s: add(primary.velocity_m_per_s, v),
        })
    }

    /// Positions et vitesses planétocentriques `d_m` des lunes du système, puis `rho_P = - Somme (mu_m / mu_S) d_m`
    /// (lunes-et-aplatissement.md § 8), à `t_tdb_s`. Rend `(rho_P, d)` ; `d[k]` est la lune `layout.moons[k]`.
    fn planetocentric(
        &self,
        g: &GroupState,
        t_tdb_s: f64,
    ) -> Result<(StateVector, Vec<StateVector>), WorldError> {
        let mu_s = group_mu(&self.gm_m3_per_s2, &g.layout);
        let mut rho_p = StateVector {
            position_m: [0.0; 3],
            velocity_m_per_s: [0.0; 3],
        };
        let mut d = Vec::with_capacity(g.layout.moons.len());
        for m in &g.layout.moons {
            let Slot::Moon { elements, .. } = self.slot(*m)? else {
                return Err(invalid("région analytique : lune sans éléments"));
            };
            let (r, v) = state_from_elements(elements, t_tdb_s).map_err(sim_error)?;
            let weight = self.gm_m3_per_s2[*m] / mu_s;
            for k in 0..3 {
                rho_p.position_m[k] -= weight * r[k];
                rho_p.velocity_m_per_s[k] -= weight * v[k];
            }
            d.push(StateVector {
                position_m: r,
                velocity_m_per_s: v,
            });
        }
        Ok((rho_p, d))
    }

    /// État absolu du membre `local` d'un système : `r_B + rho_P` (planète), `r_B + rho_P + d_m` (lune).
    fn member_state(
        &self,
        group: usize,
        local: usize,
        t_tdb_s: f64,
    ) -> Result<StateVector, WorldError> {
        let g = self.group(group)?;
        let b = self.barycentre_at(g, t_tdb_s)?;
        let (rho_p, d) = self.planetocentric(g, t_tdb_s)?;
        let planet = StateVector {
            position_m: add(b.position_m, rho_p.position_m),
            velocity_m_per_s: add(b.velocity_m_per_s, rho_p.velocity_m_per_s),
        };
        if local == g.layout.planet {
            return Ok(planet);
        }
        let k = g
            .layout
            .moons
            .iter()
            .position(|m| *m == local)
            .ok_or_else(|| invalid("région analytique : lune absente de son système"))?;
        Ok(StateVector {
            position_m: add(planet.position_m, d[k].position_m),
            velocity_m_per_s: add(planet.velocity_m_per_s, d[k].velocity_m_per_s),
        })
    }

    /// Structure des systèmes après le retrait de l'objet local `removed` : un système dont la planète est retirée, ou qui n'a
    /// plus de lune, disparaît (ses autres membres redeviennent des orbiteurs du primaire) ; les indices suivants reculent.
    fn layout_without(&self, removed: usize) -> Vec<AnalyticGroup> {
        let shift = |i: usize| if i > removed { i - 1 } else { i };
        self.groups
            .iter()
            .filter_map(|g| {
                let l = &g.layout;
                let moons: Vec<usize> = l
                    .moons
                    .iter()
                    .filter(|m| **m != removed)
                    .map(|m| shift(*m))
                    .collect();
                (l.planet != removed && !moons.is_empty()).then(|| AnalyticGroup {
                    planet: shift(l.planet),
                    moons,
                    residual_gm_m3_per_s2: l.residual_gm_m3_per_s2,
                })
            })
            .collect()
    }
}

fn hash_elements(h: &mut sha2::Sha256, el: &ConicElements) {
    for v in [
        el.a_m,
        el.e,
        el.i_rad,
        el.raan_rad,
        el.arg_periapsis_rad,
        el.mean_anomaly_at_epoch_rad,
        el.epoch_tdb_s,
        el.mu_m3_per_s2,
    ] {
        hash_f64(h, v);
    }
}

impl RegionPropagator for AnalyticRegion {
    fn fidelity(&self) -> Fidelity {
        Fidelity::Analytic
    }

    fn model(&self) -> ModelId {
        ModelId(MODEL_ID.to_owned())
    }

    fn time_tdb_s(&self) -> f64 {
        self.time_tdb_s
    }

    fn advance_to(&mut self, t_tdb_s: f64) -> Result<Vec<Contact>, WorldError> {
        check_advance(self.time_tdb_s, t_tdb_s)?;
        self.time_tdb_s = t_tdb_s;
        Ok(Vec::new())
    }

    fn state(&self, local: usize, t_tdb_s: f64) -> Result<StateVector, WorldError> {
        self.check_readable(t_tdb_s)?;
        let primary = self.primary_state_at(t_tdb_s);
        match self.slot(local)? {
            Slot::Primary { .. } => Ok(primary),
            Slot::Planet { group } | Slot::Moon { group, .. } => {
                self.member_state(*group, local, t_tdb_s)
            }
            Slot::Orbiter(el) => {
                let relative = state_from_elements(el, t_tdb_s).map_err(sim_error)?;
                Ok(around(primary, relative))
            }
            Slot::Unbound(h) => {
                let relative = h.relative_state(t_tdb_s).map_err(sim_error)?;
                Ok(around(primary, relative))
            }
        }
    }

    /// `SetState` : l'état donné (repère de la région) est repris à l'instant courant, saut nul ; pour le primaire,
    /// sa vitesse devient celle du mouvement rectiligne de la région et les orbiteurs gardent leur état absolu.
    /// `SetProperty` sur le GM d'un objet : nouveau GM, orbites recalculées à état continu. `AddObject` avec état :
    /// nouvel objet en fin de liste (GM = propriété `gm`, 0 si absente). `RemoveObject` : refusé pour le primaire,
    /// sinon décalage des indices. Les autres propriétés et `SetFidelity` n'ont pas d'effet (le monde gère le niveau).
    fn apply(&mut self, change: &Change, local: Option<usize>) -> Result<(), WorldError> {
        let mut abs = self.absolute_states()?;
        let mut gm = self.gm_m3_per_s2.clone();
        let mut primary = self.primary;
        let mut drift = self.drift_velocity();
        let mut layout = self.layout();
        match change {
            Change::SetState { state, .. } => {
                check_finite_state(state)?;
                let i = self.require_local(local)?;
                abs[i] = *state;
                if i == primary {
                    drift = state.velocity_m_per_s;
                }
            }
            Change::AddObject {
                object,
                state: Some(state),
            } => {
                check_finite_state(state)?;
                let value = object
                    .properties
                    .get(&pandora_model::PropertyKey::new(keys::GM))
                    .map_or(0.0, |q| q.value_si);
                gm.push(checked_gm(value)?);
                abs.push(*state);
            }
            Change::AddObject { state: None, .. } => {
                return Err(invalid(
                    "région analytique : un objet ajouté doit porter un état",
                ));
            }
            Change::RemoveObject { .. } => {
                let i = self.require_local(local)?;
                if i == primary {
                    return Err(invalid(
                        "région analytique : retrait du primaire non pris en charge",
                    ));
                }
                layout = self.layout_without(i);
                abs.remove(i);
                gm.remove(i);
                if i < primary {
                    primary -= 1;
                }
            }
            Change::SetProperty { key, quantity, .. } => {
                if key.0 != keys::GM {
                    return Ok(());
                }
                let i = self.require_local(local)?;
                gm[i] = checked_gm(quantity.value_si)?;
            }
            Change::SetFidelity { .. } | Change::Suspend { .. } => return Ok(()),
            Change::AddRegion { .. } => return Err(invalid("AddRegion relève du monde")),
            Change::SetCategory { .. } | Change::Kick { .. } => {
                return Err(invalid("rupture et supernova : région N-corps seulement"));
            }
        }
        self.reanchor(abs, gm, primary, drift, &layout)
    }

    fn primary_local(&self) -> Option<usize> {
        Some(self.primary)
    }

    fn earliest_readable_tdb_s(&self) -> Option<f64> {
        self.readable_from_tdb_s
    }

    fn exact_states_at(&mut self, t_e_tdb_s: f64) -> Result<Vec<StateVector>, WorldError> {
        (0..self.slots.len())
            .map(|local| self.state(local, t_e_tdb_s))
            .collect()
    }

    fn snapshot(&self) -> Box<dyn PropagatorSnapshot> {
        Box::new(AnalyticSnapshot(self.clone()))
    }

    fn can_restore(&self, s: &dyn PropagatorSnapshot) -> Result<(), WorldError> {
        s.as_any()
            .downcast_ref::<AnalyticSnapshot>()
            .map(|_| ())
            .ok_or_else(|| invalid("snapshot d'un autre propagateur que la région analytique"))
    }

    fn restore(&mut self, s: &dyn PropagatorSnapshot) -> Result<(), WorldError> {
        let snapshot = s
            .as_any()
            .downcast_ref::<AnalyticSnapshot>()
            .ok_or_else(|| invalid("snapshot d'un autre propagateur que la région analytique"))?;
        *self = snapshot.0.clone();
        Ok(())
    }

    fn read_view(&self) -> Option<Arc<dyn RegionReadView>> {
        Some(Arc::new(CopyView {
            bytes: std::mem::size_of::<Self>()
                + self.slots.len() * std::mem::size_of::<Slot>()
                + self.groups.len() * std::mem::size_of::<GroupState>()
                + self.gm_m3_per_s2.len() * std::mem::size_of::<f64>(),
            region: self.clone(),
        }))
    }

    fn hash_into(&self, h: &mut sha2::Sha256) {
        sha2::Digest::update(h, b"pandora-analytic/2");
        hash_f64(h, self.time_tdb_s);
        hash_u64(h, self.primary as u64);
        hash_u64(h, self.slots.len() as u64);
        for g in &self.gm_m3_per_s2 {
            hash_f64(h, *g);
        }
        for slot in &self.slots {
            match slot {
                Slot::Primary { state, epoch_tdb_s } => {
                    sha2::Digest::update(h, [0_u8]);
                    hash_state(h, state);
                    hash_f64(h, *epoch_tdb_s);
                }
                Slot::Orbiter(el) => {
                    sha2::Digest::update(h, [1_u8]);
                    hash_elements(h, el);
                }
                Slot::Unbound(o) => {
                    sha2::Digest::update(h, [4_u8]);
                    for v in snapshot::hyperbola_values(o) {
                        hash_f64(h, v);
                    }
                }
                Slot::Planet { group } => {
                    sha2::Digest::update(h, [2_u8]);
                    hash_u64(h, *group as u64);
                }
                Slot::Moon { group, elements } => {
                    sha2::Digest::update(h, [3_u8]);
                    hash_u64(h, *group as u64);
                    hash_elements(h, elements);
                }
            }
        }
        // Systèmes : absents du hachage sans système (bits d'avant le lot 1d d'E1.2).
        for g in &self.groups {
            hash_u64(h, g.layout.planet as u64);
            hash_u64(h, g.layout.moons.len() as u64);
            for m in &g.layout.moons {
                hash_u64(h, *m as u64);
            }
            hash_elements(h, &g.barycentre);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st(position_m: [f64; 3], velocity_m_per_s: [f64; 3]) -> StateVector {
        StateVector {
            position_m,
            velocity_m_per_s,
        }
    }

    #[test]
    fn primary_moves_in_a_straight_line_and_orbiters_follow() {
        let mu = 1.2e20_f64;
        let r = 1.0e11_f64;
        let vc = (mu / r).sqrt();
        let region = AnalyticRegion::new(
            0.0,
            0,
            mu,
            vec![
                st([5.0, 0.0, 0.0], [1.0, 0.0, 0.0]),
                st([5.0 + r, 0.0, 0.0], [1.0, vc, 0.0]),
            ],
        )
        .unwrap();
        let p = region.state(0, 100.0).unwrap();
        assert_eq!(p.position_m, [105.0, 0.0, 0.0]);
        // L'orbiteur reste à la distance r du primaire.
        let o = region.state(1, 100.0).unwrap();
        let (dx, dy) = (
            o.position_m[0] - p.position_m[0],
            o.position_m[1] - p.position_m[1],
        );
        let d = (dx * dx + dy * dy).sqrt();
        assert!((d - r).abs() / r < 1.0e-10);
    }
}
