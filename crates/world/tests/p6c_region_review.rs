//! Corrections de la revue des sous-lots P6c1 et P6e1 côté région N-corps (plan-p6.md § P6c1, § P6e1 ; ADR-0009 règle 5 ;
//! ADR-0023 points 1 à 3 et 6).
//!
//! | Test | Critère |
//! |---|---|
//! | m1 `m1_*` | deux masses-tests en chute vers le Soleil (contacts à 43 s d'écart), `occurrences_until(1 an)` puis résolution du contact tardif : reprise de la règle 5 ; l'état à l'instant de la région reste lisible |
//! | m2 `m2_*` | `set_contact_props` à `t_e` < temps validé : contact calculé avec le nouveau rayon ; trajectoires égales bit à bit à celles d'un témoin sans propriétés |
//! | m3 `m3_*` | masse-test de GM > 0 (`spawn-body`) acceptée ; champ massif et autres trajectoires inchangés bit à bit |
//! | mm `mm_*` | contact massif en attente avant `t_e` : `hard_sync` refuse même quand le pas du contact finit après `t_e` |
//!
//! Scène : Soleil (primaire, 1PN) + Terre + Lune circulaires à `t0 = 0` ; GM Soleil `GM_SUN_M3_PER_S2`, GM Terre
//! 3,986 004 355 07e14 et GM Lune 4,902 800 118e12 m^3/s^2 (constantes.md § masses, DE440), rayons 6 371 008,4 m,
//! 1 737 400 m et 6,957e8 m (constantes.md § rayons). Distances, vitesses et phases : paramètres de scène.

mod support;

use pandora_events::Change;
use pandora_model::{CategoryId, DynamicsRole, ObjectId, StateVector};
use pandora_sim::constants::{AU_M, DAY_S, DEFAULT_EPS, GM_SUN_M3_PER_S2, JULIAN_YEAR_S};
use pandora_sim::det_math::{cos, sin};
use pandora_sim::testmass::TestMassProps;
use pandora_sim::{ForceKernel, ForceModel, Ias15, Ias15Config, Integrator};
use pandora_world::region::nbody::default_step_params;
use pandora_world::region::{NBodyRegion, Occurrence, RegionPropagator};
use pandora_world::world::{RegionBody, RegionBuild};
use support::{object, state};

const GM_EARTH: f64 = 3.986_004_355_07e14;
const GM_MOON: f64 = 4.902_800_118e12;
const R_SUN_M: f64 = 6.957e8;
const R_EARTH_M: f64 = 6_371_008.4;
const R_MOON_M: f64 = 1_737_400.0;
const MOON_DISTANCE_M: f64 = 3.844e8;
const EARTH_PHASE_RAD: f64 = 0.3;
const MOON_PHASE_RAD: f64 = 4.141_592_653_589_793;
const SUN_FALL_PHASE_RAD: f64 = 2.0;
const TM_RADIUS_M: f64 = 1.0e3;
const INTRUDER_PHASE_RAD: f64 = 1.0;
const INTRUDER_GM: f64 = 0.1 * GM_EARTH;
const INTRUDER_RADIUS_M: f64 = 2.0e6;
const INTRUDER_DISTANCE_M: f64 = 1.2e9;
const INTRUDER_SPEED_M_PER_S: f64 = 5.0e3;

type Vec3 = [f64; 3];

fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn bits(s: &StateVector) -> Vec<u64> {
    s.position_m
        .iter()
        .chain(&s.velocity_m_per_s)
        .map(|v| v.to_bits())
        .collect()
}

fn circular(center: &StateVector, gm: f64, radius_m: f64, phase: f64) -> StateVector {
    let v = (gm / radius_m).sqrt();
    StateVector {
        position_m: add(
            center.position_m,
            [radius_m * cos(phase), radius_m * sin(phase), 0.0],
        ),
        velocity_m_per_s: add(
            center.velocity_m_per_s,
            [-v * sin(phase), v * cos(phase), 0.0],
        ),
    }
}

fn body(id: u64, role: DynamicsRole, s: StateVector, gm: f64, radius_m: f64) -> RegionBody {
    RegionBody {
        id: ObjectId(id),
        role,
        state: s,
        gm_m3_per_s2: gm,
        radius_m,
    }
}

/// Soleil (id 0), Terre (id 1), Lune (id 2), puis les masses-tests ajoutées.
struct Scene {
    sun: StateVector,
    earth: StateVector,
    moon: StateVector,
    bodies: Vec<RegionBody>,
}

fn scene() -> Scene {
    let sun = state([0.0; 3], [0.0; 3]);
    let earth = circular(&sun, GM_SUN_M3_PER_S2, AU_M, EARTH_PHASE_RAD);
    let moon = circular(&earth, GM_EARTH, MOON_DISTANCE_M, MOON_PHASE_RAD);
    Scene {
        sun,
        earth,
        moon,
        bodies: vec![
            body(0, DynamicsRole::Massive, sun, GM_SUN_M3_PER_S2, R_SUN_M),
            body(1, DynamicsRole::Massive, earth, GM_EARTH, R_EARTH_M),
            body(2, DynamicsRole::Massive, moon, GM_MOON, R_MOON_M),
        ],
    }
}

impl Scene {
    /// Masse-test en chute radiale vers le Soleil depuis `distance_au` (vitesse tangentielle nulle à `1e-3` près :
    /// périhélie sous le rayon solaire), phase `SUN_FALL_PHASE_RAD` + `dphase`.
    fn add_sun_fall(&mut self, id: u64, distance_au: f64, dphase: f64) {
        let p = SUN_FALL_PHASE_RAD + dphase;
        let r = distance_au * AU_M;
        let s = state([r * cos(p), r * sin(p), 0.0], [0.0; 3]);
        self.bodies
            .push(body(id, DynamicsRole::TestMass, s, 0.0, 0.0));
    }

    /// Corps massif de passage qui fonce sur la Terre (opposé à la Lune) : contact massif–massif au bout de ~2,8 j.
    fn add_intruder(&mut self, id: u64) {
        let u = [cos(INTRUDER_PHASE_RAD), sin(INTRUDER_PHASE_RAD), 0.0];
        let s = StateVector {
            position_m: add(self.earth.position_m, u.map(|c| c * INTRUDER_DISTANCE_M)),
            velocity_m_per_s: add(
                self.earth.velocity_m_per_s,
                u.map(|c| -c * INTRUDER_SPEED_M_PER_S),
            ),
        };
        self.bodies.push(body(
            id,
            DynamicsRole::Massive,
            s,
            INTRUDER_GM,
            INTRUDER_RADIUS_M,
        ));
    }

    /// Masse-test sur une orbite circulaire à 2 au (sans contact).
    fn add_quiet_tm(&mut self, id: u64) {
        let s = circular(&self.sun, GM_SUN_M3_PER_S2, 2.0 * AU_M, 5.0);
        self.bodies
            .push(body(id, DynamicsRole::TestMass, s, 0.0, 0.0));
    }

    /// Masse-test qui frôle la Lune : à `distance_m` au-dessus (axe z), vitesse relative `speed`, décalage `b_m`.
    fn add_moon_graze(&mut self, id: u64, distance_m: f64, speed: f64, b_m: f64) {
        let s = StateVector {
            position_m: add(self.moon.position_m, [b_m, 0.0, distance_m]),
            velocity_m_per_s: add(self.moon.velocity_m_per_s, [0.0, 0.0, -speed]),
        };
        self.bodies
            .push(body(id, DynamicsRole::TestMass, s, 0.0, 0.0));
    }

    fn build(&self) -> RegionBuild {
        RegionBuild {
            non_gravity: Vec::new(),
            flat_planets: Default::default(),
            zonal: None,
            systems: None,
            t0_tdb_s: 0.0,
            grid_epoch_tdb_s: 0.0,
            primary: Some(ObjectId(0)),
            solar_1pn: true,
            test_mass_categories: vec![CategoryId::new("speck")],
            bodies: self.bodies.clone(),
        }
    }

    fn local_of(&self, id: u64) -> usize {
        self.bodies
            .iter()
            .position(|b| b.id == ObjectId(id))
            .unwrap()
    }
}

fn region(sc: &Scene) -> NBodyRegion<Ias15> {
    let build = sc.build();
    NBodyRegion::new(
        &build,
        Ias15::new(Ias15Config {
            encounter_limiter: true,
            ..Ias15Config::default()
        })
        .unwrap(),
        ForceModel {
            kernel: ForceKernel::Pairwise,
            solar_1pn: true,
        },
        default_step_params(build.grid_epoch_tdb_s, DEFAULT_EPS),
        1,
    )
    .expect("région")
}

fn with_radius(r: &mut NBodyRegion<Ias15>, sc: &Scene, ids: &[u64]) {
    for id in ids {
        r.set_contact_props(
            sc.local_of(*id),
            TestMassProps {
                radius_m: TM_RADIUS_M,
                gm_m3_per_s2: 0.0,
            },
        )
        .unwrap();
    }
}

fn contact_times(occ: &[Occurrence]) -> Vec<f64> {
    occ.iter().map(Occurrence::t_tdb_s).collect()
}

// ---------------------------------------------------------------------------------------------------------
// m3

#[test]
fn m3_a_test_mass_with_a_gm_is_accepted_and_never_enters_the_field() {
    let mut sc = scene();
    sc.add_quiet_tm(10);
    let t_e = 5.0 * DAY_S;
    let mut with = region(&sc);
    let mut witness = region(&sc);
    with.advance_to(t_e).unwrap();
    witness.advance_to(t_e).unwrap();
    // `spawn-body` écrit gm = G m sur une masse-test (météore sous 1e16 kg) : 1e5 m^3/s^2 (~1,5e15 kg).
    let mut meteor = object(50, "speck", "météore", 0, 1.0e5, TM_RADIUS_M);
    meteor.region = pandora_model::RegionId(0);
    let s = state(
        add(sc.moon.position_m, [0.0, 0.0, 5.0e7]),
        sc.moon.velocity_m_per_s,
    );
    with.apply(
        &Change::AddObject {
            object: meteor,
            state: Some(s),
        },
        None,
    )
    .expect("une masse-test de GM > 0 est admise");
    assert_eq!(with.test_mass_count(), witness.test_mass_count() + 1);
    let added = with.propagator().particle_props(with.test_mass_count() - 1);
    assert_eq!(added.radius_m, TM_RADIUS_M);
    assert!(added.gm_m3_per_s2 > 0.0, "le GM sert aux contacts");
    // Le champ massif et les trajectoires des autres corps ne changent pas d'un bit, avant comme après.
    assert_eq!(with.field(), witness.field());
    assert_eq!(with.massive_bodies().len(), witness.massive_bodies().len());
    for t in [t_e, 20.0 * DAY_S, 90.0 * DAY_S] {
        with.advance_to(t).unwrap();
        witness.advance_to(t).unwrap();
        for local in 0..sc.bodies.len() {
            assert_eq!(
                bits(&with.state(local, t).unwrap()),
                bits(&witness.state(local, t).unwrap()),
                "local {local} à {t}"
            );
        }
    }
}

// ---------------------------------------------------------------------------------------------------------
// m1

/// Deux masses-tests en chute radiale vers le Soleil depuis 1,5 au, à un angle d'écart choisi pour que les contacts
/// soient à quelques dizaines de secondes l'un de l'autre.
fn two_sun_falls() -> Scene {
    let mut sc = scene();
    sc.add_sun_fall(10, 1.5, 0.0);
    sc.add_sun_fall(11, 1.5 * (1.0 + 2.8e-6), 0.5);
    sc
}

#[test]
fn m1_the_state_at_the_region_instant_stays_readable_after_a_one_year_sweep() {
    let sc = two_sun_falls();
    let mut r = region(&sc);
    with_radius(&mut r, &sc, &[10, 11]);
    let t_region = r.time_tdb_s();
    let occ = r.occurrences_until(JULIAN_YEAR_S).expect("survenues");
    let times = contact_times(&occ);
    println!("m1 : contacts à {times:?} s");
    assert_eq!(occ.len(), 2, "{occ:?}");
    assert!(times[0] > 3.0 * 32.0 * DAY_S, "contact au-delà de 3 blocs");
    for local in 0..sc.bodies.len() {
        r.state(local, t_region)
            .unwrap_or_else(|e| panic!("état du local {local} à l'instant de la région : {e:?}"));
    }
    assert_eq!(
        r.earliest_readable_tdb_s().map(|t| t <= t_region),
        Some(true)
    );
}

#[test]
fn m1_the_rule_5_resumes_when_the_contact_is_more_than_three_blocks_after_the_region_instant() {
    let sc = two_sun_falls();
    let mut r = region(&sc);
    with_radius(&mut r, &sc, &[10, 11]);
    let occ = r.occurrences_until(JULIAN_YEAR_S).expect("survenues");
    assert_eq!(occ.len(), 2, "{occ:?}");
    let times = contact_times(&occ);
    // Le contact tardif : la reprise trouve le premier, à plus de CONTACT_TIME_TOLERANCE_S d'écart.
    let res = r
        .resolve_contact(times[1])
        .expect("résolution du contact tardif");
    println!("m1 : {res:?}");
    assert!(res.iterations >= 2, "{res:?}");
    assert!((res.t_tdb_s - times[0]).abs() <= 1.0e-3, "{res:?}");
    assert!(!res.contacts.is_empty(), "{res:?}");
    assert_eq!(r.time_tdb_s(), res.t_tdb_s);
}

// ---------------------------------------------------------------------------------------------------------
// m2

const GRAZE_DISTANCE_M: f64 = 3.0e8;
const GRAZE_SPEED_M_PER_S: f64 = 3.0e4;
const GRAZE_OFFSET_M: f64 = 2.6e6;
const NEW_RADIUS_M: f64 = 1.0e6;

#[test]
fn m2_props_set_at_the_event_instant_drive_the_contacts_after_it() {
    let mut sc = scene();
    sc.add_moon_graze(10, GRAZE_DISTANCE_M, GRAZE_SPEED_M_PER_S, GRAZE_OFFSET_M);
    let local = sc.local_of(10);
    let props = TestMassProps {
        radius_m: NEW_RADIUS_M,
        gm_m3_per_s2: 0.0,
    };
    // Référence : propriétés posées à t = 0.
    let mut reference = region(&sc);
    reference.set_contact_props(local, props).unwrap();
    let expected = reference.occurrences_until(DAY_S).unwrap();
    assert_eq!(expected.len(), 1, "{expected:?}");
    let t_contact = expected[0].t_tdb_s();
    // Témoin sans propriétés : mêmes trajectoires, aucune survenue.
    let mut witness = region(&sc);
    assert!(witness.occurrences_until(DAY_S).unwrap().is_empty());
    // Propriétés posées à t_e = 600 s alors que le temps validé est la fin du bloc de 32 j.
    let t_e = 600.0;
    assert!(t_e < t_contact);
    let mut late = region(&sc);
    late.advance_to(t_e).unwrap();
    assert!(late.propagator().validated_time_tdb_s() > 10.0 * t_e);
    late.set_contact_props(local, props).unwrap();
    let got = late.occurrences_until(DAY_S).unwrap();
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(got[0].t_tdb_s(), t_contact);
    // Les trajectoires ne changent pas : bits égaux à ceux du témoin sans propriétés, avant le contact.
    for t in [t_e, 0.5 * t_contact, 0.99 * t_contact] {
        assert_eq!(
            bits(&late.state(local, t).unwrap()),
            bits(&witness.state(local, t).unwrap()),
            "à {t} s"
        );
    }
}

// ---------------------------------------------------------------------------------------------------------
// mm

#[test]
fn mm_a_pending_massive_contact_before_t_e_refuses_the_cut_even_when_its_step_ends_after_t_e() {
    let mut sc = scene();
    sc.add_intruder(3);
    let mut r = region(&sc);
    let occ = r.occurrences_until(5.0 * DAY_S).expect("survenues");
    assert_eq!(occ.len(), 1, "{occ:?}");
    let t_cm = occ[0].t_tdb_s();
    // Le pas du contact finit après `t_e` : le contrôle `massive.time < t_e` ne le voyait pas.
    let step_end = r.massive().time_tdb_s();
    let t_e = 0.5 * (t_cm + step_end);
    println!("mm : contact {t_cm} s, t_e {t_e} s, fin du pas {step_end} s");
    assert!(
        t_cm < t_e && t_e < step_end,
        "le pas du contact contient t_e"
    );
    let err = r
        .hard_sync(t_e, false)
        .expect_err("contact en attente avant t_e");
    println!("mm : {err:?}");
    // Rien n'est modifié : la survenue est toujours là et se résout.
    assert_eq!(r.occurrences_until(5.0 * DAY_S).unwrap(), occ);
    r.resolve_contact(t_cm).expect("résolution");
}
// ---------------------------------------------------------------------------------------------------------
// m5

const T_E_S: f64 = 12.3 * DAY_S;

/// Région à `T_E_S` avec une masse-test ajoutée à `h` m au-dessus de la surface de la Lune (rayon de la
/// masse-test `TM_RADIUS_M`) : en recouvrement à `T_E_S` si `h < TM_RADIUS_M`.
fn region_with_overlapping_tm(h: f64, outward_m_per_s: f64) -> (NBodyRegion<Ias15>, usize) {
    let mut sc = scene();
    sc.add_quiet_tm(10);
    let mut r = region(&sc);
    r.advance_to(T_E_S).unwrap();
    let moon_now = r.state(2, T_E_S).unwrap();
    let s = state(
        add(moon_now.position_m, [0.0, 0.0, R_MOON_M + h]),
        add(moon_now.velocity_m_per_s, [0.0, 0.0, outward_m_per_s]),
    );
    let obj = object(50, "speck", "poussière", 0, 0.0, TM_RADIUS_M);
    r.apply(
        &Change::AddObject {
            object: obj,
            state: Some(s),
        },
        None,
    )
    .unwrap();
    (r, sc.bodies.len())
}

#[test]
fn m5_an_overlap_at_h_0_is_confirmed_as_a_contact_at_t_e() {
    let (mut r, tm) = region_with_overlapping_tm(500.0, 0.0);
    let occ = r.occurrences_until(T_E_S + DAY_S).unwrap();
    assert_eq!(occ.len(), 1, "{occ:?}");
    assert_eq!(occ[0].t_tdb_s(), T_E_S);
    let res = r.resolve_contact(T_E_S).expect("résolution");
    assert_eq!(res.iterations, 1, "{res:?}");
    assert_eq!(
        res.contacts.iter().map(|c| (c.a, c.b)).collect::<Vec<_>>(),
        vec![(2, tm)],
        "{res:?}"
    );
}

#[test]
fn m5_a_radius_raised_into_a_body_at_t_e_is_confirmed_as_a_contact_at_t_e() {
    let (mut r, tm) = region_with_overlapping_tm(5.0e3, 3000.0);
    assert!(r.occurrences_until(T_E_S + DAY_S).unwrap().is_empty());
    r.set_contact_props(
        tm,
        TestMassProps {
            radius_m: 2.0e4,
            gm_m3_per_s2: 0.0,
        },
    )
    .unwrap();
    let occ = r.occurrences_until(T_E_S + DAY_S).unwrap();
    assert_eq!(occ.len(), 1, "{occ:?}");
    assert_eq!(occ[0].t_tdb_s(), T_E_S);
    let res = r.resolve_contact(T_E_S).expect("résolution");
    assert_eq!(res.contacts.len(), 1, "{res:?}");
}

// ---------------------------------------------------------------------------------------------------------
// m6

#[test]
fn m6_a_short_dt_max_after_a_massive_event_keeps_the_resolution_working_beyond_a_day() {
    use pandora_world::region::MassiveEdit;
    let mut sc = scene();
    sc.add_quiet_tm(10);
    let mut r = region(&sc);
    r.advance_to(T_E_S).unwrap();
    // La Lune est posée sur une orbite circulaire de 1e7 m autour de la Terre (période ~ 2,8 h) : `dt_max` chute.
    let earth = r.state(1, T_E_S).unwrap();
    let tight = circular(&earth, GM_EARTH, 1.0e7, 0.0);
    r.apply_massive(
        T_E_S,
        &[MassiveEdit::SetState {
            local: 2,
            state: tight,
        }],
    )
    .unwrap();
    println!("m6 : dt_max = {} s", r.dt_max_s());
    assert!(r.dt_max_s() <= DAY_S);
    let occ = r.occurrences_until(T_E_S + 6.0 * DAY_S).expect("survenues");
    assert!(occ.is_empty(), "{occ:?}");
    // La règle 5 repart d'un snapshot pris à l'instant de la région, resté en arrière du temps validé.
    let snapshot = r.snapshot();
    r.restore(&*snapshot).expect("restauration");
    assert_eq!(r.time_tdb_s(), T_E_S);
    let t_cut = T_E_S + 4.5 * DAY_S;
    let res = r.resolve_contact(t_cut).expect("coupe au-delà d'un jour");
    assert_eq!(res.t_tdb_s, t_cut);
    r.advance_to(t_cut + DAY_S).expect("avance");
}
