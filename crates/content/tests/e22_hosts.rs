//! « Autour de quoi tourne un corps » : cas fabriqués J2 à J5 de `docs/physics/creation-astres.md` § 6 (`TOL-87` (b) :
//! hôte exact, `a` à `10⁻⁶` relatif, `e` à `10⁻⁵` absolu). J1, sur le système réel, est dans `pandora-world`.

use pandora_content::creator::{Host, SystemBody, centre_of, hosts};
use pandora_model::{ObjectId, StateVector};
use pandora_sim::constants::AU_M;

/// `GM` d'une masse solaire des cas (CRA § 6).
const GM_SUN: f64 = 1.327_124_4e20;

fn body(id: u64, gm: f64, x_m: f64, vy_m_per_s: f64) -> SystemBody {
    SystemBody {
        id: ObjectId(id),
        gm_m3_per_s2: gm,
        radius_m: 1.0,
        state: StateVector {
            position_m: [x_m, 0.0, 0.0],
            velocity_m_per_s: [0.0, vy_m_per_s, 0.0],
        },
        changed: false,
        centre: None,
    }
}

/// Demi-grand axe et excentricité de l'orbite à deux corps de `b` autour de `host`.
fn elements(system: &[SystemBody], b: &SystemBody, host: Host) -> (f64, f64) {
    let c = centre_of(system, host).expect("centre");
    let mu = c.gm_m3_per_s2 + b.gm_m3_per_s2;
    let r: [f64; 3] = std::array::from_fn(|k| b.state.position_m[k] - c.position_m[k]);
    let v: [f64; 3] = std::array::from_fn(|k| b.state.velocity_m_per_s[k] - c.velocity_m_per_s[k]);
    let dot = |x: [f64; 3], y: [f64; 3]| x[0] * y[0] + x[1] * y[1] + x[2] * y[2];
    let (d, v2, rv) = (dot(r, r).sqrt(), dot(v, v), dot(r, v));
    let ev: [f64; 3] = std::array::from_fn(|k| ((v2 - mu / d) * r[k] - rv * v[k]) / mu);
    (1.0 / (2.0 / d - v2 / mu), dot(ev, ev).sqrt())
}

/// L'hôte du corps `id` est `want`, avec les éléments attendus.
fn check(name: &str, system: &[SystemBody], id: u64, want: Host, a_m: f64, e: f64) {
    let index = system.iter().position(|b| b.id.0 == id).expect("corps");
    let got = hosts(system)[index];
    assert_eq!(got, Some(want), "{name}");
    let (got_a, got_e) = elements(system, &system[index], want);
    println!(
        "{name} : a = {got_a:.9e} m (écart {:.1e}), e = {got_e:.6}",
        got_a / a_m - 1.0
    );
    assert!((got_a / a_m - 1.0).abs() <= 1.0e-6, "{name} : a = {got_a}");
    assert!((got_e - e).abs() <= 1.0e-5, "{name} : e = {got_e}");
}

/// Étoiles A et B de 1 M☉ à ∓2,5 au, planète à 15 au, et une lune.
fn pair_and_planet(moon_x_m: f64, moon_vy_m_per_s: f64) -> Vec<SystemBody> {
    vec![
        body(1, GM_SUN, -2.5 * AU_M, -9_418.746_558_8),
        body(2, GM_SUN, 2.5 * AU_M, 9_418.746_558_8),
        body(3, 1.266_865_3e17, 15.0 * AU_M, 10_878.426_914_2),
        body(4, 5.96e12, moon_x_m, moon_vy_m_per_s),
    ]
}

#[test]
fn j2_a_moon_inside_the_hill_sphere_of_its_planet_is_its_moon() {
    let s = pair_and_planet(2.183_171_941e12, 9_434.858_053);
    check("J2", &s, 4, Host::Body(ObjectId(3)), 6.079_611_963e10, 0.0);
}

#[test]
fn j3_a_moon_outside_the_hill_sphere_goes_around_the_pair() {
    let s = pair_and_planet(2.061_579_702e12, 10_044.982_043_6);
    let pair = Host::Pair(ObjectId(1), ObjectId(2));
    check("J3", &s, 4, pair, 1.694_977_414e12, 0.216_287);
}

#[test]
fn j4_an_unbound_planet_keeps_its_moon() {
    let s = vec![
        body(1, 0.48 * GM_SUN, 0.0, 0.0),
        body(2, 3.986e14, AU_M, 29_784.691_829_7),
        body(3, 4.9e12, AU_M - 3.844e8, 28_760.149_090_1),
    ];
    check("J4", &s, 3, Host::Body(ObjectId(2)), 3.844e8, 0.0);
}

#[test]
fn j5_two_companions_that_do_not_hold_to_the_third_star_do_not_take_its_planet() {
    let s = vec![
        body(1, 4.0 * GM_SUN, 0.0, 0.0),
        body(2, GM_SUN, 49.9 * AU_M, -36_776.012_9),
        body(3, GM_SUN, 50.1 * AU_M, 57_411.452_7),
        body(4, 3.986e14, 10.0 * AU_M, 18_837.500_2),
    ];
    check("J5", &s, 4, Host::Body(ObjectId(1)), 10.0 * AU_M, 0.0);
}
