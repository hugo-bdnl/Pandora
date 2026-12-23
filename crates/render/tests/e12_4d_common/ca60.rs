//! Les six captures de CA-60 rendues avec la SCÈNE DU PRODUIT (`measurements/4d/scenes/ca60_t0.scene`, D140), partagées par
//! `ca60_image_diff` (test), `ca60_shots` (générateur), `ca60_framing` (géométrie sans GPU) et `e12_4d_ca60_head` (artefacts).
//!
//! Caméras 1 à 4 et 6 : celles de `support/scene.rs`, inchangées (images validées par l'owner). Caméra 5 (D140) : recadrée à
//! 2 m au-dessus de l'ELLIPSOÏDE, au même lieu géographique, même Soleil, même intention (horizon de niveau, visée à 25°
//! d'élévation dans l'azimut du Soleil). Un graphe neuf par capture : aucune dépendance à l'ordre de rendu. L'indice d'image
//! du graphe neuf vaut le rang de la capture (0 à 5) : c'est la phase de tramage des références validées, rendues en série.

use glam::DVec3;
use pandora_coords::{CameraView, UniversePos};
use pandora_render::frame::{RenderFrame, StarDraw};

use super::{EARTH, SATURN, Scene, SceneBody, angle_deg, assets, perp, unit};
use crate::support::scene::{
    FOV, Reference, SIZE, Shot, earth_lat_lon_deg, reference, shot_has_stars,
};
use crate::support::{Harness, Rendered, pos};

pub const NAMES: [&str; 6] = [
    "1_earth_limb_400km",
    "2_earth_moon_1e8m",
    "3_saturn_rings",
    "4_sun_1e13m",
    "5_sky_from_earth",
    "6_solar_system_1e5au",
];

/// Hauteur de l'observateur de la capture 5 au-dessus de l'ellipsoïde, le long de la normale géodésique (D140).
pub const SHOT5_ALTITUDE_M: f64 = 2.0;
/// Élévation de la visée de la capture 5 au-dessus de l'horizontale locale (celle du cadrage d'origine).
pub const SHOT5_LOOK_ELEVATION_DEG: f64 = 25.0;

/// Scène du produit à T0 et les six cadrages.
pub struct Ca60 {
    pub scene: Scene,
    pub reference: Reference,
}

/// Rayon équatorial `a` et polaire `c` (m) du corps (sphère s'il n'a pas de forme).
fn axes(b: &SceneBody) -> (f64, f64) {
    b.shape.map_or((b.radius_m, b.radius_m), |s| {
        (s.equatorial_m, s.equatorial_m * s.polar_ratio)
    })
}

/// Point à `h` mètres au-dessus de l'ellipsoïde en latitude géodésique et longitude est (degrés), et normale géodésique (ICRF).
/// Repère du corps : pôle +Y, longitude 0 = +X, croissante vers -Z.
pub fn geodetic_point(b: &SceneBody, lat_lon_deg: [f64; 2], h: f64) -> (DVec3, DVec3) {
    let (a, c) = axes(b);
    let e2 = 1.0 - (c / a) * (c / a);
    let (sl, cl) = lat_lon_deg[0].to_radians().sin_cos();
    let (so, co) = lat_lon_deg[1].to_radians().sin_cos();
    let n = a / (1.0 - e2 * sl * sl).sqrt();
    let local = DVec3::new(
        (n + h) * cl * co,
        (n * (1.0 - e2) + h) * sl,
        -(n + h) * cl * so,
    );
    let normal = DVec3::new(cl * co, sl, -cl * so);
    (b.position + b.orientation * local, b.orientation * normal)
}

/// Altitude géodésique (m) du point `p` au-dessus de l'ellipsoïde du corps (itération sur la latitude géodésique).
pub fn geodetic_altitude_m(b: &SceneBody, p: DVec3) -> f64 {
    let (a, c) = axes(b);
    let e2 = 1.0 - (c / a) * (c / a);
    let q = b.orientation.conjugate() * (p - b.position);
    let rho = q.x.hypot(q.z);
    let mut lat = q.y.atan2(rho * (1.0 - e2));
    for _ in 0..8 {
        let n = a / (1.0 - e2 * lat.sin() * lat.sin()).sqrt();
        lat = (q.y + e2 * n * lat.sin()).atan2(rho);
    }
    rho * lat.cos() + q.y * lat.sin() - a * (1.0 - e2 * lat.sin() * lat.sin()).sqrt()
}

/// Capture 5 : lieu géographique du cadrage d'origine (latitude, longitude sur la sphère de R2), posé sur l'ellipsoïde.
fn sky_shot(r: &Reference, scene: &Scene) -> Shot {
    let earth = scene.body(EARTH);
    let lat_lon = earth_lat_lon_deg(r.shots[4].camera - r.earth);
    let (eye, zenith) = geodetic_point(earth, lat_lon, SHOT5_ALTITUDE_M);
    let sun = unit(scene.sun - eye);
    let sun_h = perp(zenith, sun);
    let (se, ce) = SHOT5_LOOK_ELEVATION_DEG.to_radians().sin_cos();
    let look = unit(sun_h * ce + zenith * se);
    // Horizon : abaissement d'un observateur à h, puis projection sur la colonne centrale (ligne, depuis le haut).
    let dip = (earth.radius_m / (earth.radius_m + SHOT5_ALTITUDE_M)).acos();
    let below = SHOT5_LOOK_ELEVATION_DEG.to_radians() + dip;
    let row = f64::from(SIZE[1]) * 0.5 * (1.0 + below.tan() / (FOV * 0.5).tan());
    Shot {
        name: NAMES[4],
        camera: eye,
        target: eye + look * 1.0e7,
        up: zenith,
        note: "Ciel depuis la Terre, observateur à 2 m au-dessus de l'ellipsoïde, Soleil sous l'horizon, champ 60°, avec les étoiles du catalogue".into(),
        computed: format!(
            "latitude géodésique {:.3}°, longitude est {:.3}° ; altitude {:.3} m ; élévation solaire {:.3}° ; visée à {SHOT5_LOOK_ELEVATION_DEG:.0}° d'élévation ; horizon de niveau à la ligne {row:.1} (abaissement {:.3}°)",
            lat_lon[0],
            lat_lon[1],
            geodetic_altitude_m(earth, eye),
            sun.dot(zenith).asin().to_degrees(),
            dip.to_degrees()
        ),
    }
}

pub fn load() -> Ca60 {
    let scene = Scene::load("ca60_t0");
    let mut r = reference();
    r.shots[4] = sky_shot(&r, &scene);
    r.shots[0].computed = format!(
        "{} ; altitude au-dessus de l'ellipsoïde : {:.0} m",
        r.shots[0].computed,
        geodetic_altitude_m(scene.body(EARTH), r.shots[0].camera)
    );
    let saturn = scene.position(SATURN);
    r.shots[2].computed = format!(
        "angle de phase de Saturne : {:.2}° ; la visée est à {:.0} km du centre de la planète (barycentre du système)",
        angle_deg(scene.sun - saturn, r.shots[2].camera - saturn),
        (r.shots[2].target - saturn).length() / 1.0e3
    );
    Ca60 {
        scene,
        reference: r,
    }
}

pub fn camera(shot: &Shot) -> CameraView {
    CameraView::looking_along(pos(shot.camera), shot.target - shot.camera, shot.up, FOV)
}

/// Rend une capture avec un graphe neuf ; le harnais est rendu à l'appelant (exposition, tampon HDR).
pub fn render(ca60: &Ca60, shot: &Shot, stars: &[StarDraw]) -> (Harness, Rendered) {
    let mut h = Harness::new(SIZE, Some(&assets()));
    let rank = NAMES
        .iter()
        .position(|n| *n == shot.name)
        .expect("capture CA-60");
    h.start_at_frame(rank as u64);
    if shot_has_stars(shot.name) {
        h.graph.set_stars(&h.gpu, UniversePos::ORIGIN, stars);
    }
    let bodies = ca60.scene.draws();
    let light = ca60.scene.light();
    let image = h.render(&RenderFrame {
        camera: camera(shot),
        lights: &[pandora_render::LightSource::sun(pos(ca60.scene.sun))],
        bodies: &bodies,
        points: &[],
        markers: &[],
        radius_scale: 1.0,
        t_tdb_s: ca60.scene.t_tdb_s,
        light_time: Some(&light),
    });
    (h, image)
}
