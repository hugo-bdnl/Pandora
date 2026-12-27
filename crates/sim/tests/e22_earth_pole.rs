//! Lot A1.1 d'E2.2a, CA-213 : axe de la Terre après 2076 (`evenements-astres.md` § 5.3, `TOL-98` (a) et (b)).
//! Les bits de référence jusqu'à `T1` ont été relevés sur le code d'E2.1 (`ad6dcfb`) AVANT le changement.

use pandora_sim::codec::StateCodec;
use pandora_sim::constants::JULIAN_YEAR_S;
use pandora_sim::det_math;
use pandora_sim::{EARTH_PRECESSION_START_TDB_S, IauPole, ZonalBody, ZonalBodySpec, ZonalField};

const T1: f64 = EARTH_PRECESSION_START_TDB_S;
/// `TOL-98` (a), par composante.
const TOL_98_A: f64 = 1e-11;
/// `TOL-98` (b), saut entre `T1` et `T1` + 1 s, radians.
const TOL_98_B_RAD: f64 = 1e-9;

fn linear(alpha0: [f64; 3], delta0: [f64; 3]) -> IauPole {
    IauPole::new(alpha0, delta0, vec![], vec![], vec![])
        .and_then(|p| p.with_prime_meridian([190.147, 360.985_623_5, 0.0], vec![]))
        .expect("pôle")
}

/// Terre de `pck00011`.
fn earth() -> IauPole {
    linear([0.0, -0.641, 0.0], [90.0, -0.557, 0.0])
}

fn norm(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn angle_rad(a: [f64; 3], b: [f64; 3]) -> f64 {
    let c = [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ];
    libm::atan2(norm(c), a[0] * b[0] + a[1] * b[1] + a[2] * b[2])
}

/// `+Y` du repère sphère, tourné par `q`.
fn rotated_y(q: [f64; 4]) -> [f64; 3] {
    let [x, y, z, w] = q;
    [
        2.0 * (x * y - w * z),
        1.0 - 2.0 * (x * x + z * z),
        2.0 * (y * z + w * x),
    ]
}

/// Angle de la rotation `a^-1 b`.
fn rotation_angle_rad(a: [f64; 4], b: [f64; 4]) -> f64 {
    let v = [
        a[3] * b[0] - a[0] * b[3] - (a[1] * b[2] - a[2] * b[1]),
        a[3] * b[1] - a[1] * b[3] - (a[2] * b[0] - a[0] * b[2]),
        a[3] * b[2] - a[2] * b[3] - (a[0] * b[1] - a[1] * b[0]),
    ];
    let w: f64 = (0..4).map(|k| a[k] * b[k]).sum();
    2.0 * libm::atan2(norm(v), w.abs())
}

#[test]
fn ca213_tol_98_a_the_earth_pole_matches_the_table_at_six_dates() {
    #[rustfmt::skip]
    let table: [(f64, [f64; 3]); 6] = [
        (2100.0, [0.009718640261, -0.000108726791, 0.999952766990]),
        (2500.0, [0.048415728146, -0.002711884205, 0.998823589505]),
        (3000.0, [0.096003101214, -0.010801314190, 0.995322428246]),
        (5000.0, [0.264357090998, -0.093220726863, 0.959908966789]),
        (8000.0, [0.389486497829, -0.323685642699, 0.862280622953]),
        (12077.0, [0.239240217053, -0.635903006427, 0.733751650739]),
    ];
    let mut worst = 0.0_f64;
    for (year, expected) in table {
        let k = earth().direction_at((year - 2000.0) * JULIAN_YEAR_S);
        for (got, want) in k.iter().zip(expected) {
            worst = worst.max((got - want).abs());
        }
    }
    println!("CA-213 TOL-98 (a) : pire écart {worst:.2e}, tolérance {TOL_98_A:e}");
    assert!(worst <= TOL_98_A);
}

#[test]
fn ca213_tol_98_b_bits_up_to_t1_are_those_of_e21() {
    type Row = (u64, [u64; 3], [u64; 4]);
    #[rustfmt::skip]
    let e21: [Row; 5] = [
        (0xc1c692b2e0000000, [0xbf631d3d76042ca0, 0xbeda474570580e61, 0x3feffffa4a92f116], [0x3fdd197e6bf3dd24, 0x3fe14b95ecf1f100, 0x3fe15450fb5d62c1, 0x3fdd2e210b4f0832]),
        (0x0000000000000000, [0x3c91a62633145c07, 0x0000000000000000, 0x3ff0000000000000], [0xbfe15a2d1d08b1e1, 0x3fdd0b74cc77729b, 0x3fdd0b74cc77729c, 0xbfe15a2d1d08b1e2]),
        (0x41c873e660000000, [0x3f64b4b41ec89047, 0xbeded64bfb9f7412, 0x3feffff94d0ccb2b], [0x3fdd25a656a48d6d, 0x3fe15897e892dad9, 0x3fe14f35d3ee5526, 0x3fdd0f2bbae9cad7]),
        (0x41d7d78400000000, [0x3f743034866886cb, 0xbefd50be05972389, 0x3fefffe686ab9a30], [0xbfe6a032f2b7e9a1, 0x3f77ce3d53341a3a, 0x3f830a5e449aef0b, 0xbfe6a05794474d10]),
        (0x41e21a9c28000000, [0x3f7ea8962695d212, 0xbf10e71907076efe, 0x3fefffc53f88f5c9], [0x3fdd91bbd95571f7, 0x3fe13d48251ac22d, 0x3fe1215c09c43094, 0x3fdd4f639d347692]),
    ];
    assert_eq!(e21[4].0, T1.to_bits(), "le dernier instant est T1");
    for (t, k, q) in e21 {
        let t = f64::from_bits(t);
        assert_eq!(earth().direction_at(t).map(f64::to_bits), k, "pôle à {t}");
        let got = earth().orientation_xyzw(t).expect("W").map(f64::to_bits);
        assert_eq!(got, q, "orientation à {t}");
    }
    println!("CA-213 TOL-98 (b) : 5 instants jusqu'à T1, bits égaux à E2.1");
}

#[test]
fn ca213_tol_98_b_no_jump_at_t1_for_the_pole_nor_the_orientation() {
    let e = earth();
    let pole_jump = angle_rad(e.direction_at(T1), e.direction_at(T1 + 1.0));
    let next_jump = angle_rad(e.direction_at(T1), e.direction_at(T1.next_up()));
    // W compris : la rotation faite en 1 s à travers `T1` est celle de la seconde d'avant.
    let q = |t: f64| e.orientation_xyzw(t).expect("W");
    let across = rotation_angle_rad(q(T1), q(T1 + 1.0));
    let before = rotation_angle_rad(q(T1 - 1.0), q(T1));
    let orientation_jump = (across - before).abs();
    println!(
        "CA-213 TOL-98 (b) : saut du pôle {pole_jump:.2e} rad (ulp : {next_jump:.2e}), saut d'orientation \
         {orientation_jump:.2e} rad, tolérance {TOL_98_B_RAD:e}"
    );
    assert!(pole_jump <= TOL_98_B_RAD && next_jump <= TOL_98_B_RAD);
    assert!(orientation_jump <= TOL_98_B_RAD);
}

#[test]
fn ca213_the_render_axis_and_the_angles_are_the_flattening_pole_after_t1() {
    let e = earth();
    let mut worst = 0.0_f64;
    for t in [T1 + 1.0, 3.0e9, 3.0e10, 1.0e11, 318_005_870_400.0] {
        let k = e.direction_at(t);
        worst = worst.max(angle_rad(k, rotated_y(e.orientation_xyzw(t).expect("W"))));
        let (alpha, delta) = e.angles_deg(t);
        let (a, d) = (alpha.to_radians(), delta.to_radians());
        let cos_d = det_math::cos(d);
        let from_angles = [
            cos_d * det_math::cos(a),
            cos_d * det_math::sin(a),
            det_math::sin(d),
        ];
        worst = worst.max(angle_rad(k, from_angles));
    }
    println!(
        "CA-213 : pire écart rendu / angles / aplatissement {worst:.2e} rad, limite 1e-12 (TOL-80 (c))"
    );
    assert!(worst <= 1e-12);
}

#[test]
fn ca213_only_the_earth_leaves_the_linear_pole() {
    // Un corps aux coefficients voisins garde son polynôme : à 10 000 ans, delta0 linéaire exact.
    let other = linear([0.0, -0.641, 0.0], [90.0, -0.558, 0.0]);
    let (alpha, delta) = other.angles_deg(1.0e11);
    let t = 1.0e11 / (100.0 * JULIAN_YEAR_S);
    assert_eq!(alpha.to_bits(), (-0.641 * t + 0.0 * t * t).to_bits());
    assert_eq!(delta.to_bits(), (90.0 + -0.558 * t + 0.0 * t * t).to_bits());
}

#[test]
fn ca213_a_reloaded_zonal_field_keeps_the_precession_without_a_new_byte() {
    let field = ZonalField::new(vec![
        ZonalBody::new(ZonalBodySpec {
            index: 1,
            mu_alone_m3_per_s2: 3.986_004_355e14,
            folded_gm_m3_per_s2: 0.0,
            r_ref_m: 6_378_136.6,
            j2: 1.082_625_4e-3,
            j4: 0.0,
            members: vec![],
            delta_j2: 0.0,
            delta_j4: 0.0,
            pole: IauPole::new(
                [0.0, -0.641, 0.0],
                [90.0, -0.557, 0.0],
                vec![],
                vec![],
                vec![],
            )
            .expect("pôle"),
        })
        .expect("corps"),
    ])
    .expect("champ");
    let bytes = field.to_bytes();
    // Octets d'E2.1 : effectif (8), indice (8), 7 `f64` (56), membres (8), alpha0 et delta0 (48), 3 effectifs (24).
    assert_eq!(bytes.len(), 152);
    let back = ZonalField::from_bytes(&bytes).expect("lecture");
    assert_eq!(back, field);
    let t = 1.0e11;
    let read = back.bodies()[0].pole().direction_at(t).map(f64::to_bits);
    assert_eq!(read, earth().direction_at(t).map(f64::to_bits));
}
