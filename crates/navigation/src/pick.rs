//! Sélection par clic (CPU), objets (lot U2b, plan U2 § 2.4). Fonction pure.
//!
//! La projection et le diamètre apparent recopient en f64 `render::markers::{project_to_px, apparent_diameter_px}`
//! (`navigation` ne dépend pas de `render`) ; un test d'`app` contrôle l'égalité des constantes.

use glam::DVec3;
use pandora_coords::{CameraView, UniversePos};
use pandora_model::ObjectId;

use crate::oblate::Oblate;
use crate::rig::NavTarget;

/// Seuil de marqueur (px), égal à `render::markers::MARKER_THRESHOLD_PX` (EF-11).
pub const MARKER_THRESHOLD_PX: f64 = 2.0;
/// Rayon de prise minimal (px), égal à `render::markers::MARKER_HALF_PX`.
pub const MARKER_PICK_RADIUS_PX: f64 = 8.0;

/// Écart (px) sous lequel un marqueur et un centre de disque sont à égalité : le marqueur gagne (un marqueur aligné sur le
/// centre du disque derrière lequel il passe, ou en jeu sur le bruit de l'arrondi f32 de la projection).
const TIE_PX: f64 = 0.5;

/// Un candidat : centre projeté, rayon apparent et distance à la caméra.
struct Candidate {
    id: ObjectId,
    dist_px: f64,
    /// Le clic est dans le disque du corps : cercle de rayon `disc_px` pour une sphère, silhouette de l'ellipsoïde dessiné
    /// (rayon du clic contre l'ellipsoïde) pour un corps aplati.
    covers: bool,
    disc_px: f64,
    distance_m: f64,
}

/// Centre projeté (px, origine en haut à gauche) et distance (m), comme `render::markers::project_to_px`.
fn project(view: &CameraView, t: &NavTarget, viewport_px: [u32; 2]) -> Option<([f64; 2], f64)> {
    let delta = UniversePos::delta_m(view.position, t.position);
    let v = view.orientation.conjugate() * delta;
    let tan_y = (view.fov_y_rad * 0.5).tan();
    if !(v.z < 0.0 && tan_y.is_finite() && tan_y > 0.0) {
        return None;
    }
    let (w, h) = (f64::from(viewport_px[0]), f64::from(viewport_px[1]));
    let tan_x = tan_y * w / h;
    let x = (v.x / (-v.z * tan_x) * 0.5 + 0.5) * w;
    let y = (0.5 - v.y / (-v.z * tan_y) * 0.5) * h;
    (x.is_finite() && y.is_finite()).then(|| ([x, y], delta.length()))
}

/// Rayon apparent (px) d'un disque centré, comme `render::markers::apparent_diameter_px` (diamètre / 2) ; infini si
/// la caméra est dans la sphère.
fn disc_radius_px(view: &CameraView, t: &NavTarget, distance_m: f64, height_px: u32) -> f64 {
    if distance_m <= t.radius_m {
        return f64::INFINITY;
    }
    let tan_alpha = t.radius_m / (distance_m * distance_m - t.radius_m * t.radius_m).sqrt();
    0.5 * f64::from(height_px) * tan_alpha / (view.fov_y_rad * 0.5).tan()
}

fn candidate(
    view: &CameraView,
    viewport_px: [u32; 2],
    click: [f64; 2],
    t: &NavTarget,
) -> Option<Candidate> {
    let (centre, distance_m) = project(view, t, viewport_px)?;
    let disc_px = disc_radius_px(view, t, distance_m, viewport_px[1]);
    if disc_px.is_nan() {
        return None;
    }
    let dist_px = (centre[0] - click[0]).hypot(centre[1] - click[1]);
    let covers = match crate::limits::oblate_of(t) {
        Some(shape) => ray_hits_ellipsoid(view, viewport_px, click, t, &shape),
        None => dist_px <= disc_px,
    };
    Some(Candidate {
        id: t.id,
        dist_px,
        covers,
        disc_px,
        distance_m,
    })
}

/// Étirement qui ramène l'ellipsoïde (axe polaire `c`, équatorial `a`) à la sphère de rayon `a` : `v + (a / c - 1) (v . pôle) pôle`.
/// Une application affine garde les droites et leur ordre : tout test droite-sphère s'y transpose tel quel.
fn flatten_stretch(shape: &Oblate) -> f64 {
    shape.equatorial_m / shape.polar_m - 1.0
}

fn stretched(v: DVec3, pole: DVec3, stretch: f64) -> DVec3 {
    v + pole * (stretch * v.dot(pole))
}

/// Rayon (m) et étirement du corps `t` tel que dessiné : l'ellipsoïde affiché s'il est aplati, la sphère `radius_m` sinon.
fn drawn_geometry(t: &NavTarget) -> (f64, f64, DVec3) {
    match crate::limits::oblate_of(t) {
        Some(shape) => (shape.equatorial_m, flatten_stretch(&shape), shape.pole),
        None => (t.radius_m, 0.0, DVec3::Y),
    }
}

/// Le rayon de visée du pixel `click` traverse-t-il l'ellipsoïde dessiné de `t` ? Même construction que `sphere.wgsl`.
fn ray_hits_ellipsoid(
    view: &CameraView,
    viewport_px: [u32; 2],
    click: [f64; 2],
    t: &NavTarget,
    shape: &Oblate,
) -> bool {
    let (w, h) = (f64::from(viewport_px[0]), f64::from(viewport_px[1]));
    let tan_y = (view.fov_y_rad * 0.5).tan();
    let tan_x = tan_y * w / h;
    let camera_dir = DVec3::new(
        (click[0] / w - 0.5) * 2.0 * tan_x,
        (0.5 - click[1] / h) * 2.0 * tan_y,
        -1.0,
    );
    let dir = view.orientation * camera_dir;
    let stretch = flatten_stretch(shape);
    let (d, c) = (
        stretched(dir, shape.pole, stretch),
        stretched(
            UniversePos::delta_m(view.position, t.position),
            shape.pole,
            stretch,
        ),
    );
    let along = c.dot(d) / d.length_squared();
    along > 0.0 && (c - d * along).length_squared() < shape.equatorial_m * shape.equatorial_m
}

/// Vrai si le corps `id`, centré en `position`, est caché par un autre corps : le segment caméra-centre traverse la
/// sphère affichée (`radius_m`, échelle comprise) d'un autre corps, sans que le centre soit dans cette sphère. Même
/// critère que `render::markers::is_occluded` (un test d'`app` les confronte), en f64 par soustraction vectorielle.
fn is_hidden(
    view: &CameraView,
    id: ObjectId,
    position: UniversePos,
    targets: &[NavTarget],
) -> bool {
    let to_point = UniversePos::delta_m(view.position, position);
    targets.iter().filter(|b| b.id != id).any(|b| {
        // Dans l'espace étiré du corps `b`, son ellipsoïde est une sphère de rayon `a` : même test que le rendu.
        let (a, stretch, pole) = drawn_geometry(b);
        let to_body = stretched(
            UniversePos::delta_m(view.position, b.position),
            pole,
            stretch,
        );
        let to_point = stretched(to_point, pole, stretch);
        let distance = to_point.length();
        if distance <= 0.0 {
            return false;
        }
        let along = to_point / distance;
        let s = to_body.dot(along);
        let r2 = a * a;
        if s <= 0.0 || (to_point - to_body).length_squared() < r2 {
            return false;
        }
        let transverse_sq = (to_body - along * s).length_squared();
        transverse_sq < r2 && s - (r2 - transverse_sq).sqrt() < distance
    })
}

/// Objet sous le clic dans l'image `view`, `None` sinon. `click_px` et `viewport_px` en pixels physiques.
///
/// Deux sortes de candidats (EF-10, EF-11, CA-133) :
/// - le **marqueur** : corps de diamètre apparent inférieur à `MARKER_THRESHOLD_PX`, dont le centre est à moins de
///   `MARKER_PICK_RADIUS_PX` du clic et que aucun autre corps ne cache ;
/// - le **disque** : corps d'au moins `MARKER_THRESHOLD_PX` dont le disque contient le clic ; le plus proche de la caméra
///   l'emporte (occultation).
///
/// Quand les deux existent, le marqueur l'emporte si son centre est au moins aussi proche du clic que le centre du disque
/// (un marqueur devant un disque est prioritaire, CA-133) ; sinon le disque : un clic au centre de Jupiter sélectionne
/// Jupiter même si une lune est à 5 px. Un marqueur reste donc toujours sélectionnable en cliquant sur son centre, et sur
/// toute sa prise du côté opposé au centre du disque ; entre les deux (cas ambigu), le plus proche du clic gagne.
/// Sans marqueur ni disque touché, un petit corps résolu non caché garde sa prise de `MARKER_PICK_RADIUS_PX`. Un marqueur
/// caché n'est jamais pris, même à côté du limbe qui le cache. Égalité : plus petit `ObjectId`. Clic, fenêtre ou vue
/// invalides : `None`.
pub fn pick(
    view: &CameraView,
    viewport_px: [u32; 2],
    click_px: [f32; 2],
    targets: &[NavTarget],
) -> Option<ObjectId> {
    let click = click_px.map(f64::from);
    if viewport_px.contains(&0) || !click.iter().all(|c| c.is_finite()) {
        return None;
    }
    let all: Vec<(Candidate, &NavTarget)> = targets
        .iter()
        .filter(|t| crate::limits::is_valid_target(t))
        .filter_map(|t| candidate(view, viewport_px, click, t).map(|c| (c, t)))
        .collect();
    let by_depth = |a: &&Candidate, b: &&Candidate| {
        a.distance_m.total_cmp(&b.distance_m).then(a.id.cmp(&b.id))
    };
    let by_centre =
        |a: &&Candidate, b: &&Candidate| a.dist_px.total_cmp(&b.dist_px).then(a.id.cmp(&b.id));
    let is_marker = |c: &Candidate| 2.0 * c.disc_px < MARKER_THRESHOLD_PX;
    let visible = |c: &Candidate, t: &NavTarget| !is_hidden(view, c.id, t.position, targets);
    let marker = all
        .iter()
        .filter(|(c, t)| is_marker(c) && c.dist_px <= MARKER_PICK_RADIUS_PX && visible(c, t))
        .map(|(c, _)| c)
        .min_by(by_centre);
    let disc = all
        .iter()
        .map(|(c, _)| c)
        .filter(|c| !is_marker(c) && c.covers)
        .min_by(by_depth);
    match (marker, disc) {
        (Some(m), Some(d)) => Some(if m.dist_px <= d.dist_px + TIE_PX {
            m.id
        } else {
            d.id
        }),
        (Some(c), None) | (None, Some(c)) => Some(c.id),
        (None, None) => all
            .iter()
            .filter(|(c, t)| c.dist_px <= MARKER_PICK_RADIUS_PX && visible(c, t))
            .map(|(c, _)| c)
            .min_by(by_centre)
            .map(|c| c.id),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thresholds_match_the_renderer() {
        assert_eq!(MARKER_THRESHOLD_PX, 2.0);
        assert_eq!(MARKER_PICK_RADIUS_PX, 8.0);
    }
}
