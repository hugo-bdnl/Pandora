//! Codecs des états de reprise des masses-tests : `StepParams`, `TestMassField`, `TestMassSnapshot` (ADR-0027 point 3,
//! lot U4h). Infrastructure et règles d'écriture : voir [`crate::codec`].
//!
//! # Dispositions (VERSION 1)
//!
//! `StepParams` ("step-params") : `dt_max_massive_s`, `dt_max_test_mass_s`, `epsilon`, `safety_factor`,
//! `corrector_threshold` (5 `f64`), `corrector_max_iterations`, `level_max` (2 `u64`), `limiter_eta`,
//! `grid_origin_tdb_s` (2 `f64`).
//!
//! `TestMassField` ("test-mass-field") : GM (effectif `u64`, puis les `f64`), rayons (idem), primaire (option : `u8`, puis
//! l'indice `u64`), 1PN (`u8`). Les longueurs égales, les valeurs >= 0 et le primaire sont contrôlés par
//! [`TestMassField::validate`].
//!
//! `TestMassSnapshot` ("test-mass-snapshot"), dans cet ordre :
//! 1. `grid_origin_tdb_s`, `t_common_rel_s`, `dt_max_s`, `epsilon` (4 `f64`) ;
//! 2. particules : effectif (`u64`), puis pour chacune `x`, `v`, `cs_x`, `cs_v` (3 `f64` chacun), `b_prev`, `be_prev`
//!    (21 `f64` chacun), `dt_suggested_s`, `dt_prev_s` (2 `f64`), `first_step` (`u8`), rayon et GM (2 `f64`), contact
//!    (option : `u8`, puis `t_rel_s` `f64` et corps `u64`), entrées de Roche (effectif `u64`, puis `t_rel_s` `f64` et
//!    corps `u64`) ;
//! 3. événements de bloc : effectif (`u64`), puis pour chacun une étiquette `u64` suivie de ses champs. 0 = ajout :
//!    `t_rel_s`, `x` (3), `v` (3), rayon, GM (9 `f64`). 1 = état : indice `u64`, `t_rel_s`, `x` (3), `v` (3) (7 `f64`).
//!    2 = retrait : indice `u64`. 3 = propriétés : indice `u64`, `t_rel_s`, rayon, GM (3 `f64`) ;
//! 4. examens de Roche armés : effectif (`u64`), puis pour chacun `t_rel_s` (`f64`), les particules visées (option : `u8`,
//!    puis effectif et indices `u64`), les corps visés (idem).
//!
//! Au décodage, les indices des événements sont contrôlés contre le nombre de particules que l'événement précédent
//! laisse (un indice hors du jeu ferait échouer le rejeu). Les indices de corps (contacts, entrées, examens) ne le sont
//! pas : ce crate ne connaît pas le nombre de corps du champ ; `instantiate` côté `world` les contrôle.

use crate::codec::{
    ByteReader, MAX_MASSIVE_BODIES, StateCodec, put_bool, put_f64, put_f64s, put_u64, put_usize,
};
use crate::integrator::StepParams;
use crate::state::SimError;

use super::contact::{ParticleContact, ParticleTidalEntry, TestMassProps};
use super::particle::ParticleState;
use super::propagator::TestMassField;
use super::propagator_events::{ArmedCheck, Event};
use super::propagator_snapshot::TestMassSnapshot;

/// Octets minimaux d'une particule : 56 `f64`, `first_step`, 2 `f64` de propriétés, l'option de contact, l'effectif des
/// entrées de Roche.
const PARTICLE_MIN_BYTES: usize = 56 * 8 + 1 + 2 * 8 + 1 + 8;
/// Octets minimaux d'un événement : étiquette et indice (retrait).
const EVENT_MIN_BYTES: usize = 16;
/// Octets minimaux d'un examen armé : `t_rel_s` et deux options vides.
const ARMED_MIN_BYTES: usize = 8 + 1 + 1;
/// Octets d'une entrée de Roche ou d'une valeur `(f64, u64)`.
const PAIR_BYTES: usize = 16;

/// Plus grand nombre de masses-tests qu'un état de reprise peut annoncer, événements d'ajout compris : le magasin d'une
/// partie porte au plus 50 000 objets (`MAX_SAVE_OBJECTS` de `pandora-scenario`, qu'un crate de ce niveau ne peut pas
/// importer) et chaque masse-test en est un. Sans cette borne, un fichier de 32 Mo porterait 444 000 événements
/// d'ajout de 72 octets, soit 200 Mo de particules créées par le rejeu : la mémoire n'est plus bornée par la longueur de
/// l'entrée.
pub const MAX_TEST_MASSES: usize = 50_000;
/// Plus grand nombre d'événements d'un bloc : le journal d'une partie en porte au plus 170 000 (`MAX_SAVE_EVENTS`).
pub const MAX_BLOCK_EVENTS: usize = 170_000;
/// Plus grand nombre d'examens de Roche armés. Le produit en arme un par masse-test créée, déplacée ou modifiée à
/// l'instant commun tant que l'anneau est vide (au plus `MAX_TEST_MASSES`), plus un par événement massif (une poignée) ;
/// les examens armés sont consommés à la première propagation qui suit.
pub const MAX_ARMED_CHECKS: usize = 65_536;
/// Écart permis entre l'instant d'un examen armé et l'état commun, s : `arm_tidal_check` n'arme qu'au temps validé, à
/// 1 ms près, et `examine_particle` qu'à l'état commun exactement.
pub(super) const ARMED_TIME_TOLERANCE_S: f64 = 1.0e-3;

fn invalid(message: impl Into<String>) -> SimError {
    SimError::Invalid(message.into())
}

impl StateCodec for StepParams {
    const CODEC: &'static str = "step-params";
    const VERSION: u32 = 1;

    fn encode(&self, out: &mut Vec<u8>) {
        put_f64s(
            out,
            &[
                self.dt_max_massive_s,
                self.dt_max_test_mass_s,
                self.epsilon,
                self.safety_factor,
                self.corrector_threshold,
            ],
        );
        put_u64(out, u64::from(self.corrector_max_iterations));
        put_u64(out, u64::from(self.level_max));
        put_f64(out, self.limiter_eta);
        put_f64(out, self.grid_origin_tdb_s);
    }

    fn decode(r: &mut ByteReader<'_>) -> Result<Self, SimError> {
        Ok(Self {
            dt_max_massive_s: r.f64("dt_max_massive_s")?,
            dt_max_test_mass_s: r.f64("dt_max_test_mass_s")?,
            epsilon: r.f64("epsilon")?,
            safety_factor: r.f64("safety_factor")?,
            corrector_threshold: r.f64("corrector_threshold")?,
            corrector_max_iterations: r.u32("corrector_max_iterations")?,
            level_max: r.u32("level_max")?,
            limiter_eta: r.f64("limiter_eta")?,
            grid_origin_tdb_s: r.f64("grid_origin_tdb_s")?,
        })
    }
}

fn put_f64_list(out: &mut Vec<u8>, values: &[f64]) {
    put_usize(out, values.len());
    put_f64s(out, values);
}

fn get_f64_list(r: &mut ByteReader<'_>, what: &str) -> Result<Vec<f64>, SimError> {
    let n = r.count(8, what)?;
    r.f64_vec(n, what)
}

impl StateCodec for TestMassField {
    const CODEC: &'static str = "test-mass-field";
    const VERSION: u32 = 1;

    fn encode(&self, out: &mut Vec<u8>) {
        put_f64_list(out, &self.gm_m3_per_s2);
        put_f64_list(out, &self.radius_m);
        put_option_index(out, self.primary);
        put_bool(out, self.solar_1pn);
    }

    fn decode(r: &mut ByteReader<'_>) -> Result<Self, SimError> {
        let field = Self {
            gm_m3_per_s2: get_f64_list(r, "GM du champ")?,
            radius_m: get_f64_list(r, "rayons du champ")?,
            primary: get_option_index(r, "primaire")?,
            solar_1pn: r.bool("1PN des masses-tests")?,
        };
        field.validate()?;
        Ok(field)
    }
}

fn put_option_index(out: &mut Vec<u8>, value: Option<usize>) {
    put_bool(out, value.is_some());
    if let Some(index) = value {
        put_usize(out, index);
    }
}

fn get_option_index(r: &mut ByteReader<'_>, what: &str) -> Result<Option<usize>, SimError> {
    if r.bool(what)? {
        Ok(Some(r.index(what)?))
    } else {
        Ok(None)
    }
}

fn put_option_list(out: &mut Vec<u8>, value: &Option<Vec<usize>>) {
    put_bool(out, value.is_some());
    if let Some(list) = value {
        put_usize(out, list.len());
        for &index in list {
            put_usize(out, index);
        }
    }
}

fn get_option_list(r: &mut ByteReader<'_>, what: &str) -> Result<Option<Vec<usize>>, SimError> {
    if !r.bool(what)? {
        return Ok(None);
    }
    let n = r.count(8, what)?;
    (0..n)
        .map(|_| r.index(what))
        .collect::<Result<Vec<_>, _>>()
        .map(Some)
}

fn put_props(out: &mut Vec<u8>, props: &TestMassProps) {
    put_f64(out, props.radius_m);
    put_f64(out, props.gm_m3_per_s2);
}

fn get_props(r: &mut ByteReader<'_>, index: usize) -> Result<TestMassProps, SimError> {
    let props = TestMassProps {
        radius_m: r.f64("rayon")?,
        gm_m3_per_s2: r.f64("GM")?,
    };
    props.validate(index)?;
    Ok(props)
}

fn put_particle(out: &mut Vec<u8>, p: &ParticleState) {
    for values in [&p.x[..], &p.v, &p.cs_x, &p.cs_v, &p.b_prev, &p.be_prev] {
        put_f64s(out, values);
    }
    put_f64(out, p.dt_suggested_s);
    put_f64(out, p.dt_prev_s);
    put_bool(out, p.first_step);
    put_props(out, &p.props);
    put_bool(out, p.contact.is_some());
    if let Some(c) = &p.contact {
        put_f64(out, c.t_rel_s);
        put_usize(out, c.body);
    }
    put_usize(out, p.tidal_entries.len());
    for e in &p.tidal_entries {
        put_f64(out, e.t_rel_s);
        put_usize(out, e.body);
    }
}

fn get_particle(r: &mut ByteReader<'_>, index: usize) -> Result<ParticleState, SimError> {
    let x = r.f64_array::<3>("x")?;
    let v = r.f64_array::<3>("v")?;
    let cs_x = r.f64_array::<3>("cs_x")?;
    let cs_v = r.f64_array::<3>("cs_v")?;
    let b_prev = r.f64_array::<21>("b_prev")?;
    let be_prev = r.f64_array::<21>("be_prev")?;
    let dt_suggested_s = r.f64("dt_suggested_s")?;
    let dt_prev_s = r.f64("dt_prev_s")?;
    let first_step = r.bool("first_step")?;
    let props = get_props(r, index)?;
    let contact = if r.bool("contact")? {
        Some(ParticleContact {
            t_rel_s: r.f64("t_rel_s du contact")?,
            body: r.index("corps du contact")?,
        })
    } else {
        None
    };
    let n_entries = r.count(PAIR_BYTES, "entrées de Roche")?;
    let tidal_entries = (0..n_entries)
        .map(|_| {
            Ok(ParticleTidalEntry {
                t_rel_s: r.f64("t_rel_s de l'entrée")?,
                body: r.index("corps de l'entrée")?,
            })
        })
        .collect::<Result<Vec<_>, SimError>>()?;
    Ok(ParticleState {
        x,
        v,
        cs_x,
        cs_v,
        b_prev,
        be_prev,
        dt_suggested_s,
        dt_prev_s,
        first_step,
        props,
        contact,
        tidal_entries,
        // Écrite à part par l'appelant (`TestMassSnapshot::set_non_gravity`) : un jeu sans visiteur garde ses octets.
        ng: None,
    })
}

/// Lit un examen armé : instant à l'état commun près (voir [`ARMED_TIME_TOLERANCE_S`]), particules visées (au plus
/// `particles`, chacune un indice du jeu), corps visés (au plus [`MAX_MASSIVE_BODIES`] ; l'indice est contrôlé contre le
/// champ par `referenced_bodies`, côté `world`).
fn get_armed(
    r: &mut ByteReader<'_>,
    particles: usize,
    t_common_rel_s: f64,
) -> Result<ArmedCheck, SimError> {
    let t_rel_s = r.f64("t_rel_s de l'examen")?;
    if (t_rel_s - t_common_rel_s).abs() > ARMED_TIME_TOLERANCE_S {
        return Err(invalid(format!(
            "examen armé à {t_rel_s} s : l'état commun est à {t_common_rel_s} s"
        )));
    }
    let listed = get_option_list(r, "particules de l'examen")?;
    if let Some(list) = &listed
        && (list.len() > particles || list.iter().any(|&i| i >= particles))
    {
        return Err(invalid(format!(
            "examen armé : particules visées hors des {particles} masses-tests"
        )));
    }
    let bodies = get_option_list(r, "corps de l'examen")?;
    if bodies
        .as_ref()
        .is_some_and(|l| l.len() > MAX_MASSIVE_BODIES)
    {
        return Err(invalid(format!(
            "examen armé : plus de {MAX_MASSIVE_BODIES} corps visés"
        )));
    }
    Ok(ArmedCheck {
        t_rel_s,
        particles: listed,
        bodies,
    })
}

fn put_event(out: &mut Vec<u8>, event: &Event) {
    match event {
        Event::Add {
            t_rel_s,
            x,
            v,
            props,
        } => {
            put_u64(out, 0);
            put_f64(out, *t_rel_s);
            put_f64s(out, x);
            put_f64s(out, v);
            put_props(out, props);
        }
        Event::Set {
            index,
            t_rel_s,
            x,
            v,
        } => {
            put_u64(out, 1);
            put_usize(out, *index);
            put_f64(out, *t_rel_s);
            put_f64s(out, x);
            put_f64s(out, v);
        }
        Event::Remove { index } => {
            put_u64(out, 2);
            put_usize(out, *index);
        }
        Event::Props {
            index,
            t_rel_s,
            props,
        } => {
            put_u64(out, 3);
            put_usize(out, *index);
            put_f64(out, *t_rel_s);
            put_props(out, props);
        }
    }
}

/// Lit un événement, en contrôlant son indice contre `len`, le nombre de particules avant lui ; met `len` à jour.
fn get_event(r: &mut ByteReader<'_>, len: &mut usize) -> Result<Event, SimError> {
    let check = |index: usize, len: usize| {
        if index < len {
            Ok(index)
        } else {
            Err(invalid(format!(
                "événement : indice {index} hors des {len} masses-tests"
            )))
        }
    };
    match r.u64("étiquette d'événement")? {
        0 => {
            let t_rel_s = r.f64("t_rel_s")?;
            let x = r.f64_array::<3>("x")?;
            let v = r.f64_array::<3>("v")?;
            if *len >= MAX_TEST_MASSES {
                return Err(invalid(format!(
                    "événement d'ajout : plus de {MAX_TEST_MASSES} masses-tests"
                )));
            }
            let props = get_props(r, *len)?;
            *len += 1;
            Ok(Event::Add {
                t_rel_s,
                x,
                v,
                props,
            })
        }
        1 => {
            let index = check(r.index("indice")?, *len)?;
            Ok(Event::Set {
                index,
                t_rel_s: r.f64("t_rel_s")?,
                x: r.f64_array::<3>("x")?,
                v: r.f64_array::<3>("v")?,
            })
        }
        2 => {
            let index = check(r.index("indice")?, *len)?;
            *len -= 1;
            Ok(Event::Remove { index })
        }
        3 => {
            let index = check(r.index("indice")?, *len)?;
            let t_rel_s = r.f64("t_rel_s")?;
            Ok(Event::Props {
                index,
                t_rel_s,
                props: get_props(r, index)?,
            })
        }
        other => Err(invalid(format!("étiquette d'événement {other} inconnue"))),
    }
}

impl StateCodec for TestMassSnapshot {
    const CODEC: &'static str = "test-mass-snapshot";
    const VERSION: u32 = 1;

    fn encode(&self, out: &mut Vec<u8>) {
        put_f64s(
            out,
            &[
                self.grid_origin_tdb_s,
                self.t_common_rel_s,
                self.dt_max_s,
                self.epsilon,
            ],
        );
        put_usize(out, self.particles.len());
        for p in &self.particles {
            put_particle(out, p);
        }
        put_usize(out, self.events.len());
        for e in &self.events {
            put_event(out, e);
        }
        put_usize(out, self.armed.len());
        for a in &self.armed {
            put_f64(out, a.t_rel_s);
            put_option_list(out, &a.particles);
            put_option_list(out, &a.bodies);
        }
    }

    fn decode(r: &mut ByteReader<'_>) -> Result<Self, SimError> {
        let grid_origin_tdb_s = r.f64("grid_origin_tdb_s")?;
        let t_common_rel_s = r.f64("t_common_rel_s")?;
        let dt_max_s = r.f64("dt_max_s")?;
        let epsilon = r.f64("epsilon")?;
        if dt_max_s <= 0.0 || epsilon <= 0.0 {
            return Err(invalid("dt_max_s et epsilon : > 0 exigés"));
        }
        let n = r.count(PARTICLE_MIN_BYTES, "masses-tests")?;
        if n > MAX_TEST_MASSES {
            return Err(invalid(format!(
                "{n} masses-tests : au plus {MAX_TEST_MASSES}"
            )));
        }
        let particles = (0..n)
            .map(|i| get_particle(r, i))
            .collect::<Result<Vec<_>, _>>()?;
        let n_events = r.count(EVENT_MIN_BYTES, "événements de bloc")?;
        if n_events > MAX_BLOCK_EVENTS {
            return Err(invalid(format!(
                "{n_events} événements de bloc : au plus {MAX_BLOCK_EVENTS}"
            )));
        }
        let mut len = particles.len();
        let events = (0..n_events)
            .map(|_| get_event(r, &mut len))
            .collect::<Result<Vec<_>, _>>()?;
        let n_armed = r.count(ARMED_MIN_BYTES, "examens armés")?;
        if n_armed > MAX_ARMED_CHECKS {
            return Err(invalid(format!(
                "{n_armed} examens armés : au plus {MAX_ARMED_CHECKS}"
            )));
        }
        // Les examens armés visent les particules APRÈS les événements du bloc (`remove_internal` les renumérote).
        let armed = (0..n_armed)
            .map(|_| get_armed(r, len, t_common_rel_s))
            .collect::<Result<Vec<_>, SimError>>()?;
        Ok(Self {
            particles,
            grid_origin_tdb_s,
            t_common_rel_s,
            dt_max_s,
            epsilon,
            events,
            armed,
        })
    }
}

#[cfg(test)]
mod tests {
    //! Revue U4, passe 3 : bornes du décodage de `TestMassSnapshot` (mémoire créée par le rejeu, examens armés).

    use super::*;

    const PARTICLE_ZERO_BYTES: usize = PARTICLE_MIN_BYTES;

    /// Octets d'un snapshot : état commun à `t_common_rel_s`, `particles` particules nulles, `events` (déjà encodés,
    /// `n_events` événements), `armed` (déjà encodés, `n_armed` examens).
    fn snapshot_bytes(
        t_common_rel_s: f64,
        particles: usize,
        (events, n_events): (&[u8], u64),
        (armed, n_armed): (&[u8], u64),
    ) -> Vec<u8> {
        let mut out = Vec::new();
        put_f64s(&mut out, &[0.0, t_common_rel_s, 1.0e6, 1.0e-9]);
        put_usize(&mut out, particles);
        out.resize(out.len() + particles * PARTICLE_ZERO_BYTES, 0);
        put_u64(&mut out, n_events);
        out.extend_from_slice(events);
        put_u64(&mut out, n_armed);
        out.extend_from_slice(armed);
        out
    }

    fn decode(bytes: &[u8]) -> Result<TestMassSnapshot, SimError> {
        TestMassSnapshot::decode(&mut ByteReader::new(bytes))
    }

    fn armed_check(t_rel_s: f64, particles: Option<&[usize]>) -> Vec<u8> {
        let mut out = Vec::new();
        put_f64(&mut out, t_rel_s);
        put_option_list(&mut out, &particles.map(<[usize]>::to_vec));
        put_option_list(&mut out, &None);
        out
    }

    fn refusal(bytes: &[u8]) -> String {
        format!("{:?}", decode(bytes).expect_err("refus attendu"))
    }

    #[test]
    fn a_consistent_armed_check_is_accepted() {
        let armed = armed_check(0.0005, Some(&[0]));
        let ok = snapshot_bytes(0.0, 1, (&[], 0), (&armed, 1));
        let snapshot = decode(&ok).expect("examen armé légitime");
        assert_eq!(snapshot.armed.len(), 1);
    }

    #[test]
    fn more_particles_than_the_store_can_hold_are_refused() {
        let message = refusal(&snapshot_bytes(0.0, 50_001, (&[], 0), (&[], 0)));
        assert!(message.contains("masses-tests"), "{message}");
    }

    /// 50 001 événements d'ajout de 80 octets (4 Mo) créeraient 50 001 particules : borné comme les particules.
    #[test]
    fn add_events_cannot_grow_the_set_past_the_store_limit() {
        let mut add = Vec::new();
        put_u64(&mut add, 0);
        put_f64s(&mut add, &[0.0; 9]);
        let events: Vec<u8> = (0..50_001).flat_map(|_| add.clone()).collect();
        let message = refusal(&snapshot_bytes(0.0, 0, (&events, 50_001), (&[], 0)));
        assert!(message.contains("masses-tests"), "{message}");
    }

    #[test]
    fn more_armed_checks_than_the_product_can_arm_are_refused() {
        let armed: Vec<u8> = (0..65_537).flat_map(|_| armed_check(0.0, None)).collect();
        let message = refusal(&snapshot_bytes(0.0, 0, (&[], 0), (&armed, 65_537)));
        assert!(message.contains("examens armés"), "{message}");
    }

    #[test]
    fn an_armed_check_away_from_the_common_state_is_refused() {
        let armed = armed_check(1.0, None);
        let message = refusal(&snapshot_bytes(0.0, 0, (&[], 0), (&armed, 1)));
        assert!(message.contains("état commun"), "{message}");
    }

    #[test]
    fn an_armed_check_on_a_particle_outside_the_set_is_refused() {
        let armed = armed_check(0.0, Some(&[3]));
        let message = refusal(&snapshot_bytes(0.0, 2, (&[], 0), (&armed, 1)));
        assert!(message.contains("hors des"), "{message}");
    }
}
