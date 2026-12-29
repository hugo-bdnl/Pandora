//! Aperçu d'orbite (EF-49), sur le graphe complet : position à l'écran contre un calcul de référence, masquage par un
//! corps opaque, plan proche, échelles extrêmes, image inchangée sans aperçu, coûts.
//! Captures : `PANDORA_E21_3_CAPTURES=<dossier>`.

#![allow(clippy::disallowed_methods)]

mod support;

use std::sync::Arc;

use glam::{DQuat, DVec3};
use pandora_coords::{CameraView, UniversePos};
use pandora_render::markers::overlay::OverlayPass;
use pandora_render::markers::project_to_px;
use pandora_render::pass::{CameraInput, FrameInputs, RenderPass, TargetFormats};
use pandora_render::photometry as ph;
use pandora_render::{
    BodyDraw, Emission, LightSource, MarkerDraw, MaterialKey, PreviewDraw, RenderFrame,
};
use support::{Harness, Rendered};

const AU: f64 = ph::AU_M;
const FOV: f64 = std::f64::consts::FRAC_PI_3;
const SIZE: [u32; 2] = [960, 540];

fn pos(v: DVec3) -> UniversePos {
    UniversePos::try_from_meters(v).expect("finie")
}

/// Ellipse de foyer à l'origine dans le plan XZ (le « haut » des caméras des tests est +Y), inclinée.
fn ellipse(a: f64, e: f64, ea: f64) -> DVec3 {
    DQuat::from_rotation_z(0.25)
        * DVec3::new(
            a * (ea.cos() - e),
            0.0,
            -a * (1.0 - e * e).sqrt() * ea.sin(),
        )
}

fn orbit(a: f64, e: f64, n: usize) -> Arc<[[f64; 3]]> {
    (0..n)
        .map(|k| ellipse(a, e, std::f64::consts::TAU * k as f64 / n as f64).to_array())
        .collect()
}

fn preview(centre: UniversePos, a: f64, e: f64, ea_body: f64, radius_m: f64) -> PreviewDraw {
    PreviewDraw {
        revision: 1,
        centre,
        closed: true,
        points_from_centre_m: orbit(a, e, 512),
        body_from_centre_m: ellipse(a, e, ea_body).to_array(),
        body_radius_m: radius_m,
    }
}

fn body(key: u64, centre: UniversePos, radius_m: f64, material: &str) -> BodyDraw {
    BodyDraw {
        key,
        position: centre,
        radius_m,
        orientation: DQuat::IDENTITY,
        material: MaterialKey(material.to_owned()),
        shape: None,
        emission: None,
        tint: None,
    }
}

fn star(key: u64, centre: UniversePos, radius_solar: f64, temperature_k: f64) -> BodyDraw {
    let mut b = body(key, centre, radius_solar * ph::SUN_RADIUS_M, "sun");
    b.emission = Some(Emission::star(temperature_k));
    b
}

fn light_of(b: &BodyDraw) -> LightSource {
    LightSource::new(
        b.key,
        b.position,
        b.radius_m,
        &b.emission.expect("émetteur"),
    )
}

fn look(from: UniversePos, at: UniversePos) -> CameraView {
    CameraView::looking_along(from, UniversePos::delta_m(from, at), DVec3::Y, FOV)
}

struct Scene<'a> {
    camera: CameraView,
    bodies: &'a [BodyDraw],
    lights: &'a [LightSource],
    markers: &'a [MarkerDraw],
}

impl Scene<'_> {
    fn empty(camera: CameraView) -> Scene<'static> {
        Scene {
            camera,
            bodies: &[],
            lights: &[],
            markers: &[],
        }
    }

    fn frame(&self) -> RenderFrame<'_> {
        RenderFrame {
            camera: self.camera,
            lights: self.lights,
            bodies: self.bodies,
            points: &[],
            markers: self.markers,
            radius_scale: 1.0,
            t_tdb_s: 0.0,
            light_time: None,
        }
    }
}

/// Image au rang 0 (même tramage d'une image à l'autre).
fn render(h: &mut Harness, scene: &Scene<'_>, draw: Option<&PreviewDraw>) -> Rendered {
    h.graph.set_preview(draw);
    h.start_at_frame(0);
    h.render(&scene.frame())
}

/// Canal bleu de l'image finale, au-dessus du tramage d'un fond noir.
fn blue(image: &Rendered, x: i64, y: i64) -> f64 {
    let [w, h] = image.size.map(i64::from);
    if x < 0 || y < 0 || x >= w || y >= h {
        return 0.0;
    }
    f64::from(image.rgba_at(x as u32, y as u32)[2].saturating_sub(4))
}

fn bilinear(image: &Rendered, p: [f64; 2]) -> f64 {
    let (x, y) = (p[0] - 0.5, p[1] - 0.5);
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let (x0, y0) = (x0 as i64, y0 as i64);
    blue(image, x0, y0) * (1.0 - fx) * (1.0 - fy)
        + blue(image, x0 + 1, y0) * fx * (1.0 - fy)
        + blue(image, x0, y0 + 1) * (1.0 - fx) * fy
        + blue(image, x0 + 1, y0 + 1) * fx * fy
}

/// Référence sur le processeur : pixels de l'ellipse analytique visibles, avec leur tangente unitaire.
fn reference(camera: &CameraView, draw: &PreviewDraw, a: f64, e: f64) -> Vec<([f64; 2], [f64; 2])> {
    let at = |ea: f64| {
        let p = draw.centre.try_add(ellipse(a, e, ea)).expect("finie");
        project_to_px(camera, p, SIZE).map(|px| [f64::from(px[0]), f64::from(px[1])])
    };
    (0..3_000)
        .filter_map(|k| {
            let ea = std::f64::consts::TAU * (f64::from(k) + 0.5) / 3_000.0;
            let (p, q) = (at(ea)?, at(ea + 1.0e-5)?);
            let d = [q[0] - p[0], q[1] - p[1]];
            let len = d[0].hypot(d[1]);
            let inside = (8.0..f64::from(SIZE[0]) - 8.0).contains(&p[0])
                && (8.0..f64::from(SIZE[1]) - 8.0).contains(&p[1]);
            (inside && len > 0.0).then(|| (p, [d[0] / len, d[1] / len]))
        })
        .collect()
}

/// Écart perpendiculaire (px) entre le centre de gravité du trait et la référence, là où le tiret est plein.
fn offsets(image: &Rendered, refs: &[([f64; 2], [f64; 2])]) -> Vec<f64> {
    refs.iter()
        .filter_map(|&(p, t)| {
            let n = [-t[1], t[0]];
            let full = [-2.0, 0.0, 2.0]
                .iter()
                .all(|s| bilinear(image, [p[0] + t[0] * s, p[1] + t[1] * s]) > 90.0);
            if !full {
                return None;
            }
            let (mut sum, mut moment) = (0.0, 0.0);
            for k in -12..=12 {
                let d = f64::from(k) * 0.25;
                let w = bilinear(image, [p[0] + n[0] * d, p[1] + n[1] * d]);
                sum += w;
                moment += w * d;
            }
            Some((moment / sum).abs())
        })
        .collect()
}

/// Pixels allumés à plus de `limit` px de toute la référence (le repère de l'astre excepté).
fn strays(
    image: &Rendered,
    refs: &[([f64; 2], [f64; 2])],
    limit: f64,
    mark: Option<[f64; 2]>,
) -> usize {
    // La référence s'arrête à 8 px des bords : la bande du bord n'est pas jugée.
    let mut count = 0;
    for y in 14..image.size[1] - 14 {
        for x in 14..image.size[0] - 14 {
            if blue(image, i64::from(x), i64::from(y)) < 30.0 {
                continue;
            }
            let p = [f64::from(x) + 0.5, f64::from(y) + 0.5];
            let near_mark = mark.is_some_and(|m| (m[0] - p[0]).hypot(m[1] - p[1]) < 14.0);
            // La référence est échantillonnée : distance au segment entre points voisins prise à la tangente.
            let on_line = refs.iter().any(|&(q, t)| {
                let d = [p[0] - q[0], p[1] - q[1]];
                let along = d[0] * t[0] + d[1] * t[1];
                along.abs() < 6.0 && (d[0] * t[1] - d[1] * t[0]).abs() < limit
            });
            if !near_mark && !on_line {
                count += 1;
            }
        }
    }
    count
}

fn check_position(
    image: &Rendered,
    camera: &CameraView,
    draw: &PreviewDraw,
    a: f64,
    e: f64,
    what: &str,
) {
    let refs = reference(camera, draw, a, e);
    let found = offsets(image, &refs);
    let worst = found.iter().copied().fold(0.0, f64::max);
    let mark = project_to_px(
        camera,
        draw.centre
            .try_add(DVec3::from_array(draw.body_from_centre_m))
            .expect("finie"),
        SIZE,
    )
    .map(|p| p.map(f64::from));
    let stray = strays(image, &refs, 3.0, mark);
    println!(
        "{what} : écart max {worst:.3} px sur {} points, {stray} pixels hors de la ligne",
        found.len()
    );
    assert!(found.len() > 100, "{what} : {}", found.len());
    assert!(worst <= 0.5, "{what} : {worst} px");
    assert_eq!(stray, 0, "{what}");
}

#[test]
fn the_line_is_where_the_reference_puts_it_at_every_scale() {
    let mut h = Harness::new(SIZE, None);
    let far = DVec3::new(7.0e14, -6.0e14, 3.7e14);
    for (a_au, e) in [(0.01, 0.0), (1.0, 0.5), (6_000.0, 0.95)] {
        let a = a_au * AU;
        let mut images = Vec::new();
        for centre in [UniversePos::ORIGIN, pos(far)] {
            let draw = preview(centre, a, e, 1.0, 1.0e3);
            let camera = look(
                centre
                    .try_add(DVec3::new(-e * a, 1.7 * a, 1.9 * a))
                    .expect("finie"),
                centre.try_add(ellipse(a, e, 1.57) * 0.3).expect("finie"),
            );
            let image = render(&mut h, &Scene::empty(camera), Some(&draw));
            check_position(
                &image,
                &camera,
                &draw,
                a,
                e,
                &format!("a = {a_au} au, e = {e}"),
            );
            images.push(image.rgba);
        }
        // À 10^15 m de l'origine, la même vue donne la même image à quelques niveaux près.
        let moved = images[0]
            .iter()
            .zip(&images[1])
            .filter(|(x, y)| x.abs_diff(**y) > 8)
            .count();
        assert_eq!(moved, 0, "a = {a_au} au : {moved} canaux déplacés");
    }
}

#[test]
fn the_line_crosses_the_near_plane_and_goes_behind_the_camera_without_breaking() {
    let mut h = Harness::new(SIZE, None);
    let centre = pos(DVec3::new(7.0e14, -6.0e14, 3.7e14));
    let draw = preview(centre, AU, 0.0, 0.05, 1.0e3);
    // Au foyer, un peu au-dessus du plan : la moitié de l'orbite est derrière.
    let camera = look(
        centre
            .try_add(DVec3::new(0.0, 0.25 * AU, 0.0))
            .expect("finie"),
        centre.try_add(ellipse(AU, 0.0, 0.0)).expect("finie"),
    );
    let image = render(&mut h, &Scene::empty(camera), Some(&draw));
    check_position(&image, &camera, &draw, AU, 0.0, "caméra au centre");
    // Œil à 1 cm de la ligne : elle traverse le plan proche (5 cm).
    let on_line = ellipse(AU, 0.0, 0.7);
    let tangent = (ellipse(AU, 0.0, 0.700_001) - on_line).normalize();
    let origin = preview(UniversePos::ORIGIN, AU, 0.0, 3.0, 1.0e3);
    let camera = look(
        pos(on_line + DVec3::new(0.0, 0.01, 0.0)),
        pos(on_line + tangent * 0.2),
    );
    let image = render(&mut h, &Scene::empty(camera), Some(&origin));
    let lit = (0..SIZE[1])
        .flat_map(|y| (0..SIZE[0]).map(move |x| (x, y)))
        .filter(|&(x, y)| blue(&image, i64::from(x), i64::from(y)) > 30.0)
        .count();
    println!("œil à 1 cm de la ligne : {lit} pixels allumés");
    // Un trait qui part du point de fuite vers le bas de l'image, sans envahir l'écran.
    assert!((20..8_000).contains(&lit), "{lit}");
}

#[test]
fn an_opaque_body_hides_the_line_behind_it() {
    let mut h = Harness::new(SIZE, None);
    let a = 1.0e9;
    let camera = look(pos(DVec3::new(0.0, 1.2e9, 2.6e9)), UniversePos::ORIGIN);
    let draw = preview(UniversePos::ORIGIN, a, 0.0, 0.3, 1.0e3);
    let sun = [LightSource::sun(pos(DVec3::new(AU, 0.0, 0.0)))];
    let planet = [body(7, UniversePos::ORIGIN, 4.0e8, "planet")];
    let scene = Scene {
        camera,
        bodies: &planet,
        lights: &sun,
        markers: &[],
    };
    let without = render(&mut h, &scene, None);
    let with = render(&mut h, &scene, Some(&draw));
    let eye = DVec3::new(0.0, 1.2e9, 2.6e9);
    let (mut hidden, mut shown) = (Vec::new(), 0);
    for k in 0..2_000 {
        let p = ellipse(a, 0.0, std::f64::consts::TAU * f64::from(k) / 2_000.0);
        let Some(px) = project_to_px(&camera, pos(p), SIZE) else {
            continue;
        };
        let (x, y) = (px[0] as u32, px[1] as u32);
        if x >= SIZE[0] || y >= SIZE[1] {
            continue;
        }
        // Rayon œil -> point : passe-t-il dans la sphère avant le point ? Marge d'un trait au limbe.
        let dir = (p - eye).normalize();
        let along = -eye.dot(dir);
        let miss = (eye + dir * along).length();
        if along < (p - eye).length() && miss < 4.0e8 * 0.98 {
            hidden.push((x, y));
        } else if miss > 4.0e8 * 1.02 {
            shown += u32::from(with.rgba_at(x, y) != without.rgba_at(x, y));
        }
    }
    assert!(hidden.len() > 100, "{}", hidden.len());
    let leaked = hidden
        .iter()
        .filter(|&&(x, y)| {
            // La ligne de devant peut croiser le même pixel : on ne juge que loin d'elle.
            let near_front = (0..500).any(|k| {
                let p = ellipse(a, 0.0, std::f64::consts::TAU * f64::from(k) / 500.0);
                let dir = (p - eye).normalize();
                let front = -eye.dot(dir) > (p - eye).length();
                front
                    && project_to_px(&camera, pos(p), SIZE)
                        .is_some_and(|q| (q[0] - x as f32).hypot(q[1] - y as f32) < 8.0)
            });
            !near_front && with.rgba_at(x, y) != without.rgba_at(x, y)
        })
        .count();
    println!(
        "{} points cachés jugés, {leaked} visibles à tort ; {shown} points devant dessinés",
        hidden.len()
    );
    assert_eq!(leaked, 0);
    assert!(shown > 300, "{shown}");
}

/// Sans aperçu : image et tampon HDR identiques au bit près à ceux d'un graphe qui n'en a jamais reçu. Avec aperçu :
/// le tampon HDR (donc l'exposition et le bloom) est inchangé, et seuls les pixels sous le trait changent.
#[test]
fn without_a_preview_the_image_is_bit_identical_and_a_preview_never_touches_the_hdr_target() {
    let camera = look(
        pos(DVec3::new(0.0, 0.5 * AU, 1.8 * AU)),
        UniversePos::ORIGIN,
    );
    let sun = [star(1, UniversePos::ORIGIN, 8.0, 5_772.0)];
    let lights = [light_of(&sun[0])];
    let markers = [MarkerDraw {
        position: pos(DVec3::new(0.3 * AU, 0.0, 0.0)),
        label_px: None,
        selected: false,
    }];
    let scene = Scene {
        camera,
        bodies: &sun,
        lights: &lights,
        markers: &markers,
    };
    let draw = preview(UniversePos::ORIGIN, AU, 0.3, 1.0, 6.4e6);
    let mut fresh = Harness::new(SIZE, None);
    let never = render(&mut fresh, &scene, None);
    let mut h = Harness::new(SIZE, None);
    let with = render(&mut h, &scene, Some(&draw));
    let after = render(&mut h, &scene, None);
    assert_eq!(never.rgba, after.rgba);
    assert_eq!(never.hdr, after.hdr);
    assert_eq!(never.hdr, with.hdr);
    let changed = never
        .rgba
        .iter()
        .zip(&with.rgba)
        .filter(|(a, b)| a != b)
        .count();
    assert!(
        changed > 1_000 && changed < never.rgba.len() / 20,
        "{changed}"
    );
}

#[test]
fn the_body_is_a_disc_at_its_radius_or_a_reticle() {
    let mut h = Harness::new(SIZE, None);
    let camera = look(pos(DVec3::new(0.0, 0.0, 5.0e8)), UniversePos::ORIGIN);
    let only_body = |radius_m: f64| PreviewDraw {
        revision: 1,
        centre: UniversePos::ORIGIN,
        closed: true,
        points_from_centre_m: Arc::new([]),
        body_from_centre_m: [0.0; 3],
        body_radius_m: radius_m,
    };
    let lit_radius = |image: &Rendered| {
        let (cx, cy) = (f64::from(SIZE[0]) / 2.0, f64::from(SIZE[1]) / 2.0);
        let mut best = 0.0_f64;
        for y in 0..SIZE[1] {
            for x in 0..SIZE[0] {
                if blue(image, i64::from(x), i64::from(y)) > 90.0 {
                    best = best.max((f64::from(x) + 0.5 - cx).hypot(f64::from(y) + 0.5 - cy));
                }
            }
        }
        best
    };
    let radius_m = 1.0e8;
    let image = render(&mut h, &Scene::empty(camera), Some(&only_body(radius_m)));
    let sin = radius_m / 5.0e8;
    let expected = sin / (1.0 - sin * sin).sqrt() / (FOV * 0.5).tan() * f64::from(SIZE[1]) * 0.5;
    let found = lit_radius(&image);
    println!("disque : rayon {found:.2} px, attendu {expected:.2} px (trait de 1,8 px)");
    assert!((found - expected).abs() <= 1.3, "{found} / {expected}");
    let small = render(&mut h, &Scene::empty(camera), Some(&only_body(1.0e3)));
    let found = lit_radius(&small);
    assert!((8.0..11.0).contains(&found), "repère : {found}");
}

/// Géométrie renvoyée au GPU seulement quand l'aperçu ou la vue changent ; temps CPU de la préparation.
#[test]
fn geometry_is_rebuilt_only_when_needed_and_quickly() {
    let gpu = support::context();
    let formats = TargetFormats {
        hdr: wgpu::TextureFormat::Rgba8Unorm,
        depth: pandora_render::device::DEPTH_FORMAT,
        swapchain: pandora_render::device::SWAPCHAIN_FORMAT,
    };
    let mut pass = OverlayPass::new(&gpu, &formats).expect("passe");
    pass.resize(&gpu, [1920, 1080], &formats);
    let mut draw = preview(UniversePos::ORIGIN, AU, 0.5, 1.0, 6.4e6);
    draw.points_from_centre_m = orbit(AU, 0.5, 1_024);
    let prepare = |pass: &mut OverlayPass, z: f64| {
        let camera = look(pos(DVec3::new(0.0, AU, z)), UniversePos::ORIGIN);
        let scene = Scene::empty(camera);
        let frame = scene.frame();
        let inputs = FrameInputs {
            frame_index: 0,
            wall_time_s: 0.0,
            camera: CameraInput::from_view(&camera, 16.0 / 9.0),
            frame: &frame,
        };
        let started = std::time::Instant::now();
        pass.prepare(&gpu, &inputs);
        let ms = started.elapsed().as_secs_f64() * 1000.0;
        // Comme dans le produit, les écritures partent à chaque image (hors du temps mesuré).
        gpu.queue.submit([]);
        gpu.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("attente");
        ms
    };
    pass.set_preview(Some(&draw));
    for _ in 0..5 {
        prepare(&mut pass, 2.0 * AU);
    }
    assert_eq!(pass.preview_uploads(), 1, "vue et aperçu inchangés");
    assert!(pass.will_record());
    let mut times: Vec<f64> = (0..400)
        .map(|k| prepare(&mut pass, 2.0 * AU + f64::from(k + 1) * 1.0e6))
        .collect();
    assert_eq!(pass.preview_uploads(), 401);
    times.sort_by(f64::total_cmp);
    println!(
        "préparation, 1024 points, vue qui change à chaque image : médiane {:.4} ms, p95 {:.4} ms, {} instances",
        times[200],
        times[380],
        pass.preview_count()
    );
    pass.set_preview(None);
    prepare(&mut pass, 2.0 * AU);
    assert_eq!(pass.preview_count(), 0);
    assert!(!pass.will_record(), "sans aperçu : aucune passe");
}

/// Temps GPU de la passe `overlay`, avec et sans aperçu (orbite en grand et astre de plusieurs centaines de pixels).
#[test]
fn gpu_cost_of_the_preview() {
    let mut h = Harness::new([1920, 1080], None);
    let a = 1.0e9;
    let draw = preview(UniversePos::ORIGIN, a, 0.2, 1.57, 2.0e8);
    let camera = look(pos(DVec3::new(0.0, 0.9e9, 1.3e9)), UniversePos::ORIGIN);
    let markers = [MarkerDraw {
        position: UniversePos::ORIGIN,
        label_px: None,
        selected: false,
    }];
    let scene = Scene {
        camera,
        bodies: &[],
        lights: &[],
        markers: &markers,
    };
    let overlay = pandora_render::frame_graph::PASS_NAMES
        .iter()
        .position(|&n| n == "overlay")
        .expect("overlay");
    // Pire cas : caméra contre l'astre, le disque couvre tout l'écran.
    let at = ellipse(a, 0.2, 1.57);
    let close = Scene {
        camera: look(pos(at + DVec3::new(0.0, 0.0, 2.2e8)), pos(at)),
        bodies: &[],
        lights: &[],
        markers: &markers,
    };
    for (name, scene) in [("orbite entière", &scene), ("disque plein écran", &close)] {
        let mut medians = Vec::new();
        for draw in [None, Some(&draw)] {
            h.graph.set_preview(draw);
            let mut samples = Vec::new();
            for _ in 0..200 {
                samples.extend(h.submit_only(&scene.frame(), 0.0).gpu_samples);
            }
            samples.extend(h.graph.drain_gpu_samples(&h.gpu));
            let mut ms: Vec<f64> = samples
                .iter()
                .skip(20)
                .map(|s| s.pass_ms[overlay])
                .collect();
            ms.sort_by(f64::total_cmp);
            medians.push(ms[ms.len() / 2]);
        }
        println!(
            "{name} : passe overlay, médiane GPU 1080p {:.4} ms sans aperçu (un marqueur), {:.4} ms avec ; surcoût {:.4} ms",
            medians[0],
            medians[1],
            medians[1] - medians[0]
        );
        assert!(medians[1] - medians[0] <= 1.0, "{name} : {medians:?}");
    }
}

fn save(dir: &std::path::Path, name: &str, size: [u32; 2], rgba: &[u8]) {
    let file = std::fs::File::create(dir.join(format!("{name}.png"))).expect("fichier");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), size[0], size[1]);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .expect("en-tête")
        .write_image_data(rgba)
        .expect("image");
}

/// Captures du graphe complet avec les textures du dépôt, écrites seulement si `PANDORA_E21_3_CAPTURES` est posée.
#[test]
fn captures() {
    let Some(dir) = std::env::var_os("PANDORA_E21_3_CAPTURES") else {
        return;
    };
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir).expect("dossier");
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let size = [1920, 1080];
    let mut h = Harness::new(size, Some(&assets));
    let mut shot = |name: &str, camera: CameraView, bodies: &[BodyDraw], draw: &PreviewDraw| {
        let lights: Vec<LightSource> = bodies
            .iter()
            .filter(|b| b.emission.is_some())
            .map(light_of)
            .collect();
        let scene = Scene {
            camera,
            bodies,
            lights: &lights,
            markers: &[],
        };
        let image = render(&mut h, &scene, Some(draw));
        save(&dir, name, size, &image.rgba);
    };
    let sun = star(1, UniversePos::ORIGIN, 1.0, 5_772.0);

    let planet = preview(UniversePos::ORIGIN, AU, 0.0167, 0.9, 6.371e6);
    let camera = look(
        pos(DVec3::new(0.0, 1.5 * AU, 1.9 * AU)),
        UniversePos::ORIGIN,
    );
    shot(
        "1_planete_a_1_au_corps_au_loin",
        camera,
        std::slice::from_ref(&sun),
        &planet,
    );

    // Orbite excentrique vue de près : l'astre au périastre, l'étoile derrière.
    let eccentric = preview(UniversePos::ORIGIN, AU, 0.9, 0.35, 6.371e6);
    let at = ellipse(AU, 0.9, 0.35);
    let outward = at.normalize();
    let camera = look(
        pos(at + outward * 3.4e7 + DVec3::new(0.0, 6.0e6, 0.0)),
        pos(at - outward * 2.0e7),
    );
    shot(
        "2_orbite_excentrique_de_pres",
        camera,
        std::slice::from_ref(&sun),
        &eccentric,
    );
    let camera = look(
        pos(DVec3::new(-0.9 * AU, 0.9 * AU, 2.0 * AU)),
        pos(DVec3::new(-0.9 * AU, 0.0, 0.0)),
    );
    shot(
        "3_orbite_excentrique_entiere",
        camera,
        std::slice::from_ref(&sun),
        &eccentric,
    );

    // Autour d'une paire : barycentre pondéré (1 et 0,3 masse solaire), étoiles à 0,6 au.
    let a_star = star(
        2,
        pos(DVec3::new(-0.6 * AU * 0.3 / 1.3, 0.0, 0.0)),
        1.0,
        5_772.0,
    );
    let b_star = star(3, pos(DVec3::new(0.6 * AU / 1.3, 0.0, 0.0)), 0.32, 3_400.0);
    let around = preview(UniversePos::ORIGIN, 2.5 * AU, 0.2, 1.1, 6.371e6);
    let camera = look(
        pos(DVec3::new(0.0, 3.2 * AU, 3.8 * AU)),
        UniversePos::ORIGIN,
    );
    shot("4_autour_d_une_paire", camera, &[a_star, b_star], &around);

    // Autour de la Terre : lune créée, ligne devant la face éclairée et disque au rayon réel.
    let earth = body(4, UniversePos::ORIGIN, 6.371e6, "earth");
    let far_sun = star(
        1,
        pos(DVec3::new(0.8 * AU, 0.2 * AU, 0.55 * AU)),
        1.0,
        5_772.0,
    );
    let moon = preview(UniversePos::ORIGIN, 1.6e7, 0.0, 4.75, 1.737e6);
    let camera = look(pos(DVec3::new(1.2e7, 1.4e7, 3.6e7)), UniversePos::ORIGIN);
    shot(
        "5_disque_et_ligne_devant_la_terre",
        camera,
        &[earth.clone(), far_sun.clone()],
        &moon,
    );
    let at = ellipse(1.6e7, 0.0, 4.75);
    let camera = look(pos(at + DVec3::new(2.0e6, 2.5e6, 7.0e6)), pos(at * 0.6));
    shot(
        "6_corps_de_pres",
        camera,
        &[earth.clone(), far_sun.clone()],
        &moon,
    );

    // À 400 km de la Terre : l'orbite (à 1 200 km d'altitude) part vers l'horizon et passe derrière la planète.
    let low = preview(UniversePos::ORIGIN, 7.6e6, 0.0, 2.35, 2.0e5);
    let under = ellipse(7.6e6, 0.0, 2.0);
    let forward = (ellipse(7.6e6, 0.0, 2.001) - under).normalize();
    let up = under.normalize();
    let side = forward.cross(up);
    let eye = (up + side * 0.06).normalize() * 6.771e6;
    let camera = look(pos(eye), pos(eye + (forward - up * 0.22) * 1.0e6));
    let overhead = star(1, pos((up + side * 0.5).normalize() * AU), 1.0, 5_772.0);
    shot("7_a_400_km", camera, &[earth, overhead], &low);

    // La ligne passe près de l'étoile vue de près.
    let tight = preview(UniversePos::ORIGIN, 3.0e9, 0.4, 4.3, 6.371e6);
    let camera = look(pos(DVec3::new(0.0, 1.6e9, 6.5e9)), UniversePos::ORIGIN);
    shot("8_pres_de_l_etoile", camera, &[sun], &tight);
}
