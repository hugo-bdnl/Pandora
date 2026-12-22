//! Mesures sur les images rendues (tampon HDR et image finale) : position et taille des taches d'ombre contre la géométrie de la scène,
//! rapports de luminance, ordre des canaux. Consignées dans `framing.txt` (lignes « mesuré »).

use glam::DVec3;
use pandora_render::markers::project_to_px;

use super::framings::solar_umbra_point;
use super::{
    CHARON, EARTH, Framing, IO, JUPITER, MOON, PLUTO, Scene, SceneBody, perp, ray_body, unit,
};
use crate::support::Rendered;
use crate::support::pos;
use crate::support::scene::SIZE;

fn lum(p: [f32; 4]) -> f64 {
    f64::from(0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2])
}

/// Luminance et RGB moyens d'un carré de côté `2 half + 1` centré en `(x, y)` (tampon HDR).
fn patch(img: &Rendered, x: f64, y: f64, half: i32) -> (f64, [f64; 3]) {
    let (mut l, mut c, mut n) = (0.0, [0.0; 3], 0.0);
    for dy in -half..=half {
        for dx in -half..=half {
            let (px, py) = ((x.round() as i32 + dx), (y.round() as i32 + dy));
            if px < 0 || py < 0 || px >= SIZE[0] as i32 || py >= SIZE[1] as i32 {
                continue;
            }
            let p = img.hdr_at(px as u32, py as u32);
            l += lum(p);
            for k in 0..3 {
                c[k] += f64::from(p[k]);
            }
            n += 1.0;
        }
    }
    (l / n, c.map(|v| v / n))
}

/// RGB en notation scientifique (les luminances d'éclipse sont de l'ordre de 1e-6).
fn sci(c: [f64; 3]) -> String {
    format!("[{:.3e}, {:.3e}, {:.3e}]", c[0], c[1], c[2])
}

fn px_of(f: &Framing, p: DVec3) -> Option<[f64; 2]> {
    project_to_px(&f.camera(), pos(p), SIZE).map(|v| [f64::from(v[0]), f64::from(v[1])])
}

/// Pixels par radian au centre de l'image.
fn px_per_rad(f: &Framing) -> f64 {
    f64::from(SIZE[1]) * 0.5 / (f.fov_deg.to_radians() * 0.5).tan()
}

fn disc_radius_px(f: &Framing, b: &SceneBody, radius_m: f64) -> f64 {
    let d = (b.position - f.eye).length();
    px_per_rad(f) * (radius_m / d).asin().tan().clamp(0.0, 1.0e9)
}

/// Base de l'image : (droite, haut) en repère monde.
fn basis(f: &Framing) -> (DVec3, DVec3) {
    let fwd = unit(f.target - f.eye);
    let right = unit(fwd.cross(f.up));
    (right, right.cross(fwd))
}

/// Aire (pixels) des pixels dont la luminance est sous `frac` fois la médiane d'une couronne, dans un carré de demi-côté `half`.
fn dark_area(
    img: &Rendered,
    cx: f64,
    cy: f64,
    half: i32,
    frac: f64,
    inside: &dyn Fn(f64, f64) -> bool,
) -> (f64, [f64; 2]) {
    let mut vals = Vec::new();
    for dy in -half..=half {
        for dx in -half..=half {
            let (x, y) = ((cx as i32 + dx), (cy as i32 + dy));
            if x >= 0
                && y >= 0
                && x < SIZE[0] as i32
                && y < SIZE[1] as i32
                && inside(f64::from(x), f64::from(y))
            {
                vals.push((x, y, lum(img.hdr_at(x as u32, y as u32))));
            }
        }
    }
    let mut sorted: Vec<f64> = vals.iter().map(|v| v.2).collect();
    sorted.sort_by(f64::total_cmp);
    let median = sorted[sorted.len() * 3 / 4];
    let dark: Vec<_> = vals.iter().filter(|v| v.2 < frac * median).collect();
    let n = dark.len() as f64;
    let c = dark.iter().fold([0.0, 0.0], |a, v| {
        [a[0] + f64::from(v.0), a[1] + f64::from(v.1)]
    });
    (
        n,
        if n > 0.0 {
            [c[0] / n, c[1] / n]
        } else {
            [0.0; 2]
        },
    )
}

pub fn measure(id: &str, scene: &Scene, f: &Framing, img: &Rendered) -> Vec<String> {
    match id {
        "a_solar_eclipse" => a(scene, f, img),
        "b_lunar_eclipse" => b(scene, f, img),
        "c_io_shadow" => c(scene, f, img),
        "d_saturn_rings" => d(scene, f, img),
        "e_charon_shadow" => e(scene, f, img),
        _ => Vec::new(),
    }
}

fn a(scene: &Scene, f: &Framing, img: &Rendered) -> Vec<String> {
    let earth = scene.body(EARTH);
    let spot = solar_umbra_point(scene).expect("tache");
    let (Some(sp), Some(ec)) = (px_of(f, spot), px_of(f, earth.position)) else {
        return vec!["tache hors champ".into()];
    };
    let r_px = disc_radius_px(f, earth, earth.radius_m);
    let dist = ((sp[0] - ec[0]).powi(2) + (sp[1] - ec[1]).powi(2)).sqrt();
    let (l_spot, rgb) = patch(img, sp[0], sp[1], 2);
    // Minimum de luminance (patch 5x5) dans un carré de 120 px autour de la tache, à moins de 0,95 R du centre du disque (au-delà,
    // le limbe assombri l'emporte sur la tache).
    let mut best = (f64::MAX, [0.0, 0.0]);
    for dy in -60..=60 {
        for dx in -60..=60 {
            let (x, y) = (sp[0] + f64::from(dx), sp[1] + f64::from(dy));
            if (x - ec[0]).hypot(y - ec[1]) >= 0.95 * r_px {
                continue;
            }
            let (l, _) = patch(img, x, y, 2);
            if l < best.0 {
                best = (l, [x, y]);
            }
        }
    }
    // Référence : même point décalé de 160 px vers le centre du disque (hors pénombre dense), même terrain approché.
    let toward = [(ec[0] - sp[0]) / dist, (ec[1] - sp[1]) / dist];
    let (l_ref, _) = patch(img, sp[0] + 160.0 * toward[0], sp[1] + 160.0 * toward[1], 2);
    vec![
        format!(
            "tache : pixel ({:.0}, {:.0}), centre du disque ({:.0}, {:.0}), rayon du disque {r_px:.0} px ; tache à {:.3} rayon du centre (§ 4.1 : 0,76 à 0,86)",
            sp[0],
            sp[1],
            ec[0],
            ec[1],
            dist / r_px
        ),
        format!(
            "luminance HDR à la tache {l_spot:.4e} (RGB {rgb:.3?}), minimum local {:.4e} en ({:.0}, {:.0}), point à 160 px vers le centre {l_ref:.4e} : rapport tache/référence {:.3}",
            best.0,
            best.1[0],
            best.1[1],
            l_spot / l_ref
        ),
    ]
}

fn b(scene: &Scene, f: &Framing, img: &Rendered) -> Vec<String> {
    let moon = scene.body(MOON);
    let mc = px_of(f, moon.position).expect("Lune");
    let r_px = disc_radius_px(f, moon, moon.radius_m);
    let (right, up) = basis(f);
    // Centre de l'ombre : point de l'axe (Soleil -> Terre, retardés vus de la Lune) à la profondeur de la Lune.
    let sun = scene.retarded_sun(MOON);
    let earth_r = scene.retarded(MOON, EARTH);
    let axis = unit(earth_r - sun);
    let rel = moon.position - earth_r;
    let centre = earth_r + axis * rel.dot(axis);
    let d = centre - moon.position;
    let (dx, dy) = (d.dot(right), d.dot(up));
    let ang_from_up_to_left_deg = (-dx).atan2(dy).to_degrees();
    let (ux, uy) = (dx / dx.hypot(dy), -dy / dx.hypot(dy)); // pixels : y vers le bas
    let samp = |sgn: f64, frac: f64| {
        patch(
            img,
            mc[0] + sgn * frac * r_px * ux,
            mc[1] + sgn * frac * r_px * uy,
            6,
        )
    };
    let (l_ne, c_ne) = samp(1.0, 0.85);
    let (l_sw, c_sw) = samp(-1.0, 0.85);
    // Ordre des canaux sur tout le disque (pixels HDR dont la luminance dépasse 1e-3 de la moyenne).
    let (mut n, mut ordered, mut lit) = (0u32, 0u32, 0.0f64);
    let mut lmax = 0.0f64;
    for y in 0..SIZE[1] {
        for x in 0..SIZE[0] {
            let (px, py) = (f64::from(x) - mc[0], f64::from(y) - mc[1]);
            if px.hypot(py) < 0.97 * r_px {
                let p = img.hdr_at(x, y);
                n += 1;
                if p[0] > p[1] && p[1] > p[2] {
                    ordered += 1;
                }
                lmax = lmax.max(lum(p));
                lit += lum(p);
            }
        }
    }
    vec![
        format!(
            "centre de l'ombre vu de la Lune : à {:.0} km du centre de la Lune ({:.2} rayon lunaire), direction {ang_from_up_to_left_deg:.1}° du haut de l'image (nord céleste) vers la gauche (est) ; § 4.1 : 30° à l'est du nord",
            d.length() / 1.0e3,
            d.length() / moon.radius_m
        ),
        format!(
            "bord vers le centre de l'ombre (0,85 R) : luminance HDR {l_ne:.4e}, RGB {} ; bord opposé : {l_sw:.4e}, RGB {} ; rapport opposé/centre-ombre {:.2} (§ 4.1 : environ 4)",
            sci(c_ne),
            sci(c_sw),
            l_sw / l_ne
        ),
        format!(
            "disque : {ordered}/{n} pixels avec R > V > B ; luminance maximale {lmax:.4e} (moyenne {:.4e})",
            lit / f64::from(n)
        ),
    ]
}

fn c(scene: &Scene, f: &Framing, img: &Rendered) -> Vec<String> {
    let jup = scene.body(JUPITER);
    let io = scene.body(IO);
    let r_eq = jup.shape.map_or(jup.radius_m, |s| s.equatorial_m);
    let jc = px_of(f, jup.position).expect("Jupiter");
    let r_px = disc_radius_px(f, jup, r_eq);
    let (right, up) = basis(f);
    let to_io = io.position - jup.position;
    let (iox, ioy) = (to_io.dot(right) / r_eq, to_io.dot(up) / r_eq);
    let hit = ray_body(
        jup,
        scene.retarded(JUPITER, IO),
        unit(scene.retarded(JUPITER, IO) - scene.retarded_sun(JUPITER)),
    );
    let Some(hit) = hit else {
        return vec!["pas d'ombre d'Io sur Jupiter".into()];
    };
    let hp = px_of(f, hit).expect("ombre");
    let (n, c) = dark_area(img, hp[0], hp[1], 40, 0.2, &|_, _| true);
    let rad = (n / std::f64::consts::PI).sqrt();
    let (l_in, _) = patch(img, c[0], c[1], 2);
    vec![
        format!(
            "Jupiter : centre ({:.0}, {:.0}) px, rayon équatorial {r_px:.0} px (aplatissement {:.4})",
            jc[0],
            jc[1],
            jup.shape.map_or(1.0, |s| s.polar_ratio)
        ),
        format!(
            "ombre : géométrique ({:.0}, {:.0}) px ; mesurée ({:.0}, {:.0}) px, {n:.0} px sombres, rayon {rad:.1} px = {:.4} R_eq (§ 4.1 : 0,021) ; à {:.3} R_eq du centre du disque (§ 4.1 : ~0,38) ; luminance dedans {l_in:.2e}",
            hp[0],
            hp[1],
            c[0],
            c[1],
            rad / r_px,
            ((c[0] - jc[0]).hypot(c[1] - jc[1])) / r_px
        ),
        format!(
            "Io : position dans l'image {iox:.2} R_eq à droite, {ioy:.2} en haut du centre de Jupiter (norme {:.2} R_eq ; § 4.1 : 2,3 dans le plan du ciel de la scène, vu ici sous 20°)",
            iox.hypot(ioy)
        ),
    ]
}

fn d(scene: &Scene, f: &Framing, _img: &Rendered) -> Vec<String> {
    // Latitudes planétocentriques du globe dont le rayon vers le Soleil traverse les anneaux (D à A : 74 658 à 136 775 km, constantes.md),
    // le long du méridien subsolaire : géométrie de la scène (le rendu est comparé à l'oeil et par `e12_2b_ring_shadow`).
    let sat = scene.body(super::SATURN);
    let n = sat.orientation * DVec3::Y;
    let s = unit(scene.retarded_sun(super::SATURN) - sat.position);
    let sub = perp(n, s);
    let a_eq = sat.shape.map_or(sat.radius_m, |sh| sh.equatorial_m);
    let mut north = (f64::MAX, f64::MIN);
    let mut south = (f64::MAX, f64::MIN);
    for i in -900..=900 {
        let lat = f64::from(i) * 0.1;
        let p = sat.position
            + (sub * lat.to_radians().cos() * a_eq * 1.0)
            + n * (lat.to_radians().sin()
                * sat
                    .shape
                    .map_or(sat.radius_m, |sh| sh.equatorial_m * sh.polar_ratio));
        // Rayon du point vers le Soleil : traversée du plan des anneaux.
        let h = (p - sat.position).dot(n);
        let k = h / s.dot(n); // p + t s ; plan : (p + t s - c).n = 0 -> t = -h / (s.n)
        let t = -k;
        if t <= 0.0 {
            continue;
        }
        let q = p + s * t;
        let r = (q - sat.position).length();
        if (74_658.0e3..=136_775.0e3).contains(&r) {
            let tgt = if lat >= 0.0 { &mut north } else { &mut south };
            tgt.0 = tgt.0.min(lat);
            tgt.1 = tgt.1.max(lat);
        }
    }
    let fmt = |r: (f64, f64)| {
        if r.0 > r.1 {
            "aucune".to_owned()
        } else {
            format!("{:.1}° à {:.1}°", r.0, r.1)
        }
    };
    let _ = f;
    vec![format!(
        "géométrie (méridien subsolaire, ellipsoïde, Soleil retardé) : latitudes planétocentriques ombrées par les anneaux D à A : hémisphère nord {} ; hémisphère sud {} (§ 4.1 : +3° à +13°, jamais au sud)",
        fmt(north),
        fmt(south)
    )]
}

fn e(scene: &Scene, f: &Framing, img: &Rendered) -> Vec<String> {
    let pluto = scene.body(PLUTO);
    let charon = scene.body(CHARON);
    let pc = px_of(f, pluto.position).expect("Pluton");
    let r_px = disc_radius_px(f, pluto, pluto.radius_m);
    let (right, up) = basis(f);
    let rel = charon.position - pluto.position;
    let (cx, cy) = (
        rel.dot(right) / pluto.radius_m,
        rel.dot(up) / pluto.radius_m,
    );
    let hit = ray_body(
        pluto,
        scene.retarded(PLUTO, CHARON),
        unit(scene.retarded(PLUTO, CHARON) - scene.retarded_sun(PLUTO)),
    )
    .expect("ombre");
    let hp = px_of(f, hit).expect("ombre");
    let (n, c) = dark_area(img, hp[0], hp[1], (r_px as i32).max(10), 0.05, &|x, y| {
        (x - pc[0]).hypot(y - pc[1]) < 0.98 * r_px
    });
    let rad = (n / std::f64::consts::PI).sqrt();
    vec![
        format!(
            "Pluton : centre ({:.0}, {:.0}) px, rayon {r_px:.0} px ; Charon à {cx:.2} R_P à droite, {cy:.2} en haut (rayon de Charon {:.2} R_P)",
            pc[0],
            pc[1],
            charon.radius_m / pluto.radius_m
        ),
        format!(
            "ombre : axe projeté ({:.0}, {:.0}) px, centre mesuré ({:.0}, {:.0}) px, {n:.0} px noirs, rayon équivalent {rad:.1} px = {:.2} R_P (§ 4.1 : ~0,5) ; axe à {:.2} R_P du centre du disque (§ 4.1 : 0,2 à 0,4 ; le centroïde des pixels noirs, {:.2} R_P, est biaisé par le limbe)",
            hp[0],
            hp[1],
            c[0],
            c[1],
            rad / r_px,
            ((hp[0] - pc[0]).hypot(hp[1] - pc[1])) / r_px,
            ((c[0] - pc[0]).hypot(c[1] - pc[1])) / r_px
        ),
    ]
}
