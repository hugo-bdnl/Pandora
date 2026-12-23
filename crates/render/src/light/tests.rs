//! CA-181 (b) à (d) (`TOL-88`), CA-182 (dominante, ordre, 5 étoiles), CA-186 (réflectance). CA-181 (a) est dans
//! `crates/app/tests/e21_2_light.rs` (la loi masse -> température est dans `pandora-content`).

use glam::{DQuat, DVec3};
use pandora_coords::UniversePos;

use super::*;
use crate::photometry::{AU_M, HDR_PRE_EXPOSURE, SUN_RADIUS_M};

fn pos(v: DVec3) -> UniversePos {
    UniversePos::try_from_meters(v).expect("finie")
}

fn star(key: u64, at: DVec3, radius_solar: f64, temperature_k: f64) -> LightSource {
    LightSource::new(
        key,
        pos(at),
        radius_solar * SUN_RADIUS_M,
        &Emission::star(temperature_k),
    )
}

#[test]
fn ca181_b_the_sun_has_a_ratio_of_exactly_one() {
    let rho = rho_v(5772.0);
    println!("TOL-88 (b) rho_V(5772) = {rho:.17} (tolérance : égalité f64 à 1)");
    assert_eq!(rho, 1.0);
    assert_eq!(
        Emission::star(5772.0).luminance_cd_m2,
        Emission::sun().luminance_cd_m2
    );
    // Le Soleil non modifié retrouve l'éclairement d'E1.2 au bit près, à toute distance.
    let sun = LightSource::sun(UniversePos::ORIGIN);
    for d in [0.05 * AU_M, AU_M, 9.5 * AU_M, 40.0 * AU_M] {
        assert_eq!(
            sun.illuminance_lux(d),
            crate::photometry::sun_illuminance_lux(d)
        );
    }
}

#[test]
fn ca181_c_rho_v_is_continuous_increasing_and_marked_outside_the_table_only() {
    let mut worst = 0.0_f64;
    for (t, _) in PM13_NODES {
        let (below, above) = (rho_v(t * (1.0 - 1e-12)), rho_v(t * (1.0 + 1e-12)));
        worst = worst.max((above / below - 1.0).abs());
    }
    println!("TOL-88 (c) saut relatif maximal aux 22 nœuds : {worst:.3e} (tolérance 1e-9)");
    assert!(worst <= 1e-9);
    let mut last = 0.0;
    for i in 0..=4_000 {
        let t = 100.0 * (1000.0_f64).powf(f64::from(i) / 4_000.0);
        let rho = rho_v(t);
        assert!(
            rho.is_finite() && rho >= last,
            "non croissante à {t} K : {rho} < {last}"
        );
        assert_eq!(
            is_extrapolated(t),
            !(2800.0..=44_900.0).contains(&t),
            "{t} K"
        );
        last = rho;
    }
    assert!(!is_extrapolated(2800.0) && !is_extrapolated(44_900.0));
    for t in [1.0, 36.0, 1e12] {
        assert!(rho_v(t).is_finite(), "{t} K : {}", rho_v(t));
    }
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(rho_v(bad), 0.0);
    }
    for (t, expected) in [(2000.0, 3.095715e-5), (60_000.0, 142.4778)] {
        let rho = rho_v(t);
        println!("TOL-88 rho_V({t}) = {rho:.7e}, tableau {expected:.7e} (tolérance 2e-6 relatif)");
        assert!((rho / expected - 1.0).abs() <= 2e-6, "{t}");
    }
}

/// Deux étoiles de 0,3 et 5 M☉ (R et T des lois du § 3, valeurs du tableau) de part et d'autre d'une planète.
fn pair() -> [LightSource; 2] {
    [
        star(1, DVec3::new(-AU_M, 0.0, 0.0), 0.3, 3518.16),
        star(2, DVec3::new(2.0 * AU_M, 0.0, 0.0), 2.4, 16_167.03),
    ]
}

#[test]
fn ca181_d_and_ca182_the_total_illuminance_is_the_sum_in_any_order() {
    let lights = pair();
    let receiver = pos(DVec3::ZERO);
    let expected: f64 = [(3518.16, 0.3, 1.0), (16_167.03, 2.4, 2.0)]
        .iter()
        .map(|&(t, r, d)| crate::photometry::sun_illuminance_lux(d * AU_M) * rho_v(t) * r * r)
        .sum();
    let total: f64 = lights
        .iter()
        .map(|l| l.illuminance_lux(UniversePos::delta_m(receiver, l.position).length()))
        .sum();
    println!(
        "TOL-88 (d) somme : {total:.9e} lx, attendu {expected:.9e} lx, écart {:.2e} (tolérance 1e-6)",
        (total / expected - 1.0).abs()
    );
    assert!((total / expected - 1.0).abs() < 1e-6);
    let reversed = [lights[1], lights[0]];
    let mut scratch = ReceivedLights::default();
    let (a, set_a) = scratch.for_body(&lights, receiver, DQuat::IDENTITY);
    let (b, set_b) = scratch.for_body(&reversed, receiver, DQuat::IDENTITY);
    assert_eq!(
        lights[a.expect("dominante")].key,
        reversed[b.expect("dominante")].key
    );
    assert_eq!(set_a, set_b, "données identiques quel que soit l'ordre");
}

#[test]
fn ca182_the_dominant_follows_the_received_illuminance_and_ties_go_to_the_smallest_key() {
    let a = star(7, DVec3::new(-AU_M, 0.0, 0.0), 1.0, 5772.0);
    let b = star(3, DVec3::new(AU_M, 0.0, 0.0), 1.0, 5772.0);
    for (x, expected) in [(-0.1, 7), (0.0, 3), (0.1, 3)] {
        let receiver = pos(DVec3::new(x * AU_M, 0.0, 0.0));
        for lights in [[a, b], [b, a]] {
            let i = dominant(&lights, receiver).expect("dominante");
            println!(
                "CA-182 planète à x = {x} au : dominante clé {} (attendu {expected})",
                lights[i].key
            );
            assert_eq!(lights[i].key, expected, "x = {x}");
        }
    }
    // Une étoile plus proche mais bien plus faible ne domine pas : c'est l'éclairement REÇU.
    let faint = star(1, DVec3::new(0.0, 0.5 * AU_M, 0.0), 0.3, 3518.16);
    let i = dominant(&[faint, a], pos(DVec3::ZERO)).expect("dominante");
    assert_eq!(i, 1);
    assert_eq!(dominant(&[], pos(DVec3::ZERO)), None);
}

#[test]
fn ca182_five_stars_are_all_counted_with_the_last_ones_merged() {
    let lights: Vec<LightSource> = (0..5)
        .map(|i| {
            let angle = 0.3 * f64::from(i);
            let distance = AU_M * (1.0 + 0.5 * f64::from(i));
            star(
                10 + i as u64,
                DVec3::new(angle.cos(), angle.sin(), 0.0) * distance,
                1.0,
                5772.0,
            )
        })
        .collect();
    let mut scratch = ReceivedLights::default();
    let (first, set) = scratch.for_body(&lights, pos(DVec3::ZERO), DQuat::IDENTITY);
    assert_eq!(first, Some(0));
    assert_eq!(set.info[0], 4, "trois exactes et une fondue");
    let expected: f64 = lights[1..]
        .iter()
        .map(|l| {
            let d = UniversePos::delta_m(UniversePos::ORIGIN, l.position).length();
            l.illuminance_lux(d) * HDR_PRE_EXPOSURE / std::f64::consts::PI
        })
        .sum();
    // Les cinq ont la même couleur : le canal vert la divise.
    let got: f64 = set.radiance[..4]
        .iter()
        .map(|r| f64::from(r[1]) / f64::from(lights[0].rgb[1]))
        .sum();
    println!(
        "CA-182 cinq étoiles : secondaires {got:.6e}, somme des quatre {expected:.6e}, écart {:.2e} (tolérance 1e-6)",
        (got / expected - 1.0).abs()
    );
    assert!((got / expected - 1.0).abs() < 1e-6);
}

#[test]
fn ca186_the_mean_reflectance_of_a_tint_is_the_bond_albedo() {
    for class in [TintClass::Rock, TintClass::Ice, TintClass::Gas] {
        for albedo in [0.0_f32, 0.25, 0.503, 0.72, 0.9, 0.99, 1.0] {
            let rgb = Tint {
                class,
                bond_albedo: albedo,
            }
            .reflectance();
            let luma: f32 = (0..3)
                .map(|i| crate::stars::color::LUMA_WEIGHTS[i] * rgb[i])
                .sum();
            assert!((luma - albedo).abs() < 1e-6, "{class:?} {albedo} : {luma}");
            assert!(
                rgb.iter().all(|&c| (0.0..=1.000_001).contains(&c)),
                "{rgb:?}"
            );
        }
        let rgb = Tint {
            class,
            bond_albedo: 0.5,
        }
        .reflectance();
        println!("CA-186 {class:?} à 0,5 : {rgb:?}, luminance 0,5 à 1e-6");
    }
}
