//! Cadrages fixés des cinq captures D106 (CA-123). Chaque cadrage est CALCULÉ depuis la scène (état du monde du produit) avec les
//! constantes ci-dessous ; `framing.txt` consigne les valeurs obtenues (position, cible, haut, champ) et les grandeurs mesurées.

use glam::DVec3;

use super::{
    CHARON, EARTH, Framing, IO, JUPITER, MOON, PLUTO, SATURN, Scene, angle_deg, lat_lon_deg, perp,
    ray_body, rotate, unit,
};

/// Résolution : 1920 x 1080 (`support::scene::SIZE`), qualité par défaut du produit.
pub const IDS: [&str; 5] = [
    "a_solar_eclipse",
    "b_lunar_eclipse",
    "c_io_shadow",
    "d_saturn_rings",
    "e_charon_shadow",
];

// (a) Éclipse de Soleil vue de l'espace.
/// Distance de la caméra au centre de la Terre (m) : ligne Soleil-Terre côté Soleil, géométrie de DSCOVR (1,5e9 m), puis écartée.
pub const A_DISTANCE_M: f64 = 1.5e9;
/// Écart (degrés) de la direction de la caméra à la direction du Soleil, vers le point de l'ombre : amène la tache loin du limbe.
pub const A_TILT_DEG: f64 = 10.0;
/// Part de la hauteur de l'image occupée par le disque de la Terre.
pub const A_EARTH_FILL: f64 = 0.82;

// (b) Éclipse de Lune.
pub const B_DISTANCE_M: f64 = 7.0e6;
pub const B_MOON_FILL: f64 = 0.42;

// (c) Ombre d'Io.
pub const C_DISTANCE_M: f64 = 3.0e9;
pub const C_AZIMUTH_DEG: f64 = 20.0;
pub const C_FOV_DEG: f64 = 4.0;

// (d) Saturne.
pub const D_DISTANCE_M: f64 = 5.0e8;
pub const D_ELEVATION_DEG: f64 = -25.0;
pub const D_AZIMUTH_DEG: f64 = 60.0;
pub const D_FOV_DEG: f64 = 28.0;

// (e) Pluton et Charon.
pub const E_DISTANCE_M: f64 = 1.0e8;
pub const E_AZIMUTH_DEG: f64 = 15.0;
/// Champ réduit avec la distance pour que Pluton garde la même taille à l'écran qu'à 4e7 m sous 14°.
pub const E_FOV_DEG: f64 = 6.2;

fn fov_for_fill(radius_m: f64, distance_m: f64, fill: f64) -> f64 {
    (2.0 * (radius_m / distance_m).asin() / fill).to_degrees()
}

fn pole(scene: &Scene, key: u64) -> DVec3 {
    scene.body(key).orientation * DVec3::Y
}

pub fn all(scene_of: impl Fn(&str) -> Scene) -> Vec<(Scene, Framing)> {
    IDS.iter()
        .map(|id| {
            let scene = scene_of(id);
            let framing = framing(id, &scene);
            (scene, framing)
        })
        .collect()
}

pub fn framing(id: &str, scene: &Scene) -> Framing {
    match id {
        "a_solar_eclipse" => a(scene),
        "b_lunar_eclipse" => b(scene),
        "c_io_shadow" => c(scene),
        "d_saturn_rings" => d(scene),
        "e_charon_shadow" => e(scene),
        other => panic!("capture inconnue : {other}"),
    }
}

/// Point de la Terre où l'axe de l'ombre de la Lune (Soleil et Lune retardés, vus de la Terre : ce que le rendu utilise) la touche.
pub fn solar_umbra_point(scene: &Scene) -> Option<DVec3> {
    let earth = scene.body(EARTH);
    let sun = scene.retarded_sun(EARTH);
    let moon = scene.retarded(EARTH, MOON);
    ray_body(earth, moon, unit(moon - sun))
}

fn a(scene: &Scene) -> Framing {
    let earth = scene.body(EARTH);
    let to_sun = unit(scene.sun - earth.position);
    let spot = solar_umbra_point(scene).expect("l'axe de l'ombre doit toucher la Terre");
    let normal = unit(spot - earth.position);
    let axis = unit(to_sun.cross(normal));
    let dir = rotate(to_sun, axis, A_TILT_DEG);
    let eye = earth.position + dir * A_DISTANCE_M;
    let fov = fov_for_fill(earth.radius_m, A_DISTANCE_M, A_EARTH_FILL);
    let [lat, lon] = lat_lon_deg(earth, spot);
    Framing {
        id: "a_solar_eclipse",
        scene: "a_solar_eclipse",
        eye,
        target: earth.position,
        up: perp(dir, pole(scene, EARTH)),
        fov_deg: fov,
        note: format!(
            "Éclipse totale de Soleil du 2026-08-12 vue de l'espace : caméra à {:.2e} m de la Terre, à {A_TILT_DEG:.0}° de la ligne Soleil-Terre vers le point de l'ombre, visée sur le centre de la Terre",
            A_DISTANCE_M
        ),
        computed: vec![
            format!(
                "point de l'axe de l'ombre sur la Terre : latitude {lat:.3}°, longitude est {lon:.3}° (NASA : 65°13′N, 25°13′O, soit 65.217°, -25.217°)"
            ),
            format!(
                "angle Soleil-Terre-caméra : {:.2}° ; angle Terre-Lune vu de la caméra : {:.2}°",
                angle_deg(eye - earth.position, to_sun),
                angle_deg(earth.position - eye, scene.position(MOON) - eye)
            ),
        ],
    }
}

fn b(scene: &Scene) -> Framing {
    let earth = scene.body(EARTH);
    let moon = scene.body(MOON);
    let to_moon = unit(moon.position - earth.position);
    let eye = earth.position + to_moon * B_DISTANCE_M;
    let d = (moon.position - eye).length();
    let fov = fov_for_fill(moon.radius_m, d, B_MOON_FILL);
    // Axe de l'ombre de la Terre : Soleil -> Terre (retardés, vus de la Lune).
    let sun = scene.retarded_sun(MOON);
    let earth_r = scene.retarded(MOON, EARTH);
    let axis = unit(earth_r - sun);
    let rel = moon.position - earth_r;
    let along = rel.dot(axis);
    let off = (rel - axis * along).length();
    Framing {
        id: "b_lunar_eclipse",
        scene: "b_lunar_eclipse",
        eye,
        target: moon.position,
        up: perp(unit(moon.position - eye), pole(scene, EARTH)),
        fov_deg: fov,
        note: format!(
            "Éclipse totale de Lune du 2026-03-03 : caméra à {B_DISTANCE_M:.1e} m du centre de la Terre, vers la Lune, Lune à {B_MOON_FILL:.0}% de la hauteur",
            B_MOON_FILL = B_MOON_FILL * 100.0
        ),
        computed: vec![format!(
            "distance de la Lune à l'axe de l'ombre : {:.0} km ({:.4}° vu de la Terre) ; profondeur derrière la Terre : {:.0} km ; distance caméra-Lune : {:.4e} m",
            off / 1.0e3,
            (off / rel.length()).atan().to_degrees(),
            along / 1.0e3,
            d
        )],
    }
}

fn c(scene: &Scene) -> Framing {
    let jup = scene.body(JUPITER);
    let to_sun = unit(scene.sun - jup.position);
    let n = pole(scene, JUPITER);
    let dir = rotate(to_sun, n, C_AZIMUTH_DEG);
    let eye = jup.position + dir * C_DISTANCE_M;
    let io_pos = scene.position(IO);
    let target = (jup.position + io_pos) * 0.5;
    // Ombre d'Io : axe Soleil retardé -> Io retardé (vus de Jupiter), point d'impact sur l'ellipsoïde de Jupiter.
    let sun_r = scene.retarded_sun(JUPITER);
    let io_r = scene.retarded(JUPITER, IO);
    let hit = ray_body(jup, io_r, unit(io_r - sun_r));
    let hit_text = hit.map_or_else(
        || "l'axe de l'ombre d'Io ne touche pas Jupiter".to_owned(),
        |p| {
            let [lat, lon] = lat_lon_deg(jup, p);
            format!("axe de l'ombre d'Io sur Jupiter : latitude {lat:.2}°, longitude {lon:.2}° (repère du corps)")
        },
    );
    Framing {
        id: "c_io_shadow",
        scene: "c_io_shadow",
        eye,
        target,
        up: perp(unit(target - eye), n),
        fov_deg: C_FOV_DEG,
        note: format!(
            "Transit de l'ombre d'Io sur Jupiter : caméra à {C_DISTANCE_M:.1e} m, à {C_AZIMUTH_DEG:.0}° du Soleil dans le plan équatorial, visée au milieu du segment Jupiter-Io, champ {C_FOV_DEG:.1}°"
        ),
        computed: vec![
            hit_text,
            format!(
                "angle Soleil-Jupiter-caméra : {:.2}°",
                angle_deg(eye - jup.position, to_sun)
            ),
        ],
    }
}

fn d(scene: &Scene) -> Framing {
    let sat = scene.body(SATURN);
    let n = pole(scene, SATURN);
    let to_sun = unit(scene.sun - sat.position);
    let sun_elev = to_sun.dot(n).asin().to_degrees();
    let a = perp(n, to_sun);
    let t = n.cross(a);
    let az = D_AZIMUTH_DEG.to_radians();
    let el = D_ELEVATION_DEG.to_radians();
    let dir = (a * az.cos() + t * az.sin()) * el.cos() + n * el.sin();
    let eye = sat.position + dir * D_DISTANCE_M;
    Framing {
        id: "d_saturn_rings",
        scene: "d_saturn_rings",
        eye,
        target: sat.position,
        up: n,
        fov_deg: D_FOV_DEG,
        note: format!(
            "Saturne et ses anneaux : caméra à {D_DISTANCE_M:.1e} m, élévation {D_ELEVATION_DEG:.0}° (face sud, éclairée), azimut {D_AZIMUTH_DEG:.0}° du Soleil"
        ),
        computed: vec![
            format!(
                "élévation du Soleil sur le plan des anneaux : {sun_elev:.2}° (astrophysicist : -6.29°) ; élévation de la caméra : {:.2}°",
                dir.dot(n).asin().to_degrees()
            ),
            format!(
                "angle de phase (Soleil-Saturne-caméra) : {:.2}°",
                angle_deg(dir, to_sun)
            ),
            format!(
                "HORS DOMAINE de la loi photométrique des anneaux (alpha <= 6°, rendu-photometrie.md § 2.2) à {:.2}° de phase : la luminosité relative anneaux / globe n'est PAS validée",
                angle_deg(dir, to_sun)
            ),
        ],
    }
}

fn e(scene: &Scene) -> Framing {
    let pluto = scene.body(PLUTO);
    let charon = scene.body(CHARON);
    let n = pole(scene, PLUTO);
    let to_sun = unit(scene.sun - pluto.position);
    let dir = rotate(to_sun, n, E_AZIMUTH_DEG);
    let mid = pluto.position + (charon.position - pluto.position) * 0.4;
    let eye = mid + dir * E_DISTANCE_M;
    let sun_r = scene.retarded_sun(PLUTO);
    let ch_r = scene.retarded(PLUTO, CHARON);
    let hit = ray_body(pluto, ch_r, unit(ch_r - sun_r));
    let axis_text = hit.map_or_else(
        || "l'axe de l'ombre de Charon ne touche pas Pluton".to_owned(),
        |p| {
            let [lat, lon] = lat_lon_deg(pluto, p);
            format!("axe de l'ombre de Charon sur Pluton : latitude {lat:.2}°, longitude {lon:.2}° (repère du corps)")
        },
    );
    let rel = charon.position - pluto.position;
    let apparent = |b: &super::SceneBody| (b.radius_m / (b.position - eye).length()).asin();
    let apparent_ratio = apparent(charon) / apparent(pluto);
    let sun_dir_r = unit(sun_r - ch_r);
    let miss = (pluto.position - ch_r) - sun_dir_r * (pluto.position - ch_r).dot(sun_dir_r);
    Framing {
        id: "e_charon_shadow",
        scene: "e_charon_shadow",
        eye,
        target: mid,
        up: perp(unit(mid - eye), n),
        fov_deg: E_FOV_DEG,
        note: format!(
            "Ombre de Charon sur Pluton : caméra à {E_DISTANCE_M:.1e} m, à {E_AZIMUTH_DEG:.0}° du Soleil, visée au point situé à 40% de Pluton vers Charon"
        ),
        computed: vec![
            axis_text,
            format!(
                "distance Pluton-Charon : {:.0} km ; axe de l'ombre de Charon à {:.0} km du centre de Pluton",
                rel.length() / 1.0e3,
                miss.length() / 1.0e3
            ),
            format!(
                "rapport APPARENT des rayons Charon / Pluton : {apparent_ratio:.3} (§ 4.1 : ~0,6) ; rapport physique : {:.3}",
                charon.radius_m / pluto.radius_m
            ),
        ],
    }
}
