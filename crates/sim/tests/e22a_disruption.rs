//! Lot A3a d'E2.2a : rupture par marée (`docs/physics/evenements-astres.md` § 2, « EVA » ; `TOL-92`, `TOL-93`, `TOL-21`).

use pandora_sim::constants::{AU_M, GM_SUN_M3_PER_S2};
use pandora_sim::disruption::{Breakup, tidal_breakup};
use pandora_sim::forces_zonal::zonal_acceleration;
use pandora_sim::tidal::{fluid_roche_limit_m, tidal_entries};
use pandora_sim::{
    BodyState, ForceKernel, ForceModel, Ias15, Ias15Config, IauPole, Integrator, State, ZonalBody,
    ZonalBodySpec, ZonalField,
};

/// GM et rayon de la Terre (constantes.md § masses DE440, § rayons).
const GM_EARTH: f64 = 3.986_004_355_07e14;
const R_EARTH_M: f64 = 6_371_008.4;
const R_SUN_M: f64 = 6.957e8;
/// `d` du tableau d'EVA § 2.2 (Terre / Soleil).
const D_TABLE_M: f64 = 1_084_495_685.512;

fn newton() -> ForceModel {
    ForceModel {
        kernel: ForceKernel::Pairwise,
        solar_1pn: false,
    }
}

fn mu() -> f64 {
    GM_SUN_M3_PER_S2 + GM_EARTH
}

/// Vitesse relative à `d` d'une orbite d'inverse de demi-grand axe `inv_a`.
fn speed(inv_a: f64) -> f64 {
    (mu() * (2.0 / D_TABLE_M - inv_a)).sqrt()
}

fn breakup(d_m: f64, v_m_per_s: f64) -> Breakup {
    tidal_breakup(
        GM_SUN_M3_PER_S2,
        GM_EARTH,
        R_EARTH_M,
        [d_m, 0.0, 0.0],
        [0.0, v_m_per_s, 0.0],
    )
}

fn sq(x: f64) -> f64 {
    x * x
}

#[test]
fn tol93a_bound_and_escaped_fractions_match_the_table() {
    let bound = |a_au: f64| speed(1.0 / (a_au * AU_M));
    let flyby = |v_inf: f64| (v_inf * v_inf + 2.0 * mu() / D_TABLE_M).sqrt();
    // (vitesse, s, f, z_u / R)
    let cases = [
        (bound(0.5), 1.243_030_863, 0.0, None),
        (bound(1.5), 0.412_336_274, 0.208_274_272, Some(0.620_154)),
        (bound(2.6), 0.237_642_769, 0.325_123_088, Some(0.513_406)),
        (bound(20.0), 0.030_856_083, 0.476_865_282, Some(0.392_444)),
        (flyby(5.0e3), -0.017_386_021, 0.513_038_202, Some(0.365_249)),
        (flyby(40.0e3), -1.105_591_300, 1.0, None),
    ];
    for (v, s, f, z_u) in cases {
        let b = breakup(D_TABLE_M, v);
        println!(
            "TOL-93 (a) : s = {:.9} (écart {:.1e}), f = {:.9} (écart {:.1e})",
            b.s,
            (b.s - s).abs(),
            b.escaped_fraction,
            (b.escaped_fraction - f).abs()
        );
        assert!((b.s - s).abs() <= 1.0e-8);
        assert!((b.escaped_fraction - f).abs() <= 1.0e-8);
        if let Some(z) = z_u {
            println!(
                "TOL-93 (a) : z_u/R = {:.9} (écart {:.1e})",
                b.z_u_m / R_EARTH_M,
                (b.z_u_m / R_EARTH_M - z).abs()
            );
            assert!((b.z_u_m / R_EARTH_M - z).abs() <= 1.0e-6);
        }
        assert_eq!(b.clusters.is_some(), (0.01..=0.99).contains(&f));
    }
}

#[test]
fn tol93b_under_a_distance_of_ten_radii_there_is_one_cluster() {
    let v = speed(1.0 / (2.6 * AU_M));
    let at = |ratio: f64| {
        // Rayon tel que d/R = ratio, à d et v fixés : f reste dans [0,01 ; 0,99].
        let r = D_TABLE_M / ratio;
        tidal_breakup(
            GM_SUN_M3_PER_S2,
            GM_EARTH,
            r,
            [D_TABLE_M, 0.0, 0.0],
            [0.0, v, 0.0],
        )
    };
    let below = at(9.0);
    assert!(
        (0.01..=0.99).contains(&below.escaped_fraction),
        "{}",
        below.escaped_fraction
    );
    assert!(below.clusters.is_none());
    assert!(at(10.000_001).clusters.is_some());
    // Vitesse nulle : `s` infini, un amas lié.
    let rest = breakup(D_TABLE_M, 0.0);
    assert_eq!(rest.escaped_fraction, 0.0);
    assert!(rest.clusters.is_none());
}

/// Les deux amas et le corps central, intégrés en Newton pur.
fn run_three(v_rel: f64, b: &Breakup, duration_s: f64) -> State {
    let two = b.clusters.as_ref().expect("deux amas");
    let body = |c: &pandora_sim::disruption::Cluster| BodyState {
        position_m: [D_TABLE_M + c.offset_m[0], c.offset_m[1], c.offset_m[2]],
        velocity_m_per_s: [
            c.velocity_change_m_per_s[0],
            v_rel + c.velocity_change_m_per_s[1],
            c.velocity_change_m_per_s[2],
        ],
        gm_m3_per_s2: c.gm_m3_per_s2,
        radius_m: c.radius_m,
    };
    let initial = State {
        t_tdb_s: 0.0,
        bodies: vec![
            BodyState {
                position_m: [0.0; 3],
                velocity_m_per_s: [0.0; 3],
                gm_m3_per_s2: GM_SUN_M3_PER_S2,
                radius_m: R_SUN_M,
            },
            body(&two.bound),
            body(&two.escaped),
        ],
    };
    let mut ias = Ias15::new(Ias15Config::default()).unwrap();
    ias.reset(&initial, newton()).unwrap();
    while ias.time_tdb_s() < duration_s {
        ias.step_toward(duration_s).unwrap();
    }
    ias.state()
}

fn specific_energy(state: &State, i: usize) -> f64 {
    let (s, c) = (&state.bodies[0], &state.bodies[i]);
    let d: [f64; 3] = std::array::from_fn(|k| c.position_m[k] - s.position_m[k]);
    let v: [f64; 3] = std::array::from_fn(|k| c.velocity_m_per_s[k] - s.velocity_m_per_s[k]);
    let norm = |x: [f64; 3]| (x[0] * x[0] + x[1] * x[1] + x[2] * x[2]).sqrt();
    0.5 * norm(v) * norm(v) - (s.gm_m3_per_s2 + c.gm_m3_per_s2) / norm(d)
}

#[test]
fn tol93c_and_tol21_one_cluster_stays_bound_the_other_escapes() {
    let flyby_s_minus_half = {
        // s = -0,5 : 2 mu / v^2 = d - 0,5 R.
        (2.0 * mu() / (D_TABLE_M - 0.5 * R_EARTH_M)).sqrt()
    };
    let bound_s_024 = speed(1.0 / (2.6 * AU_M));
    for v in [bound_s_024, flyby_s_minus_half] {
        let b = breakup(D_TABLE_M, v);
        let two = b.clusters.expect("deux amas");
        // TOL-21 : masse, centre de masse et quantité de mouvement.
        let (m1, m2) = (two.bound.gm_m3_per_s2, two.escaped.gm_m3_per_s2);
        let dm = (m1 + m2 - GM_EARTH).abs() / GM_EARTH;
        let dp: f64 = (0..3)
            .map(|k| {
                sq(m1 * two.bound.velocity_change_m_per_s[k]
                    + m2 * two.escaped.velocity_change_m_per_s[k])
            })
            .sum::<f64>()
            .sqrt()
            / (GM_EARTH * v);
        let dx: f64 = (0..3)
            .map(|k| sq(m1 * two.bound.offset_m[k] + m2 * two.escaped.offset_m[k]))
            .sum::<f64>()
            .sqrt()
            / (GM_EARTH * D_TABLE_M);
        println!("TOL-21 : dM/M = {dm:.1e}, dP/P = {dp:.1e}, dX = {dx:.1e}");
        assert!(dm <= 1.0e-12 && dp <= 1.0e-12 && dx <= 1.0e-12);

        let span = 60.0 * (sq(D_TABLE_M) * D_TABLE_M / mu()).sqrt();
        let end = run_three(v, &b, span);
        let (e_bound, e_escaped) = (specific_energy(&end, 1), specific_energy(&end, 2));
        assert!(e_bound < 0.0 && e_escaped > 0.0, "{e_bound} {e_escaped}");
        // Écart à l'énergie figée de [MP20], en `mu R / d^2`.
        let f = b.escaped_fraction;
        let z_b = -f * b.z_u_m / (1.0 - f);
        let want = |z: f64| 0.5 * v * v - mu() / (D_TABLE_M + z);
        let unit = mu() * R_EARTH_M / (D_TABLE_M * D_TABLE_M);
        let gaps = [
            (e_bound - want(z_b)).abs() / unit,
            (e_escaped - want(b.z_u_m)).abs() / unit,
        ];
        println!(
            "TOL-93 (c) : s = {:.3}, écarts d'énergie {gaps:?} mu R/d^2",
            b.s
        );
        assert!(gaps.iter().all(|g| *g <= 1.5));
    }
}

/// `TOL-92` (a) : Terre et Soleil seuls, Newton, départ à l'aphélie d'une orbite a = 2,6 au de périastre 0,7 `a_fluide`.
#[test]
fn tol92a_the_crossing_instant_matches_the_two_body_solution() {
    const ANALYTIC_S: f64 = 66_149_858.218_154;
    let limit = fluid_roche_limit_m(R_EARTH_M, GM_SUN_M3_PER_S2, GM_EARTH);
    let a = 2.6 * AU_M;
    let apo = 2.0 * a - 0.7 * limit;
    let v_apo = (mu() * (2.0 / apo - 1.0 / a)).sqrt();
    assert!((v_apo - 577.321_404_080).abs() < 1.0e-6, "{v_apo}");
    let initial = State {
        t_tdb_s: 0.0,
        bodies: vec![
            BodyState {
                position_m: [0.0; 3],
                velocity_m_per_s: [0.0; 3],
                gm_m3_per_s2: GM_SUN_M3_PER_S2,
                radius_m: R_SUN_M,
            },
            BodyState {
                position_m: [apo, 0.0, 0.0],
                velocity_m_per_s: [0.0, v_apo, 0.0],
                gm_m3_per_s2: GM_EARTH,
                radius_m: R_EARTH_M,
            },
        ],
    };
    let mut ias = Ias15::new(Ias15Config::default()).unwrap();
    ias.reset(&initial, newton()).unwrap();
    let mut found = None;
    while found.is_none() && ias.time_tdb_s() < ANALYTIC_S + 1.0e5 {
        ias.step_toward(f64::INFINITY).unwrap();
        found = tidal_entries(
            ias.step_polynomial(),
            &[GM_SUN_M3_PER_S2, GM_EARTH],
            &[R_SUN_M, R_EARTH_M],
        )
        .first()
        .copied();
    }
    let t = found.expect("franchissement").t_tdb_s;
    println!(
        "TOL-92 (a) : {t:.6} s, écart {:.3} ms (tolérance 1 ms)",
        (t - ANALYTIC_S) * 1.0e3
    );
    assert!((t - ANALYTIC_S).abs() <= 1.0e-3);
}

/// `TOL-92` (b) : orbite circulaire à 1,01 `a_fluide`, 10 ans : aucun franchissement.
#[test]
fn tol92b_a_circular_orbit_one_percent_above_the_limit_never_breaks() {
    let limit = fluid_roche_limit_m(R_EARTH_M, GM_SUN_M3_PER_S2, GM_EARTH);
    let d = 1.01 * limit;
    let initial = State {
        t_tdb_s: 0.0,
        bodies: vec![
            BodyState {
                position_m: [0.0; 3],
                velocity_m_per_s: [0.0; 3],
                gm_m3_per_s2: GM_SUN_M3_PER_S2,
                radius_m: R_SUN_M,
            },
            BodyState {
                position_m: [d, 0.0, 0.0],
                velocity_m_per_s: [0.0, (mu() / d).sqrt(), 0.0],
                gm_m3_per_s2: GM_EARTH,
                radius_m: R_EARTH_M,
            },
        ],
    };
    let mut ias = Ias15::new(Ias15Config::default()).unwrap();
    ias.reset(&initial, newton()).unwrap();
    let span = 10.0 * pandora_sim::constants::JULIAN_YEAR_S;
    let mut entries = 0;
    let mut min = f64::INFINITY;
    while ias.time_tdb_s() < span {
        ias.step_toward(span).unwrap();
        entries += tidal_entries(
            ias.step_polynomial(),
            &[GM_SUN_M3_PER_S2, GM_EARTH],
            &[R_SUN_M, R_EARTH_M],
        )
        .len();
        let s = ias.state();
        let d: f64 = (0..3)
            .map(|k| sq(s.bodies[1].position_m[k] - s.bodies[0].position_m[k]))
            .sum::<f64>()
            .sqrt();
        min = min.min(d / limit);
    }
    println!("TOL-92 (b) : distance minimale {min:.6} a_fluide sur 10 ans");
    assert_eq!(entries, 0);
}

/// EVA § 2.4 : `J_n = 0` vise l'amas, pas sa planète. L'amas d'une lune sort des membres (plus de `ΔJ_n`) et subit toujours J2.
#[test]
fn the_cluster_of_a_moon_still_feels_the_oblateness_of_its_planet() {
    let (mu_jupiter, r_ref_m, j2) = (1.266_865_3e17, 71_492_000.0, 0.014_696_506_3);
    let pole = IauPole::new([0.0; 3], [90.0, 0.0, 0.0], vec![], vec![], vec![]).expect("pôle");
    let jupiter = ZonalBody::new(ZonalBodySpec {
        index: 0,
        mu_alone_m3_per_s2: mu_jupiter,
        folded_gm_m3_per_s2: 0.0,
        r_ref_m,
        j2,
        j4: 0.0,
        members: vec![1],
        delta_j2: 4.0e-3,
        delta_j4: 0.0,
        pole,
    })
    .expect("Jupiter");
    let field = ZonalField::new(vec![jupiter]).expect("champ");
    let gm = [mu_jupiter, 5.96e12];
    // Sous 1,25 R_app : la distance n'importe pas pour la preuve, pourvu que le terme s'applique.
    let r = [2.0 * r_ref_m, 0.0, 0.5 * r_ref_m];
    let pos = [0.0, 0.0, 0.0, r[0], r[1], r[2]];
    let on_moon = |f: &ZonalField| {
        let mut acc = [0.0; 6];
        f.add_to_massive(&f.poles_at(0.0), &gm, &pos, &mut acc);
        [acc[3], acc[4], acc[5]]
    };
    let axis = field.poles_at(0.0)[0];
    let alone = zonal_acceleration(r, axis, mu_jupiter, r_ref_m, j2, 0.0);
    let cluster = on_moon(&field.without_oblateness(1));
    let member = on_moon(&field);
    for k in 0..3 {
        assert!(
            cluster[k] == alone[k],
            "composante {k} : {cluster:?} {alone:?}"
        );
    }
    assert!(
        member[0] != cluster[0],
        "le membre ressentait en plus les ΔJ_n"
    );
}
