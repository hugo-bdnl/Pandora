//! Populations de masses-tests déterministes du banc B0 (générateur congruentiel de Knuth, graines explicites).
//!
//! - [`Population::E11`] : la composition de la mesure de coût d'E1.1 (`sim/tests/p3_testmass_perf.rs`) : 80 % de ceinture
//!   principale, 15 % de Kuiper, 5 % de croiseuses de Mars. C'est « le même jeu de 10^4 masses-tests » de B0-5 (D111).
//! - [`Population::Stress`] : la moitié de la population d'E1.1 plus la moitié autour de l'orbite de Jupiter
//!   (`a` de 4,2 à 6,4 au : Hildas, Troyens, Centaures), pour qu'une fraction du temps soit passée sous `R_PB` : borne haute
//!   du surcoût de la règle P-B, hors du jeu d'E1.1 qui n'y passe presque jamais.
//! - [`tol53_population`] : les 40 masses-tests de la mesure de `TOL-53` (evenements-corps-massifs.md § 6.3), même
//!   générateur et même graine (12345) que `crates/world/tests/p5b_physics_common/mod.rs`.

use pandora_sim::constants::AU_M;
use pandora_sim::det_math::{cos, sin};
use pandora_sim::{ConicElements, state_from_elements};

use super::data::{SceneBody, T0_TDB_S};

/// Population demandée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Population {
    E11,
    Stress,
}

/// Générateur congruentiel linéaire de Knuth.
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

type States = (Vec<[f64; 3]>, Vec<[f64; 3]>);

/// Obliquité de l'écliptique à J2000, rad : 84 381,406" (IAU 2006, Capitaine et al. 2003, A&A 412, 567).
const OBLIQUITY_J2000_RAD: f64 = 84_381.406 / 3600.0 * std::f64::consts::PI / 180.0;

/// Rotation d'un vecteur du repère écliptique J2000 vers l'ICRF (axe x).
fn ecliptic_to_icrf(a: [f64; 3]) -> [f64; 3] {
    let (s, c) = (sin(OBLIQUITY_J2000_RAD), cos(OBLIQUITY_J2000_RAD));
    [a[0], c * a[1] - s * a[2], s * a[1] + c * a[2]]
}

/// Orbites héliocentriques autour de `sun` (état barycentrique à T0) : `n` masses-tests, `a` dans `a_au`, excentricité
/// jusqu'à `e_max`, inclinaison jusqu'à `i_max_deg`.
fn heliocentric(
    sun: &SceneBody,
    n: usize,
    seed: u64,
    a_au: (f64, f64),
    e_max: f64,
    i_max_deg: f64,
    ecliptic: bool,
) -> States {
    let mut rng = Lcg(seed);
    let two_pi = std::f64::consts::TAU;
    let (mut xs, mut vs) = (Vec::new(), Vec::new());
    for _ in 0..n {
        let el = ConicElements {
            a_m: rng.range(a_au.0, a_au.1) * AU_M,
            e: rng.range(0.0, e_max),
            i_rad: rng.range(0.0, i_max_deg).to_radians(),
            raan_rad: rng.range(0.0, two_pi),
            arg_periapsis_rad: rng.range(0.0, two_pi),
            mean_anomaly_at_epoch_rad: rng.range(0.0, two_pi),
            epoch_tdb_s: T0_TDB_S,
            mu_m3_per_s2: sun.gm_m3_per_s2,
        };
        let (r, v) = state_from_elements(&el, T0_TDB_S).expect("éléments elliptiques valides");
        let (r, v) = if ecliptic {
            (ecliptic_to_icrf(r), ecliptic_to_icrf(v))
        } else {
            (r, v)
        };
        xs.push(std::array::from_fn(|c| sun.position_m[c] + r[c]));
        vs.push(std::array::from_fn(|c| sun.velocity_m_per_s[c] + v[c]));
    }
    (xs, vs)
}

/// `n` masses-tests de la population `kind` autour de `sun`.
pub fn generate(sun: &SceneBody, n: usize, kind: Population) -> States {
    let e11 = |n: usize, seed: u64| -> States {
        let (belt, kuiper) = (n * 80 / 100, n * 15 / 100);
        let crossers = n - belt - kuiper;
        let mut out = (Vec::new(), Vec::new());
        for (x, v) in [
            heliocentric(sun, belt, seed, (2.1, 3.3), 0.2, 10.0, false),
            heliocentric(sun, kuiper, seed + 1, (30.0, 50.0), 0.15, 20.0, false),
            heliocentric(sun, crossers, seed + 2, (1.9, 2.7), 0.45, 15.0, false),
        ] {
            out.0.extend(x);
            out.1.extend(v);
        }
        out
    };
    match kind {
        Population::E11 => e11(n, 9001),
        Population::Stress => {
            let jovian = n / 2;
            let (mut xs, mut vs) = e11(n - jovian, 9001);
            // Plan de Jupiter : inclinaisons comptées depuis l'écliptique (en repère équatorial, la moitié « jovienne » ne
            // traversait presque jamais `R_PB`, vérifié au banc D118).
            let (x, v) = heliocentric(sun, jovian, 9100, (4.2, 6.4), 0.2, 15.0, true);
            xs.extend(x);
            vs.extend(v);
            (xs, vs)
        }
    }
}

/// Orbite képlérienne héliocentrique `(position, vitesse)`, anomalie moyenne `m` (même fonction que le test de
/// `TOL-53` d'E1.1, équation de Kepler par Newton).
#[allow(clippy::too_many_arguments)]
fn orbit(mu: f64, a: f64, e: f64, inc: f64, om: f64, w: f64, m: f64) -> ([f64; 3], [f64; 3]) {
    let mut ea = m;
    for _ in 0..50 {
        ea -= (ea - e * sin(ea) - m) / (1.0 - e * cos(ea));
    }
    let (c, s) = (cos(ea), sin(ea));
    let (x, y) = (a * (c - e), a * (1.0 - e * e).sqrt() * s);
    let n = (mu / (a * a * a)).sqrt();
    let d = 1.0 - e * c;
    let (vx, vy) = (-a * n * s / d, a * n * (1.0 - e * e).sqrt() * c / d);
    let (cw, sw, co, so, ci, si) = (cos(w), sin(w), cos(om), sin(om), cos(inc), sin(inc));
    let rot = |x: f64, y: f64| -> [f64; 3] {
        let (x1, y1) = (cw * x - sw * y, sw * x + cw * y);
        let y2 = ci * y1;
        [co * x1 - so * y2, so * x1 + co * y2, si * y1]
    };
    (rot(x, y), rot(vx, vy))
}

/// Les 40 masses-tests de `TOL-53` : 20 de la ceinture, 8 de Kuiper, 12 croiseuses de Mars, graine 12345.
// 6,28 (et non 2 pi) : même population que la mesure du § 6.3.
#[allow(clippy::approx_constant)]
pub fn tol53_population(sun: &SceneBody) -> States {
    let mu = sun.gm_m3_per_s2;
    let mut r = Lcg(12345);
    let (mut xs, mut vs) = (Vec::new(), Vec::new());
    for k in 0..40 {
        let (a, e, inc) = if k < 20 {
            (
                2.2 + 1.1 * r.next_f64(),
                0.25 * r.next_f64(),
                0.3 * r.next_f64(),
            )
        } else if k < 28 {
            (
                39.0 + 6.0 * r.next_f64(),
                0.2 * r.next_f64(),
                0.3 * r.next_f64(),
            )
        } else {
            let a = 1.8 + 0.8 * r.next_f64();
            let q = 1.3 + 0.3 * r.next_f64();
            (a, 1.0 - q / a, 0.3 * r.next_f64())
        };
        let (om, w, m) = (
            6.28 * r.next_f64(),
            6.28 * r.next_f64(),
            6.28 * r.next_f64(),
        );
        let (x, v) = orbit(mu, a * AU_M, e, inc, om, w, m);
        xs.push(std::array::from_fn(|c| x[c] + sun.position_m[c]));
        vs.push(std::array::from_fn(|c| v[c] + sun.velocity_m_per_s[c]));
    }
    (xs, vs)
}

#[cfg(test)]
mod tests {
    use super::super::data::{default_data_root, load_scene};
    use super::*;

    fn sun() -> SceneBody {
        load_scene(&default_data_root()).unwrap().bodies[0].clone()
    }

    #[test]
    fn populations_are_deterministic_and_have_the_requested_size() {
        let s = sun();
        for kind in [Population::E11, Population::Stress] {
            let a = generate(&s, 1000, kind);
            let b = generate(&s, 1000, kind);
            assert_eq!(a, b);
            assert_eq!((a.0.len(), a.1.len()), (1000, 1000));
        }
        assert_ne!(
            generate(&s, 100, Population::E11),
            generate(&s, 100, Population::Stress)
        );
    }

    #[test]
    fn e1_1_population_is_bound_and_has_the_documented_mix() {
        let s = sun();
        let (xs, vs) = generate(&s, 1000, Population::E11);
        let mu = s.gm_m3_per_s2;
        let mut kuiper = 0;
        for (x, v) in xs.iter().zip(&vs) {
            let r = [
                x[0] - s.position_m[0],
                x[1] - s.position_m[1],
                x[2] - s.position_m[2],
            ];
            let w = [
                v[0] - s.velocity_m_per_s[0],
                v[1] - s.velocity_m_per_s[1],
                v[2] - s.velocity_m_per_s[2],
            ];
            let rn = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt();
            let energy = 0.5 * (w[0] * w[0] + w[1] * w[1] + w[2] * w[2]) - mu / rn;
            assert!(energy < 0.0);
            if rn > 20.0 * AU_M {
                kuiper += 1;
            }
        }
        assert!((140..=160).contains(&kuiper), "{kuiper}");
    }

    #[test]
    fn tol53_population_has_forty_bound_bodies() {
        let s = sun();
        let (xs, vs) = tol53_population(&s);
        assert_eq!((xs.len(), vs.len()), (40, 40));
        assert!(xs.iter().all(|x| x.iter().all(|c| c.is_finite())));
    }

    /// Vérification D118 : la moitié « jovienne » de la population de contrainte passe réellement sous `R_PB` (1,31 au).
    #[test]
    fn the_stress_population_really_starts_under_r_pb_of_jupiter() {
        let scene = load_scene(&default_data_root()).unwrap();
        let jup = scene.bodies[6].position_m;
        let r_pb = 1.31 * AU_M;
        let fraction = |kind| {
            let (xs, _) = generate(&scene.bodies[0], 10_000, kind);
            let under = xs
                .iter()
                .filter(|x| {
                    let d: [f64; 3] = std::array::from_fn(|c| x[c] - jup[c]);
                    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() <= r_pb
                })
                .count();
            under as f64 / xs.len() as f64
        };
        let (stress, nominal) = (fraction(Population::Stress), fraction(Population::E11));
        eprintln!("sous R_PB de Jupiter a T0 : contrainte {stress:.4}, jeu d'E1.1 {nominal:.4}");
        assert!(stress > 0.01, "{stress}");
        assert!(nominal < 0.005, "{nominal}");
    }
}
