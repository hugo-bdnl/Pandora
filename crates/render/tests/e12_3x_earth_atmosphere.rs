//! Correctif 3x d'E1.2 : l'atmosphère de la Terre suit l'ellipsoïde dessiné (lot 2c). Avant le correctif, la coquille restait une sphère
//! de 6 371 km : au pôle la surface est 14 km sous sa base (`h = r - ground_radius < 0`, la densité Mie `exp(-h / 1,2 km)` explose, un
//! voile opaque couvre la calotte) ; à l'équateur la base est 7 km sous la surface (il manque de l'air).
//!
//! Méthode : la Terre aplatie (`BodyShape` de pck00011, `BODY399_RADII`, mêmes constantes que `e12_2c_planet_shape.rs`) est comparée à une
//! sphère rendue dans les mêmes conditions. La dilatation affine qui ramène l'ellipsoïde à la sphère de la coquille change les altitudes
//! de moins de 0,4 % (|c / a - 1| = 0,34 % pour la Terre, les facteurs valent 0,9989 à l'équateur et 1,0022 au pôle) : une grandeur
//! intégrée dans l'atmosphère ne peut changer, à rayon local égal, que de l'ordre de 0,4 % x (h / H) sur la hauteur utile, soit moins de
//! 2 % pour le sol (au plus quelques hauteurs d'échelle) et moins de 3 % pour le halo du limbe (altitude tangente de 5 km avec la hauteur
//! d'échelle de Mie de 1,2 km : 0,4 % x 5 / 1,2 = 1,7 %). Ces seuils viennent de cet argument, pas du résultat.
//!
//! - disque entier : au centre, la Terre aplatie est comparée à la sphère de rayon moyen (même sol, même éclairement, à 0,19 degré de normale
//!   près), pôle vers la caméra, pôle vertical et pôle quelconque ;
//! - limbe : sphère « équivalente » de même silhouette (rayon `D sin(theta)`, `theta` = demi-angle de la tangente de l'ellipsoïde), halo
//!   sommé hors de la silhouette ; limbe polaire (pôle vertical), limbe équatorial (vu de côté et vu du pôle) ;
//! - caméra dans l'atmosphère, à 5 km au-dessus du pôle, contre la sphère de rayon polaire.
//!
//! `PANDORA_E12_3X_OUT=<dossier> PANDORA_E12_3X_TAG=<avant|apres>` écrit en plus les captures avec la vraie texture (assets absents : le
//! test échoue si `PANDORA_REQUIRE_TEXTURES` est défini, sinon il est ignoré).

#![allow(clippy::disallowed_methods)]

mod support;

use glam::{DQuat, DVec3};
use pandora_coords::CameraView;
use pandora_render::frame::{BodyDraw, MaterialKey, RenderFrame};
use pandora_render::photometry as ph;
use pandora_render::planet::texture::rgba8_with_mips;
use pandora_render::shape::BodyShape;
use support::{Harness, Rendered, pos};

const SIZE: [u32; 2] = [512, 512];
/// pck00011 `BODY399_RADII` (équatorial, polaire, m) et rayon moyen des données (`bodies.json`, UAI).
const A_M: f64 = 6_378_136.6;
const C_M: f64 = 6_356_751.9;
const MEAN_M: f64 = 6_371_008.4;
const DISTANCE_M: f64 = 2.6e7;
const SUN_DIR: DVec3 = DVec3::new(0.4, 0.3, 1.0);
/// Demi-largeur (px) du carré central et du ruban de limbe.
const PATCH_HALF_PX: u32 = 32;
const STRIP_HALF_PX: u32 = 100;
/// Seuils (voir l'en-tête) : altitudes changées de moins de 0,4 %.
const DISC_TOLERANCE: f64 = 0.02;
const LIMB_TOLERANCE: f64 = 0.03;

fn harness() -> Harness {
    let mut h = Harness::new(SIZE, None);
    let albedo = rgba8_with_mips(2, 1, &[150, 150, 150, 255, 150, 150, 150, 255], true).unwrap();
    h.graph
        .register_material(&h.gpu, "earth", Some(&albedo), None);
    h
}

fn earth(radius_m: f64, shaped: bool, orientation: DQuat) -> BodyDraw {
    BodyDraw {
        key: 1,
        position: pos(DVec3::ZERO),
        radius_m,
        orientation,
        material: MaterialKey("earth".to_owned()),
        shape: if shaped {
            BodyShape::from_pck(A_M, C_M, MEAN_M, radius_m)
        } else {
            None
        },
        emission: None,
        tint: None,
    }
}

fn render(h: &mut Harness, body: BodyDraw, cam: CameraView) -> Rendered {
    render_scaled(h, body, cam, 1.0)
}

/// Comme `render`, au facteur d'affichage `radius_scale` (EF-12).
fn render_scaled(h: &mut Harness, body: BodyDraw, cam: CameraView, radius_scale: f64) -> Rendered {
    let bodies = [body];
    h.render(&RenderFrame {
        camera: cam,
        lights: &[pandora_render::LightSource::sun(pos(
            SUN_DIR.normalize() * ph::AU_M
        ))],
        bodies: &bodies,
        points: &[],
        markers: &[],
        radius_scale,
        t_tdb_s: 0.0,
        light_time: None,
    })
}

/// Somme de la luminance HDR (par canal) sur les pixels `x0..x1`, `y0..y1`.
fn sum(image: &Rendered, x: std::ops::Range<u32>, y: std::ops::Range<u32>) -> [f64; 3] {
    let mut total = [0.0; 3];
    for j in y {
        for i in x.clone() {
            let p = image.hdr_at(i, j);
            for (t, c) in total.iter_mut().zip(p) {
                *t += f64::from(c);
            }
        }
    }
    total
}

fn max_relative_difference(a: [f64; 3], b: [f64; 3]) -> f64 {
    // Une valeur non finie (NaN d'un voile qui diverge) est un écart infini : `f64::max` ignorerait le NaN.
    if a.iter().chain(&b).any(|v| !v.is_finite()) {
        return f64::INFINITY;
    }
    (0..3)
        .map(|c| (a[c] - b[c]).abs() / b[c].abs().max(1e-12))
        .fold(0.0, f64::max)
}

/// Pôle (+Y du repère du corps) vers `pole`.
fn pole_to(pole: DVec3) -> DQuat {
    DQuat::from_rotation_arc(DVec3::Y, pole.normalize())
}

/// Carré central du disque : Terre aplatie contre sphère de même rayon `radius_m`, caméra sur `direction` à la distance qui garde le
/// cadrage (`DISTANCE_M x radius_scale x radius_m / MEAN_M`), affichage agrandi de `radius_scale`.
fn disc_difference_at(
    h: &mut Harness,
    orientation: DQuat,
    direction: DVec3,
    radius_m: f64,
    radius_scale: f64,
) -> ([f64; 3], [f64; 3]) {
    let eye = direction.normalize() * DISTANCE_M * radius_scale * radius_m / MEAN_M;
    let cam = CameraView::looking_along(pos(eye), -eye, DVec3::Y, 0.6);
    let [w, hh] = SIZE;
    let area = (w / 2 - PATCH_HALF_PX)..(w / 2 + PATCH_HALF_PX);
    let rows = (hh / 2 - PATCH_HALF_PX)..(hh / 2 + PATCH_HALF_PX);
    let mut patch = |shaped: bool| {
        let body = earth(radius_m, shaped, orientation);
        sum(
            &render_scaled(h, body, cam, radius_scale),
            area.clone(),
            rows.clone(),
        )
    };
    let shaped = patch(true);
    let sphere = patch(false);
    (shaped, sphere)
}

fn disc_difference(h: &mut Harness, orientation: DQuat, direction: DVec3) -> ([f64; 3], [f64; 3]) {
    disc_difference_at(h, orientation, direction, MEAN_M, 1.0)
}

fn check_disc(name: &str, orientation: DQuat, direction: DVec3) {
    let mut h = harness();
    let (shaped, sphere) = disc_difference(&mut h, orientation, direction);
    let d = max_relative_difference(shaped, sphere);
    println!("{name} : aplatie {shaped:.3?}, sphère {sphere:.3?}, écart relatif max {d:.4}");
    assert!(
        sphere.iter().all(|&s| s > 0.0),
        "{name} : image de référence vide"
    );
    assert!(
        d <= DISC_TOLERANCE,
        "{name} : le centre du disque diffère de {d:.4} (seuil {DISC_TOLERANCE})"
    );
}

#[test]
fn the_pole_facing_the_camera_is_not_veiled() {
    check_disc("pôle vers la caméra", pole_to(DVec3::Z), DVec3::Z);
}

#[test]
fn the_south_pole_facing_the_camera_is_not_veiled() {
    check_disc("pôle sud vers la caméra", pole_to(-DVec3::Z), DVec3::Z);
}

#[test]
fn the_equator_facing_the_camera_has_all_its_air() {
    check_disc("équateur vers la caméra", DQuat::IDENTITY, DVec3::Z);
}

#[test]
fn an_arbitrary_pole_orientation_keeps_the_atmosphere_on_the_ellipsoid() {
    check_disc(
        "pôle quelconque",
        DQuat::from_axis_angle(DVec3::new(1.0, 2.0, 3.0).normalize(), 1.1),
        DVec3::new(0.3, 0.2, 1.0),
    );
}

#[test]
fn the_enlarged_display_mode_keeps_the_atmosphere_on_the_ellipsoid() {
    // EF-12 : x20, caméra reculée d'autant ; la coquille suit le rayon dessiné (`shell_scale`) et le demi-axe équatorial agrandi.
    for (name, orientation) in [
        ("agrandi x20, pôle vers la caméra", pole_to(DVec3::Z)),
        ("agrandi x20, équateur vers la caméra", DQuat::IDENTITY),
    ] {
        let mut h = harness();
        let (shaped, sphere) = disc_difference_at(&mut h, orientation, DVec3::Z, MEAN_M, 20.0);
        let d = max_relative_difference(shaped, sphere);
        println!("{name} : aplatie {shaped:.3?}, sphère {sphere:.3?}, écart relatif max {d:.4}");
        assert!(sphere.iter().all(|&s| s > 0.0), "{name} : référence vide");
        assert!(d <= DISC_TOLERANCE, "{name} : écart {d:.4}");
    }
}

#[test]
fn a_modified_radius_keeps_the_atmosphere_on_the_ellipsoid() {
    // Masse réduite : rayon 0,9 fois le rayon moyen, forme de pck00011 à l'échelle k = 0,9 (`BodyShape::from_pck`).
    for (name, orientation) in [
        ("rayon x0,9, pôle vers la caméra", pole_to(DVec3::Z)),
        ("rayon x0,9, équateur vers la caméra", DQuat::IDENTITY),
    ] {
        let mut h = harness();
        let (shaped, sphere) = disc_difference_at(&mut h, orientation, DVec3::Z, 0.9 * MEAN_M, 1.0);
        let d = max_relative_difference(shaped, sphere);
        println!("{name} : aplatie {shaped:.3?}, sphère {sphere:.3?}, écart relatif max {d:.4}");
        assert!(sphere.iter().all(|&s| s > 0.0), "{name} : référence vide");
        assert!(d <= DISC_TOLERANCE, "{name} : écart {d:.4}");
    }
}

/// Halo du limbe : `up` = direction sortante du limbe (haut de l'image), `s_up` demi-axe de l'ellipsoïde vu dans l'image selon `up`,
/// `s_along` demi-axe selon l'axe de visée (caméra sur +Z, distance `DISTANCE_M`). Demi-angle exact de la tangente
/// `tan(theta) = s_up / sqrt(D² - s_along²)` ; sphère équivalente de rayon `D sin(theta)`. Retourne le halo sommé (rangées au moins
/// 2 px au-dessus de la silhouette) de l'ellipsoïde et de la sphère.
fn limb_halo(orientation: DQuat, up: DVec3, s_up: f64, s_along: f64) -> ([f64; 3], [f64; 3]) {
    const FOV: f64 = 0.06;
    let theta = (s_up / (DISTANCE_M * DISTANCE_M - s_along * s_along).sqrt()).atan();
    let rho = DISTANCE_M * theta.sin();
    let eye = DVec3::new(0.0, 0.0, DISTANCE_M);
    let target = up * rho;
    let psi = (rho / DISTANCE_M).atan();
    let cam = CameraView::looking_along(pos(eye), target - eye, up, FOV);
    // Rangée de la silhouette : ndc = tan(theta - psi) / tan(fov / 2), pixel y = (1 - ndc) h / 2 - 0.5.
    let ndc = (theta - psi).tan() / (FOV * 0.5).tan();
    let row = (1.0 - ndc) * f64::from(SIZE[1]) * 0.5 - 0.5;
    let last = (row - 2.0).floor() as u32;
    assert!(last > 40, "silhouette hors cadre : rangée {row}");
    let mut h = harness();
    let columns = (SIZE[0] / 2 - STRIP_HALF_PX)..(SIZE[0] / 2 + STRIP_HALF_PX);
    let shaped = sum(
        &render(&mut h, earth(MEAN_M, true, orientation), cam),
        columns.clone(),
        0..last,
    );
    let sphere = sum(
        &render(&mut h, earth(rho, false, orientation), cam),
        columns,
        0..last,
    );
    (shaped, sphere)
}

fn check_limb(name: &str, orientation: DQuat, up: DVec3, s_up: f64, s_along: f64) {
    let (shaped, sphere) = limb_halo(orientation, up, s_up, s_along);
    let d = max_relative_difference(shaped, sphere);
    println!(
        "{name} : halo aplatie {shaped:.3?}, sphère équivalente {sphere:.3?}, écart relatif max {d:.4}"
    );
    assert!(
        sphere.iter().all(|&s| s > 1.0),
        "{name} : halo de référence trop faible : {sphere:?}"
    );
    assert!(
        d <= LIMB_TOLERANCE,
        "{name} : le halo du limbe diffère de {d:.4} (seuil {LIMB_TOLERANCE})"
    );
}

#[test]
fn the_polar_limb_halo_matches_the_equivalent_sphere() {
    // Pôle vertical (+Y), caméra sur +Z dans le plan équatorial : limbe du haut = pôle, demi-axes c (haut) et a (visée).
    check_limb("limbe polaire", DQuat::IDENTITY, DVec3::Y, C_M, A_M);
}

#[test]
fn the_equatorial_limb_halo_matches_the_equivalent_sphere() {
    // Pôle vertical, limbe de côté (+X) : demi-axes a et a.
    check_limb(
        "limbe équatorial (de côté)",
        DQuat::IDENTITY,
        DVec3::X,
        A_M,
        A_M,
    );
}

#[test]
fn the_equatorial_limb_halo_seen_from_the_pole_matches_the_equivalent_sphere() {
    // Pôle vers la caméra : limbe de côté (+X) = équateur, demi-axes a (image) et c (visée).
    check_limb(
        "limbe équatorial (vu du pôle)",
        pole_to(DVec3::Z),
        DVec3::X,
        A_M,
        C_M,
    );
}

#[test]
fn a_camera_inside_the_atmosphere_at_the_pole_sees_the_same_sky_as_on_the_polar_sphere() {
    // Pôle vers +Z, caméra à 5 km au-dessus du pôle, regard vers l'horizon (légèrement sous) : le rayon local est c, la sphère de
    // comparaison a le rayon polaire.
    let orientation = pole_to(DVec3::Z);
    let eye = DVec3::new(0.0, 0.0, C_M + 5_000.0);
    let cam = CameraView::looking_along(pos(eye), DVec3::new(1.0, 0.0, -0.08), DVec3::Z, 1.0);
    let mut h = harness();
    let all = (0, SIZE[0]);
    let total = |image: &Rendered| sum(image, all.0..all.1, all.0..all.1);
    let shaped = total(&render(&mut h, earth(MEAN_M, true, orientation), cam));
    let sphere = total(&render(&mut h, earth(C_M, false, orientation), cam));
    let d = max_relative_difference(shaped, sphere);
    println!(
        "caméra dans l'atmosphère : aplatie {shaped:.3?}, sphère {sphere:.3?}, écart relatif max {d:.4}"
    );
    assert!(sphere.iter().all(|&s| s > 1.0), "référence vide");
    assert!(d <= LIMB_TOLERANCE, "écart {d:.4} (seuil {LIMB_TOLERANCE})");
}

/// Captures avec la vraie texture : pôle sud vers la caméra (défaut de la capture d'origine) et équateur.
#[test]
fn captures_with_the_real_texture() {
    let Some(out) = std::env::var_os("PANDORA_E12_3X_OUT").map(std::path::PathBuf::from) else {
        return;
    };
    let tag = std::env::var("PANDORA_E12_3X_TAG").unwrap_or_else(|_| "capture".to_owned());
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    if !assets.join("textures/earth.ktx2").exists() {
        assert!(
            std::env::var_os("PANDORA_REQUIRE_TEXTURES").is_none(),
            "assets/textures/earth.ktx2 absent"
        );
        return;
    }
    let mut h = Harness::new([1024, 1024], Some(&assets));
    std::fs::create_dir_all(&out).expect("dossier");
    // Pôle sud vers la caméra : +Y du corps = -Z monde... la caméra voit le pôle sud quand -Y du corps pointe vers elle.
    for (name, orientation, eye) in [
        (
            "pole-sud",
            DQuat::IDENTITY,
            DVec3::new(0.0, -DISTANCE_M, 0.0),
        ),
        (
            "equateur",
            DQuat::IDENTITY,
            DVec3::new(0.0, 0.0, DISTANCE_M),
        ),
    ] {
        let up = if name == "pole-sud" {
            DVec3::Z
        } else {
            DVec3::Y
        };
        let cam = CameraView::looking_along(pos(eye), -eye, up, 0.6);
        let sun = pos(((eye.normalize() + DVec3::new(0.35, 0.0, 0.0)).normalize()) * ph::AU_M);
        let bodies = [earth(MEAN_M, true, orientation)];
        let image = h.render(&RenderFrame {
            camera: cam,
            lights: &[pandora_render::LightSource::sun(sun)],
            bodies: &bodies,
            points: &[],
            markers: &[],
            radius_scale: 1.0,
            t_tdb_s: 0.0,
            light_time: None,
        });
        let file = std::fs::File::create(out.join(format!("{tag}-{name}.png"))).expect("fichier");
        let mut enc = png::Encoder::new(std::io::BufWriter::new(file), 1024, 1024);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header()
            .expect("en-tête")
            .write_image_data(&image.rgba)
            .expect("pixels");
    }
}

/// Coût GPU de la passe `atmosphere` (médiane, ms), Terre aplatie, 1080p : limbe à 400 km (capture 1 de CA-60, le cas le plus coûteux
/// de l'atmosphère) et disque entier vu du pôle à 2,6e7 m. `PANDORA_E12_3X_COST_S` : secondes par scène (défaut 6).
/// `cargo nextest run -p pandora-render --locked --release --run-ignored only --no-capture e12_3x_cost`
#[test]
#[ignore = "mesure de performance (GPU exclusif)"]
fn e12_3x_cost() {
    use pandora_render::frame_graph::PASS_NAMES;
    use std::collections::HashMap;
    let seconds: f64 = std::env::var("PANDORA_E12_3X_COST_S")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(6.0);
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let index = PASS_NAMES
        .iter()
        .position(|n| *n == "atmosphere")
        .expect("passe atmosphere");
    let r = support::scene::reference();
    let shaped = BodyShape::from_pck(A_M, C_M, MEAN_M, r.bodies[1].radius_m);
    let mut bodies = r.bodies.to_vec();
    bodies[1].shape = shaped;
    let limb = &r.shots[0];
    let pole_eye = r.earth + DVec3::new(0.0, 0.0, DISTANCE_M);
    let pole_orientation = pole_to(DVec3::Z);
    let mut pole_bodies = bodies.clone();
    pole_bodies[1].orientation = pole_orientation;
    let scenes = [
        (
            "limbe 400 km",
            &bodies,
            CameraView::looking_along(
                pos(limb.camera),
                limb.target - limb.camera,
                limb.up,
                support::scene::FOV,
            ),
        ),
        (
            "disque, pôle vers la caméra",
            &pole_bodies,
            CameraView::looking_along(pos(pole_eye), r.earth - pole_eye, DVec3::Y, 0.6),
        ),
    ];
    let mut h = Harness::new(support::scene::SIZE, Some(&assets));
    for (name, bodies, cam) in scenes {
        let mut samples: HashMap<u64, f64> = HashMap::new();
        let started = std::time::Instant::now();
        while started.elapsed().as_secs_f64() < seconds {
            let t = started.elapsed().as_secs_f64();
            let frame = RenderFrame {
                camera: cam,
                lights: &[pandora_render::LightSource::sun(pos(r.sun))],
                bodies,
                points: &[],
                markers: &[],
                radius_scale: 1.0,
                t_tdb_s: 0.0,
                light_time: None,
            };
            for s in h.submit_only(&frame, t).gpu_samples {
                samples.insert(s.frame, s.pass_ms[index]);
            }
        }
        for s in h.graph.drain_gpu_samples(&h.gpu) {
            samples.insert(s.frame, s.pass_ms[index]);
        }
        let mut v: Vec<f64> = samples.values().copied().collect();
        v.sort_by(f64::total_cmp);
        let at = |p: f64| v[((v.len() - 1) as f64 * p).round() as usize];
        println!(
            "atmosphère GPU, {name} : médiane {:.4} ms, p5 {:.4}, p95 {:.4} ({} images)",
            at(0.5),
            at(0.05),
            at(0.95),
            v.len()
        );
    }
}
