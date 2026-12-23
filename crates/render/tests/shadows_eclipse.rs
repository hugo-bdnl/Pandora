//! Lot 2a : ombres et éclipses Terre-Lune par le graphe complet (adaptateur Vulkan réel, tampon HDR linéaire avant tonemapping).
//!
//! - CA-120 (volet sphère), de bout en bout : la fraction du flux solaire lue dans les pixels de la Lune en éclipse partielle
//!   est celle du modèle CPU (`TOL-70 b`) ; le noyau de calcul isolé est testé dans `shadows::gpu_tests`.
//! - CA-124 : Lune au maximum de la totalité (géométrie réelle du 2026-03-03) : disque non noir, luminance moyenne > 0, moyennes
//!   des canaux R > G > B ; éclairement rendu dans l'ombre aux cinq `q` de `TOL-76` contre le profil de référence hors ligne.
//! - CA-125 : éclipse totale de Soleil du 2026-08-12 : la luminance moyenne des pixels d'atmosphère dans l'ombre de la Lune est
//!   inférieure à celle des pixels hors de l'ombre, masques calculés depuis la géométrie.

#![allow(clippy::disallowed_methods)]

mod support;

use glam::{DQuat, DVec3};
use pandora_coords::CameraView;
use pandora_render::frame::{BodyDraw, MaterialKey};
use pandora_render::photometry::{self, AU_M};
use pandora_render::shadows::{
    ShadowSet, ShadowSources, copper_q, cpu_sun_fraction, shadow_set_for, umbra,
};
use support::eclipse::{self};
use support::eclipse_scene::{
    EARTH_RADIUS_M, MOON_RADIUS_M, SUN_RADIUS_M, Scene, camera_world_position, pixel_ray,
    ray_sphere,
};
use support::{Harness, Rendered, pos};

/// Albédo de la sphère sans texture (`DEFAULT_SPHERE_COLOR` de `geometry.rs`).
const DEFAULT_ALBEDO: f64 = 0.6;
/// `TOL-76` : écart relatif maximal par canal du profil rendu contre le profil de référence.
const TOL_76: f64 = 0.10;
/// `TOL-70 (b)` côté test : 1e-4 (voir `shadows::gpu_tests`) ; le rendu de bout en bout mesure ~3e-6.
const TOL_70_B: f64 = 1.0e-4;
/// Compensation d'exposition (EV) des captures indicatives.
const CAPTURE_BIAS_EV: f64 = -3.0;

fn luminance(p: [f32; 4]) -> f64 {
    0.2126 * f64::from(p[0]) + 0.7152 * f64::from(p[1]) + 0.0722 * f64::from(p[2])
}

fn assets() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

/// Fraction `F` et éclairement cuivré `e` (RVB) au point `rel` (relatif au centre du récepteur, repère monde) du récepteur
/// `receiver`, d'après les données EXACTES du GPU (`ShadowSet` en f32) et le miroir CPU du shader.
fn cpu_light(set: &ShadowSet, rel: DVec3) -> (f64, [f64; 3]) {
    let f = cpu_sun_fraction(set, rel);
    let mut e = [0.0; 3];
    for i in 0..set.count() {
        if let Some(q) = copper_q(set, i, rel) {
            let profile = umbra::render_profile_at(q);
            for c in 0..3 {
                e[c] += profile[c];
            }
        }
    }
    (f, e)
}

/// Pixels de `size` dont le rayon coupe la sphère `(centre, rayon)`, avec le point d'impact (repère monde).
fn sphere_pixels(
    camera: &CameraView,
    size: [u32; 2],
    centre: DVec3,
    radius: f64,
) -> Vec<(u32, u32, DVec3)> {
    let eye = camera_world_position(camera);
    let mut out = Vec::new();
    for y in 0..size[1] {
        for x in 0..size[0] {
            let dir = pixel_ray(camera, size, x, y);
            if let Some(p) = ray_sphere(eye, dir, centre, radius) {
                out.push((x, y, p));
            }
        }
    }
    out
}

fn render(h: &mut Harness, scene: &Scene, camera: CameraView, bodies: &[BodyDraw]) -> Rendered {
    h.render(&scene.frame(camera, bodies))
}

/// CA-124 : la Lune au maximum de l'éclipse totale de Lune du 2026-03-03 n'est pas noire, et rougit.
#[test]
fn ca124_the_totally_eclipsed_moon_is_lit_and_red() {
    let scene = Scene::lunar_eclipse_max();
    let (offset, depth) = scene.moon_axis_offset_and_depth();
    eprintln!(
        "2026-03-03 11:34:52 TDB : Lune à {:.0} km de la Terre, {:.0} km de l'axe de l'ombre",
        depth / 1e3,
        offset / 1e3
    );
    let size = [960, 540];
    let mut h = Harness::new(size, None);
    let camera = scene.lunar_camera(2.4);
    let bodies = scene.bodies();
    let image = render(&mut h, &scene, camera, &bodies);
    let pixels = sphere_pixels(&camera, size, scene.moon, MOON_RADIUS_M);
    assert!(
        pixels.len() > 10_000,
        "disque lunaire : {} px",
        pixels.len()
    );
    let mut mean = [0.0_f64; 3];
    for (x, y, _) in &pixels {
        let p = image.hdr_at(*x, *y);
        for c in 0..3 {
            mean[c] += f64::from(p[c]);
        }
    }
    for m in &mut mean {
        *m /= pixels.len() as f64;
    }
    let mean_luminance = 0.2126 * mean[0] + 0.7152 * mean[1] + 0.0722 * mean[2];
    // Contrôle : la Lune est toute dans l'ombre (F = 0 en tout point du disque) : la lumière vue est la lumière réfractée.
    let frame = scene.frame(camera, &bodies);
    let (set, _) = shadow_set_for(&ShadowSources { frame: &frame }, 2, DQuat::IDENTITY);
    let lit = pixels
        .iter()
        .filter(|(_, _, p)| cpu_sun_fraction(&set, *p - scene.moon) > 0.0)
        .count();
    eprintln!(
        "CA-124 (b) : Lune {} px, moyennes HDR R {:.4e} G {:.4e} B {:.4e} (valeurs stockées, x pré-exposition) ; luminance moyenne {:.4e} ; {} px avec F > 0",
        pixels.len(),
        mean[0],
        mean[1],
        mean[2],
        mean_luminance,
        lit
    );
    assert_eq!(
        lit, 0,
        "au maximum de la totalité la Lune est dans l'ombre pleine"
    );
    assert!(mean_luminance > 0.0, "disque lunaire noir");
    assert!(mean.iter().all(|m| *m > 0.0));
    assert!(
        mean[0] > mean[1] && mean[1] > mean[2],
        "R > G > B attendu (Lune cuivrée) : {mean:?}"
    );
    // Contrôle négatif : sans ombres la Lune est la pleine Lune, des milliers de fois plus brillante.
    h.graph.settings().set_shadows_enabled(false);
    let full = render(&mut h, &scene, camera, &bodies);
    h.graph.settings().set_shadows_enabled(true);
    let full_mean: f64 = pixels
        .iter()
        .map(|(x, y, _)| luminance(full.hdr_at(*x, *y)))
        .sum::<f64>()
        / pixels.len() as f64;
    eprintln!(
        "CA-124 : luminance moyenne de la même Lune sans ombre {:.4e} : rapport {:.2e} ({:.1} mag)",
        full_mean,
        mean_luminance / full_mean,
        -2.5 * (mean_luminance / full_mean).log10()
    );
    assert!(mean_luminance < 0.01 * full_mean);
}

/// CA-124 / `TOL-76` : éclairement RVB rendu dans l'ombre de la Terre, à q = 0 ; 0,25 ; 0,5 ; 0,75 ; 0,95, contre le profil de
/// référence hors ligne (calcul quatre fois plus fin que la table livrée). La Lune est placée sur l'axe à distance moyenne,
/// décalée de `q r_u` ; la caméra, entre la Terre et la Lune, la regarde le long de l'axe : le pixel central est le point
/// sous-terrestre, éclairé sous incidence normale.
#[test]
fn ca124_tol_76_rendered_irradiance_in_the_umbra_matches_the_reference_profile() {
    let reference =
        umbra::ProfileSolver::new(umbra::REFERENCE_QUALITY, umbra::AEROSOL_TRANSMISSION);
    let size = [256, 144];
    let mut h = Harness::new(size, None);
    let sun = DVec3::new(AU_M, 0.0, 0.0);
    let distance = umbra::MOON_DISTANCE_M;
    let mut worst = 0.0_f64;
    for q_target in [0.0, 0.25, 0.5, 0.75, 0.95] {
        // Rayon de l'ombre au point sous-terrestre de la Lune (à `distance - R_lune` derrière la Terre).
        let t_point = distance - MOON_RADIUS_M;
        let r_u = umbra::umbra_radius(
            EARTH_RADIUS_M * (1.0 + umbra::DANJON_ENLARGEMENT),
            t_point,
            SUN_RADIUS_M,
            AU_M,
        );
        let moon = DVec3::new(-distance, q_target * r_u, 0.0);
        let bodies = [
            BodyDraw {
                key: 1,
                position: pos(DVec3::ZERO),
                radius_m: EARTH_RADIUS_M,
                orientation: DQuat::IDENTITY,
                material: MaterialKey("earth".to_owned()),
                shape: None,
                emission: None,
                tint: None,
            },
            BodyDraw {
                key: 2,
                position: pos(moon),
                radius_m: MOON_RADIUS_M,
                orientation: DQuat::IDENTITY,
                material: MaterialKey("moon".to_owned()),
                shape: None,
                emission: None,
                tint: None,
            },
        ];
        let eye = moon + DVec3::new(2.0e7, 0.0, 0.0);
        let camera = CameraView::looking_along(pos(eye), -DVec3::X, DVec3::Y, 0.01);
        let frame = pandora_render::RenderFrame {
            camera,
            lights: &[pandora_render::LightSource::sun(pos(sun))],
            bodies: &bodies,
            points: &[],
            markers: &[],
            radius_scale: 1.0,
            t_tdb_s: 0.0,
            light_time: None,
        };
        let image = h.render(&frame);
        // Moyenne 2 x 2 symétrique autour du centre exact de l image (champ de 0,01 rad : 1,4 km par pixel sur la Lune).
        let mut rgb = [0.0_f64; 3];
        for dy in 0..2 {
            for dx in 0..2 {
                let p = image.hdr_at(size[0] / 2 - 1 + dx, size[1] / 2 - 1 + dy);
                for c in 0..3 {
                    rgb[c] += f64::from(p[c]) / 4.0;
                }
            }
        }
        let base = DEFAULT_ALBEDO * photometry::lambert_hdr_scale((sun - moon).length());
        let rendered = rgb.map(|v| v / base);
        let (set, _) = shadow_set_for(&ShadowSources { frame: &frame }, 1, DQuat::IDENTITY);
        let rel = DVec3::new(MOON_RADIUS_M, 0.0, 0.0);
        let (f, _) = cpu_light(&set, rel);
        let q = copper_q(&set, 0, rel).expect("dans le domaine du profil");
        assert!(
            (q - q_target).abs() < 1e-3,
            "la scène doit viser q = {q_target} : q = {q}"
        );
        let expected = reference.at_q(q);
        let mut line = format!(
            "q = {q:.3} (visé {q_target}) : F = {f:.0} ; e rendu R {:.3e} G {:.3e} B {:.3e} ; référence R {:.3e} G {:.3e} B {:.3e} ; écarts relatifs",
            rendered[0], rendered[1], rendered[2], expected[0], expected[1], expected[2]
        );
        assert_eq!(f, 0.0, "q = {q} : dans l'ombre pleine");
        for c in 0..3 {
            let err = (rendered[c] / expected[c] - 1.0).abs();
            worst = worst.max(err);
            line += &format!(" {:+.2}%", 100.0 * (rendered[c] / expected[c] - 1.0));
            assert!(
                err <= TOL_76,
                "q = {q} canal {c} : rendu {:.4e}, référence {:.4e} ({:.1} % > TOL-76)",
                rendered[c],
                expected[c],
                100.0 * err
            );
        }
        eprintln!("{line}");
    }
    eprintln!(
        "CA-124 TOL-76 : écart relatif maximal {:.2} % (seuil {:.0} %)",
        100.0 * worst,
        100.0 * TOL_76
    );
}

/// CA-120 (volet sphère) de bout en bout : la Lune en éclipse partielle (50 minutes avant le maximum du 2026-03-03), pixel par
/// pixel, contre `albédo x E x cos x (F + e)` du modèle CPU sur les mêmes données.
#[test]
fn ca120_the_rendered_moon_in_a_partial_eclipse_matches_the_cpu_model_per_pixel() {
    let scene = Scene::at(
        &eclipse::MARCH_3,
        eclipse::LUNAR_ECLIPSE_MAX_TDB_S - 50.0 * 60.0,
    );
    let (offset, _) = scene.moon_axis_offset_and_depth();
    eprintln!(
        "maximum - 50 min : Lune à {:.0} km de l'axe de l'ombre",
        offset / 1e3
    );
    let size = [960, 540];
    let mut h = Harness::new(size, None);
    let camera = scene.lunar_camera(2.4);
    let bodies = scene.bodies();
    let frame = scene.frame(camera, &bodies);
    let image = h.render(&frame);
    let (set, stats) = shadow_set_for(&ShadowSources { frame: &frame }, 2, DQuat::IDENTITY);
    assert_eq!(stats, pandora_render::shadows::ShadowStats::default());
    let base = DEFAULT_ALBEDO * photometry::lambert_hdr_scale((scene.sun - scene.moon).length());
    let to_sun = (scene.sun - scene.moon).normalize();
    let pixels = sphere_pixels(&camera, size, scene.moon, MOON_RADIUS_M);
    let (mut worst, mut count, mut shadowed, mut penumbral) = (0.0_f64, 0, 0, 0);
    for (x, y, p) in pixels.iter().step_by(3) {
        let rel = *p - scene.moon;
        let cos = rel.normalize().dot(to_sun);
        if cos < 0.3 {
            continue;
        }
        let (f, e) = cpu_light(&set, rel);
        shadowed += usize::from(f == 0.0);
        penumbral += usize::from(f > 0.0 && f < 1.0);
        let px = image.hdr_at(*x, *y);
        for c in 0..3 {
            let expected = base * cos * (f + e[c]);
            let err = (f64::from(px[c]) - expected).abs() / base;
            worst = worst.max(err);
        }
        count += 1;
    }
    eprintln!(
        "CA-120 de bout en bout : {count} pixels (ombre pleine {shadowed}, pénombre {penumbral}) : écart absolu maximal {worst:.2e} (en fraction de l'éclairement solaire ; seuil {TOL_70_B:.0e})"
    );
    assert!(
        shadowed > 100 && penumbral > 100,
        "la scène doit traverser le bord de l'ombre"
    );
    assert!(worst <= TOL_70_B, "{worst:e}");
}

/// Luminance moyenne d'un ensemble de pixels.
fn mean_luminance(image: &Rendered, pixels: &[(u32, u32)]) -> f64 {
    pixels
        .iter()
        .map(|(x, y)| luminance(image.hdr_at(*x, *y)))
        .sum::<f64>()
        / pixels.len() as f64
}

/// CA-125 : éclipse totale de Soleil du 2026-08-12 vue de l'espace, la Terre à albédo nul (seule l'atmosphère éclaire les
/// pixels) : l'atmosphère dans l'ombre de la Lune est plus sombre que hors de l'ombre. Masques : le point d'impact du rayon sur
/// le sol, `F <= 0,05` (ombre) ou `F = 1` (hors pénombre), avec le Soleil à plus de 60 degrés d'élévation... au-dessus de
/// l'horizon local (incidence au sol cos > 0,3), calculés depuis la géométrie.
#[test]
fn ca125_the_atmosphere_in_the_moons_shadow_is_darker_than_outside_it() {
    let scene = Scene::solar_eclipse_max();
    let (offset, depth) = scene.moon_axis_offset_and_depth();
    eprintln!(
        "2026-08-12 17:47:05 TDB : Lune à {:.0} km de la Terre, {:.0} km de l'axe Soleil-Terre",
        depth / 1e3,
        offset / 1e3
    );
    let size = [960, 540];
    let camera = scene.solar_camera(0.55);
    let mut black_earth = Harness::new(size, None);
    let (black, _) = black_albedo();
    black_earth
        .graph
        .register_material(&black_earth.gpu, "earth", Some(&black), None);
    let bodies = scene.bodies();
    let frame = scene.frame(camera, &bodies);
    let (set, _) = shadow_set_for(&ShadowSources { frame: &frame }, 1, DQuat::IDENTITY);
    assert_eq!(set.count(), 1, "la Lune est l'occultant de la Terre");
    let eye = camera_world_position(&camera);
    // La caméra est sur la ligne Soleil-Terre : la scène sans ombre est de révolution autour de l'axe de l'image, et la
    // luminance d'un pixel d'atmosphère non ombré ne dépend que de sa distance au centre du disque (angle de vue et
    // épaisseur d'air). Les pixels d'ombre sont comparés aux pixels hors de l'ombre de MÊME distance au centre : la moyenne
    // brute est trompeuse (l'ombre tombe près du limbe, plus brillant que le centre du disque).
    let centre = pandora_render::markers::project_to_px(&camera, pos(scene.earth), size)
        .expect("Terre visible");
    let ring = |x: u32, y: u32| {
        let (dx, dy) = (
            f64::from(x) + 0.5 - f64::from(centre[0]),
            f64::from(y) + 0.5 - f64::from(centre[1]),
        );
        ((dx * dx + dy * dy).sqrt() / RING_WIDTH_PX) as usize
    };
    let (mut inside, mut outside) = (Vec::new(), Vec::new());
    for y in 0..size[1] {
        for x in 0..size[0] {
            let dir = pixel_ray(&camera, size, x, y);
            match path_visibility(eye, dir, &scene, &set) {
                Some(v) if v <= IN_SHADOW_MAX_VISIBILITY => inside.push((x, y)),
                Some(v) if v >= 0.999 => outside.push((x, y)),
                _ => {}
            }
        }
    }
    eprintln!(
        "pixels d'atmosphère : {} dans l'ombre (visibilité moyenne du trajet <= {IN_SHADOW_MAX_VISIBILITY}), {} hors de l'ombre",
        inside.len(),
        outside.len()
    );
    assert!(inside.len() >= 100 && outside.len() > 10_000);
    let on = black_earth.render(&frame);
    black_earth.graph.settings().set_shadows_enabled(false);
    let off = black_earth.render(&frame);
    black_earth.graph.settings().set_shadows_enabled(true);
    // Luminance moyenne hors de l'ombre par anneau.
    let rings = (f64::from(size[0]).hypot(f64::from(size[1])) / RING_WIDTH_PX) as usize + 2;
    let mut out_sum = vec![(0.0_f64, 0usize); rings];
    for (x, y) in &outside {
        let k = ring(*x, *y);
        out_sum[k].0 += luminance(on.hdr_at(*x, *y));
        out_sum[k].1 += 1;
    }
    // Pixels d'ombre : luminance moyenne, et celle des pixels hors de l'ombre de même anneau (mêmes poids par anneau).
    let (mut in_on, mut matched_out, mut n) = (0.0, 0.0, 0usize);
    for (x, y) in &inside {
        let (sum, count) = out_sum[ring(*x, *y)];
        if count < 50 {
            continue;
        }
        in_on += luminance(on.hdr_at(*x, *y));
        matched_out += sum / count as f64;
        n += 1;
    }
    assert!(n >= 100, "pixels d'ombre appariés : {n}");
    let (in_on, matched_out) = (in_on / n as f64, matched_out / n as f64);
    let (raw_in, raw_out) = (mean_luminance(&on, &inside), mean_luminance(&on, &outside));
    let (in_off, out_off) = (
        mean_luminance(&off, &inside),
        mean_luminance(&off, &outside),
    );
    let out_on = raw_out;
    eprintln!(
        "CA-125 : luminance moyenne (valeur stockée) des {n} pixels d'ombre appariés {in_on:.4e}, des pixels hors de l'ombre de même distance au centre {matched_out:.4e} (rapport {:.3}) ; moyennes brutes {raw_in:.4e} / {raw_out:.4e} ; mêmes pixels d'ombre sans ombres {in_off:.4e} (rapport {:.3}) ; hors de l'ombre avec / sans ombres {:.5}",
        in_on / matched_out,
        raw_in / in_off,
        out_on / out_off
    );
    assert!(
        in_on < matched_out,
        "atmosphère dans l'ombre {in_on:e} >= hors de l'ombre {matched_out:e}"
    );
    // Le contrôle : la baisse vient de l'ombre (même scène sans ombres), et l'ombre ne déborde pas hors de la pénombre.
    assert!(raw_in < 0.95 * in_off, "{raw_in:e} / {in_off:e}");
    assert!((out_on / out_off - 1.0).abs() < 1e-3);
}

/// Largeur (px) des anneaux de distance au centre du disque qui apparient les pixels d'ombre et les pixels hors de l'ombre.
const RING_WIDTH_PX: f64 = 4.0;
/// Visibilité moyenne du trajet (pondérée par la densité) au plus de laquelle un pixel est « dans l'ombre ».
const IN_SHADOW_MAX_VISIBILITY: f64 = 0.6;

/// Écart de l'espacement des points de contrôle livré (`DEFAULT_SHADOW_SPACING`) à l'évaluation à chaque pas, sur tous les pixels, en
/// fraction de la luminance SANS ombres du pixel. Renvoie l'écart maximal ; la scène doit contenir plus de 2 000 pixels
/// dont l'ombre change la luminance de plus de 1 %. Atmosphère de la Terre à albédo nul (seule la diffusion
/// compte), regard `camera`.
fn stride_error(name: &str, scene: &Scene, camera: CameraView, size: [u32; 2]) -> f64 {
    let mut h = Harness::new(size, None);
    let (black, _) = black_albedo();
    h.graph
        .register_material(&h.gpu, "earth", Some(&black), None);
    let bodies = scene.bodies();
    let frame = scene.frame(camera, &bodies);
    let settings = h.graph.settings().clone();
    let spacing = pandora_render::tonemap::DEFAULT_SHADOW_SPACING;
    settings.set_shadow_spacing(0.0);
    let exact = h.render(&frame);
    settings.set_shadow_spacing(spacing);
    let strided = h.render(&frame);
    settings.set_shadows_enabled(false);
    let none = h.render(&frame);
    let (mut worst, mut shadowed, mut differing, mut worst_at) = (0.0_f64, 0usize, 0usize, (0, 0));
    for y in 0..size[1] {
        for x in 0..size[0] {
            let (a, b, c) = (
                luminance(exact.hdr_at(x, y)),
                luminance(strided.hdr_at(x, y)),
                luminance(none.hdr_at(x, y)),
            );
            if c <= 0.0 {
                continue;
            }
            let err = (a - b).abs() / c;
            if err > worst {
                worst = err;
                worst_at = (x, y);
            }
            shadowed += usize::from((a - c).abs() / c > 0.01);
            differing += usize::from(err > 1e-6);
        }
    }
    eprintln!(
        "M1 {name} : espacement {spacing} contre évaluation à chaque pas : écart maximal {worst:.2e} de la luminance sans ombres (pixel {worst_at:?}) ; {shadowed} pixels ombrés (> 1 %), {differing} pixels différents (> 1e-6)"
    );
    assert!(
        shadowed > 2_000,
        "{name} : la scène doit contenir assez de pixels ombrés pour prouver quelque chose : {shadowed}"
    );
    worst
}

/// Seuil de l'optimisation du pas d'évaluation : celui de `TOL-70 (b)` côté test.
const STRIDE_TOL: f64 = 1.0e-4;

/// M1 (a) : vue du limbe depuis l'orbite, axe de l'ombre de la Lune à 80 degrés de la direction de la caméra, donc près du bord
/// du disque : rayons rasants, F varie le long du rayon.
#[test]
fn m1_spacing_on_a_limb_view_from_orbit_with_the_shadow_near_the_disc_edge() {
    let scene = Scene::solar_eclipse_max();
    let axis = (scene.moon - scene.sun).normalize();
    let hit = ray_sphere(scene.moon, axis, scene.earth, EARTH_RADIUS_M).expect("axe sur la Terre");
    let shadow_dir = (hit - scene.earth).normalize();
    let side = shadow_dir.cross(DVec3::Z).normalize();
    for (label, offset_deg) in [
        ("80 degrés", 80.0_f64),
        ("88 degrés", 88.0),
        ("95 degrés", 95.0),
    ] {
        let (c, sn) = (offset_deg.to_radians().cos(), offset_deg.to_radians().sin());
        // Caméra à 4,5e7 m du centre, dans le plan (axe d'ombre, côté) à `offset` de l'axe d'ombre.
        let eye = scene.earth + (shadow_dir * c + side * sn) * 4.5e7;
        let camera =
            CameraView::looking_along(pos(eye), scene.earth - eye, DVec3::Z, 20f64.to_radians());
        let worst = stride_error(
            &format!("limbe, ombre à {label} du regard"),
            &scene,
            camera,
            [960, 540],
        );
        assert!(
            worst < STRIDE_TOL,
            "limbe {label} : {worst:e} >= {STRIDE_TOL:e}"
        );
    }
}

/// M1 (b) : caméra au sol au centre de l'ombre de la Lune (éclipse du 2026-08-12), regard à l'horizon (puis 5 degrés au-dessus
/// et 15 degrés au-dessus) : rayons presque horizontaux dans la coquille, les plus longs.
#[test]
fn m1_spacing_on_a_ground_camera_in_the_shadow_centre_looking_at_the_horizon() {
    let scene = Scene::solar_eclipse_max();
    let axis = (scene.moon - scene.sun).normalize();
    let hit = ray_sphere(scene.moon, axis, scene.earth, EARTH_RADIUS_M).expect("axe sur la Terre");
    let up = (hit - scene.earth).normalize();
    let east = up.cross(DVec3::Z).normalize();
    let north = east.cross(up);
    let eye = scene.earth + up * (EARTH_RADIUS_M + 2.0);
    for (label, elevation_deg, azimuth_deg) in [
        ("horizon vers l'est", 0.0_f64, 0.0_f64),
        ("horizon vers le nord", 0.0, 90.0),
        ("5 degrés au-dessus, vers l'ouest", 5.0, 180.0),
        ("15 degrés au-dessus, vers le sud", 15.0, 270.0),
    ] {
        let az = azimuth_deg.to_radians();
        let horizontal = east * az.cos() + north * az.sin();
        let forward =
            horizontal * elevation_deg.to_radians().cos() + up * elevation_deg.to_radians().sin();
        let camera = CameraView::looking_along(pos(eye), forward, up, 60f64.to_radians());
        let worst = stride_error(&format!("sol, {label}"), &scene, camera, [960, 540]);
        assert!(
            worst < STRIDE_TOL,
            "sol {label} : {worst:e} >= {STRIDE_TOL:e}"
        );
    }
}

/// M1 (c) : scène presque verticale (Terre à 1,5e6 km, rayons quasi parallèles à l'axe) : cas du premier test, gardé.
#[test]
fn m1_spacing_on_the_distant_earth_view() {
    let scene = Scene::solar_eclipse_max();
    let worst = stride_error(
        "Terre à 1,5e6 km",
        &scene,
        scene.solar_camera(0.55),
        [960, 540],
    );
    assert!(worst < STRIDE_TOL, "{worst:e} >= {STRIDE_TOL:e}");
}

/// Hauteur d'échelle de Rayleigh de l'atmosphère (km) et épaisseur de la coquille (km) : `atmosphere::EARTH`.
const SCALE_HEIGHT_KM: f64 = 8.0;
const SHELL_KM: f64 = 100.0;

/// Fraction visible moyenne du Soleil le long du trajet d'un rayon dans la coquille d'atmosphère de la Terre, pondérée par la
/// densité de Rayleigh (la diffusion simple vient de l'air, pas du vide) : masque « dans l'ombre » / « hors de l'ombre »
/// calculé depuis la géométrie. `None` : le rayon ne traverse pas l'atmosphère, ou voit la Lune.
fn path_visibility(eye: DVec3, dir: DVec3, scene: &Scene, set: &ShadowSet) -> Option<f64> {
    // Un pixel où l'on voit la Lune (devant la Terre, vue du côté du Soleil) n'est pas un pixel d'atmosphère.
    if ray_sphere(eye, dir, scene.moon, MOON_RADIUS_M).is_some() {
        return None;
    }
    let shell = EARTH_RADIUS_M + SHELL_KM * 1e3;
    let oc = scene.earth - eye;
    let along = oc.dot(dir);
    let h2 = shell * shell - (oc - dir * along).length_squared();
    if h2 <= 0.0 || along <= 0.0 {
        return None;
    }
    let t_in = along - h2.sqrt();
    let t_out = ray_sphere(eye, dir, scene.earth, EARTH_RADIUS_M)
        .map_or(along + h2.sqrt(), |p| (p - eye).length());
    let n = 240;
    let (mut sum, mut weight) = (0.0, 0.0);
    for i in 0..n {
        let t = t_in + (t_out - t_in) * (f64::from(i) + 0.5) / f64::from(n);
        let p = eye + dir * t - scene.earth;
        let h_km = (p.length() - EARTH_RADIUS_M) / 1e3;
        let w = (-h_km / SCALE_HEIGHT_KM).exp();
        sum += w * cpu_sun_fraction(set, p);
        weight += w;
    }
    Some(sum / weight)
}

fn black_albedo() -> (pandora_render::planet::texture::TextureImage, f64) {
    let px = [0u8, 0, 0, 255, 0, 0, 0, 255];
    (
        pandora_render::planet::texture::rgba8_with_mips(2, 1, &px, true).expect("texture"),
        0.0,
    )
}

/// D116 : en mode d'affichage agrandi, l'image est identique, au bit près, à celle d'un rendu sans ombres : éclipse de Soleil
/// et éclipse de Lune, Terre et Lune agrandies de 20 (`radius_scale` = 20), vues de loin.
#[test]
fn d116_the_enlarged_display_mode_renders_exactly_like_no_shadows() {
    let size = [480, 270];
    let mut h = Harness::new(size, None);
    for (name, scene, camera, control_camera) in [
        (
            "éclipse de Soleil",
            Scene::solar_eclipse_max(),
            Scene::solar_eclipse_max().solar_camera(12.0),
            Scene::solar_eclipse_max().solar_camera(0.55),
        ),
        (
            "éclipse de Lune",
            Scene::lunar_eclipse_max(),
            {
                let s = Scene::lunar_eclipse_max();
                let eye =
                    s.earth + (s.moon - s.earth).normalize().cross(DVec3::Z).normalize() * 1.0e9;
                CameraView::looking_along(
                    pos(eye),
                    (s.earth + s.moon) * 0.5 - eye,
                    DVec3::Z,
                    14f64.to_radians(),
                )
            },
            Scene::lunar_eclipse_max().lunar_camera(2.4),
        ),
    ] {
        let bodies = scene.bodies();
        let mut frame = scene.frame(camera, &bodies);
        frame.radius_scale = pandora_render::ENLARGED_RADIUS_SCALE;
        let sources = ShadowSources { frame: &frame };
        for receiver in [1, 2] {
            assert_eq!(
                shadow_set_for(&sources, receiver, DQuat::IDENTITY).0,
                ShadowSet::EMPTY,
                "{name} : récepteur {receiver}"
            );
        }
        let on = h.render(&frame);
        h.graph.settings().set_shadows_enabled(false);
        let off = h.render(&frame);
        h.graph.settings().set_shadows_enabled(true);
        let different = on.hdr.iter().zip(&off.hdr).filter(|(a, b)| a != b).count();
        let lit = on.hdr.iter().filter(|p| luminance(**p) > 0.0).count();
        eprintln!("D116 {name} : {lit} pixels éclairés, {different} pixels différents (HDR)");
        assert!(
            lit > 1000,
            "{name} : la scène doit montrer les corps agrandis"
        );
        assert_eq!(
            different, 0,
            "{name} : l'image agrandie doit ignorer les ombres"
        );
        // Contrôle négatif : la même scène à l'échelle réelle, avec une caméra adaptée (corps agrandis hors champ), produit
        // bien des pixels différents avec et sans ombres : sans cela l'égalité ci-dessus ne prouverait rien.
        let control_frame = scene.frame(control_camera, &bodies);
        let on = h.render(&control_frame);
        h.graph.settings().set_shadows_enabled(false);
        let off = h.render(&control_frame);
        h.graph.settings().set_shadows_enabled(true);
        let control_different = on.hdr.iter().zip(&off.hdr).filter(|(a, b)| a != b).count();
        eprintln!("D116 {name} (contrôle, échelle 1) : {control_different} pixels différents");
        assert!(
            control_different > 100,
            "{name} : à l'échelle réelle les ombres doivent changer l'image ({control_different} px)"
        );
    }
}

/// m6 : le sol de la Terre dans l'ombre de la Lune, de bout en bout. Atmosphère sans diffusion (coefficients nuls) : la
/// radiance du sol est `albédo x E x S(mu) x F` ; le rapport avec / sans ombres est donc `F` du modèle CPU, pixel par pixel
/// (`S(mu)` de la table d'éclairement du sol se simplifie dans le rapport).
#[test]
fn m6_the_ground_in_the_moons_shadow_matches_the_cpu_fraction_per_pixel() {
    let scene = Scene::solar_eclipse_max();
    let axis = (scene.moon - scene.sun).normalize();
    let hit =
        ray_sphere(scene.moon, axis, scene.earth, EARTH_RADIUS_M).expect("l'axe touche la Terre");
    let dir = (hit - scene.earth).normalize();
    let eye = scene.earth + dir * (EARTH_RADIUS_M + 3.0e6);
    let camera =
        CameraView::looking_along(pos(eye), scene.earth - eye, DVec3::Z, 50f64.to_radians());
    let mut def = pandora_render::atmosphere::EARTH;
    def.rayleigh_scattering_per_km = [0.0; 3];
    def.mie_scattering_per_km = 0.0;
    def.mie_extinction_per_km = 0.0;
    def.ozone_absorption_per_km = [0.0; 3];
    let size = [960, 540];
    let mut h = Harness::with_atmosphere(size, None, def);
    let bodies = scene.bodies();
    let frame = scene.frame(camera, &bodies);
    let (set, _) = shadow_set_for(&ShadowSources { frame: &frame }, 1, DQuat::IDENTITY);
    let on = h.render(&frame);
    h.graph.settings().set_shadows_enabled(false);
    let off = h.render(&frame);
    h.graph.settings().set_shadows_enabled(true);
    let to_sun = (scene.sun - scene.earth).normalize();
    let (mut worst, mut n, mut partial, mut dark) = (0.0_f64, 0usize, 0usize, 0usize);
    for (x, y, p) in sphere_pixels(&camera, size, scene.earth, EARTH_RADIUS_M) {
        let rel = p - scene.earth;
        if rel.normalize().dot(to_sun) < 0.3 {
            continue;
        }
        let reference = luminance(off.hdr_at(x, y));
        if reference <= 0.0 {
            continue;
        }
        let f = cpu_sun_fraction(&set, rel);
        let ratio = luminance(on.hdr_at(x, y)) / reference;
        worst = worst.max((ratio - f).abs());
        n += 1;
        partial += usize::from(f > 0.01 && f < 0.99);
        dark += usize::from(f < 0.01);
    }
    eprintln!(
        "m6 : {n} pixels de sol ({dark} dans l'ombre, {partial} en pénombre) : écart maximal |rapport avec/sans ombres - F| = {worst:.2e}"
    );
    assert!(
        n > 100_000 && partial > 5_000 && dark > 500,
        "{n} {partial} {dark}"
    );
    assert!(worst < 5.0e-4, "{worst:e}");
}

/// Pondération d'essai de la diffusion multiple par `F` (m4) : sur les pixels d'atmosphère de l'éclipse de Soleil du 2026-08-12
/// (Terre à albédo nul, vue de 1,5e6 km), mesure l'intervalle d'erreur de la diffusion multiple laissée non ombrée : la vérité
/// est entre « multiple non ombrée » (défaut) et « multiple pondérée par F » (borne basse, trop sombre pour une ombre étroite).
#[test]
fn m4_multiple_scattering_error_bounds() {
    let scene = Scene::solar_eclipse_max();
    let size = [960, 540];
    let camera = scene.solar_camera(0.55);
    let mut h = Harness::new(size, None);
    let (black, _) = black_albedo();
    h.graph
        .register_material(&h.gpu, "earth", Some(&black), None);
    let bodies = scene.bodies();
    let frame = scene.frame(camera, &bodies);
    let (set, _) = shadow_set_for(&ShadowSources { frame: &frame }, 1, DQuat::IDENTITY);
    let eye = camera_world_position(&camera);
    let mut inside = Vec::new();
    for y in 0..size[1] {
        for x in 0..size[0] {
            let dir = pixel_ray(&camera, size, x, y);
            if matches!(path_visibility(eye, dir, &scene, &set), Some(v) if v <= 0.2) {
                inside.push((x, y));
            }
        }
    }
    assert!(inside.len() > 50, "{}", inside.len());
    let settings = h.graph.settings().clone();
    settings.set_shadow_spacing(0.0);
    let exact = h.render(&frame);
    settings.set_shadow_multi_weighted(true);
    let weighted = h.render(&frame);
    settings.set_shadow_multi_weighted(false);
    h.graph.settings().set_shadows_enabled(false);
    let none = h.render(&frame);
    h.graph.settings().set_shadows_enabled(true);
    // m4 : intervalle d'erreur.
    let (l_none, l_unw, l_w) = (
        mean_luminance(&none, &inside),
        mean_luminance(&exact, &inside),
        mean_luminance(&weighted, &inside),
    );
    eprintln!(
        "m4 : {} pixels d'ombre : sans ombres {l_none:.4e} ; ombre sur la diffusion simple seule (défaut) {l_unw:.4e} ; \
         diffusion multiple pondérée aussi {l_w:.4e} ; la diffusion multiple non ombrée pèse au plus {:.1} % de la luminance \
         du défaut (borne de l'erreur : ({l_unw:.3e} - {l_w:.3e}) / {l_unw:.3e})",
        inside.len(),
        100.0 * (l_unw - l_w) / l_unw
    );
    assert!(l_w <= l_unw && l_unw < l_none);
}

/// Capture INDICATIVE de l'éclipse de Lune du 2026-03-03 (cadrage de `ombres-eclipses.md` § 4 (b) : caméra près de la Terre,
/// Lune entière) : maximum de la totalité, et trois phases. Écrit des PNG dans `PANDORA_2A_SHOTS`. Textures `.ktx2` de la
/// Lune requises ; `#[ignore]` : produit des artefacts, ne vérifie rien (CA-124 le fait ci-dessus).
#[test]
#[ignore = "capture indicative du lot 2a ; PANDORA_2A_SHOTS = dossier de sortie"]
fn indicative_capture_of_the_2026_03_03_lunar_eclipse() {
    let dir = std::path::PathBuf::from(
        std::env::var_os("PANDORA_2A_SHOTS").expect("PANDORA_2A_SHOTS : dossier de sortie requis"),
    );
    std::fs::create_dir_all(&dir).expect("dossier");
    let size = [1920, 1080];
    let mut h = Harness::new(size, Some(&assets()));
    let max = eclipse::LUNAR_ECLIPSE_MAX_TDB_S;
    for (label, offset_min, fov_deg) in [
        ("max", 0.0, 1.2),
        ("max_cadrage_large", 0.0, 3.0),
        ("partielle_-45min", -45.0, 1.2),
        ("penombre_-90min", -90.0, 1.2),
        ("partielle_+45min", 45.0, 1.2),
    ] {
        let scene = Scene::at(&eclipse::MARCH_3, max + offset_min * 60.0);
        let (offset, _) = scene.moon_axis_offset_and_depth();
        let mut camera = scene.lunar_camera(fov_deg);
        // L'exposition automatique moyenne le cadre, en grande partie noir : le disque seul sort surexposé. Compensation de
        // l'utilisateur (`CameraView::exposure_bias_ev`), consignée dans le rapport.
        camera.exposure_bias_ev = CAPTURE_BIAS_EV;
        let bodies = scene.bodies();
        let image = render(&mut h, &scene, camera, &bodies);
        let moon_mean = {
            let px = sphere_pixels(&camera, size, scene.moon, MOON_RADIUS_M);
            let all: Vec<(u32, u32)> = px.iter().map(|(x, y, _)| (*x, *y)).collect();
            mean_luminance(&image, &all)
        };
        eprintln!(
            "{label} : T = max {offset_min:+} min, Lune à {:.0} km de l'axe de l'ombre, luminance moyenne du disque {moon_mean:.3e}",
            offset / 1e3
        );
        let file = std::fs::File::create(dir.join(format!("eclipse_lune_2026-03-03_{label}.png")))
            .expect("fichier");
        let mut enc = png::Encoder::new(std::io::BufWriter::new(file), size[0], size[1]);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header()
            .expect("en-tête")
            .write_image_data(&image.rgba)
            .expect("pixels");
    }
}
