//! Banc B6 : l'atmosphère rendue (Hillaire 2020, graphe complet, tampon HDR) contre la référence Monte Carlo du même
//! transfert radiatif (`atmosphere::reference`, tous ordres de diffusion, même albédo du sol). Protocole :
//! `docs/physics/validation.md` § « Banc B6 » ; seuils `TOL-43` (ciel vu du sol), `TOL-44` (limbe), `TOL-45` (sol vu à
//! travers l'atmosphère, option A de la décision D50 : éclairement du sol par le ciel).
//!
//! La référence renvoie sa moyenne ET son erreur-type par canal : un cas dont `σ_MC(Y) > 1 %` ou `σ_MC(canal) > 2 %` est
//! INVALIDE (le test échoue : le bruit masquerait l'écart). Les libellés donnent la géométrie réellement évaluée (direction
//! du centre du pixel lu), pas l'angle visé. Les mesures sont imprimées (`--no-capture`).

#![allow(clippy::disallowed_methods)] // D3 concerne la physique ; ces tests construisent des poses et des mesures

mod support;

use glam::{DQuat, DVec3};
use pandora_coords::CameraView;
use pandora_render::atmosphere::{AtmosphereDef, EARTH, reference};
use pandora_render::frame::{BodyDraw, MaterialKey, RenderFrame};
use pandora_render::photometry as ph;
use pandora_render::planet::texture::rgba8_with_mips;
use support::{Harness, pos};

const N: u32 = 256;
/// Chemins par défaut (`σ_MC(Y)` de 0,2 à 0,8 % pour le ciel et les limbes bas).
const PATHS: u32 = 60_000;
/// Limbe à 55 km : 0,2 à 1 % seulement des chemins y subissent une collision réelle (rendu-photometrie.md § 1.2).
const PATHS_HIGH_LIMB: u32 = 2_000_000;
/// Sol à travers l'atmosphère (`σ_MC(Y)` 0,5 à 1,6 % à 6 000 chemins).
const PATHS_GROUND: u32 = 40_000;

/// TOL-43 : ciel vu du sol.
const TOL_43_Y: f64 = 0.08;
const TOL_43_CHANNEL: f64 = 0.15;
/// TOL-44 : limbe vu de 400 km.
const TOL_44_Y: f64 = 0.08;
const TOL_44_CHANNEL: f64 = 0.15;
/// TOL-45 : sol vu de 400 km à travers l'atmosphère (option A, D50).
const TOL_45_Y: f64 = 0.08;
const TOL_45_CHANNEL: f64 = 0.15;
/// Bruit maximal toléré de la référence (erreur-type relative).
const SIGMA_Y_MAX: f64 = 0.01;
const SIGMA_CHANNEL_MAX: f64 = 0.02;

fn y(p: [f64; 3]) -> f64 {
    0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]
}

/// Texture uniforme d'albédo linéaire `albedo` (arrondi à l'octet sRGB le plus proche) ; retourne aussi l'albédo réellement
/// stocké.
fn uniform_albedo(albedo: f64) -> (pandora_render::planet::texture::TextureImage, f64) {
    let encode = |l: f64| {
        let v = if l <= 0.003_130_8 {
            l * 12.92
        } else {
            1.055 * l.powf(1.0 / 2.4) - 0.055
        };
        (v * 255.0).round().clamp(0.0, 255.0) as u8
    };
    let b = encode(albedo);
    let c = f64::from(b) / 255.0;
    let stored = if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    };
    let px: Vec<u8> = [b, b, b, 255, b, b, b, 255].to_vec();
    (rgba8_with_mips(2, 1, &px, true).expect("texture"), stored)
}

struct Case {
    label: String,
    camera_km: DVec3,
    forward: DVec3,
    up: DVec3,
    sun: DVec3,
    pixel: (u32, u32),
    paths: u32,
}

struct Outcome {
    label: String,
    got: [f64; 3],
    want: [f64; 3],
    sigma: [f64; 3],
}

impl Outcome {
    fn err_y(&self) -> f64 {
        y(self.got) / y(self.want) - 1.0
    }

    fn err_channels(&self) -> [f64; 3] {
        [0, 1, 2].map(|c| self.got[c] / self.want[c] - 1.0)
    }

    fn sigma_y(&self) -> f64 {
        let w = [0.2126, 0.7152, 0.0722];
        (0..3)
            .map(|c| (w[c] * self.sigma[c]).powi(2))
            .sum::<f64>()
            .sqrt()
            / y(self.want)
    }

    fn sigma_channels(&self) -> [f64; 3] {
        [0, 1, 2].map(|c| self.sigma[c] / self.want[c])
    }

    fn print(&self, tol: &str, limit_y: f64, limit_ch: f64) {
        let e = self.err_channels();
        let s = self.sigma_channels();
        eprintln!(
            "{:<46} Y rendu {:.4e} / réf {:.4e} : {:+6.1} %   RVB {:+5.1} {:+5.1} {:+5.1} %   σ_MC Y {:.2} % RVB {:.1} {:.1} {:.1} %   [{tol} : {:.0} % / {:.0} %]",
            self.label,
            y(self.got),
            y(self.want),
            self.err_y() * 100.0,
            e[0] * 100.0,
            e[1] * 100.0,
            e[2] * 100.0,
            self.sigma_y() * 100.0,
            s[0] * 100.0,
            s[1] * 100.0,
            s[2] * 100.0,
            limit_y * 100.0,
            limit_ch * 100.0
        );
    }

    /// Le cas est-il exploitable (bruit de la référence assez bas) ?
    fn assert_valid(&self) {
        assert!(
            self.sigma_y() <= SIGMA_Y_MAX,
            "{} : cas INVALIDE, σ_MC(Y) = {:.2} % > {:.0} %",
            self.label,
            self.sigma_y() * 100.0,
            SIGMA_Y_MAX * 100.0
        );
        for (c, s) in self.sigma_channels().iter().enumerate() {
            assert!(
                *s <= SIGMA_CHANNEL_MAX,
                "{} : cas INVALIDE, σ_MC(canal {c}) = {:.2} % > {:.0} %",
                self.label,
                s * 100.0,
                SIGMA_CHANNEL_MAX * 100.0
            );
        }
    }

    fn assert_within(&self, limit_y: f64, limit_ch: f64) {
        self.assert_valid();
        assert!(
            self.err_y().abs() <= limit_y,
            "{} : écart de luminance {:+.1} % (seuil {:.0} %)",
            self.label,
            self.err_y() * 100.0,
            limit_y * 100.0
        );
        for (c, e) in self.err_channels().iter().enumerate() {
            assert!(
                e.abs() <= limit_ch,
                "{} : canal {c} {:+.1} % (seuil {:.0} %)",
                self.label,
                e * 100.0,
                limit_ch * 100.0
            );
        }
    }
}

/// Direction monde du centre du pixel `(col, row)` pour une caméra de champ 90°, image N x N.
fn pixel_ray(cam: &CameraView, pixel: (u32, u32)) -> DVec3 {
    let nx = 2.0 * (f64::from(pixel.0) + 0.5) / f64::from(N) - 1.0;
    let ny = 1.0 - 2.0 * (f64::from(pixel.1) + 0.5) / f64::from(N);
    (cam.orientation * DVec3::new(nx, ny, -1.0)).normalize()
}

/// Rend un cas dans le graphe complet et lit le pixel ; la référence est évaluée dans la direction du centre de ce pixel.
fn evaluate(h: &mut Harness, def: &AtmosphereDef, case: &Case, albedo: f64) -> (Outcome, DVec3) {
    let earth_r = f64::from(EARTH.ground_radius_km) * 1000.0;
    let body = BodyDraw {
        key: 1,
        position: pos(DVec3::ZERO),
        radius_m: earth_r,
        orientation: DQuat::IDENTITY,
        material: MaterialKey("earth".to_owned()),
        shape: None,
        emission: None,
        tint: None,
    };
    let cam = CameraView::looking_along(
        pos(case.camera_km * 1000.0),
        case.forward,
        case.up,
        std::f64::consts::FRAC_PI_2,
    );
    let sun_distance = ph::AU_M;
    let bodies = [body];
    let frame = RenderFrame {
        camera: cam,
        lights: &[pandora_render::LightSource::sun(pos(
            case.sun * sun_distance
        ))],
        bodies: &bodies,
        points: &[],
        markers: &[],
        radius_scale: 1.0,
        t_tdb_s: 0.0,
        light_time: None,
    };
    let image = h.render(&frame);
    let sun_e = ph::sun_illuminance_lux(sun_distance) * ph::HDR_PRE_EXPOSURE;
    let px = image.hdr_at(case.pixel.0, case.pixel.1);
    let got = [0, 1, 2].map(|c| f64::from(px[c]) / sun_e);
    let dir = pixel_ray(&cam, case.pixel);
    let mut ref_def = *def;
    ref_def.ground_albedo = albedo as f32;
    let (want, sigma) =
        reference::radiance_with_error(&ref_def, case.camera_km, dir, case.sun, case.paths, 42);
    (
        Outcome {
            label: case.label.clone(),
            got,
            want,
            sigma,
        },
        dir,
    )
}

fn row_for_elevation_deg(e: f64) -> u32 {
    let ndc = e.to_radians().tan();
    let row = ((1.0 - ndc) / 2.0 * f64::from(N) - 0.5).round();
    // Le champ de 90° borne le site à 45° : une ligne négative est ramenée à 0 (et non saturée en silence).
    row.clamp(0.0, f64::from(N - 1)) as u32
}

/// Caméra qui regarde vers +X avec +Y en haut, ligne `row`, colonne centrale : sites et limbes.
fn forward_cases() -> (CameraView, DVec3) {
    let cam = CameraView::looking_along(
        pos(DVec3::ZERO),
        DVec3::X,
        DVec3::Y,
        std::f64::consts::FRAC_PI_2,
    );
    (cam, DVec3::X)
}

fn elevation_of_row(row: u32) -> f64 {
    let (cam, _) = forward_cases();
    let d = pixel_ray(&cam, (N / 2, row));
    d.y.atan2(d.x.hypot(d.z)).to_degrees()
}

fn sky_cases() -> Vec<Case> {
    let ground = DVec3::new(0.0, f64::from(EARTH.ground_radius_km) + 0.5, 0.0);
    let mut cases = Vec::new();
    for zenith in [30.0f64, 75.0, 88.0] {
        let z = zenith.to_radians();
        for site in [5.0, 30.0, 45.0] {
            let row = row_for_elevation_deg(site);
            cases.push(Case {
                label: format!(
                    "sol, Soleil z={zenith:.0}°, site {:.1}° (visé {site:.0}°)",
                    elevation_of_row(row)
                ),
                camera_km: ground,
                forward: DVec3::X,
                up: DVec3::Y,
                sun: DVec3::new(z.sin(), z.cos(), 0.0),
                pixel: (N / 2, row),
                paths: PATHS,
            });
        }
    }
    cases
}

fn limb_cases() -> Vec<Case> {
    let r = f64::from(EARTH.ground_radius_km);
    let orbit = DVec3::new(0.0, r + 400.0, 0.0);
    let z = 60f64.to_radians();
    let mut cases = Vec::new();
    for tangent in [10.0f64, 30.0, 60.0] {
        // Le rayon de hauteur tangente h part sous l'horizontale de acos((R + h) / (R + 400)).
        let depression = ((r + tangent) / (r + 400.0)).acos();
        let row = row_for_elevation_deg(-depression.to_degrees());
        let (cam, _) = forward_cases();
        let d = pixel_ray(&cam, (N / 2, row));
        let actual = (orbit.cross(d)).length() - r;
        cases.push(Case {
            label: format!("limbe 400 km, h={actual:.1} km (visé {tangent:.0})"),
            camera_km: orbit,
            forward: DVec3::X,
            up: DVec3::Y,
            sun: DVec3::new(z.sin(), z.cos(), 0.0),
            pixel: (N / 2, row),
            paths: if actual > 40.0 {
                PATHS_HIGH_LIMB
            } else {
                PATHS
            },
        });
    }
    cases
}

/// Les 6 cas de `TOL-45` : caméra à 400 km, Soleil à z = 30°, 60°, 80° au point visé, visée au sol 0° et 60°.
fn ground_cases() -> Vec<Case> {
    let r = f64::from(EARTH.ground_radius_km);
    let mut cases = Vec::new();
    for zenith in [30.0f64, 60.0, 80.0] {
        for view in [0.0f64, 60.0] {
            let v = view.to_radians();
            let target = DVec3::new(0.0, r, 0.0);
            // Caméra à 400 km d'altitude, la visée faisant l'angle `view` avec la normale locale du point visé.
            let d = DVec3::new(v.sin(), v.cos(), 0.0);
            let b = target.dot(d);
            let t = -b + (b * b - target.length_squared() + (r + 400.0) * (r + 400.0)).sqrt();
            let camera = target + d * t;
            // Pixel central : le point réellement visé est celui du rayon du pixel (écart < 0,2°), le Soleil est défini
            // par rapport à la normale de CE point, dans le plan Soleil-caméra-centre, du côté de la caméra.
            let forward = (target - camera).normalize();
            let up = DVec3::Z;
            let cam = CameraView::looking_along(
                pos(camera * 1000.0),
                forward,
                up,
                std::f64::consts::FRAC_PI_2,
            );
            let pixel = (N / 2, N / 2);
            let ray = pixel_ray(&cam, pixel);
            let b = camera.dot(ray);
            let disc = b * b - camera.length_squared() + r * r;
            assert!(disc > 0.0, "le rayon manque la Terre");
            let hit = camera + ray * (-b - disc.sqrt());
            let normal = hit.normalize();
            let tangent = {
                let away = camera - hit;
                let h = away - normal * away.dot(normal);
                if h.length() < 1.0e-6 {
                    DVec3::X
                } else {
                    h.normalize()
                }
            };
            let z = zenith.to_radians();
            let sun = (normal * z.cos() + tangent * z.sin()).normalize();
            let actual_view = (camera - hit).normalize().dot(normal).acos().to_degrees();
            cases.push(Case {
                label: format!(
                    "sol 400 km, Soleil z={zenith:.0}°, visée {actual_view:.1}° (visée {view:.0}°)"
                ),
                camera_km: camera,
                forward,
                up,
                sun,
                pixel,
                paths: PATHS_GROUND,
            });
        }
    }
    cases
}

#[test]
fn b6_tol_43_sky_from_the_ground_against_the_reference() {
    let mut h = Harness::new([N, N], None);
    for case in sky_cases() {
        let (o, _) = evaluate(&mut h, &EARTH, &case, f64::from(EARTH.ground_albedo));
        o.print("TOL-43", TOL_43_Y, TOL_43_CHANNEL);
        o.assert_within(TOL_43_Y, TOL_43_CHANNEL);
    }
}

#[test]
fn b6_tol_44_limb_from_400_km_against_the_reference() {
    let mut h = Harness::new([N, N], None);
    for case in limb_cases() {
        let (o, _) = evaluate(&mut h, &EARTH, &case, f64::from(EARTH.ground_albedo));
        o.print("TOL-44", TOL_44_Y, TOL_44_CHANNEL);
        o.assert_within(TOL_44_Y, TOL_44_CHANNEL);
    }
}

/// Vérifie que le pixel lu tombe sur le sol (condition de `atmosphere.part.wgsl` : `|r - R_sol| < 5e-4 R_sol`).
fn assert_ground_pixel(case: &Case, dir: DVec3) {
    let r = f64::from(EARTH.ground_radius_km);
    let b = case.camera_km.dot(dir);
    let disc = b * b - case.camera_km.length_squared() + r * r;
    assert!(disc > 0.0, "{} : le rayon manque le sol", case.label);
    let t = -b - disc.sqrt();
    assert!(t > 0.0);
    let p = case.camera_km + dir * t;
    assert!((p.length() - r).abs() < 5.0e-4 * r, "{}", case.label);
}

#[test]
fn b6_tol_45_ground_through_the_atmosphere_against_the_reference() {
    let cases = ground_cases();
    assert_eq!(cases.len(), 6);
    // Sol : matériau uniforme d'albédo `EARTH.ground_albedo` (octet sRGB le plus proche), rendu par la planète éclairée puis
    // la passe atmosphère. Contrôle : atmosphère ET matériau à albédo nul : seule reste la diffusion du trajet.
    let (albedo_image, stored) = uniform_albedo(f64::from(EARTH.ground_albedo));
    let mut with_ground = Harness::new([N, N], None);
    with_ground
        .graph
        .register_material(&with_ground.gpu, "earth", Some(&albedo_image), None);
    let mut no_albedo_def = EARTH;
    no_albedo_def.ground_albedo = 0.0;
    let (black_image, _) = uniform_albedo(0.0);
    let mut control = Harness::with_atmosphere([N, N], None, no_albedo_def);
    control
        .graph
        .register_material(&control.gpu, "earth", Some(&black_image), None);
    let mut worst_y = 0.0f64;
    for case in &cases {
        let (o, dir) = evaluate(&mut with_ground, &EARTH, case, stored);
        assert_ground_pixel(case, dir);
        o.print("TOL-45", TOL_45_Y, TOL_45_CHANNEL);
        let (c, _) = evaluate(&mut control, &no_albedo_def, case, 0.0);
        eprintln!(
            "{:<46} contrôle albédo 0 : Y {:+6.1} % (diffusion du trajet seule) ; écart propre au sol {:+6.1} points",
            "",
            c.err_y() * 100.0,
            (o.err_y() - c.err_y()) * 100.0
        );
        worst_y = worst_y.max(o.err_y().abs());
        o.assert_within(TOL_45_Y, TOL_45_CHANNEL);
    }
    eprintln!(
        "TOL-45 : écart maximal de luminance {:.1} %",
        worst_y * 100.0
    );
}
