//! Codec de `NBodySnapshot<Ias15>` (ADR-0027 point 3, A-43, lot U4j). Écriture explicite, sans `serde` ; les états de
//! l'intégrateur et des masses-tests sont ceux des codecs de `pandora-sim` ([`pandora_sim::codec`]).
//!
//! Disposition ("nbody-ias15", VERSION 1), dans cet ordre :
//! 1. `time_tdb_s` (`f64`) : instant de la région à la prise du snapshot ;
//! 2. `Ias15Config` de l'intégrateur, `Ias15Snapshot` du massif, `TestMassSnapshot`, `StepParams`, `TestMassField`,
//!    `ForceModel` (chacun comme son codec) ;
//! 3. gabarit des corps massifs : effectif (`u64`), puis pour chacun `gm`, `radius` (2 `f64`), `position` et `velocity`
//!    (3 `f64` chacun) ;
//! 4. `shared_level_max`, `retained_spans` (2 `u64`) ;
//! 5. indices locaux : effectif (`u64`), puis pour chacun une étiquette `u64` (0 massif, 1 masse-test) et un indice `u64` ;
//! 6. entrées de Roche à rendre : effectif (`u64`), puis pour chacune `t_tdb_s` (`f64`), `primary` (`u64`), un indice local
//!    (étiquette et indice, comme au 5). `primary` est un indice massif ; lot 1f (passe 3), un membre de sous-système (la limite
//!    d'une lune ou d'une planète) s'écrit `MEMBER_PRIMARY_FLAG | (système << 8) | membre` : les octets d'une entrée à primaire
//!    massif sont inchangés ;
//! 7. facultatif (lot 1d, ADR-0029) : sous-systèmes vivants (rang, barycentre, orbites P-B, `Ias15Snapshot`), dissous (rang,
//!    indices massifs). Absent sans sous-système : les octets sont ceux de la version 1.
//!    Lot 1f : si un système vivant a perdu une lune (EF-20), les rangs d'origine de ses membres suivent la liste des dissous
//!    (effectif, rangs, pour chaque système vivant). Absents sinon : octets inchangés. Cette section est à reprendre par la
//!    version de format du lot 1g.
//!
//! Le décodage contrôle la cohérence de ce que `restore` indexerait sans le vérifier : permutations des indices locaux,
//! nombre de corps massifs de l'état, du gabarit et du champ, indices de corps cités par les masses-tests et les entrées.

use std::sync::Arc;

use pandora_sim::codec::{ByteReader, StateCodec, put_f64, put_f64s, put_u64, put_usize};
use pandora_sim::{
    BodyState, ForceModel, Ias15, Ias15Config, Ias15Snapshot, SimError, StepParams, TestMassField,
    TestMassSnapshot,
};

use pandora_sim::subsystem::SubsystemSnapshot;
use pandora_sim::testmass::MemberOrbit;

use super::snapshot::NBodySnapshot;
use super::subsystems::{Dissolved, LiveSnapshot, SubsystemsSnapshot};
use super::tidal::PendingEntry;
use super::{LOCAL_MASSIVE_THREADS, Local, ReplayBudget};

pub(crate) const CODEC: &str = "nbody-ias15";
pub(crate) const VERSION: u32 = 1;

/// Borne de santé (en plus de celle des octets restants) : la valeur de production est 3.
const MAX_RETAINED_SPANS: usize = 1024;

const LOCAL_BYTES: usize = 16;
const BODY_BYTES: usize = 8 * 8;
const ENTRY_BYTES: usize = 8 + 8 + LOCAL_BYTES;
/// Bit 62 de `primary` : l'entrée de Roche a pour primaire un membre de sous-système (`système << 8 | membre`), pas un corps massif.
const MEMBER_PRIMARY_FLAG: u64 = 1 << 62;

fn put_primary(out: &mut Vec<u8>, l: Local) {
    match l {
        Local::Massive(i) => put_usize(out, i),
        Local::Member { system, member } => {
            put_u64(out, MEMBER_PRIMARY_FLAG | (((system << 8) | member) as u64));
        }
        // Une masse-test n'est jamais primaire (R-1) : état impossible, écrit comme un indice invalide que le décodeur refuse.
        Local::TestMass(i) => put_u64(out, MEMBER_PRIMARY_FLAG | (1 << 61) | i as u64),
    }
}

fn get_primary(r: &mut ByteReader<'_>) -> Result<Local, SimError> {
    let raw = r.u64("entrée.primary")?;
    if raw & MEMBER_PRIMARY_FLAG == 0 {
        let index =
            usize::try_from(raw).map_err(|_| invalid("entrée.primary : indice trop grand"))?;
        return Ok(Local::Massive(index));
    }
    let packed = raw & !MEMBER_PRIMARY_FLAG;
    let index =
        usize::try_from(packed).map_err(|_| invalid("entrée.primary : indice trop grand"))?;
    if packed >> 40 != 0 || (index & 0xff) >= 8 {
        return Err(invalid("entrée.primary : membre invalide"));
    }
    Ok(Local::Member {
        system: index >> 8,
        member: index & 0xff,
    })
}

fn invalid(what: impl Into<String>) -> SimError {
    SimError::Invalid(what.into())
}

fn put_local(out: &mut Vec<u8>, l: Local) {
    let (tag, index) = match l {
        Local::Massive(i) => (0, i),
        Local::TestMass(i) => (1, i),
        // Un membre de sous-système : `système << 8 | membre` (au plus 8 membres par système).
        Local::Member { system, member } => (2, (system << 8) | member),
    };
    put_u64(out, tag);
    put_usize(out, index);
}

fn get_local(r: &mut ByteReader<'_>) -> Result<Local, SimError> {
    let tag = r.u64("étiquette d'indice local")?;
    let index = r.index("indice local")?;
    match tag {
        0 => Ok(Local::Massive(index)),
        1 => Ok(Local::TestMass(index)),
        2 if (index & 0xff) < 8 => Ok(Local::Member {
            system: index >> 8,
            member: index & 0xff,
        }),
        other => Err(invalid(format!(
            "étiquette d'indice local {other} inconnue"
        ))),
    }
}

/// `indices` est une permutation de `0..n`.
fn decode_systems(r: &mut ByteReader<'_>) -> Result<SubsystemsSnapshot, SimError> {
    let n_live = r.count(24, "sous-systèmes vivants")?;
    let live = (0..n_live)
        .map(|_| {
            let system = r.index("système")?;
            let barycentre = r.index("barycentre")?;
            let n_orbits = r.count(32, "orbites des membres")?;
            let orbits = (0..n_orbits)
                .map(|_| {
                    Ok(MemberOrbit {
                        a_m: r.f64("orbite.a")?,
                        eccentricity: r.f64("orbite.e")?,
                        period_s: f64::from_bits(r.u64("orbite.période")?),
                        radius_m: r.f64("orbite.rayon")?,
                    })
                })
                .collect::<Result<Vec<_>, SimError>>()?;
            let state = SubsystemSnapshot::from_ias15_snapshot(&Ias15Snapshot::decode(r)?)?;
            let ranks = (0..state.members()).collect();
            Ok(LiveSnapshot {
                system,
                barycentre,
                state,
                orbits,
                ranks,
            })
        })
        .collect::<Result<Vec<_>, SimError>>()?;
    let mut live = live;
    let n_dissolved = r.count(16, "systèmes dissous")?;
    let dissolved = (0..n_dissolved)
        .map(|_| {
            let system = r.index("système dissous")?;
            let n = r.count(8, "membres dissous")?;
            let members = (0..n)
                .map(|_| r.index("membre dissous"))
                .collect::<Result<Vec<_>, _>>()?;
            let ranks = (0..n)
                .map(|_| r.index("rang du membre dissous"))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Dissolved {
                system,
                members,
                ranks,
            })
        })
        .collect::<Result<Vec<_>, SimError>>()?;
    // Rangs d'origine des membres des systèmes vivants (lot 1f) : section facultative, écrite seulement si une lune a été retirée
    // d'un système vivant ; absente, chaque système a ses membres dans l'ordre des données (octets de la version 1 inchangés).
    if r.remaining() > 0 {
        for l in &mut live {
            let n = r.count(8, "rangs d'origine des membres")?;
            l.ranks = (0..n)
                .map(|_| r.index("rang d'origine"))
                .collect::<Result<Vec<_>, _>>()?;
        }
    }
    Ok(SubsystemsSnapshot { live, dissolved })
}

fn is_permutation(indices: impl Iterator<Item = usize>, n: usize) -> bool {
    let mut seen = vec![false; n];
    let mut count = 0;
    for i in indices {
        match seen.get_mut(i) {
            Some(slot) if !*slot => *slot = true,
            _ => return false,
        }
        count += 1;
    }
    count == n
}

impl NBodySnapshot<Ias15> {
    pub(crate) fn encode_ias15(&self, out: &mut Vec<u8>) {
        put_f64(out, self.time_tdb_s);
        self.integrator.encode(out);
        self.massive.encode(out);
        self.test_masses.encode(out);
        self.params.encode(out);
        self.field.encode(out);
        self.forces.encode(out);
        put_usize(out, self.massive_template.len());
        for b in &self.massive_template {
            put_f64(out, b.gm_m3_per_s2);
            put_f64(out, b.radius_m);
            put_f64s(out, &b.position_m);
            put_f64s(out, &b.velocity_m_per_s);
        }
        put_u64(out, u64::from(self.shared_level_max));
        put_usize(out, self.retained_spans);
        put_usize(out, self.locals.len());
        for l in &self.locals {
            put_local(out, *l);
        }
        put_usize(out, self.tidal.len());
        for e in &self.tidal {
            put_f64(out, e.t_tdb_s);
            put_primary(out, e.primary);
            put_local(out, e.secondary);
        }
        // Section des sous-systèmes (lot 1d, ADR-0029) : absente sans sous-système, donc octets de la version 1 inchangés.
        if let Some(s) = &self.systems {
            put_usize(out, s.live.len());
            for l in &s.live {
                put_usize(out, l.system);
                put_usize(out, l.barycentre);
                put_usize(out, l.orbits.len());
                for o in &l.orbits {
                    put_f64s(out, &[o.a_m, o.eccentricity]);
                    put_u64(out, o.period_s.to_bits());
                    put_f64(out, o.radius_m);
                }
                l.state.to_ias15_snapshot().encode(out);
            }
            put_usize(out, s.dissolved.len());
            for d in &s.dissolved {
                put_usize(out, d.system);
                put_usize(out, d.members.len());
                for m in &d.members {
                    put_usize(out, *m);
                }
                // Rang d'origine de chaque membre (un membre retiré laisse un trou : revue du lot 1d, M2).
                for r in &d.ranks {
                    put_usize(out, *r);
                }
            }
            // Rangs d'origine des membres vivants : seulement si l'un des systèmes n'a plus tous ses membres (lot 1f).
            if s.live
                .iter()
                .any(|l| l.ranks.iter().copied().ne(0..l.ranks.len()))
            {
                for l in &s.live {
                    put_usize(out, l.ranks.len());
                    for r in &l.ranks {
                        put_usize(out, *r);
                    }
                }
            }
        }
    }

    /// Décode une section ; `budget` est celui du chargement du fichier (partagé par toutes ses régions).
    pub(crate) fn decode_ias15(
        r: &mut ByteReader<'_>,
        budget: &Arc<ReplayBudget>,
    ) -> Result<Self, SimError> {
        let time_tdb_s = r.f64("time_tdb_s")?;
        let integrator = Ias15Config::decode(r)?;
        let massive = Ias15Snapshot::decode(r)?;
        let test_masses = TestMassSnapshot::decode(r)?;
        let params = StepParams::decode(r)?;
        let field = TestMassField::decode(r)?;
        let forces = ForceModel::decode(r)?;
        let n_template = r.count(BODY_BYTES, "gabarit massif")?;
        let massive_template = (0..n_template)
            .map(|_| {
                Ok(BodyState {
                    gm_m3_per_s2: r.f64("gabarit.gm")?,
                    radius_m: r.f64("gabarit.rayon")?,
                    position_m: r.f64_array::<3>("gabarit.position")?,
                    velocity_m_per_s: r.f64_array::<3>("gabarit.vitesse")?,
                })
            })
            .collect::<Result<Vec<_>, SimError>>()?;
        let shared_level_max = r.u32("shared_level_max")?;
        let retained_spans = r.index("retained_spans")?;
        if retained_spans > MAX_RETAINED_SPANS {
            return Err(invalid(format!(
                "retained_spans {retained_spans} : au plus {MAX_RETAINED_SPANS}"
            )));
        }
        let n_locals = r.count(LOCAL_BYTES, "indices locaux")?;
        let locals = (0..n_locals)
            .map(|_| get_local(r))
            .collect::<Result<Vec<_>, _>>()?;
        let n_tidal = r.count(ENTRY_BYTES, "entrées de Roche")?;
        // (la section des sous-systèmes suit les entrées de Roche : lue plus bas)
        let tidal = (0..n_tidal)
            .map(|_| {
                Ok(PendingEntry {
                    t_tdb_s: r.f64("entrée.t_tdb_s")?,
                    primary: get_primary(r)?,
                    secondary: get_local(r)?,
                })
            })
            .collect::<Result<Vec<_>, SimError>>()?;
        let systems = if r.remaining() > 0 {
            Some(decode_systems(r)?)
        } else {
            None
        };
        let mut snapshot = Self {
            massive,
            test_masses,
            params,
            time_tdb_s,
            locals,
            field,
            forces,
            massive_template,
            integrator,
            zonal: None,
            systems,
            shared_level_max,
            retained_spans,
            tidal,
            replay_budget: Some(Arc::clone(budget)),
        };
        snapshot.check_coherence()?;
        snapshot.check_production_limits()?;
        // Fils de l'intégrateur massif : ceux de l'instance locale (le produit en crée un, `solar_nbody_region`), jamais
        // ceux du fichier. Le résultat n'en dépend pas (D4) ; reprendre ceux du fichier ferait créer un pool de jusqu'à
        // `MAX_THREADS` fils à chaque chargement et rendrait un enregistrement non idempotent d'une machine à l'autre.
        snapshot.integrator.threads = LOCAL_MASSIVE_THREADS;
        Ok(snapshot)
    }

    /// Ce que `restore` indexerait sans le vérifier.
    fn check_coherence(&self) -> Result<(), SimError> {
        let mut massive = self
            .locals
            .iter()
            .filter_map(|l| match l {
                Local::Massive(i) => Some(*i),
                Local::TestMass(_) | Local::Member { .. } => None,
            })
            .collect::<Vec<_>>();
        // Les barycentres des systèmes vivants tiennent des places massives sans indice local.
        if let Some(s) = &self.systems {
            massive.extend(s.live.iter().map(|l| l.barycentre));
        }
        let test_masses = self
            .locals
            .iter()
            .filter_map(|l| match l {
                Local::TestMass(i) => Some(*i),
                Local::Massive(_) | Local::Member { .. } => None,
            })
            .collect::<Vec<_>>();
        let (m, t) = (massive.len(), test_masses.len());
        if !is_permutation(massive.into_iter(), m) || !is_permutation(test_masses.into_iter(), t) {
            return Err(invalid("indices locaux : permutations exigées"));
        }
        if let Some(systems) = &self.systems {
            systems.check_structure(self.massive_template.len(), &self.locals)?;
        }
        if self.massive.body_count() != m
            || self.massive_template.len() != m
            || self.field.gm_m3_per_s2.len() != m
        {
            return Err(invalid("nombre de corps massifs incohérent"));
        }
        // Les contacts avec les membres citent des corps virtuels (indice >= m) : au plus un par membre vivant.
        let virtual_members = self
            .systems
            .as_ref()
            .map_or(0, |s| s.live.iter().map(|l| l.orbits.len()).sum::<usize>());
        if self.test_masses.referenced_bodies() > m + virtual_members {
            return Err(invalid("masse-test : corps massif cité hors de l'état"));
        }
        // Un membre cité doit exister dans un système vivant du snapshot (rang de système et de membre).
        let valid_member = |system: usize, member: usize| {
            self.systems.as_ref().is_some_and(|s| {
                s.live
                    .iter()
                    .any(|l| l.system == system && member < l.orbits.len())
            })
        };
        let valid_local = |l: &Local| match l {
            Local::Massive(i) => *i < m,
            Local::TestMass(i) => *i < t,
            Local::Member { system, member } => valid_member(*system, *member),
        };
        let valid_primary = |l: &Local| !matches!(l, Local::TestMass(_)) && valid_local(l);
        if self
            .tidal
            .iter()
            .any(|e| !valid_primary(&e.primary) || !valid_local(&e.secondary))
        {
            return Err(invalid("entrée de Roche : indice hors de la région"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod primary_tests {
    use super::*;

    fn round_trip(l: Local) -> Result<Local, SimError> {
        let mut out = Vec::new();
        put_primary(&mut out, l);
        get_primary(&mut ByteReader::new(&out))
    }

    /// Un primaire massif s'écrit comme avant le lot 1f (un `u64` nu) ; un membre porte le bit 62.
    #[test]
    fn a_member_primary_round_trips_and_a_massive_one_keeps_its_bytes() {
        let mut out = Vec::new();
        put_primary(&mut out, Local::Massive(7));
        assert_eq!(out, 7_u64.to_le_bytes());
        assert_eq!(round_trip(Local::Massive(7)).unwrap(), Local::Massive(7));
        let member = Local::Member {
            system: 3,
            member: 4,
        };
        assert_eq!(round_trip(member).unwrap(), member);
        // Une masse-test n'est jamais primaire : l'écriture est refusée au décodage.
        assert!(round_trip(Local::TestMass(2)).is_err());
    }
}
