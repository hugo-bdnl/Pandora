//! Tests GPU du lot R1 (adaptateur Vulkan réel) : orientation de la texture, mips, couture de longitude, anneaux,
//! points, marqueurs, bascule d'échelle, chargement KTX2. Textures de substitution générées ici (aucun asset).

// D3 (déterminisme des fonctions mathématiques) concerne la physique ; ces tests construisent des poses.
#![allow(clippy::disallowed_methods)]

use std::f64::consts::FRAC_PI_2;

use glam::{DQuat, DVec3};
use pandora_coords::{CameraView, UniversePos};

use super::PlanetsPass;
use super::gpu_tests::{SIZE, context, formats, render_passes};
use super::texture::{TextureImage, rgba8_with_mips};
use crate::frame::{BodyDraw, MarkerDraw, MaterialKey, RenderFrame};
use crate::markers::overlay::OverlayPass;
use crate::markers::project_to_px;
use crate::rings::RingSpec;

fn pos(v: DVec3) -> UniversePos {
    UniversePos::try_from_meters(v).expect("position finie")
}

fn px(image: &[u8], x: u32, y: u32) -> [u8; 4] {
    let at = ((y * SIZE[0] + x) * 4) as usize;
    [image[at], image[at + 1], image[at + 2], image[at + 3]]
}

/// Caméra en `from`, regard vers `target`, haut +Y, champ vertical de 60 degrés.
fn camera(from: DVec3, target: DVec3) -> CameraView {
    CameraView::looking_along(
        pos(from),
        target - from,
        DVec3::Y,
        std::f64::consts::FRAC_PI_3,
    )
}

fn body(centre: DVec3, radius_m: f64, orientation: DQuat, key: &str) -> BodyDraw {
    BodyDraw {
        key: 1,
        position: pos(centre),
        radius_m,
        orientation,
        material: MaterialKey(key.to_owned()),
        shape: None,
        emission: None,
        tint: None,
    }
}

struct Scene<'a> {
    camera: CameraView,
    sun: UniversePos,
    bodies: &'a [BodyDraw],
    points: &'a [UniversePos],
    markers: &'a [MarkerDraw],
    scale: f64,
}

impl<'a> Scene<'a> {
    /// Soleil placé à la caméra : l'éclairage vient de la direction de la caméra.
    fn lit_from_camera(camera: CameraView, bodies: &'a [BodyDraw]) -> Self {
        Self {
            camera,
            sun: camera.position,
            bodies,
            points: &[],
            markers: &[],
            scale: 1.0,
        }
    }

    fn render(&self, gpu: &crate::device::GpuContext, pass: &mut PlanetsPass) -> Vec<u8> {
        let mut overlay = OverlayPass::new(gpu, &formats()).expect("overlay");
        self.render_with(gpu, pass, &mut overlay)
    }

    /// Rend avec `planets` puis `overlay` (ordre du graphe).
    fn render_with(
        &self,
        gpu: &crate::device::GpuContext,
        pass: &mut PlanetsPass,
        overlay: &mut OverlayPass,
    ) -> Vec<u8> {
        let frame = RenderFrame {
            camera: self.camera,
            lights: &[crate::LightSource::sun(self.sun)],
            bodies: self.bodies,
            points: self.points,
            markers: self.markers,
            radius_scale: self.scale,
            t_tdb_s: 0.0,
            light_time: None,
        };
        render_passes(gpu, &mut [pass, overlay], &frame, SIZE)
    }
}

/// 8 x 4 : quadrants rouge (haut gauche), vert (haut droite), bleu (bas gauche), jaune (bas droite).
fn quadrants() -> TextureImage {
    let (w, h) = (8u32, 4u32);
    let mut pixels = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let rgb = match (x < w / 2, y < h / 2) {
                (true, true) => [255, 0, 0],
                (false, true) => [0, 255, 0],
                (true, false) => [0, 0, 255],
                (false, false) => [255, 255, 0],
            };
            pixels.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
        }
    }
    rgba8_with_mips(w, h, &pixels, true).expect("image")
}

fn uniform(w: u32, h: u32, rgb: [u8; 3], srgb: bool) -> TextureImage {
    let pixels: Vec<u8> = (0..w * h)
        .flat_map(|_| [rgb[0], rgb[1], rgb[2], 255])
        .collect();
    rgba8_with_mips(w, h, &pixels, srgb).expect("image")
}

fn pass_with(gpu: &crate::device::GpuContext, key: &str, image: &TextureImage) -> PlanetsPass {
    let mut pass = super::gpu_tests::unit_planets(gpu);
    pass.register_texture(gpu, key, image).expect("texture");
    pass
}

#[test]
fn a_camera_inside_the_enlarged_sphere_still_sees_the_body() {
    // Rayon réel 1 000 m, x20 = 20 000 m ; caméra à 5 000 m du centre (DANS la sphère agrandie, hors de la sphère
    // réelle) : le rayon affiché est borné à 0,99 fois la distance, le corps remplit la vue au lieu de disparaître.
    let gpu = context();
    let mut pass = pass_with(&gpu, "testplanet", &uniform(2, 1, [200, 120, 60], true));
    let bodies = [body(DVec3::ZERO, 1000.0, DQuat::IDENTITY, "testplanet")];
    let cam = camera(DVec3::new(0.0, 0.0, 5000.0), DVec3::ZERO);
    let mut scene = Scene::lit_from_camera(cam, &bodies);
    scene.scale = crate::frame::ENLARGED_RADIUS_SCALE;
    let image = scene.render(&gpu, &mut pass);
    for (x, y) in [(SIZE[0] / 2, SIZE[1] / 2), (SIZE[0] / 4, SIZE[1] / 4)] {
        assert!(
            px(&image, x, y)[3] > 200,
            "le corps est dessiné en ({x}, {y})"
        );
    }
}

#[test]
fn the_texture_is_oriented_like_a_globe_seen_from_outside() {
    // Repère « sphère » : +Y = pôle, longitude 0 en +X, longitude croissante vers -Z. Tourné de -90 degrés autour de Y,
    // le méridien 0 fait face à la caméra : nord en haut, est (u > 0,5) à droite.
    let gpu = context();
    let mut pass = pass_with(&gpu, "testplanet", &quadrants());
    let bodies = [body(
        DVec3::new(0.0, 0.0, -3000.0),
        1000.0,
        DQuat::from_rotation_y(-FRAC_PI_2),
        "testplanet",
    )];
    let image =
        Scene::lit_from_camera(camera(DVec3::ZERO, DVec3::NEG_Z), &bodies).render(&gpu, &mut pass);
    let (cx, cy) = (SIZE[0] / 2, SIZE[1] / 2);
    let top_left = px(&image, cx - 25, cy - 25);
    let top_right = px(&image, cx + 25, cy - 25);
    let bottom_left = px(&image, cx - 25, cy + 25);
    let bottom_right = px(&image, cx + 25, cy + 25);
    // Les points sont à ~19 degrés de l'équateur : le filtre bilinéaire déborde de quelques pour cent sur la ligne voisine.
    assert!(
        top_left[0] > 100 && top_left[1] < 40 && top_left[2] < 40,
        "{top_left:?}"
    );
    assert!(
        top_right[1] > 100 && top_right[0] < 40 && top_right[2] < 40,
        "{top_right:?}"
    );
    assert!(
        bottom_left[2] > 100 && bottom_left[0] < 40 && bottom_left[1] < 40,
        "{bottom_left:?}"
    );
    assert!(
        bottom_right[0] > 100 && bottom_right[1] > 100 && bottom_right[2] < 40,
        "{bottom_right:?}"
    );
}

#[test]
fn with_the_identity_orientation_the_camera_sees_longitude_minus_90() {
    // Sans rotation, la normale tournée vers la caméra (+Z) est à la longitude atan2(-z, x) = -90 degrés : u = 0,25, la
    // moitié gauche de la carte (u < 0,5), nord (rouge) au-dessus de l'équateur, sud (bleu) dessous.
    let gpu = context();
    let mut pass = pass_with(&gpu, "testplanet", &quadrants());
    let bodies = [body(
        DVec3::new(0.0, 0.0, -3000.0),
        1000.0,
        DQuat::IDENTITY,
        "testplanet",
    )];
    let image =
        Scene::lit_from_camera(camera(DVec3::ZERO, DVec3::NEG_Z), &bodies).render(&gpu, &mut pass);
    let (cx, cy) = (SIZE[0] / 2, SIZE[1] / 2);
    for dx in [-25i32, 0, 25] {
        let top = px(&image, (cx as i32 + dx) as u32, cy - 25);
        let bottom = px(&image, (cx as i32 + dx) as u32, cy + 25);
        assert!(top[0] > 100 && top[1] < 40 && top[2] < 40, "{top:?}");
        assert!(
            bottom[2] > 100 && bottom[0] < 40 && bottom[1] < 40,
            "{bottom:?}"
        );
    }
}

#[test]
fn minified_textures_use_linear_light_mips() {
    // Un damier noir / blanc d'un texel vu à plusieurs texels par pixel vaut la moitié de la lumière linéaire, soit le
    // même rendu qu'un gris uni de 188 (sRGB) : la chaîne de mips est moyennée en linéaire et le filtre est trilinéaire.
    let gpu = context();
    let mut pixels = Vec::new();
    for y in 0..128u32 {
        for x in 0..256u32 {
            let v = if (x + y) % 2 == 0 { 0 } else { 255 };
            pixels.extend_from_slice(&[v, v, v, 255]);
        }
    }
    let checker = rgba8_with_mips(256, 128, &pixels, true).expect("damier");
    let mut checker_pass = pass_with(&gpu, "t", &checker);
    let mut grey_pass = pass_with(&gpu, "t", &uniform(4, 2, [188, 188, 188], true));
    let bodies = [body(
        DVec3::new(0.0, 0.0, -20_000.0),
        1000.0,
        DQuat::IDENTITY,
        "t",
    )];
    let scene = Scene::lit_from_camera(camera(DVec3::ZERO, DVec3::NEG_Z), &bodies);
    let a = scene.render(&gpu, &mut checker_pass);
    let b = scene.render(&gpu, &mut grey_pass);
    let (cx, cy) = (SIZE[0] / 2, SIZE[1] / 2);
    let mut compared = 0;
    for y in cy - 2..=cy + 2 {
        for x in cx - 2..=cx + 2 {
            let (p, q) = (px(&a, x, y), px(&b, x, y));
            assert_eq!(p[3], 255);
            for c in 0..3 {
                assert!(p[c].abs_diff(q[c]) <= 8, "({x},{y}) {p:?} vs {q:?}");
            }
            compared += 1;
        }
    }
    assert_eq!(compared, 25);
}

/// Base blanche, tous les autres niveaux noirs : la couleur lue dit quel niveau de mip a été choisi.
fn level_probe() -> TextureImage {
    let level = |w: usize, h: usize, v: u8| -> Vec<u8> {
        (0..w * h).flat_map(|_| [v, v, v, 255]).collect()
    };
    TextureImage {
        format: wgpu::TextureFormat::Rgba8Unorm,
        width: 64,
        height: 32,
        layers: 1,
        levels: vec![
            level(64, 32, 255),
            level(32, 16, 0),
            level(16, 8, 0),
            level(8, 4, 0),
            level(4, 2, 0),
            level(2, 1, 0),
            level(1, 1, 0),
        ],
    }
}

#[test]
fn the_longitude_seam_does_not_pick_a_blurry_mip() {
    // Texture agrandie (32 texels sur ~110 px) : niveau 0, blanc partout. Le méridien 180 degrés (couture u = 0 / 1) face
    // à la caméra : sans dérivées corrigées, la colonne de couture lirait un niveau noir.
    let gpu = context();
    let mut pass = pass_with(&gpu, "probe", &level_probe());
    let bodies = [body(
        DVec3::new(0.0, 0.0, -3000.0),
        1000.0,
        DQuat::from_rotation_y(FRAC_PI_2),
        "probe",
    )];
    let image =
        Scene::lit_from_camera(camera(DVec3::ZERO, DVec3::NEG_Z), &bodies).render(&gpu, &mut pass);
    let (cx, cy) = (SIZE[0] / 2, SIZE[1] / 2);
    for y in cy - 30..=cy + 30 {
        for x in cx - 4..=cx + 4 {
            let p = px(&image, x, y);
            assert!(
                p[0] > 150 && p[1] > 150,
                "({x},{y}) {p:?} : mip flou sur la couture"
            );
        }
    }
    // Même texture sur un disque minuscule (~2,6 px de rayon) : le niveau choisi est plus petit que le 0, donc noir.
    let far = [body(
        DVec3::new(0.0, 0.0, -60_000.0),
        1000.0,
        DQuat::IDENTITY,
        "probe",
    )];
    let image =
        Scene::lit_from_camera(camera(DVec3::ZERO, DVec3::NEG_Z), &far).render(&gpu, &mut pass);
    let p = px(&image, cx, cy);
    assert_eq!(p[3], 255);
    assert!(
        p[0] < 40,
        "{p:?} : la minification doit lire un niveau noir"
    );
}

#[test]
fn untextured_materials_keep_their_flat_colour() {
    // Clé de test : texture blanche, la couleur vient de la clé (rendu de T-E1 inchangé).
    let gpu = context();
    let mut pass = super::gpu_tests::unit_planets(&gpu);
    let bodies = [BodyDraw {
        key: 1,
        position: pos(DVec3::new(0.0, 0.0, -3000.0)),
        radius_m: 1000.0,
        orientation: DQuat::IDENTITY,
        material: crate::geometry::test_material(
            crate::geometry::MeshKind::Sphere,
            [255, 0, 0],
            true,
        ),
        shape: None,
        emission: None,
        tint: None,
    }];
    let image =
        Scene::lit_from_camera(camera(DVec3::ZERO, DVec3::NEG_Z), &bodies).render(&gpu, &mut pass);
    let p = px(&image, SIZE[0] / 2, SIZE[1] / 2);
    assert!(p[0] > 200 && p[1] < 5 && p[2] < 5, "{p:?}");
}

fn centroid_and_extent(image: &[u8]) -> ([f64; 2], u32) {
    let (mut sx, mut sy, mut n) = (0.0, 0.0, 0u32);
    for y in 0..SIZE[1] {
        for x in 0..SIZE[0] {
            if px(image, x, y)[3] > 0 {
                sx += f64::from(x) + 0.5;
                sy += f64::from(y) + 0.5;
                n += 1;
            }
        }
    }
    ([sx / f64::from(n), sy / f64::from(n)], n)
}

#[test]
fn ef12_enlarging_the_radius_keeps_the_centre_and_grows_the_disc() {
    let gpu = context();
    let mut pass = pass_with(&gpu, "t", &uniform(2, 1, [200, 200, 200], true));
    let bodies = [body(
        DVec3::new(0.0, 0.0, -10_000.0),
        1000.0,
        DQuat::IDENTITY,
        "t",
    )];
    let mut scene = Scene::lit_from_camera(camera(DVec3::ZERO, DVec3::NEG_Z), &bodies);
    let (real_centre, real_area) = centroid_and_extent(&scene.render(&gpu, &mut pass));
    scene.scale = 3.0;
    let (big_centre, big_area) = centroid_and_extent(&scene.render(&gpu, &mut pass));
    assert!(
        (real_centre[0] - big_centre[0]).abs() < 0.5,
        "{real_centre:?} {big_centre:?}"
    );
    assert!((real_centre[1] - big_centre[1]).abs() < 0.5);
    // Surface x 9 (rayon x 3), à l'arrondi des pixels près.
    let ratio = f64::from(big_area) / f64::from(real_area);
    assert!((ratio - 9.0).abs() < 1.5, "{ratio}");
    // Retour à l'échelle réelle : image identique à la première (aucun état gardé par la passe).
    scene.scale = 1.0;
    assert_eq!(
        centroid_and_extent(&scene.render(&gpu, &mut pass)).1,
        real_area
    );
}

/// Bande radiale 64 x 4 : u < 0,5 opaque blanc, u >= 0,5 transparent.
fn ring_strip() -> TextureImage {
    let (w, h) = (64u32, 4u32);
    let mut pixels = Vec::new();
    for _ in 0..h {
        for x in 0..w {
            let a = if x < w / 2 { 255 } else { 0 };
            pixels.extend_from_slice(&[255, 255, 255, a]);
        }
    }
    rgba8_with_mips(w, h, &pixels, false).expect("bande")
}

#[test]
fn rings_are_drawn_in_their_extent_and_hidden_by_the_planet() {
    // R = 1000, anneaux de 2R à 3R ; u < 0,5 opaque : r dans [2R ; 2,5R[ visible, [2,5R ; 3R] transparent.
    let gpu = context();
    let spec = RingSpec::uniform(2000.0, 3000.0, 2.9, 2.0);
    let planet = uniform(2, 1, [120, 120, 120], true);
    let mut ringed = pass_with(&gpu, "saturn", &planet);
    ringed
        .register_rings(&gpu, "saturn", spec, &ring_strip())
        .expect("anneaux");
    let mut bare = pass_with(&gpu, "saturn", &planet);
    let bodies = [body(DVec3::ZERO, 1000.0, DQuat::IDENTITY, "saturn")];
    let cam = camera(DVec3::new(0.0, 2000.0, 12_000.0), DVec3::ZERO);
    // Soleil au-dessus du plan, du côté de la caméra : face éclairée.
    let mut scene = Scene::lit_from_camera(cam, &bodies);
    scene.sun = pos(DVec3::new(1.0e6, 1.0e6, 1.0e6));
    let with = scene.render(&gpu, &mut ringed);
    let without = scene.render(&gpu, &mut bare);
    let at = |p: DVec3| {
        let q = project_to_px(&cam, pos(p), SIZE).expect("devant la caméra");
        (q[0].floor() as u32, q[1].floor() as u32)
    };
    // Dans l'étendue opaque (r = 2,2 R), côté droit : dessiné, absent du rendu sans anneaux.
    let (x, y) = at(DVec3::new(2200.0, 0.0, 0.0));
    assert_eq!(px(&without, x, y)[3], 0);
    let ring = px(&with, x, y);
    assert!(ring[3] > 200 && ring[0] > 20, "{ring:?}");
    // Dans l'étendue transparente (r = 2,8 R) : rien.
    let (x, y) = at(DVec3::new(2800.0, 0.0, 0.0));
    assert_eq!(px(&with, x, y), px(&without, x, y));
    // Au-delà du rayon extérieur (r = 3,5 R) : rien.
    let (x, y) = at(DVec3::new(3500.0, 0.0, 0.0));
    assert_eq!(px(&with, x, y)[3], 0);
    // Derrière la planète (point de l'anneau à z = -2,2 R, projeté dans le disque) : la planète masque l'anneau.
    let (x, y) = at(DVec3::new(0.0, 0.0, -2200.0));
    // Le globe porte désormais l'ombre des anneaux (lot 2b) : le pixel de la planète peut être plus sombre de quelques niveaux
    // avec anneaux que sans, mais l'anneau lui-même ne doit pas se superposer (même alpha, écart de couleur borné).
    let (a, b) = (px(&with, x, y), px(&without, x, y));
    assert_eq!(a[3], b[3], "anneau visible à travers la planète");
    assert!(
        (0..3).all(|c| a[c] <= b[c] && b[c] - a[c] <= 3),
        "anneau visible à travers la planète : {a:?} contre {b:?}"
    );
    // Devant la planète (z = +2,2 R, projeté lui aussi dans le disque) : l'anneau recouvre la planète.
    let (x, y) = at(DVec3::new(0.0, 0.0, 2200.0));
    assert_ne!(
        px(&with, x, y),
        px(&without, x, y),
        "anneau absent devant la planète"
    );
}

#[test]
fn rings_follow_the_enlarged_scale_and_the_body_orientation() {
    // Un anneau agrandi x2 atteint un point (r = 3,2 R réel) qui était hors de l'étendue à l'échelle réelle.
    let gpu = context();
    let spec = RingSpec::uniform(1500.0, 3000.0, 2.9, 2.0);
    let mut pass = pass_with(&gpu, "saturn", &uniform(2, 1, [120, 120, 120], true));
    pass.register_rings(&gpu, "saturn", spec, &opaque_strip())
        .expect("anneaux");
    let bodies = [body(DVec3::ZERO, 1000.0, DQuat::IDENTITY, "saturn")];
    let cam = camera(DVec3::new(0.0, 3000.0, 14_000.0), DVec3::ZERO);
    let mut scene = Scene::lit_from_camera(cam, &bodies);
    scene.sun = pos(DVec3::new(1.0e6, 1.0e6, 1.0e6));
    let q = project_to_px(&cam, pos(DVec3::new(4500.0, 0.0, 0.0)), SIZE).expect("devant");
    let (x, y) = (q[0] as u32, q[1] as u32);
    assert_eq!(
        px(&scene.render(&gpu, &mut pass), x, y)[3],
        0,
        "hors de l'étendue réelle"
    );
    scene.scale = 2.0;
    assert!(
        px(&scene.render(&gpu, &mut pass), x, y)[3] > 200,
        "dans l'étendue agrandie"
    );
    // Plan des anneaux = équateur du corps : un corps couché (pôle vers +X) a des anneaux perpendiculaires à X.
    scene.scale = 1.0;
    let tilted = [body(
        DVec3::ZERO,
        1000.0,
        DQuat::from_rotation_z(-FRAC_PI_2),
        "saturn",
    )];
    let scene = Scene {
        bodies: &tilted,
        ..scene
    };
    let image = scene.render(&gpu, &mut pass);
    let q = project_to_px(&cam, pos(DVec3::new(0.0, 0.0, 2200.0)), SIZE).expect("devant");
    assert!(
        px(&image, q[0] as u32, q[1] as u32)[3] > 200,
        "anneau dans le plan YZ"
    );
    let q = project_to_px(&cam, pos(DVec3::new(2200.0, 2200.0, 0.0)), SIZE).expect("devant");
    assert_eq!(
        px(&image, q[0] as u32, q[1] as u32)[3],
        0,
        "plus d'anneau dans le plan XZ"
    );
}

fn opaque_strip() -> TextureImage {
    let pixels: Vec<u8> = (0..16 * 2).flat_map(|_| [255, 255, 255, 255]).collect();
    rgba8_with_mips(16, 2, &pixels, false).expect("bande")
}

#[test]
fn test_masses_are_drawn_as_points_and_hidden_behind_planets() {
    let gpu = context();
    let mut pass = pass_with(&gpu, "t", &uniform(2, 1, [200, 200, 200], true));
    let cam = camera(DVec3::ZERO, DVec3::NEG_Z);
    let bodies = [body(
        DVec3::new(0.0, 0.0, -3000.0),
        1000.0,
        DQuat::IDENTITY,
        "t",
    )];
    let visible = pos(DVec3::new(2000.0, 0.0, -3000.0)); // hors du disque
    let hidden = pos(DVec3::new(0.0, 0.0, -9000.0)); // derrière la planète, sur la même ligne de visée
    let behind_camera = pos(DVec3::new(0.0, 0.0, 500.0));
    let points = [visible, hidden, behind_camera];
    let mut scene = Scene::lit_from_camera(cam, &bodies);
    scene.points = &points;
    let image = scene.render(&gpu, &mut pass);
    let q = project_to_px(&cam, visible, SIZE).expect("devant");
    let p = px(&image, q[0] as u32, q[1] as u32);
    assert!(p[0] > 150 && p[3] > 150, "{p:?} : point absent");
    // Le point masqué se projette au centre du disque : couleur de la planète, pas celle du point (0,9 luminance).
    let center = px(&image, SIZE[0] / 2, SIZE[1] / 2);
    let mut no_points = Scene::lit_from_camera(cam, &bodies);
    no_points.points = &[];
    assert_eq!(
        center,
        px(&no_points.render(&gpu, &mut pass), SIZE[0] / 2, SIZE[1] / 2)
    );
    // Un point à 40 px du premier reste noir.
    assert_eq!(
        px(&image, q[0] as u32, (q[1] as u32).saturating_sub(40)),
        [0, 0, 0, 0]
    );
    assert_eq!(pass.visible_count(), 1);
}

#[test]
fn points_and_markers_never_open_the_planets_pass() {
    // CA-10 : la passe `planets` n'est pas ouverte quand aucun corps ne couvre un pixel, même avec des points et des
    // marqueurs visibles ; c'est la passe `overlay` qui s'ouvre, et seulement s'il y a quelque chose à y dessiner.
    let gpu = context();
    let mut planets = super::gpu_tests::unit_planets(&gpu);
    let mut overlay = OverlayPass::new(&gpu, &formats()).expect("overlay");
    let cam = camera(DVec3::ZERO, DVec3::NEG_Z);
    let empty = Scene::lit_from_camera(cam, &[]);
    let _ = empty.render_with(&gpu, &mut planets, &mut overlay);
    assert_eq!(planets.render_passes_opened(), 0);
    assert_eq!(overlay.render_passes_opened(), 0, "rien à dessiner");
    let points = [pos(DVec3::new(0.0, 0.0, -1000.0))];
    let markers = [MarkerDraw {
        position: pos(DVec3::new(300.0, 0.0, -1000.0)),
        label_px: None,
        selected: false,
    }];
    let mut busy = Scene::lit_from_camera(cam, &[]);
    busy.points = &points;
    busy.markers = &markers;
    let _ = busy.render_with(&gpu, &mut planets, &mut overlay);
    assert_eq!(
        planets.render_passes_opened(),
        0,
        "la passe planètes reste fermée"
    );
    assert_eq!(overlay.render_passes_opened(), 1);
    assert_eq!((overlay.point_count(), overlay.marker_count()), (1, 1));
    assert_eq!(planets.overlay_count(), 0);
}

#[test]
fn ten_thousand_points_are_one_draw_and_all_land_on_screen() {
    let gpu = context();
    let mut pass = super::gpu_tests::unit_planets(&gpu);
    let cam = camera(DVec3::ZERO, DVec3::NEG_Z);
    let points: Vec<UniversePos> = (0..10_000u32)
        .map(|i| {
            let (a, b) = (f64::from(i % 100) - 49.5, f64::from(i / 100) - 49.5);
            pos(DVec3::new(a * 20.0, b * 10.0, -4000.0))
        })
        .collect();
    let mut scene = Scene::lit_from_camera(cam, &[]);
    scene.points = &points;
    let mut overlay = OverlayPass::new(&gpu, &formats()).expect("overlay");
    let image = scene.render_with(&gpu, &mut pass, &mut overlay);
    assert_eq!(overlay.point_count(), 10_000);
    let lit = image.chunks(4).filter(|p| p[3] > 0).count();
    assert!(lit > 1_000, "{lit} pixels allumés");
}

#[test]
fn markers_are_fixed_size_glyphs_drawn_over_nearer_surfaces_and_hidden_behind_them() {
    let gpu = context();
    let mut pass = pass_with(&gpu, "t", &uniform(2, 1, [200, 200, 200], true));
    let cam = camera(DVec3::ZERO, DVec3::NEG_Z);
    let bodies = [body(
        DVec3::new(0.0, 0.0, -3000.0),
        1000.0,
        DQuat::IDENTITY,
        "t",
    )];
    let free = MarkerDraw {
        position: pos(DVec3::new(2200.0, 600.0, -3000.0)),
        label_px: None,
        selected: false,
    };
    let selected = MarkerDraw {
        position: pos(DVec3::new(-2200.0, 600.0, -3000.0)),
        label_px: None,
        selected: true,
    };
    // Devant la planète (face avant à z = -2000) : dessiné par-dessus. Derrière elle : masqué (occultation analytique).
    let over_planet = MarkerDraw {
        position: pos(DVec3::new(0.0, 0.0, -1500.0)),
        label_px: None,
        selected: false,
    };
    let behind_planet = MarkerDraw {
        position: pos(DVec3::new(-600.0, 0.0, -9000.0)),
        label_px: None,
        selected: false,
    };
    let markers = [free, selected, over_planet, behind_planet];
    let mut scene = Scene::lit_from_camera(cam, &bodies);
    scene.markers = &markers;
    let image = scene.render(&gpu, &mut pass);
    let centre = |m: &MarkerDraw| {
        let q = project_to_px(&cam, m.position, SIZE).expect("devant");
        (q[0].floor() as i32, q[1].floor() as i32)
    };
    let at = |x: i32, y: i32| px(&image, x as u32, y as u32);
    // Point central du marqueur libre, anneau à ~6 px, et vide au-delà du glyphe (12 px).
    let (fx, fy) = centre(&free);
    assert!(at(fx, fy)[3] > 150, "{:?}", at(fx, fy));
    assert!(
        (4..=8).any(|r| at(fx + r, fy)[3] > 150),
        "anneau du marqueur absent"
    );
    assert_eq!(at(fx + 14, fy), [0, 0, 0, 0]);
    // Le marqueur sélectionné est plus grand : son anneau est à ~9 px (glyphe de 11 px), au-delà du libre (8 px).
    let (sx, sy) = centre(&selected);
    assert!(
        (8..=11).any(|r| at(sx + r, sy)[3] > 150),
        "anneau du sélectionné absent"
    );
    let tint = at(sx, sy);
    assert!(tint[0] >= tint[2], "teinte chaude attendue : {tint:?}");
    // Devant la planète : le point central diffère du rendu sans marqueur. Derrière : identique (masqué).
    let (ox, oy) = centre(&over_planet);
    let (bx, by) = centre(&behind_planet);
    scene.markers = &[];
    let plain = scene.render(&gpu, &mut pass);
    assert_ne!(at(ox, oy), px(&plain, ox as u32, oy as u32));
    assert_eq!(at(bx, by), px(&plain, bx as u32, by as u32));
}

#[test]
fn off_screen_and_behind_markers_are_skipped() {
    let gpu = context();
    let mut pass = super::gpu_tests::unit_planets(&gpu);
    let cam = camera(DVec3::ZERO, DVec3::NEG_Z);
    let far_left = MarkerDraw {
        position: pos(DVec3::new(-1.0e6, 0.0, -1000.0)),
        label_px: None,
        selected: false,
    };
    let behind = MarkerDraw {
        position: pos(DVec3::new(0.0, 0.0, 1000.0)),
        label_px: None,
        selected: false,
    };
    let markers = [far_left, behind];
    let mut scene = Scene::lit_from_camera(cam, &[]);
    scene.markers = &markers;
    let mut overlay = OverlayPass::new(&gpu, &formats()).expect("overlay");
    let _ = scene.render_with(&gpu, &mut pass, &mut overlay);
    assert_eq!(overlay.marker_count(), 0);
    assert_eq!(overlay.render_passes_opened(), 0);
    assert_eq!(pass.render_passes_opened(), 0);
}

#[test]
fn textures_wider_than_the_device_limit_are_refused_without_panicking() {
    let gpu = context();
    let max = gpu.device.limits().max_texture_dimension_2d;
    let width = max + 1;
    let image = TextureImage {
        format: wgpu::TextureFormat::Rgba8Unorm,
        width,
        height: 1,
        layers: 1,
        levels: vec![vec![0; width as usize * 4]],
    };
    let mut pass = super::gpu_tests::unit_planets(&gpu);
    let err = pass
        .register_texture(&gpu, "huge", &image)
        .expect_err("refusée");
    assert!(
        matches!(err, super::texture::TextureError::TooLarge { .. }),
        "{err}"
    );
    assert_eq!(pass.materials().body_count(), 0);
}

#[test]
fn a_compressed_texture_whose_base_size_is_not_a_block_multiple_is_refused_cleanly() {
    // Black Marble 13 500 x 6 750 : 6 750 n'est pas un multiple de 4. wgpu le refuse par une erreur de validation ; le
    // chargeur doit le dire AVANT, sans créer de texture invalide.
    let gpu = context();
    let image = TextureImage {
        format: wgpu::TextureFormat::Bc7RgbaUnormSrgb,
        width: 8,
        height: 6,
        layers: 1,
        levels: vec![vec![0; 2 * 2 * 16], vec![0; 16], vec![0; 16], vec![0; 16]],
    };
    let mut pass = super::gpu_tests::unit_planets(&gpu);
    let err = pass
        .register_texture(&gpu, "odd", &image)
        .expect_err("refusée");
    assert!(
        matches!(err, super::texture::TextureError::Unsupported(_)),
        "{err}"
    );
    assert_eq!(
        crate::validation::snapshot().errors,
        0,
        "aucune erreur wgpu"
    );
}

#[test]
fn the_device_accepts_the_earth_texture_width_or_says_why_not() {
    // OD-3 / D39 : Terre 21 600 x 10 800. Sur le GPU de référence la limite est >= 21 600 ; ailleurs (16 384 sur certains
    // GPU intégrés) le repli est à décider : le test consigne la limite au lieu de supposer.
    let gpu = context();
    let max = gpu.device.limits().max_texture_dimension_2d;
    eprintln!(
        "adaptateur {} : max_texture_dimension_2d = {max}",
        gpu.info.name
    );
    assert!(
        max >= 16_384,
        "limite {max} : sous 16 384 px, la tuile Terre est impossible"
    );
}

/// KTX2 minimal (RGBA8 sRGB, niveaux fournis, sans supercompression ni descripteur de format).
fn ktx2_rgba8(width: u32, height: u32, levels: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&[
        0xAB, b'K', b'T', b'X', b' ', b'2', b'0', 0xBB, b'\r', b'\n', 0x1A, b'\n',
    ]);
    for v in [43u32, 1, width, height, 0, 0, 1, levels.len() as u32, 0] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    let index_end = (80 + 24 * levels.len()) as u32;
    // Descripteur de format réduit à son champ de longueur (le lecteur l'exige), puis kvd et sgd absents.
    for v in [index_end, 4, 0, 0] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    for v in [0u64, 0] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    let mut offset = u64::from(index_end) + 4;
    for level in levels {
        for v in [offset, level.len() as u64, level.len() as u64] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        offset += level.len() as u64;
    }
    out.extend_from_slice(&4u32.to_le_bytes());
    for level in levels {
        out.extend_from_slice(level);
    }
    out
}

#[test]
fn a_ktx2_claiming_more_mip_levels_than_its_size_allows_is_refused_and_the_next_frame_is_clean() {
    // BC7 4 x 4 avec levelCount = 4 : la chaîne complète n'en a que 3 (4, 2, 1).
    let mut bytes = ktx2_rgba8(4, 4, &[vec![0; 16], vec![0; 16], vec![0; 16], vec![0; 16]]);
    bytes[12..16].copy_from_slice(&146u32.to_le_bytes()); // BC7_SRGB_BLOCK
    assert!(matches!(
        super::texture::from_ktx2(&bytes),
        Err(super::texture::TextureError::TooManyLevels { levels: 4, max: 3 })
    ));
    let gpu = context();
    let dir = std::env::temp_dir().join(format!("pandora-r1-levels-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dossier");
    std::fs::write(dir.join("hostile.ktx2"), &bytes).expect("fichier");
    let mut pass = super::gpu_tests::unit_planets(&gpu);
    let report = pass.load_textures(&gpu, &dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(report.failed.len(), 1, "{report:?}");
    assert!(pass.materials().slot("hostile").is_none());
    // La frame suivante ne produit aucune erreur de validation (render_passes les ferait échouer).
    let bodies = [body(
        DVec3::new(0.0, 0.0, -10_000.0),
        1000.0,
        DQuat::IDENTITY,
        "t",
    )];
    let scene = Scene::lit_from_camera(camera(DVec3::ZERO, DVec3::NEG_Z), &bodies);
    assert!(centroid_and_extent(&scene.render(&gpu, &mut pass)).1 > 0);
}

#[test]
fn the_enlarged_earth_still_covers_the_screen_from_400_km() {
    let gpu = context();
    let mut pass = pass_with(&gpu, "t", &uniform(2, 1, [200, 200, 200], true));
    let earth_radius = 6_371_000.0;
    let bodies = [body(DVec3::ZERO, earth_radius, DQuat::IDENTITY, "t")];
    let from = DVec3::new(0.0, earth_radius + 400_000.0, 0.0);
    let mut scene = Scene::lit_from_camera(camera(from, DVec3::ZERO), &bodies);
    scene.scale = crate::frame::ENLARGED_RADIUS_SCALE;
    let image = scene.render(&gpu, &mut pass);
    for (x, y) in [
        (SIZE[0] / 2, SIZE[1] / 2),
        (0, 0),
        (SIZE[0] - 1, 0),
        (0, SIZE[1] - 1),
        (SIZE[0] - 1, SIZE[1] - 1),
    ] {
        assert!(px(&image, x, y)[3] > 0, "pixel ({x}, {y}) vide");
    }
}

#[test]
fn ktx2_files_in_the_textures_directory_are_loaded_and_bad_ones_skipped() {
    let gpu = context();
    let dir = std::env::temp_dir().join(format!("pandora-r1-textures-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dossier");
    let mars = ktx2_rgba8(
        4,
        2,
        &[vec![200; 4 * 2 * 4], vec![200; 2 * 4], vec![200; 4]],
    );
    std::fs::write(dir.join("mars.ktx2"), mars).expect("mars");
    std::fs::write(dir.join("broken.ktx2"), b"pas un ktx2").expect("broken");
    std::fs::write(dir.join("notes.txt"), b"ignore").expect("notes");
    let mut pass = super::gpu_tests::unit_planets(&gpu);
    let report = pass.load_textures(&gpu, &dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(report.loaded, vec!["mars".to_owned()], "{report:?}");
    assert_eq!(report.failed.len(), 1);
    assert_eq!(report.failed[0].0, "broken");
    assert!(pass.materials().slot("mars").is_some());
    assert!(pass.materials().slot("broken").is_none());
    // Dossier absent : rapport vide, pas d'erreur.
    let missing = pass.load_textures(&gpu, std::path::Path::new("Z:/n/existe/pas"));
    assert!(missing.loaded.is_empty() && missing.failed.is_empty());
    // La mémoire comptée est celle de l'image (mips compris) + la texture blanche.
    assert_eq!(pass.materials().total_bytes(), 4 + (8 * 4 + 2 * 4 + 4));
}

/// Image 64 x 32 lisse et périodique en longitude (aucune discontinuité à la couture), RGBA8 sRGB.
fn smooth_pixels(w: u32, h: u32) -> Vec<u8> {
    let mut pixels = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let (u, v) = (f64::from(x) / f64::from(w), f64::from(y) / f64::from(h));
            let tau = std::f64::consts::TAU;
            let r = 0.5 + 0.5 * (tau * u).sin();
            let g = 0.5 + 0.5 * (tau * u + 2.0).cos() * (std::f64::consts::PI * v).sin();
            let b = 0.2 + 0.6 * v;
            pixels.extend_from_slice(&[
                (r * 255.0) as u8,
                (g * 255.0) as u8,
                (b * 255.0) as u8,
                255,
            ]);
        }
    }
    pixels
}

/// Découpe `pixels` (w x h) en deux tuiles de longitude (moitiés gauche et droite), chacune avec ses mips.
fn split_in_two(w: u32, h: u32, pixels: &[u8]) -> TextureImage {
    let half = |x0: u32| -> Vec<u8> {
        let mut out = Vec::new();
        for y in 0..h {
            let start = ((y * w + x0) * 4) as usize;
            out.extend_from_slice(&pixels[start..start + (w / 2 * 4) as usize]);
        }
        out
    };
    let left = rgba8_with_mips(w / 2, h, &half(0), true).expect("gauche");
    let right = rgba8_with_mips(w / 2, h, &half(w / 2), true).expect("droite");
    let levels = left
        .levels
        .iter()
        .zip(&right.levels)
        .map(|(a, b)| [a.as_slice(), b.as_slice()].concat())
        .collect();
    TextureImage {
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        width: w / 2,
        height: h,
        layers: 2,
        levels,
    }
}

#[test]
fn a_texture_split_in_two_longitude_tiles_renders_like_the_whole_image() {
    // OD-3 : la Terre à 21 600 px est livrée en deux hémisphères (limite de 16 384 px du GPU de référence).
    let gpu = context();
    let (w, h) = (64u32, 32u32);
    let pixels = smooth_pixels(w, h);
    let whole = rgba8_with_mips(w, h, &pixels, true).expect("entière");
    let tiles = split_in_two(w, h, &pixels);
    tiles.validate().expect("tuiles");
    let mut whole_pass = pass_with(&gpu, "t", &whole);
    let mut tiled_pass = pass_with(&gpu, "t", &tiles);
    assert_eq!(tiled_pass.materials().tiles(Some(0)), 2);
    assert_eq!(whole_pass.materials().tiles(Some(0)), 1);
    // Plusieurs orientations : la jonction centrale (u = 0,5), la couture (u = 0 / 1) et des poses quelconques.
    for yaw in [-FRAC_PI_2, FRAC_PI_2, 0.0, 0.7, 2.4] {
        let bodies = [body(
            DVec3::new(0.0, 0.0, -3000.0),
            1000.0,
            DQuat::from_rotation_z(0.3) * DQuat::from_rotation_y(yaw),
            "t",
        )];
        let scene = Scene::lit_from_camera(camera(DVec3::ZERO, DVec3::NEG_Z), &bodies);
        let a = scene.render(&gpu, &mut whole_pass);
        let b = scene.render(&gpu, &mut tiled_pass);
        let mut worst = 0u8;
        let mut covered = 0;
        for (p, q) in a.chunks(4).zip(b.chunks(4)) {
            assert_eq!(p[3], q[3], "couverture différente");
            if p[3] == 255 {
                covered += 1;
                for c in 0..3 {
                    worst = worst.max(p[c].abs_diff(q[c]));
                }
            }
        }
        assert!(covered > 5_000, "{covered} pixels");
        // Demi-texel de décalage sur les jonctions, dans un champ lisse : quelques niveaux sur 255.
        assert!(worst <= 12, "yaw {yaw} : écart maximal {worst}");
    }
}

#[test]
fn the_tile_junction_does_not_pick_a_blurry_mip() {
    // Deux tuiles dont seul le niveau 0 est blanc : la colonne de jonction (u = 0,5, méridien 0 face à la caméra) lirait
    // un niveau noir si les dérivées étaient prises sur le u local de la tuile (qui saute de 1 à 0).
    let gpu = context();
    let level = |w: usize, h: usize, v: u8| -> Vec<u8> {
        (0..2 * w * h).flat_map(|_| [v, v, v, 255]).collect()
    };
    let probe = TextureImage {
        format: wgpu::TextureFormat::Rgba8Unorm,
        width: 32,
        height: 32,
        layers: 2,
        levels: vec![
            level(32, 32, 255),
            level(16, 16, 0),
            level(8, 8, 0),
            level(4, 4, 0),
            level(2, 2, 0),
            level(1, 1, 0),
        ],
    };
    probe.validate().expect("sonde");
    let mut pass = pass_with(&gpu, "probe", &probe);
    let bodies = [body(
        DVec3::new(0.0, 0.0, -3000.0),
        1000.0,
        DQuat::from_rotation_y(-FRAC_PI_2),
        "probe",
    )];
    let image =
        Scene::lit_from_camera(camera(DVec3::ZERO, DVec3::NEG_Z), &bodies).render(&gpu, &mut pass);
    let (cx, cy) = (SIZE[0] / 2, SIZE[1] / 2);
    for y in cy - 30..=cy + 30 {
        for x in cx - 4..=cx + 4 {
            let p = px(&image, x, y);
            assert!(
                p[0] > 150,
                "({x},{y}) {p:?} : mip flou à la jonction des tuiles"
            );
        }
    }
}

#[test]
fn a_tiled_earth_sized_layout_fits_the_reference_gpu_limits() {
    // OD-3 / D39 : 2 tuiles de 10 800 x 10 800 (hémisphères de la Terre à 21 600 x 10 800) : sous la limite de dimension
    // du GPU de référence, qui refuse en revanche la même carte en une seule texture de 21 600 px.
    let gpu = context();
    let limits = gpu.device.limits();
    assert!(
        limits.max_texture_dimension_2d >= 10_800,
        "tuile de 10 800 px refusée"
    );
    assert!(limits.max_texture_array_layers >= 2);
    eprintln!(
        "max_texture_dimension_2d = {} : 21 600 px en une texture {}",
        limits.max_texture_dimension_2d,
        if limits.max_texture_dimension_2d >= 21_600 {
            "possible"
        } else {
            "IMPOSSIBLE"
        }
    );
}

#[test]
fn generated_textures_in_assets_load_and_upload_when_present() {
    // Textures produites par `tools/textures/build_textures.py` (hors git, D49) : si elles sont là, chacune doit être
    // lue (KTX2, DFD BC7), acceptée par le GPU (BC, limites de dimension) et conforme à CA-61 (largeur >= 4 096 px,
    // Terre >= 21 600 px au total) hors exceptions actées (Uranus, Neptune, anneaux, solutions d'attente).
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/textures");
    let has_ktx2 = std::fs::read_dir(&dir)
        .map(|d| {
            d.filter_map(Result::ok)
                .any(|e| e.path().extension().is_some_and(|x| x == "ktx2"))
        })
        .unwrap_or(false);
    if !has_ktx2 {
        eprintln!("aucun KTX2 généré dans assets/textures : test ignoré");
        return;
    }
    let gpu = context();
    let mut pass = super::gpu_tests::unit_planets(&gpu);
    let report = pass.load_textures(&gpu, &dir);
    assert!(
        report.failed.is_empty(),
        "textures refusées : {:?}",
        report.failed
    );
    eprintln!(
        "chargées : {:?}, VRAM {:.1} Mo",
        report.loaded,
        pass.materials().total_bytes() as f64 / 1.0e6
    );
    if let Some(slot) = pass.materials().slot("earth") {
        assert_eq!(
            pass.materials().tiles(Some(slot)),
            2,
            "Terre en deux hémisphères"
        );
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Images d'illustration (hors critères). Écrites seulement si `PANDORA_R1_SHOTS` désigne un dossier : RGBA8 brut
// `<nom>_<largeur>x<hauteur>.rgba`, à convertir. Utilisent les textures réelles de `assets/textures/*.ktx2` (générées
// par `tools/textures/build_textures.py`) : sans elles, le test ne fait rien.
// ---------------------------------------------------------------------------------------------------------------------

fn write_shot(dir: &std::path::Path, name: &str, size: [u32; 2], rgba: &[u8]) {
    let path = dir.join(format!("{name}_{}x{}.rgba", size[0], size[1]));
    std::fs::write(path, rgba).expect("écriture de la capture");
}

fn marker(position: DVec3, selected: bool) -> MarkerDraw {
    MarkerDraw {
        position: pos(position),
        label_px: None,
        selected,
    }
}

/// Direction (repère « sphère », orientation identité) de la longitude `lon_deg` (est positif) et de la latitude `lat_deg`.
fn on_sphere(lon_deg: f64, lat_deg: f64) -> DVec3 {
    let (lon, lat) = (lon_deg.to_radians(), lat_deg.to_radians());
    DVec3::new(lat.cos() * lon.cos(), lat.sin(), -lat.cos() * lon.sin())
}

#[test]
fn illustration_shots_when_requested() {
    let Some(dir) = std::env::var_os("PANDORA_R1_SHOTS").map(std::path::PathBuf::from) else {
        return;
    };
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/textures");
    if !assets.join("earth.ktx2").exists() {
        eprintln!("assets/textures/earth.ktx2 absent : captures ignorées");
        return;
    }
    std::fs::create_dir_all(&dir).expect("dossier");
    let gpu = context();
    let mut planets = super::gpu_tests::unit_planets(&gpu);
    let report = planets.load_textures(&gpu, &assets);
    eprintln!(
        "textures chargées : {:?}, refusées : {:?}",
        report.loaded, report.failed
    );
    let mut overlay = OverlayPass::new(&gpu, &formats()).expect("overlay");
    let size = [1920u32, 1080u32];
    let shot = |planets: &mut PlanetsPass,
                overlay: &mut OverlayPass,
                name: &str,
                frame: &RenderFrame<'_>| {
        let image = render_passes(&gpu, &mut [planets, overlay], frame, size);
        write_shot(&dir, name, size, &image);
    };
    let radius = 6.371e6;

    // Terre à 400 km (D39, altitude minimale) puis à 2 000 km (limite de netteté de la texture 21 600 px), au-dessus
    // de l'Europe de l'Ouest, regard incliné de 55 degrés vers l'horizon. Soleil du côté de la caméra.
    let earth = [body(DVec3::ZERO, radius, DQuat::IDENTITY, "earth")];
    for (name, altitude) in [("earth_400km", 4.0e5), ("earth_2000km", 2.0e6)] {
        let up = on_sphere(5.0, 40.0);
        let eye = up * (radius + altitude);
        let east = DVec3::new(-up.z, 0.0, up.x).normalize();
        let forward =
            (-up * 55.0_f64.to_radians().cos() + east * 55.0_f64.to_radians().sin()).normalize();
        let cam = CameraView::looking_along(pos(eye), forward, up, std::f64::consts::FRAC_PI_3);
        let frame = RenderFrame {
            camera: cam,
            lights: &[crate::LightSource::sun(pos(
                on_sphere(-25.0, 25.0) * 1.496e11
            ))],
            bodies: &earth,
            points: &[],
            markers: &[],
            radius_scale: 1.0,
            t_tdb_s: 0.0,
            light_time: None,
        };
        shot(&mut planets, &mut overlay, name, &frame);
    }

    // Saturne et ses anneaux, échelle réelle puis agrandie ; 3 000 masses-tests et deux marqueurs (le second sélectionné).
    let saturn_tilt = DQuat::from_rotation_z(26.7_f64.to_radians());
    let saturn = [body(DVec3::ZERO, 6.0268e7, saturn_tilt, "saturn")];
    let belt: Vec<UniversePos> = (0..3000u32)
        .map(|i| {
            let a = f64::from(i) * 2.399_963;
            let d = 4.0e8 + 1.2e9 * f64::from(i % 97) / 97.0;
            pos(DVec3::new(
                d * a.cos(),
                8.0e7 * (a * 3.0).sin(),
                d * a.sin(),
            ))
        })
        .collect();
    let small = [
        marker(DVec3::new(-2.0e8, 3.0e7, 2.0e8), false),
        marker(DVec3::new(5.5e8, -1.0e8, -4.0e8), true),
    ];
    let sun_default = DVec3::new(1.4e12, 0.5e12, 0.2e12);
    // Soleil du même côté du plan des anneaux que la caméra pour la vue agrandie (face éclairée).
    let sun_ring_lit = DVec3::new(0.6e12, 1.2e12, 0.6e12);
    for (name, scale, from, sun) in [
        (
            "saturn_real",
            1.0,
            DVec3::new(2.2e8, 0.6e8, 3.0e8),
            sun_default,
        ),
        (
            "saturn_enlarged",
            crate::frame::ENLARGED_RADIUS_SCALE,
            // Anneaux agrandis (x20) : rayon extérieur 2,8e9 m ; à 5,5e9 m ils tiennent entiers dans le champ de 60 degrés,
            // vus à ~29 degrés au-dessus du plan des anneaux (normale = +Y tourné de 26,7 degrés autour de Z).
            DVec3::new(0.45e9, 2.67e9, 4.78e9),
            sun_ring_lit,
        ),
    ] {
        let frame = RenderFrame {
            camera: camera(from, DVec3::ZERO),
            lights: &[crate::LightSource::sun(pos(sun))],
            bodies: &saturn,
            points: &belt,
            markers: &small,
            radius_scale: scale,
            t_tdb_s: 0.0,
            light_time: None,
        };
        shot(&mut planets, &mut overlay, name, &frame);
    }

    // Vue d'ensemble Terre + Lune à 10^8 m, échelle réelle puis agrandie (positions inchangées).
    let pair = [
        body(DVec3::ZERO, radius, DQuat::from_rotation_y(-1.2), "earth"),
        body(
            DVec3::new(3.844e8, 0.0, 0.0),
            1.7374e6,
            DQuat::from_rotation_y(2.0),
            "moon",
        ),
    ];
    let cam = camera(DVec3::new(1.9e8, 1.2e8, 2.6e8), DVec3::new(1.9e8, 0.0, 0.0));
    for (name, scale) in [
        ("overview_real", 1.0),
        ("overview_enlarged", crate::frame::ENLARGED_RADIUS_SCALE),
    ] {
        let frame = RenderFrame {
            camera: cam,
            lights: &[crate::LightSource::sun(pos(DVec3::new(
                1.0e12, 0.0, 0.5e12,
            )))],
            bodies: &pair,
            points: &[],
            markers: &[],
            radius_scale: scale,
            t_tdb_s: 0.0,
            light_time: None,
        };
        shot(&mut planets, &mut overlay, name, &frame);
    }
}
