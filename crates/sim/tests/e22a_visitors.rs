//! Visiteurs interstellaires côté noyau (lot A5a d'E2.2a) : `docs/physics/evenements-astres.md` § 3.1 et § 3.2,
//! `TOL-95`. Les comparaisons à Horizons (`TOL-94`) sont dans `world/tests/e22a_visitors_horizons.rs`.

use pandora_sim::constants::{AU_M, DAY_S, GM_SUN_M3_PER_S2};
use pandora_sim::hyperbola::{Arrival, arrival_state, read_arrival, universal_position};
use pandora_sim::testmass::{NonGravLaw, NonGravity};
use pandora_sim::{ConicElements, state_from_elements};

const MU: f64 = GM_SUN_M3_PER_S2;
/// `TOL-95` (a) : relecture ; (b) : états du tableau, sur la norme.
const TOL_95_A: f64 = 1.0e-9;
const TOL_95_B: f64 = 1.0e-8;

fn norm(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    norm([a[0] - b[0], a[1] - b[1], a[2] - b[2]])
}

fn arrival(v_inf: f64, lon: f64, lat: f64, theta: f64, q_au: f64, dt_d: f64) -> Arrival {
    Arrival {
        v_inf_m_per_s: v_inf,
        source_longitude_rad: lon.to_radians(),
        source_latitude_rad: lat.to_radians(),
        periapsis_m: q_au * AU_M,
        since_periapsis_s: dt_d * DAY_S,
        side_rad: theta.to_radians(),
    }
}

#[test]
fn the_three_control_states_of_the_table() {
    let rows = [
        (
            arrival(26_400.0, 0.0, 0.0, 0.0, 0.25, -365.25),
            (1.196_409_116, 113.405_662),
            [1.121_316_725e12, 1.063_927_232e11, 4.612_689_075e10],
            [-3.053_468_586e4, -1.956_318_698e2, -8.481_679_589e1],
        ),
        (
            arrival(32_000.0, 60.0, 30.0, 120.0, 2.0, -3_652.5),
            (3.308_573_628, 35.184_992),
            [4.799_790_575e12, 5.292_530_821e12, 7.671_211_925e12],
            [-1.403_161_559e4, -1.585_064_328e4, -2.451_917_762e4],
        ),
        (
            arrival(58_000.0, 290.0, -5.0, 200.0, 1.35, 100.0),
            (6.119_216_931, 18.810_877),
            [-2.370_504_368e11, 4.490_473_755e11, 2.669_785_261e11],
            [-3.296_699_411e3, 5.722_074_088e4, 2.327_198_995e4],
        ),
    ];
    for (input, (e, deviation_deg), r_expected, v_expected) in rows {
        let (r, v) = arrival_state(MU, &input).expect("état");
        let (_, got_e) = read_arrival(MU, r, v).expect("relecture");
        let (dr, dv) = (
            distance(r, r_expected) / norm(r_expected),
            distance(v, v_expected) / norm(v_expected),
        );
        let got_deviation = 2.0 * pandora_sim::hyperbola::half_deflection_rad(got_e);
        println!(
            "TOL-95 (b) v_inf {} : e = {got_e:.9}, déviation {:.6}°, |dr|/r = {dr:.2e}, |dv|/v = {dv:.2e}",
            input.v_inf_m_per_s,
            got_deviation.to_degrees()
        );
        assert!((got_e - e).abs() / e <= TOL_95_B);
        assert!((got_deviation.to_degrees() - deviation_deg).abs() <= 1.0e-6);
        assert!(dr <= TOL_95_B, "{dr}");
        assert!(dv <= TOL_95_B, "{dv}");
    }
}

fn angle_gap(a: f64, b: f64) -> f64 {
    let two_pi = 2.0 * std::f64::consts::PI;
    let d = (a - b).rem_euclid(two_pi);
    d.min(two_pi - d)
}

/// Écarts de relecture : v_inf relatif, direction (rad), q relatif, instant relatif à `|t - t_q|`, côté (rad).
fn reread_errors(input: &Arrival) -> [f64; 5] {
    let (r, v) = arrival_state(MU, input).expect("état");
    // Centre à ~1e9 m de l'origine : la soustraction fait partie de la relecture (§ 3.2).
    let centre = ([1.0e9, -5.0e8, 2.0e8], [9.0, -8.0, 3.0]);
    let back = |x: [f64; 3], c: [f64; 3]| std::array::from_fn(|k| (x[k] + c[k]) - c[k]);
    let (got, _) = read_arrival(MU, back(r, centre.0), back(v, centre.1)).expect("relecture");
    let (lat_a, lat_b) = (input.source_latitude_rad, got.source_latitude_rad);
    let direction = angle_gap(input.source_longitude_rad, got.source_longitude_rad)
        * pandora_sim::det_math::cos(lat_a).abs()
        + (lat_a - lat_b).abs();
    [
        (got.v_inf_m_per_s / input.v_inf_m_per_s - 1.0).abs(),
        direction,
        (got.periapsis_m / input.periapsis_m - 1.0).abs(),
        (got.since_periapsis_s - input.since_periapsis_s).abs() / input.since_periapsis_s.abs(),
        angle_gap(got.side_rad, input.side_rad),
    ]
}

#[test]
fn seven_entries_are_read_back_from_the_posed_state() {
    // Trois lignes du tableau du § 3.2, trois préréglages d'exemples-astres.md § 1.5, un cas presque radial.
    let entries = [
        arrival(26_400.0, 0.0, 0.0, 0.0, 0.25, -365.25),
        arrival(32_000.0, 60.0, 30.0, 120.0, 2.0, -3_652.5),
        arrival(58_000.0, 290.0, -5.0, 200.0, 1.35, 100.0),
        arrival(26_390.0, 284.50, 56.83, 171.5, 0.2561, -500.0),
        arrival(32_280.0, 54.32, 42.88, 11.2, 2.0065, -30.0),
        arrival(57_970.0, 293.60, 2.34, 184.3, 1.3564, 365.25),
        arrival(1_000.0, 123.0, -80.0, 359.0, 0.01, -10.0),
    ];
    let mut worst = [0.0_f64; 5];
    for input in &entries {
        let errors = reread_errors(input);
        for k in 0..5 {
            worst[k] = worst[k].max(errors[k]);
        }
        assert!(
            errors.iter().all(|e| *e <= TOL_95_A),
            "{input:?} : {errors:?}"
        );
    }
    println!("TOL-95 (a), 7 entrées : pires écarts v_inf, direction, q, instant, côté = {worst:?}");
}

#[test]
fn a_source_along_the_ecliptic_pole_uses_the_x_axis() {
    let input = arrival(30_000.0, 0.0, 90.0, 90.0, 1.0, -100.0);
    let (r, v) = arrival_state(MU, &input).expect("état");
    let (got, _) = read_arrival(MU, r, v).expect("relecture");
    assert!(angle_gap(got.side_rad, input.side_rad) <= TOL_95_A);
    assert!((got.periapsis_m / input.periapsis_m - 1.0).abs() <= TOL_95_A);
}

#[test]
fn invalid_arrivals_are_refused() {
    let good = arrival(30_000.0, 10.0, 10.0, 0.0, 1.0, 0.0);
    for bad in [
        Arrival {
            v_inf_m_per_s: 0.0,
            ..good
        },
        Arrival {
            periapsis_m: 0.0,
            ..good
        },
        Arrival {
            periapsis_m: f64::NAN,
            ..good
        },
        Arrival {
            since_periapsis_s: f64::INFINITY,
            ..good
        },
    ] {
        assert!(arrival_state(MU, &bad).is_err(), "{bad:?}");
    }
    assert!(arrival_state(0.0, &good).is_err());
    // Orbite liée : pas de relecture.
    let v = (MU / AU_M).sqrt();
    assert!(read_arrival(MU, [AU_M, 0.0, 0.0], [0.0, v, 0.0]).is_err());
}

#[test]
fn universal_variables_match_the_ellipse_and_the_hyperbola() {
    let ellipse = ConicElements {
        a_m: 2.5 * AU_M,
        e: 0.6,
        i_rad: 0.3,
        raan_rad: 1.0,
        arg_periapsis_rad: 2.0,
        mean_anomaly_at_epoch_rad: 0.4,
        epoch_tdb_s: 0.0,
        mu_m3_per_s2: MU,
    };
    let (r0, v0) = state_from_elements(&ellipse, 0.0).expect("départ");
    for dt in [-65.0 * DAY_S, 28.0 * DAY_S, 700.0 * DAY_S] {
        let (expected, _) = state_from_elements(&ellipse, dt).expect("arrivée");
        let got = universal_position(r0, v0, MU, dt);
        assert!(distance(got, expected) / norm(expected) <= 1.0e-12, "{dt}");
    }
    let input = arrival(26_000.0, 0.0, 0.0, 0.0, 0.26, -30.0);
    let (r0, v0) = arrival_state(MU, &input).expect("départ");
    for dt in [-65.0, 28.0, 100.0] {
        let later = Arrival {
            since_periapsis_s: input.since_periapsis_s + dt * DAY_S,
            ..input
        };
        let (expected, _) = arrival_state(MU, &later).expect("arrivée");
        let got = universal_position(r0, v0, MU, dt * DAY_S);
        assert!(distance(got, expected) / norm(expected) <= 1.0e-12, "{dt}");
    }
}

fn law(dt_d: f64) -> NonGravLaw {
    NonGravLaw {
        a1_au_per_d2: 3.0e-8,
        a2_au_per_d2: 2.0e-8,
        a3_au_per_d2: 1.0e-8,
        dt_d,
        aln: 1.0,
        nm: 2.0,
        nn: 0.0,
        nk: 0.0,
        r0_au: 1.0,
    }
}

#[test]
fn the_acceleration_at_one_au_is_a1_radial_a2_transverse_a3_normal() {
    let unit = AU_M / (DAY_S * DAY_S);
    let ng = NonGravity {
        law: law(0.0),
        scale: 1.0,
    };
    let a = ng.acceleration_m_per_s2([AU_M, 0.0, 0.0], [5_000.0, 30_000.0, 0.0], MU);
    for (got, expected) in a.iter().zip([3.0e-8 * unit, 2.0e-8 * unit, 1.0e-8 * unit]) {
        assert!(
            (got - expected).abs() <= 1.0e-12 * expected,
            "{got} {expected}"
        );
    }
    let off = NonGravity { scale: 0.0, ..ng };
    assert_eq!(
        off.acceleration_m_per_s2([AU_M, 0.0, 0.0], [0.0, 3.0e4, 0.0], MU),
        [0.0; 3]
    );
}

#[test]
fn a_positive_dt_reads_the_distance_the_object_had_earlier() {
    // Objet qui s'éloigne : « plus tôt » il était plus près, donc la force est plus forte.
    let (r, v) = ([1.5 * AU_M, 0.0, 0.0], [35_000.0, 20_000.0, 0.0]);
    let size = |dt_d| {
        norm(
            NonGravity {
                law: law(dt_d),
                scale: 1.0,
            }
            .acceleration_m_per_s2(r, v, MU),
        )
    };
    assert!(size(28.0) > size(0.0));
    assert!(size(-28.0) < size(0.0));
    let seen = norm(universal_position(r, v, MU, -28.0 * DAY_S));
    let expected = size(0.0) * (norm(r) / seen) * (norm(r) / seen);
    assert!((size(28.0) - expected).abs() <= 1.0e-12 * expected);
}

#[test]
fn the_oumuamua_law_follows_marsden_g() {
    let oumuamua = NonGravLaw {
        a1_au_per_d2: 1.0,
        a2_au_per_d2: 0.0,
        a3_au_per_d2: 0.0,
        dt_d: 0.0,
        aln: 0.040_837_333_312_879_5,
        nm: 2.0,
        nn: 3.0,
        nk: 2.6,
        r0_au: 5.0,
    };
    let x: f64 = 0.5 / 5.0;
    let pow = pandora_sim::det_math::pow;
    let expected = 0.040_837_333_312_879_5 * pow(x, -2.0) * pow(1.0 + pow(x, 3.0), -2.6);
    let a = NonGravity {
        law: oumuamua,
        scale: 1.0,
    }
    .acceleration_m_per_s2([0.5 * AU_M, 0.0, 0.0], [0.0, 1.0e4, 0.0], MU);
    assert!((a[0] / (AU_M / (DAY_S * DAY_S)) - expected).abs() <= 1.0e-12 * expected);
}

/// Un Soleil alourdi porte la force à des millions de km/s : le retard `DT` se résout alors sur une orbite très
/// hyperbolique, où Newton seul diverge. L'écart à la ligne droite reste borné par la chute sous la gravité au départ.
#[test]
fn the_delayed_position_stays_finite_on_extreme_hyperbolas() {
    let mu = 40.0 * 1.327_124_400_41e20;
    let r = [2.67 * 1.495_978_707e11, 0.0, 0.0];
    for speed in [3.0e4, 1.0e5, 3.0e5, 1.0e6, 3.0e6, 1.0e7] {
        for dt_s in [-65.0 * 86_400.0, -28.0 * 86_400.0, 28.0 * 86_400.0] {
            let v = [0.0, speed, 0.0];
            let p = pandora_sim::hyperbola::universal_position(r, v, mu, dt_s);
            assert!(p.iter().all(|c| c.is_finite()), "{speed} {dt_s} : {p:?}");
            let escape = (2.0 * mu / r[0]).sqrt();
            if speed > 3.0 * escape {
                let (dx, dy) = (p[0] - r[0], p[1] - v[1] * dt_s);
                let off = (dx * dx + dy * dy).sqrt();
                let fall = 0.5 * mu / (r[0] * r[0]) * dt_s * dt_s;
                assert!(off <= 1.5 * fall, "{speed} {dt_s} : {off:e} > {fall:e}");
            }
        }
    }
}

/// `TOL-106` (a) : un état ouvert relu puis recalculé au même instant, sur le domaine du produit et au-delà.
#[test]
fn tol106_an_open_orbit_is_read_back_within_tolerance() {
    let mut seed = 0x2545_f491_4f6c_dd1d_u64;
    let mut uniform = move |lo: f64, hi: f64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        lo + (hi - lo) * ((seed >> 11) as f64 / (1_u64 << 53) as f64)
    };
    let pow10 = |x: f64| pandora_sim::det_math::pow(10.0, x);
    let norm = |a: [f64; 3]| (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    let (mut drawn, mut worst_r, mut worst_v) = (0_u32, 0.0_f64, 0.0_f64);
    while drawn < 200_000 {
        let mu = 1.327_124_400_41e20 * pow10(uniform(-3.0, 2.0));
        let input = Arrival {
            v_inf_m_per_s: pow10(uniform(1.0, 7.477)),
            source_longitude_rad: uniform(0.0, std::f64::consts::TAU),
            source_latitude_rad: uniform(-1.57, 1.57),
            periapsis_m: pow10(uniform(8.0, 14.477)),
            since_periapsis_s: pow10(uniform(0.0, 14.0)) * uniform(-1.0, 1.0).signum(),
            side_rad: uniform(0.0, std::f64::consts::TAU),
        };
        let (r, v) = arrival_state(mu, &input).expect("état");
        if norm(r).is_nan() || norm(r) > 1.0e15 {
            continue;
        }
        drawn += 1;
        let (read, e) = read_arrival(mu, r, v).expect("relecture");
        let (back_r, back_v) = arrival_state(mu, &read).expect("retour");
        let b = read.periapsis_m * ((e + 1.0) / (e - 1.0)).sqrt();
        let speed2 = norm(v) * norm(v);
        let f = norm(r) / b + speed2 / (read.v_inf_m_per_s * read.v_inf_m_per_s);
        let dr = norm(std::array::from_fn(|k| back_r[k] - r[k]));
        let dv = norm(std::array::from_fn(|k| back_v[k] - v[k]));
        if dr / (f64::EPSILON * norm(r) * f) > worst_r.max(5.0) {
            println!(
                "pire : {:.1} mu {mu:e} v_inf {:e} q {:e} t {:e} lat {} side {} r {:e} e {e} F {f:e}",
                dr / (f64::EPSILON * norm(r) * f),
                input.v_inf_m_per_s,
                input.periapsis_m,
                input.since_periapsis_s,
                input.source_latitude_rad,
                input.side_rad,
                norm(r)
            );
        }
        worst_r = worst_r.max(dr / (f64::EPSILON * norm(r) * f));
        worst_v = worst_v.max(dv / (f64::EPSILON * norm(v) * f));
    }
    println!("TOL-106 (a) : pire |dr| = {worst_r:.2} eps r F, pire |dv| = {worst_v:.2} eps |v| F");
    assert!(worst_r <= 10.0 && worst_v <= 10.0);
}
