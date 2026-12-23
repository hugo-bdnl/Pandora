//! R3c : passe `stars` sur le GPU réel (adaptateur Vulkan, couches de validation actives), mesurée dans le tampon HDR.
//!
//! Géométrie 3D (parallaxe, mouvement propre, 1/d²), plage dynamique `Rgba32Float` (ADR-0026), couleur, leviers de coût.
//! Les références sont calculées en f64 dans ce fichier (formule de `catalogue-etoiles.md` § 5, A-1).

#![allow(clippy::disallowed_methods)] // D3 concerne la physique ; ces tests construisent des poses et des mesures

mod support;

use glam::{DQuat, DVec3};
use pandora_coords::{CameraView, UniversePos};
use pandora_render::frame::{RenderFrame, StarDraw};
use pandora_render::photometry as ph;
use pandora_render::stars::color::{LUMA_WEIGHTS, shader_colour, star_rgb8};
use pandora_render::stars::propagation::{JULIAN_YEAR_S, STAR_EPOCH_TDB_S};
use pandora_render::validation;
use support::{Harness, Rendered, pos};

const FOV_Y: f64 = std::f64::consts::FRAC_PI_3;
const SIZE: [u32; 2] = [641, 361];
/// Demi-ouverture de la gaussienne (px) : `stars.wgsl::SIGMA_PX`.
const SIGMA_PX: f64 = 0.75;

fn star(direction: DVec3, distance_pc: f64, v_mag: f64, temperature_k: f32) -> StarDraw {
    StarDraw {
        direction_epoch_icrf: direction.normalize().as_vec3().to_array(),
        proper_motion_rad_per_yr: [0.0; 3],
        distance_pc: distance_pc as f32,
        v_mag: v_mag as f32,
        color_temperature_k: temperature_k,
    }
}

fn frame(cam: CameraView, t_tdb_s: f64) -> RenderFrame<'static> {
    RenderFrame {
        camera: cam,
        lights: vec![pandora_render::LightSource::sun(UniversePos::ORIGIN)].leak(),
        bodies: &[],
        points: &[],
        markers: &[],
        radius_scale: 1.0,
        t_tdb_s,
        light_time: None,
    }
}

/// Caméra en `from_m` (mètres depuis l'origine du catalogue), visée `forward`.
fn camera_looking(from_m: DVec3, forward: DVec3, up: DVec3) -> CameraView {
    CameraView::looking_along(pos(from_m), forward, up, FOV_Y)
}

fn render_stars(h: &mut Harness, cam: CameraView, t_tdb_s: f64, stars: &[StarDraw]) -> Rendered {
    h.graph.set_stars(&h.gpu, UniversePos::ORIGIN, stars);
    let image = h.render(&frame(cam, t_tdb_s));
    h.graph.set_stars(&h.gpu, UniversePos::ORIGIN, &[]);
    image
}

fn luminance(p: [f32; 4]) -> f32 {
    LUMA_WEIGHTS[0] * p[0] + LUMA_WEIGHTS[1] * p[1] + LUMA_WEIGHTS[2] * p[2]
}

fn nonzero_pixels(image: &Rendered) -> usize {
    image
        .hdr
        .iter()
        .filter(|p| p[..3].iter().any(|c| *c != 0.0))
        .count()
}

/// Projection f64 d'une direction monde en pixels (origine en haut à gauche, centre de pixel à +0,5).
fn project(cam: &CameraView, direction: DVec3, size: [u32; 2]) -> Option<(f64, f64)> {
    let v = cam.orientation.conjugate() * direction.normalize();
    if v.z >= 0.0 {
        return None;
    }
    let (w, h) = (f64::from(size[0]), f64::from(size[1]));
    let tan_y = (cam.fov_y_rad * 0.5).tan();
    let tan_x = tan_y * w / h;
    let (tx, ty) = (v.x / -v.z, v.y / -v.z);
    Some(((tx / tan_x * 0.5 + 0.5) * w, (0.5 - ty / tan_y * 0.5) * h))
}

/// Centroïde de luminance (px) dans une fenêtre de demi-côté `radius` autour de `around`.
fn centroid(image: &Rendered, around: (f64, f64), radius: i64) -> (f64, f64, f64) {
    let (cx, cy) = (around.0.floor() as i64, around.1.floor() as i64);
    let (mut sum, mut sx, mut sy) = (0.0f64, 0.0f64, 0.0f64);
    for y in (cy - radius).max(0)..=(cy + radius).min(i64::from(image.size[1]) - 1) {
        for x in (cx - radius).max(0)..=(cx + radius).min(i64::from(image.size[0]) - 1) {
            let l = f64::from(luminance(image.hdr_at(x as u32, y as u32)));
            sum += l;
            sx += l * (x as f64 + 0.5);
            sy += l * (y as f64 + 0.5);
        }
    }
    (sx / sum, sy / sum, sum)
}

/// Éclairement attendu (lux) d'une étoile de magnitude `v`.
fn lux(v: f64) -> f64 {
    ph::illuminance_lux(v)
}

fn assert_no_validation_errors(before: u64) {
    assert_eq!(
        validation::snapshot().errors,
        before,
        "erreur de validation wgpu"
    );
}

/// Vue de face : la caméra à l'origine regarde -Z.
fn forward_camera() -> CameraView {
    camera_looking(DVec3::ZERO, DVec3::NEG_Z, DVec3::Y)
}

#[test]
fn faint_v10_star_is_nonzero_in_hdr() {
    // Régression f16 (ADR-0026) : une étoile de V = 10 vaut ~9e-10 dans le tampon, ce que `Rgba16Float` arrondit à 0.
    let mut h = Harness::new([1920, 1080], None); // 1080p, champ 60 degrés : le cas de l'ADR-0026
    let errors = validation::snapshot().errors;
    let image = render_stars(
        &mut h,
        forward_camera(),
        STAR_EPOCH_TDB_S,
        &[star(DVec3::NEG_Z, 100.0, 10.0, 5772.0)],
    );
    let (_, _, peak) = image.hdr_argmax();
    assert!(peak > 0.0, "étoile de V = 10 nulle dans le tampon HDR");
    let flux = image.integrated_illuminance_lux(FOV_Y);
    eprintln!(
        "V = 10 : crête {peak:.3e}, flux {flux:.4e} lx (attendu {:.4e})",
        lux(10.0)
    );
    assert!((flux / lux(10.0) - 1.0).abs() < 0.02, "flux {flux:e}");
    assert_no_validation_errors(errors);
}

#[test]
fn star_below_visibility_at_maximum_exposure_is_dropped() {
    // Levier 2 : une étoile invisible même à l'exposition maximale (V = 14 : crête 6e-5 contre un seuil de 1,5e-4)
    // reçoit un quadrilatère dégénéré.
    let mut h = Harness::new(SIZE, None);
    let image = render_stars(
        &mut h,
        forward_camera(),
        STAR_EPOCH_TDB_S,
        &[star(DVec3::NEG_Z, 100.0, 14.0, 5772.0)],
    );
    assert_eq!(nonzero_pixels(&image), 0);
}

#[test]
fn parallax_of_a_star_at_1_3_pc_seen_from_1e5_au_matches_analytic() {
    // Proxima : 1,3 pc, vue de 10^5 au perpendiculairement (déplacement de 20,5 degrés). La caméra vise 10 degrés à côté
    // de la position calculée en f64 : l'étoile n'est pas au centre de l'image.
    let size = [1280, 720];
    let mut h = Harness::new(size, None);
    let errors = validation::snapshot().errors;
    let d_pc = 1.3;
    let obs_m = DVec3::new(0.0, 1.0e5 * ph::AU_M, 0.0);
    let obs_pc = obs_m / ph::PARSEC_M;
    let u0 = DVec3::X;
    let p = d_pc * u0 - obs_pc;
    let forward = DQuat::from_axis_angle(DVec3::Z, 10f64.to_radians()) * p.normalize();
    let cam = camera_looking(obs_m, forward, DVec3::Z);
    let expected = project(&cam, p, size).expect("devant la caméra");
    let image = render_stars(
        &mut h,
        cam,
        STAR_EPOCH_TDB_S,
        &[star(u0, d_pc, 0.0, 5772.0)],
    );
    let (x, y, _) = centroid(&image, expected, 8);
    let err = ((x - expected.0).powi(2) + (y - expected.1).powi(2)).sqrt();
    eprintln!(
        "parallaxe : mesuré ({x:.3}, {y:.3}), attendu ({:.3}, {:.3}), écart {err:.3} px",
        expected.0, expected.1
    );
    assert!(err <= 0.5, "écart {err} px");
    // Sans parallaxe l'étoile serait à ~20 degrés de là : au moins 400 px.
    let naive = project(&cam, u0, size).expect("devant");
    assert!(((naive.0 - expected.0).powi(2) + (naive.1 - expected.1).powi(2)).sqrt() > 200.0);
    assert_no_validation_errors(errors);
}

#[test]
fn proper_motion_moves_the_star_with_the_date_without_new_set_stars() {
    // Étoile de Barnard fictive : 10,3 "/an. À +50 ans elle s'est déplacée de ~2,5e-3 rad (4,6 px) ; le catalogue n'est
    // pas téléversé de nouveau, seule `t_tdb_s` change.
    let mut h = Harness::new(SIZE, None);
    let arcsec = std::f64::consts::PI / 648_000.0;
    let u0 = DVec3::NEG_Z;
    let pm = DVec3::X * (10.3 * arcsec); // rad par an julien, perpendiculaire à la visée
    let mut s = star(u0, 1.83, 3.0, 3200.0);
    s.proper_motion_rad_per_yr = pm.as_vec3().to_array();
    let cam = forward_camera();
    h.graph.set_stars(&h.gpu, UniversePos::ORIGIN, &[s]);
    for years in [-40.0, 0.0, 50.0] {
        let t = STAR_EPOCH_TDB_S + years * JULIAN_YEAR_S;
        let image = h.render(&frame(cam, t));
        let u = (u0 + pm * years).normalize();
        let expected = project(&cam, u, SIZE).expect("devant");
        let (x, y, _) = centroid(&image, expected, 6);
        let err = ((x - expected.0).powi(2) + (y - expected.1).powi(2)).sqrt();
        eprintln!(
            "{years:+} ans : écart {err:.3} px (déplacement {:.2} px)",
            expected.0 - f64::from(SIZE[0]) / 2.0
        );
        assert!(err <= 0.2, "{years} ans : écart {err} px");
    }
}

#[test]
fn illuminance_follows_camera_distance_constantes_table() {
    // `constantes.md`, table de CA-62 (b) : Sirius (V = -1,44, 1/ϖ = 2,637 pc) vue d'une caméra à 10^5 au du Soleil,
    // trois géométries ; rapport de flux Soleil / Sirius 1,391 (perpendiculaire), 1,886 (côté opposé), 0,896 (vers).
    let d_cat = 1.0 / 0.37921 * 206_264.806_247 * ph::AU_M / ph::PARSEC_M;
    let big_d = 1.0e5 * ph::AU_M;
    let u = DVec3::new(0.5, 0.5, 0.5f64.sqrt()).normalize();
    let w = u.cross(DVec3::Z).normalize();
    let m_sun = ph::apparent_magnitude(ph::SUN_ABSOLUTE_MAGNITUDE_V, big_d);
    let mut h = Harness::new([640, 360], None);
    let errors = validation::snapshot().errors;
    for (name, direction, table) in [
        ("perpendiculaire", w, 1.391),
        ("côté opposé", -u, 1.886),
        ("vers Sirius", u, 0.896),
    ] {
        let obs_m = big_d * direction;
        let p = d_cat * u - obs_m / ph::PARSEC_M;
        let cam = camera_looking(obs_m, p, DVec3::Z);
        let image = render_stars(
            &mut h,
            cam,
            STAR_EPOCH_TDB_S,
            &[star(u, d_cat, -1.44, 9940.0)],
        );
        let measured = image.integrated_illuminance_lux(FOV_Y);
        let m_cam = -1.44 + 5.0 * (p.length() / d_cat).log10();
        let expected = lux(m_cam);
        let ratio = 10f64
            .powf(-0.4 * (m_sun + 2.5 * (measured / ph::ZERO_MAGNITUDE_ILLUMINANCE_LUX).log10()));
        eprintln!(
            "{name} : m_Sirius {m_cam:.3}, flux {measured:.4e} lx (attendu {expected:.4e}), rapport Soleil/Sirius {ratio:.3} (table {table})"
        );
        assert!((measured / expected - 1.0).abs() <= 0.01, "{name} : flux");
        assert!(
            (ratio / table - 1.0).abs() <= 0.01,
            "{name} : rapport {ratio} contre {table}"
        );
    }
    assert_no_validation_errors(errors);
}

#[test]
fn star_colour_reaches_the_hdr_buffer_without_changing_the_flux() {
    // CA-62 d sur le GPU : une étoile de 3 500 K et une étoile blanche de même V ont la même luminance ; la teinte
    // du pixel central est celle du shader (`shader_colour`).
    let mut h = Harness::new(SIZE, None);
    let white = render_stars(
        &mut h,
        forward_camera(),
        STAR_EPOCH_TDB_S,
        &[star(DVec3::NEG_Z, 50.0, 2.0, f32::NAN)],
    );
    let warm = render_stars(
        &mut h,
        forward_camera(),
        STAR_EPOCH_TDB_S,
        &[star(DVec3::NEG_Z, 50.0, 2.0, 3500.0)],
    );
    let (a, b) = (
        white.integrated_illuminance_lux(FOV_Y),
        warm.integrated_illuminance_lux(FOV_Y),
    );
    assert!((a / b - 1.0).abs() < 2e-3, "{a:e} contre {b:e}");
    let centre = warm.hdr_at(SIZE[0] / 2, SIZE[1] / 2);
    let y = luminance(centre);
    let want = shader_colour(star_rgb8(Some(3500.0)));
    for i in 0..3 {
        assert!(
            (centre[i] / y / want[i] - 1.0).abs() < 0.01,
            "canal {i} : {centre:?} contre {want:?}"
        );
    }
    assert!(
        centre[0] > centre[2] * 2.0,
        "une étoile K doit être rouge : {centre:?}"
    );
    let w = white.hdr_at(SIZE[0] / 2, SIZE[1] / 2);
    assert!(
        (w[0] - w[1]).abs() <= 1e-4 * w[1] && (w[1] - w[2]).abs() <= 1e-4 * w[1],
        "blanc : {w:?}"
    );
}

#[test]
fn small_quad_keeps_flux_within_2e_3() {
    // Levier 1 : une étoile dont la crête vaut 12 fois le seuil d'invisibilité à l'exposition maximale reçoit un
    // quadrilatère réduit (demi-côté 3,5 px, soit au plus 7 x 7 pixels contre 8 x 8) sans perdre plus de 2e-3 de son flux, quel que soit
    // son décalage sous-pixel.
    let (w, hh) = (f64::from(SIZE[0]), f64::from(SIZE[1]));
    let tan_y = (FOV_Y * 0.5).tan();
    let tan_x = tan_y * w / hh;
    let pixel_tan = (2.0 * tan_x / w, 2.0 * tan_y / hh);
    let omega_centre = pixel_tan.0 * pixel_tan.1;
    let peak_target = 12.0 * ph::POINT_SOURCE_INVISIBLE_DISPLAY / ph::max_display_scale(0.0);
    let gaussian_peak = 1.0 / (2.0 * std::f64::consts::PI * SIGMA_PX * SIGMA_PX);
    let lux_star = peak_target * omega_centre / gaussian_peak / ph::HDR_PRE_EXPOSURE;
    let v = -2.5 * (lux_star / ph::ZERO_MAGNITUDE_ILLUMINANCE_LUX).log10();
    let mut h = Harness::new(SIZE, None);
    for (dx, dy) in [
        (0.0, 0.0),
        (0.5, 0.5),
        (0.25, -0.75),
        (0.9, 0.1),
        (-0.4, 0.45),
        (0.49, -0.49),
        (-0.5, 0.0),
        (0.0, 0.5),
    ] {
        let dir = DVec3::new(dx * pixel_tan.0, -dy * pixel_tan.1, -1.0);
        let image = render_stars(
            &mut h,
            forward_camera(),
            STAR_EPOCH_TDB_S,
            &[star(dir, 100.0, v, 5772.0)],
        );
        let flux = image.integrated_illuminance_lux(FOV_Y);
        let count = nonzero_pixels(&image);
        eprintln!(
            "V {v:.2}, décalage ({dx}, {dy}) : flux {:+.2e} relatif, {count} pixels",
            flux / lux(v) - 1.0
        );
        assert!(
            (flux / lux(v) - 1.0).abs() <= 2e-3,
            "décalage ({dx}, {dy}) : flux {flux:e} contre {:e}",
            lux(v)
        );
        assert!(
            count <= 49,
            "décalage ({dx}, {dy}) : {count} pixels non nuls (quadrilatère trop grand)"
        );
        assert!(count >= 4);
    }
}

#[test]
fn off_screen_star_emits_no_fragment() {
    // Levier 2 : une étoile hors champ (ou derrière la caméra) n'écrit aucun pixel ; une étoile juste hors de l'image
    // dont l'aile entre dans l'image n'est PAS rejetée (le rejet tient compte du demi-côté du quadrilatère).
    let (w, hh) = (f64::from(SIZE[0]), f64::from(SIZE[1]));
    let tan_y = (FOV_Y * 0.5).tan();
    let tan_x = tan_y * w / hh;
    let mut h = Harness::new(SIZE, None);
    let errors = validation::snapshot().errors;
    let far = [
        DVec3::new(3.0, 0.0, -1.0),
        DVec3::new(-3.0, 0.2, -1.0),
        DVec3::new(0.0, 5.0, -1.0),
        DVec3::new(0.0, -5.0, -1.0),
        DVec3::new(0.0, 0.0, 1.0),
        DVec3::new(1.0, 0.0, 0.0),
        DVec3::new(-(tan_x + 200.0 * 2.0 * tan_x / w), 0.0, -1.0),
    ];
    let stars: Vec<StarDraw> = far.iter().map(|d| star(*d, 100.0, -1.0, 5772.0)).collect();
    let image = render_stars(&mut h, forward_camera(), STAR_EPOCH_TDB_S, &stars);
    assert_eq!(nonzero_pixels(&image), 0, "des fragments hors champ");
    // 1,5 px à gauche du bord : l'aile (sigma 0,75 px) atteint la première colonne.
    let edge = DVec3::new(-(tan_x + 1.5 * 2.0 * tan_x / w), 0.0, -1.0);
    let image = render_stars(
        &mut h,
        forward_camera(),
        STAR_EPOCH_TDB_S,
        &[star(edge, 100.0, 0.0, 5772.0)],
    );
    let edge_light: f32 = (0..SIZE[1]).map(|y| luminance(image.hdr_at(0, y))).sum();
    assert!(
        edge_light > 0.0,
        "l'aile d'une étoile voisine du bord a disparu"
    );
    assert_no_validation_errors(errors);
}
