//! Région analytique : `ConicElements` par objet autour du primaire (lot P7, ADR-0013, ENF-22).
//!
//! Règles (`docs/physics/modele-dynamique.md`, section régions analytiques) :
//! - chaque orbiteur décrit une **conique relative au primaire** de GM `GM_primaire + GM_objet` (mouvement relatif
//!   exact du problème à deux corps) ; aucune interaction mutuelle, aucune force entre régions (ADR-0013 option A) ;
//! - le primaire se déplace en ligne droite à la vitesse du **barycentre de la région** `Σ GMᵢ vᵢ / Σ GMᵢ` (calculée à
//!   la construction), pas à sa vitesse instantanée, qui contient son mouvement de reflet : ce reflet est ignoré
//!   (limite documentée) ;
//! - orbites liées seulement (`sim::kepler`) : un état hyperbolique est refusé, jamais converti en silence.
//!
//! Indices locaux : ceux du monde (un indice par objet de la région, dans l'ordre fourni). `AddObject` ajoute en fin ;
//! `RemoveObject` décale les suivants comme `Vec::remove`. Tout changement (`SetState`, `SetProperty` de GM,
//! `AddObject`, `RemoveObject`) **ré-ancre** la région à son instant courant, tout ou rien : l'état absolu de chaque
//! objet est conservé, les éléments sont recalculés (saut <= TOL-41), erreur explicite et aucune modification si une
//! orbite devient non liée.

use std::any::Any;
use std::sync::Arc;

use pandora_events::Change;
use pandora_model::{Fidelity, ModelId, StateVector, keys};
use pandora_sim::codec::{ByteReader, put_bool, put_f64, put_f64s, put_u64, put_usize};
use pandora_sim::{ConicElements, Contact, SimError, elements_from_state, state_from_elements};

use super::read_view::CopyView;
use super::{
    PropagatorSnapshot, RebuildContext, RegionPropagator, RegionReadView, check_advance,
    check_finite_state, hash_f64, hash_state, hash_u64, invalid,
};
use crate::error::WorldError;

/// Identifiant de modèle publié dans `SelectedState::model` (badge « dérivé »).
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
}

#[derive(Debug, Clone, PartialEq)]
pub struct AnalyticRegion {
    time_tdb_s: f64,
    primary: usize,
    /// GM de chaque objet local (m³/s²) ; celui du primaire est strictement positif.
    gm_m3_per_s2: Vec<f64>,
    slots: Vec<Slot>,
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

/// GM d'un objet : refus d'une valeur non finie ou négative.
fn checked_gm(value: f64) -> Result<f64, WorldError> {
    if value.is_finite() && value >= 0.0 {
        Ok(value)
    } else {
        Err(invalid("région analytique : GM négatif ou non fini"))
    }
}

/// Nouveaux emplacements à partir des états absolus à l'instant `t` : primaire à `abs[primary]` avec la vitesse
/// `drift_velocity`, orbiteurs en éléments relatifs de GM `GM_primaire + GM_objet`.
fn anchor(
    t_tdb_s: f64,
    primary: usize,
    gm: &[f64],
    abs: &[StateVector],
    drift_velocity: [f64; 3],
) -> Result<Vec<Slot>, WorldError> {
    let gm_primary = gm[primary];
    if !(gm_primary.is_finite() && gm_primary > 0.0) {
        return Err(invalid(
            "région analytique : GM du primaire non strictement positif",
        ));
    }
    let primary_position = abs[primary].position_m;
    let mut slots = Vec::with_capacity(abs.len());
    for (i, s) in abs.iter().enumerate() {
        slots.push(if i == primary {
            Slot::Primary {
                state: StateVector {
                    position_m: primary_position,
                    velocity_m_per_s: drift_velocity,
                },
                epoch_tdb_s: t_tdb_s,
            }
        } else {
            Slot::Orbiter(
                elements_from_state(
                    subtract(s.position_m, primary_position),
                    subtract(s.velocity_m_per_s, abs[primary].velocity_m_per_s),
                    gm_primary + gm[i],
                    t_tdb_s,
                )
                .map_err(sim_error)?,
            )
        });
    }
    Ok(slots)
}

impl AnalyticRegion {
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
        let slots = anchor(t0_tdb_s, primary_local, &gm_m3_per_s2, &states, drift)?;
        Ok(Self {
            time_tdb_s: t0_tdb_s,
            primary: primary_local,
            gm_m3_per_s2,
            slots,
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
            Slot::Orbiter(_) => StateVector {
                position_m: [0.0; 3],
                velocity_m_per_s: [0.0; 3],
            },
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
    ) -> Result<(), WorldError> {
        let slots = anchor(self.time_tdb_s, primary, &gm, &abs, drift_velocity)?;
        (self.slots, self.gm_m3_per_s2, self.primary) = (slots, gm, primary);
        Ok(())
    }

    fn drift_velocity(&self) -> [f64; 3] {
        self.primary_state_at(self.time_tdb_s).velocity_m_per_s
    }
}

#[derive(Debug, Clone)]
struct AnalyticSnapshot(AnalyticRegion);

/// Codec ("analytic-region", VERSION 1) : `time_tdb_s` (`f64`), `primary` (`u64`), GM (effectif `u64`, puis les `f64`),
/// emplacements (effectif `u64`, puis une étiquette `u64` : 0 primaire = `state` (6 `f64`) et `epoch_tdb_s`, 1 orbiteur =
/// les 8 `f64` de `ConicElements`), `readable_from_tdb_s` (option : `u8`, puis `f64`).
pub(crate) const CODEC: &str = "analytic-region";
pub(crate) const CODEC_VERSION: u32 = 1;

impl AnalyticSnapshot {
    fn encode_into(&self, out: &mut Vec<u8>) {
        let r = &self.0;
        put_f64(out, r.time_tdb_s);
        put_usize(out, r.primary);
        put_usize(out, r.gm_m3_per_s2.len());
        put_f64s(out, &r.gm_m3_per_s2);
        put_usize(out, r.slots.len());
        for slot in &r.slots {
            match slot {
                Slot::Primary { state, epoch_tdb_s } => {
                    put_u64(out, 0);
                    put_f64s(out, &state.position_m);
                    put_f64s(out, &state.velocity_m_per_s);
                    put_f64(out, *epoch_tdb_s);
                }
                Slot::Orbiter(e) => {
                    put_u64(out, 1);
                    put_f64s(
                        out,
                        &[
                            e.a_m,
                            e.e,
                            e.i_rad,
                            e.raan_rad,
                            e.arg_periapsis_rad,
                            e.mean_anomaly_at_epoch_rad,
                            e.epoch_tdb_s,
                            e.mu_m3_per_s2,
                        ],
                    );
                }
            }
        }
        put_bool(out, r.readable_from_tdb_s.is_some());
        if let Some(t) = r.readable_from_tdb_s {
            put_f64(out, t);
        }
    }

    fn decode_from(r: &mut ByteReader<'_>) -> Result<Self, SimError> {
        let time_tdb_s = r.f64("time_tdb_s")?;
        let primary = r.index("primaire")?;
        let n_gm = r.count(8, "GM")?;
        let gm_m3_per_s2 = r.f64_vec(n_gm, "GM")?;
        // Plus petit emplacement : le primaire, étiquette et 7 `f64` (l'orbiteur : étiquette et 8 `f64`).
        let n_slots = r.count(8 + 7 * 8, "emplacements")?;
        let mut slots = Vec::with_capacity(n_slots);
        for _ in 0..n_slots {
            slots.push(match r.u64("étiquette d'emplacement")? {
                0 => Slot::Primary {
                    state: StateVector {
                        position_m: r.f64_array::<3>("primaire.position")?,
                        velocity_m_per_s: r.f64_array::<3>("primaire.vitesse")?,
                    },
                    epoch_tdb_s: r.f64("primaire.epoch")?,
                },
                1 => {
                    let v = r.f64_array::<8>("éléments")?;
                    Slot::Orbiter(ConicElements {
                        a_m: v[0],
                        e: v[1],
                        i_rad: v[2],
                        raan_rad: v[3],
                        arg_periapsis_rad: v[4],
                        mean_anomaly_at_epoch_rad: v[5],
                        epoch_tdb_s: v[6],
                        mu_m3_per_s2: v[7],
                    })
                }
                other => {
                    return Err(SimError::Invalid(format!(
                        "étiquette d'emplacement {other} inconnue"
                    )));
                }
            });
        }
        let readable_from_tdb_s = if r.bool("lisible depuis")? {
            Some(r.f64("lisible depuis")?)
        } else {
            None
        };
        let bad = |m: &str| Err(SimError::Invalid(format!("région analytique : {m}")));
        if gm_m3_per_s2.len() != slots.len() || primary >= slots.len() {
            return bad("GM, emplacements et primaire incohérents");
        }
        if gm_m3_per_s2.iter().any(|g| *g < 0.0) || gm_m3_per_s2[primary] <= 0.0 {
            return bad("GM négatif ou primaire sans masse");
        }
        let consistent = slots
            .iter()
            .enumerate()
            .all(|(i, s)| matches!(s, Slot::Primary { .. }) == (i == primary));
        if !consistent {
            return bad("un seul emplacement primaire, à l'indice du primaire");
        }
        Ok(Self(AnalyticRegion {
            time_tdb_s,
            primary,
            gm_m3_per_s2,
            slots,
            readable_from_tdb_s,
        }))
    }
}

/// Décode un snapshot de région analytique (version déjà contrôlée par l'appelant).
pub(crate) fn decode_snapshot(
    r: &mut ByteReader<'_>,
) -> Result<Box<dyn PropagatorSnapshot>, SimError> {
    Ok(Box::new(AnalyticSnapshot::decode_from(r)?))
}

impl PropagatorSnapshot for AnalyticSnapshot {
    fn codec(&self) -> Option<(&'static str, u32)> {
        Some((CODEC, CODEC_VERSION))
    }

    fn encode(&self, out: &mut Vec<u8>) {
        self.encode_into(out);
    }

    fn fidelity(&self) -> Option<Fidelity> {
        Some(Fidelity::Analytic)
    }

    fn instantiate(&self, _ctx: &RebuildContext) -> Result<Box<dyn RegionPropagator>, WorldError> {
        Ok(Box::new(self.0.clone()))
    }

    fn bytes(&self) -> usize {
        std::mem::size_of::<AnalyticRegion>()
            + self.0.slots.len() * (std::mem::size_of::<Slot>() + std::mem::size_of::<f64>())
    }

    fn as_any(&self) -> &dyn Any {
        self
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
        // Région née d'un changement de niveau : pas de lecture avant `t_e` (comme l'anneau d'une région N-corps).
        if !t_tdb_s.is_finite() || self.readable_from_tdb_s.is_some_and(|from| t_tdb_s < from) {
            return Err(WorldError::OutOfRange(t_tdb_s));
        }
        let primary = self.primary_state_at(t_tdb_s);
        match self.slot(local)? {
            Slot::Primary { .. } => Ok(primary),
            Slot::Orbiter(el) => {
                let (r, v) = state_from_elements(el, t_tdb_s).map_err(sim_error)?;
                Ok(StateVector {
                    position_m: add(primary.position_m, r),
                    velocity_m_per_s: add(primary.velocity_m_per_s, v),
                })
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
            Change::SetFidelity { .. } => return Ok(()),
        }
        self.reanchor(abs, gm, primary, drift)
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
            }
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
