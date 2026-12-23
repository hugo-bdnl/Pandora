//! Lot 3g d'E1.2 (D136, CA-128) : UN SEUL pôle pour le rendu, les anneaux, les ombres et l'atmosphère (`orientation-corps.md` § 6 :
//! « Anneaux : normale = `orientation * Y`. Ombres : axe de l'ellipsoïde = `orientation * Y`. »).
//!
//! Méthode. Tout ce que le graphe dessine d'un corps de révolution (forme aplatie, plan des anneaux, ombre de la planète sur les
//! anneaux, ombre des anneaux sur la planète, enveloppe d'atmosphère) ne dépend que de `orientation * Y` : une rotation du corps autour
//! de son pôle (le méridien `W` qui avance à chaque image) ne change PAS l'image à albédo uniforme. Deux orientations de même pôle
//! donnent donc la même image, et une orientation d'un autre pôle une image différente. Si une passe lisait un autre axe du corps
//! (Z), la rotation autour du pôle la changerait. Si une passe lisait une direction FIGÉE, une rotation d'ensemble du corps, de la
//! caméra et du Soleil changerait l'image : elle doit la laisser identique (Saturne, ses anneaux et ses ombres ; Terre et atmosphère).
//!
//! | Test | Contrôle |
//! |---|---|
//! | `saturn_planet_rings_and_both_shadows_depend_on_the_pole_only` | forme, anneaux et deux ombres : même pôle, rotation propre quelconque -> même image ; autre pôle -> autre image |
//! | `the_earth_atmosphere_shell_depends_on_the_pole_only` | forme et enveloppe d'atmosphère : idem |
//! | `the_ellipsoid_shadow_of_a_body_on_another_depends_on_the_pole_only` | ombre d'un ellipsoïde sur un autre corps (`ShadowPlan`) : idem |
//!
//! Le pôle est celui de Saturne le 2026-07-01 (`orientation-corps.md` § 8.1, cas 6 : alpha = 40,57946 degrés, delta = 83,53594).

#![allow(clippy::disallowed_methods)]

mod support;

use glam::{DQuat, DVec3};
use pandora_render::frame::{BodyDraw, MaterialKey, RenderFrame};
use pandora_render::photometry as ph;
use pandora_render::planet::texture::rgba8_with_mips;
use pandora_render::rings::SATURN_RINGS;
use pandora_render::shape::BodyShape;
use support::{Harness, Rendered, pos, saturn_shape};

const SIZE: [u32; 2] = [512, 512];
const SATURN_RADIUS_M: f64 = 58_232_000.0;

fn direction(alpha_deg: f64, delta_deg: f64) -> DVec3 {
    let (a, d) = (alpha_deg.to_radians(), delta_deg.to_radians());
    DVec3::new(d.cos() * a.cos(), d.cos() * a.sin(), d.sin())
}

/// Pôle de Saturne le 2026-07-01 (cas 6 du § 8.1).
fn saturn_pole() -> DVec3 {
    direction(40.57946, 83.53594)
}

/// Une orientation de pôle `pole` et de rotation propre `spin_rad` autour de ce pôle (le `W` d'une image donnée).
fn orientation(pole: DVec3, spin_rad: f64) -> DQuat {
    DQuat::from_rotation_arc(DVec3::Y, pole.normalize()) * DQuat::from_rotation_y(spin_rad)
}

/// Écart relatif entre deux images : somme des écarts absolus du tampon HDR sur la somme de la première.
fn relative_difference(a: &Rendered, b: &Rendered) -> f64 {
    let (mut diff, mut total) = (0.0, 0.0);
    for (p, q) in a.hdr.iter().zip(&b.hdr) {
        for c in 0..3 {
            diff += f64::from((p[c] - q[c]).abs());
            total += f64::from(p[c].abs());
        }
    }
    diff / total.max(1e-30)
}

fn saturn_harness() -> Harness {
    let mut h = Harness::new(SIZE, None);
    let albedo = rgba8_with_mips(2, 1, &[120, 120, 120, 255, 120, 120, 120, 255], true).unwrap();
    let strip: Vec<u8> = (0..16 * 2).flat_map(|_| [255, 255, 255, 255]).collect();
    let strip = rgba8_with_mips(16, 2, &strip, false).unwrap();
    h.graph.register_material(
        &h.gpu,
        "saturn",
        Some(&albedo),
        Some((SATURN_RINGS, &strip)),
    );
    h
}

/// Rotation d'ensemble quelconque (aucun axe du repère n'y est invariant).
fn whole_scene_turn() -> DQuat {
    DQuat::from_axis_angle(DVec3::new(0.48, -0.60, 0.64).normalize(), 1.9)
}

/// Caméra au-dessus du plan des anneaux, côté Soleil : l'ombre de la planète sur les anneaux est visible.
fn north_eye() -> DVec3 {
    DVec3::new(0.30, -0.20, 0.93).normalize()
}

/// Caméra sous le plan des anneaux, côté Soleil : le Soleil étant au nord, l'ombre des anneaux tombe sur l'hémisphère sud.
fn south_eye() -> DVec3 {
    (sun_across() - saturn_pole() * 0.5).normalize()
}

/// Direction du Soleil dans le plan des anneaux du pôle de référence.
fn sun_across() -> DVec3 {
    saturn_pole().cross(DVec3::new(0.3, 0.9, -0.3)).normalize()
}

/// `turn` fait tourner d'un bloc la caméra, le Soleil et le corps.
fn render_saturn(h: &mut Harness, q: DQuat, shadows: bool, turn: DQuat, eye: DVec3) -> Rendered {
    h.graph.settings().set_shadows_enabled(shadows);
    // Caméra à 6e8 m, champ qui garde les anneaux (140 000 km) dans l'image ; Soleil dans une direction quelconque, hors de l'axe.
    let eye = turn * (eye * 6.0e8);
    let camera = pandora_render::CameraView::looking_along(pos(eye), -eye, turn * DVec3::Y, 0.52);
    // Soleil à 12 degrés au-dessus du plan des anneaux POUR LE PÔLE DE RÉFÉRENCE (`saturn_pole`), `sun_azimuth` hors de l'axe : l'ombre
    // de la planète tombe sur les anneaux et celle des anneaux sur la planète ; il reste fixe quand le pôle de l'orientation change.
    let pole = saturn_pole();
    let across = sun_across();
    let sun = turn
        * (pole * 12.0_f64.to_radians().sin() + across * 12.0_f64.to_radians().cos())
        * 9.4628
        * ph::AU_M;
    let bodies = [BodyDraw {
        key: 1,
        position: pos(DVec3::ZERO),
        radius_m: SATURN_RADIUS_M,
        orientation: turn * q,
        material: MaterialKey("saturn".to_owned()),
        shape: saturn_shape(SATURN_RADIUS_M),
        emission: None,
        tint: None,
    }];
    h.render(&RenderFrame {
        camera,
        lights: &[pandora_render::LightSource::sun(pos(sun))],
        bodies: &bodies,
        points: &[],
        markers: &[],
        radius_scale: 1.0,
        t_tdb_s: 0.0,
        light_time: None,
    })
}

#[test]
fn saturn_planet_rings_and_both_shadows_depend_on_the_pole_only() {
    let mut h = saturn_harness();
    let pole = saturn_pole();
    // Autre pôle : 25 degrés plus loin (assez pour déplacer le plan des anneaux et la forme).
    let other = (pole + pole.any_orthonormal_vector() * 0.466).normalize();
    let still = DQuat::IDENTITY;
    for (eye, shadows) in [
        (north_eye(), false),
        (north_eye(), true),
        (south_eye(), false),
        (south_eye(), true),
    ] {
        let reference = render_saturn(&mut h, orientation(pole, 0.0), shadows, still, eye);
        let spun = render_saturn(&mut h, orientation(pole, 2.1), shadows, still, eye);
        let moved = render_saturn(&mut h, orientation(other, 0.0), shadows, still, eye);
        let turned = render_saturn(
            &mut h,
            orientation(pole, 0.0),
            shadows,
            whole_scene_turn(),
            eye,
        );
        let covariant = relative_difference(&reference, &turned);
        println!("ombres {shadows} : scène tournée d'un bloc {covariant:.3e}");
        assert!(
            covariant <= 2.0e-3,
            "ombres {shadows} : une passe lit un axe figé ({covariant})"
        );
        let same = relative_difference(&reference, &spun);
        let different = relative_difference(&reference, &moved);
        println!("ombres {shadows} : même pôle {same:.3e}, autre pôle {different:.3e}");
        assert!(
            same <= 2.0e-3,
            "ombres {shadows} : la rotation propre change l'image ({same})"
        );
        assert!(
            different >= 20.0 * same.max(1.0e-4),
            "ombres {shadows} : un autre pôle ne change pas l'image ({different} contre {same})"
        );
    }
    // Les ombres sont bien dans l'image de chaque vue (sinon le test ne prouverait rien pour elles).
    for eye in [north_eye(), south_eye()] {
        let off = render_saturn(&mut h, orientation(pole, 0.0), false, still, eye);
        let on = render_saturn(&mut h, orientation(pole, 0.0), true, still, eye);
        let changed = off
            .hdr
            .iter()
            .zip(&on.hdr)
            .filter(|(a, b)| (a[1] - b[1]).abs() > 0.02 * a[1].abs().max(b[1].abs()))
            .count();
        println!("pixels changés par les ombres : {changed}");
        assert!(changed > 500, "{changed}");
    }
}

fn earth_harness() -> Harness {
    let mut h = Harness::new(SIZE, None);
    let albedo = rgba8_with_mips(2, 1, &[150, 150, 150, 255, 150, 150, 150, 255], true).unwrap();
    h.graph
        .register_material(&h.gpu, "earth", Some(&albedo), None);
    h
}

fn render_earth(h: &mut Harness, q: DQuat, turn: DQuat) -> Rendered {
    // Rayon moyen de la Terre, forme volontairement très aplatie (c / a = 0,8) : l'effet du pôle sur l'enveloppe est visible.
    const RADIUS_M: f64 = 6_371_008.4;
    let eye = turn * (DVec3::new(0.80, 0.25, 0.55).normalize() * 3.2e7);
    let camera = pandora_render::CameraView::looking_along(pos(eye), -eye, turn * DVec3::Y, 0.6);
    let sun = turn * (DVec3::new(0.9, 0.2, 0.4).normalize() * ph::AU_M);
    let bodies = [BodyDraw {
        key: 1,
        position: pos(DVec3::ZERO),
        radius_m: RADIUS_M,
        orientation: turn * q,
        material: MaterialKey("earth".to_owned()),
        shape: BodyShape::from_pck(6_800.0e3, 5_440.0e3, RADIUS_M, RADIUS_M),
        emission: None,
        tint: None,
    }];
    h.render(&RenderFrame {
        camera,
        lights: &[pandora_render::LightSource::sun(pos(sun))],
        bodies: &bodies,
        points: &[],
        markers: &[],
        radius_scale: 1.0,
        t_tdb_s: 0.0,
        light_time: None,
    })
}

#[test]
fn the_earth_atmosphere_shell_depends_on_the_pole_only() {
    let mut h = earth_harness();
    // Pôle de la Terre le 2026-07-01 (cas 1 du § 8.1) : à 0,15 degré de +Z ; on le penche de 35 degrés pour que l'aplatissement
    // sorte de l'axe de la caméra.
    let pole = direction(0.63536, 89.85156);
    let tilted = (pole + pole.any_orthonormal_vector() * 0.7).normalize();
    let other = (tilted + tilted.any_orthonormal_vector() * 0.6).normalize();
    let still = DQuat::IDENTITY;
    let reference = render_earth(&mut h, orientation(tilted, 0.0), still);
    let turned = render_earth(&mut h, orientation(tilted, 0.0), whole_scene_turn());
    let covariant = relative_difference(&reference, &turned);
    println!("Terre : scène tournée d'un bloc {covariant:.3e}");
    assert!(
        covariant <= 2.0e-3,
        "une passe lit un axe figé ({covariant})"
    );
    let spun = render_earth(&mut h, orientation(tilted, 1.3), still);
    let moved = render_earth(&mut h, orientation(other, 0.0), still);
    let same = relative_difference(&reference, &spun);
    let different = relative_difference(&reference, &moved);
    println!("Terre : même pôle {same:.3e}, autre pôle {different:.3e}");
    assert!(same <= 2.0e-3, "la rotation propre change l'image ({same})");
    assert!(
        different >= 20.0 * same.max(1.0e-4),
        "un autre pôle ne change pas l'image ({different} contre {same})"
    );
}

fn render_eclipse(h: &mut Harness, q: DQuat, shadows: bool) -> Rendered {
    const EARTH_M: f64 = 6_371_008.4;
    const MOON_M: f64 = 1_737_400.0;
    h.graph.settings().set_shadows_enabled(shadows);
    // Terre très aplatie à l'origine, Lune derrière elle (Soleil sur +X) à un décalage entre les demi-axes polaire et équatorial de
    // l'ombre : selon le pôle, la Lune est dans l'ombre ou à côté.
    let moon = DVec3::new(-3.0e7, 5.9e6, 0.0);
    let eye = moon + DVec3::new(8.0e6, 0.0, 2.5e7);
    let camera = pandora_render::CameraView::looking_along(pos(eye), moon - eye, DVec3::Y, 0.25);
    let bodies = [
        BodyDraw {
            key: 1,
            position: pos(DVec3::ZERO),
            radius_m: EARTH_M,
            orientation: q,
            material: MaterialKey("earth".to_owned()),
            shape: BodyShape::from_pck(6_800.0e3, 5_440.0e3, EARTH_M, EARTH_M),
            emission: None,
            tint: None,
        },
        BodyDraw {
            key: 2,
            position: pos(moon),
            radius_m: MOON_M,
            orientation: DQuat::IDENTITY,
            material: MaterialKey("moon".to_owned()),
            shape: None,
            emission: None,
            tint: None,
        },
    ];
    h.render(&RenderFrame {
        camera,
        lights: &[pandora_render::LightSource::sun(pos(DVec3::X * ph::AU_M))],
        bodies: &bodies,
        points: &[],
        markers: &[],
        radius_scale: 1.0,
        t_tdb_s: 0.0,
        light_time: None,
    })
}

#[test]
fn the_ellipsoid_shadow_of_a_body_on_another_depends_on_the_pole_only() {
    let mut h = earth_harness();
    let albedo = rgba8_with_mips(2, 1, &[150, 150, 150, 255, 150, 150, 150, 255], true).unwrap();
    h.graph
        .register_material(&h.gpu, "moon", Some(&albedo), None);
    // Pôle dans le plan Soleil-Terre-caméra ou hors de lui : `pole_a` (selon +Y, la Lune est à côté de l'ombre étroite), `pole_b`
    // (selon +Z, l'ombre est large dans la direction du décalage).
    let pole_a = DVec3::Y;
    let pole_b = DVec3::Z;
    let reference = render_eclipse(&mut h, orientation(pole_a, 0.0), true);
    let spun = render_eclipse(&mut h, orientation(pole_a, 0.9), true);
    let moved = render_eclipse(&mut h, orientation(pole_b, 0.0), true);
    let unlit = render_eclipse(&mut h, orientation(pole_a, 0.0), false);
    let same = relative_difference(&reference, &spun);
    let different = relative_difference(&reference, &moved);
    println!(
        "éclipse : même pôle {same:.3e}, autre pôle {different:.3e}, sans ombres {:.3e}",
        relative_difference(&reference, &unlit)
    );
    assert!(
        relative_difference(&reference, &unlit) > 5.0e-2,
        "l'ombre est dans l'image"
    );
    assert!(same <= 2.0e-3, "la rotation propre change l'image ({same})");
    assert!(
        different >= 20.0 * same.max(1.0e-4),
        "un autre pôle ne change pas l'ombre ({different} contre {same})"
    );
}
