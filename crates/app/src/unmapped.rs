//! Étiquette « non cartographié » côté écran (lot 3e d'E1.2, CA-136, D105, EF-04 (7)) : part cartographiée de chaque carte
//! partielle (lue dans le masque de la texture chargée, jamais écrite en dur) et ancre du libellé posé sur la plus grande zone non
//! cartographiée VISIBLE du disque.
//!
//! Échantillonnage en ESPACE ÉCRAN : une grille régulière d'au plus `SAMPLES x SAMPLES` rayons sur le rectangle « disque dessiné
//! ∩ fenêtre ». Par rayon : intersection avec l'ellipsoïde dessiné (mêmes `a` et `c` que `sphere.wgsl`), occultation par un autre
//! corps (face avant la plus proche), éclairage (normale . direction du Soleil > 0 : la nuit n'est pas éligible), lecture du masque
//! au point touché (convention du shader : lon = atan2(-z, x), centre de l'image = longitude 0, est à droite, ligne 0 = nord).
//! Un échantillon = une même surface d'écran, donc les aires sont des comptes. Les zones sont les composantes connexes 2D des
//! échantillons éligibles non cartographiés.
//!
//! Dénominateur des 2 % : tous les échantillons du disque DANS LA FENÊTRE, occultés ou non, de nuit ou de jour.
//!
//! Ancre : le centre de gravité de la zone s'il est dans la zone (à `MIN_EDGE` échantillons du bord) ; sinon (anneau, croissant)
//! l'ancre de l'image précédente, reprojetée depuis le repère du corps, tant qu'elle est dans la zone et au moins `KEEP_EDGE_RATIO`
//! aussi éloignée du bord que le meilleur point ; sinon l'échantillon le plus éloigné du bord (transformée de distance 3-4).
//!
//! Hystérésis : un libellé apparaît à `SHOW_FRACTION` du disque et ne disparaît que sous `HIDE_FRACTION` ; la zone de l'image
//! précédente est gardée tant qu'elle vaut au moins `KEEP_RATIO` de la plus grande. Coût : seulement un corps à carte partielle
//! d'au moins `MIN_DIAMETER_PX` à l'écran.

use std::collections::HashMap;
use std::path::Path;

use pandora_coords::glam::{DMat3, DVec3};
use pandora_coords::{CameraView, UniversePos};
use pandora_model::ObjectId;
use pandora_render::BodyDraw;
use pandora_render::frame::displayed_radius_m;
use pandora_render::markers::apparent_diameter_px;
use pandora_render::planet::body_textures::{CoverageMask, MOON_TEXTURES, load_coverage};
use pandora_ui::{MapCoverage, MapCoverages, MarkerAnchor};

/// Plus grand côté de la grille d'échantillons (rayons).
pub const SAMPLES: usize = 40;
/// Part du disque à partir de laquelle le libellé apparaît (spec 004, CA-136) ; en dessous de `HIDE_FRACTION` il disparaît.
pub const SHOW_FRACTION: f64 = 0.02;
pub const HIDE_FRACTION: f64 = 0.016;
/// Diamètre écran sous lequel le corps n'est pas examiné (aucun libellé lisible, aucun coût).
pub const MIN_DIAMETER_PX: f64 = 40.0;
/// La zone de l'image précédente est gardée si elle vaut au moins cette part de la plus grande.
const KEEP_RATIO: f64 = 0.75;
/// L'ancre précédente est gardée si elle est au moins aussi loin du bord que cette part du meilleur point.
const KEEP_EDGE_RATIO: f64 = 0.5;
/// Distance au bord (unités 3-4 : 3 par échantillon) sous laquelle un point n'est pas « dans » la zone : 2 échantillons.
const MIN_EDGE: u16 = 6;

/// Ce que l'on regarde : caméra, fenêtre, échelle d'affichage (EF-12) et position du Soleil (éclairage ; `None` : aucune
/// source, aucune face éclairée, aucun libellé).
#[derive(Clone, Copy)]
pub struct ScreenView<'a> {
    pub camera: &'a CameraView,
    pub viewport_px: [u32; 2],
    pub scale: f64,
    pub sun: Option<UniversePos>,
}

/// La plus grande zone non cartographiée visible d'un corps.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Zone {
    /// Nombre d'échantillons de la zone en part des échantillons du disque dans la fenêtre.
    pub fraction: f64,
    /// Ancre du libellé, pixels physiques (origine en haut à gauche), DANS la zone.
    pub px: [f32; 2],
    /// Direction de l'ancre dans le repère du corps (unitaire) : sert à retrouver la même zone et le même point à l'image suivante.
    pub dir: DVec3,
}

/// Le libellé est-il affiché, sachant s'il l'était à l'image précédente ? (hystérésis)
pub fn is_shown(was_shown: bool, fraction: f64) -> bool {
    fraction
        >= if was_shown {
            HIDE_FRACTION
        } else {
            SHOW_FRACTION
        }
}

/// Ellipsoïde de révolution ramené à une sphère de rayon `a` par un étirement le long du pôle (comme `markers::is_occluded`).
struct Quadric {
    /// Centre relatif à la caméra.
    rel: DVec3,
    a: f64,
    stretch: f64,
    pole: DVec3,
}

impl Quadric {
    /// Demi-axes affichés (`a` équatorial, `c` polaire) : mêmes règles que la passe `planets` (`displayed_radius_m`,
    /// `BodyShape::drawn_equatorial_m`).
    fn of(view: &ScreenView<'_>, body: &BodyDraw) -> (Self, f64) {
        let rel = UniversePos::delta_m(view.camera.position, body.position);
        let distance = rel.length();
        let shown = displayed_radius_m(body.radius_m, view.scale, distance);
        let (a, c) = match body.shape {
            Some(shape) => {
                let a = shape.drawn_equatorial_m(body.radius_m, shown, view.scale, distance);
                (a, a * shape.polar_ratio)
            }
            None => (shown, shown),
        };
        (
            Self {
                rel,
                a,
                stretch: a / c - 1.0,
                pole: body.orientation * DVec3::Y,
            },
            c,
        )
    }

    fn squash(&self, v: DVec3) -> DVec3 {
        if self.stretch == 0.0 {
            return v;
        }
        v + self.pole * (self.stretch * v.dot(self.pole))
    }

    /// Paramètre `t > 0` où le rayon `t d` (depuis la caméra, `d` non normalisé) ENTRE dans l'ellipsoïde ; `None` s'il le manque.
    fn entry(&self, d: DVec3) -> Option<f64> {
        let (o, d) = (self.squash(-self.rel), self.squash(d));
        let (a2, b, c) = (d.dot(d), o.dot(d), o.dot(o) - self.a * self.a);
        let disc = b * b - a2 * c;
        if disc < 0.0 {
            return None;
        }
        let t = (-b - disc.sqrt()) / a2;
        (t > 0.0).then_some(t)
    }
}

/// Les autres corps dont la FACE AVANT peut passer devant le disque de `own` : plus proche que sa face arrière, et de
/// recouvrement angulaire non nul. Un corps agrandi (EF-12) qui contient `own` en fait partie : sa face avant cache `own`.
fn blockers(own: &Quadric, view: &ScreenView<'_>, all: &[BodyDraw], own_key: u64) -> Vec<Quadric> {
    let own_distance = own.rel.length();
    let own_angle = (own.a / own_distance).min(1.0).asin();
    all.iter()
        .filter(|o| o.key != own_key)
        .filter_map(|o| {
            let (q, _) = Quadric::of(view, o);
            let distance = q.rel.length();
            if distance <= q.a || distance - q.a >= own_distance + own.a {
                return None;
            }
            let angle = (q.rel.dot(own.rel) / (distance * own_distance))
                .clamp(-1.0, 1.0)
                .acos();
            (angle < own_angle + (q.a / distance).min(1.0).asin()).then_some(q)
        })
        .collect()
}

fn find(parent: &mut [u32], mut i: u32) -> u32 {
    while parent[i as usize] != i {
        parent[i as usize] = parent[parent[i as usize] as usize];
        i = parent[i as usize];
    }
    i
}

/// Transformée de distance 3-4 au complémentaire de `inside` (le bord de la grille compte comme bord) : 3 par échantillon.
fn edge_distance(inside: &[bool], nx: usize, ny: usize) -> Vec<u16> {
    let mut d: Vec<u16> = inside
        .iter()
        .map(|&i| if i { u16::MAX / 2 } else { 0 })
        .collect();
    let at = |d: &[u16], x: isize, y: isize| -> u16 {
        if x < 0 || y < 0 || x >= nx as isize || y >= ny as isize {
            0
        } else {
            d[y as usize * nx + x as usize]
        }
    };
    for y in 0..ny as isize {
        for x in 0..nx as isize {
            let i = y as usize * nx + x as usize;
            if d[i] != 0 {
                let m = (at(&d, x - 1, y) + 3)
                    .min(at(&d, x, y - 1) + 3)
                    .min(at(&d, x - 1, y - 1) + 4)
                    .min(at(&d, x + 1, y - 1) + 4);
                d[i] = d[i].min(m);
            }
        }
    }
    for y in (0..ny as isize).rev() {
        for x in (0..nx as isize).rev() {
            let i = y as usize * nx + x as usize;
            if d[i] != 0 {
                let m = (at(&d, x + 1, y) + 3)
                    .min(at(&d, x, y + 1) + 3)
                    .min(at(&d, x + 1, y + 1) + 4)
                    .min(at(&d, x - 1, y + 1) + 4);
                d[i] = d[i].min(m);
            }
        }
    }
    d
}

/// Rectangle écran (pixels) du disque dessiné, borné à la fenêtre ; la fenêtre entière si le centre est derrière ou près de la
/// caméra. Le disque d'une sphère vue hors axe est une ellipse de demi-grand axe `f tan(alpha) (1 + tan^2(theta))` ; marge de 10 %.
fn screen_rect(view: &ScreenView<'_>, m_view_t: &DMat3, own: &Quadric) -> Option<[f64; 4]> {
    let (w, h) = (
        f64::from(view.viewport_px[0]),
        f64::from(view.viewport_px[1]),
    );
    let v = *m_view_t * own.rel;
    let distance = own.rel.length();
    let tan_y = (view.camera.fov_y_rad * 0.5).tan();
    let tan_x = tan_y * w / h.max(1.0);
    let full = [0.0, 0.0, w, h];
    if v.z >= -own.a || distance < 3.0 * own.a {
        return Some(full);
    }
    let (cx, cy) = (
        (v.x / (-v.z * tan_x) * 0.5 + 0.5) * w,
        (0.5 - v.y / (-v.z * tan_y) * 0.5) * h,
    );
    let off_axis = (v.x * v.x + v.y * v.y) / (v.z * v.z);
    let radius = 1.1 * 0.5 * h * (own.a / (distance * distance - own.a * own.a).sqrt()) / tan_y
        * (1.0 + off_axis);
    let rect = [
        (cx - radius).max(0.0),
        (cy - radius).max(0.0),
        (cx + radius).min(w),
        (cy + radius).min(h),
    ];
    (rect[2] - rect[0] >= 1.0 && rect[3] - rect[1] >= 1.0).then_some(rect)
}

/// `atan2` à 1e-5 rad près (polynôme de degré 9 sur [0 ; 1]) : une cellule du masque fait au moins 0,2 degré (3,5e-3 rad).
fn fast_atan2(y: f64, x: f64) -> f64 {
    let (ax, ay) = (x.abs(), y.abs());
    let (small, large) = if ax < ay { (ax, ay) } else { (ay, ax) };
    if large == 0.0 {
        return 0.0;
    }
    let a = small / large;
    let s = a * a;
    let mut r =
        a * (0.999_866 + s * (-0.330_299_5 + s * (0.180_141 + s * (-0.085_133 + s * 0.020_835_1))));
    if ay > ax {
        r = std::f64::consts::FRAC_PI_2 - r;
    }
    if x < 0.0 {
        r = std::f64::consts::PI - r;
    }
    if y < 0.0 { -r } else { r }
}

/// Lecture du masque au point `p` (repère du corps, depuis le centre) : `true` si le texel est non cartographié.
fn unmapped_at(mask: &CoverageMask, p: DVec3) -> bool {
    let lon = fast_atan2(-p.z, p.x);
    let lat = fast_atan2(p.y, (p.x * p.x + p.z * p.z).sqrt());
    let u = 0.5 + lon / std::f64::consts::TAU;
    let v = 0.5 - lat / std::f64::consts::PI;
    let col = ((u * f64::from(mask.width())) as u32).min(mask.width() - 1);
    let row = ((v * f64::from(mask.height())) as u32).min(mask.height() - 1);
    !mask.is_mapped(col, row)
}

/// La plus grande zone non cartographiée visible de `body` (masque `mask`), ou `None` : corps plus petit que `MIN_DIAMETER_PX`,
/// caméra dedans, aucune zone éligible. `prefer` : direction (repère du corps) de l'ancre de l'image précédente.
pub fn largest_unmapped_zone(
    view: &ScreenView<'_>,
    body: &BodyDraw,
    all: &[BodyDraw],
    mask: &CoverageMask,
    prefer: Option<DVec3>,
) -> Option<Zone> {
    let (own, c) = Quadric::of(view, body);
    let a = own.a;
    if own.rel.length() <= a
        || apparent_diameter_px(view.camera, body.position, a, view.viewport_px[1])
            < MIN_DIAMETER_PX
    {
        return None;
    }
    let m_body = DMat3::from_quat(body.orientation);
    let m_body_t = m_body.transpose();
    let m_cam = DMat3::from_quat(view.camera.orientation);
    let [x0, y0, x1, y1] = screen_rect(view, &m_cam.transpose(), &own)?;
    let (w_px, h_px) = (
        f64::from(view.viewport_px[0]),
        f64::from(view.viewport_px[1]),
    );
    let tan_y = (view.camera.fov_y_rad * 0.5).tan();
    let tan_x = tan_y * w_px / h_px.max(1.0);
    let step = (x1 - x0).max(y1 - y0) / SAMPLES as f64;
    let (nx, ny) = (
        ((x1 - x0) / step).ceil() as usize,
        ((y1 - y0) / step).ceil() as usize,
    );
    let blockers = blockers(&own, view, all, body.key);
    // Sans source, direction nulle : aucun point n'est « éclairé ».
    let sun_body = view.sun.map_or(DVec3::ZERO, |sun| {
        m_body_t * (UniversePos::delta_m(body.position, sun)).normalize_or_zero()
    });
    // Direction du rayon par pixel : d = right * xn + up * yn - forward (non normalisé : `entry` n'en a pas besoin).
    let (right, up, forward) = (m_cam.x_axis * tan_x, m_cam.y_axis * tan_y, m_cam.z_axis);
    let ray =
        |px: f64, py: f64| right * (2.0 * px / w_px - 1.0) + up * (1.0 - 2.0 * py / h_px) - forward;
    let sample_px =
        |i: usize, j: usize| (x0 + (i as f64 + 0.5) * step, y0 + (j as f64 + 0.5) * step);

    let mut eligible = vec![false; nx * ny];
    let mut disc = 0usize;
    for j in 0..ny {
        for i in 0..nx {
            let (px, py) = sample_px(i, j);
            if px >= w_px || py >= h_px {
                continue; // le dernier échantillon d'une rangée peut tomber hors de la fenêtre
            }
            let d = ray(px, py);
            let Some(t) = own.entry(d) else { continue };
            disc += 1;
            if blockers.iter().any(|b| b.entry(d).is_some_and(|tb| tb < t)) {
                continue;
            }
            let p = m_body_t * (d * t - own.rel);
            let lit = DVec3::new(p.x / (a * a), p.y / (c * c), p.z / (a * a)).dot(sun_body) > 0.0;
            eligible[j * nx + i] = lit && unmapped_at(mask, p);
        }
    }
    if disc == 0 {
        return None;
    }
    let mut parent: Vec<u32> = (0..(nx * ny) as u32).collect();
    for j in 0..ny {
        for i in 0..nx {
            if !eligible[j * nx + i] {
                continue;
            }
            for (ni, nj) in [(i + 1, j), (i, j + 1)] {
                if ni < nx && nj < ny && eligible[nj * nx + ni] {
                    let (ra, rb) = (
                        find(&mut parent, (j * nx + i) as u32),
                        find(&mut parent, (nj * nx + ni) as u32),
                    );
                    parent[ra.max(rb) as usize] = ra.min(rb);
                }
            }
        }
    }
    // Aire de chaque composante : (racine, échantillons).
    let mut zones: Vec<(u32, usize)> = Vec::new();
    for idx in (0..nx * ny).filter(|&k| eligible[k]) {
        let root = find(&mut parent, idx as u32);
        match zones.iter_mut().find(|z| z.0 == root) {
            Some(z) => z.1 += 1,
            None => zones.push((root, 1)),
        }
    }
    let largest = *zones.iter().max_by_key(|z| z.1)?;
    // Ancre précédente reprojetée (face avant seulement) : sa composante est gardée si elle vaut assez.
    let cam_body = m_body_t * -own.rel;
    let reproject = |dir: DVec3| -> Option<(f64, f64)> {
        let s = 1.0 / ((dir.x * dir.x + dir.z * dir.z) / (a * a) + dir.y * dir.y / (c * c)).sqrt();
        let p = dir * s;
        let n = DVec3::new(p.x / (a * a), p.y / (c * c), p.z / (a * a));
        if n.dot(cam_body - p) <= 0.0 {
            return None;
        }
        let v = m_cam.transpose() * (own.rel + m_body * p);
        (v.z < 0.0).then(|| {
            (
                (v.x / (-v.z * tan_x) * 0.5 + 0.5) * w_px,
                (0.5 - v.y / (-v.z * tan_y) * 0.5) * h_px,
            )
        })
    };
    let cell_of = |(px, py): (f64, f64)| -> Option<usize> {
        let (i, j) = (((px - x0) / step).floor(), ((py - y0) / step).floor());
        (i >= 0.0 && j >= 0.0 && (i as usize) < nx && (j as usize) < ny)
            .then(|| j as usize * nx + i as usize)
    };
    // Ancre précédente reprojetée : un simple repère de continuité, valable (`previous`) seulement sur un échantillon éligible.
    let hint = prefer.and_then(reproject);
    let previous = hint.filter(|&px| cell_of(px).is_some_and(|k| eligible[k]));
    // Zone de l'ancre précédente : celle de l'échantillon éligible le plus proche, à 4 échantillons au plus.
    let near_hint = hint.and_then(|(hx, hy)| {
        let (cx, cy) = ((hx - x0) / step, (hy - y0) / step);
        (0..nx * ny)
            .filter(|&k| eligible[k])
            .map(|k| {
                let (dx, dy) = ((k % nx) as f64 + 0.5 - cx, (k / nx) as f64 + 0.5 - cy);
                (k, dx * dx + dy * dy)
            })
            .filter(|&(_, d2)| d2 <= 16.0)
            .min_by(|p, q| p.1.total_cmp(&q.1))
            .map(|(k, _)| k)
    });
    let kept = near_hint.and_then(|k| {
        let root = find(&mut parent, k as u32);
        zones
            .iter()
            .find(|z| z.0 == root)
            .filter(|z| z.1 as f64 >= KEEP_RATIO * largest.1 as f64)
            .copied()
    });
    let zone = kept.unwrap_or(largest);
    let inside: Vec<bool> = (0..nx * ny)
        .map(|k| eligible[k] && find(&mut parent, k as u32) == zone.0)
        .collect();
    let edge = edge_distance(&inside, nx, ny);
    let best = (0..nx * ny)
        .filter(|&k| inside[k])
        .max_by_key(|&k| edge[k])?;
    // Meilleur point : parmi ceux presque aussi loin du bord, le plus proche de l'ancre précédente (sinon le premier) : sur un
    // anneau, tous se valent, et l'ancre ne doit pas changer de côté d'une image à l'autre.
    let near_best = |k: &usize| inside[*k] && f64::from(edge[*k]) >= 0.9 * f64::from(edge[best]);
    let from = hint.unwrap_or_else(|| sample_px(best % nx, best / nx));
    let best_px = (0..nx * ny)
        .filter(near_best)
        .map(|k| sample_px(k % nx, k / nx))
        .min_by(|p, q| {
            let d = |s: &(f64, f64)| (s.0 - from.0).powi(2) + (s.1 - from.1).powi(2);
            d(p).total_cmp(&d(q))
        })?;
    // Centre de gravité en coordonnées d'échantillon, puis en pixels.
    let (mut sx, mut sy, mut n) = (0.0, 0.0, 0.0);
    for k in (0..nx * ny).filter(|&k| inside[k]) {
        sx += (k % nx) as f64 + 0.5;
        sy += (k / nx) as f64 + 0.5;
        n += 1.0;
    }
    let centroid_px = (x0 + sx / n * step, y0 + sy / n * step);
    let anchor = [
        Some(centroid_px).filter(|&px| cell_of(px).is_some_and(|k| edge[k] >= MIN_EDGE)),
        previous.filter(|&px| {
            cell_of(px).is_some_and(|k| {
                edge[k] >= MIN_EDGE && f64::from(edge[k]) >= KEEP_EDGE_RATIO * f64::from(edge[best])
            })
        }),
    ]
    .into_iter()
    .flatten()
    .next()
    .unwrap_or(best_px);
    // Direction de l'ancre dans le repère du corps : point touché par le rayon qui la traverse.
    let d = ray(anchor.0, anchor.1);
    let t = own.entry(d)?;
    let dir = (m_body_t * (d * t - own.rel)).normalize_or_zero();
    Some(Zone {
        fraction: zone.1 as f64 / disc as f64,
        px: [anchor.0 as f32, anchor.1 as f32],
        dir,
    })
}

/// Crédit de la carte `key` : cellule « Credit » de la ligne de `assets/textures/<key>.ktx2` de `assets/LICENSES.md`.
pub fn source_of(licenses: &str, key: &str) -> Option<String> {
    let needle = format!("assets/textures/{key}.ktx2`");
    licenses
        .lines()
        .filter(|l| l.starts_with('|'))
        .find_map(|line| {
            let cells: Vec<&str> = line.split('|').map(str::trim).collect();
            cells
                .get(1)
                .filter(|first| first.contains(&needle))
                .and_then(|_| cells.get(3))
                .filter(|credit| !credit.is_empty())
                .map(|credit| (*credit).to_owned())
        })
}

struct Entry {
    mask: CoverageMask,
    fraction: f64,
    source: String,
}

/// Cartes partielles chargées : part, source et masque de chaque texture de `MOON_TEXTURES`, lues une fois au démarrage. Une
/// texture absente ou sans zone non cartographiée n'a pas d'entrée : ni ligne, ni libellé, aucun chiffre inventé.
#[derive(Default)]
pub struct MapTable {
    entries: HashMap<String, Entry>,
    by_object: MapCoverages,
    /// (identifiant, clé de texture) des corps à carte partielle de l'image qui a produit `by_object`.
    noted: Vec<(u64, String)>,
}

impl MapTable {
    /// Lit les masques de `textures_dir` ; `licenses` : texte de `assets/LICENSES.md` (sources).
    pub fn load(textures_dir: &Path, licenses: &str) -> Self {
        let entries = MOON_TEXTURES
            .iter()
            .filter(|t| t.partial)
            .filter_map(|t| {
                let mask = load_coverage(textures_dir, t.key)?;
                let fraction = mask.mapped_fraction();
                (fraction < 1.0).then(|| {
                    (
                        t.key.to_owned(),
                        Entry {
                            mask,
                            fraction,
                            source: source_of(licenses, t.key).unwrap_or_default(),
                        },
                    )
                })
            })
            .collect();
        Self {
            entries,
            ..Self::default()
        }
    }

    /// Relie les corps de l'image à leur carte (`BodyDraw::key` est l'identifiant de l'objet, `material` la clé de texture). La
    /// table suit l'image : un corps disparu, ou rechargé avec un autre matériau, change ou quitte la table. Rien n'est alloué
    /// tant que la liste des corps à carte partielle ne change pas.
    pub fn note_bodies(&mut self, bodies: &[BodyDraw]) {
        let mut mapped = bodies
            .iter()
            .filter(|b| self.entries.contains_key(&b.material.0));
        let mut same = true;
        let mut count = 0;
        for (noted, body) in self.noted.iter().zip(mapped.by_ref()) {
            same &= noted.0 == body.key && noted.1 == body.material.0;
            count += 1;
        }
        if same && count == self.noted.len() && mapped.next().is_none() {
            return;
        }
        self.noted.clear();
        self.by_object.clear();
        for body in bodies {
            if let Some(entry) = self.entries.get(&body.material.0) {
                self.noted.push((body.key, body.material.0.clone()));
                self.by_object.insert(
                    ObjectId(body.key),
                    MapCoverage {
                        mapped_fraction: entry.fraction,
                        source: entry.source.clone(),
                    },
                );
            }
        }
    }

    /// Ce que le panneau affiche (`UiView::map_coverages`).
    pub fn coverages(&self) -> &MapCoverages {
        &self.by_object
    }

    /// Table de masques déjà construits (tests) : `(clé de texture, masque, part, source)`.
    pub fn from_entries(entries: Vec<(String, CoverageMask, f64, String)>) -> Self {
        Self {
            entries: entries
                .into_iter()
                .map(|(key, mask, fraction, source)| {
                    (
                        key,
                        Entry {
                            mask,
                            fraction,
                            source,
                        },
                    )
                })
                .collect(),
            ..Self::default()
        }
    }
}

/// Libellés « non cartographié » affichés, d'une image à la suivante (hystérésis).
#[derive(Default)]
pub struct UnmappedTracker {
    /// Corps dont le libellé était affiché : (identifiant, matériau, direction de l'ancre dans le repère du corps).
    shown: Vec<(u64, String, DVec3)>,
}

impl UnmappedTracker {
    /// Ancres des libellés de cette image. Les corps sans carte partielle ne coûtent rien.
    pub fn update(
        &mut self,
        view: &ScreenView<'_>,
        bodies: &[BodyDraw],
        table: &MapTable,
    ) -> Vec<MarkerAnchor> {
        let mut shown = Vec::new();
        let mut anchors = Vec::new();
        for body in bodies {
            let Some(entry) = table.entries.get(&body.material.0) else {
                continue;
            };
            // Un corps rechargé avec le même identifiant et un autre matériau repart de zéro.
            let before = self
                .shown
                .iter()
                .find(|s| s.0 == body.key && s.1 == body.material.0)
                .map(|s| s.2);
            let zone = largest_unmapped_zone(view, body, bodies, &entry.mask, before);
            if let Some(zone) = zone.filter(|z| is_shown(before.is_some(), z.fraction)) {
                shown.push((body.key, body.material.0.clone(), zone.dir));
                anchors.push(MarkerAnchor {
                    id: ObjectId(body.key),
                    px: zone.px,
                });
            }
        }
        self.shown = shown;
        anchors
    }
}
