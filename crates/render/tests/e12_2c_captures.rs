//! Lot 2c d'E1.2 : captures de preuve prises dans le graphe complet (textures `.ktx2` de `PANDORA_2B_ASSETS`), écrites dans
//! `PANDORA_2C_SHOTS`. `#[ignore]` : produit des artefacts, ne vérifie rien (`e12_2c_pairs`, `e12_2c_planet_shape` le font).
//!
//! - Jupiter aplatie et les ombres de ses quatre galiléennes (éclipses de lunes sur Jupiter), avec et sans ombres ;
//! - Io au bord de l'ombre de Jupiter (une lune dans l'ombre de sa planète), avec et sans ombres ;
//! - la Terre aplatie : disque complet (atmosphère) et limbe polaire grossi, comparé à la sphère de rayon équatorial.
//!
//! Les lunes n'ont pas encore de texture (lot 2d) : sphères grises. Positions construites (pas des éphémérides), voir `support/pairs.rs`.

#![allow(clippy::disallowed_methods)]

mod support;

use glam::DVec3;
use pandora_render::CameraView;
use pandora_render::frame::{BodyDraw, RenderFrame};
use support::pairs::{
    CALLISTO, EARTH, EARTH_GROUND, EUROPA, GANYMEDE, IO, JUPITER, Spec, au, planet_on_moon,
};
use support::{Harness, Rendered, pos};

fn assets() -> std::path::PathBuf {
    std::env::var_os("PANDORA_2B_ASSETS").map_or_else(
        || std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets"),
        std::path::PathBuf::from,
    )
}

fn write_png(dir: &std::path::Path, name: &str, size: [u32; 2], rgba: &[u8]) {
    let file = std::fs::File::create(dir.join(format!("{name}.png"))).expect("fichier");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), size[0], size[1]);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .expect("en-tête")
        .write_image_data(rgba)
        .expect("pixels");
}

fn look(from: DVec3, to: DVec3, fov_deg: f64) -> CameraView {
    CameraView::looking_along(pos(from), to - from, DVec3::Y, fov_deg.to_radians())
}

/// Deux rendus : l'exposition automatique converge à la deuxième image.
fn shoot(
    h: &mut Harness,
    camera: CameraView,
    sun: DVec3,
    bodies: &[BodyDraw],
    shadows: bool,
) -> Rendered {
    let frame = RenderFrame {
        camera,
        lights: &[pandora_render::LightSource::sun(pos(sun))],
        bodies,
        points: &[],
        markers: &[],
        radius_scale: 1.0,
        t_tdb_s: 0.0,
        light_time: None,
    };
    h.graph.settings().set_shadows_enabled(shadows);
    let _ = h.render(&frame);
    h.render(&frame)
}

fn lit(image: &Rendered, x: u32, y: u32) -> bool {
    let p = image.hdr_at(x, y);
    p[0] + p[1] + p[2] > 1.0e-4
}

#[test]
#[ignore = "captures du lot 2c ; PANDORA_2C_SHOTS = dossier de sortie"]
fn e12_2c_captures() {
    let dir = std::path::PathBuf::from(
        std::env::var_os("PANDORA_2C_SHOTS").expect("PANDORA_2C_SHOTS : dossier de sortie requis"),
    );
    std::fs::create_dir_all(&dir).expect("dossier");
    let size = [1920, 1080];
    let mut h = Harness::new(size, Some(&assets()));
    // Les lunes sans texture (lot 2d) : matériaux sans fichier, gris uni par défaut du rendu.
    let jupiter_sun = DVec3::X * au(5.2);

    // 1. Jupiter aplatie et les ombres des quatre galiléennes (caméra légèrement de côté : les lunes se détachent de leurs ombres).
    let moons: [(Spec, f64, DVec3); 4] = [
        (IO, 421.7e6, DVec3::new(0.0, 20.0e6, 15.0e6)),
        (EUROPA, 671.1e6, DVec3::new(0.0, -25.0e6, -10.0e6)),
        (GANYMEDE, 1070.4e6, DVec3::new(0.0, 40.0e6, -30.0e6)),
        (CALLISTO, 1882.7e6, DVec3::new(0.0, -45.0e6, 25.0e6)),
    ];
    let mut bodies = vec![JUPITER.draw(1, DVec3::ZERO)];
    for (i, (spec, d, lateral)) in moons.iter().enumerate() {
        bodies.push(spec.draw(2 + i as u64, DVec3::X * *d + *lateral));
    }
    let cam = look(DVec3::new(3.2e9, 3.0e7, 1.0e7), DVec3::ZERO, 3.4);
    for (name, shadows) in [
        ("jupiter_ombres_des_galileennes", true),
        ("jupiter_ombres_des_galileennes_sans_ombres", false),
    ] {
        let image = shoot(&mut h, cam, jupiter_sun, &bodies, shadows);
        write_png(&dir, name, size, &image.rgba);
    }

    // 2. Io au bord de l'ombre de Jupiter (le bord de l'ombre traverse Io).
    let s = planet_on_moon(JUPITER, IO, au(5.2), 421.7e6);
    let io_center =
        pandora_coords::UniversePos::delta_m(pos(DVec3::ZERO), s.bodies[s.receiver].position);
    let cam = look(
        io_center + DVec3::new(1.0, 0.0, 0.5).normalize() * 2.2e7,
        io_center,
        8.0,
    );
    for (name, shadows) in [
        ("io_au_bord_de_l_ombre_de_jupiter", true),
        ("io_au_bord_de_l_ombre_de_jupiter_sans_ombres", false),
    ] {
        let image = shoot(&mut h, cam, s.sun, &s.bodies, shadows);
        write_png(&dir, name, size, &image.rgba);
    }
    // Io, Jupiter et le Soleil vus de loin : la lune dans l'ombre de la planète, hors de la lumière.
    let wide = look(DVec3::new(-3.5e8, 6.0e8, 9.0e8), DVec3::ZERO, 20.0);
    let image = shoot(&mut h, wide, s.sun, &s.bodies, true);
    write_png(&dir, "io_et_jupiter_vus_de_cote", size, &image.rgba);

    // 3. Terre aplatie : disque complet avec atmosphère, pôle vers le haut.
    let full_sun = DVec3::X * au(1.0);
    let earth = [EARTH.draw(1, DVec3::ZERO)];
    let cam = look(DVec3::new(3.0e7, 0.0, 0.0), DVec3::ZERO, 30.0);
    let image = shoot(&mut h, cam, full_sun, &earth, true);
    write_png(&dir, "terre_aplatie_disque", size, &image.rgba);

    // 4. Limbe polaire grossi, sans atmosphère : ellipsoïde de pck00011 contre sphère de rayon équatorial (rouge : la sphère déborde de
    // l'ellipsoïde ; l'écart au pôle est a - c = 21,4 km).
    let (oblate, sphere) = (
        [EARTH_GROUND.draw(1, DVec3::ZERO)],
        [BodyDraw {
            radius_m: EARTH_GROUND.equatorial_m(),
            shape: None,
            ..EARTH_GROUND.draw(1, DVec3::ZERO)
        }],
    );
    // Caméra à 1e8 m sur +X, à la hauteur moyenne des deux limbes, champ vertical de 60 km ; Soleil à 31 degrés au-dessus de l'équateur
    // (le pôle n'est pas au terminateur).
    let y0 = 0.5 * (EARTH_GROUND.polar_m() + EARTH_GROUND.equatorial_m());
    let fov_deg = (60.0e3_f64 / 1.0e8).atan().to_degrees();
    let cam = CameraView::looking_along(
        pos(DVec3::new(1.0e8, y0, 0.0)),
        -DVec3::X,
        DVec3::Y,
        fov_deg.to_radians(),
    );
    let earth_sun = DVec3::new(1.0, 0.6, 0.0).normalize() * au(1.0);
    let (a, b) = (
        shoot(&mut h, cam, earth_sun, &oblate, true),
        shoot(&mut h, cam, earth_sun, &sphere, true),
    );
    let mut composite = a.rgba.clone();
    let (mut only_sphere, mut only_oblate) = (0u32, 0u32);
    for y in 0..size[1] {
        for x in 0..size[0] {
            let i = ((y * size[0] + x) * 4) as usize;
            match (lit(&a, x, y), lit(&b, x, y)) {
                (false, true) => {
                    composite[i..i + 4].copy_from_slice(&[230, 40, 40, 255]);
                    only_sphere += 1;
                }
                (true, false) => {
                    composite[i..i + 4].copy_from_slice(&[40, 200, 230, 255]);
                    only_oblate += 1;
                }
                _ => {}
            }
        }
    }
    write_png(
        &dir,
        "terre_aplatie_limbe_polaire_ellipsoide",
        size,
        &a.rgba,
    );
    write_png(
        &dir,
        "terre_aplatie_limbe_polaire_ecart_a_la_sphere",
        size,
        &composite,
    );
    eprintln!(
        "limbe polaire : {only_sphere} pixels de la sphère équatoriale hors de l'ellipsoïde, {only_oblate} de l'ellipsoïde hors de la sphère"
    );

    // 5. Limbes de la Terre à atmosphère, ellipsoïde de pck00011 : pôle (hauteur c) et équateur (hauteur a), même champ de 400 km (la
    // coquille d'atmosphère est une sphère de 6 371 km : contrôle de l'épaisseur apparente de l'air aux deux limbes).
    let limb_fov = (400.0e3_f64 / 2.0e7).atan().to_degrees();
    let sun = DVec3::new(1.0, 0.6, 0.0).normalize() * au(1.0);
    let atmos = [EARTH.draw(1, DVec3::ZERO)];
    let (polar, equatorial) = (EARTH.polar_m(), EARTH.equatorial_m());
    let polar_cam = CameraView::looking_along(
        pos(DVec3::new(2.0e7, polar, 0.0)),
        -DVec3::X,
        DVec3::Y,
        limb_fov.to_radians(),
    );
    let equator_cam = CameraView::looking_along(
        pos(DVec3::new(2.0e7, 0.0, equatorial)),
        -DVec3::X,
        DVec3::Y,
        limb_fov.to_radians(),
    );
    let image = shoot(&mut h, polar_cam, sun, &atmos, true);
    write_png(
        &dir,
        "terre_aplatie_limbe_polaire_atmosphere",
        size,
        &image.rgba,
    );
    let image = shoot(&mut h, equator_cam, sun, &atmos, true);
    write_png(
        &dir,
        "terre_aplatie_limbe_equatorial_atmosphere",
        size,
        &image.rgba,
    );
}
