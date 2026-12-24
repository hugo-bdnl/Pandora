//! `CameraRig` et types d'entrée / sortie de navigation (lot U1).
//!
//! Valeur immuable : chaque `update` rend un nouvel état. `update` valide l'entrée à la frontière, résout une
//! éventuelle demande en attente, délègue au mode (`orbit`, `free`, `fly_to`), puis applique les limites communes.

use glam::{DQuat, DVec3};
use pandora_coords::{CameraView, DEFAULT_FOV_Y_RAD, UniversePos};
use pandora_model::galactic::solar_system_origin;
use pandora_model::{ObjectId, Selection, StarId};

use crate::fly_to::{Flight, start_flight, step_flight};
use crate::free::{FreeState, step_free};
use crate::handover::{Handover, step_handover};
use crate::input::{SafeInput, sanitize_dt_s};
use crate::limits::{clamp_outer, nearest_body, nearest_surface_altitude_m, valid_targets};
use crate::orbit::{Tracking, enter_tracking, step_tracking};
use crate::pick::pick;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NavTarget {
    pub id: ObjectId,
    pub position: UniversePos,
    pub radius_m: f64,
    pub min_altitude_m: f64,
    /// Repère du suivi (Q1 A, amendement A-1) : vrai pour une étoile (même règle que `bridge.rs`).
    pub is_light_source: bool,
    /// Forme aplatie affichée (lot 3c, § 4.2) : l'altitude minimale se mesure alors depuis l'ellipsoïde ; `None` : sphère de
    /// rayon `radius_m`.
    pub shape: Option<crate::oblate::Oblate>,
}

/// Direction propagée à T0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StarTarget {
    pub id: StarId,
    pub direction_icrf: glam::DVec3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct KeyState {
    pub forward: bool,
    pub back: bool,
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
    pub fast: bool,
    pub roll_left: bool,
    pub roll_right: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NavInput {
    pub drag_px: [f32; 2],
    pub pan_px: [f32; 2],
    pub scroll: f32,
    pub keys: KeyState,
    pub click_px: Option<[f32; 2]>,
    pub viewport_px: [u32; 2],
    /// Échap (amendement A-2) : interrompt un vol, sans autre effet.
    pub cancel: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraModeRequest {
    Orbit,
    Follow,
    Free,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraMode {
    Orbit { target: ObjectId },
    Follow { target: ObjectId },
    Free,
    FlyTo { target: ObjectId },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NavOutput {
    pub picked: Option<Selection>,
    pub arrived: Option<ObjectId>,
    /// Altitude (m) au-dessus de la **surface** (distance au centre - rayon) du corps dont la sphère d'exclusion est
    /// la plus proche (amendement A-1) ; `None` sans cible. Même définition que `cam_altitude_m` de l'application.
    pub altitude_m: Option<f64>,
}

/// Pose de la caméra : position et orientation (repère caméra -> ICRF, normée à chaque pas).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Pose {
    pub position: UniversePos,
    pub orientation: DQuat,
}

/// Les cibles de l'image, de rayon et de position valides seulement (voir `limits::valid_targets`).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Scene<'a> {
    pub targets: &'a [NavTarget],
}

impl Scene<'_> {
    pub(crate) fn get(&self, id: ObjectId) -> Option<&NavTarget> {
        self.targets.iter().find(|t| t.id == id)
    }

    /// Position de chaque corps de l'image, à mémoriser pour l'image suivante.
    pub(crate) fn positions(&self) -> Vec<(ObjectId, UniversePos)> {
        self.targets.iter().map(|t| (t.id, t.position)).collect()
    }
}

/// Résultat d'un pas de mode : nouvelle pose, nouvel état de mode, éventuelle arrivée d'un vol.
#[derive(Debug, Clone)]
pub(crate) struct Step {
    pub pose: Pose,
    pub mode: ModeState,
    pub arrived: Option<ObjectId>,
}

/// Demande reçue par `fly_to` ou `with_mode`, résolue au prochain `update` (E5 : elles ne reçoivent pas les cibles).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PendingRequest {
    FlyTo(ObjectId),
    Mode(CameraModeRequest),
}

/// Demande en attente et mode à conserver si elle est abandonnée (cible inconnue).
#[derive(Debug, Clone)]
pub(crate) struct Pending {
    pub request: PendingRequest,
    pub previous: Box<ModeState>,
}

#[derive(Debug, Clone)]
pub(crate) enum ModeState {
    /// Orbite ou suivi.
    Tracking(Tracking),
    Free(FreeState),
    Pending(Pending),
    Flight(Flight),
    /// Passage au survivant d'un astre absorbé (`handover.rs`) : annoncé comme un vol.
    Handover(Handover),
}

/// Position `UniversePos`, orientation `DQuat`, mode, animation.
#[derive(Debug, Clone)]
pub struct CameraRig {
    pub(crate) pose: Pose,
    pub(crate) fov_y_rad: f64,
    pub(crate) exposure_bias_ev: f64,
    pub(crate) mode: ModeState,
    pub(crate) last_target: Option<ObjectId>,
    /// Position de chaque corps à la dernière image traitée, quel que soit le mode (vide avant le premier `update`).
    /// La pose du rig est celle de cette image : un vol démarré à l'image suivante teste son segment « pose
    /// précédente -> nouvelle pose » dans le repère de chaque corps avec ces positions (défaut B1 : avec celles de
    /// l'image courante, le déplacement des corps valait 0 à la première image du vol).
    pub(crate) previous_positions: Vec<(ObjectId, UniversePos)>,
    /// Cibles de l'image affichée (celles du dernier `update`), pour la sélection au clic (plan U2 § 2.4) : le clic
    /// porte sur l'image que l'utilisateur voit, pas sur la suivante. Vide avant le premier `update`.
    pub(crate) shown_targets: Vec<NavTarget>,
}

/// Quaternion normé, ou l'identité s'il n'est pas utilisable.
fn sanitized_orientation(q: DQuat) -> DQuat {
    if q.is_finite() && q.length_squared() > 0.0 {
        q.normalize()
    } else {
        DQuat::IDENTITY
    }
}

/// Une pose utilisable : position et orientation finies.
fn pose_is_valid(pose: &Pose) -> bool {
    pose.position.offset_m.is_finite() && pose.orientation.is_finite()
}

/// Mode annoncé par un état : en attente, le mode demandé (A-1).
fn describe(mode: &ModeState, last_target: Option<ObjectId>) -> CameraMode {
    match mode {
        ModeState::Tracking(t) if t.follow => CameraMode::Follow { target: t.target },
        ModeState::Tracking(t) => CameraMode::Orbit { target: t.target },
        ModeState::Free(_) => CameraMode::Free,
        ModeState::Flight(f) => CameraMode::FlyTo { target: f.target },
        ModeState::Handover(h) => CameraMode::FlyTo { target: h.target },
        ModeState::Pending(p) => describe_pending(p, last_target),
    }
}

fn describe_pending(p: &Pending, last_target: Option<ObjectId>) -> CameraMode {
    let requested = match p.request {
        PendingRequest::FlyTo(target) => return CameraMode::FlyTo { target },
        PendingRequest::Mode(CameraModeRequest::Free) => return CameraMode::Free,
        PendingRequest::Mode(request) => request,
    };
    match (requested_target(&p.previous, last_target), requested) {
        (Some(target), CameraModeRequest::Follow) => CameraMode::Follow { target },
        (Some(target), _) => CameraMode::Orbit { target },
        (None, _) => describe(&p.previous, last_target),
    }
}

/// Vol en cours, ou vol démarré puis recouvert par une demande en attente.
fn is_flying(mode: &ModeState) -> bool {
    match mode {
        ModeState::Flight(_) | ModeState::Handover(_) => true,
        ModeState::Pending(p) => {
            matches!(*p.previous, ModeState::Flight(_) | ModeState::Handover(_))
        }
        _ => false,
    }
}

/// Cible d'une demande d'orbite ou de suivi : cible déjà suivie, sinon dernière cible.
fn requested_target(previous: &ModeState, last_target: Option<ObjectId>) -> Option<ObjectId> {
    match previous {
        ModeState::Tracking(t) => Some(t.target),
        // Un vol est arrêté (libre) par `with_mode` avant : la cible du vol n'est jamais reprise.
        ModeState::Free(_)
        | ModeState::Flight(_)
        | ModeState::Handover(_)
        | ModeState::Pending(_) => last_target,
    }
}

impl CameraRig {
    /// Caméra libre à la vue donnée. Une vue invalide est corrigée : position non finie -> origine du système
    /// solaire, orientation non utilisable -> identité, champ hors de `]0 ; π[` -> 60°.
    pub fn new(initial: CameraView) -> Self {
        let fov = initial.fov_y_rad;
        Self {
            pose: Pose {
                position: initial
                    .position
                    .try_normalize()
                    .unwrap_or_else(|_| solar_system_origin()),
                orientation: sanitized_orientation(initial.orientation),
            },
            fov_y_rad: if fov.is_finite() && fov > 0.0 && fov < std::f64::consts::PI {
                fov
            } else {
                DEFAULT_FOV_Y_RAD
            },
            exposure_bias_ev: if initial.exposure_bias_ev.is_finite() {
                initial.exposure_bias_ev
            } else {
                0.0
            },
            mode: ModeState::Free(FreeState::at_rest()),
            last_target: None,
            previous_positions: Vec::new(),
            shown_targets: Vec::new(),
        }
    }

    /// Caméra restaurée depuis une vue enregistrée (A-33, EF-31b). La pose est celle de `view` (assainie comme pour
    /// `new`). Avec une cible, le mode annoncé est `Orbit { target }` et l'orbite est résolue à la première image :
    /// la pose est conservée (distance et direction déduites d'elle). Sans cible : mode libre à la pose. L'appelant
    /// ne passe que des cibles qui existent ; une cible absente de la première image retombe sur le corps le plus
    /// proche (règle de `with_mode`).
    pub fn restored(view: CameraView, target: Option<ObjectId>) -> Self {
        let free = Self::new(view);
        match target {
            None => free,
            Some(id) => Self {
                mode: ModeState::Pending(Pending {
                    request: PendingRequest::Mode(CameraModeRequest::Orbit),
                    previous: Box::new(free.mode.clone()),
                }),
                last_target: Some(id),
                ..free
            },
        }
    }

    /// Retourne le nouvel état. `dt_s` : secondes **murales** depuis l'image précédente, validé et borné à
    /// [0 ; 0,1] (amendement A-1) ; `stars` : sélection d'étoiles, non utilisée avant R3.
    pub fn update(
        &self,
        input: &NavInput,
        targets: &[NavTarget],
        _stars: &[StarTarget],
        dt_s: f64,
    ) -> (Self, NavOutput) {
        let safe = SafeInput::from(input);
        let valid = valid_targets(targets);
        let picked = self.picked_object(&safe, &valid);
        let scene = Scene { targets: &valid };
        let ready = self.resolve_pending(&scene);
        let step = ready.step_mode(&safe, &scene, sanitize_dt_s(dt_s));
        let arrived = step.arrived;
        let next = Self {
            previous_positions: scene.positions(),
            shown_targets: valid.clone(),
            ..ready.accept(step)
        };
        let output = NavOutput {
            picked: picked.map(Selection::Object),
            arrived,
            altitude_m: nearest_surface_altitude_m(next.pose.position, &valid),
        };
        (next, output)
    }

    /// Objet sous le clic de l'image : pose **avant** le pas et cibles de l'image affichée (celles du `update`
    /// précédent) ; au premier appel, sans image précédente, les cibles courantes.
    fn picked_object(&self, input: &SafeInput, current: &[NavTarget]) -> Option<ObjectId> {
        let click = input.click_px?;
        let shown = if self.shown_targets.is_empty() {
            current
        } else {
            &self.shown_targets
        };
        pick(
            &self.view(),
            input.viewport_px,
            click.map(|c| c as f32),
            shown,
        )
    }

    /// Demande un vol vers `target`, résolu au prochain `update` (cible inconnue : abandon, mode inchangé).
    pub fn fly_to(&self, target: ObjectId) -> Self {
        self.with_pending(PendingRequest::FlyTo(target))
    }

    /// Demande un mode. `Free` est immédiat (pose courante) ; `Orbit` et `Follow` sont résolus au prochain
    /// `update` : cible actuelle, sinon dernière cible, sinon le corps le plus proche. Pendant un vol, toute
    /// demande de mode arrête le vol et passe en libre à la pose courante (plan § 2.3), sans pivot.
    pub fn with_mode(&self, mode: CameraModeRequest) -> Self {
        match (is_flying(&self.mode), mode) {
            (_, CameraModeRequest::Free) | (true, _) => Self {
                mode: ModeState::Free(FreeState::at_rest()),
                ..self.clone()
            },
            _ => self.with_pending(PendingRequest::Mode(mode)),
        }
    }

    /// Mode courant, ou mode demandé si une demande est en attente (amendement A-1).
    pub fn mode(&self) -> CameraMode {
        describe(&self.mode, self.last_target)
    }

    pub fn view(&self) -> CameraView {
        CameraView {
            position: self.pose.position,
            orientation: self.pose.orientation,
            fov_y_rad: self.fov_y_rad,
            exposure_bias_ev: self.exposure_bias_ev,
        }
    }

    /// Enregistre une demande ; le mode à conserver si elle est abandonnée est celui d'avant une demande déjà
    /// en attente.
    fn with_pending(&self, request: PendingRequest) -> Self {
        let previous = match &self.mode {
            ModeState::Pending(p) => p.previous.clone(),
            other => Box::new(other.clone()),
        };
        Self {
            mode: ModeState::Pending(Pending { request, previous }),
            ..self.clone()
        }
    }

    /// Résout la demande en attente avec les cibles de l'image ; sans demande, l'état tel quel.
    fn resolve_pending(&self, scene: &Scene<'_>) -> Self {
        let ModeState::Pending(p) = &self.mode else {
            return self.clone();
        };
        let base = Self {
            mode: (*p.previous).clone(),
            ..self.clone()
        };
        match p.request {
            PendingRequest::FlyTo(id) => match start_flight(id, &base, scene) {
                Some(flight) => Self {
                    mode: ModeState::Flight(flight),
                    ..base
                },
                None => base,
            },
            PendingRequest::Mode(CameraModeRequest::Free) => Self {
                mode: ModeState::Free(FreeState::at_rest()),
                ..base
            },
            PendingRequest::Mode(request) => {
                base.enter_requested_tracking(request == CameraModeRequest::Follow, scene)
            }
        }
    }

    /// Orbite ou suivi : cible déjà suivie, dernière cible (si présentes), sinon le corps le plus
    /// proche. Sans cible utilisable : état inchangé.
    fn enter_requested_tracking(&self, follow: bool, scene: &Scene<'_>) -> Self {
        let remembered = requested_target(&self.mode, self.last_target)
            .and_then(|id| scene.get(id))
            .or_else(|| self.last_target.and_then(|id| scene.get(id)));
        let Some(target) = remembered.or_else(|| nearest_body(self.pose.position, scene.targets))
        else {
            return self.clone();
        };
        if let ModeState::Tracking(t) = &self.mode
            && t.target == target.id
        {
            let same = Tracking {
                follow,
                light_dir: None,
                ..*t
            };
            return Self {
                mode: ModeState::Tracking(same),
                ..self.clone()
            };
        }
        match enter_tracking(target, &self.pose, follow) {
            Some((tracking, pose)) => Self {
                pose,
                mode: ModeState::Tracking(tracking),
                last_target: Some(target.id),
                ..self.clone()
            },
            None => self.clone(),
        }
    }

    /// Un pas du mode courant. L'utilisateur qui déplace latéralement ou appuie sur une touche de mouvement quitte
    /// le corps (libre) ; toute action interrompt un vol (libre à la pose courante, l'entrée s'applique ensuite).
    fn step_mode(&self, input: &SafeInput, scene: &Scene<'_>, dt_s: f64) -> Step {
        let pose = &self.pose;
        let free = FreeState::at_rest();
        match &self.mode {
            ModeState::Tracking(_) if input.wants_free_navigation() => {
                step_free(&free, pose, input, scene, dt_s)
            }
            ModeState::Tracking(t) => step_tracking(t, pose, self.fov_y_rad, input, scene, dt_s),
            ModeState::Free(f) => step_free(f, pose, input, scene, dt_s),
            ModeState::Flight(_) if input.is_user_action() => {
                step_free(&free, pose, input, scene, dt_s)
            }
            ModeState::Flight(f) => step_flight(f, pose, self.fov_y_rad, input, scene, dt_s),
            ModeState::Handover(h) => step_handover(h, pose, input, scene, dt_s),
            // `resolve_pending` ne laisse jamais de demande en attente : état inchangé par prudence.
            ModeState::Pending(_) => Step {
                pose: *pose,
                mode: self.mode.clone(),
                arrived: None,
            },
        }
    }

    /// Valide le résultat d'un pas (pose non finie -> état précédent) et applique la borne de 10^5 au.
    fn accept(&self, step: Step) -> Self {
        if !pose_is_valid(&step.pose) {
            return self.clone();
        }
        let position = clamp_outer(step.pose.position);
        let mode = match step.mode {
            ModeState::Tracking(t) if position != step.pose.position => {
                // La caméra a été ramenée sur la sphère : le décalage mémorisé suit la pose réelle.
                ModeState::Tracking(Tracking {
                    offset_m: shifted_offset(&t, step.pose.position, position),
                    ..t
                })
            }
            other => other,
        };
        let last_target = match &mode {
            ModeState::Tracking(t) => Some(t.target),
            _ => self.last_target,
        };
        Self {
            pose: Pose {
                position,
                ..step.pose
            },
            mode,
            last_target,
            ..self.clone()
        }
    }
}

/// Décalage caméra - cible après un déplacement de la caméra de `before` à `after` ; inchangé s'il devient non fini.
fn shifted_offset(t: &Tracking, before: UniversePos, after: UniversePos) -> DVec3 {
    let offset = t.offset_m + UniversePos::delta_m(before, after);
    if offset.is_finite() {
        offset
    } else {
        t.offset_m
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> CameraView {
        CameraView::looking_along(solar_system_origin(), DVec3::X, DVec3::Z, 1.0)
    }

    #[test]
    fn new_sanitizes_a_broken_view() {
        let broken = CameraView {
            position: UniversePos {
                cell: [0; 3],
                offset_m: DVec3::NAN,
            },
            orientation: DQuat::from_xyzw(f64::NAN, 0.0, 0.0, 1.0),
            fov_y_rad: -3.0,
            exposure_bias_ev: f64::INFINITY,
        };
        let v = CameraRig::new(broken).view();
        assert_eq!(v.position, solar_system_origin());
        assert_eq!(v.orientation, DQuat::IDENTITY);
        assert_eq!((v.fov_y_rad, v.exposure_bias_ev), (DEFAULT_FOV_Y_RAD, 0.0));
    }

    #[test]
    fn a_new_rig_is_free_and_reports_its_view() {
        let rig = CameraRig::new(view());
        assert_eq!(rig.mode(), CameraMode::Free);
        assert_eq!(rig.view().fov_y_rad, 1.0);
    }

    #[test]
    fn with_mode_orbit_or_follow_during_a_flight_goes_free_at_the_current_pose() {
        // Plan § 2.3 : pas de pivot, pas de suivi de la cible du vol (test f4 côté U1c, avec un vrai vol).
        for request in [CameraModeRequest::Orbit, CameraModeRequest::Follow] {
            let flying = CameraRig {
                mode: ModeState::Flight(Flight::test_stub(ObjectId(3))),
                ..CameraRig::new(view())
            };
            assert_eq!(
                flying.mode(),
                CameraMode::FlyTo {
                    target: ObjectId(3)
                }
            );
            let asked = flying.with_mode(request);
            assert_eq!(asked.mode(), CameraMode::Free);
            assert_eq!(asked.view(), flying.view());
            let target = NavTarget {
                id: ObjectId(3),
                // Hors de la caméra : une caméra exactement au centre d'un corps n'a pas de direction d'éjection.
                position: solar_system_origin()
                    .try_add(DVec3::new(0.0, 1.0e9, 0.0))
                    .expect("position finie"),
                radius_m: 1.0e6,
                min_altitude_m: 1.0e5,
                is_light_source: false,
                shape: None,
            };
            let input = NavInput {
                drag_px: [0.0; 2],
                pan_px: [0.0; 2],
                scroll: 0.0,
                keys: KeyState::default(),
                click_px: None,
                viewport_px: [1920, 1080],
                cancel: false,
            };
            let (next, _) = asked.update(&input, &[target], &[], 0.016);
            assert_eq!(next.mode(), CameraMode::Free);
            assert_eq!(next.view(), flying.view());
        }
    }

    #[test]
    fn a_second_request_keeps_the_mode_before_the_first_one() {
        let rig = CameraRig::new(view());
        let twice = rig.fly_to(ObjectId(1)).with_mode(CameraModeRequest::Orbit);
        let ModeState::Pending(p) = &twice.mode else {
            panic!("demande en attente attendue");
        };
        assert!(matches!(*p.previous, ModeState::Free(_)));
    }
}
