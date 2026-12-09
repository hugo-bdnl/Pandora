//! Lot U4h (ADR-0027 point 3, plan U4 A-42) : codecs binaires des états de reprise de `sim`.
//!
//! | Test | Critère |
//! |---|---|
//! | h1 `every_resume_state_round_trips_bit_for_bit` | `Ias15Snapshot`, `TestMassSnapshot` (événements de bloc, examen armé, particule en contact, entrée de Roche), `StepParams`, champ, forces, config : `decode(encode(x)) == x` ; `-0,0` et sous-normaux conservés |
//! | h2 `a_decoded_snapshot_continues_like_the_original` | restaurer les snapshots décodés puis avancer d'un an : mêmes bits que la simulation non interrompue |
//! | h3 `every_truncation_and_every_byte_flip_is_refused_or_decoded_without_panic` | chaque préfixe refusé ; 10^4 octets inversés (graine fixe) : erreur ou valeur, jamais de panique ; effectifs gonflés refusés avant toute allocation |
//! | h4 `the_layout_is_pinned` | octets de référence écrits à part (ordre et largeur des champs de la documentation de `codec.rs`) : tout changement de disposition échoue tant que `VERSION` n'est pas augmentée |
//! | h5 `non_finite_values_are_refused_at_decode` | NaN ou infini dans un champ d'état : `SimError::Invalid` |
//!
//! La borne de 64 Mo d'allocation de h3 n'est pas mesurée par un allocateur (`unsafe` est confiné par la règle
//! statique D33) : elle tient par construction (`ByteReader::count` et `f64_vec` vérifient les octets restants avant
//! d'allouer) et est exercée par des effectifs de l'ordre de `u64::MAX` qui, sinon, feraient échouer l'allocation.

mod common;
mod p3_harness;
mod p6b_support;

use p3_harness::{Harness, Options, heliocentric_population, step_params};
use p6b_support::{BLOCK_S, Body, Particle, moon_at_origin, particle, propagator};
use pandora_sim::codec::{ByteReader, StateCodec};
use pandora_sim::constants::{DEFAULT_EPS, GRAVITATIONAL_CONSTANT_M3_PER_KG_S2, JULIAN_YEAR_S};
use pandora_sim::integrator::{Integrator, step_natural};
use pandora_sim::testmass::{TestMassField, TestMassProps};
use pandora_sim::tidal::fluid_roche_limit_m;
use pandora_sim::{
    ForceKernel, ForceModel, Ias15, Ias15Config, Ias15Snapshot, SimError, StepParams,
    TestMassConfig, TestMassPropagator, TestMassSet, TestMassSnapshot,
};

// ---------------------------------------------------------------------------------------------------------
// Écriture de référence, indépendante du code testé : la disposition de `codec.rs`, champ par champ.

#[derive(Default)]
struct Ref(Vec<u8>);

impl Ref {
    fn f(&mut self, values: &[f64]) -> &mut Self {
        for v in values {
            self.0.extend_from_slice(&v.to_le_bytes());
        }
        self
    }
    fn u(&mut self, values: &[u64]) -> &mut Self {
        for v in values {
            self.0.extend_from_slice(&v.to_le_bytes());
        }
        self
    }
    fn b(&mut self, values: &[u8]) -> &mut Self {
        self.0.extend_from_slice(values);
        self
    }
}

// ---------------------------------------------------------------------------------------------------------
// Scènes

fn assert_round_trip<T: StateCodec>(value: &T) -> Vec<u8> {
    let bytes = value.to_bytes();
    let decoded = T::from_bytes(&bytes).unwrap_or_else(|e| panic!("{} : {e}", T::CODEC));
    assert_eq!(
        decoded.to_bytes(),
        bytes,
        "{} : ré-encodage différent",
        T::CODEC
    );
    bytes
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

const EARTH_GM: f64 = 3.986_004_355_07e14;
const EARTH_RADIUS_M: f64 = 6.371_008_4e6;
const PARTICLE_RADIUS_M: f64 = 1.0e3;

fn particle_mu() -> f64 {
    let mass_kg = 4.0 / 3.0 * std::f64::consts::PI * 1.0e9 * 3000.0;
    GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 * mass_kg
}

fn earth() -> Body {
    Body {
        gm: EARTH_GM,
        radius_m: EARTH_RADIUS_M,
        position_m: [0.0; 3],
    }
}

/// Scène de Roche de `p6e_review.rs` : particule à 1,5 `a_fluide`, GM de la Terre x 8 à `t_e`, examen armé sur le
/// corps 0 (anneau vide). Rend le propagateur et `t_e`.
fn armed_scene() -> (TestMassPropagator, f64) {
    let a = fluid_roche_limit_m(PARTICLE_RADIUS_M, EARTH_GM, particle_mu());
    let r = 1.5 * a;
    let part = Particle {
        x: [r, 0.0, 0.0],
        v: [0.0, (EARTH_GM / r).sqrt(), 0.0],
        props: TestMassProps {
            radius_m: PARTICLE_RADIUS_M,
            gm_m3_per_s2: particle_mu(),
        },
    };
    let mut prop = propagator(&[earth()], Some(0), &[part], 1);
    prop.advance_validated_to(BLOCK_S).expect("bloc");
    let t_e = prop.validated_time_tdb_s();
    prop.reanchor(t_e).expect("ré-ancrage");
    let bigger = TestMassField {
        gm_m3_per_s2: vec![8.0 * EARTH_GM],
        radius_m: vec![EARTH_RADIUS_M],
        primary: Some(0),
        solar_1pn: false,
    };
    prop.rebuild_for_field(bigger, BLOCK_S).expect("champ");
    prop.arm_tidal_check(t_e, None, Some(&[0]))
        .expect("armement");
    (prop, t_e)
}

/// Le même propagateur une fois l'anneau produit : l'examen est fait, la particule porte une entrée de Roche.
fn tidal_entry_scene() -> TestMassPropagator {
    let (mut prop, t_e) = armed_scene();
    let body = Body {
        gm: 8.0 * EARTH_GM,
        ..earth()
    };
    for k in 1..p6b_support::RING_STEPS {
        prop.push_polynomial(&p6b_support::ring_polynomial(&[body], k))
            .expect("anneau");
    }
    prop.propagate_exact_to(t_e).expect("examen");
    assert_eq!(prop.tidal_entries().len(), 1, "scène : une entrée de Roche");
    prop
}

fn props(radius_m: f64, gm: f64) -> TestMassProps {
    TestMassProps {
        radius_m,
        gm_m3_per_s2: gm,
    }
}

/// Scène de `b10` : une particule en contact avec la Lune, des propriétés, puis des événements de bloc
/// (apparition, propriétés, état). Rend le propagateur et l'instant des événements.
fn contact_and_events_scene() -> (TestMassPropagator, f64) {
    let speed = 20.0e3;
    let r_cap =
        p6b_support::capture_radius_m(p6b_support::MOON_GM, p6b_support::MOON_RADIUS_M, speed);
    let (x0, v0) = p6b_support::inbound(2.0e8, 0.2 * r_cap, speed);
    let (x1, v1) = p6b_support::inbound(2.0e8, 3.0 * r_cap, speed);
    let population = [
        Particle {
            x: x0,
            v: v0,
            props: props(10.0, 1.0e3),
        },
        Particle {
            x: x1,
            v: v1,
            props: props(0.0, 5.0e3),
        },
        Particle {
            x: [4.0e8, 1.0e8, 0.0],
            v: [-1.0e3, 0.0, 0.0],
            props: TestMassProps::default(),
        },
    ];
    let mut live = propagator(&[moon_at_origin()], None, &population, 1);
    live.advance_validated_to(BLOCK_S).expect("bloc 1");
    live.advance_validated_to(2.0 * BLOCK_S).expect("bloc 2");
    assert_eq!(live.contacts().len(), 1, "scène : un contact");
    let t_e = 1.5 * BLOCK_S;
    live.add_particle_with(
        t_e,
        [3.0e8, 2.0e7, 0.0],
        [-500.0, 0.0, 0.0],
        props(7.0, 3.0e3),
    )
    .expect("ajout");
    live.set_particle_props(1, props(42.0, 9.0e3))
        .expect("propriétés");
    live.set_particle_state(2, t_e, [3.9e8, 1.0e8, 0.0], [-1.0e3, 0.0, 0.0])
        .expect("état");
    (live, t_e)
}

// ---------------------------------------------------------------------------------------------------------
// h1

#[test]
fn every_resume_state_round_trips_bit_for_bit() {
    // StepParams : -0,0 et sous-normal conservés.
    let params = StepParams {
        grid_origin_tdb_s: -0.0,
        limiter_eta: 5.0e-324,
        ..step_params(1.5, DEFAULT_EPS)
    };
    let bytes = assert_round_trip(&params);
    let decoded = StepParams::from_bytes(&bytes).expect("décodage");
    assert_eq!(decoded, params);
    assert_eq!(decoded.grid_origin_tdb_s.to_bits(), (-0.0_f64).to_bits());
    assert_eq!(decoded.limiter_eta.to_bits(), 1);

    // Forces et configuration.
    for kernel in [ForceKernel::Pairwise, ForceKernel::PerTarget] {
        for solar_1pn in [false, true] {
            let model = ForceModel { kernel, solar_1pn };
            assert_eq!(
                ForceModel::from_bytes(&assert_round_trip(&model)).expect("forces"),
                model
            );
        }
    }
    for config in [
        Ias15Config::default(),
        Ias15Config {
            eps: 1.0e-9,
            threads: 6,
            encounter_limiter: true,
        },
    ] {
        assert_eq!(
            Ias15Config::from_bytes(&assert_round_trip(&config)).expect("config"),
            config
        );
    }

    // Champ massif : avec et sans primaire.
    for field in [
        TestMassField {
            gm_m3_per_s2: vec![1.0e20, 4.0e14, 0.0],
            radius_m: vec![7.0e8, 6.4e6, 0.0],
            primary: Some(0),
            solar_1pn: true,
        },
        TestMassField {
            gm_m3_per_s2: vec![4.0e14],
            radius_m: vec![6.4e6],
            primary: None,
            solar_1pn: false,
        },
        TestMassField {
            gm_m3_per_s2: Vec::new(),
            radius_m: Vec::new(),
            primary: None,
            solar_1pn: false,
        },
    ] {
        assert_eq!(
            TestMassField::from_bytes(&assert_round_trip(&field)).expect("champ"),
            field
        );
    }
}

#[test]
fn every_test_mass_snapshot_round_trips_with_its_block_events_contact_and_roche_state() {
    // État initial exact : -0,0 et sous-normal dans la position, conservés octet pour octet.
    let pristine = propagator(
        &[moon_at_origin()],
        None,
        &[
            particle([-0.0, 5.0e-324, 1.0e8], [1.0e3, -0.0, 5.0e-324]),
            particle([2.0e8, 0.0, 0.0], [0.0, 1.0e3, 0.0]),
        ],
        1,
    )
    .snapshot();
    let bytes = assert_round_trip(&pristine);
    assert!(contains(&bytes, &(-0.0_f64).to_le_bytes()), "-0,0 perdu");
    assert!(
        contains(&bytes, &5.0e-324_f64.to_le_bytes()),
        "sous-normal perdu"
    );
    assert_eq!(
        TestMassSnapshot::from_bytes(&bytes).expect("décodage"),
        pristine
    );

    // Particule en contact, propriétés, événements de bloc (Add, Props, Set) : snapshot du bloc.
    let (live, t_e) = contact_and_events_scene();
    let in_block = live.snapshot_at(t_e).expect("snapshot du bloc");
    assert_eq!(
        in_block.final_len(),
        in_block.len() + 1,
        "événements du bloc"
    );
    let bytes = assert_round_trip(&in_block);
    assert_eq!(
        TestMassSnapshot::from_bytes(&bytes).expect("décodage"),
        in_block
    );
    // Particule gelée en contact : dans le snapshot de l'instant commun.
    let present = live.snapshot();
    assert_eq!(
        TestMassSnapshot::from_bytes(&assert_round_trip(&present)).expect("décodage"),
        present
    );

    // Événement de retrait.
    let mut removal = propagator(
        &[moon_at_origin()],
        None,
        &[
            particle([4.0e8, 1.0e8, 0.0], [-1.0e3, 0.0, 0.0]),
            particle([5.0e8, 1.0e8, 0.0], [-1.0e3, 0.0, 0.0]),
        ],
        1,
    );
    removal.advance_validated_to(BLOCK_S).expect("bloc");
    removal.remove_particle(0).expect("retrait");
    let snapshot = removal.snapshot_at(0.5 * BLOCK_S).expect("snapshot");
    assert_eq!(snapshot.final_len() + 1, snapshot.len());
    assert_eq!(
        TestMassSnapshot::from_bytes(&assert_round_trip(&snapshot)).expect("décodage"),
        snapshot
    );

    // Examen de Roche armé, puis entrée de Roche portée par la particule.
    let (armed, _) = armed_scene();
    let snapshot = armed.snapshot();
    assert_eq!(
        TestMassSnapshot::from_bytes(&assert_round_trip(&snapshot)).expect("décodage"),
        snapshot
    );
    let snapshot = tidal_entry_scene().snapshot();
    assert_eq!(
        TestMassSnapshot::from_bytes(&assert_round_trip(&snapshot)).expect("décodage"),
        snapshot
    );
}

fn three_body_integrator(steps: usize) -> Ias15 {
    let scene = common::r1_scene();
    let mut it = Ias15::new(Ias15Config::default()).expect("config");
    it.reset(&scene.state, common::forces(true)).expect("reset");
    for _ in 0..steps {
        step_natural(&mut it).expect("pas");
    }
    it
}

#[test]
fn an_integrator_snapshot_round_trips_before_and_after_steps_and_uninitialised() {
    for steps in [0, 1, 7] {
        let snapshot = three_body_integrator(steps).snapshot();
        let bytes = assert_round_trip(&snapshot);
        // Le décodage restitue un état d'où l'état massif est le même.
        let mut a = Ias15::new(Ias15Config::default()).expect("config");
        a.restore(&snapshot);
        let mut b = Ias15::new(Ias15Config::default()).expect("config");
        b.restore(&Ias15Snapshot::from_bytes(&bytes).expect("décodage"));
        assert_eq!(a.state(), b.state(), "{steps} pas");
        assert_eq!(a.step_polynomial(), b.step_polynomial(), "{steps} pas");
    }
    let uninitialised = Ias15::new(Ias15Config::default())
        .expect("config")
        .snapshot();
    assert_round_trip(&uninitialised);
}

// ---------------------------------------------------------------------------------------------------------
// h2

fn advance_recording(h: &mut Harness, t: f64, snaps: &mut Vec<(f64, Ias15Snapshot)>) {
    let need = h.prop.coverage_needed_tdb_s(t);
    while h.massive.time_tdb_s() < need {
        snaps.push((h.massive.time_tdb_s(), h.massive.snapshot()));
        step_natural(&mut h.massive).expect("pas massif");
        h.prop
            .push_polynomial(h.massive.step_polynomial())
            .expect("anneau");
    }
    h.prop.advance_validated_to(t).expect("blocs");
}

type Bits = (Vec<u64>, Vec<u64>, usize);

fn bits_of(massive: &Ias15, prop: &TestMassPropagator) -> Bits {
    let state = massive.state();
    let mut massive_bits: Vec<u64> = state
        .bodies
        .iter()
        .flat_map(|b| b.position_m.into_iter().chain(b.velocity_m_per_s))
        .map(f64::to_bits)
        .collect();
    massive_bits.push(state.t_tdb_s.to_bits());
    let tm_bits = (0..prop.len())
        .flat_map(|i| {
            let (x, v) = prop.validated_state(i);
            x.into_iter().chain(v)
        })
        .map(f64::to_bits)
        .collect();
    (massive_bits, tm_bits, prop.contacts().len())
}

#[test]
fn a_decoded_snapshot_continues_like_the_original() {
    let scene = common::r1_scene();
    let (xs, vs) = heliocentric_population(
        &scene.state.bodies[0],
        40,
        20_261_115,
        (0.4, 30.0),
        0.6,
        20.0,
    );
    let mut reference = Harness::new(&scene.state, &xs, &vs, &Options::default());
    let mut snaps = Vec::new();
    advance_recording(
        &mut reference,
        scene.epoch_tdb_s + 40.0 * 86_400.0,
        &mut snaps,
    );
    let t_v = reference.prop.validated_time_tdb_s();
    assert!(
        t_v > scene.epoch_tdb_s + 40.0 * 86_400.0,
        "hors d'une frontière de bloc visée"
    );

    // Snapshots pris à t_v : massif au début du pas qui contient t_v, masses-tests à l'état commun.
    let massive_snapshot = snaps
        .iter()
        .rev()
        .find(|(start, _)| *start <= t_v)
        .map(|(_, s)| s.clone())
        .expect("snapshot massif");
    let tm_snapshot = reference.prop.snapshot();
    let params = reference.prop.config().params.clone();
    let field = reference.prop.config().field();
    let ias_config = reference.massive.config();

    // Aller-retour par les octets de chaque pièce.
    let massive_snapshot =
        Ias15Snapshot::from_bytes(&massive_snapshot.to_bytes()).expect("massif décodé");
    let tm_snapshot =
        TestMassSnapshot::from_bytes(&tm_snapshot.to_bytes()).expect("masses-tests décodées");
    let params = StepParams::from_bytes(&params.to_bytes()).expect("paramètres décodés");
    let field = TestMassField::from_bytes(&field.to_bytes()).expect("champ décodé");
    let ias_config = Ias15Config::from_bytes(&ias_config.to_bytes()).expect("config décodée");

    // Intégrateurs neufs, restaurés depuis les pièces décodées.
    let mut massive = Ias15::new(ias_config).expect("intégrateur");
    massive.restore(&massive_snapshot);
    let config = TestMassConfig::new(
        field.gm_m3_per_s2.clone(),
        field.radius_m.clone(),
        field.primary,
        field.solar_1pn,
        params,
    );
    let mut prop = TestMassPropagator::new(TestMassSet::empty(), config).expect("propagateur");
    prop.restore(&tm_snapshot);
    let mut resumed = Harness {
        massive,
        prop,
        drop_ring: false,
        massive_steps: 0,
    };

    for fraction in [0.25, 0.5, 1.0] {
        let target = t_v + fraction * JULIAN_YEAR_S;
        advance_recording(&mut reference, target, &mut snaps);
        let mut ignored = Vec::new();
        advance_recording(&mut resumed, target, &mut ignored);
        let (a, b) = (
            bits_of(&reference.massive, &reference.prop),
            bits_of(&resumed.massive, &resumed.prop),
        );
        assert_eq!(a.0, b.0, "état massif à t_v + {fraction} an");
        assert_eq!(a.1, b.1, "masses-tests à t_v + {fraction} an");
        assert_eq!(a.2, b.2, "contacts à t_v + {fraction} an");
        // Les compteurs dépendent de l'estimation initiale de `b` de chaque pas : ils trahissent un prédicteur perdu.
        let counters = |m: &Ias15| {
            (
                m.accepted_step_count(),
                m.iteration_count(),
                m.force_eval_count(),
                m.rejection_count(),
            )
        };
        assert_eq!(
            counters(&reference.massive),
            counters(&resumed.massive),
            "compteurs de l'intégrateur à t_v + {fraction} an"
        );
    }
}

// ---------------------------------------------------------------------------------------------------------
// h3

struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 11
    }
}

/// Un snapshot de masses-tests écrit à la main : deux particules (la seconde en contact, avec une entrée de Roche), un
/// événement de chaque sorte, deux examens armés. Rend les octets et l'effectif des particules.
fn hand_made_test_mass_bytes() -> Vec<u8> {
    let mut w = Ref::default();
    w.f(&[1.0e8, 5.0e6, 2.764_8e6, 1.0e-9]); // t_g, t_common, dt_max, epsilon
    w.u(&[2]); // particules
    for k in 0..2_u64 {
        let base = 10.0 * (k + 1) as f64;
        w.f(&[base, base + 1.0, base + 2.0]); // x
        w.f(&[-base, 1.0, 2.0]); // v
        w.f(&[0.5, -0.0, 5.0e-324]); // cs_x
        w.f(&[1.0, 2.0, 3.0]); // cs_v
        w.f(&(0..21).map(|i| i as f64 * 0.25).collect::<Vec<_>>()); // b_prev
        w.f(&(0..21).map(|i| -(i as f64) * 0.125).collect::<Vec<_>>()); // be_prev
        w.f(&[128.0, 64.0]); // dt_suggested, dt_prev
        w.b(&[1 - k as u8]); // first_step
        w.f(&[7.0, 3.0e3]); // props
        if k == 1 {
            w.b(&[1]).f(&[1.5e6]).u(&[0]); // contact : t_rel, corps
            w.u(&[1]).f(&[1.25e6]).u(&[0]); // une entrée de Roche
        } else {
            w.b(&[0]).u(&[0]);
        }
    }
    w.u(&[4]); // événements
    w.u(&[0])
        .f(&[3.0e6, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 9.0, 8.0]); // Add
    w.u(&[1, 0]).f(&[3.1e6, 1.0, 1.0, 1.0, 2.0, 2.0, 2.0]); // Set(index 0)
    w.u(&[3, 1]).f(&[3.2e6, 11.0, 12.0]); // Props(index 1)
    w.u(&[2, 2]); // Remove(index 2 : l'ajoutée)
    w.u(&[2]); // examens armés
    w.f(&[5.0e6]).b(&[1]).u(&[2, 0, 1]).b(&[0]); // particules [0, 1], tous les corps
    w.f(&[5.0e6]).b(&[0]).b(&[1]).u(&[1, 3]); // toutes les particules, corps [3]
    w.0
}

fn integrator_bytes() -> Vec<u8> {
    three_body_integrator(5).snapshot().to_bytes()
}

#[test]
fn every_truncation_and_every_byte_flip_is_refused_or_decoded_without_panic() {
    let step_params_bytes = step_params(1.5e8, DEFAULT_EPS).to_bytes();
    let force_bytes = ForceModel {
        kernel: ForceKernel::PerTarget,
        solar_1pn: true,
    }
    .to_bytes();
    let config_bytes = Ias15Config::default().to_bytes();
    let field_bytes = TestMassField {
        gm_m3_per_s2: vec![1.0e20, 4.0e14],
        radius_m: vec![7.0e8, 6.4e6],
        primary: Some(0),
        solar_1pn: true,
    }
    .to_bytes();
    let snapshot_bytes = hand_made_test_mass_bytes();
    let massive_bytes = integrator_bytes();
    TestMassSnapshot::from_bytes(&snapshot_bytes).expect("la pièce écrite à la main est valide");

    type Decoder = fn(&[u8]) -> Result<(), SimError>;
    fn decoder<T: StateCodec>() -> Decoder {
        |bytes| T::from_bytes(bytes).map(|_| ())
    }
    let cases: Vec<(&str, Vec<u8>, Decoder)> = vec![
        ("StepParams", step_params_bytes, decoder::<StepParams>()),
        ("ForceModel", force_bytes, decoder::<ForceModel>()),
        ("Ias15Config", config_bytes, decoder::<Ias15Config>()),
        ("TestMassField", field_bytes, decoder::<TestMassField>()),
        (
            "TestMassSnapshot",
            snapshot_bytes,
            decoder::<TestMassSnapshot>(),
        ),
        ("Ias15Snapshot", massive_bytes, decoder::<Ias15Snapshot>()),
    ];
    let mut rng = Lcg(0x5EED_0000_4D1F);
    let mut flips = 0;
    for (name, bytes, decode) in &cases {
        decode(bytes).unwrap_or_else(|e| panic!("{name} valide : {e}"));
        // Chaque préfixe strict est refusé.
        for len in 0..bytes.len() {
            assert!(
                decode(&bytes[..len]).is_err(),
                "{name} : préfixe de {len} octets accepté"
            );
        }
        // Des octets de reste sont refusés.
        let mut longer = bytes.clone();
        longer.push(0);
        assert!(decode(&longer).is_err(), "{name} : octet de reste accepté");
        // Octets inversés : erreur ou valeur, sans panique.
        for _ in 0..2_000 {
            let mut mutated = bytes.clone();
            let at = (rng.next() as usize) % mutated.len();
            mutated[at] ^= 1 << (rng.next() % 8);
            let _ = decode(&mutated);
            flips += 1;
        }
    }
    assert!(flips >= 10_000);

    // Effectifs démesurés : refusés avant toute allocation (ils feraient échouer l'allocation sinon).
    for huge in [
        u64::MAX,
        u64::MAX / 8,
        1 << 62,
        1 << 40,
        0x00FF_FFFF_FFFF_FFFF,
    ] {
        let mut field = TestMassField {
            gm_m3_per_s2: vec![1.0],
            radius_m: vec![1.0],
            primary: None,
            solar_1pn: false,
        }
        .to_bytes();
        field[..8].copy_from_slice(&huge.to_le_bytes());
        assert!(
            TestMassField::from_bytes(&field).is_err(),
            "champ, effectif {huge}"
        );
        let mut snapshot = hand_made_test_mass_bytes();
        snapshot[32..40].copy_from_slice(&huge.to_le_bytes());
        assert!(
            TestMassSnapshot::from_bytes(&snapshot).is_err(),
            "particules, effectif {huge}"
        );
        let mut massive = integrator_bytes();
        massive[..8].copy_from_slice(&huge.to_le_bytes());
        assert!(
            Ias15Snapshot::from_bytes(&massive).is_err(),
            "corps, effectif {huge}"
        );
    }
}

#[test]
fn a_reader_refuses_what_it_cannot_provide_without_panicking() {
    let mut r = ByteReader::new(&[]);
    assert!(r.u8("x").is_err() && r.u64("x").is_err() && r.f64("x").is_err());
    assert!(r.f64_vec(usize::MAX, "x").is_err());
    assert!(r.count(usize::MAX, "x").is_err());
    assert!(ByteReader::new(&[2]).bool("x").is_err());
}

// ---------------------------------------------------------------------------------------------------------
// h4

#[test]
fn the_layout_is_pinned() {
    assert_eq!(StepParams::CODEC, "step-params");
    assert_eq!(ForceModel::CODEC, "force-model");
    assert_eq!(Ias15Config::CODEC, "ias15-config");
    assert_eq!(TestMassField::CODEC, "test-mass-field");
    assert_eq!(TestMassSnapshot::CODEC, "test-mass-snapshot");
    assert_eq!(Ias15Snapshot::CODEC, "ias15-snapshot");
    assert_eq!(
        [
            StepParams::VERSION,
            ForceModel::VERSION,
            Ias15Config::VERSION,
            TestMassField::VERSION,
            TestMassSnapshot::VERSION,
            Ias15Snapshot::VERSION
        ],
        [1; 6],
        "toute modification de disposition exige d'augmenter VERSION"
    );

    // Octets littéraux : 1.0 = 0x3FF0..., 2.0 = 0x4000..., 0.5 = 0x3FE0..., 3 = 3u64.
    let params = StepParams {
        dt_max_massive_s: 1.0,
        dt_max_test_mass_s: 2.0,
        epsilon: 0.5,
        safety_factor: 0.25,
        corrector_threshold: 4.0,
        corrector_max_iterations: 12,
        level_max: 20,
        limiter_eta: 8.0,
        grid_origin_tdb_s: -0.0,
    };
    let expected: Vec<u8> = [
        "000000000000f03f", // dt_max_massive_s = 1
        "0000000000000040", // dt_max_test_mass_s = 2
        "000000000000e03f", // epsilon = 0,5
        "000000000000d03f", // safety_factor = 0,25
        "0000000000001040", // corrector_threshold = 4
        "0c00000000000000", // corrector_max_iterations = 12 (u64)
        "1400000000000000", // level_max = 20 (u64)
        "0000000000002040", // limiter_eta = 8
        "0000000000000080", // grid_origin_tdb_s = -0,0
    ]
    .iter()
    .flat_map(|h| hex(h))
    .collect();
    assert_eq!(params.to_bytes(), expected);

    let model = ForceModel {
        kernel: ForceKernel::PerTarget,
        solar_1pn: true,
    };
    assert_eq!(model.to_bytes(), hex("010000000000000001")); // noyau PerTarget = 1 (u64), 1PN = 1 (u8)
    let config = Ias15Config {
        eps: 1.0,
        threads: 3,
        encounter_limiter: true,
    };
    assert_eq!(config.to_bytes(), hex("000000000000f03f030000000000000001"));
    let field = TestMassField {
        gm_m3_per_s2: vec![1.0, 2.0],
        radius_m: vec![0.5],
        primary: Some(1),
        solar_1pn: false,
    };
    let mut w = Ref::default();
    w.u(&[2])
        .f(&[1.0, 2.0])
        .u(&[1])
        .f(&[0.5])
        .b(&[1])
        .u(&[1])
        .b(&[0]);
    assert_eq!(
        field.to_bytes(),
        w.0,
        "gm (effectif, valeurs), rayons (effectif, valeurs), primaire (option), 1PN"
    );
    // `decode` valide : des longueurs différentes sont refusées par `TestMassField::validate`.
    assert!(TestMassField::from_bytes(&w.0).is_err());

    // Snapshot de masses-tests : l'écriture à la main se relit et se réécrit à l'octet près.
    let bytes = hand_made_test_mass_bytes();
    let snapshot =
        TestMassSnapshot::from_bytes(&bytes).expect("lecture de la disposition documentée");
    assert_eq!(snapshot.to_bytes(), bytes);
    assert_eq!((snapshot.len(), snapshot.final_len()), (2, 2));
    assert_eq!(snapshot.dt_max_s(), 2.764_8e6);
    assert_eq!(snapshot.time_tdb_s(), 1.0e8 + 5.0e6);

    // Snapshot IAS15 d'un intégrateur neuf à deux corps : tous les champs sont connus.
    let state = pandora_sim::State {
        t_tdb_s: 100.0,
        bodies: vec![
            pandora_sim::BodyState {
                gm_m3_per_s2: 1.0e20,
                radius_m: 7.0e8,
                position_m: [1.0, 2.0, 3.0],
                velocity_m_per_s: [4.0, 5.0, 6.0],
            },
            pandora_sim::BodyState {
                gm_m3_per_s2: 0.0,
                radius_m: 0.0,
                position_m: [7.0, 8.0, 9.0],
                velocity_m_per_s: [10.0, 11.0, 12.0],
            },
        ],
    };
    let mut it = Ias15::new(Ias15Config::default()).expect("config");
    it.reset(
        &state,
        ForceModel {
            kernel: ForceKernel::Pairwise,
            solar_1pn: false,
        },
    )
    .expect("reset");
    let n = 2usize;
    let zeros = |k: usize| vec![0.0; k];
    let mut w = Ref::default();
    w.u(&[n as u64]); // corps
    w.f(&[Ias15Config::default().eps]).u(&[0]).b(&[0]); // eps, noyau Pairwise = 0, 1PN
    w.f(&[100.0, 0.0]); // t_hi, t_lo
    w.u(&[0, 0, 0, 0]); // pas, itérations, évaluations de force, rejets
    w.f(&[0.01 * 86_400.0, 0.0]); // dt_next (0,01 j), dt_prev
    w.b(&[1, 0, 0]); // first_step, has_poly, a0_valid
    w.u(&[0]).f(&[0.0]).b(&[0]); // last_iterations, proposed_dt, predicted
    w.f(&[1.0e20, 0.0]); // gm
    w.f(&[1.0, 2.0, 3.0, 7.0, 8.0, 9.0]); // pos
    w.f(&[4.0, 5.0, 6.0, 10.0, 11.0, 12.0]); // vel
    w.f(&zeros(6)).f(&zeros(6)); // cs_pos, cs_vel
    w.f(&[0.0, 1.0, 1.0]); // poly : t0, dt, t1
    w.f(&zeros(6)).f(&zeros(6)).f(&zeros(6)).f(&zeros(42)); // poly : position, vitesse, accélération, b
    w.f(&zeros(42)).f(&zeros(42)); // b_prev, be_prev
    w.f(&[7.0e8, 0.0]); // rayons
    assert_eq!(it.snapshot().to_bytes(), w.0);
}

fn hex(text: &str) -> Vec<u8> {
    (0..text.len() / 2)
        .map(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).expect("hexadécimal"))
        .collect()
}

// ---------------------------------------------------------------------------------------------------------
// h5

fn patched(bytes: &[u8], offset: usize, value: f64) -> Vec<u8> {
    let mut out = bytes.to_vec();
    out[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
    out
}

#[test]
fn non_finite_values_are_refused_at_decode() {
    let non_finite = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY];
    let expect_invalid = |what: &str, result: Result<(), SimError>| match result {
        Err(SimError::Invalid(_)) => {}
        other => panic!("{what} : Invalid attendu, reçu {other:?}"),
    };

    let params = step_params(0.0, DEFAULT_EPS).to_bytes();
    for field in [0, 1, 2, 3, 4, 7, 8] {
        for v in non_finite {
            expect_invalid(
                &format!("StepParams champ {field}"),
                StepParams::from_bytes(&patched(&params, 8 * field, v)).map(|_| ()),
            );
        }
    }
    for v in non_finite {
        expect_invalid(
            "Ias15Config.eps",
            Ias15Config::from_bytes(&patched(&Ias15Config::default().to_bytes(), 0, v)).map(|_| ()),
        );
    }
    let field = TestMassField {
        gm_m3_per_s2: vec![1.0e20, 4.0e14],
        radius_m: vec![7.0e8, 6.4e6],
        primary: Some(0),
        solar_1pn: false,
    }
    .to_bytes();
    for offset in [8, 16, 8 + 16 + 8, 8 + 16 + 8 + 8] {
        for v in non_finite {
            expect_invalid(
                &format!("TestMassField offset {offset}"),
                TestMassField::from_bytes(&patched(&field, offset, v)).map(|_| ()),
            );
        }
    }
    // Snapshot de masses-tests : en-tête (4 f64), puis x[0] de la première particule (après l'effectif).
    let snapshot = hand_made_test_mass_bytes();
    for offset in [0, 8, 16, 24, 40, 40 + 8 * 12, 40 + 8 * 54] {
        for v in non_finite {
            expect_invalid(
                &format!("TestMassSnapshot offset {offset}"),
                TestMassSnapshot::from_bytes(&patched(&snapshot, offset, v)).map(|_| ()),
            );
        }
    }
    // Snapshot IAS15 : après l'effectif, `eps` ; puis les positions.
    let massive = integrator_bytes();
    // Décalages : `eps` (8), `t_hi` (25 : après le noyau u64 et le booléen 1PN), `dt_next` (73), dernier rayon.
    for offset in [8, 25, 73, massive.len() - 8] {
        for v in non_finite {
            expect_invalid(
                &format!("Ias15Snapshot offset {offset}"),
                Ias15Snapshot::from_bytes(&patched(&massive, offset, v)).map(|_| ()),
            );
        }
    }
}

#[test]
fn invalid_flags_tags_and_ranges_are_refused() {
    // Indicateur booléen hors de {0, 1}, noyau inconnu.
    let mut model = ForceModel {
        kernel: ForceKernel::Pairwise,
        solar_1pn: false,
    }
    .to_bytes();
    model[8] = 2;
    assert!(ForceModel::from_bytes(&model).is_err());
    model[8] = 0;
    model[0] = 7;
    assert!(ForceModel::from_bytes(&model).is_err());
    // Configuration : `eps` > 0, `threads` dans [1, 1024].
    for (eps, threads) in [(0.0, 1_u64), (-1.0, 1), (1.0e-9, 0), (1.0e-9, 1 << 40)] {
        let mut bytes = Ref::default();
        bytes.f(&[eps]).u(&[threads]).b(&[0]);
        assert!(
            Ias15Config::from_bytes(&bytes.0).is_err(),
            "eps {eps}, fils {threads}"
        );
    }
    // Étiquette d'événement inconnue ; indice de retrait hors du jeu (3 particules après l'ajout, indice 3).
    let good = hand_made_test_mass_bytes();
    let events_start = good.len() - hand_made_events_and_armed_len();
    let first_tag = events_start + 8;
    let mut bad_tag = good.clone();
    bad_tag[first_tag..first_tag + 8].copy_from_slice(&9_u64.to_le_bytes());
    assert!(TestMassSnapshot::from_bytes(&bad_tag).is_err());
    let armed_len = 8 + (8 + 1 + 24 + 1) + (8 + 1 + 1 + 8 + 8);
    let remove_index = good.len() - armed_len - 8;
    let mut bad_index = good.clone();
    bad_index[remove_index..remove_index + 8].copy_from_slice(&3_u64.to_le_bytes());
    assert!(TestMassSnapshot::from_bytes(&bad_index).is_err());
    let mut good_index = good.clone();
    good_index[remove_index..remove_index + 8].copy_from_slice(&0_u64.to_le_bytes());
    assert!(TestMassSnapshot::from_bytes(&good_index).is_ok());
}

fn hand_made_events_and_armed_len() -> usize {
    // Octets des sections « événements » et « examens armés » écrites par `hand_made_test_mass_bytes` :
    // effectif (8), Add (8 + 9 x 8), Set (16 + 7 x 8), Props (16 + 3 x 8), Remove (16), effectif (8),
    // examen 1 (8 + 1 + 8 + 3 x 8 + 1), examen 2 (8 + 1 + 1 + 8 + 8).
    8 + (8 + 72) + (16 + 56) + (16 + 24) + 16 + 8 + (8 + 1 + 24 + 1) + (8 + 1 + 1 + 8 + 8)
}

/// Audit 2026-12-08 (1) : un état de reprise qui annonce plus de `MAX_MASSIVE_BODIES` corps est refusé pour cette raison,
/// même quand les octets restants suffiraient à les porter.
#[test]
fn an_integrator_snapshot_over_the_massive_body_cap_is_refused() {
    assert_eq!(pandora_sim::codec::MAX_MASSIVE_BODIES, 512);
    let n = 513;
    let mut bytes = (n as u64).to_le_bytes().to_vec();
    bytes.resize(8 + n * 86 * 8, 0);
    let err = Ias15Snapshot::from_bytes(&bytes).expect_err("au-delà du plafond");
    assert!(err.to_string().contains("au plus"), "{err}");
}
