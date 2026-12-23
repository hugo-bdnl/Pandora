//! Lot 3e d'E1.2 (CA-136, volet écran) : la géométrie du libellé « non cartographié » contre un lancer de rayons indépendant
//! (pixel par pixel, sphère ou ellipsoïde analytique, masque défini par une calotte ou un anneau dans le repère du corps), avec
//! une orientation quelconque, un corps en partie masqué par un autre, un corps qui déborde de l'écran, le mode agrandi (une lune
//! dans sa planète agrandie), la nuit ; l'ancre est TOUJOURS sur une zone non cartographiée, éclairée et visible (anneau, 13
//! cartes livrées vues sous des latitudes et longitudes régulières) ; le seuil de 2 % et son hystérésis ; le sens est / ouest ;
//! les corps à carte complète ; la table suit l'image ; la source lue dans `assets/LICENSES.md` ; les parts et le coût CPU.

#![allow(clippy::disallowed_methods)] // crate hôte hors chemin déterministe (clippy.toml) : trigonométrie du lancer de rayons

use std::path::Path;
use std::time::Instant;

use pandora_app::unmapped::{
    HIDE_FRACTION, MapTable, SHOW_FRACTION, ScreenView, UnmappedTracker, Zone, is_shown,
    largest_unmapped_zone, source_of,
};
use pandora_coords::glam::{DQuat, DVec3};
use pandora_coords::{CameraView, UniversePos};
use pandora_render::planet::body_textures::{CoverageMask, MOON_TEXTURES, load_coverage};
use pandora_render::{BodyDraw, MaterialKey};

const VIEWPORT: [u32; 2] = [1920, 1080];
const FOV_Y: f64 = std::f64::consts::FRAC_PI_3 * 0.6;
const RADIUS_M: f64 = 1.188e6;
const COLS: u32 = 128;
const ROWS: u32 = 64;
/// Distance du Soleil fictif : assez grande pour que ses rayons soient parallèles.
const SUN_M: f64 = 1.0e12;

fn pos(v: DVec3) -> UniversePos {
    UniversePos::try_from_meters(v).expect("finie")
}

fn body(key: u64, material: &str, center: DVec3, radius_m: f64, q: DQuat) -> BodyDraw {
    BodyDraw {
        key,
        position: pos(center),
        radius_m,
        orientation: q,
        material: MaterialKey(material.to_owned()),
        shape: None,
        emission: None,
        tint: None,
    }
}

/// Direction du centre de la cellule (`col`, `row`) dans le repère du corps : convention de `sphere.wgsl` (u = 0,5 + lon / 2 pi,
/// lon = atan2(-z, x), v = 0,5 - lat / pi).
fn cell_dir(col: u32, row: u32, cols: u32, rows: u32) -> DVec3 {
    let lon = ((f64::from(col) + 0.5) / f64::from(cols) - 0.5) * std::f64::consts::TAU;
    let lat = (0.5 - (f64::from(row) + 0.5) / f64::from(rows)) * std::f64::consts::PI;
    DVec3::new(lat.cos() * lon.cos(), lat.sin(), -lat.cos() * lon.sin())
}

/// Masque dont les cellules non cartographiées sont celles où `unmapped(direction)` est vrai.
fn mask_where(unmapped: impl Fn(DVec3) -> bool) -> CoverageMask {
    let mapped = (0..ROWS)
        .flat_map(|r| (0..COLS).map(move |c| (c, r)))
        .map(|(c, r)| !unmapped(cell_dir(c, r, COLS, ROWS)))
        .collect();
    CoverageMask::new(COLS, ROWS, mapped).expect("masque")
}

/// Calotte de demi-angle `half_angle_rad` autour de `axis`.
fn cap_mask(axis: DVec3, half_angle_rad: f64) -> CoverageMask {
    mask_where(|d| d.dot(axis) > half_angle_rad.cos())
}

/// Anneau non cartographié autour de +Z, entre 35 et 65 degrés.
fn ring_mask() -> CoverageMask {
    mask_where(|d| d.z <= 35.0_f64.to_radians().cos() && d.z >= 65.0_f64.to_radians().cos())
}

fn camera_at(from: DVec3, target: DVec3) -> CameraView {
    CameraView::looking_along(pos(from), target - from, DVec3::Y, FOV_Y)
}

/// Soleil dans la direction de la caméra vue du centre du corps : tout ce qui est visible est éclairé.
fn sun_behind_camera(camera: &CameraView, center: DVec3) -> UniversePos {
    let to_camera = UniversePos::delta_m(pos(center), camera.position).normalize();
    pos(center + to_camera * SUN_M)
}

fn screen_view(camera: &CameraView, sun: UniversePos, scale: f64) -> ScreenView<'_> {
    ScreenView {
        camera,
        viewport_px: VIEWPORT,
        scale,
        sun: Some(sun),
    }
}

/// Zone d'un corps isolé, caméra éclairant tout le visible.
fn zone_alone(camera: &CameraView, b: &BodyDraw, mask: &CoverageMask) -> Option<Zone> {
    let sun = sun_behind_camera(camera, UniversePos::delta_m(pos(DVec3::ZERO), b.position));
    largest_unmapped_zone(
        &screen_view(camera, sun, 1.0),
        b,
        std::slice::from_ref(b),
        mask,
        None,
    )
}

/// Résultat du lancer de rayons : part des pixels du disque non cartographiés et leur centre écran.
struct Reference {
    fraction: f64,
    px: [f64; 2],
}

/// Rayon (non normalisé) du pixel (`px`, `py`) en repère monde.
fn pixel_ray(camera: &CameraView, px: f64, py: f64) -> DVec3 {
    let (w, h) = (f64::from(VIEWPORT[0]), f64::from(VIEWPORT[1]));
    let tan_y = (FOV_Y * 0.5).tan();
    let x = (2.0 * px / w - 1.0) * tan_y * w / h;
    let y = (1.0 - 2.0 * py / h) * tan_y;
    camera.orientation * DVec3::new(x, y, -1.0)
}

/// Entrée du rayon `t dir` (depuis la caméra) dans la sphère `b` (rayon `radius_m`).
fn sphere_entry(camera: &CameraView, b: &BodyDraw, radius_m: f64, dir: DVec3) -> Option<f64> {
    let rel = UniversePos::delta_m(camera.position, b.position);
    let a2 = dir.dot(dir);
    let along = dir.dot(rel);
    let disc = along * along - a2 * (rel.length_squared() - radius_m * radius_m);
    let t = (along - disc.max(0.0).sqrt()) / a2;
    (disc >= 0.0 && t > 0.0).then_some(t)
}

/// Pixel par pixel (pas de 2) : le rayon touche `target` avant `blocker` ; le point touché, ramené dans le repère du corps par
/// l'orientation inverse, est dans la calotte ou non.
fn raycast(
    camera: &CameraView,
    target: &BodyDraw,
    blocker: Option<&BodyDraw>,
    axis: DVec3,
    half_angle_rad: f64,
) -> Reference {
    raycast_shaped(camera, target, 1.0, blocker, axis, half_angle_rad)
}

/// Comme `raycast`, la cible étant l'ellipsoïde de demi-axe équatorial `radius_m` et de rapport polaire `ratio` (pôle = +Y du
/// repère du corps) : le point touché donne la direction PLANÉTOCENTRIQUE `p / |p|` qui indexe la carte.
fn raycast_shaped(
    camera: &CameraView,
    target: &BodyDraw,
    ratio: f64,
    blocker: Option<&BodyDraw>,
    axis: DVec3,
    half_angle_rad: f64,
) -> Reference {
    let hit_target = |dir: DVec3| -> Option<(f64, DVec3)> {
        let rel = UniversePos::delta_m(camera.position, target.position);
        let inv = target.orientation.conjugate();
        let squash = |v: DVec3| DVec3::new(v.x, v.y / ratio, v.z);
        let (o, d) = (squash(inv * -rel), squash(inv * dir));
        let (a2, b, c) = (
            d.dot(d),
            o.dot(d),
            o.dot(o) - target.radius_m * target.radius_m,
        );
        let disc = b * b - a2 * c;
        (disc >= 0.0)
            .then(|| {
                let t = (-b - disc.sqrt()) / a2;
                (t, inv * -rel + t * (inv * dir))
            })
            .filter(|(t, _)| *t > 0.0)
    };
    let (mut disc, mut unmapped) = (0.0, 0.0);
    let (mut sx, mut sy) = (0.0, 0.0);
    for py in (0..VIEWPORT[1]).step_by(2) {
        for px in (0..VIEWPORT[0]).step_by(2) {
            let (fx, fy) = (f64::from(px) + 0.5, f64::from(py) + 0.5);
            let dir = pixel_ray(camera, fx, fy);
            let Some((t, p)) = hit_target(dir) else {
                continue;
            };
            // Le disque entier compte au dénominateur, occulté ou non.
            disc += 1.0;
            let hidden = blocker
                .is_some_and(|b| sphere_entry(camera, b, b.radius_m, dir).is_some_and(|tb| tb < t));
            if !hidden && p.normalize().dot(axis) > half_angle_rad.cos() {
                unmapped += 1.0;
                sx += fx;
                sy += fy;
            }
        }
    }
    Reference {
        fraction: unmapped / disc,
        px: [sx / unmapped.max(1.0), sy / unmapped.max(1.0)],
    }
}

/// Le point sous `px` est-il visible (touche `b` en premier), éclairé (normale . `sun_dir` > 0) et non cartographié ? Sphère
/// seulement ; `others` : corps pouvant le cacher.
fn under_is_unmapped_lit_visible(
    camera: &CameraView,
    b: &BodyDraw,
    others: &[BodyDraw],
    mask: &CoverageMask,
    sun_dir_world: DVec3,
    px: [f32; 2],
) -> Result<(), String> {
    let dir = pixel_ray(camera, f64::from(px[0]), f64::from(px[1]));
    let t = sphere_entry(camera, b, b.radius_m, dir).ok_or("l'ancre est hors du disque")?;
    if others
        .iter()
        .any(|o| sphere_entry(camera, o, o.radius_m, dir).is_some_and(|to| to < t))
    {
        return Err("l'ancre est sous un autre corps".into());
    }
    let rel = UniversePos::delta_m(camera.position, b.position);
    let n_world = (dir * t - rel).normalize();
    if n_world.dot(sun_dir_world) <= 0.0 {
        return Err("l'ancre est sur la face nuit".into());
    }
    let p = b.orientation.conjugate() * n_world;
    let lon = (-p.z).atan2(p.x);
    let lat = p.y.asin();
    let col = (((0.5 + lon / std::f64::consts::TAU) * f64::from(mask.width())) as u32)
        .min(mask.width() - 1);
    let row = (((0.5 - lat / std::f64::consts::PI) * f64::from(mask.height())) as u32)
        .min(mask.height() - 1);
    if mask.is_mapped(col, row) {
        return Err(format!(
            "l'ancre est sur du terrain cartographié ({col}, {row})"
        ));
    }
    let on_screen =
        (0.0..VIEWPORT[0] as f32).contains(&px[0]) && (0.0..VIEWPORT[1] as f32).contains(&px[1]);
    on_screen
        .then_some(())
        .ok_or_else(|| "l'ancre est hors de la fenêtre".into())
}

/// Suite pseudo-aléatoire reproductible dans [0 ; 1[.
fn lcg(state: &mut u64) -> f64 {
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    (*state >> 11) as f64 / (1u64 << 53) as f64
}

fn random_unit(seed: &mut u64) -> DVec3 {
    let z = 2.0 * lcg(seed) - 1.0;
    let t = std::f64::consts::TAU * lcg(seed);
    let r = (1.0 - z * z).sqrt();
    DVec3::new(r * t.cos(), r * t.sin(), z)
}

fn random_rotation(seed: &mut u64) -> DQuat {
    DQuat::from_axis_angle(random_unit(seed), std::f64::consts::TAU * lcg(seed))
}

fn dist(a: [f32; 2], b: [f64; 2]) -> f64 {
    ((f64::from(a[0]) - b[0]).powi(2) + (f64::from(a[1]) - b[1]).powi(2)).sqrt()
}

#[test]
fn e12_3e_anchor_and_share_match_a_pixel_raycast_for_any_orientation() {
    let mut seed = 42;
    let half = 35.0_f64.to_radians();
    let camera = camera_at(DVec3::new(0.0, 0.0, 4.0 * RADIUS_M), DVec3::ZERO);
    let (mut worst_px, mut worst_fraction, mut checked) = (0.0_f64, 0.0_f64, 0);
    for _ in 0..24 {
        let q = random_rotation(&mut seed);
        // Calotte dans le repère du corps ; sa direction monde est `q * axis`.
        let axis = random_unit(&mut seed);
        let mask = cap_mask(axis, half);
        let b = body(1, "pluto", DVec3::ZERO, RADIUS_M, q);
        let reference = raycast(&camera, &b, None, axis, half);
        let zone = zone_alone(&camera, &b, &mask);
        if reference.fraction < 0.03 {
            // Calotte à peine visible : seul l'accord sur « petite » est exigé.
            assert!(zone.is_none_or(|z| z.fraction < 0.06), "{zone:?}");
            continue;
        }
        let zone = zone.expect("zone visible");
        let d_px = dist(zone.px, reference.px);
        worst_px = worst_px.max(d_px);
        worst_fraction = worst_fraction.max((zone.fraction - reference.fraction).abs());
        assert!(
            d_px < 14.0,
            "ancre à {d_px} px de la référence : {zone:?} {:?}",
            reference.px
        );
        assert!(
            (zone.fraction - reference.fraction).abs() < 0.02,
            "part {} contre {}",
            zone.fraction,
            reference.fraction
        );
        checked += 1;
    }
    eprintln!(
        "{checked} orientations, pire écart d'ancre {worst_px:.2} px, de part {worst_fraction:.4}"
    );
    assert!(
        checked >= 8,
        "trop peu d'orientations avec une zone visible"
    );
}

#[test]
fn e12_3e_a_second_body_in_front_hides_its_part_of_the_zone() {
    let half = 50.0_f64.to_radians();
    let axis = DVec3::Z;
    let mask = cap_mask(axis, half);
    let camera = camera_at(DVec3::new(0.0, 0.0, 6.0 * RADIUS_M), DVec3::ZERO);
    let target = body(1, "pluto", DVec3::ZERO, RADIUS_M, DQuat::IDENTITY);
    // Un corps plus petit, plus proche, qui couvre la moitié droite de la zone.
    let blocker = body(
        2,
        "other",
        DVec3::new(0.45 * RADIUS_M, 0.0, 3.0 * RADIUS_M),
        0.5 * RADIUS_M,
        DQuat::IDENTITY,
    );
    let sun = sun_behind_camera(&camera, DVec3::ZERO);
    let view = screen_view(&camera, sun, 1.0);
    let all = [target.clone(), blocker.clone()];
    let free = largest_unmapped_zone(&view, &target, std::slice::from_ref(&target), &mask, None)
        .expect("libre");
    let hidden =
        largest_unmapped_zone(&view, &target, &all, &mask, None).expect("partiellement cachée");
    let reference = raycast(&camera, &target, Some(&blocker), axis, half);
    assert!(hidden.fraction < 0.9 * free.fraction, "{hidden:?} {free:?}");
    assert!(
        (hidden.fraction - reference.fraction).abs() < 0.02,
        "{} contre {}",
        hidden.fraction,
        reference.fraction
    );
    let d_px = dist(hidden.px, reference.px);
    assert!(d_px < 14.0, "{d_px} px : {hidden:?} {:?}", reference.px);
}

#[test]
fn e12_3e_east_of_the_map_is_on_the_right_of_the_disc_seen_from_longitude_zero() {
    // Moitié est de la carte (u >= 0,5) non cartographiée ; caméra sur +X (longitude 0), haut = +Y : l'est (-Z) est à droite.
    let mapped = (0..ROWS)
        .flat_map(|_| (0..COLS).map(|c| c < COLS / 2))
        .collect();
    let mask = CoverageMask::new(COLS, ROWS, mapped).unwrap();
    let camera = camera_at(DVec3::new(4.0 * RADIUS_M, 0.0, 0.0), DVec3::ZERO);
    let b = body(1, "pluto", DVec3::ZERO, RADIUS_M, DQuat::IDENTITY);
    let zone = zone_alone(&camera, &b, &mask).unwrap();
    assert!(zone.px[0] > 960.0 + 100.0, "{zone:?}");
    assert!((zone.px[1] - 540.0).abs() < 20.0, "{zone:?}");
}

#[test]
fn e12_3e_a_body_under_forty_pixels_is_not_examined() {
    let mask = cap_mask(DVec3::Z, 60.0_f64.to_radians());
    let camera = camera_at(DVec3::new(0.0, 0.0, 400.0 * RADIUS_M), DVec3::ZERO);
    let b = body(1, "pluto", DVec3::ZERO, RADIUS_M, DQuat::IDENTITY);
    assert!(zone_alone(&camera, &b, &mask).is_none());
}

#[test]
fn e12_3e_two_percent_threshold_with_hysteresis_on_the_share() {
    assert!(!is_shown(false, 0.0199));
    assert!(is_shown(false, 0.02));
    assert!(is_shown(true, 0.0161));
    assert!(!is_shown(true, 0.0159));
    // Une part qui oscille de 1,8 % à 2,2 % autour du seuil ne bascule qu'une fois.
    let mut shown = false;
    let mut flips = 0;
    for i in 0..60 {
        let fraction = if i % 2 == 0 { 0.022 } else { 0.018 };
        let next = is_shown(shown, fraction);
        flips += usize::from(next != shown);
        shown = next;
    }
    assert_eq!(flips, 1);
    assert!((SHOW_FRACTION, HIDE_FRACTION) == (0.02, 0.016));
}

#[test]
fn e12_3e_the_tracker_shows_the_label_from_two_percent_and_flips_once_each_way_over_a_sweep() {
    // La calotte part du centre du disque vers l'arrière du corps, puis revient.
    let mask = cap_mask(DVec3::Z, 30.0_f64.to_radians());
    let table = MapTable::from_entries(vec![("pluto".into(), mask.clone(), 0.9, String::new())]);
    let camera = camera_at(DVec3::new(0.0, 0.0, 4.0 * RADIUS_M), DVec3::ZERO);
    let sun = sun_behind_camera(&camera, DVec3::ZERO);
    let view = screen_view(&camera, sun, 1.0);
    let mut tracker = UnmappedTracker::default();
    let angles: Vec<f64> = (0..=700)
        .map(|k| f64::from(k) * 0.2)
        .chain((0..=700).rev().map(|k| f64::from(k) * 0.2))
        .collect();
    let mut states = Vec::new();
    for angle in angles {
        let q = DQuat::from_axis_angle(DVec3::Y, angle.to_radians());
        let b = body(1, "pluto", DVec3::ZERO, RADIUS_M, q);
        let fraction = largest_unmapped_zone(&view, &b, std::slice::from_ref(&b), &mask, None)
            .map_or(0.0, |z| z.fraction);
        let shown = !tracker.update(&view, &[b], &table).is_empty();
        assert!(
            !(fraction >= SHOW_FRACTION && !shown),
            "{angle} deg : {fraction} non affiché"
        );
        assert!(
            !(fraction < HIDE_FRACTION && shown),
            "{angle} deg : {fraction} affiché"
        );
        states.push(shown);
    }
    let flips = states.windows(2).filter(|w| w[0] != w[1]).count();
    assert_eq!(flips, 2, "{states:?}");
    assert!(states[0] && states[states.len() - 1]);
}

#[test]
fn e12_3e_the_chosen_zone_does_not_jump_between_two_nearly_equal_zones() {
    // Deux calottes opposées presque égales, vues presque de face : l'aire de l'une dépasse celle de l'autre d'un rien, puis
    // l'ordre s'inverse à l'image suivante. Sans hystérésis de zone l'ancre sauterait d'un côté à l'autre.
    let half = 30.0_f64.to_radians();
    let (s, c) = 60.0_f64.to_radians().sin_cos();
    let (a, b) = (DVec3::new(s, 0.0, c), DVec3::new(-s, 0.0, c));
    let both = mask_where(|d| d.dot(a) > half.cos() || d.dot(b) > half.cos());
    let table = MapTable::from_entries(vec![("pluto".into(), both, 0.8, String::new())]);
    let camera = camera_at(DVec3::new(0.0, 0.0, 4.0 * RADIUS_M), DVec3::ZERO);
    let view = screen_view(&camera, sun_behind_camera(&camera, DVec3::ZERO), 1.0);
    let mut tracker = UnmappedTracker::default();
    let mut sides = Vec::new();
    for k in 0..40 {
        // Un léger roulis alterne laquelle des deux zones est la plus grande.
        let tilt = if k % 2 == 0 { 0.4_f64 } else { -0.4 };
        let q = DQuat::from_axis_angle(DVec3::Y, tilt.to_radians());
        let b = body(1, "pluto", DVec3::ZERO, RADIUS_M, q);
        let anchors = tracker.update(&view, &[b], &table);
        assert_eq!(anchors.len(), 1, "image {k}");
        sides.push(anchors[0].px[0] > 960.0);
    }
    let flips = sides.windows(2).filter(|w| w[0] != w[1]).count();
    assert_eq!(flips, 0, "l'ancre a sauté d'une zone à l'autre : {sides:?}");
}

// ---- A : l'ancre est dans la zone, et reste stable -----------------------------------------------------------------------

#[test]
fn e12_3e_a_ring_zone_gets_an_anchor_on_the_ring_not_at_its_empty_centre() {
    // Anneau non cartographié autour de l'axe de vue, entre 35 et 65 degrés : son centre de gravité est au centre du disque,
    // cartographié.
    let mask = ring_mask();
    let camera = camera_at(DVec3::new(0.0, 0.0, 4.0 * RADIUS_M), DVec3::ZERO);
    let b = body(1, "pluto", DVec3::ZERO, RADIUS_M, DQuat::IDENTITY);
    let zone = zone_alone(&camera, &b, &mask).expect("anneau visible");
    let sun_dir = DVec3::Z;
    under_is_unmapped_lit_visible(&camera, &b, &[], &mask, sun_dir, zone.px)
        .unwrap_or_else(|e| panic!("{e} : {zone:?}"));
}

#[test]
fn e12_3e_the_anchor_of_a_ring_does_not_circle_it_while_the_body_turns() {
    // Anneau entier dans la fenêtre (à 4 rayons il serait coupé en deux arcs, et passer d'un arc à l'autre serait légitime).
    let mask = ring_mask();
    let table = MapTable::from_entries(vec![("pluto".into(), mask, 0.8, String::new())]);
    let camera = camera_at(DVec3::new(0.0, 0.0, 8.0 * RADIUS_M), DVec3::ZERO);
    let view = screen_view(&camera, sun_behind_camera(&camera, DVec3::ZERO), 1.0);
    let mut tracker = UnmappedTracker::default();
    let mut previous: Option<[f32; 2]> = None;
    let mut worst = 0.0_f64;
    for k in 0..120 {
        // Rotation lente autour de l'axe de vue, un peu incliné : l'anneau reste un anneau qui se déforme à peine.
        let axis = DVec3::new(0.08, 0.05, 1.0).normalize();
        let q = DQuat::from_axis_angle(axis, f64::from(k) * 0.5_f64.to_radians());
        let b = body(1, "pluto", DVec3::ZERO, RADIUS_M, q);
        let anchors = tracker.update(&view, &[b], &table);
        assert_eq!(anchors.len(), 1, "image {k}");
        if let Some(p) = previous {
            let jump = dist(anchors[0].px, [f64::from(p[0]), f64::from(p[1])]);
            if jump > 40.0 {
                eprintln!(
                    "image {k} : saut de {jump:.0} px, {p:?} -> {:?}",
                    anchors[0].px
                );
            }
            worst = worst.max(jump);
        }
        previous = Some(anchors[0].px);
    }
    eprintln!("anneau : plus grand saut d'ancre {worst:.1} px par image");
    assert!(
        worst < 40.0,
        "l'ancre tourne autour de l'anneau : {worst} px"
    );
}

// ---- Les 13 cartes livrées, vues régulières -------------------------------------------------------------------------------

fn repo() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Vues régulières d'un corps : latitudes -80 a 80 par 20, longitudes 0 a 330 par 30, caméra à `distance_radii` rayons ;
/// Soleil à `sun_offset_deg` degrés de la caméra autour de l'axe vertical (0 : éclaire tout le visible).
fn check_regular_views(
    key: &str,
    mask: &CoverageMask,
    distance_radii: f64,
    sun_offset_deg: f64,
) -> (usize, usize) {
    let b = body(1, key, DVec3::ZERO, RADIUS_M, DQuat::IDENTITY);
    let (mut views, mut with_zone) = (0, 0);
    for lat in (-80..=80).step_by(20) {
        for lon in (0..360).step_by(30) {
            let (lat, lon) = (f64::from(lat).to_radians(), f64::from(lon).to_radians());
            let dir = DVec3::new(lat.cos() * lon.cos(), lat.sin(), -lat.cos() * lon.sin());
            let camera = camera_at(dir * distance_radii * RADIUS_M, DVec3::ZERO);
            let sun_dir = DQuat::from_axis_angle(DVec3::Y, sun_offset_deg.to_radians()) * dir;
            let sun = pos(sun_dir * SUN_M);
            let view = screen_view(&camera, sun, 1.0);
            views += 1;
            let Some(zone) = largest_unmapped_zone(&view, &b, std::slice::from_ref(&b), mask, None)
            else {
                continue;
            };
            with_zone += 1;
            under_is_unmapped_lit_visible(&camera, &b, &[], mask, sun_dir, zone.px).unwrap_or_else(
                |e| {
                    panic!(
                        "{key} lat {lat:.2} lon {lon:.2} soleil {sun_offset_deg} : {e} : {zone:?}"
                    )
                },
            );
        }
    }
    (views, with_zone)
}

#[test]
fn e12_3e_the_anchor_is_unmapped_lit_and_visible_on_every_shipped_map_in_every_regular_view() {
    let dir = repo().join("assets/textures");
    let mut total = (0, 0);
    for entry in MOON_TEXTURES.iter().filter(|t| t.partial) {
        let Some(mask) = load_coverage(&dir, entry.key) else {
            assert!(
                std::env::var_os("PANDORA_REQUIRE_TEXTURES").is_none(),
                "{} absente",
                entry.key
            );
            continue;
        };
        // Plein jour, puis Soleil à 70 degrés de la caméra (croissant éclairé : la nuit n'est pas éligible).
        for (distance, sun) in [(3.0, 0.0), (1.4, 0.0), (3.0, 70.0)] {
            let (views, with_zone) = check_regular_views(entry.key, &mask, distance, sun);
            eprintln!(
                "{:9} d = {distance} soleil {sun:3} : {with_zone}/{views} vues avec zone",
                entry.key
            );
            total = (total.0 + views, total.1 + with_zone);
        }
    }
    assert!(total.1 >= 100, "trop peu de vues avec zone : {total:?}");
}

// ---- C : corps qui déborde de l'écran ----------------------------------------------------------------------------------

#[test]
fn e12_3e_a_body_filling_the_whole_screen_still_gets_its_label_in_the_window() {
    // Tout le disque est non cartographié, la caméra est à 1,05 rayon : le disque dépasse largement la fenêtre.
    let mask = mask_where(|_| true);
    let b = body(1, "pluto", DVec3::ZERO, RADIUS_M, DQuat::IDENTITY);
    for distance in [1.05, 1.2, 1.6] {
        let camera = camera_at(DVec3::new(0.0, 0.0, distance * RADIUS_M), DVec3::ZERO);
        let zone = zone_alone(&camera, &b, &mask)
            .unwrap_or_else(|| panic!("d = {distance} : pas de zone"));
        assert!(zone.fraction > 0.99, "d = {distance} : {zone:?}");
        assert!(
            (0.0..1920.0).contains(&zone.px[0]) && (0.0..1080.0).contains(&zone.px[1]),
            "{zone:?}"
        );
    }
    // Zone partielle d'un corps qui déborde : l'ancre est sur du non cartographié visible, dans la fenêtre.
    let mut seed = 3;
    for _ in 0..12 {
        let axis = random_unit(&mut seed);
        let mask = cap_mask(axis, 40.0_f64.to_radians());
        let q = random_rotation(&mut seed);
        let b = body(1, "pluto", DVec3::ZERO, RADIUS_M, q);
        let camera = camera_at(DVec3::new(0.0, 0.0, 1.3 * RADIUS_M), DVec3::ZERO);
        if let Some(zone) = zone_alone(&camera, &b, &mask) {
            // Le masque est défini dans le repère du corps : la calotte est à `q * axis` dans le monde.
            under_is_unmapped_lit_visible(&camera, &b, &[], &mask, DVec3::Z, zone.px)
                .unwrap_or_else(|e| panic!("{e} : {zone:?}"));
        }
    }
}

// ---- B : mode agrandi -------------------------------------------------------------------------------------------------------

#[test]
fn e12_3e_a_moon_inside_its_enlarged_planet_gets_no_label_but_gets_one_in_front_of_it() {
    // Uranus (25 559 km) agrandi 20 fois : 511 000 km. Titania (788,9 km, orbite à 436 000 km) est DANS la planète affichée.
    let mask = mask_where(|_| true);
    let planet = body(1, "uranus", DVec3::ZERO, 2.5559e7, DQuat::IDENTITY);
    let camera = camera_at(DVec3::new(0.0, 0.0, 6.5e8), DVec3::ZERO);
    let sun = sun_behind_camera(&camera, DVec3::ZERO);
    let view = screen_view(&camera, sun, 20.0);
    let inside = body(
        2,
        "titania",
        DVec3::new(0.0, 0.0, 4.36e8),
        7.889e5,
        DQuat::IDENTITY,
    );
    let all = [planet.clone(), inside.clone()];
    assert!(
        largest_unmapped_zone(&view, &inside, &all, &mask, None).is_none(),
        "la lune est cachée par la face avant de sa planète agrandie"
    );
    // Même lune, au-delà de la face avant de la planète affichée : visible.
    let front = body(
        2,
        "titania",
        DVec3::new(0.0, 0.0, 5.9e8),
        7.889e5,
        DQuat::IDENTITY,
    );
    let all = [planet, front.clone()];
    let zone = largest_unmapped_zone(&view, &front, &all, &mask, None).expect("lune visible");
    assert!(zone.fraction > 0.9, "{zone:?}");
}

// ---- E : la nuit n'est pas éligible ---------------------------------------------------------------------------------------

#[test]
fn e12_3e_only_the_lit_part_of_the_disc_is_eligible_and_the_denominator_stays_whole() {
    let mask = mask_where(|_| true);
    let b = body(1, "pluto", DVec3::ZERO, RADIUS_M, DQuat::IDENTITY);
    let camera = camera_at(DVec3::new(0.0, 0.0, 4.0 * RADIUS_M), DVec3::ZERO);
    let all = std::slice::from_ref(&b);
    // Soleil derrière le corps : face visible entièrement dans la nuit.
    let night = pos(DVec3::new(0.0, 0.0, -SUN_M));
    assert!(
        largest_unmapped_zone(&screen_view(&camera, night, 1.0), &b, all, &mask, None).is_none()
    );
    // Soleil à droite (+X, côté droit de l'écran) : la moitié du disque est éclairée, l'ancre est à droite.
    let side = pos(DVec3::new(SUN_M, 0.0, 0.0));
    let zone = largest_unmapped_zone(&screen_view(&camera, side, 1.0), &b, all, &mask, None)
        .expect("moitié éclairée");
    assert!((zone.fraction - 0.5).abs() < 0.06, "{zone:?}");
    assert!(zone.px[0] > 960.0 + 80.0, "{zone:?}");
    // Plein jour : tout le disque.
    let day = sun_behind_camera(&camera, DVec3::ZERO);
    let zone =
        largest_unmapped_zone(&screen_view(&camera, day, 1.0), &b, all, &mask, None).unwrap();
    assert!(zone.fraction > 0.99);
}

// ---- Table, F ---------------------------------------------------------------------------------------------------------------

#[test]
fn e12_3e_a_fully_mapped_body_gets_neither_row_nor_label() {
    let mask = cap_mask(DVec3::Z, 60.0_f64.to_radians());
    let mut table = MapTable::from_entries(vec![("pluto".into(), mask, 0.7, "USGS".into())]);
    let camera = camera_at(DVec3::new(0.0, 0.0, 4.0 * RADIUS_M), DVec3::ZERO);
    let view = screen_view(&camera, sun_behind_camera(&camera, DVec3::ZERO), 1.0);
    let earth = body(7, "earth", DVec3::ZERO, RADIUS_M, DQuat::IDENTITY);
    table.note_bodies(std::slice::from_ref(&earth));
    assert!(table.coverages().is_empty());
    let mut tracker = UnmappedTracker::default();
    assert!(tracker.update(&view, &[earth], &table).is_empty());
    // Pluton, lui, a sa ligne : part et source de la table.
    let pluto = body(8, "pluto", DVec3::ZERO, RADIUS_M, DQuat::IDENTITY);
    table.note_bodies(std::slice::from_ref(&pluto));
    let row = &table.coverages()[&pandora_model::ObjectId(8)];
    assert_eq!((row.mapped_fraction, row.source.as_str()), (0.7, "USGS"));
    assert_eq!(tracker.update(&view, &[pluto], &table).len(), 1);
}

#[test]
fn e12_3e_the_map_table_follows_the_frame_when_a_game_is_reloaded() {
    let mask = cap_mask(DVec3::Z, 60.0_f64.to_radians());
    let mut table = MapTable::from_entries(vec![
        ("pluto".into(), mask.clone(), 0.7, "USGS".into()),
        ("charon".into(), mask, 0.74, "NASA".into()),
    ]);
    let id = pandora_model::ObjectId(8);
    let at = |material: &str| body(8, material, DVec3::ZERO, RADIUS_M, DQuat::IDENTITY);
    table.note_bodies(&[at("pluto")]);
    assert_eq!(table.coverages()[&id].mapped_fraction, 0.7);
    // Partie rechargée : même identifiant, autre matériau à carte partielle.
    table.note_bodies(&[at("charon")]);
    assert_eq!(table.coverages()[&id].mapped_fraction, 0.74);
    assert_eq!(table.coverages()[&id].source, "NASA");
    // Même identifiant, matériau à carte complète : la ligne disparaît.
    table.note_bodies(&[at("earth")]);
    assert!(table.coverages().is_empty());
    // Le corps disparaît de l'image.
    table.note_bodies(&[at("pluto")]);
    assert_eq!(table.coverages().len(), 1);
    table.note_bodies(&[]);
    assert!(table.coverages().is_empty());
}

#[test]
fn e12_3e_a_reloaded_body_with_the_same_id_does_not_inherit_the_old_hysteresis() {
    let mask = cap_mask(DVec3::Z, 22.0_f64.to_radians());
    let table = MapTable::from_entries(vec![
        ("pluto".into(), mask.clone(), 0.9, String::new()),
        ("charon".into(), mask.clone(), 0.9, String::new()),
    ]);
    let camera = camera_at(DVec3::new(0.0, 0.0, 4.0 * RADIUS_M), DVec3::ZERO);
    let view = screen_view(&camera, sun_behind_camera(&camera, DVec3::ZERO), 1.0);
    // Orientation où la zone vaut entre 1,6 % et 2 % du disque : affichée si elle l'était déjà, sinon non.
    let mut tracker = UnmappedTracker::default();
    let mut between = None;
    for k in 0..400 {
        let q = DQuat::from_axis_angle(DVec3::Y, (f64::from(k) * 0.2).to_radians());
        let b = body(1, "pluto", DVec3::ZERO, RADIUS_M, q);
        let fraction = largest_unmapped_zone(&view, &b, std::slice::from_ref(&b), &mask, None)
            .map_or(0.0, |z| z.fraction);
        if (HIDE_FRACTION + 0.001..SHOW_FRACTION - 0.001).contains(&fraction) {
            between = Some(q);
            break;
        }
    }
    let q = between.expect("une orientation entre les deux seuils");
    // Affiché d'abord en grand (hystérésis acquise), puis rechargé sous un autre matériau à cette orientation : pas affiché.
    let big = body(1, "pluto", DVec3::ZERO, RADIUS_M, DQuat::IDENTITY);
    assert_eq!(tracker.update(&view, &[big], &table).len(), 1);
    let reloaded = body(1, "charon", DVec3::ZERO, RADIUS_M, q);
    assert!(tracker.update(&view, &[reloaded], &table).is_empty());
}

#[test]
fn e12_3e_every_partial_map_has_a_source_in_the_licences_file() {
    let licenses = std::fs::read_to_string(repo().join("assets/LICENSES.md")).expect("LICENSES.md");
    for entry in MOON_TEXTURES.iter().filter(|t| t.partial) {
        let source = source_of(&licenses, entry.key)
            .unwrap_or_else(|| panic!("{} : pas de crédit dans LICENSES.md", entry.key));
        assert!(
            source.len() > 10 && !source.contains('|'),
            "{}: {source}",
            entry.key
        );
    }
    assert_eq!(source_of(&licenses, "inexistante"), None);
    assert!(source_of(&licenses, "ariel").unwrap().contains("JPL"));
}

#[test]
fn e12_3e_real_maps_table_and_cpu_cost() {
    let dir = repo().join("assets/textures");
    let licenses = std::fs::read_to_string(repo().join("assets/LICENSES.md")).unwrap();
    let mut table = MapTable::load(&dir, &licenses);
    let bodies: Vec<BodyDraw> = MOON_TEXTURES
        .iter()
        .enumerate()
        .map(|(i, t)| body(i as u64 + 1, t.key, DVec3::ZERO, RADIUS_M, DQuat::IDENTITY))
        .collect();
    table.note_bodies(&bodies);
    if table.coverages().len() < MOON_TEXTURES.len() {
        assert!(
            std::env::var_os("PANDORA_REQUIRE_TEXTURES").is_none(),
            "cartes manquantes : {} sur {}",
            table.coverages().len(),
            MOON_TEXTURES.len()
        );
        return;
    }
    for (i, t) in MOON_TEXTURES.iter().enumerate() {
        let c = &table.coverages()[&pandora_model::ObjectId(i as u64 + 1)];
        eprintln!(
            "{:10} {:6.2} %  {}",
            t.key,
            100.0 * c.mapped_fraction,
            c.source
        );
        assert!(c.mapped_fraction > 0.0 && c.mapped_fraction < 1.0 && !c.source.is_empty());
    }
    // Coût d'une image : un seul corps à carte partielle plein écran (cas courant), puis 4 corps aussi grands.
    let camera = camera_at(DVec3::new(0.0, 0.0, 3.0 * RADIUS_M), DVec3::ZERO);
    let view = screen_view(&camera, sun_behind_camera(&camera, DVec3::ZERO), 1.0);
    let mut seed = 5;
    let scene: Vec<BodyDraw> = ["pluto", "triton", "charon", "titan"]
        .iter()
        .enumerate()
        .map(|(i, m)| {
            body(
                i as u64 + 1,
                m,
                DVec3::new(0.0, 0.0, 0.1 * i as f64 * RADIUS_M),
                RADIUS_M,
                random_rotation(&mut seed),
            )
        })
        .collect();
    for (label, bodies) in [("1 corps", &scene[..1]), ("4 corps", &scene[..])] {
        let mut tracker = UnmappedTracker::default();
        for _ in 0..20 {
            tracker.update(&view, bodies, &table);
        }
        let runs = 400;
        let start = Instant::now();
        for _ in 0..runs {
            std::hint::black_box(tracker.update(&view, bodies, &table));
        }
        let per_frame_ms = start.elapsed().as_secs_f64() * 1e3 / f64::from(runs);
        eprintln!(
            "coût CPU {label} : {per_frame_ms:.4} ms par image, {:.4} ms par corps",
            per_frame_ms / bodies.len() as f64
        );
        assert!(per_frame_ms < 1.5, "{per_frame_ms} ms");
    }
}
