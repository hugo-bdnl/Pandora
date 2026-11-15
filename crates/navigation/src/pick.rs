//! Sélection par clic (CPU), objets (lot U2b, plan U2 § 2.4). Fonction pure.
//!
//! La projection et le diamètre apparent recopient en f64 `render::markers::{project_to_px, apparent_diameter_px}`
//! (`navigation` ne dépend pas de `render`) ; un test d'`app` contrôle l'égalité des constantes.

use pandora_coords::{CameraView, UniversePos};
use pandora_model::ObjectId;

use crate::rig::NavTarget;

/// Seuil de marqueur (px), égal à `render::markers::MARKER_THRESHOLD_PX` (EF-11).
pub const MARKER_THRESHOLD_PX: f64 = 2.0;
/// Rayon de prise minimal (px), égal à `render::markers::MARKER_HALF_PX`.
pub const MARKER_PICK_RADIUS_PX: f64 = 8.0;

/// Un candidat : centre projeté, rayon apparent et distance à la caméra.
struct Candidate {
    id: ObjectId,
    dist_px: f64,
    reach_px: f64,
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
    Some(Candidate {
        id: t.id,
        dist_px: (centre[0] - click[0]).hypot(centre[1] - click[1]),
        reach_px: disc_px.max(MARKER_PICK_RADIUS_PX),
        disc_px,
        distance_m,
    })
}

/// Objet sous le clic dans l'image `view`, `None` sinon. `click_px` et `viewport_px` en pixels physiques.
///
/// Priorité : (1) les disques de diamètre apparent d'au moins `MARKER_THRESHOLD_PX` qui contiennent le clic, le plus
/// proche de la caméra (occultation) ; (2) sinon, parmi les corps dont le centre est à moins de
/// `max(rayon apparent, MARKER_PICK_RADIUS_PX)` du clic (marqueur, EF-11), le centre le plus proche à l'écran.
/// Égalité : plus petit `ObjectId`. Clic, fenêtre ou vue invalides : `None`.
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
    let all: Vec<Candidate> = targets
        .iter()
        .filter(|t| crate::limits::is_valid_target(t))
        .filter_map(|t| candidate(view, viewport_px, click, t))
        .collect();
    let by_depth = |a: &&Candidate, b: &&Candidate| {
        a.distance_m.total_cmp(&b.distance_m).then(a.id.cmp(&b.id))
    };
    let by_centre =
        |a: &&Candidate, b: &&Candidate| a.dist_px.total_cmp(&b.dist_px).then(a.id.cmp(&b.id));
    all.iter()
        .filter(|c| 2.0 * c.disc_px >= MARKER_THRESHOLD_PX && c.dist_px <= c.disc_px)
        .min_by(by_depth)
        .or_else(|| {
            all.iter()
                .filter(|c| c.dist_px <= c.reach_px)
                .min_by(by_centre)
        })
        .map(|c| c.id)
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
