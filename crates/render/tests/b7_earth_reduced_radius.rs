//! Terre de masse réduite (ou accrue) : la coquille d'atmosphère suit le rayon dessiné, la texture du sol reste visible.
//!
//! Défaut corrigé : la coquille est à rayon fixe (6 371 km) ; un corps dessiné sous ce rayon avait `h = r - ground_radius`
//! négatif sur toute sa surface, et le voile de Rayleigh couvrait le disque. Le test rend la Terre du jeu de références
//! CA-60 à 0,9 / 1,0 / 1,1 fois son rayon, de loin, côté jour, et compare le centre du disque au rendu nominal. Sans
//! textures (hors git, D48) : ignoré, sauf `PANDORA_REQUIRE_TEXTURES=1`. `PANDORA_EARTH_OUT=<dossier>` écrit les PNG.

#![allow(clippy::disallowed_methods)]

mod support;

use glam::DVec3;
use pandora_render::frame::BodyDraw;
use support::Harness;
use support::scene::{SIZE, Shot, reference, render_shot};

fn assets() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

/// Luminance moyenne (niveaux 8 bits) et composantes moyennes d'un carré de 120 px au centre de l'image.
fn centre_mean(rgba: &[u8]) -> [f64; 3] {
    let (w, h) = (SIZE[0] as usize, SIZE[1] as usize);
    let (mut sum, mut n) = ([0.0; 3], 0.0);
    for y in h / 2 - 60..h / 2 + 60 {
        for x in w / 2 - 60..w / 2 + 60 {
            for (c, s) in sum.iter_mut().enumerate() {
                *s += f64::from(rgba[(y * w + x) * 4 + c]);
            }
            n += 1.0;
        }
    }
    sum.map(|s| s / n)
}

fn write_png(dir: &std::path::Path, name: &str, rgba: &[u8]) {
    std::fs::create_dir_all(dir).expect("dossier");
    let file = std::fs::File::create(dir.join(format!("{name}.png"))).expect("fichier");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), SIZE[0], SIZE[1]);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .expect("en-tête")
        .write_image_data(rgba)
        .expect("pixels");
}

#[test]
fn the_earth_texture_stays_visible_at_0_9_and_1_1_times_the_radius() {
    if !assets().join("textures/earth.ktx2").exists() {
        assert!(
            std::env::var_os("PANDORA_REQUIRE_TEXTURES").is_none(),
            "assets/textures/earth.ktx2 absent et PANDORA_REQUIRE_TEXTURES défini"
        );
        eprintln!("assets/textures/*.ktx2 absent (D48) : test ignoré");
        return;
    }
    let r = reference();
    let to_sun = (r.sun - r.earth).normalize();
    // 2,5e7 m du centre, 30° du Soleil : Terre pleine, jour, sans la Lune ni le Soleil dans le champ.
    let eye = r.earth + (to_sun * 0.87 + DVec3::Z * 0.5).normalize() * 2.5e7;
    let shot = Shot {
        name: "b7_earth",
        camera: eye,
        target: r.earth,
        up: DVec3::Z,
        note: String::new(),
        computed: String::new(),
    };
    let out = std::env::var_os("PANDORA_EARTH_OUT").map(std::path::PathBuf::from);
    let mut h = Harness::new(SIZE, Some(&assets()));
    let mut stars_on = false;
    let mut render = |factor: f64, tag: &str| {
        let mut scene = reference();
        let earth = BodyDraw {
            radius_m: scene.bodies[1].radius_m * factor,
            ..scene.bodies[1].clone()
        };
        scene.bodies[1] = earth;
        let rgba = render_shot(&mut h, &scene, &shot, &[], &mut stars_on).rgba;
        if let Some(dir) = &out {
            write_png(dir, tag, &rgba);
        }
        let m = centre_mean(&rgba);
        eprintln!("{tag} : centre R {:.1} G {:.1} B {:.1}", m[0], m[1], m[2]);
        m
    };
    let nominal = render(1.0, "earth_x1.0");
    for (factor, tag) in [(0.9, "earth_x0.9"), (1.1, "earth_x1.1")] {
        let m = render(factor, tag);
        for c in 0..3 {
            let ratio = m[c] / nominal[c].max(1.0);
            assert!(
                (0.5..=2.0).contains(&ratio),
                "{tag} : canal {c} à {ratio:.2} fois le rendu nominal (voile de la coquille ?)"
            );
        }
    }
}
