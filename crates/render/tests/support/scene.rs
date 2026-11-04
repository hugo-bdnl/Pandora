//! Scène et cadrages des six captures de référence CA-60 (volet R2), partagés par `ca60_shots` (captures),
//! `ca60_framing` (géométrie vérifiée sans GPU) et `r2_perf` (mesure du limbe à 400 km).
//!
//! Les positions des corps viennent de `support/t0.rs` (JPL Horizons, T0 = 2026-01-01 00:00 TDB) ; les orientations, des
//! éléments IAU de `crates/app/src/orientation.rs` (WGCCRE 2015).

use glam::{DQuat, DVec3};
use pandora_render::frame::{BodyDraw, MaterialKey};

use super::{pos, t0};

pub const SIZE: [u32; 2] = [1920, 1080];
pub const FOV: f64 = std::f64::consts::FRAC_PI_3;
pub const EARTH_RADIUS_M: f64 = 6_371_008.4;

/// Éléments IAU (pôle RA, Dec, W0, vitesse) : Terre, Lune, Saturne (`orientation.rs`).
const EARTH_EL: [f64; 4] = [0.0, 90.0, 190.147, 360.9856235];
const MOON_EL: [f64; 4] = [269.9949, 66.5392, 38.3213, 13.17635815];
const SATURN_EL: [f64; 4] = [40.589, 83.537, 38.9, 810.7939024];

/// Élévation solaire visée au point sous la caméra de la capture 1 (milieu de la plage 30-40° demandée).
pub const SHOT1_SUN_ELEVATION_DEG: f64 = 35.0;
/// Angle de visée de la capture 1 depuis le nadir, vers le Soleil.
pub const SHOT1_NADIR_ANGLE_DEG: f64 = 62.0;

fn orientation(el: [f64; 4]) -> DQuat {
    let days = t0::T0_TDB_S / 86_400.0;
    let w = (el[2] + el[3] * days).rem_euclid(360.0).to_radians();
    DQuat::from_rotation_z((el[0] + 90.0).to_radians())
        * DQuat::from_rotation_x((90.0 - el[1]).to_radians())
        * DQuat::from_rotation_z(w)
        * DQuat::from_rotation_x(std::f64::consts::FRAC_PI_2)
}

fn v(a: [f64; 3]) -> DVec3 {
    DVec3::from(a)
}

fn body(key: u64, centre: DVec3, radius: f64, q: DQuat, material: &str) -> BodyDraw {
    BodyDraw {
        key,
        position: pos(centre),
        radius_m: radius,
        orientation: q,
        material: MaterialKey(material.to_owned()),
    }
}

/// Un cadrage : position de la caméra, point visé, haut, description et grandeurs géométriques calculées.
pub struct Shot {
    pub name: &'static str,
    pub camera: DVec3,
    pub target: DVec3,
    pub up: DVec3,
    pub note: String,
    /// Ligne ajoutée à `framing.txt` : grandeurs calculées (élévation solaire, angle de phase...).
    pub computed: String,
}

pub struct Reference {
    pub sun: DVec3,
    pub earth: DVec3,
    pub moon: DVec3,
    pub saturn: DVec3,
    pub bodies: [BodyDraw; 4],
    pub shots: Vec<Shot>,
    /// Élévation solaire (degrés) au point de la Terre sous la caméra 1 : angle entre la verticale locale et le Soleil.
    pub shot1_sun_elevation_deg: f64,
    /// Latitude et longitude (degrés, repère du corps, longitude 0 = +X, croissante vers -Z comme la texture) du point de la
    /// Terre sous la caméra 1.
    pub shot1_site_lat_lon_deg: [f64; 2],
    /// Angle de phase de la Terre vu par la caméra 2 (degrés) : angle Soleil-Terre-caméra, 90° = quartier.
    pub shot2_earth_phase_deg: f64,
    /// Angle de phase de la Lune vu par la caméra 2 (degrés).
    pub shot2_moon_phase_deg: f64,
}

/// Direction unitaire perpendiculaire à `axis` la plus proche de `hint` (projection de `hint` dans le plan normal).
fn perpendicular_to(axis: DVec3, hint: DVec3) -> DVec3 {
    (hint - axis * axis.dot(hint)).normalize()
}

pub fn reference() -> Reference {
    reference_with_site_azimuth(SHOT1_SITE_AZIMUTH_DEG)
}

/// Azimut (degrés) du site de la capture 1 sur le cercle d'élévation solaire constante (autour du point sous-solaire).
///
/// 140° : côte nord de l'Australie (point sous la caméra à 13,1°S, 123,7°E, mer de Timor et Kimberley) ; le centre de l'image tombe
/// sur les terres (Territoire du Nord) : la capture montre le voile atmosphérique sur la mer et sur la terre.
pub const SHOT1_SITE_AZIMUTH_DEG: f64 = 140.0;

/// Cadrages avec le site de la capture 1 à l'azimut donné sur le cercle d'élévation solaire constante.
pub fn reference_with_site_azimuth(azimuth_deg: f64) -> Reference {
    let (sun, earth, moon, saturn) = (v(t0::SUN_M), v(t0::EARTH_M), v(t0::MOON_M), v(t0::SATURN_M));
    let earth_q = orientation(EARTH_EL);
    let bodies = [
        body(1, sun, 695_700_000.0, DQuat::IDENTITY, "sun"),
        body(2, earth, EARTH_RADIUS_M, earth_q, "earth"),
        body(3, moon, 1_737_400.0, orientation(MOON_EL), "moon"),
        body(4, saturn, 60_268_000.0, orientation(SATURN_EL), "saturn"),
    ];
    let to_sun_from = |p: DVec3| (sun - p).normalize();

    // (1) Terre à 400 km (D39). Le site est construit à partir d'une ÉLÉVATION SOLAIRE explicite : la verticale locale
    // est `s sin(el) + t cos(el)` avec `t` perpendiculaire à `s` (côté de l'est, au-dessus de l'équateur), donc
    // `site . s = sin(el)` exactement. Regard incliné de 62° du nadir vers le Soleil : limbe, atmosphère, ciel.
    let s = to_sun_from(earth);
    let east = DVec3::Z.cross(s).normalize();
    let t0 = perpendicular_to(s, east * 0.60 + DVec3::Z * 0.55);
    let az = azimuth_deg.to_radians();
    let t = t0 * az.cos() + s.cross(t0) * az.sin();
    let el = SHOT1_SUN_ELEVATION_DEG.to_radians();
    let site = (s * el.sin() + t * el.cos()).normalize();
    let shot1_sun_elevation_deg = site.dot(s).asin().to_degrees();
    let eye1 = earth + site * (EARTH_RADIUS_M + 400_000.0);
    let site_body = earth_q.conjugate() * site;
    let shot1_site_lat_lon_deg = [
        site_body.y.asin().to_degrees(),
        (-site_body.z).atan2(site_body.x).to_degrees(),
    ];
    let toward_sun = perpendicular_to(site, s);
    let nadir = SHOT1_NADIR_ANGLE_DEG.to_radians();
    let look1 = (-site * nadir.cos() + toward_sun * nadir.sin()).normalize();
    // (2) Terre + Lune à 1e8 m de la Terre, QUARTIER de la Terre : la caméra est dans le plan perpendiculaire à la
    // direction du Soleil (d . s = 0), donc l'angle de phase Soleil-Terre-caméra vaut 90°. `d` combine la composante de
    // la direction Terre-Lune perpendiculaire à `s` et `n2 = em_perp x s` (elle aussi perpendiculaire à `s`).
    let em = (moon - earth).normalize();
    let em_perp = perpendicular_to(s, em);
    let n2 = em_perp.cross(s).normalize();
    let a40 = 40f64.to_radians();
    let d2 = (-a40.cos() * em_perp + a40.sin() * n2).normalize();
    let eye2 = earth + d2 * 1.0e8;
    // Visée : bissectrice des directions de la Terre et de la Lune vues de la caméra (les deux dans le champ).
    let aim2 = eye2 + ((earth - eye2).normalize() + (moon - eye2).normalize()).normalize() * 1.0e8;
    // Haut tel que le Soleil soit à droite de l'image (`right = forward x up = s`) : terminateur vertical.
    let up2 = s.cross((aim2 - eye2).normalize());
    let phase = |p: DVec3, centre: DVec3| {
        (p - centre)
            .normalize()
            .dot(to_sun_from(centre))
            .acos()
            .to_degrees()
    };
    let shot2_earth_phase_deg = phase(eye2, earth);
    let shot2_moon_phase_deg = phase(eye2, moon);
    // (3) Saturne et anneaux : 4e8 m, 28° au-dessus du plan des anneaux, côté du Soleil, 50° d'azimut du Soleil.
    let pole = orientation(SATURN_EL) * DVec3::Y;
    let sun_dir = to_sun_from(saturn);
    let side = if sun_dir.dot(pole) >= 0.0 { 1.0 } else { -1.0 };
    let in_plane = (sun_dir - pole * sun_dir.dot(pole)).normalize();
    let tangent = pole.cross(in_plane);
    let az = 50f64.to_radians();
    let elv = 28f64.to_radians();
    let eye3 = saturn
        + (in_plane * az.cos() + tangent * az.sin()) * elv.cos() * 4.0e8
        + pole * side * elv.sin() * 4.0e8;
    // (4) Soleil à 1e13 m (66,8 au), regard vers le Soleil.
    let eye4 = sun + DVec3::new(0.35, 0.2, 0.9).normalize() * 1.0e13;
    // (5) Ciel depuis la Terre : observateur à la surface, Soleil à -6° (crépuscule civil), regard vers l'azimut du
    // Soleil à 25° d'élévation, champ 60°.
    let perp_z = (DVec3::Z - s * s.dot(DVec3::Z)).normalize();
    let p5 = (east * 0.6 + perp_z * 0.8).normalize();
    let elev = -6f64.to_radians();
    let zen = (s * elev.sin() + p5 * elev.cos()).normalize();
    let eye5 = earth + zen * (EARTH_RADIUS_M + 2.0);
    let sun_h = perpendicular_to(zen, s);
    let look5 = (sun_h * 25f64.to_radians().cos() + zen * 25f64.to_radians().sin()).normalize();
    // (6) Système solaire à 1e5 au du Soleil.
    let eye6 = sun + DVec3::new(0.2, -0.3, 0.93).normalize() * 1.495_978_707e16;

    let shots = vec![
        Shot {
            name: "1_earth_limb_400km",
            camera: eye1,
            target: eye1 + look1 * 1.0e7,
            up: site,
            note: format!(
                "Terre, 400 km d'altitude, nadir {SHOT1_NADIR_ANGLE_DEG:.0}° vers le Soleil"
            ),
            computed: format!(
                "élévation solaire au point sous la caméra : {shot1_sun_elevation_deg:.2}° (visée {SHOT1_SUN_ELEVATION_DEG:.0}°) ; point sous la caméra : latitude {:.1}°, longitude {:.1}°",
                shot1_site_lat_lon_deg[0], shot1_site_lat_lon_deg[1]
            ),
        },
        Shot {
            name: "2_earth_moon_1e8m",
            camera: eye2,
            target: aim2,
            up: up2,
            note: "Terre et Lune, caméra à 1e8 m de la Terre, quartier de la Terre".into(),
            computed: format!(
                "angle de phase de la Terre : {shot2_earth_phase_deg:.2}° (90° = quartier) ; de la Lune : {shot2_moon_phase_deg:.2}°"
            ),
        },
        Shot {
            name: "3_saturn_rings",
            camera: eye3,
            target: saturn,
            up: pole,
            note: "Saturne à 4e8 m, 28° au-dessus des anneaux".into(),
            computed: format!("angle de phase de Saturne : {:.2}°", phase(eye3, saturn)),
        },
        Shot {
            name: "4_sun_1e13m",
            camera: eye4,
            target: sun,
            up: DVec3::Z,
            note: "Soleil à 1e13 m (étoiles : R3)".into(),
            computed: String::new(),
        },
        Shot {
            name: "5_sky_from_earth",
            camera: eye5,
            target: eye5 + look5 * 1.0e7,
            up: zen,
            note: "Ciel depuis la Terre, Soleil à -6°, champ 60° (étoiles : R3)".into(),
            computed: format!(
                "élévation solaire de l'observateur : {:.2}°",
                zen.dot(s).asin().to_degrees()
            ),
        },
        Shot {
            name: "6_solar_system_1e5au",
            camera: eye6,
            target: sun,
            up: DVec3::Z,
            note: "Système solaire à 1e5 au (planètes sous le pixel)".into(),
            computed: String::new(),
        },
    ];
    Reference {
        sun,
        earth,
        moon,
        saturn,
        bodies,
        shots,
        shot1_sun_elevation_deg,
        shot1_site_lat_lon_deg,
        shot2_earth_phase_deg,
        shot2_moon_phase_deg,
    }
}

/// Latitude et longitude (degrés, repère du corps) du point de la Terre dans la direction `dir` (ICRF) depuis son centre.
pub fn earth_lat_lon_deg(dir: DVec3) -> [f64; 2] {
    let n = (orientation(EARTH_EL).conjugate() * dir).normalize();
    [n.y.asin().to_degrees(), (-n.z).atan2(n.x).to_degrees()]
}

/// Point de la Terre vu au centre de l'image d'une capture (intersection du rayon central avec la sphère), s'il existe.
pub fn earth_point_at_image_centre(shot: &Shot, earth: DVec3) -> Option<DVec3> {
    let o = shot.camera - earth;
    let d = (shot.target - shot.camera).normalize();
    let b = o.dot(d);
    let disc = b * b - o.length_squared() + EARTH_RADIUS_M * EARTH_RADIUS_M;
    (disc >= 0.0 && -b - disc.sqrt() > 0.0).then(|| o + d * (-b - disc.sqrt()))
}
