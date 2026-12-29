//! Lot A3r d'E2.2a (CA-236, D186) : l'aspect d'un amas de débris, sur le graphe complet hors écran (adaptateur réel).
//! Gris neutre et mat, sphère, ni carte, ni anneaux, ni atmosphère, ni surface générée ; éclairé et ombré comme tout
//! corps. `PANDORA_A3R_SHOTS` (facultatif) : dossier où écrire les images.

#![allow(clippy::disallowed_methods)]

mod support;

use glam::{DQuat, DVec3};
use pandora_coords::CameraView;
use pandora_render::frame::{BodyDraw, MaterialKey, RenderFrame};
use pandora_render::photometry as ph;
use pandora_render::planet::surface::SurfaceImage;
use pandora_render::{DEBRIS_CLUSTER_GREY_REFLECTANCE, LightSource, Tint, TintClass};
use support::{Harness, Rendered, camera, pos, saturn_shape};

const SATURN_RADIUS_M: f64 = 58_232_000.0;
const EARTH_RADIUS_M: f64 = 6_371_008.4;
const MOON_RADIUS_M: f64 = 1_737_400.0;
const SIZE: [u32; 2] = [960, 540];
const FOV_Y: f64 = 0.5;

fn assets() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

fn textured(material: &str, radius_m: f64) -> BodyDraw {
    BodyDraw {
        key: 1,
        position: pos(DVec3::ZERO),
        radius_m,
        orientation: DQuat::IDENTITY,
        material: MaterialKey(material.to_owned()),
        shape: None,
        emission: None,
        tint: None,
    }
}

/// Ce que le pont de l'application donne pour un amas (`app/tests/e22_a3r_debris.rs`).
fn cluster(radius_m: f64) -> BodyDraw {
    BodyDraw {
        tint: Some(Tint::debris_cluster()),
        ..textured("debris_cluster", radius_m)
    }
}

/// Caméra à `distance` rayons, vers le centre, à `azimuth` de l'axe +Z et `elevation` au-dessus du plan XZ.
fn view(radius_m: f64, distance: f64, azimuth_deg: f64, elevation_deg: f64) -> CameraView {
    let (a, e) = (azimuth_deg.to_radians(), elevation_deg.to_radians());
    let from = DVec3::new(e.cos() * a.sin(), e.sin(), e.cos() * a.cos()) * distance * radius_m;
    camera(from, DVec3::ZERO, FOV_Y)
}

fn sun_towards(direction: DVec3) -> LightSource {
    LightSource::sun(pos(direction.normalize() * ph::AU_M))
}

fn render(h: &mut Harness, cam: CameraView, sun: LightSource, bodies: &[BodyDraw]) -> Rendered {
    let lights = [sun];
    let frame = RenderFrame {
        camera: cam,
        lights: &lights,
        bodies,
        points: &[],
        markers: &[],
        radius_scale: 1.0,
        t_tdb_s: 0.0,
        light_time: None,
    };
    h.start_at_frame(0);
    let _ = h.render(&frame);
    h.render(&frame)
}

fn harness() -> Harness {
    Harness::new(SIZE, Some(&assets()))
}

fn luma(p: [f32; 4]) -> f64 {
    f64::from(0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2])
}

/// Rayon à l'écran (px) d'une sphère de rayon `radius_m` vue à `distance` rayons.
fn disc_px(distance: f64) -> f64 {
    let angle = (1.0 / distance).asin();
    angle.tan() / (FOV_Y * 0.5).tan() * f64::from(SIZE[1]) * 0.5
}

/// Pixels éclairés (tampon HDR non nul) à plus de `limit_px` du centre de l'image.
fn lit_beyond(image: &Rendered, limit_px: f64) -> usize {
    let mut count = 0;
    for y in 0..image.size[1] {
        for x in 0..image.size[0] {
            let dx = f64::from(x) + 0.5 - f64::from(image.size[0]) * 0.5;
            let dy = f64::from(y) + 0.5 - f64::from(image.size[1]) * 0.5;
            if dx.hypot(dy) > limit_px && luma(image.hdr_at(x, y)) > 0.0 {
                count += 1;
            }
        }
    }
    count
}

fn save(name: &str, image: &Rendered) {
    let Some(dir) = std::env::var_os("PANDORA_A3R_SHOTS").map(std::path::PathBuf::from) else {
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

/// Gris neutre, lambertien pur : au centre `albédo x E / pi`, la moitié là où l'incidence vaut 60°, aucun reflet.
#[test]
fn a_cluster_is_a_neutral_matte_grey_sphere() {
    let mut h = harness();
    let distance = 5.0;
    let sun = sun_towards(DVec3::Z);
    let image = render(
        &mut h,
        view(EARTH_RADIUS_M, distance, 0.0, 0.0),
        sun,
        &[cluster(EARTH_RADIUS_M)],
    );
    let (cx, cy) = (SIZE[0] / 2, SIZE[1] / 2);
    let centre = image.hdr_at(cx, cy);
    let expected = f64::from(DEBRIS_CLUSTER_GREY_REFLECTANCE) * sun.illuminance_lux(ph::AU_M)
        / std::f64::consts::PI
        * ph::HDR_PRE_EXPOSURE;
    assert!(
        (luma(centre) / expected - 1.0).abs() < 0.01,
        "centre {} attendu {expected}",
        luma(centre)
    );
    let spread = centre[0].max(centre[1]).max(centre[2]) / centre[0].min(centre[1]).min(centre[2]);
    assert!(spread < 1.01, "gris neutre : {centre:?}");
    // Point de latitude 60° vu à 5 rayons : angle apparent atan(sin 60 / (5 - cos 60)).
    let angle = 60_f64.to_radians();
    let tan = angle.sin() / (distance - angle.cos());
    let offset = (tan / (FOV_Y * 0.5).tan() * f64::from(SIZE[1]) * 0.5).round() as u32;
    let ratio = luma(image.hdr_at(cx + offset, cy)) / luma(centre);
    assert!((ratio - 0.5).abs() < 0.02, "Lambert : {ratio}");
    let limit = disc_px(distance) + 2.0;
    assert_eq!(lit_beyond(&image, limit), 0, "ni halo ni anneau");
}

/// Saturne (aplatie, à anneaux) puis son amas puis Saturne : l'amas est un disque rond sans anneaux ; revenir rend
/// l'image d'avant au bit près.
#[test]
fn saturn_as_a_cluster_loses_rings_map_and_flattening_and_gets_them_back() {
    let mut h = harness();
    let distance = 11.0;
    let cam = view(SATURN_RADIUS_M, distance, 35.0, 18.0);
    let sun = sun_towards(DVec3::new(-0.2, 0.35, 1.0));
    let planet = BodyDraw {
        shape: saturn_shape(SATURN_RADIUS_M),
        ..textured("saturn", SATURN_RADIUS_M)
    };
    let before = render(&mut h, cam, sun, std::slice::from_ref(&planet));
    let limit = disc_px(distance) + 2.0;
    assert!(
        lit_beyond(&before, limit) > 1000,
        "anneaux de Saturne absents : textures de assets/textures ?"
    );
    let debris = render(&mut h, cam, sun, &[cluster(SATURN_RADIUS_M)]);
    assert_eq!(lit_beyond(&debris, limit), 0);
    let after = render(&mut h, cam, sun, std::slice::from_ref(&planet));
    assert!(
        after.rgba == before.rgba,
        "l'image d'avant revient au bit près"
    );
    save("saturne_avant", &before);
    save("saturne_amas", &debris);
}

/// Une surface générée encore résidente sous l'identifiant (calcul fini trop tard) ne revient pas sur l'amas.
#[test]
fn a_resident_generated_surface_never_shows_on_a_cluster() {
    let mut h = harness();
    let cam = view(EARTH_RADIUS_M, 5.0, 0.0, 0.0);
    let sun = sun_towards(DVec3::Z);
    let bodies = [cluster(EARTH_RADIUS_M)];
    let clean = render(&mut h, cam, sun, &bodies);
    let face = 16_u32;
    let albedo = (0..=face.ilog2())
        .map(|l| [220, 20, 20, 255].repeat(((face >> l) as usize).pow(2) * 6))
        .collect();
    h.graph
        .surface_hub()
        .stage(
            1,
            &SurfaceImage {
                face_size: face,
                albedo,
                relief: Vec::new(),
                encoding_max: 3.0,
                reflectance_scale: 1.0,
                reflectance_peak: 1.0,
            },
        )
        .expect("surface");
    for _ in 0..30 {
        let _ = render(&mut h, cam, sun, &bodies);
    }
    let staged = render(&mut h, cam, sun, &bodies);
    assert!(
        staged.hdr == clean.hdr,
        "la surface est dessinée sur l'amas"
    );
    // Témoin : la même surface est bien en service, un corps créé non rompu la montre.
    let created = [BodyDraw {
        tint: Some(Tint {
            class: TintClass::Rock,
            bond_albedo: DEBRIS_CLUSTER_GREY_REFLECTANCE,
        }),
        ..textured("planet", EARTH_RADIUS_M)
    }];
    let shown = render(&mut h, cam, sun, &created).hdr_at(SIZE[0] / 2, SIZE[1] / 2);
    assert!(
        shown[0] > 4.0 * shown[1],
        "surface rouge attendue : {shown:?}"
    );
}

/// L'amas reçoit les ombres : un corps entre son étoile et lui l'assombrit.
#[test]
fn a_cluster_is_shadowed_like_any_body() {
    let mut h = harness();
    // Caméra à côté de l'axe du Soleil, l'occultant hors du champ.
    let cam = view(MOON_RADIUS_M, 5.0, 40.0, 0.0);
    let sun = sun_towards(DVec3::Z);
    let lit = render(&mut h, cam, sun, &[cluster(MOON_RADIUS_M)]);
    let occluder = BodyDraw {
        key: 2,
        position: pos(DVec3::Z * 60.0 * EARTH_RADIUS_M),
        ..textured("earth", EARTH_RADIUS_M)
    };
    let dark = render(&mut h, cam, sun, &[cluster(MOON_RADIUS_M), occluder]);
    let (cx, cy) = (SIZE[0] / 2, SIZE[1] / 2);
    let ratio = luma(dark.hdr_at(cx, cy)) / luma(lit.hdr_at(cx, cy));
    assert!(ratio < 0.05, "ombre portée sur l'amas : {ratio}");
}

/// Une lune rompue (image de recette).
#[test]
fn a_moon_cluster_shows_a_plain_terminator() {
    let mut h = harness();
    let distance = 5.0;
    let image = render(
        &mut h,
        view(MOON_RADIUS_M, distance, 0.0, 0.0),
        sun_towards(DVec3::new(0.9, 0.3, 0.45)),
        &[cluster(MOON_RADIUS_M)],
    );
    assert_eq!(lit_beyond(&image, disc_px(distance) + 2.0), 0);
    save("lune_amas", &image);
}
