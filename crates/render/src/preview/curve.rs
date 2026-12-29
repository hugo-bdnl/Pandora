//! Géométrie de l'aperçu, en f64 et sans GPU : interpolation de la ligne fournie, découpage jusqu'à `TOLERANCE_PX`,
//! coupe par le plan proche et les bords du champ, projection en pixels.

use glam::{DMat3, DQuat, DVec3};

use crate::depth::NEAR_M;

/// Écart maximal admis entre la courbe interpolée et les segments dessinés (pixels).
pub const TOLERANCE_PX: f64 = 0.25;
/// Période du pointillé (pixels) : la phase est repliée sur elle pour rester précise en f32.
pub const DASH_PERIOD_PX: f64 = 15.0;
/// Marge (pixels) gardée hors du champ pour que l'épaisseur du trait ne soit pas rognée au bord.
const EDGE_MARGIN_PX: f64 = 8.0;
/// Nombre de segments de départ : des points fournis sont sautés tant que la tolérance à l'écran le permet.
const BASE_SEGMENTS: usize = 128;
/// Profondeur de découpage maximale (bien en deçà de 10^-9 de l'intervalle entre deux points).
const MAX_DEPTH: u32 = 38;
/// Borne du nombre de segments dessinés : au-delà, les segments restants ne sont plus découpés.
pub const MAX_SEGMENTS: usize = 16_384;
/// En deçà, les points sont reliés tels quels : l'interpolation à six points n'a pas de sens.
const MIN_INTERPOLATED_POINTS: usize = 8;

/// Segment à l'écran : extrémités en pixels (origine en haut à gauche), profondeur reverse-Z de chacune et abscisse
/// curviligne (pixels, repliée) du début.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Segment {
    pub a_px: [f64; 2],
    pub b_px: [f64; 2],
    pub depth: [f64; 2],
    pub dash_start_px: f64,
}

/// Caméra de la projection : rotation monde -> vue, demi-ouvertures et taille de la cible.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lens {
    pub to_view: DMat3,
    pub tan_x: f64,
    pub tan_y: f64,
    pub size_px: [f64; 2],
    /// Demi-ouvertures élargies de la marge de bord.
    wide: [f64; 2],
    /// Norme du gradient des cinq plans : convertit une marge métrique.
    norms: [f64; 5],
}

impl Lens {
    pub fn new(orientation: DQuat, fov_y_rad: f64, size_px: [u32; 2]) -> Self {
        let size = [f64::from(size_px[0].max(1)), f64::from(size_px[1].max(1))];
        let tan_y = (fov_y_rad * 0.5).tan();
        let tan_x = tan_y * size[0] / size[1];
        let wide = [
            tan_x * (1.0 + 2.0 * EDGE_MARGIN_PX / size[0]),
            tan_y * (1.0 + 2.0 * EDGE_MARGIN_PX / size[1]),
        ];
        let (nx, ny) = (wide[0].hypot(1.0), wide[1].hypot(1.0));
        Self {
            to_view: DMat3::from_quat(orientation.conjugate()),
            tan_x,
            tan_y,
            size_px: size,
            wide,
            norms: [1.0, nx, nx, ny, ny],
        }
    }

    /// Pixel d'un point du repère vue situé devant la caméra.
    pub fn to_px(&self, v: DVec3) -> [f64; 2] {
        let w = -v.z;
        [
            (v.x / (w * self.tan_x) * 0.5 + 0.5) * self.size_px[0],
            (0.5 - v.y / (w * self.tan_y) * 0.5) * self.size_px[1],
        ]
    }

    /// Distances signées (positives à l'intérieur, non normalisées) aux cinq plans : proche, puis les quatre bords.
    fn inside(&self, v: DVec3) -> [f64; 5] {
        let [tx, ty] = self.wide;
        let w = -v.z;
        [
            w - f64::from(NEAR_M),
            w * tx - v.x,
            w * tx + v.x,
            w * ty - v.y,
            w * ty + v.y,
        ]
    }

    /// Vrai si le segment, élargi de `margin_m`, est entièrement du mauvais côté d'un même plan.
    fn outside(&self, a: DVec3, b: DVec3, margin_m: f64) -> bool {
        let (fa, fb) = (self.inside(a), self.inside(b));
        (0..5).any(|i| {
            let limit = -margin_m * self.norms[i];
            fa[i] < limit && fb[i] < limit
        })
    }

    /// Partie du segment à l'intérieur du champ (coupe de Cyrus-Beck en repère vue).
    pub fn clip(&self, a: DVec3, b: DVec3) -> Option<(DVec3, DVec3)> {
        let (fa, fb) = (self.inside(a), self.inside(b));
        let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
        for i in 0..5 {
            if fa[i] < 0.0 && fb[i] < 0.0 {
                return None;
            }
            if fa[i] < 0.0 {
                t0 = t0.max(fa[i] / (fa[i] - fb[i]));
            } else if fb[i] < 0.0 {
                t1 = t1.min(fa[i] / (fa[i] - fb[i]));
            }
        }
        if t0 >= t1 {
            return None;
        }
        // La coupe part de l'extrémité la plus proche du point cherché : pas de perte de chiffres sur un long segment.
        let at = |t: f64| {
            if t <= 0.5 {
                a + (b - a) * t
            } else {
                b + (a - b) * (1.0 - t)
            }
        };
        Some((at(t0), at(t1)))
    }
}

/// Inverses des dénominateurs de Lagrange aux nœuds 0 à 5.
const INVERSE_DENOMINATORS: [f64; 6] = [
    -1.0 / 120.0,
    1.0 / 24.0,
    -1.0 / 12.0,
    1.0 / 12.0,
    -1.0 / 24.0,
    1.0 / 120.0,
];

/// Point de la courbe entre les points `i` et `i + 1` d'une boucle (`i < n`, `t` dans [0 ; 1]) : Lagrange à six
/// points en l'indice, donc exact à l'arrondi près pour une ellipse échantillonnée régulièrement.
pub fn interpolate(points: &[[f64; 3]], i: usize, t: f64) -> DVec3 {
    let n = points.len();
    // Indice `i + k - 2` replié, sans division.
    let at = |k: usize| {
        let mut j = i + n + k - 2;
        while j >= n {
            j -= n;
        }
        DVec3::from_array(points[j])
    };
    let straight = at(2).lerp(at(3), t);
    if n < MIN_INTERPOLATED_POINTS {
        return straight;
    }
    let x = t + 2.0;
    let d = [x, x - 1.0, x - 2.0, x - 3.0, x - 4.0, x - 5.0];
    // Produits des (x - m) avant et après chaque nœud.
    let before = [
        1.0,
        d[0],
        d[0] * d[1],
        d[0] * d[1] * d[2],
        d[0] * d[1] * d[2] * d[3],
        d[0] * d[1] * d[2] * d[3] * d[4],
    ];
    let after = [
        d[5] * d[4] * d[3] * d[2] * d[1],
        d[5] * d[4] * d[3] * d[2],
        d[5] * d[4] * d[3],
        d[5] * d[4],
        d[5],
        1.0,
    ];
    let mut p = DVec3::ZERO;
    for k in 0..6 {
        // Relatif à la corde : les grandes coordonnées ne s'annulent pas entre elles.
        p += (at(k) - straight) * (before[k] * after[k] * INVERSE_DENOMINATORS[k]);
    }
    straight + p
}

struct Walk<'a> {
    lens: &'a Lens,
    points: &'a [[f64; 3]],
    closed: bool,
    /// Centre de l'orbite relatif à la caméra, repère monde.
    centre_m: DVec3,
    dash_px: f64,
    out: &'a mut Vec<Segment>,
}

impl Walk<'_> {
    fn view(&self, p: DVec3) -> DVec3 {
        self.lens.to_view * (self.centre_m + p)
    }

    /// Point de la courbe à l'abscisse `u` en indices (au-delà de `n` : la boucle recommence).
    fn at(&self, u: f64) -> DVec3 {
        let i = u as usize;
        let t = u - i as f64;
        let i = i % self.points.len();
        if t == 0.0 {
            DVec3::from_array(self.points[i])
        } else if !self.closed && (i < 2 || i + 3 >= self.points.len()) {
            // Bout d'une ligne ouverte : pas six points autour, corde droite.
            DVec3::from_array(self.points[i]).lerp(DVec3::from_array(self.points[i + 1]), t)
        } else {
            interpolate(self.points, i, t)
        }
    }

    fn split(&mut self, u: [f64; 2], end: [DVec3; 2], depth: u32) {
        // Entre deux points éloignés, le milieu est un point fourni : ni interpolation ni écart.
        let half = 0.5 * (u[0] + u[1]);
        let middle_u = if u[1] - u[0] > 1.0 {
            half.floor()
        } else {
            half
        };
        let middle = self.view(self.at(middle_u));
        let chord = end[1] - end[0];
        let length = chord.length();
        let off = middle - end[0];
        let sagitta = if length > 0.0 {
            off.cross(chord).length() / length
        } else {
            off.length()
        };
        if depth < MAX_DEPTH
            && self.out.len() < MAX_SEGMENTS
            && !self.lens.outside(end[0], end[1], 2.0 * sagitta)
        {
            // Distance de la caméra au plus proche point du segment : taille d'un pixel à cet endroit.
            let s = if length > 0.0 {
                (-end[0].dot(chord) / (length * length)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let distance = ((end[0] + chord * s).length() - 2.0 * sagitta).max(f64::from(NEAR_M));
            let pixel_m = 2.0 * self.lens.tan_y / self.lens.size_px[1] * distance;
            if sagitta > TOLERANCE_PX * pixel_m {
                self.split([u[0], middle_u], [end[0], middle], depth + 1);
                self.split([middle_u, u[1]], [middle, end[1]], depth + 1);
                return;
            }
        }
        self.emit(end[0], end[1]);
    }

    fn emit(&mut self, a: DVec3, b: DVec3) {
        let Some((a, b)) = self.lens.clip(a, b) else {
            return;
        };
        let (a_px, b_px) = (self.lens.to_px(a), self.lens.to_px(b));
        let (dx, dy) = (b_px[0] - a_px[0], b_px[1] - a_px[1]);
        let length = (dx * dx + dy * dy).sqrt();
        if !length.is_finite() {
            return;
        }
        let near = f64::from(NEAR_M);
        self.out.push(Segment {
            a_px,
            b_px,
            depth: [near / -a.z, near / -b.z],
            dash_start_px: self.dash_px,
        });
        self.dash_px += length;
        if self.dash_px >= DASH_PERIOD_PX {
            self.dash_px %= DASH_PERIOD_PX;
        }
    }
}

/// Segments à dessiner pour la ligne `points` (relative à `centre_from_camera_m`), ajoutés à `out` après l'avoir vidé.
/// `closed` : une boucle, le dernier point rejoint le premier ; sinon une ligne ouverte, qui s'arrête à ses extrémités.
/// Le pointillé part du point le plus proche de `anchor_m` (relatif au centre), pour ne pas glisser près de l'astre.
/// Une ligne de moins de deux points, ou qui contient une valeur non finie, ne dessine rien.
pub fn tessellate(
    lens: &Lens,
    centre_from_camera_m: DVec3,
    points: &[[f64; 3]],
    closed: bool,
    anchor_m: DVec3,
    out: &mut Vec<Segment>,
) {
    out.clear();
    // Le dernier point peut répéter le premier : la boucle est fermée de toute façon.
    let points = match points {
        [first, .., last] if closed && first == last => &points[..points.len() - 1],
        _ => points,
    };
    if points.len() < 2 || points.iter().flatten().any(|v| !v.is_finite()) {
        return;
    }
    let start = points
        .iter()
        .enumerate()
        .map(|(i, &p)| (i, DVec3::from_array(p).distance_squared(anchor_m)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(0, |(i, _)| i);
    let n = points.len();
    let mut run = |points: &[[f64; 3]], start: usize, count: usize| {
        let mut walk = Walk {
            lens,
            points,
            closed,
            centre_m: centre_from_camera_m,
            dash_px: 0.0,
            out,
        };
        let stride = (n / BASE_SEGMENTS).max(1);
        let mut from = walk.view(DVec3::from_array(points[start]));
        for k in (0..count).step_by(stride) {
            let next = (k + stride).min(count);
            let to = walk.view(DVec3::from_array(points[(start + next) % n]));
            walk.split([(start + k) as f64, (start + next) as f64], [from, to], 0);
            from = to;
        }
    };
    if closed {
        run(points, start, n);
    } else {
        // Deux bras depuis l'astre : le pointillé part de lui dans les deux sens.
        let reversed: Vec<[f64; 3]> = points.iter().rev().copied().collect();
        run(points, start, n - 1 - start);
        run(&reversed, n - 1 - start, start);
    }
}

#[cfg(test)]
#[path = "curve_tests.rs"]
mod tests;
