//! Scénario `free` : navigation souris / clavier (démonstration, non mesurée).
//!
//! Commandes : W / S avant / arrière, A / D latéral, Q / E bas / haut, Maj = vitesse x10, molette = vitesse x2 ou
//! /2, bouton droit + souris = regard. La vitesse de base est proportionnelle à l'altitude (navigation multi-échelle),
//! plafonnée (`MAX_SPEED_M_PER_S`) ; la distance à la Terre est plafonnée à `MAX_DISTANCE_M` (10²⁶ m, borne du
//! prototype), ce qui évite tout débordement des cellules de `UniversePos`.

use std::collections::HashSet;

use glam::{DVec3, Quat, Vec3};
use pandora_coords::UniversePos;
use pandora_render::device::GpuContext;
use pandora_render::geometry::{MeshKind, TestObject};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::keyboard::{KeyCode, PhysicalKey};

use super::{Scenario, ScenarioContext, ScenarioFrame, solar_bodies};
use crate::body_source::SceneBodies;
use crate::camera::Camera;
use crate::cli::Options;

const START_ALTITUDE_M: f64 = 50.0;
const LOOK_SENSITIVITY_RAD_PER_PX: f64 = 0.0025;
const MIN_SPEED_M_PER_S: f64 = 1.0;
/// Vitesse maximale (m/s) : un tiers de 10²⁶ m par seconde de rendu suffit pour traverser tout le domaine.
pub const MAX_SPEED_M_PER_S: f64 = 1.0e25;
/// Distance maximale au centre de la Terre (m).
pub const MAX_DISTANCE_M: f64 = 1.0e26;

pub struct FreeScenario {
    scene: SceneBodies,
    earth_index: usize,
    earth_radius_m: f64,
    /// Position relative au centre de la Terre (m) : elle suit la Terre, quelle que soit son déplacement.
    relative: DVec3,
    yaw: f64,
    pitch: f64,
    speed_scale: f64,
    keys: HashSet<KeyCode>,
    looking: bool,
    last_cursor: Option<(f64, f64)>,
    last_wall_s: Option<f64>,
}

/// Fabrique appelée par `scenario/mod.rs`.
pub fn create(
    options: &Options,
    _gpu: &GpuContext,
    _size: [u32; 2],
) -> Result<Box<dyn Scenario>, String> {
    Ok(Box::new(FreeScenario::new(SceneBodies::load(
        &options.scene,
    )?)?))
}

/// Applique le déplacement `wish * speed * dt` à `relative` en respectant les plafonds.
pub fn step_relative(relative: DVec3, wish: DVec3, speed_m_per_s: f64, dt_s: f64) -> DVec3 {
    let speed = speed_m_per_s.clamp(0.0, MAX_SPEED_M_PER_S);
    let moved = relative + wish * speed * dt_s;
    if moved.length() > MAX_DISTANCE_M {
        moved.normalize() * MAX_DISTANCE_M
    } else {
        moved
    }
}

impl FreeScenario {
    pub fn new(scene: SceneBodies) -> Result<Self, String> {
        let earth_index = scene
            .index_of("earth")
            .ok_or("corps `earth` absent de la scène")?;
        let earth_radius_m = scene.bodies()[earth_index].radius_m;
        let up = DVec3::new(0.8, 0.5, 0.33).normalize();
        Ok(Self {
            scene,
            earth_index,
            earth_radius_m,
            relative: up * (earth_radius_m + START_ALTITUDE_M),
            yaw: 0.0,
            pitch: -0.3,
            speed_scale: 1.0,
            keys: HashSet::new(),
            looking: false,
            last_cursor: None,
            last_wall_s: None,
        })
    }

    fn forward(&self) -> DVec3 {
        DVec3::new(
            self.pitch.cos() * self.yaw.cos(),
            self.pitch.cos() * self.yaw.sin(),
            self.pitch.sin(),
        )
    }

    fn altitude_m(&self) -> f64 {
        self.relative.length() - self.earth_radius_m
    }

    fn key(&self, code: KeyCode) -> f64 {
        f64::from(u8::from(self.keys.contains(&code)))
    }
}

impl Scenario for FreeScenario {
    fn update(&mut self, ctx: &ScenarioContext<'_>) -> Result<ScenarioFrame, String> {
        let dt = self
            .last_wall_s
            .map_or(0.0, |t| (ctx.wall_s - t).clamp(0.0, 0.25));
        self.last_wall_s = Some(ctx.wall_s);
        let forward = self.forward();
        let right = forward.cross(DVec3::Z).normalize_or(DVec3::Y);
        let up = right.cross(forward);
        let boost = if self.keys.contains(&KeyCode::ShiftLeft) {
            10.0
        } else {
            1.0
        };
        let speed = self.altitude_m().abs().max(MIN_SPEED_M_PER_S) * self.speed_scale * boost;
        let wish = forward * (self.key(KeyCode::KeyW) - self.key(KeyCode::KeyS))
            + right * (self.key(KeyCode::KeyD) - self.key(KeyCode::KeyA))
            + up * (self.key(KeyCode::KeyE) - self.key(KeyCode::KeyQ));
        self.relative = step_relative(self.relative, wish, speed, dt);

        let earth_m = ctx
            .positions_m
            .get(self.earth_index)
            .ok_or("position de la Terre absente")?;
        let earth = UniversePos::try_from_meters(DVec3::from_array(*earth_m))
            .map_err(|e| format!("terre : {e}"))?;
        let position = earth
            .try_add(self.relative)
            .map_err(|e| format!("caméra : {e}"))?;
        let camera = Camera::new(position, forward, DVec3::Z, ctx.aspect());
        let surface_up = self.relative.normalize();
        let rotation = Quat::from_rotation_arc(Vec3::Z, surface_up.as_vec3());
        let landmark =
            |height_m: f64, size_m: f32, color: [f32; 3]| -> Result<TestObject, String> {
                Ok(TestObject {
                    mesh: MeshKind::Cube,
                    position: earth
                        .try_add(surface_up * (self.earth_radius_m + height_m))
                        .map_err(|e| format!("repère : {e}"))?,
                    rotation,
                    scale: Vec3::splat(size_m),
                    color,
                    shaded: true,
                })
            };
        let mut frame = ScenarioFrame::new(
            camera.input(),
            vec![
                landmark(0.5, 1.0, [0.9, 0.35, 0.2])?,
                landmark(5.0e3, 1.0e4, [0.2, 0.55, 0.9])?,
                landmark(5.0e5, 1.0e6, [0.3, 0.8, 0.4])?,
            ],
        );
        frame.bodies = solar_bodies(&self.scene, ctx.positions_m, ctx.t_tdb_s)?;
        frame.cam_altitude_m = self.altitude_m();
        frame.cam_distance_m = self.relative.length();
        Ok(frame)
    }

    fn on_window_event(&mut self, event: &WindowEvent) {
        match event {
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    match event.state {
                        ElementState::Pressed => self.keys.insert(code),
                        ElementState::Released => self.keys.remove(&code),
                    };
                }
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Right,
                ..
            } => {
                self.looking = *state == ElementState::Pressed;
                self.last_cursor = None;
            }
            WindowEvent::CursorMoved { position, .. } => {
                if self.looking
                    && let Some((x, y)) = self.last_cursor
                {
                    self.yaw -= (position.x - x) * LOOK_SENSITIVITY_RAD_PER_PX;
                    self.pitch = (self.pitch - (position.y - y) * LOOK_SENSITIVITY_RAD_PER_PX)
                        .clamp(-1.55, 1.55);
                }
                self.last_cursor = Some((position.x, position.y));
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let lines = match delta {
                    MouseScrollDelta::LineDelta(_, y) => f64::from(*y),
                    MouseScrollDelta::PixelDelta(p) => p.y / 40.0,
                };
                self.speed_scale = (self.speed_scale * 2f64.powf(lines)).clamp(1.0e-3, 1.0e3);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_is_declared() {}

    #[test]
    fn starts_above_the_surface() {
        let s = FreeScenario::new(SceneBodies::load("r1").expect("scène r1")).expect("terre");
        assert!((s.altitude_m() - START_ALTITUDE_M).abs() < 1.0e-3);
    }

    #[test]
    fn speed_and_distance_are_capped() {
        let far = DVec3::new(MAX_DISTANCE_M * 0.999, 0.0, 0.0);
        let moved = step_relative(far, DVec3::X, 1.0e30, 100.0);
        assert!((moved.length() - MAX_DISTANCE_M).abs() / MAX_DISTANCE_M < 1.0e-12);
        let slow = step_relative(DVec3::ZERO, DVec3::X, 1.0e30, 1.0);
        assert!((slow.length() - MAX_SPEED_M_PER_S).abs() / MAX_SPEED_M_PER_S < 1.0e-12);
        assert!(UniversePos::try_from_meters(moved).is_ok());
    }
}
