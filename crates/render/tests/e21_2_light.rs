//! Lot 2 d'E2.1, mesures sur le graphe complet (adaptateur réel) : CA-181 (e) (`TOL-88`, tampon HDR), CA-182, CA-184,
//! CA-185 et CA-186. Chaque test affiche valeur et tolérance. Captures écrites seulement si `PANDORA_E21_CAPTURES` nomme un
//! dossier.

#![allow(clippy::disallowed_methods)]

mod support;

use glam::{DQuat, DVec3};
use pandora_coords::{CameraView, UniversePos};
use pandora_render::frame::{BodyDraw, MaterialKey, RenderFrame};
use pandora_render::photometry as ph;
use pandora_render::shadows::{ShadowPlans, ShadowSources, shadow_set_for};
use pandora_render::stars::color;
use pandora_render::{Emission, LightSource, Tint, TintClass};
use support::{Harness, Rendered, pos};

const SIZE: [u32; 2] = [960, 540];
const FOV_Y: f64 = std::f64::consts::FRAC_PI_3;
const EARTH_R: f64 = 6.371e6;

/// `(masse M☉, T (K), rayon R☉)` : lois de `creation-astres.md` § 3, valeurs imprimées par le test d'`app` (CA-181 (a)).
const STARS: [(f64, f64, f64); 3] = [
    (0.3, 3518.16, 0.25812),
    (1.0, 5771.92, 0.99200),
    (5.0, 16_167.03, 3.45381),
];

fn body(key: u64, center: DVec3, radius_m: f64, material: &str) -> BodyDraw {
    BodyDraw {
        key,
        position: pos(center),
        radius_m,
        orientation: DQuat::IDENTITY,
        material: MaterialKey(material.to_owned()),
        shape: None,
        emission: None,
        tint: None,
    }
}

fn planet(key: u64, center: DVec3, radius_m: f64, class: TintClass, albedo: f32) -> BodyDraw {
    let mut b = body(key, center, radius_m, "planet");
    b.tint = Some(Tint {
        class,
        bond_albedo: albedo,
    });
    b
}

fn star_body(key: u64, center: DVec3, star: (f64, f64, f64)) -> BodyDraw {
    let mut b = body(key, center, star.2 * ph::SUN_RADIUS_M, "star");
    b.emission = Some(Emission::star(star.1));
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

/// Étoile `star` à `at`, hors champ (source seule).
fn light(key: u64, at: DVec3, star: (f64, f64, f64)) -> LightSource {
    light_of(&star_body(key, at, star))
}

fn view(from: DVec3, target: DVec3) -> CameraView {
    support::camera(from, target, FOV_Y)
}

fn render(
    h: &mut Harness,
    cam: CameraView,
    lights: &[LightSource],
    bodies: &[BodyDraw],
) -> Rendered {
    h.render(&RenderFrame {
        camera: cam,
        lights,
        bodies,
        points: &[],
        markers: &[],
        radius_scale: 1.0,
        t_tdb_s: 0.0,
        light_time: None,
    })
}

fn capture(name: &str, size: [u32; 2], rgba: &[u8]) {
    let Some(dir) = std::env::var_os("PANDORA_E21_CAPTURES") else {
        return;
    };
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir).expect("dossier");
    let file = std::fs::File::create(dir.join(format!("{name}.png"))).expect("fichier");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), size[0], size[1]);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .expect("en-tête")
        .write_image_data(rgba)
        .expect("image");
}

/// Recadrage de `half` pixels autour du centre, grossi `zoom` fois sans lissage.
fn crop_zoom(image: &Rendered, half: u32, zoom: u32) -> ([u32; 2], Vec<u8>) {
    let side = half * 2 * zoom;
    let (x0, y0) = (image.size[0] / 2 - half, image.size[1] / 2 - half);
    let mut out = Vec::with_capacity((side * side * 4) as usize);
    for y in 0..side {
        for x in 0..side {
            out.extend(image.rgba_at(x0 + x / zoom, y0 + y / zoom));
        }
    }
    ([side, side], out)
}

/// Normale de la sphère (rayon `r`, à l'origine) vue au centre du pixel `(x, y)` par `cam`.
fn normal_at(cam: &CameraView, x: u32, y: u32, r: f64) -> Option<DVec3> {
    let tan_y = (FOV_Y * 0.5).tan();
    let tan_x = tan_y * f64::from(SIZE[0]) / f64::from(SIZE[1]);
    let tx = (2.0 * (f64::from(x) + 0.5) / f64::from(SIZE[0]) - 1.0) * tan_x;
    let ty = (1.0 - 2.0 * (f64::from(y) + 0.5) / f64::from(SIZE[1])) * tan_y;
    let ray = (cam.orientation * DVec3::new(tx, ty, -1.0)).normalize();
    let o = UniversePos::delta_m(UniversePos::ORIGIN, cam.position);
    let b = o.dot(ray);
    let disc = b * b - o.length_squared() + r * r;
    (disc > 0.0).then(|| (o + ray * (-b - disc.sqrt())).normalize())
}

#[test]
fn ca181_e_and_ca182_two_stars_add_up_in_the_hdr_buffer_in_any_order() {
    let mut h = Harness::new(SIZE, None);
    // Distances choisies pour des éclairements voisins (à distance égale, 5 M☉ éclaire 1e5 fois plus que 0,3 M☉).
    let (d1, d2) = (
        DVec3::new(-0.92, 0.0, 0.39) * 0.05 * ph::AU_M,
        DVec3::new(0.92, 0.0, 0.39) * 16.25 * ph::AU_M,
    );
    let lights = [light(11, d1, STARS[0]), light(12, d2, STARS[2])];
    let p = planet(1, DVec3::ZERO, EARTH_R, TintClass::Rock, 0.25);
    let tint = p.tint.expect("teinte").reflectance();
    let cam = view(DVec3::Z * 3.0 * EARTH_R, DVec3::ZERO);
    let image = render(&mut h, cam, &lights, std::slice::from_ref(&p));
    let reversed = render(
        &mut h,
        cam,
        &[lights[1], lights[0]],
        std::slice::from_ref(&p),
    );
    assert!(
        image.hdr == reversed.hdr,
        "CA-182 : ordre des sources inversé, image différente"
    );
    println!("CA-182 ordre des étoiles inversé : tampon HDR identique au bit près");
    // Centre (éclairé par les deux), bord gauche et bord droit (une seule étoile).
    for (name, x) in [
        ("les deux", 480_u32),
        ("étoile 0,3 M☉", 340),
        ("étoile 5 M☉", 620),
    ] {
        let n = normal_at(&cam, x, 270, EARTH_R).expect("sur le disque");
        let cosines = [d1.normalize().dot(n), d2.normalize().dot(n)];
        match name {
            "les deux" => assert!(cosines[0] > 0.0 && cosines[1] > 0.0),
            "étoile 0,3 M☉" => assert!(cosines[0] > 0.0 && cosines[1] < 0.0, "{cosines:?}"),
            _ => assert!(cosines[0] < 0.0 && cosines[1] > 0.0, "{cosines:?}"),
        }
        let pixel = image.hdr_at(x, 270);
        let mut worst = 0.0_f64;
        for c in 0..3 {
            let expected: f64 = lights
                .iter()
                .zip(cosines)
                .map(|(l, cos)| {
                    let distance = UniversePos::delta_m(p.position, l.position).length();
                    f64::from(tint[c])
                        * l.illuminance_lux(distance)
                        * f64::from(l.rgb[c])
                        * cos.max(0.0)
                        * ph::HDR_PRE_EXPOSURE
                        / std::f64::consts::PI
                })
                .sum();
            worst = worst.max((f64::from(pixel[c]) / expected - 1.0).abs());
        }
        println!("TOL-88 (e) {name} : pire écart de canal {worst:.2e} (tolérance 1e-2)");
        assert!(worst <= 0.01, "{name} : {worst}");
    }
    capture("planete_deux_etoiles", SIZE, &image.rgba);
}

#[test]
fn ca182_shadows_and_atmosphere_follow_the_dominant_star() {
    let planet_body = body(1, DVec3::ZERO, EARTH_R, "earth");
    let moon = body(2, DVec3::new(-4.0e7, 0.0, 0.0), 1.7e6, "moon");
    let bodies = [planet_body.clone(), moon];
    for (near, far) in [(-1.0_f64, 3.0_f64), (-3.0, 1.0)] {
        let lights = [
            light(
                11,
                DVec3::X * near.signum() * ph::AU_M * near.abs(),
                STARS[1],
            ),
            light(12, DVec3::X * far.signum() * ph::AU_M * far.abs(), STARS[1]),
        ];
        let frame = RenderFrame {
            camera: view(DVec3::Z * 3.0 * EARTH_R, DVec3::ZERO),
            lights: &lights,
            bodies: &bodies,
            points: &[],
            markers: &[],
            radius_scale: 1.0,
            t_tdb_s: 0.0,
            light_time: None,
        };
        let (set, _) = shadow_set_for(&ShadowSources { frame: &frame }, 0, DQuat::IDENTITY);
        let dominant = if near.abs() < far.abs() { near } else { far };
        println!(
            "CA-182 ombres : source x = {:.3e} m, rayon {:.4e} m (dominante attendue {dominant} au, rayon {:.4e})",
            set.sun[0], set.sun[3], lights[0].radius_m
        );
        assert!((f64::from(set.sun[0]) / (dominant * ph::AU_M) - 1.0).abs() < 1e-6);
        assert!((f64::from(set.sun[3]) / lights[0].radius_m - 1.0).abs() < 1e-6);
        // La Lune, du côté -X, ne porte ombre que si la dominante est de son côté.
        assert_eq!(
            set.count() == 1,
            dominant < 0.0,
            "occultant : {}",
            set.count()
        );
    }
    // Atmosphère : avec une seconde étoile négligeable en face, le halo du limbe éclairé est celui de la dominante seule.
    let mut h = Harness::new(SIZE, None);
    let cam = view(DVec3::Z * 3.0 * EARTH_R, DVec3::ZERO);
    let strong = light(11, DVec3::new(1.0, 0.0, 0.3) * ph::AU_M, STARS[1]);
    let weak = light(5, DVec3::new(-30.0, 0.0, 9.0) * ph::AU_M, STARS[0]);
    let alone = render(&mut h, cam, &[strong], std::slice::from_ref(&planet_body));
    let both = render(
        &mut h,
        cam,
        &[weak, strong],
        std::slice::from_ref(&planet_body),
    );
    // Halo : premier pixel hors du disque, à droite.
    let edge = (480..960)
        .find(|&x| normal_at(&cam, x, 270, EARTH_R).is_none())
        .expect("limbe");
    let (a, b) = (alone.hdr_at(edge + 1, 270), both.hdr_at(edge + 1, 270));
    let gap = (0..3)
        .map(|c| (f64::from(b[c]) / f64::from(a[c]).max(1e-12) - 1.0).abs())
        .fold(0.0, f64::max);
    println!(
        "CA-182 atmosphère : halo du limbe {a:?} seul, {b:?} à deux ; écart {gap:.2e} (tolérance 1e-2)"
    );
    assert!(a[2] > 0.0, "halo présent");
    assert!(gap < 0.01);
}

fn chroma8(c: [f32; 4]) -> [f64; 3] {
    let peak = c[0].max(c[1]).max(c[2]).max(1e-30);
    [0, 1, 2].map(|i| {
        let v = f64::from(c[i] / peak);
        let srgb = if v <= 0.003_130_8 {
            v * 12.92
        } else {
            1.055 * v.powf(1.0 / 2.4) - 0.055
        };
        255.0 * srgb
    })
}

/// Distance de la caméra pour un disque de `px` pixels de diamètre.
fn distance_for(radius_m: f64, px: f64) -> f64 {
    let tan_alpha = px * (FOV_Y * 0.5).tan() / f64::from(SIZE[1]);
    radius_m * (1.0 + tan_alpha * tan_alpha).sqrt() / tan_alpha
}

#[test]
fn ca184_colour_and_apparent_diameter_of_created_stars() {
    let mut h = Harness::new(SIZE, None);
    for (i, star) in STARS.into_iter().enumerate() {
        let s = star_body(20, DVec3::ZERO, star);
        let d = distance_for(s.radius_m, 300.0);
        let cam = view(DVec3::Z * d, DVec3::ZERO);
        let image = render(&mut h, cam, &[light_of(&s)], std::slice::from_ref(&s));
        let want = color::blackbody_srgb_linear(star.1);
        let want = chroma8([want[0] as f32, want[1] as f32, want[2] as f32, 0.0]);
        let got = chroma8(image.hdr_at(480, 270));
        let gap = (0..3).map(|c| (got[c] - want[c]).abs()).fold(0.0, f64::max);
        println!(
            "CA-184 {} M☉ couleur (HDR, avant bloom) : {got:.1?} contre {want:.1?}, écart {gap:.2} niveaux (tolérance 2) ; \
             image finale au centre {:?}",
            star.0,
            image.rgba_at(480, 270)
        );
        assert!(gap <= 2.0);
        let lit = |x: u32, y: u32| image.hdr_at(x, y)[3] > 1.5;
        let width = (0..SIZE[0]).filter(|&x| lit(x, 270)).count() as f64;
        let height = (0..SIZE[1]).filter(|&y| lit(480, y)).count() as f64;
        let expected = ph::apparent_diameter_px(s.radius_m, d, FOV_Y, SIZE[1]);
        println!(
            "CA-184 {} M☉ diamètre : {width} x {height} px, attendu {expected:.2} (tolérance 1 px)",
            star.0
        );
        assert!((width - expected).abs() <= 1.0 && (height - expected).abs() <= 1.0);
        capture(
            [
                "etoile_froide_pres",
                "etoile_solaire_pres",
                "etoile_chaude_pres",
            ][i],
            SIZE,
            &image.rgba,
        );
    }
}

#[test]
fn ca184_the_flux_is_continuous_across_the_2_px_junction() {
    let mut h = Harness::new(SIZE, None);
    for (i, star) in STARS.into_iter().enumerate() {
        // Trois positions sous le pixel : le pire cas de la discrétisation d'un disque de 2 px.
        let mut worst = 0.0_f64;
        for offset_px in [0.0, 0.25, 0.5] {
            let s = star_body(20, DVec3::ZERO, star);
            let mut flux = [0.0_f64; 2];
            for (k, px) in [2.001, 1.999].into_iter().enumerate() {
                let d = distance_for(s.radius_m, px);
                let shift = offset_px * 2.0 * (FOV_Y * 0.5).tan() / f64::from(SIZE[1]) * d;
                let cam = view(DVec3::new(shift, shift, d), DVec3::new(shift, shift, 0.0));
                let image = render(&mut h, cam, &[light_of(&s)], std::slice::from_ref(&s));
                flux[k] = image.integrated_illuminance_lux(FOV_Y);
                let expected = s.emission.expect("émission").luminance_cd_m2
                    * ph::disc_solid_angle(s.radius_m, d);
                assert!((flux[k] / expected - 1.0).abs() < 0.1, "{} {px}", star.0);
                if offset_px == 0.0 {
                    let (size, crop) = crop_zoom(&image, 12, 16);
                    let side = ["disque", "point"][k];
                    capture(&format!("raccord_{}_{side}", i + 1), size, &crop);
                }
            }
            worst = worst.max((flux[1] / flux[0] - 1.0).abs());
        }
        println!(
            "CA-184 {} M☉ raccord à 2 px : écart de flux point / disque {:.1} % au pire (tolérance 10 %)",
            star.0,
            worst * 100.0
        );
        assert!(worst <= 0.1);
    }
}

#[test]
fn ca185_a_planet_at_0_05_au_is_readable_with_automatic_exposure() {
    let mut h = Harness::new(SIZE, None);
    let at = DVec3::X * 0.05 * ph::AU_M;
    for (name, class, albedo, star) in [
        ("1 M☉, roche 0,25", TintClass::Rock, 0.25, STARS[1]),
        ("1 M☉, glace 0,72", TintClass::Ice, 0.72, STARS[1]),
        ("5 M☉, roche 0,25", TintClass::Rock, 0.25, STARS[2]),
        ("0,3 M☉, roche 0,25", TintClass::Rock, 0.25, STARS[0]),
    ] {
        let p = planet(1, DVec3::ZERO, EARTH_R, class, albedo);
        // Caméra côté étoile, décalée de 30° : face éclairée.
        let eye = DVec3::new(0.866, 0.0, 0.5) * 3.0 * EARTH_R;
        let image = render(
            &mut h,
            view(eye, DVec3::ZERO),
            &[light(11, at, star)],
            std::slice::from_ref(&p),
        );
        let (mut disc, mut saturated, mut sum) = (0_u32, 0_u32, 0_u64);
        for y in 0..SIZE[1] {
            for x in 0..SIZE[0] {
                // Surface : alpha non nul (-1 quand elle dépasse 2^18 cd/m²).
                if image.hdr_at(x, y)[3] != 0.0 {
                    let c = image.rgba_at(x, y);
                    disc += 1;
                    saturated += u32::from(c[0].max(c[1]).max(c[2]) >= 254);
                    sum += u64::from(c[1]);
                }
            }
        }
        let share = f64::from(saturated) / f64::from(disc);
        println!(
            "CA-185 {name} : {:.3} % du disque saturé (tolérance 1 %), vert moyen {}/255, centre {:?}",
            share * 100.0,
            sum / u64::from(disc),
            image.rgba_at(480, 270)
        );
        assert!(disc > 10_000 && share < 0.01);
        assert!(sum / u64::from(disc) > 40, "lisible, pas noire");
        if name.starts_with("1 M☉, roche") {
            capture("planete_0_05_au", SIZE, &image.rgba);
        }
    }
}

#[test]
fn ca186_the_mean_reflectance_of_a_created_planet_is_its_bond_albedo() {
    let mut h = Harness::new(SIZE, None);
    let sun = LightSource::sun(pos(DVec3::Z * ph::AU_M));
    for (name, class, albedo, radius) in [
        (
            "planète « Earth » (roche)",
            TintClass::Rock,
            0.25_f32,
            EARTH_R,
        ),
        ("planète « Saturn » (gaz)", TintClass::Gas, 0.503, 5.8232e7),
        ("glace", TintClass::Ice, 0.72, EARTH_R),
    ] {
        let p = planet(1, DVec3::ZERO, radius, class, albedo);
        let cam = view(DVec3::Z * 3.0 * radius, DVec3::ZERO);
        let image = render(&mut h, cam, &[sun], std::slice::from_ref(&p));
        let c = image.hdr_at(480, 270);
        let n = normal_at(&cam, 480, 270, radius).expect("centre");
        let e = sun.illuminance_lux(ph::AU_M) * n.z * ph::HDR_PRE_EXPOSURE / std::f64::consts::PI;
        let got = f64::from(0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]) / e;
        println!(
            "CA-186 {name} : réflectance moyenne {got:.5}, albédo de Bond {albedo} (tolérance 1e-3), couleur {c:?}"
        );
        assert!((got - f64::from(albedo)).abs() < 1e-3);
        assert_eq!(c[3], 1.0, "surface, pas émetteur");
    }
    // Vue des deux planètes créées, éclairées de côté.
    let bodies = [
        planet(
            1,
            DVec3::new(-6.0 * EARTH_R, 0.0, 0.0),
            EARTH_R,
            TintClass::Rock,
            0.25,
        ),
        planet(
            2,
            DVec3::new(9.0 * EARTH_R, 0.0, 0.0),
            5.8232e7,
            TintClass::Gas,
            0.503,
        ),
    ];
    let side = LightSource::sun(pos(DVec3::new(0.6, 0.3, 0.74) * ph::AU_M));
    let cam = view(DVec3::Z * 24.0 * EARTH_R, DVec3::ZERO);
    let image = render(&mut h, cam, &[side], &bodies);
    capture("planetes_creees_earth_saturn", SIZE, &image.rgba);
}

/// Luminance stockée attendue d'une sphère teintée au point de normale `n`, canal par canal, sources en Lambert simple.
fn expected_surface(tint: [f32; 3], at: UniversePos, lights: &[LightSource], n: DVec3) -> [f64; 3] {
    [0, 1, 2].map(|c| {
        lights
            .iter()
            .map(|l| {
                let to = UniversePos::delta_m(at, l.position);
                f64::from(tint[c])
                    * l.illuminance_lux(to.length())
                    * f64::from(l.rgb[c])
                    * to.normalize().dot(n).max(0.0)
                    * ph::HDR_PRE_EXPOSURE
                    / std::f64::consts::PI
            })
            .sum()
    })
}

fn worst_channel(pixel: [f32; 4], expected: [f64; 3]) -> f64 {
    (0..3)
        .map(|c| (f64::from(pixel[c]) / expected[c] - 1.0).abs())
        .fold(0.0, f64::max)
}

/// Pixel de la vue `cam` où se projette le point `p` (monde).
fn pixel_of(cam: &CameraView, p: DVec3) -> (u32, u32) {
    let eye = UniversePos::delta_m(UniversePos::ORIGIN, cam.position);
    let v = cam.orientation.conjugate() * (p - eye);
    let tan_y = (FOV_Y * 0.5).tan();
    let tan_x = tan_y * f64::from(SIZE[0]) / f64::from(SIZE[1]);
    let x = (v.x / -v.z / tan_x + 1.0) * 0.5 * f64::from(SIZE[0]);
    let y = (1.0 - v.y / -v.z / tan_y) * 0.5 * f64::from(SIZE[1]);
    (x as u32, y as u32)
}

/// Étoile à `distance_au` dans la direction `dir`.
fn star_at(key: u64, dir: DVec3, distance_au: f64, star: (f64, f64, f64)) -> LightSource {
    light(key, dir.normalize() * distance_au * ph::AU_M, star)
}

#[test]
fn ca182_each_dominant_star_gives_its_own_radius_to_the_shadow_plan_of_the_product() {
    // Dominante de la planète à l'origine : la 5 M☉, placée en SECOND ; celle d'une planète près de la 0,3 M☉ : cette
    // dernière. Rayons très différents (0,26 et 3,45 R☉).
    let cool = star_at(11, DVec3::new(-1.0, 0.0, 0.0), 0.2, STARS[0]);
    let hot = star_at(12, DVec3::new(1.0, 0.0, 0.0), 1.0, STARS[2]);
    let lights = [cool, hot];
    let near_cool = DVec3::new(-0.199, 0.0, 0.0) * ph::AU_M;
    let bodies = [
        planet(1, DVec3::ZERO, EARTH_R, TintClass::Rock, 0.25),
        planet(2, near_cool, EARTH_R, TintClass::Rock, 0.25),
    ];
    let frame = RenderFrame {
        camera: view(DVec3::Z * 3.0 * EARTH_R, DVec3::ZERO),
        lights: &lights,
        bodies: &bodies,
        points: &[],
        markers: &[],
        radius_scale: 1.0,
        t_tdb_s: 0.0,
        light_time: None,
    };
    let sources = ShadowSources { frame: &frame };
    let mut plans = ShadowPlans::default();
    for (receiver, expected) in [(0, hot), (1, cool)] {
        let i = pandora_render::light::dominant(&lights, bodies[receiver].position).expect("dom.");
        let (set, _) =
            plans
                .plan_for(&sources, &lights[i])
                .set_for(&sources, receiver, DQuat::IDENTITY, None);
        println!(
            "CA-182 récepteur {receiver} : rayon de la source du plan {:.6e} m, attendu {:.6e} (tolérance 1e-6)",
            set.sun[3], expected.radius_m
        );
        assert!((f64::from(set.sun[3]) / expected.radius_m - 1.0).abs() < 1e-6);
    }
    assert_eq!(plans.source_keys().collect::<Vec<_>>(), vec![12, 11]);
}

#[test]
fn ca182_the_drawn_shadow_is_the_one_of_the_dominant_star_listed_second() {
    let mut h = Harness::new(SIZE, None);
    let (to_dom, to_sec) = (DVec3::new(0.6, 0.0, 0.8), DVec3::new(-0.2, 0.0, 0.98));
    let secondary = star_at(11, to_sec, 0.05, STARS[0]);
    let dominant = star_at(12, to_dom, 3.0, STARS[2]);
    let lights = [secondary, dominant];
    let p = planet(1, DVec3::ZERO, EARTH_R, TintClass::Rock, 0.25);
    let tint = p.tint.expect("teinte").reflectance();
    let moon = planet(2, to_dom * 3.0e7, 1.7e6, TintClass::Rock, 0.25);
    let cam = view(DVec3::Z * 3.0 * EARTH_R, DVec3::ZERO);
    let (x, y) = pixel_of(&cam, to_dom * EARTH_R);
    let n = normal_at(&cam, x, y, EARTH_R).expect("sur le disque");
    let shadowed = render(&mut h, cam, &lights, &[p.clone(), moon]).hdr_at(x, y);
    let lit = render(&mut h, cam, &lights, std::slice::from_ref(&p)).hdr_at(x, y);
    let only_secondary = expected_surface(tint, p.position, &[secondary], n);
    let both = expected_surface(tint, p.position, &lights, n);
    let (a, b) = (
        worst_channel(shadowed, only_secondary),
        worst_channel(lit, both),
    );
    println!(
        "CA-182 ombre dessinée : sous la lune {shadowed:?} contre secondaire seule {only_secondary:?} (écart {a:.2e}) ; \
         sans lune {lit:?} contre les deux (écart {b:.2e}) ; tolérance 1e-2"
    );
    assert!(both[1] > 3.0 * only_secondary[1], "la dominante compte");
    assert!(a <= 0.01 && b <= 0.01);
}

#[test]
fn ca182_five_stars_add_up_in_one_hdr_pixel() {
    let mut h = Harness::new(SIZE, None);
    // Éclairements visés, en unités du Soleil à 1 au ; la dominante est en second dans la liste. La 4e et la 5e (fondues)
    // sont dans la même direction : la fusion est alors exacte.
    let place = |key, dir: DVec3, star: (f64, f64, f64), share: f64| {
        let at_1au = star_at(key, dir, 1.0, star).illuminance_lux(ph::AU_M);
        let sun = LightSource::sun(UniversePos::ORIGIN).illuminance_lux(ph::AU_M);
        star_at(key, dir, (at_1au / (share * sun)).sqrt(), star)
    };
    let merged = DVec3::new(0.0, -0.5, 0.87);
    let lights = [
        place(21, DVec3::new(-0.6, 0.0, 0.8), STARS[0], 0.5),
        place(22, DVec3::new(0.6, 0.0, 0.8), STARS[2], 1.0),
        place(23, DVec3::new(0.0, 0.6, 0.8), STARS[1], 0.4),
        place(24, merged, STARS[0], 0.2),
        place(25, merged, STARS[2], 0.15),
    ];
    let p = planet(1, DVec3::ZERO, EARTH_R, TintClass::Rock, 0.25);
    let tint = p.tint.expect("teinte").reflectance();
    let cam = view(DVec3::Z * 3.0 * EARTH_R, DVec3::ZERO);
    let pixel = render(&mut h, cam, &lights, std::slice::from_ref(&p)).hdr_at(480, 270);
    let n = normal_at(&cam, 480, 270, EARTH_R).expect("centre");
    let expected = expected_surface(tint, p.position, &lights, n);
    let gap = worst_channel(pixel, expected);
    let without_fifth = expected_surface(tint, p.position, &lights[..4], n);
    println!(
        "CA-182 cinq étoiles, pixel HDR {pixel:?} contre {expected:?} : écart {gap:.2e} (tolérance 1e-2) ; sans la \
         cinquième il serait de {:.2e}",
        worst_channel(pixel, without_fifth)
    );
    assert!(gap <= 0.01);
    assert!(
        worst_channel(pixel, without_fifth) > 0.03,
        "la cinquième compte"
    );
}

#[test]
fn ca182_rings_take_their_light_and_their_shadows_from_the_dominant_star() {
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    if !assets.join("textures/saturn_rings.ktx2").exists() {
        assert!(
            std::env::var_os("PANDORA_REQUIRE_TEXTURES").is_none(),
            "textures"
        );
        eprintln!("assets/textures/*.ktx2 absent (D48) : test ignoré");
        return;
    }
    let mut h = Harness::new(SIZE, Some(&assets));
    const SATURN_R: f64 = 6.0268e7;
    let saturn = body(1, DVec3::ZERO, SATURN_R, "saturn");
    let bodies = std::slice::from_ref(&saturn);
    let to_star = DVec3::new(0.8, 0.45, 0.4).normalize();
    // Première de la liste, négligeable, d'une autre direction et d'un autre rayon : elle ne doit rien décider.
    let weak = star_at(5, DVec3::new(-0.6, 0.7, -0.4), 1.0e4, STARS[0]);
    let strong = star_at(12, to_star, 9.5, STARS[2]);
    let cam = view(DVec3::new(0.0, 1.8e8, 3.2e8), DVec3::ZERO);
    let alone = render(&mut h, cam, &[strong], bodies);
    let both = render(&mut h, cam, &[weak, strong], bodies);
    let mut worst = 0.0_f64;
    for (a, b) in alone.hdr.iter().zip(&both.hdr) {
        for c in 0..3 {
            if a[c] > 1.0e-6 {
                worst = worst.max((f64::from(b[c]) / f64::from(a[c]) - 1.0).abs());
            } else {
                assert!(b[c] <= 2.0e-6, "pixel noir éclairé : {a:?} {b:?}");
            }
        }
    }
    println!(
        "CA-182 anneaux, dominante seule ou en second : pire écart relatif {worst:.2e} (tolérance 1e-3)"
    );
    assert!(worst <= 1e-3);
    // Ombres : l'ombre des anneaux sur le globe et celle du globe sur les anneaux existent sous la dominante.
    h.graph.settings().set_shadows_enabled(false);
    let flat = render(&mut h, cam, &[weak, strong], bodies);
    h.graph.settings().set_shadows_enabled(true);
    let darkened = |on_globe: bool| {
        (0..SIZE[1])
            .flat_map(|y| (0..SIZE[0]).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                let globe = normal_at(&cam, x, y, SATURN_R).is_some();
                globe == on_globe && both.hdr_at(x, y)[1] < 0.7 * flat.hdr_at(x, y)[1]
            })
            .count()
    };
    let (globe, rings) = (darkened(true), darkened(false));
    println!(
        "CA-182 ombres sous la dominante : {globe} px assombris sur le globe, {rings} sur les anneaux (> 100)"
    );
    assert!(globe > 100 && rings > 100);
    // Éclairement et couleur : le même point des anneaux, face au Soleil de référence placé au même endroit.
    let sun = LightSource::sun(strong.position);
    let reference = render(&mut h, cam, &[sun], bodies);
    let (x, y) = pixel_of(&cam, DVec3::new(0.7, 0.0, 0.7).normalize() * 1.05e8);
    assert!(
        normal_at(&cam, x, y, SATURN_R).is_none(),
        "anneaux, pas le globe"
    );
    let distance = 9.5 * ph::AU_M;
    let ratio = strong.illuminance_lux(distance) / sun.illuminance_lux(distance);
    let (got, base) = (both.hdr_at(x, y), reference.hdr_at(x, y));
    let gap = worst_channel(
        got,
        [0, 1, 2].map(|c| f64::from(base[c]) * ratio * f64::from(strong.rgb[c])),
    );
    println!(
        "CA-182 anneaux : pixel {got:?}, Soleil au même endroit {base:?}, rapport E {ratio:.4e} : écart {gap:.2e} (tolérance 1e-2)"
    );
    assert!(base[1] > 0.0 && gap <= 0.01);
    capture("saturne_deux_etoiles", SIZE, &both.rgba);
}

#[test]
fn without_any_star_every_surface_is_black() {
    let mut h = Harness::new(SIZE, None);
    let bodies = [
        planet(1, DVec3::ZERO, EARTH_R, TintClass::Rock, 0.25),
        body(2, DVec3::new(2.5 * EARTH_R, 0.0, 0.0), EARTH_R, "earth"),
    ];
    let cam = view(DVec3::Z * 6.0 * EARTH_R, DVec3::ZERO);
    let image = render(&mut h, cam, &[], &bodies);
    let peak = image
        .hdr
        .iter()
        .flat_map(|p| [p[0], p[1], p[2]])
        .fold(0.0_f32, f32::max);
    println!("sans aucune étoile : valeur HDR maximale {peak:e} (attendu 0)");
    assert!(peak == 0.0);
}

#[test]
fn ca185_the_exposure_has_no_jump_when_a_planet_gets_closer_to_its_star() {
    let mut h = Harness::new(SIZE, None);
    let p = planet(1, DVec3::ZERO, EARTH_R, TintClass::Ice, 0.72);
    let cam = view(DVec3::Z * 1.3 * EARTH_R, DVec3::ZERO);
    let sun_lux = LightSource::sun(UniversePos::ORIGIN).illuminance_lux(ph::AU_M);
    let mut levels = Vec::new();
    // Luminance au point sous-stellaire de 2^15 à 2^22 cd/m², par quarts de diaphragme.
    for step in 0..=28 {
        let luminance = 2f64.powf(15.0 + 0.25 * f64::from(step));
        let distance = ph::AU_M * (0.72 * sun_lux / (std::f64::consts::PI * luminance)).sqrt();
        let sun = LightSource::sun(pos(DVec3::Z * distance));
        let image = render(&mut h, cam, &[sun], std::slice::from_ref(&p));
        levels.push(image.rgba_at(480, 270)[1]);
    }
    let jump = levels
        .windows(2)
        .map(|w| w[0].abs_diff(w[1]))
        .max()
        .expect("balayage");
    println!(
        "CA-185 balayage de 2^15 à 2^22 cd/m², vert au centre {levels:?} : saut maximal {jump} niveaux par quart de \
         diaphragme (tolérance 25)"
    );
    assert!(jump <= 25);
}
