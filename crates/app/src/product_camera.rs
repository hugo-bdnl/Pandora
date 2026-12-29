//! Logique caméra du produit (lot U1) : cibles de navigation, vue de départ sur la Terre (D67), altitude et mode
//! affichés. Fonctions pures, testées ici ; `product.rs` les branche.

use std::collections::HashSet;

use pandora_coords::{CameraView, DEFAULT_FOV_Y_RAD, UniversePos, glam::DQuat, glam::DVec3};
use pandora_model::galactic::solar_system_origin;
use pandora_model::{ObjectId, Selection};
use pandora_navigation::{
    CameraMode, CameraModeRequest, CameraRig, ECLIPTIC_NORTH_ICRF, NavTarget, min_altitude_m,
};
use pandora_scenario::ViewState;
use pandora_world::{FrameState, ObjectSample};

use pandora_render::LightSource;
use pandora_render::light::dominant;

use crate::bridge::{ShapeTable, render_emission};
use crate::dispatch::CameraAction;
use crate::visitor_scene::FRAMING_RADIUS_M;

/// Distance de la vue provisoire à l'origine (m), regard vers l'origine : gardée jusqu'à la première image qui
/// contient la Terre (la vue de départ est alors posée par `initial_rig`).
const INITIAL_CAMERA_DISTANCE_M: f64 = 4.0e11;

/// Vue provisoire : à `INITIAL_CAMERA_DISTANCE_M` de l'origine du système solaire, regard vers l'origine. Les positions
/// sont exprimées dans l'univers (origine : Sgr A*, ADR-0013) : elle est posée relativement à cette origine.
pub(crate) fn provisional_view() -> Result<CameraView, String> {
    Ok(CameraView::looking_along(
        solar_system_origin()
            .try_add(DVec3::new(INITIAL_CAMERA_DISTANCE_M, 0.0, 0.0))
            .map_err(|e| e.to_string())?,
        DVec3::NEG_X,
        DVec3::Z,
        DEFAULT_FOV_Y_RAD,
    ))
}

/// Journalise une fois par objet un rayon invalide (la caméra l'ignore).
pub(crate) fn warn_invalid_once(warned: &mut HashSet<ObjectId>, invalid: &[ObjectId]) {
    for id in invalid {
        if warned.insert(*id) {
            log::warn!("caméra : objet {id:?} de rayon invalide, ignoré");
        }
    }
}

/// Identifiant Horizons de la Terre (JPL), repère de la vue de départ ; `min_altitude_m` de `navigation` le connaît aussi.
const EARTH_HORIZONS_ID: &str = "399";
/// Angle entre la direction du Soleil et celle de la caméra, vus de la Terre (plan U1, Q3 A) : 30° côté jour.
const INITIAL_SUN_ANGLE_RAD: f64 = std::f64::consts::FRAC_PI_6;
/// Demi-angle sous lequel on voit le centre à la limite du disque de la Terre au départ : `fov / 6` = 10° (plan U1,
/// Q3 A : la Terre occupe environ le tiers de la hauteur de l'écran).
const INITIAL_EARTH_ANGLE_RAD: f64 = DEFAULT_FOV_Y_RAD / 6.0;

/// Cibles de la caméra : les objets de rayon fini et > 0 seulement ; les autres sont rendus à part pour être
/// journalisés (la caméra les ignorerait de toute façon, sans bruit).
///
/// Le rayon d'une cible est le rayon **affiché** : `radius_m × radius_scale` (le rendu agrandit chaque corps autour de
/// son centre, `displayed_radius_m`). `min_altitude_m` (D39) reste calculé sur le rayon réel. Tout corps émissif est une
/// source de lumière (ADR-0031) : le suivi (D66) part de la plus proche de la cible.
pub fn nav_targets(state: &FrameState, radius_scale: f64) -> (Vec<NavTarget>, Vec<ObjectId>) {
    nav_targets_with(state, radius_scale, &ShapeTable::default())
}

/// Comme `nav_targets`, avec la forme aplatie des corps (lot 3c d'E1.2, § 4.2, `TOL-78` (b)). Un corps aplati porte son
/// ellipsoïde AFFICHÉ (demi-axes de la table de formes, échelle d'affichage comprise ; pôle du rendu `orientation * Y`) : la
/// caméra mesure son altitude depuis cet ellipsoïde, et l'altitude minimale est 0,1 rayon ÉQUATORIAL réel (la Terre : 400 km,
/// D39), au pôle comme à l'équateur. Le rayon de la cible reste le rayon affiché du rendu (`radius_m × radius_scale`) :
/// la sélection et l'occultation voient les mêmes disques que lui (les ellipses : `pick`).
pub fn nav_targets_with(
    state: &FrameState,
    radius_scale: f64,
    shapes: &ShapeTable,
) -> (Vec<NavTarget>, Vec<ObjectId>) {
    // Un visiteur réel n'a pas de rayon mesuré : la caméra le cadre sur un rayon de convention.
    let radius = |o: &ObjectSample| {
        if o.radius_m == 0.0 && pandora_ui::visitor::is_real_id(o.id.0) {
            FRAMING_RADIUS_M
        } else {
            o.radius_m
        }
    };
    let (valid, invalid): (Vec<&ObjectSample>, Vec<&ObjectSample>) = state
        .objects
        .iter()
        .partition(|o| radius(o).is_finite() && radius(o) > 0.0);
    let targets = valid
        .into_iter()
        .map(|o| {
            let real = shapes.shape_of_object(o);
            let drawn = real.map(|s| s.scaled(radius_scale));
            NavTarget {
                id: o.id,
                position: o.position,
                radius_m: radius(o) * radius_scale,
                min_altitude_m: min_altitude_m(
                    o.horizons_id.as_deref(),
                    real.map_or_else(|| radius(o), |s| s.equatorial_m),
                ),
                is_light_source: render_emission(o).is_some(),
                shape: drawn.map(|s| pandora_navigation::Oblate {
                    equatorial_m: s.equatorial_m,
                    polar_m: s.polar_m(),
                    pole: o.orientation * DVec3::Y,
                }),
            }
        })
        .collect();
    (targets, invalid.into_iter().map(|o| o.id).collect())
}

/// Position de la source qui éclaire le plus `receiver`, `None` sans corps émissif.
fn dominant_position(state: &FrameState, receiver: UniversePos) -> Option<UniversePos> {
    let lights: Vec<LightSource> = state
        .objects
        .iter()
        .filter_map(|o| {
            let emission = render_emission(o)?;
            Some(LightSource::new(o.id.0, o.position, o.radius_m, &emission))
        })
        .collect();
    dominant(&lights, receiver).map(|i| lights[i].position)
}

/// Caméra de départ (Q3 A, D67) : en orbite autour de la Terre, du côté du Soleil tourné de 30° autour du nord de
/// l'écliptique, à `R / tan(10°)` du centre, regard vers la Terre. `None` sans Terre dans l'image (ou position
/// inutilisable, rayon de la Terre non fini ou <= 0) : l'appelant garde alors la vue provisoire. La distance se base
/// sur le rayon affiché (`radius_scale`).
pub fn initial_rig(state: &FrameState, radius_scale: f64) -> Option<CameraRig> {
    let earth = state
        .objects
        .iter()
        .find(|o| o.horizons_id.as_deref() == Some(EARTH_HORIZONS_ID))?;
    // Source dominante de la Terre, comme le rendu. Sans corps émissif, la scène est noire : l'origine du système solaire
    // ne sert alors qu'à choisir un point de vue.
    let sun = dominant_position(state, earth.position).unwrap_or_else(solar_system_origin);
    let to_sun = UniversePos::delta_m(earth.position, sun);
    // Soleil confondu avec la Terre (donnée aberrante) : direction de repli, l'axe X de l'ICRF.
    let to_sun = to_sun.try_normalize().unwrap_or(DVec3::X);
    let side = DQuat::from_axis_angle(ECLIPTIC_NORTH_ICRF, INITIAL_SUN_ANGLE_RAD) * to_sun;
    if !(earth.radius_m.is_finite() && earth.radius_m > 0.0) {
        return None;
    }
    let distance_m = earth.radius_m * radius_scale / INITIAL_EARTH_ANGLE_RAD.tan();
    let position = earth.position.try_add(side * distance_m).ok()?;
    let view = CameraView::looking_along(position, -side, ECLIPTIC_NORTH_ICRF, DEFAULT_FOV_Y_RAD);
    Some(CameraRig::new(view).with_mode(CameraModeRequest::Orbit))
}

/// Vue de départ, ou rig courant. `started` : vue de départ déjà posée, ou demande de vol ou de mode reçue pendant la
/// vue provisoire (ce rig la porte : la remplacer la perdrait). Rend le nouvel état de `started` et le rig.
pub(crate) fn start_view(
    started: bool,
    state: &FrameState,
    radius_scale: f64,
    rig: &CameraRig,
) -> (bool, CameraRig) {
    if started {
        return (true, rig.clone());
    }
    match initial_rig(state, radius_scale) {
        Some(initial) => (true, initial),
        None => (false, rig.clone()),
    }
}

/// `started` après une commande : toute action de caméra reçue pendant la vue provisoire la verrouille. Elle est
/// portée par le rig provisoire (`fly_to` et `with_mode` sont résolus au `update` suivant, avec les cibles) ;
/// `navigation` ne permet pas de la reporter sur la vue de départ.
pub(crate) fn started_after(started: bool, action: Option<&CameraAction>) -> bool {
    started || action.is_some()
}

/// Altitude à écrire (`frames.csv`, le harnais refuse tout non-fini) : celle de l'image si elle est finie, sinon la
/// dernière altitude finie connue (0 avant la première).
pub(crate) fn held_altitude_m(current: Option<f64>, previous_m: f64) -> f64 {
    current.filter(|a| a.is_finite()).unwrap_or(previous_m)
}

/// Vue à enregistrer (EF-31, EF-31b) : pose de la caméra et cible suivie (orbite ou suivi). Pendant un vol ou en mode
/// libre, aucune cible : la pose seule suffit à retrouver l'image.
pub fn view_state_of(rig: &CameraRig) -> ViewState {
    let view = rig.view();
    let target = match rig.mode() {
        CameraMode::Orbit { target } | CameraMode::Follow { target } => {
            Some(Selection::Object(target))
        }
        CameraMode::Free | CameraMode::FlyTo { .. } => None,
    };
    ViewState {
        target,
        camera: view.position,
        orientation_xyzw: view.orientation.to_array(),
    }
}

/// Caméra après un chargement (A-33, § 2.6). Sans vue (démo, scénario sans vue) : le rig est rendu tel quel. Avec une
/// vue : pose enregistrée, champ et exposition courants gardés, en orbite autour de la cible si `exists` la connaît,
/// sinon en mode libre. Rend aussi si la caméra a été posée.
pub fn restored_rig(
    rig: &CameraRig,
    saved: Option<&ViewState>,
    exists: impl Fn(ObjectId) -> bool,
) -> (CameraRig, bool) {
    let Some(saved) = saved else {
        return (rig.clone(), false);
    };
    let current = rig.view();
    let view = CameraView {
        position: saved.camera,
        orientation: DQuat::from_array(saved.orientation_xyzw),
        fov_y_rad: current.fov_y_rad,
        exposure_bias_ev: current.exposure_bias_ev,
    };
    let target = match saved.target {
        Some(Selection::Object(id)) if exists(id) => Some(id),
        Some(Selection::Object(_) | Selection::Star(_)) | None => None,
    };
    (CameraRig::restored(view, target), true)
}

/// Mode de la demande à afficher : celui du rig, sauf pendant un vol où l'on garde la demande précédente.
pub(crate) fn shown_camera_mode(
    mode: CameraMode,
    previous: CameraModeRequest,
) -> CameraModeRequest {
    match mode {
        CameraMode::Orbit { .. } => CameraModeRequest::Orbit,
        CameraMode::Follow { .. } => CameraModeRequest::Follow,
        CameraMode::Free => CameraModeRequest::Free,
        CameraMode::FlyTo { .. } => previous,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // --- Caméra (U1e2) ---------------------------------------------------------------------------------------

    use crate::bridge::radius_scale;
    use crate::nav_input::{InputAccumulator, NavKey, RawInput};
    use pandora_model::{CategoryId, ObjectId, RenderHint};

    const EARTH_RADIUS_M: f64 = 6.371e6;
    const SUN: ObjectId = ObjectId(1);
    const EARTH: ObjectId = ObjectId(399);
    const MOON: ObjectId = ObjectId(301);
    const MARS: ObjectId = ObjectId(499);
    const VIEWPORT_PX: [u32; 2] = [1600, 900];

    fn object(
        id: ObjectId,
        category: &str,
        horizons: Option<&str>,
        x: f64,
        r: f64,
    ) -> ObjectSample {
        ObjectSample {
            id,
            position: solar_system_origin()
                .try_add(DVec3::new(x, 0.0, 0.0))
                .expect("position finie"),
            radius_m: r,
            orientation: DQuat::IDENTITY,
            category: CategoryId(category.to_owned()),
            horizons_id: horizons.map(str::to_owned),
            hint: RenderHint::Point,
            // Les étoiles des scènes de test émettent comme le Soleil.
            emission: (category == "star").then_some(pandora_model::Emission {
                radius_m: r,
                effective_temperature_k: 5772.0,
                luminosity_w: 3.828e26,
            }),
            tint: None,
        }
    }

    fn frame(objects: Vec<ObjectSample>) -> FrameState {
        FrameState {
            t_tdb_s: 0.0,
            objects,
            test_mass_positions: Vec::new(),
            fidelity_by_region: Vec::new(),
        }
    }

    fn solar_frame() -> FrameState {
        frame(vec![
            object(SUN, "star", Some("10"), 0.0, 6.957e8),
            object(EARTH, "planet", Some("399"), 1.496e11, EARTH_RADIUS_M),
            object(MOON, "moon", Some("301"), 1.496e11 + 3.844e8, 1.7374e6),
            object(MARS, "planet", Some("499"), 2.28e11, 3.3895e6),
        ])
    }

    #[test]
    fn nav_targets_mark_the_star_as_light_source_and_apply_d39() {
        let mut state = solar_frame();
        state
            .objects
            .push(object(ObjectId(7), "asteroid", None, 3.0e11, f64::NAN));
        state
            .objects
            .push(object(ObjectId(8), "asteroid", None, 3.0e11, 0.0));
        let (targets, dropped) = nav_targets(&state, 1.0);
        assert_eq!(dropped, vec![ObjectId(7), ObjectId(8)]);
        assert_eq!(targets.len(), 4);
        let lit: Vec<ObjectId> = targets
            .iter()
            .filter(|t| t.is_light_source)
            .map(|t| t.id)
            .collect();
        assert_eq!(lit, vec![SUN]);
        let by_id = |id| targets.iter().find(|t| t.id == id).expect("cible");
        assert_eq!(by_id(EARTH).min_altitude_m, 400_000.0);
        assert_eq!(by_id(MOON).min_altitude_m, 0.1 * 1.7374e6);
        assert_eq!(by_id(SUN).radius_m, 6.957e8);
    }

    #[test]
    fn every_emitting_body_is_a_light_source() {
        let mut state = solar_frame();
        // Seconde étoile, listée après tout le reste : le suivi part de la plus proche de la cible.
        state
            .objects
            .push(object(ObjectId(9), "star", Some("11"), 4.0e16, 7.0e8));
        let (targets, _) = nav_targets(&state, 1.0);
        let lit: Vec<ObjectId> = targets
            .iter()
            .filter(|t| t.is_light_source)
            .map(|t| t.id)
            .collect();
        assert_eq!(lit, vec![SUN, ObjectId(9)]);
    }

    #[test]
    fn initial_rig_needs_a_usable_earth_radius() {
        for radius in [f64::NAN, f64::INFINITY, 0.0, -1.0] {
            let mut state = solar_frame();
            state.objects[1].radius_m = radius;
            assert!(initial_rig(&state, 1.0).is_none(), "{radius}");
        }
    }

    #[test]
    fn the_altitude_written_is_the_last_finite_one_and_zero_before_any() {
        // Avant toute altitude connue : 0 (le harnais refuse un NaN dans `frames.csv`).
        assert_eq!(held_altitude_m(None, 0.0), 0.0);
        assert_eq!(held_altitude_m(Some(1.5e7), 0.0), 1.5e7);
        // Image sans cible valide après des images avec cible : la valeur précédente, finie.
        let held = held_altitude_m(None, 1.5e7);
        assert_eq!(held, 1.5e7);
        assert!(held.is_finite());
        assert_eq!(held_altitude_m(Some(f64::NAN), 1.5e7), 1.5e7);
        assert_eq!(held_altitude_m(Some(f64::INFINITY), 1.5e7), 1.5e7);
    }

    #[test]
    fn enlarged_mode_scales_the_target_radii_but_not_the_d39_floor() {
        let state = solar_frame();
        let scale = radius_scale(pandora_ui::ScaleMode::Enlarged);
        assert_eq!(scale, 20.0);
        let (real, _) = nav_targets(&state, 1.0);
        let (enlarged, _) = nav_targets(&state, scale);
        for (r, e) in real.iter().zip(&enlarged) {
            assert_eq!(e.radius_m, 20.0 * r.radius_m, "{:?}", r.id);
            assert_eq!(e.min_altitude_m, r.min_altitude_m, "{:?}", r.id);
        }
        // Vue de départ : 20 fois la distance au centre de la Terre.
        let distance = |scale| {
            let rig = initial_rig(&state, scale).expect("Terre");
            UniversePos::delta_m(state.objects[1].position, rig.view().position).length()
        };
        let ratio = distance(scale) / distance(1.0);
        assert!((ratio - 20.0).abs() < 1.0e-9, "{ratio}");
    }

    #[test]
    fn a_request_received_during_the_provisional_view_is_kept() {
        let state = solar_frame();
        let provisional = CameraRig::new(CameraView::looking_along(
            solar_system_origin(),
            DVec3::NEG_X,
            DVec3::Z,
            DEFAULT_FOV_Y_RAD,
        ));
        // Aucune demande : la vue de départ remplace la vue provisoire dès que la Terre est là.
        let (started, rig) = start_view(false, &state, 1.0, &provisional);
        assert!(started);
        assert_ne!(rig.view(), provisional.view());
        // Une demande de vol reçue avant : le rig provisoire, avec sa demande, est gardé.
        let asked = provisional.fly_to(MARS);
        let started = started_after(false, Some(&CameraAction::FlyTo(MARS)));
        assert!(started);
        let (still, kept) = start_view(started, &state, 1.0, &asked);
        assert!(still);
        assert_eq!(kept.view(), provisional.view());
        assert_eq!(kept.mode(), CameraMode::FlyTo { target: MARS });
        // Sans demande et sans Terre : on attend encore.
        let sun_only = frame(vec![object(SUN, "star", Some("10"), 0.0, 6.957e8)]);
        assert!(!start_view(false, &sun_only, 1.0, &provisional).0);
        assert!(!started_after(false, None));
        assert!(started_after(true, None));
        for mode in [
            CameraModeRequest::Orbit,
            CameraModeRequest::Follow,
            CameraModeRequest::Free,
        ] {
            assert!(started_after(false, Some(&CameraAction::Mode(mode))));
        }
    }

    fn saved(rig: &CameraRig) -> ViewState {
        view_state_of(rig)
    }

    #[test]
    fn the_saved_view_carries_the_pose_and_the_orbited_target() {
        let state = solar_frame();
        let (targets, _) = nav_targets(&state, 1.0);
        let orbiting = initial_rig(&state, 1.0).expect("Terre");
        let (orbiting, _) = orbiting.update(&neutral_input(), &targets, &[], 0.0);
        let view = saved(&orbiting);
        assert_eq!(view.target, Some(Selection::Object(EARTH)));
        assert_eq!(view.camera, orbiting.view().position);
        assert_eq!(
            view.orientation_xyzw,
            orbiting.view().orientation.to_array()
        );
        // Libre ou en vol : pose seule.
        assert_eq!(
            saved(&orbiting.with_mode(CameraModeRequest::Free)).target,
            None
        );
        let (flying, _) = orbiting
            .fly_to(MARS)
            .update(&neutral_input(), &targets, &[], 0.05);
        assert_eq!(saved(&flying).target, None);
    }

    #[test]
    fn c1_a_restored_camera_keeps_the_saved_pose_after_the_first_frame() {
        let state = solar_frame();
        let (targets, _) = nav_targets(&state, 1.0);
        let start = initial_rig(&state, 1.0).expect("Terre");
        let (start, _) = start.update(&neutral_input(), &targets, &[], 0.0);
        let view = saved(&start);
        // Une autre caméra, ailleurs, avec un autre champ.
        let elsewhere = CameraRig::new(CameraView::looking_along(
            solar_system_origin(),
            DVec3::NEG_X,
            DVec3::Z,
            1.0,
        ));
        let (rig, restored) = restored_rig(&elsewhere, Some(&view), |id| id == EARTH);
        assert!(restored);
        let (rig, _) = rig.update(&neutral_input(), &targets, &[], 0.0);
        assert_eq!(rig.mode(), CameraMode::Orbit { target: EARTH });
        let shown = rig.view();
        let moved = UniversePos::delta_m(shown.position, start.view().position).length();
        let distance = UniversePos::delta_m(state.objects[1].position, shown.position).length();
        assert!(moved < 1.0e-3 && moved / distance < 1.0e-9, "{moved} m");
        assert!(shown.orientation.angle_between(start.view().orientation) < 1.0e-12);
        // Le champ et l'exposition courants restent ceux de l'utilisateur.
        assert_eq!(shown.fov_y_rad, 1.0);
    }

    #[test]
    fn c6_without_a_view_the_camera_is_untouched_and_a_lost_target_gives_free_mode() {
        let state = solar_frame();
        let (targets, _) = nav_targets(&state, 1.0);
        let rig = initial_rig(&state, 1.0).expect("Terre");
        let (kept, restored) = restored_rig(&rig, None, |_| true);
        assert!(!restored);
        assert_eq!(kept.view(), rig.view());
        assert_eq!(kept.mode(), rig.mode());
        let view = ViewState {
            target: Some(Selection::Object(ObjectId(9999))),
            ..saved(&rig)
        };
        let (rig, restored) = restored_rig(&rig, Some(&view), |id| id == EARTH);
        assert!(restored);
        let (rig, _) = rig.update(&neutral_input(), &targets, &[], 0.0);
        assert_eq!(rig.mode(), CameraMode::Free);
        // Cible d'étoile (hors objets) : libre aussi, jamais d'invention.
        let star = ViewState {
            target: Some(Selection::Star(pandora_model::StarId(1))),
            ..view
        };
        let (rig, _) = restored_rig(&rig, Some(&star), |_| true);
        assert_eq!(rig.mode(), CameraMode::Free);
        // Pose non finie : assainie par le rig, jamais de panique.
        let broken = ViewState {
            orientation_xyzw: [f64::NAN; 4],
            ..view
        };
        let (rig, _) = restored_rig(&rig, Some(&broken), |_| true);
        assert!(rig.view().orientation.is_finite());
    }

    fn neutral_input() -> pandora_navigation::NavInput {
        InputAccumulator::new().take_frame(VIEWPORT_PX).0
    }

    #[test]
    fn initial_rig_orbits_earth_from_the_day_side() {
        let state = solar_frame();
        let rig = initial_rig(&state, 1.0).expect("la Terre est dans l'image");
        let (targets, _) = nav_targets(&state, 1.0);
        let (rig, _) = rig.update(&neutral_input(), &targets, &[], 0.0);
        assert_eq!(rig.mode(), CameraMode::Orbit { target: EARTH });
        let earth = state.objects[1].position;
        let sun = state.objects[0].position;
        let to_camera = pandora_coords::UniversePos::delta_m(earth, rig.view().position);
        let to_sun = pandora_coords::UniversePos::delta_m(earth, sun);
        let expected = EARTH_RADIUS_M / 10f64.to_radians().tan();
        let distance_error = (to_camera.length() / expected - 1.0).abs();
        let angle = to_camera.angle_between(to_sun);
        println!(
            "p2 distance = {} m (attendu {expected} m, écart relatif {distance_error:e}), angle = {} deg",
            to_camera.length(),
            angle.to_degrees()
        );
        assert!(distance_error < 1.0e-9, "{distance_error:e}");
        assert!((angle - 30f64.to_radians()).abs() < 1.0e-9, "{angle}");
        let without_earth = frame(vec![object(SUN, "star", Some("10"), 0.0, 6.957e8)]);
        assert!(initial_rig(&without_earth, 1.0).is_none());
    }

    fn step(
        rig: &CameraRig,
        input: &pandora_navigation::NavInput,
    ) -> (CameraRig, Option<ObjectId>) {
        let (targets, _) = nav_targets(&solar_frame(), 1.0);
        let (next, out) = rig.update(input, &targets, &[], 0.05);
        (next, out.arrived)
    }

    #[test]
    fn camera_mode_shown_follows_the_rig() {
        let orbiting = initial_rig(&solar_frame(), 1.0).expect("Terre");
        let (orbiting, _) = step(&orbiting, &neutral_input());
        let requested = CameraModeRequest::Orbit;
        // Vol en cours : on garde la demande précédente.
        let (mut flying, _) = step(&orbiting.fly_to(MARS), &neutral_input());
        assert_eq!(flying.mode(), CameraMode::FlyTo { target: MARS });
        assert_eq!(shown_camera_mode(flying.mode(), requested), requested);
        assert_eq!(
            shown_camera_mode(flying.mode(), CameraModeRequest::Follow),
            CameraModeRequest::Follow
        );
        // Arrivée : suivi.
        let mut arrived = None;
        for _ in 0..400 {
            let (next, a) = step(&flying, &neutral_input());
            flying = next;
            if a.is_some() {
                arrived = a;
                break;
            }
        }
        assert_eq!(arrived, Some(MARS));
        assert_eq!(
            shown_camera_mode(flying.mode(), requested),
            CameraModeRequest::Follow
        );
        // Interruption : libre.
        let (flying, _) = step(&orbiting.fly_to(MARS), &neutral_input());
        let escape = InputAccumulator::new()
            .apply(
                RawInput::Key {
                    key: NavKey::Escape,
                    pressed: true,
                },
                false,
            )
            .take_frame(VIEWPORT_PX)
            .0;
        let (interrupted, _) = step(&flying, &escape);
        assert_eq!(interrupted.mode(), CameraMode::Free);
        assert_eq!(
            shown_camera_mode(interrupted.mode(), requested),
            CameraModeRequest::Free
        );
        assert_eq!(
            shown_camera_mode(CameraMode::Orbit { target: EARTH }, CameraModeRequest::Free),
            CameraModeRequest::Orbit
        );
    }
}
