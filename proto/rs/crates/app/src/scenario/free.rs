//! Scénario `free` : navigation souris / clavier (démonstration, non mesurée).
//!
//! Commandes : W / S avant / arrière, A / D latéral, Q / E bas / haut, Maj = vitesse x10, molette = vitesse x2 ou
//! /2, bouton droit + souris = regard. La vitesse de base est proportionnelle à l'altitude (navigation multi-échelle).

use std::collections::HashSet;

use glam::{DVec3, Quat, Vec3};
use pandora_coords::UniversePos;
use pandora_render::geometry::{MeshKind, TestObject};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::keyboard::{KeyCode, PhysicalKey};

use super::{Scenario, ScenarioContext, ScenarioFrame};
use crate::body_source::FrozenSource;
use crate::camera::Camera;

const START_ALTITUDE_M: f64 = 50.0;
const LOOK_SENSITIVITY_RAD_PER_PX: f64 = 0.0025;
const MIN_SPEED_M_PER_S: f64 = 1.0;

pub struct FreeScenario {
    earth: UniversePos,
    earth_radius_m: f64,
    position: UniversePos,
    yaw: f64,
    pitch: f64,
    speed_scale: f64,
    keys: HashSet<KeyCode>,
    looking: bool,
    last_cursor: Option<(f64, f64)>,
    last_wall_s: Option<f64>,
}

impl FreeScenario {
    pub fn new(source: FrozenSource) -> Result<Self, String> {
        let earth = source
            .body("earth")
            .ok_or("corps `earth` absent de la scène")?;
        let earth_pos = UniversePos::from_meters(DVec3::from_array(earth.position_m));
        let up = DVec3::new(0.8, 0.5, 0.33).normalize();
        Ok(Self {
            earth: earth_pos,
            earth_radius_m: earth.radius_m,
            position: earth_pos.add(up * (earth.radius_m + START_ALTITUDE_M)),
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
        UniversePos::sub(self.position, self.earth).length() - self.earth_radius_m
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
        self.position = self.position.add(wish * speed * dt);

        let camera = Camera::new(self.position, forward, DVec3::Z, ctx.aspect());
        let altitude = self.altitude_m();
        let surface_up = UniversePos::sub(self.position, self.earth).normalize();
        let rotation = Quat::from_rotation_arc(Vec3::Z, surface_up.as_vec3());
        let landmark = |height_m: f64, size_m: f32, color: [f32; 3]| TestObject {
            mesh: MeshKind::Cube,
            position: self
                .earth
                .add(surface_up * (self.earth_radius_m + height_m)),
            rotation,
            scale: Vec3::splat(size_m),
            color,
            shaded: true,
        };
        Ok(ScenarioFrame {
            camera: camera.input(),
            objects: vec![
                landmark(0.5, 1.0, [0.9, 0.35, 0.2]),
                landmark(5.0e3, 1.0e4, [0.2, 0.55, 0.9]),
                landmark(5.0e5, 1.0e6, [0.3, 0.8, 0.4]),
            ],
            cam_altitude_m: altitude,
            cam_distance_m: altitude + self.earth_radius_m,
        })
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
        let s = FreeScenario::new(FrozenSource::load("r1").expect("scène r1")).expect("terre");
        assert!((s.altitude_m() - START_ALTITUDE_M).abs() < 1.0e-3);
    }
}
