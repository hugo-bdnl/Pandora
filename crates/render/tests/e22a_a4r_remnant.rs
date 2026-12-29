//! Lot A4r d'E2.2a (CA-244), sur le graphe complet hors écran (adaptateur réel) : trou noir en disque noir à sa taille,
//! étoile à neutrons à son rayon et à son éclat (EVA § 1.8), scène sans Soleil sombre et finie.
//! Les corps et les sources sont ceux que le pont de l'application donne (`app/tests/e22a_a4r_remnant.rs`).
//! `PANDORA_A4R_SHOTS` (facultatif) : dossier où écrire les images.

#![allow(clippy::disallowed_methods)]

mod support;

use glam::{DQuat, DVec3};
use pandora_coords::{CameraView, UniversePos};
use pandora_render::frame::{BodyDraw, MarkerDraw, MaterialKey, RenderFrame};
use pandora_render::light::{Emission, rho_v};
use pandora_render::photometry as ph;
use pandora_render::{LightSource, Tint};
use support::scene::{catalogue_stars, sgr_a_direction};
use support::{Harness, Rendered, camera, pos, saturn_shape};

const SIZE: [u32; 2] = [960, 540];
const FOV_Y: f64 = 0.5;
/// Trou noir de 5,923 M☉ et étoile à neutrons de 1,314 M☉ (EVA § 1.3 et § 1.8).
const HOLE_RADIUS_M: f64 = 17_492.3;
const NEUTRON_RADIUS_M: f64 = 12_450.0;
const NEUTRON_TEMPERATURE_K: f64 = 1_698_156.0;
const EARTH_RADIUS_M: f64 = 6_371_008.4;
const MOON_RADIUS_M: f64 = 1_737_400.0;
const SATURN_RADIUS_M: f64 = 58_232_000.0;

fn assets() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

fn body(key: u64, material: &str, radius_m: f64, at: DVec3) -> BodyDraw {
    BodyDraw {
        key,
        position: pos(at),
        radius_m,
        orientation: DQuat::IDENTITY,
        material: MaterialKey(material.to_owned()),
        shape: None,
        emission: None,
        tint: None,
    }
}

fn black_hole(at: DVec3) -> BodyDraw {
    BodyDraw {
        tint: Some(Tint::black_hole()),
        ..body(10, "black_hole", HOLE_RADIUS_M, at)
    }
}

fn neutron_star(at: DVec3) -> (BodyDraw, LightSource) {
    let emission = Emission::star(NEUTRON_TEMPERATURE_K);
    let draw = BodyDraw {
        emission: Some(emission),
        ..body(11, "neutron_star", NEUTRON_RADIUS_M, at)
    };
    let light = LightSource::new(11, pos(at), NEUTRON_RADIUS_M, &emission);
    (draw, light)
}

struct Scene<'a> {
    camera: CameraView,
    bodies: &'a [BodyDraw],
    lights: &'a [LightSource],
    markers: &'a [MarkerDraw],
}

fn render(h: &mut Harness, scene: &Scene<'_>) -> Rendered {
    let frame = RenderFrame {
        camera: scene.camera,
        lights: scene.lights,
        bodies: scene.bodies,
        points: &[],
        markers: scene.markers,
        radius_scale: 1.0,
        t_tdb_s: 0.0,
        light_time: None,
    };
    h.start_at_frame(0);
    let _ = h.render(&frame);
    h.render(&frame)
}

fn harness_with_sky() -> Harness {
    let mut h = Harness::new(SIZE, Some(&assets()));
    h.graph
        .set_stars(&h.gpu, UniversePos::ORIGIN, &catalogue_stars());
    h
}

fn luma(p: [f32; 4]) -> f64 {
    f64::from(0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2])
}

fn assert_finite(image: &Rendered, what: &str) {
    assert!(
        image.hdr.iter().all(|p| p.iter().all(|c| c.is_finite())),
        "{what} : valeur non finie"
    );
}

/// Rayon à l'écran (px) d'une sphère de rayon `radius_m` vue à `distance_m` de son centre.
fn disc_radius_px(radius_m: f64, distance_m: f64) -> f64 {
    let angle = (radius_m / distance_m).asin();
    angle.tan() / (FOV_Y * 0.5).tan() * f64::from(SIZE[1]) * 0.5
}

/// Longueur (px) de la suite de pixels qui vérifient `inside` autour du centre, en ligne puis en colonne.
fn run_through_centre(image: &Rendered, inside: impl Fn([f32; 4]) -> bool) -> [u32; 2] {
    let (cx, cy) = (SIZE[0] / 2, SIZE[1] / 2);
    let length = |at: &dyn Fn(u32) -> [f32; 4], centre: u32, size: u32| {
        let before = (0..centre).rev().take_while(|&i| inside(at(i))).count();
        let after = (centre..size).take_while(|&i| inside(at(i))).count();
        (before + after) as u32
    };
    [
        length(&|x| image.hdr_at(x, cy), cx, SIZE[0]),
        length(&|y| image.hdr_at(cx, y), cy, SIZE[1]),
    ]
}

/// Pixels de luminance non nulle à moins de `radius_px` du centre.
fn lit_within(image: &Rendered, radius_px: f64) -> usize {
    let mut count = 0;
    for y in 0..SIZE[1] {
        for x in 0..SIZE[0] {
            let dx = f64::from(x) + 0.5 - f64::from(SIZE[0]) * 0.5;
            let dy = f64::from(y) + 0.5 - f64::from(SIZE[1]) * 0.5;
            if dx.hypot(dy) < radius_px && luma(image.hdr_at(x, y)) > 0.0 {
                count += 1;
            }
        }
    }
    count
}

fn save(name: &str, image: &Rendered) {
    let Some(dir) = std::env::var_os("PANDORA_A4R_SHOTS").map(std::path::PathBuf::from) else {
        return;
    };
    std::fs::create_dir_all(&dir).expect("dossier");
    let file = std::fs::File::create(dir.join(format!("{name}.png"))).expect("fichier");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), image.size[0], image.size[1]);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .expect("en-tête")
        .write_image_data(&image.rgba)
        .expect("pixels");
}

/// Caméra à `distance_m` de l'origine, regardant vers le centre galactique à travers elle.
fn towards_the_galactic_centre(distance_m: f64) -> CameraView {
    camera(-sgr_a_direction() * distance_m, DVec3::ZERO, FOV_Y)
}

#[test]
fn a_black_hole_is_a_black_disc_of_the_model_diameter_that_hides_the_sky() {
    let mut h = harness_with_sky();
    let distance = 8.0 * HOLE_RADIUS_M;
    let view = towards_the_galactic_centre(distance);
    let radius_px = disc_radius_px(HOLE_RADIUS_M, distance);
    let sky = render(
        &mut h,
        &Scene {
            camera: view,
            bodies: &[],
            lights: &[],
            markers: &[],
        },
    );
    let holes = [black_hole(DVec3::ZERO)];
    let image = render(
        &mut h,
        &Scene {
            camera: view,
            bodies: &holes,
            lights: &[],
            markers: &[],
        },
    );
    save("trou_noir_ciel", &image);
    assert_finite(&image, "trou noir");
    let behind = lit_within(&sky, radius_px - 1.0);
    assert!(behind > 0, "le ciel nu a des étoiles derrière le disque");
    assert_eq!(lit_within(&image, radius_px - 1.0), 0, "cachées : {behind}");

    // Étoile résolue derrière, qui l'éclaire aussi : disque exactement noir, au diamètre du modèle.
    let far = sgr_a_direction() * ph::AU_M;
    let emission = Emission::sun();
    let star_radius = ph::AU_M * (2.5 * radius_px / 270.0 * (FOV_Y * 0.5).tan());
    let star = BodyDraw {
        emission: Some(emission),
        ..body(12, "star", star_radius, far)
    };
    let lights = [LightSource::new(12, pos(far), star_radius, &emission)];
    let bodies = [black_hole(DVec3::ZERO), star];
    let image = render(
        &mut h,
        &Scene {
            camera: view,
            bodies: &bodies,
            lights: &lights,
            markers: &[],
        },
    );
    save("trou_noir_devant_une_etoile", &image);
    assert_finite(&image, "trou noir devant une étoile");
    for length in run_through_centre(&image, |p| luma(p) == 0.0) {
        println!(
            "CA-244 trou noir : diamètre {length} px, modèle {:.2} px",
            2.0 * radius_px
        );
        assert!((f64::from(length) - 2.0 * radius_px).abs() <= 1.0);
    }
}

#[test]
fn a_neutron_star_has_its_radius_close_up_and_its_flux_from_afar() {
    let mut h = harness_with_sky();
    let distance = 8.0 * NEUTRON_RADIUS_M;
    let (draw, light) = neutron_star(DVec3::ZERO);
    let (bodies, lights) = ([draw], [light]);
    let image = render(
        &mut h,
        &Scene {
            camera: towards_the_galactic_centre(distance),
            bodies: &bodies,
            lights: &lights,
            markers: &[],
        },
    );
    save("etoile_a_neutrons_pres", &image);
    assert_finite(&image, "étoile à neutrons");
    // Le bord du disque est à plus de la moitié de la luminance du centre (assombrissement : 0,29) ; les étoiles non.
    let centre = luma(image.hdr_at(SIZE[0] / 2, SIZE[1] / 2));
    let radius_px = disc_radius_px(NEUTRON_RADIUS_M, distance);
    for length in run_through_centre(&image, |p| luma(p) > 0.1 * centre) {
        println!(
            "CA-244 étoile à neutrons : diamètre {length} px, modèle {:.2} px",
            2.0 * radius_px
        );
        assert!((f64::from(length) - 2.0 * radius_px).abs() <= 1.0);
    }
    let [r, _, b, _] = image.hdr_at(SIZE[0] / 2, SIZE[1] / 2);
    assert!(b > r, "blanc bleuté");

    // De loin, sous le pixel : une source ponctuelle dont le flux est E☉(d) rho_V (R / R☉)², et le marqueur EF-11.
    let mut dark = Harness::new(SIZE, None);
    let distance = 1.0e9;
    let view = camera(DVec3::new(0.0, 0.0, distance), DVec3::ZERO, FOV_Y);
    let image = render(
        &mut dark,
        &Scene {
            camera: view,
            bodies: &bodies,
            lights: &lights,
            markers: &[],
        },
    );
    assert_finite(&image, "étoile à neutrons lointaine");
    let radius = NEUTRON_RADIUS_M / ph::SUN_RADIUS_M;
    let expected =
        ph::sun_illuminance_lux(distance) * rho_v(NEUTRON_TEMPERATURE_K) * radius * radius;
    let measured = image.integrated_illuminance_lux(FOV_Y);
    println!("CA-244 flux à 1e9 m : {measured:.5e} lx, attendu {expected:.5e} lx");
    assert!((measured / expected - 1.0).abs() < 0.05);
    let markers = [MarkerDraw {
        position: pos(DVec3::ZERO),
        label_px: None,
        selected: false,
    }];
    let image = render(
        &mut h,
        &Scene {
            camera: towards_the_galactic_centre(distance),
            bodies: &bodies,
            lights: &lights,
            markers: &markers,
        },
    );
    save("etoile_a_neutrons_loin", &image);
    assert_finite(&image, "étoile à neutrons avec marqueur");
}

/// Terre, Lune et Saturne avec ses anneaux, côte à côte, à 1 au de `sun_at`.
fn planets() -> [BodyDraw; 3] {
    let saturn = DVec3::new(1.6e8, 0.0, -3.0e8);
    [
        body(1, "earth", EARTH_RADIUS_M, DVec3::ZERO),
        body(2, "moon", MOON_RADIUS_M, DVec3::new(-9.0e6, 3.0e6, 2.0e6)),
        BodyDraw {
            shape: saturn_shape(SATURN_RADIUS_M),
            orientation: DQuat::from_rotation_x(0.45),
            ..body(3, "saturn", SATURN_RADIUS_M, saturn)
        },
    ]
}

#[test]
fn without_the_sun_the_planets_are_dark_finite_and_nothing_replaces_it() {
    let mut h = harness_with_sky();
    let view = camera(DVec3::new(0.0, 4.0e6, 3.2e7), DVec3::ZERO, FOV_Y);
    let sun = [LightSource::sun(pos(DVec3::new(0.8, 0.2, 0.55)
        .normalize()
        * ph::AU_M))];
    let bodies = planets();
    let before = render(
        &mut h,
        &Scene {
            camera: view,
            bodies: &bodies,
            lights: &sun,
            markers: &[],
        },
    );
    save("terre_avant_destruction_du_soleil", &before);
    let after = render(
        &mut h,
        &Scene {
            camera: view,
            bodies: &bodies,
            lights: &[],
            markers: &[],
        },
    );
    save("terre_apres_destruction_du_soleil", &after);
    assert_finite(&before, "avant");
    assert_finite(&after, "après");
    // Restent les lumières des villes (données, pas le Soleil) : rien n'est plus brillant qu'elles hors des étoiles.
    let cities = ph::NIGHT_LIGHTS_MAX_CD_M2 * ph::HDR_PRE_EXPOSURE;
    let sky = render(
        &mut h,
        &Scene {
            camera: view,
            bodies: &[],
            lights: &[],
            markers: &[],
        },
    );
    for (i, (p, s)) in after.hdr.iter().zip(&sky.hdr).enumerate() {
        assert!(
            luma(*p) <= luma(*s).max(cities * 1.001),
            "pixel {i} : {p:?} (ciel {s:?})"
        );
    }
    let centre = (SIZE[0] / 2, SIZE[1] / 2);
    assert!(luma(before.hdr_at(centre.0, centre.1)) > 1000.0 * cities);
    // Exposition à la sensibilité maximale : les étoiles du ciel restent visibles.
    let visible = after
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[0].max(p[1]).max(p[2]) > 40)
        .count();
    println!("sans Soleil : {visible} pixels visibles (étoiles et villes)");
    assert!(visible > 100);

    // Sous une étoile à neutrons à 1 au : très sombre, teintée, finie (ombres et anneaux compris).
    let (_, mut light) = neutron_star(DVec3::ZERO);
    light.position = sun[0].position;
    let under = render(
        &mut h,
        &Scene {
            camera: view,
            bodies: &bodies,
            lights: &[light],
            markers: &[],
        },
    );
    save("terre_sous_une_etoile_a_neutrons", &under);
    assert_finite(&under, "sous l'étoile à neutrons");
    let ratio = luma(under.hdr_at(centre.0, centre.1)) / luma(before.hdr_at(centre.0, centre.1));
    println!("Terre sous l'étoile à neutrons / sous le Soleil : {ratio:.3e}");
    assert!(ratio > 0.0 && ratio < 1.0e-4);
}
