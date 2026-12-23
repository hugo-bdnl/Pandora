//! Lot 2b d'E1.2, CA-120 (volet ellipsoïde) et CA-121 (paire « Saturne sur anneaux ») de bout en bout : l'ombre de l'ellipsoïde de
//! Saturne sur les anneaux, lue dans le tampon HDR du graphe complet. Le rapport de luminance d'un pixel d'anneau, ombres
//! actives sur ombres coupées, est comparé à la fraction `F` du modèle CPU (f64, `ellipsoid_fraction`) au point des anneaux vu par
//! ce pixel (intersection rayon-plan en f64).

#![allow(clippy::disallowed_methods)]

mod support;

use glam::{DQuat, DVec3};
use pandora_render::frame::{BodyDraw, MaterialKey, RenderFrame};
use pandora_render::photometry as ph;
use pandora_render::planet::texture::{TextureImage, rgba8_with_mips};
use pandora_render::rings::SATURN_RINGS;
use pandora_render::shadows::disc::SphereM;
use pandora_render::shadows::ellipsoid::{EllipsoidM, ellipsoid_fraction};
use support::{Harness, Rendered, camera, pos, saturn_shape};

const SIZE: [u32; 2] = [1024, 1024];
const VOLUMETRIC_RADIUS_M: f64 = 58_232_000.0;
const FOV_Y_RAD: f64 = 0.0108;
const CAMERA_HEIGHT_M: f64 = 3.0e8;
const SUN_DISTANCE_M: f64 = 9.4628 * ph::AU_M;

/// Pôle selon +Z (le plan des anneaux est XY) : même repère que `shadows/ellipsoid_tests.rs`.
fn saturn_orientation() -> DQuat {
    DQuat::from_rotation_x(std::f64::consts::FRAC_PI_2)
}

fn sun_direction(b_deg: f64) -> DVec3 {
    let b = b_deg.to_radians();
    DVec3::new(b.cos(), 0.0, b.sin())
}

fn ellipsoid() -> EllipsoidM {
    let shape = saturn_shape(VOLUMETRIC_RADIUS_M).expect("Saturne aplatie");
    let a = shape.equatorial_m;
    EllipsoidM {
        center: DVec3::ZERO,
        pole: DVec3::Z,
        equatorial_m: a,
        polar_m: a * shape.polar_ratio,
    }
}

fn sun_sphere(b_deg: f64) -> SphereM {
    SphereM {
        center: sun_direction(b_deg) * SUN_DISTANCE_M,
        radius: ph::SUN_RADIUS_M,
    }
}

fn opaque_strip() -> TextureImage {
    let pixels: Vec<u8> = (0..16 * 2).flat_map(|_| [255, 255, 255, 255]).collect();
    rgba8_with_mips(16, 2, &pixels, false).expect("bande")
}

fn harness() -> Harness {
    let mut h = Harness::new(SIZE, None);
    let albedo = rgba8_with_mips(2, 1, &[120, 120, 120, 255, 120, 120, 120, 255], true).unwrap();
    h.graph.register_material(
        &h.gpu,
        "saturn",
        Some(&albedo),
        Some((SATURN_RINGS, &opaque_strip())),
    );
    h
}

/// Point du plan des anneaux à la distance `r` dont `F = target` (balayage et bissection sur le modèle).
fn ring_point(b_deg: f64, r: f64, target: f64) -> DVec3 {
    let (sun, ell) = (sun_sphere(b_deg), ellipsoid());
    let at = |d: f64| {
        let th = std::f64::consts::PI + d;
        DVec3::new(r * th.cos(), r * th.sin(), 0.0)
    };
    let f = |d: f64| ellipsoid_fraction(at(d), sun, ell);
    let mut previous = 0.0;
    for i in 1..=3000 {
        let current = 1.5 * f64::from(i) / 3000.0;
        if f(previous) < target && f(current) >= target {
            let (mut lo, mut hi) = (previous, current);
            for _ in 0..80 {
                let mid = 0.5 * (lo + hi);
                if f(mid) < target {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            return at(0.5 * (lo + hi));
        }
        previous = current;
    }
    panic!("F = {target} non atteint à r = {r}");
}

struct View {
    camera: pandora_render::CameraView,
    sun: SphereM,
}

fn render(h: &mut Harness, view: &View, shadows: bool) -> Rendered {
    render_scaled(h, view, shadows, 1.0)
}

fn render_scaled(h: &mut Harness, view: &View, shadows: bool, radius_scale: f64) -> Rendered {
    h.graph.settings().set_shadows_enabled(shadows);
    let bodies = [BodyDraw {
        key: 1,
        position: pos(DVec3::ZERO),
        radius_m: VOLUMETRIC_RADIUS_M,
        orientation: saturn_orientation(),
        material: MaterialKey("saturn".to_owned()),
        shape: saturn_shape(VOLUMETRIC_RADIUS_M),
        emission: None,
        tint: None,
    }];
    let frame = RenderFrame {
        camera: view.camera,
        lights: &[pandora_render::LightSource::sun(pos(view.sun.center))],
        bodies: &bodies,
        points: &[],
        markers: &[],
        radius_scale,
        t_tdb_s: 0.0,
        light_time: None,
    };
    h.render(&frame)
}

fn luminance(p: [f32; 4]) -> f64 {
    0.2126 * f64::from(p[0]) + 0.7152 * f64::from(p[1]) + 0.0722 * f64::from(p[2])
}

/// Point du plan des anneaux (z = 0) vu par le centre du pixel `(x, y)`, en f64.
fn ring_point_of_pixel(cam: &pandora_render::CameraView, x: u32, y: u32) -> Option<DVec3> {
    let tan_y = (cam.fov_y_rad * 0.5).tan();
    let tan_x = tan_y * f64::from(SIZE[0]) / f64::from(SIZE[1]);
    let ndc_x = 2.0 * (f64::from(x) + 0.5) / f64::from(SIZE[0]) - 1.0;
    let ndc_y = 1.0 - 2.0 * (f64::from(y) + 0.5) / f64::from(SIZE[1]);
    let dir = cam.orientation * DVec3::new(ndc_x * tan_x, ndc_y * tan_y, -1.0).normalize();
    let origin = pandora_coords::UniversePos::delta_m(pos(DVec3::ZERO), cam.position);
    (dir.z.abs() > 1e-12 && -origin.z / dir.z > 0.0).then(|| origin + dir * (-origin.z / dir.z))
}

#[test]
fn ca120_ca121_the_rendered_ring_shadow_follows_the_ellipsoid_model_across_the_penumbra() {
    let b_deg = -6.29;
    let mut h = harness();
    let target = ring_point(b_deg, 1.0e8, 0.5);
    let eye = target + DVec3::new(0.0, 0.0, CAMERA_HEIGHT_M);
    let view = View {
        camera: camera(eye, target, FOV_Y_RAD),
        sun: sun_sphere(b_deg),
    };
    let off = render(&mut h, &view, false);
    let on = render(&mut h, &view, true);
    let (sun, ell) = (view.sun, ellipsoid());
    let (mut worst, mut compared, mut in_penumbra) = (0.0_f64, 0usize, 0usize);
    let (mut min_fraction, mut max_fraction) = (1.0_f64, 0.0_f64);
    for y in 0..SIZE[1] {
        for x in 0..SIZE[0] {
            let lit = luminance(off.hdr_at(x, y));
            if lit <= 1.0e-6 {
                continue;
            }
            let Some(point) = ring_point_of_pixel(&view.camera, x, y) else {
                continue;
            };
            let expected = ellipsoid_fraction(point, sun, ell);
            let measured = luminance(on.hdr_at(x, y)) / lit;
            compared += 1;
            if expected > 0.02 && expected < 0.98 {
                in_penumbra += 1;
            }
            min_fraction = min_fraction.min(measured);
            max_fraction = max_fraction.max(measured);
            worst = worst.max((measured - expected).abs());
        }
    }
    println!(
        "{compared} pixels d'anneaux comparés, {in_penumbra} en pénombre ; F rendu de {min_fraction:.4} à {max_fraction:.4} ; pire écart au modèle {worst:.4}"
    );
    assert!(
        compared > 100_000,
        "l'image doit montrer les anneaux : {compared}"
    );
    assert!(
        in_penumbra > 20,
        "la pénombre doit être résolue : {in_penumbra} pixels"
    );
    assert!(
        min_fraction < 0.01,
        "pleine ombre atteinte : {min_fraction}"
    );
    assert!(
        max_fraction > 0.99,
        "pleine lumière atteinte : {max_fraction}"
    );
    assert!(worst < 1.0e-3, "écart au modèle CPU : {worst}");
}

/// Intersection en f64 du rayon du pixel `(x, y)` avec l'ellipsoïde de Saturne (pôle +Z, centre à l'origine) : point de la
/// surface vu par ce pixel.
fn globe_point_of_pixel(cam: &pandora_render::CameraView, x: u32, y: u32) -> Option<DVec3> {
    let tan_y = (cam.fov_y_rad * 0.5).tan();
    let tan_x = tan_y * f64::from(SIZE[0]) / f64::from(SIZE[1]);
    let ndc_x = 2.0 * (f64::from(x) + 0.5) / f64::from(SIZE[0]) - 1.0;
    let ndc_y = 1.0 - 2.0 * (f64::from(y) + 0.5) / f64::from(SIZE[1]);
    let dir = cam.orientation * DVec3::new(ndc_x * tan_x, ndc_y * tan_y, -1.0).normalize();
    let origin = pandora_coords::UniversePos::delta_m(pos(DVec3::ZERO), cam.position);
    let ell = ellipsoid();
    // Dilatation le long du pôle : l'ellipsoïde devient la sphère de rayon a.
    let stretch = |v: DVec3| DVec3::new(v.x, v.y, v.z * ell.equatorial_m / ell.polar_m);
    let (o, d) = (stretch(origin), stretch(dir));
    let dd = d.dot(d);
    let along = -o.dot(d) / dd;
    let h2 = (ell.equatorial_m.powi(2) - (o + d * along).length_squared()) / dd;
    (h2 >= 0.0).then(|| origin + dir * (along - h2.sqrt()))
}

/// Origine (m, repère de Saturne) et direction unitaire du rayon du pixel `(x, y)`, en f64.
fn pixel_ray(cam: &pandora_render::CameraView, x: u32, y: u32) -> (DVec3, DVec3) {
    let tan_y = (cam.fov_y_rad * 0.5).tan();
    let tan_x = tan_y * f64::from(SIZE[0]) / f64::from(SIZE[1]);
    let ndc_x = 2.0 * (f64::from(x) + 0.5) / f64::from(SIZE[0]) - 1.0;
    let ndc_y = 1.0 - 2.0 * (f64::from(y) + 0.5) / f64::from(SIZE[1]);
    let dir = cam.orientation * DVec3::new(ndc_x * tan_x, ndc_y * tan_y, -1.0).normalize();
    (
        pandora_coords::UniversePos::delta_m(pos(DVec3::ZERO), cam.position),
        dir,
    )
}

/// Vrai si le rayon du pixel traverse le plan des anneaux, dans l'étendue des anneaux, AVANT d'atteindre le globe en `globe_point` :
/// l'anneau est alors devant le globe et le pixel montre l'anneau (pas l'ombre sur le globe).
fn ring_in_front_of_globe(origin: DVec3, dir: DVec3, globe_point: DVec3) -> bool {
    if dir.z.abs() < 1.0e-12 {
        return false;
    }
    let t_ring = -origin.z / dir.z;
    let t_globe = (globe_point - origin).dot(dir);
    let radius = (origin + dir * t_ring).truncate().length();
    t_ring > 0.0
        && t_ring < t_globe
        && (SATURN_RINGS.inner_m..=SATURN_RINGS.edge_m).contains(&radius)
}

/// Vrai si les rayons vers le disque solaire depuis `point` passent a moins de `band_m` d'un bord net de l'ombre des anneaux
/// (limites d'extension et de zones de la bande) : la pénombre propre du bord, ~10 km au sol (`TOL-77` (e)).
fn near_ring_edge(point: DVec3, sun: SphereM, band_m: f64) -> bool {
    use pandora_render::rings::shadow::plane_hit;
    let s = sun.center - point;
    let axis = s.normalize();
    let e1 = axis.cross(DVec3::X).normalize();
    let e2 = axis.cross(e1);
    let (mut lo, mut hi) = (f64::MAX, 0.0_f64);
    for i in 0..72 {
        let phi = f64::from(i) * std::f64::consts::TAU / 72.0;
        let target = s + (e1 * phi.cos() + e2 * phi.sin()) * sun.radius;
        if let Some((radius, t)) = plane_hit(point, target.normalize(), DVec3::Z)
            && t > 0.0
        {
            lo = lo.min(radius);
            hi = hi.max(radius);
        }
    }
    let span = SATURN_RINGS.outer_m - SATURN_RINGS.inner_m;
    let mut edges = vec![SATURN_RINGS.inner_m, SATURN_RINGS.edge_m];
    edges.extend(
        SATURN_RINGS.layers[..3]
            .iter()
            .map(|l| SATURN_RINGS.inner_m + f64::from(l.u_max) * span),
    );
    edges.iter().any(|e| *e >= lo - band_m && *e <= hi + band_m)
}

/// Min et max du modèle CPU f64 sur 17 points du globe à moins de 50 m de `point` : le centre, puis 8 directions du plan tangent à 25 m et
/// à 50 m (reprojetés sur l'ellipsoïde par la dilatation le long du pôle).
fn model_envelope(point: DVec3, sun: SphereM, alpha: &dyn Fn(f64) -> f64) -> (f64, f64) {
    use pandora_render::rings::shadow::ring_shadow_fraction;
    let ell = ellipsoid();
    let stretch = ell.equatorial_m / ell.polar_m;
    let normal = DVec3::new(point.x, point.y, point.z * stretch * stretch).normalize();
    let helper = if normal.z.abs() < 0.9 {
        DVec3::Z
    } else {
        DVec3::X
    };
    let e1 = normal.cross(helper).normalize();
    let e2 = normal.cross(e1);
    let on_globe = |p: DVec3| {
        let dilated = DVec3::new(p.x, p.y, p.z * stretch);
        let d = dilated.normalize() * ell.equatorial_m;
        DVec3::new(d.x, d.y, d.z / stretch)
    };
    let mut points = vec![point];
    for radius in [25.0, 50.0] {
        for i in 0..8 {
            let phi = f64::from(i) * std::f64::consts::FRAC_PI_4;
            points.push(on_globe(point + (e1 * phi.cos() + e2 * phi.sin()) * radius));
        }
    }
    points
        .iter()
        .map(|p| ring_shadow_fraction(&SATURN_RINGS, alpha, *p, sun, DVec3::Z))
        .fold((f64::MAX, f64::MIN), |(lo, hi), f| (lo.min(f), hi.max(f)))
}

#[test]
fn ca121_the_rendered_ring_shadow_on_the_globe_follows_the_model() {
    use pandora_render::rings::shadow::ring_shadow_fraction;
    let b_deg = -6.29;
    let mut h = harness();
    let s_hat = sun_direction(b_deg);
    // Caméra du côté du Soleil (phase nulle), légèrement au nord pour voir la bande d'ombre entre l'équateur et le terminateur.
    let eye = s_hat * 3.0e8 + DVec3::new(0.0, 0.0, 4.0e7);
    let view = View {
        camera: camera(eye, DVec3::ZERO, 0.45),
        sun: sun_sphere(b_deg),
    };
    let off = render(&mut h, &view, false);
    let on = render(&mut h, &view, true);
    let alpha = |_u: f64| 1.0;
    let (mut globe, mut shadowed, mut agree) = (0usize, 0usize, 0usize);
    let (mut ring_in_front, mut edge_band) = (0usize, 0usize);
    let mut worst_edge = 0.0_f64;
    let (mut worst, mut min_ratio) = (0.0_f64, 1.0_f64);
    for y in 0..SIZE[1] {
        for x in 0..SIZE[0] {
            let lit = luminance(off.hdr_at(x, y));
            let Some(point) = globe_point_of_pixel(&view.camera, x, y) else {
                continue;
            };
            let to_sun = (view.sun.center - point).normalize();
            let normal = DVec3::new(
                point.x,
                point.y,
                point.z * (ellipsoid().equatorial_m / ellipsoid().polar_m).powi(2),
            )
            .normalize();
            if lit <= 1.0e-6 || normal.dot(to_sun) < 0.05 {
                continue; // hors du disque, ou trop près du terminateur (pixel de limbe : les anneaux y sont visibles)
            }
            // Pixels où l'anneau est DEVANT le globe exclus (le pixel montre l'anneau) ; pixels de la bande de 10 km d'un bord net
            // comptés à part (pénombre propre du bord, TOL-77 (e)).
            let (origin, dir) = pixel_ray(&view.camera, x, y);
            if ring_in_front_of_globe(origin, dir, point) {
                ring_in_front += 1;
                continue;
            }
            let edge = near_ring_edge(point, view.sun, 10_000.0);
            let model = ring_shadow_fraction(&SATURN_RINGS, &alpha, point, view.sun, DVec3::Z);
            let measured = luminance(on.hdr_at(x, y)) / lit;
            if edge {
                // Bande de ~10 km d'un bord net : pénombre propre du bord (TOL-77 (e)). Le pixel GPU doit tomber dans l'enveloppe
                // [min - 1e-4, max + 1e-4] du modèle f64 sur les points du globe à moins de 50 m du point du pixel.
                edge_band += 1;
                let (lo, hi) = model_envelope(point, view.sun, &alpha);
                let overshoot = (lo - 1.0e-4 - measured)
                    .max(measured - (hi + 1.0e-4))
                    .max(0.0);
                worst_edge = worst_edge.max(overshoot);
                continue;
            }
            globe += 1;
            if model < 0.999 {
                shadowed += 1;
            }
            min_ratio = min_ratio.min(measured);
            let error = (measured - model).abs();
            if error < 0.01 {
                agree += 1;
            }
            worst = worst.max(error);
        }
    }
    println!(
        "{globe} pixels de globe comparés ({ring_in_front} exclus : anneau devant ; {edge_band} exclus : bande de 10 km d'un bord), {shadowed} dans l'ombre des anneaux, {agree} à 0,01 du modèle ; pire écart hors bande {worst:.5} ; F minimal rendu {min_ratio:.4}"
    );
    assert!(
        ring_in_front > 0,
        "le cadrage doit contenir des pixels d'anneau devant le globe"
    );
    assert!(globe > 100_000, "le globe doit être visible : {globe}");
    assert!(
        shadowed > 500,
        "les anneaux doivent ombrer le globe : {shadowed}"
    );
    assert!(min_ratio < 0.2, "ombre marquée sur le globe : {min_ratio}");
    assert!(worst < 1.0e-4, "pire écart hors bande de bord : {worst}");
    println!(
        "bande de bord : {edge_band} pixels, pire dépassement de l'enveloppe de 50 m {worst_edge:.2e}"
    );
    assert!(edge_band > 0, "le cadrage doit contenir des pixels de bord");
    assert!(
        worst_edge <= 0.0,
        "bande de bord (TOL-77 (e)) : dépassement de l'enveloppe {worst_edge:.2e}"
    );
}

#[test]
fn d116_the_enlarged_display_mode_has_no_ring_or_planet_shadow() {
    // Même cadrage que la capture de la pénombre, en mode agrandi : ombres actives et coupées donnent la même image.
    let b_deg = -6.29;
    let mut h = harness();
    let target = ring_point(b_deg, 1.0e8, 0.5);
    let eye = target + DVec3::new(0.0, 0.0, 4.0e9);
    let view = View {
        camera: camera(eye, target, 0.05),
        sun: sun_sphere(b_deg),
    };
    let off = render_scaled(&mut h, &view, false, 20.0);
    let on = render_scaled(&mut h, &view, true, 20.0);
    assert!(
        off.hdr.iter().any(|p| p[3] > 0.0 || p[0] > 0.0),
        "l'image doit montrer Saturne"
    );
    assert_eq!(off.hdr, on.hdr, "D116 : aucune ombre en mode agrandi");
}

#[test]
fn a_ringed_body_without_a_table_shape_still_shadows_its_rings_as_a_sphere() {
    // Matériau à anneaux absent de la table des formes : la planète est une sphère de rayon `radius_m`, l'ombre n'est pas coupée.
    let mut h = Harness::new(SIZE, None);
    let albedo = rgba8_with_mips(2, 1, &[120, 120, 120, 255, 120, 120, 120, 255], true).unwrap();
    h.graph.register_material(
        &h.gpu,
        "ringed_sphere",
        Some(&albedo),
        Some((SATURN_RINGS, &opaque_strip())),
    );
    let b = (-6.29_f64).to_radians();
    let sun = pos(DVec3::new(b.cos(), 0.0, b.sin()) * SUN_DISTANCE_M);
    // Même cadrage que la pénombre de l'ellipsoïde, centré sur le bord de l'ombre d'une sphère de 58 232 km.
    let sphere = EllipsoidM {
        center: DVec3::ZERO,
        pole: DVec3::Z,
        equatorial_m: VOLUMETRIC_RADIUS_M,
        polar_m: VOLUMETRIC_RADIUS_M,
    };
    let sun_sphere = SphereM {
        center: DVec3::new(b.cos(), 0.0, b.sin()) * SUN_DISTANCE_M,
        radius: ph::SUN_RADIUS_M,
    };
    let f = |d: f64| {
        let th = std::f64::consts::PI + d;
        ellipsoid_fraction(
            DVec3::new(1.0e8 * th.cos(), 1.0e8 * th.sin(), 0.0),
            sun_sphere,
            sphere,
        )
    };
    let (mut lo, mut hi) = (0.0, 1.5);
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if f(mid) < 0.5 { lo = mid } else { hi = mid }
    }
    let th = std::f64::consts::PI + 0.5 * (lo + hi);
    let target = DVec3::new(1.0e8 * th.cos(), 1.0e8 * th.sin(), 0.0);
    let cam = camera(
        target + DVec3::new(0.0, 0.0, CAMERA_HEIGHT_M),
        target,
        FOV_Y_RAD,
    );
    let bodies = [BodyDraw {
        key: 1,
        position: pos(DVec3::ZERO),
        radius_m: VOLUMETRIC_RADIUS_M,
        orientation: saturn_orientation(),
        material: MaterialKey("ringed_sphere".to_owned()),
        shape: None,
        emission: None,
        tint: None,
    }];
    let frame = RenderFrame {
        camera: cam,
        lights: &[pandora_render::LightSource::sun(sun)],
        bodies: &bodies,
        points: &[],
        markers: &[],
        radius_scale: 1.0,
        t_tdb_s: 0.0,
        light_time: None,
    };
    h.graph.settings().set_shadows_enabled(false);
    let off = h.render(&frame);
    h.graph.settings().set_shadows_enabled(true);
    let on = h.render(&frame);
    let (mut lo_f, mut hi_f) = (1.0_f64, 0.0_f64);
    for (a, b) in off.hdr.iter().zip(&on.hdr) {
        if luminance(*a) > 1e-6 {
            let r = luminance(*b) / luminance(*a);
            lo_f = lo_f.min(r);
            hi_f = hi_f.max(r);
        }
    }
    assert!(
        lo_f < 0.01 && hi_f > 0.99,
        "ombre de la sphère sur ses anneaux : F de {lo_f} à {hi_f}"
    );
}
