//! Scène et mesures partagées des tests de région du lot P6c1 (`p6c_region.rs`, `p6c_region_massive.rs`).

#![allow(dead_code, unused_imports)]

pub use super::support::{object, state};
pub use pandora_events::Change;
pub use pandora_model::{CategoryId, DynamicsRole, ObjectId, StateVector};
pub use pandora_sim::constants::{
    AU_M, CONTACT_CONFIRM_SLACK_M, CONTACT_TIME_TOLERANCE_S, DAY_S, DEFAULT_EPS, GM_SUN_M3_PER_S2,
    JULIAN_YEAR_S, MAX_CONTACT_ITERATIONS,
};
pub use pandora_sim::det_math::{cos, sin};
pub use pandora_sim::integrator::step_natural;
pub use pandora_sim::testmass::TestMassProps;
pub use pandora_sim::{
    BodyState, Contact, ForceKernel, ForceModel, Ias15, Ias15Config, Integrator, State,
    test_mass_dt_max_s,
};
pub use pandora_world::region::nbody::default_step_params;
pub use pandora_world::region::{MassiveEdit, NBodyRegion, Occurrence, RegionPropagator};
pub use pandora_world::world::{RegionBody, RegionBuild};
pub use sha2::{Digest, Sha256};

pub const GM_EARTH: f64 = 3.986_004_355_07e14;
pub const GM_MOON: f64 = 4.902_800_118e12;
pub const R_SUN_M: f64 = 6.957e8;
pub const R_EARTH_M: f64 = 6_371_008.4;
pub const R_MOON_M: f64 = 1_737_400.0;
/// Distance Terre-Lune de la scène, m (paramètre de scène).
pub const MOON_DISTANCE_M: f64 = 3.844e8;
pub const EARTH_PHASE_RAD: f64 = 0.3;
pub const MOON_PHASE_RAD: f64 = 4.141_592_653_589_793;
/// Direction d'arrivée du corps de passage (opposée à la Lune), rad.
pub const INTRUDER_PHASE_RAD: f64 = 1.0;
pub const SUN_FALL_PHASE_RAD: f64 = 2.0;
/// `TOL-54` : marge de confirmation après la coupe, m (8 ulp à |r| = 10^15 m).
pub const TOL_54_M: f64 = CONTACT_CONFIRM_SLACK_M;
pub const TM_RADIUS_M: f64 = 1.0e3;
pub const MOON_STRIKE_DISTANCE_M: f64 = 5.0e7;
pub const MOON_STRIKE_SPEED_M_PER_S: f64 = 5.0e3;
pub const INTRUDER_GM: f64 = 0.1 * GM_EARTH;
pub const INTRUDER_RADIUS_M: f64 = 2.0e6;
pub const INTRUDER_DISTANCE_M: f64 = 1.2e9;
pub const INTRUDER_SPEED_M_PER_S: f64 = 5.0e3;
/// Reprise après une coupe : écart de position toléré / vitesse relative = écart de date (TOL-35, 1 km, 5 km/s).
pub const TOL_35_M: f64 = 1000.0;
pub const SWEEP_END_S: f64 = 2.0 * JULIAN_YEAR_S;

pub type Vec3 = [f64; 3];

pub fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn norm(a: Vec3) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}
pub fn dist(a: &StateVector, b: &StateVector) -> f64 {
    norm(sub(a.position_m, b.position_m))
}
pub fn bits(s: &StateVector) -> Vec<u64> {
    s.position_m
        .iter()
        .chain(&s.velocity_m_per_s)
        .map(|v| v.to_bits())
        .collect()
}

pub fn circular(center: &StateVector, gm: f64, radius_m: f64, phase: f64) -> StateVector {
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

pub fn body(id: u64, role: DynamicsRole, s: StateVector, gm: f64, radius_m: f64) -> RegionBody {
    RegionBody {
        id: ObjectId(id),
        role,
        state: s,
        gm_m3_per_s2: gm,
        radius_m,
    }
}

/// Scène : Soleil (id 0, au point `shift_m`), Terre (id 1) ; `moon` ajoute la Lune (id 2).
pub struct Scene {
    pub sun: StateVector,
    pub earth: StateVector,
    pub moon: StateVector,
    pub bodies: Vec<RegionBody>,
}

pub fn scene(shift_m: Vec3, with_moon: bool) -> Scene {
    let sun = state(shift_m, [0.0; 3]);
    let earth = circular(&sun, GM_SUN_M3_PER_S2, AU_M, EARTH_PHASE_RAD);
    let moon = circular(&earth, GM_EARTH, MOON_DISTANCE_M, MOON_PHASE_RAD);
    let mut bodies = vec![
        body(0, DynamicsRole::Massive, sun, GM_SUN_M3_PER_S2, R_SUN_M),
        body(1, DynamicsRole::Massive, earth, GM_EARTH, R_EARTH_M),
    ];
    if with_moon {
        bodies.push(body(2, DynamicsRole::Massive, moon, GM_MOON, R_MOON_M));
    }
    Scene {
        sun,
        earth,
        moon,
        bodies,
    }
}

impl Scene {
    pub fn add_intruder(&mut self, id: u64) {
        let u = [cos(INTRUDER_PHASE_RAD), sin(INTRUDER_PHASE_RAD), 0.0];
        let s = StateVector {
            position_m: add(self.earth.position_m, u.map(|c| c * INTRUDER_DISTANCE_M)),
            velocity_m_per_s: sub(
                self.earth.velocity_m_per_s,
                u.map(|c| c * INTRUDER_SPEED_M_PER_S),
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

    /// Masse-test qui tombe sur la Lune : à `distance_m` au-dessus (axe z), vitesse relative `speed`, décalage `b_m`.
    pub fn add_moon_strike(&mut self, id: u64, distance_m: f64, b_m: f64) {
        let s = StateVector {
            position_m: add(self.moon.position_m, [b_m, 0.0, distance_m]),
            velocity_m_per_s: sub(
                self.moon.velocity_m_per_s,
                [0.0, 0.0, MOON_STRIKE_SPEED_M_PER_S],
            ),
        };
        self.bodies
            .push(body(id, DynamicsRole::TestMass, s, 0.0, 0.0));
    }

    /// Masse-test en chute vers le Soleil depuis 1 au, périhélie `q_m` (apoapsis = départ, vitesse tangentielle).
    pub fn add_sun_fall(&mut self, id: u64, q_m: f64) {
        let k = q_m / AU_M;
        let v_t = (2.0 * k * GM_SUN_M3_PER_S2 / ((1.0 + k) * AU_M)).sqrt();
        let p = SUN_FALL_PHASE_RAD;
        let s = StateVector {
            position_m: add(self.sun.position_m, [AU_M * cos(p), AU_M * sin(p), 0.0]),
            velocity_m_per_s: [-v_t * sin(p), v_t * cos(p), 0.0],
        };
        self.bodies
            .push(body(id, DynamicsRole::TestMass, s, 0.0, 0.0));
    }

    /// Masse-test sur une orbite circulaire à 2 au (sans contact).
    pub fn add_quiet_tm(&mut self, id: u64) {
        let s = circular(&self.sun, GM_SUN_M3_PER_S2, 2.0 * AU_M, 5.0);
        self.bodies
            .push(body(id, DynamicsRole::TestMass, s, 0.0, 0.0));
    }

    pub fn build(&self) -> RegionBuild {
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

    pub fn local_of(&self, id: u64) -> usize {
        self.bodies
            .iter()
            .position(|b| b.id == ObjectId(id))
            .unwrap()
    }
}

pub fn integrator() -> Ias15 {
    Ias15::new(Ias15Config {
        encounter_limiter: true,
        ..Ias15Config::default()
    })
    .unwrap()
}

pub fn forces() -> ForceModel {
    ForceModel {
        kernel: ForceKernel::Pairwise,
        solar_1pn: true,
    }
}

pub fn region(build: &RegionBuild, shards: usize) -> NBodyRegion<Ias15> {
    NBodyRegion::new(
        build,
        integrator(),
        forces(),
        default_step_params(build.grid_epoch_tdb_s, DEFAULT_EPS),
        shards,
    )
    .expect("région")
}

/// Région avec le rayon de contact de chaque masse-test (`TM_RADIUS_M`).
pub fn region_with_props(sc: &Scene, shards: usize) -> NBodyRegion<Ias15> {
    let mut r = region(&sc.build(), shards);
    for (local, b) in sc.bodies.iter().enumerate() {
        if b.role == DynamicsRole::TestMass {
            r.set_contact_props(
                local,
                TestMassProps {
                    radius_m: TM_RADIUS_M,
                    gm_m3_per_s2: 0.0,
                },
            )
            .unwrap();
        }
    }
    r
}

pub fn digest(r: &NBodyRegion<Ias15>) -> [u8; 32] {
    let mut h = Sha256::new();
    r.hash_into(&mut h);
    h.finalize().into()
}

pub fn contact_of(o: &Occurrence) -> Contact {
    match o {
        Occurrence::Contact(c) => *c,
        other => panic!("contact attendu, reçu {other:?}"),
    }
}

/// Distance dense (avant la coupe), puis résolution, puis distance coupée : `(résolution, d_dense, d_coupe)`.
pub fn resolve_and_measure(
    r: &mut NBodyRegion<Ias15>,
    c: &Contact,
) -> (pandora_world::region::ContactResolution, f64, f64) {
    let d_dense = dist(
        &r.state(c.a, c.t_tdb_s).unwrap(),
        &r.state(c.b, c.t_tdb_s).unwrap(),
    );
    let res = r.resolve_contact(c.t_tdb_s).expect("résolution");
    let d_cut = dist(
        &r.state(c.a, res.t_tdb_s).unwrap(),
        &r.state(c.b, res.t_tdb_s).unwrap(),
    );
    (res, d_dense, d_cut)
}

pub fn check_one_iteration(
    name: &str,
    r: &mut NBodyRegion<Ias15>,
    expected: (usize, usize),
    r_sum_m: f64,
) {
    check_resolution(name, r, expected, r_sum_m, false);
}

/// Vitesse radiale de la paire `(a, b)` lue sur la sortie dense à `t` (m/s, négative en approche).
pub fn radial_speed_m_per_s(r: &NBodyRegion<Ias15>, c: &Contact) -> f64 {
    let (sa, sb) = (
        r.state(c.a, c.t_tdb_s).unwrap(),
        r.state(c.b, c.t_tdb_s).unwrap(),
    );
    let rel = sub(sb.position_m, sa.position_m);
    let v = sub(sb.velocity_m_per_s, sa.velocity_m_per_s);
    (rel[0] * v[0] + rel[1] * v[1] + rel[2] * v[2]) / norm(rel)
}

/// Résolution d'un contact unique : paire attendue, `TOL-54`. Près de l'origine (`far` faux) : confirmé en UNE
/// itération (`|v_r|` > 30 m/s, ulp <= 3,1e-5 m à 1 au). Loin de l'origine (`far` vrai) : modele-dynamique.md
/// § Confirmation d'un contact après la coupe (révision du 2026-11-11), le nombre d'itérations dépend de l'arrondi :
/// `iterations < MAX_CONTACT_ITERATIONS` et `0 <= t_demandé - t_retenu <= CONTACT_CONFIRM_SLACK_M / |v_r| +
/// CONTACT_TIME_TOLERANCE_S`.
pub fn check_resolution(
    name: &str,
    r: &mut NBodyRegion<Ias15>,
    expected: (usize, usize),
    r_sum_m: f64,
    far: bool,
) {
    let before = r.time_tdb_s();
    let occ = r.occurrences_until(DAY_S * 70.0).expect("survenues");
    assert_eq!(
        r.time_tdb_s(),
        before,
        "{name} : l'instant de la région ne change pas"
    );
    assert_eq!(occ.len(), 1, "{name} : une survenue attendue, {occ:?}");
    let c = contact_of(&occ[0]);
    assert_eq!((c.a, c.b), expected, "{name} : paire (corps, masse-test)");
    let v_r = radial_speed_m_per_s(r, &c);
    let (res, d_dense, d_cut) = resolve_and_measure(r, &c);
    let delta = (d_cut - d_dense).abs();
    println!(
        "{name} : t_c = {:.6} s, itérations = {}, d_dense = {d_dense:.6} m, d_coupe = {d_cut:.6} m, |écart| = {delta:.3e} m (TOL-54 : {TOL_54_M} m)",
        c.t_tdb_s, res.iterations
    );
    println!(
        "{name} : instant retenu - instant demandé = {:.3e} s",
        res.t_tdb_s - c.t_tdb_s
    );
    if far {
        assert!(
            res.iterations < MAX_CONTACT_ITERATIONS,
            "{name} : {} itérations (au plus {})",
            res.iterations,
            MAX_CONTACT_ITERATIONS - 1
        );
    } else {
        assert_eq!(res.iterations, 1, "{name} : une itération");
    }
    assert_eq!(
        res.contacts,
        vec![Contact {
            t_tdb_s: res.t_tdb_s,
            a: c.a,
            b: c.b
        }]
    );
    // Confirmé du premier coup : l'instant est celui qui est demandé. Sinon c'est l'instant du contact antérieur retenu.
    if far {
        let shift_s = c.t_tdb_s - res.t_tdb_s;
        let bound_s = CONTACT_CONFIRM_SLACK_M / v_r.abs() + CONTACT_TIME_TOLERANCE_S;
        println!(
            "{name} : |v_r| = {:.1} m/s, décalage = {shift_s:.3e} s (borne {bound_s:.3e} s)",
            v_r.abs()
        );
        assert!(
            (0.0..=bound_s).contains(&shift_s),
            "{name} : t_demandé - t_retenu = {shift_s:e} s, borne {bound_s:e} s"
        );
    } else if res.iterations == 1 {
        assert!((res.t_tdb_s - c.t_tdb_s).abs() <= CONTACT_TIME_TOLERANCE_S);
    } else {
        assert!(res.t_tdb_s < c.t_tdb_s);
    }
    assert_eq!(
        r.time_tdb_s(),
        res.t_tdb_s,
        "{name} : la région est à l'instant rendu"
    );
    assert!(
        delta <= TOL_54_M,
        "{name} : |d_coupe - d_dense| = {delta:e} m"
    );
    assert!(
        d_cut <= r_sum_m * (1.0 + 1.0e-9) + TOL_54_M,
        "{name} : d_coupe = {d_cut}"
    );
}

pub fn intruder_scene() -> Scene {
    let mut sc = scene([0.0; 3], false);
    sc.add_intruder(2);
    sc.add_quiet_tm(10);
    sc
}
