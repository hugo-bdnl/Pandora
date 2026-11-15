//! Harnais des tests du lot P3 : un intégrateur massif `Ias15` qui produit des pas naturels dans l'anneau d'un
//! `TestMassPropagator`, comme le fait `world::NBodyRegion` (sans l'enrobage de région). Chaque pas massif est
//! naturel : l'intégrateur ne connaît ni les blocs ni la cible des masses-tests.
#![allow(dead_code)]

use pandora_sim::constants::{
    CORRECTOR_MAX_ITERATIONS, CORRECTOR_THRESHOLD, DEFAULT_EPS, ENCOUNTER_ETA, JULIAN_YEAR_S,
    STEP_SAFETY_FACTOR, TEST_MASS_DT_MAX_S, TEST_MASS_LEVEL_MAX,
};
use pandora_sim::integrator::{Integrator, StepParams, step_natural};
use pandora_sim::{
    ForceKernel, ForceModel, Ias15, Ias15Config, State, TestMassConfig, TestMassPropagator,
    TestMassSet,
};

/// Paramètres de pas de production (masses-tests-pas-decouples.md § 2) pour une origine de grille `t_g`.
pub fn step_params(grid_origin_tdb_s: f64, epsilon: f64) -> StepParams {
    StepParams {
        dt_max_massive_s: JULIAN_YEAR_S,
        dt_max_test_mass_s: TEST_MASS_DT_MAX_S,
        epsilon,
        safety_factor: STEP_SAFETY_FACTOR,
        corrector_threshold: CORRECTOR_THRESHOLD,
        corrector_max_iterations: CORRECTOR_MAX_ITERATIONS,
        level_max: TEST_MASS_LEVEL_MAX,
        limiter_eta: ENCOUNTER_ETA,
        grid_origin_tdb_s,
    }
}

pub struct Harness {
    pub massive: Ias15,
    pub prop: TestMassPropagator,
    /// Vide l'anneau derrière le temps validé après chaque avance (la taille de l'anneau ne doit rien changer).
    pub drop_ring: bool,
    pub massive_steps: u64,
}

pub struct Options {
    pub solar_1pn: bool,
    pub epsilon: f64,
    pub shards: usize,
    pub drop_ring: bool,
    /// Remplace `limiter_eta` (contrôle de mutation : une valeur démesurée désactive le limiteur de rencontre).
    pub limiter_eta: Option<f64>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            solar_1pn: true,
            epsilon: DEFAULT_EPS,
            shards: 1,
            drop_ring: false,
            limiter_eta: None,
        }
    }
}

impl Harness {
    pub fn new(
        state: &State,
        positions: &[[f64; 3]],
        velocities: &[[f64; 3]],
        o: &Options,
    ) -> Self {
        let mut massive = Ias15::new(Ias15Config {
            eps: o.epsilon,
            threads: 1,
            ..Ias15Config::default()
        })
        .expect("intégrateur");
        massive
            .reset(
                state,
                ForceModel {
                    kernel: ForceKernel::Pairwise,
                    solar_1pn: o.solar_1pn,
                },
            )
            .expect("reset");
        let mut config = TestMassConfig::new(
            state.bodies.iter().map(|b| b.gm_m3_per_s2).collect(),
            state.bodies.iter().map(|b| b.radius_m).collect(),
            Some(0),
            o.solar_1pn,
            StepParams {
                limiter_eta: o.limiter_eta.unwrap_or(ENCOUNTER_ETA),
                ..step_params(state.t_tdb_s, o.epsilon)
            },
        );
        config.shards = o.shards;
        let set = TestMassSet::from_states(positions, velocities).expect("jeu");
        Self {
            massive,
            prop: TestMassPropagator::new(set, config).expect("propagateur"),
            drop_ring: o.drop_ring,
            massive_steps: 0,
        }
    }

    /// Produit les pas massifs jusqu'à couvrir la fin du bloc de `t`, puis valide les masses-tests.
    pub fn advance(&mut self, t_tdb_s: f64) {
        let need = self.prop.coverage_needed_tdb_s(t_tdb_s);
        while self.massive.time_tdb_s() < need {
            step_natural(&mut self.massive).expect("pas massif");
            self.massive_steps += 1;
            self.prop
                .push_polynomial(self.massive.step_polynomial())
                .expect("anneau");
        }
        self.prop.advance_validated_to(t_tdb_s).expect("blocs");
        if self.drop_ring {
            self.prop.drop_ring_before(self.prop.validated_time_tdb_s());
        }
    }

    pub fn sample(&self, t_tdb_s: f64) -> Vec<[f64; 3]> {
        let mut out = vec![[0.0; 3]; self.prop.len()];
        self.prop
            .sample_into(t_tdb_s, &mut out)
            .expect("échantillon");
        out
    }

    pub fn sample_state(&self, t_tdb_s: f64) -> (Vec<[f64; 3]>, Vec<[f64; 3]>) {
        let n = self.prop.len();
        let (mut x, mut v) = (vec![[0.0; 3]; n], vec![[0.0; 3]; n]);
        self.prop
            .sample_state_into(t_tdb_s, &mut x, &mut v)
            .expect("échantillon");
        (x, v)
    }
}

/// Octets d'un ensemble de positions (comparaison bit à bit).
pub fn bits(p: &[[f64; 3]]) -> Vec<u64> {
    p.iter().flatten().map(|v| v.to_bits()).collect()
}

// ---------------------------------------------------------------------------------------------------------
// Populations de test déterministes (générateur congruentiel linéaire de Knuth, graine explicite)

use crate::common::{KeplerOrbit, rotation};
use pandora_sim::{BodyState, constants::AU_M, det_math};

pub struct Lcg(pub u64);

impl Lcg {
    pub fn next_f64(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 11) as f64 / (1_u64 << 53) as f64
    }

    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.next_f64()
    }
}

/// Orbites héliocentriques képlériennes autour de `sun` (état barycentrique), à l'époque de `sun` : `n` masses-tests
/// tirées avec la graine `seed`, demi-grand axe dans `[a_min_au, a_max_au]`, excentricité <= `e_max`, inclinaison
/// <= `i_max_deg`.
pub fn heliocentric_population(
    sun: &BodyState,
    n: usize,
    seed: u64,
    (a_min_au, a_max_au): (f64, f64),
    e_max: f64,
    i_max_deg: f64,
) -> (Vec<[f64; 3]>, Vec<[f64; 3]>) {
    let mut rng = Lcg(seed);
    let two_pi = 2.0 * std::f64::consts::PI;
    let (mut xs, mut vs) = (Vec::new(), Vec::new());
    for _ in 0..n {
        let orbit = KeplerOrbit {
            mu: sun.gm_m3_per_s2,
            a: rng.range(a_min_au, a_max_au) * AU_M,
            e: rng.range(0.0, e_max),
            mean_anomaly_at_epoch: rng.range(0.0, two_pi),
            rotation: rotation(
                rng.range(0.0, two_pi),
                rng.range(0.0, i_max_deg).to_radians(),
                rng.range(0.0, two_pi),
            ),
        };
        let (r, v) = orbit.state(0.0);
        xs.push([
            sun.position_m[0] + r[0],
            sun.position_m[1] + r[1],
            sun.position_m[2] + r[2],
        ]);
        vs.push([
            sun.velocity_m_per_s[0] + v[0],
            sun.velocity_m_per_s[1] + v[1],
            sun.velocity_m_per_s[2] + v[2],
        ]);
    }
    (xs, vs)
}

/// Masse-test en approche d'un corps massif : à `distance_m` de `target`, vitesse relative `rel_speed_m_per_s`
/// dirigée vers lui avec le paramètre d'impact `impact_m` (en ligne droite, avant déviation).
pub fn approaching(
    target: &BodyState,
    distance_m: f64,
    rel_speed_m_per_s: f64,
    impact_m: f64,
    seed: u64,
) -> ([f64; 3], [f64; 3]) {
    let mut rng = Lcg(seed);
    let (cz, phi) = (
        rng.range(-0.5, 0.5),
        rng.range(0.0, 2.0 * std::f64::consts::PI),
    );
    let sz = (1.0 - cz * cz).sqrt();
    let u = [sz * det_math::cos(phi), sz * det_math::sin(phi), cz];
    // t : unitaire perpendiculaire à u.
    let mut t = [-u[1], u[0], 0.0];
    let tn = (t[0] * t[0] + t[1] * t[1]).sqrt();
    t = [t[0] / tn, t[1] / tn, 0.0];
    let sin_a = impact_m / distance_m;
    let cos_a = (1.0 - sin_a * sin_a).sqrt();
    let dir = [
        -u[0] * cos_a + t[0] * sin_a,
        -u[1] * cos_a + t[1] * sin_a,
        -u[2] * cos_a + t[2] * sin_a,
    ];
    let x = [0, 1, 2].map(|k| target.position_m[k] + distance_m * u[k]);
    let v = [0, 1, 2].map(|k| target.velocity_m_per_s[k] + rel_speed_m_per_s * dir[k]);
    (x, v)
}

/// IAS15 global (référence « A » de CA-21, jamais utilisée en production) : les corps massifs puis les masses-tests
/// comme corps sans masse, dans un seul intégrateur.
pub fn global_reference(
    state: &State,
    positions: &[[f64; 3]],
    velocities: &[[f64; 3]],
    epsilon: f64,
    solar_1pn: bool,
) -> Ias15 {
    let mut bodies = state.bodies.clone();
    for (x, v) in positions.iter().zip(velocities) {
        bodies.push(BodyState {
            position_m: *x,
            velocity_m_per_s: *v,
            gm_m3_per_s2: 0.0,
            radius_m: 0.0,
        });
    }
    let mut it = Ias15::new(Ias15Config {
        eps: epsilon,
        threads: 1,
        ..Ias15Config::default()
    })
    .expect("intégrateur");
    it.reset(
        &State {
            t_tdb_s: state.t_tdb_s,
            bodies,
        },
        ForceModel {
            kernel: ForceKernel::Pairwise,
            solar_1pn,
        },
    )
    .expect("reset");
    it
}
