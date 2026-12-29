//! Snapshot et codec binaire de la région analytique (enfant de `analytic.rs` : voit ses éléments privés).

use std::any::Any;

use pandora_model::{Fidelity, StateVector};
use pandora_sim::codec::{ByteReader, put_bool, put_f64, put_f64s, put_u64, put_usize};
use pandora_sim::hyperbola::Arrival;
use pandora_sim::{ConicElements, SimError};

use super::group::{AnalyticGroup, GroupState, check_layout};
use super::{AnalyticRegion, Hyperbola, Slot};
use crate::error::WorldError;
use crate::region::{PropagatorSnapshot, RebuildContext, RegionPropagator};

#[derive(Debug, Clone)]
pub(super) struct AnalyticSnapshot(pub(super) AnalyticRegion);

/// Codec ("analytic-region", VERSION 2, lot 4b : le résidu `delta_B` de chaque système est écrit entre les lunes et la conique) : `time_tdb_s` (`f64`), `primary` (`u64`), GM (effectif `u64`, puis les `f64`),
/// emplacements (effectif `u64`, puis une étiquette `u64` : 0 primaire = `state` (6 `f64`) et `epoch_tdb_s`, 1 orbiteur =
/// les 8 `f64` de `ConicElements`, 2 planète d'un système = rang du système `u64`, 3 lune = rang du système `u64` et les 8
/// `f64` de ses éléments), `readable_from_tdb_s` (option : `u8`, puis `f64`), puis, FACULTATIF (lot 1d d'E1.2, absent sans
/// système) : effectif des systèmes `u64`, et pour chacun la planète `u64`, l'effectif des lunes `u64`, les lunes `u64`, le résidu
/// `delta_B` (`f64`) et les 8 `f64` de la conique du barycentre.
pub(crate) const CODEC: &str = "analytic-region";
pub(crate) const CODEC_VERSION: u32 = 2;

/// Version écrite quand un orbiteur est non lié (étiquette 4 : les 8 `f64` de son hyperbole) ; sinon les octets de la 2.
pub(crate) const VERSION_WITH_UNBOUND: u32 = 3;

/// `v_inf`, longitude, latitude, `q`, temps depuis le périastre, côté, instant de ce temps, `mu` : octets et hachage.
pub(super) fn hyperbola_values(h: &Hyperbola) -> [f64; 8] {
    let a = &h.arrival;
    [
        a.v_inf_m_per_s,
        a.source_longitude_rad,
        a.source_latitude_rad,
        a.periapsis_m,
        a.since_periapsis_s,
        a.side_rad,
        h.epoch_tdb_s,
        h.mu_m3_per_s2,
    ]
}

fn read_hyperbola(r: &mut ByteReader<'_>) -> Result<Hyperbola, SimError> {
    let v = r.f64_array::<8>("hyperbole")?;
    let h = Hyperbola {
        arrival: Arrival {
            v_inf_m_per_s: v[0],
            source_longitude_rad: v[1],
            source_latitude_rad: v[2],
            periapsis_m: v[3],
            since_periapsis_s: v[4],
            side_rad: v[5],
        },
        epoch_tdb_s: v[6],
        mu_m3_per_s2: v[7],
    };
    if h.is_valid() {
        Ok(h)
    } else {
        Err(SimError::Invalid(
            "région analytique : hyperbole refusée".into(),
        ))
    }
}

/// Version d'avant le lot 4b (conique du barycentre sans `delta_B`) : refusée avec un message clair, jamais lue.
pub(crate) const VERSION_BEFORE_4B: u32 = 1;

fn put_elements(out: &mut Vec<u8>, e: &ConicElements) {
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

fn read_elements(r: &mut ByteReader<'_>) -> Result<ConicElements, SimError> {
    let v = r.f64_array::<8>("éléments")?;
    Ok(ConicElements {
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
                    put_elements(out, e);
                }
                Slot::Unbound(h) => {
                    put_u64(out, 4);
                    put_f64s(out, &hyperbola_values(h));
                }
                Slot::Planet { group } => {
                    put_u64(out, 2);
                    put_usize(out, *group);
                }
                Slot::Moon { group, elements } => {
                    put_u64(out, 3);
                    put_usize(out, *group);
                    put_elements(out, elements);
                }
            }
        }
        put_bool(out, r.readable_from_tdb_s.is_some());
        if let Some(t) = r.readable_from_tdb_s {
            put_f64(out, t);
        }
        // Section des systèmes (lot 1d d'E1.2) : absente sans système, donc octets de la version 1 inchangés.
        if !r.groups.is_empty() {
            put_usize(out, r.groups.len());
            for g in &r.groups {
                put_usize(out, g.layout.planet);
                put_usize(out, g.layout.moons.len());
                for m in &g.layout.moons {
                    put_usize(out, *m);
                }
                put_f64(out, g.layout.residual_gm_m3_per_s2);
                put_elements(out, &g.barycentre);
            }
        }
    }

    fn decode_from(r: &mut ByteReader<'_>, unbound: bool) -> Result<Self, SimError> {
        let time_tdb_s = r.f64("time_tdb_s")?;
        let primary = r.index("primaire")?;
        let n_gm = r.count(8, "GM")?;
        let gm_m3_per_s2 = r.f64_vec(n_gm, "GM")?;
        // Plus petit emplacement : la planète d'un système, étiquette et rang (le primaire : étiquette et 7 `f64`).
        let n_slots = r.count(8 + 8, "emplacements")?;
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
                1 => Slot::Orbiter(read_elements(r)?),
                2 => Slot::Planet {
                    group: r.index("système")?,
                },
                3 => Slot::Moon {
                    group: r.index("système")?,
                    elements: read_elements(r)?,
                },
                4 if unbound => Slot::Unbound(read_hyperbola(r)?),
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
        let mut groups = Vec::new();
        if r.remaining() > 0 {
            let n_groups = r.count(8 + 8 + 8 + 8 * 8, "systèmes")?;
            for _ in 0..n_groups {
                let planet = r.index("planète")?;
                let n_moons = r.count(8, "lunes")?;
                let moons = (0..n_moons)
                    .map(|_| r.index("lune"))
                    .collect::<Result<Vec<_>, _>>()?;
                let residual_gm_m3_per_s2 = r.f64("résidu")?;
                if !residual_gm_m3_per_s2.is_finite() {
                    return Err(SimError::Invalid(
                        "région analytique : résidu de GM non fini".into(),
                    ));
                }
                groups.push(GroupState {
                    layout: AnalyticGroup {
                        planet,
                        moons,
                        residual_gm_m3_per_s2,
                    },
                    barycentre: read_elements(r)?,
                });
            }
        }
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
        if unbound && !slots.iter().any(|s| matches!(s, Slot::Unbound(_))) {
            return bad("version 3 sans orbite non liée");
        }
        let layout: Vec<AnalyticGroup> = groups.iter().map(|g| g.layout.clone()).collect();
        if check_layout(primary, &gm_m3_per_s2, &layout).is_err() {
            return bad("système incohérent");
        }
        let placed = groups.iter().enumerate().all(|(index, g)| {
            matches!(slots[g.layout.planet], Slot::Planet { group } if group == index)
                && g.layout
                    .moons
                    .iter()
                    .all(|m| matches!(slots[*m], Slot::Moon { group, .. } if group == index))
        });
        let in_groups: usize = groups.iter().map(|g| 1 + g.layout.moons.len()).sum();
        let tagged = slots
            .iter()
            .filter(|s| matches!(s, Slot::Planet { .. } | Slot::Moon { .. }))
            .count();
        if !placed || in_groups != tagged {
            return bad("emplacements des systèmes incohérents");
        }
        Ok(Self(AnalyticRegion {
            time_tdb_s,
            primary,
            gm_m3_per_s2,
            slots,
            groups,
            readable_from_tdb_s,
        }))
    }
}

/// Décode un snapshot de région analytique (version déjà contrôlée par l'appelant).
pub(crate) fn decode_snapshot(
    r: &mut ByteReader<'_>,
) -> Result<Box<dyn PropagatorSnapshot>, SimError> {
    Ok(Box::new(AnalyticSnapshot::decode_from(r, false)?))
}

/// Comme [`decode_snapshot`], pour la version 3.
pub(crate) fn decode_snapshot_with_unbound(
    r: &mut ByteReader<'_>,
) -> Result<Box<dyn PropagatorSnapshot>, SimError> {
    Ok(Box::new(AnalyticSnapshot::decode_from(r, true)?))
}

impl AnalyticSnapshot {
    /// Le résidu `delta_B` de chaque système est celui du jeu de données courant (`lunes-et-aplatissement.md` § 4.2, règle 6 : constant,
    /// fixé par les données), au bit près : un fichier falsifié ou fait d'un autre jeu est refusé, comme `check_barycentre_gm` pour le
    /// niveau N-corps. Sans `local_ids` (snapshot en mémoire, tests) : aucun contrôle ; avec, un système sans rang dans le jeu de
    /// données ne peut porter qu'un résidu nul.
    fn check_residuals(&self, ctx: &RebuildContext) -> Result<(), WorldError> {
        if ctx.local_ids.is_empty() {
            return Ok(());
        }
        for g in &self.0.groups {
            let residual = g.layout.residual_gm_m3_per_s2;
            let want = ctx
                .local_ids
                .get(g.layout.planet)
                .and_then(|id| {
                    let systems = ctx.systems.as_ref()?;
                    systems
                        .system_of_planet(*id)
                        .map(|r| systems.defs[r].residual_gm_m3_per_s2)
                })
                .unwrap_or(0.0);
            if residual.to_bits() != want.to_bits() {
                return Err(WorldError::Sim(SimError::Invalid(format!(
                    "région analytique : résidu de GM {residual} du système de la planète locale {} différent de celui du jeu de données ({want})",
                    g.layout.planet
                ))));
            }
        }
        Ok(())
    }
}

impl PropagatorSnapshot for AnalyticSnapshot {
    fn codec(&self) -> Option<(&'static str, u32)> {
        let unbound = self.0.slots.iter().any(|s| matches!(s, Slot::Unbound(_)));
        let version = if unbound {
            VERSION_WITH_UNBOUND
        } else {
            CODEC_VERSION
        };
        Some((CODEC, version))
    }

    fn encode(&self, out: &mut Vec<u8>) {
        self.encode_into(out);
    }

    fn fidelity(&self) -> Option<Fidelity> {
        Some(Fidelity::Analytic)
    }

    fn instantiate(&self, ctx: &RebuildContext) -> Result<Box<dyn RegionPropagator>, WorldError> {
        self.check_residuals(ctx)?;
        Ok(Box::new(self.0.clone()))
    }

    fn bytes(&self) -> usize {
        std::mem::size_of::<AnalyticRegion>()
            + self.0.slots.len() * (std::mem::size_of::<Slot>() + std::mem::size_of::<f64>())
            + self.0.groups.len() * std::mem::size_of::<GroupState>()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[cfg(test)]
mod residual_tests;
