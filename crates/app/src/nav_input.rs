//! Traduction des entrées `winit` (souris, molette, clavier) vers `pandora_navigation::NavInput` (lot U1e1,
//! `plan-u1.md` § 2.4). `navigation` ne dépend pas de `winit` : la traduction vit ici.
//!
//! Priorité à egui : un appui, un déplacement de molette ou un déplacement consommé par l'interface n'atteint pas
//! la navigation ; les relâchés (bouton, touche) et la perte de focus sont toujours appliqués, pour qu'aucun bouton
//! ni touche ne reste « tenu ».

use pandora_navigation::{KeyState, NavInput};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::keyboard::{KeyCode, PhysicalKey};

/// Trajet maximal (px, cumulé) entre l'appui et le relâché du bouton gauche pour que ce soit un clic. NON VÉRIFIÉ :
/// à régler en D1.
pub const CLICK_MAX_TRAVEL_PX: f32 = 4.0;
/// Pixels de défilement équivalant à un cran de molette. NON VÉRIFIÉ : à régler en D1.
pub const PIXELS_PER_WHEEL_LINE: f32 = 40.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
    Middle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavKey {
    Forward,
    Back,
    Left,
    Right,
    Up,
    Down,
    RollLeft,
    RollRight,
    Fast,
    Escape,
}

/// Événement brut, indépendant de `winit` (testable sans fenêtre).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RawInput {
    CursorMoved([f64; 2]),
    Button { button: Button, pressed: bool },
    WheelLines(f32),
    WheelPixels(f32),
    Key { key: NavKey, pressed: bool },
    FocusLost,
}

/// L'événement reste-t-il à l'interface ? `consumed` : egui l'a consommé ; `over_label` : le pointeur est sur un libellé de
/// marqueur (rien au-dessus). La molette traverse un libellé, qui ne sait pas la lire : elle zoome comme dans le vide. Appui
/// et glissé restent à l'interface (le libellé est cliquable) ; sous un panneau, `over_label` est faux.
pub fn ui_keeps(raw: &RawInput, consumed: bool, over_label: bool) -> bool {
    let wheel = matches!(raw, RawInput::WheelLines(_) | RawInput::WheelPixels(_));
    consumed && !(wheel && over_label)
}

/// Table des touches par position physique (`KeyW` = Z en AZERTY), Q2.
pub fn nav_key(code: KeyCode) -> Option<NavKey> {
    match code {
        KeyCode::KeyW => Some(NavKey::Forward),
        KeyCode::KeyS => Some(NavKey::Back),
        KeyCode::KeyA => Some(NavKey::Left),
        KeyCode::KeyD => Some(NavKey::Right),
        KeyCode::KeyR => Some(NavKey::Up),
        KeyCode::KeyF => Some(NavKey::Down),
        KeyCode::KeyQ => Some(NavKey::RollLeft),
        KeyCode::KeyE => Some(NavKey::RollRight),
        KeyCode::ShiftLeft | KeyCode::ShiftRight => Some(NavKey::Fast),
        KeyCode::Escape => Some(NavKey::Escape),
        _ => None,
    }
}

fn button_from_winit(button: MouseButton) -> Option<Button> {
    match button {
        MouseButton::Left => Some(Button::Left),
        MouseButton::Right => Some(Button::Right),
        MouseButton::Middle => Some(Button::Middle),
        _ => None,
    }
}

/// Seule fonction qui lit `winit` (non testée unitairement : `DeviceId` n'est constructible qu'en `unsafe` en 0.30).
pub fn from_winit(event: &WindowEvent) -> Option<RawInput> {
    match event {
        WindowEvent::CursorMoved { position, .. } => {
            Some(RawInput::CursorMoved([position.x, position.y]))
        }
        WindowEvent::MouseInput { state, button, .. } => Some(RawInput::Button {
            button: button_from_winit(*button)?,
            pressed: *state == ElementState::Pressed,
        }),
        WindowEvent::MouseWheel { delta, .. } => Some(match delta {
            MouseScrollDelta::LineDelta(_, y) => RawInput::WheelLines(*y),
            MouseScrollDelta::PixelDelta(p) => RawInput::WheelPixels(p.y as f32),
        }),
        WindowEvent::KeyboardInput { event, .. } => {
            let PhysicalKey::Code(code) = event.physical_key else {
                return None;
            };
            Some(RawInput::Key {
                key: nav_key(code)?,
                pressed: event.state == ElementState::Pressed,
            })
        }
        WindowEvent::Focused(false) => Some(RawInput::FocusLost),
        _ => None,
    }
}

/// Boutons et touches tenus, déplacements cumulés depuis la dernière image, départ d'un clic.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InputAccumulator {
    cursor_px: Option<[f64; 2]>,
    left_down: bool,
    right_down: bool,
    middle_down: bool,
    /// Trajet cumulé (px) depuis l'appui gauche en cours ; `None` si l'appui n'est pas en cours.
    left_travel_px: Option<f32>,
    keys: KeyState,
    drag_px: [f32; 2],
    pan_px: [f32; 2],
    scroll: f32,
    click_px: Option<[f32; 2]>,
    cancel: bool,
}

impl InputAccumulator {
    pub fn new() -> Self {
        Self::default()
    }

    /// Retourne le nouvel état. `consumed_by_ui` : l'événement a été consommé par egui.
    pub fn apply(&self, raw: RawInput, consumed_by_ui: bool) -> Self {
        let mut next = self.clone();
        match raw {
            RawInput::FocusLost => next.release_all(),
            RawInput::CursorMoved(pos) => next.move_cursor(pos),
            RawInput::Button { button, pressed } => {
                if pressed && !consumed_by_ui {
                    next.press(button);
                } else if !pressed {
                    next.release(button);
                }
            }
            RawInput::WheelLines(lines) if !consumed_by_ui => next.scroll += lines,
            RawInput::WheelPixels(px) if !consumed_by_ui => {
                next.scroll += px / PIXELS_PER_WHEEL_LINE
            }
            RawInput::WheelLines(_) | RawInput::WheelPixels(_) => {}
            RawInput::Key { key, pressed } => {
                if !pressed || !consumed_by_ui {
                    next.set_key(key, pressed);
                }
            }
        }
        next
    }

    /// `NavInput` de l'image, et accumulateur remis à zéro pour les deltas (boutons et touches tenus gardés).
    pub fn take_frame(&self, viewport_px: [u32; 2]) -> (NavInput, Self) {
        let input = NavInput {
            drag_px: self.drag_px,
            pan_px: self.pan_px,
            scroll: self.scroll,
            keys: self.keys,
            click_px: self.click_px,
            viewport_px,
            cancel: self.cancel,
        };
        let next = Self {
            drag_px: [0.0; 2],
            pan_px: [0.0; 2],
            scroll: 0.0,
            click_px: None,
            cancel: false,
            ..self.clone()
        };
        (input, next)
    }

    fn move_cursor(&mut self, pos: [f64; 2]) {
        if let Some(prev) = self.cursor_px {
            let delta = [(pos[0] - prev[0]) as f32, (pos[1] - prev[1]) as f32];
            if self.left_down {
                self.drag_px = [self.drag_px[0] + delta[0], self.drag_px[1] + delta[1]];
            }
            if self.right_down || self.middle_down {
                self.pan_px = [self.pan_px[0] + delta[0], self.pan_px[1] + delta[1]];
            }
            if let Some(travel) = self.left_travel_px {
                self.left_travel_px = Some(travel + delta[0].hypot(delta[1]));
            }
        }
        self.cursor_px = Some(pos);
    }

    fn press(&mut self, button: Button) {
        match button {
            Button::Left => {
                self.left_down = true;
                self.left_travel_px = Some(0.0);
            }
            Button::Right => self.right_down = true,
            Button::Middle => self.middle_down = true,
        }
    }

    fn release(&mut self, button: Button) {
        match button {
            Button::Left => {
                if let (true, Some(travel), Some(pos)) =
                    (self.left_down, self.left_travel_px, self.cursor_px)
                    && travel <= CLICK_MAX_TRAVEL_PX
                {
                    self.click_px = Some([pos[0] as f32, pos[1] as f32]);
                }
                self.left_down = false;
                self.left_travel_px = None;
            }
            Button::Right => self.right_down = false,
            Button::Middle => self.middle_down = false,
        }
    }

    fn set_key(&mut self, key: NavKey, pressed: bool) {
        match key {
            NavKey::Forward => self.keys.forward = pressed,
            NavKey::Back => self.keys.back = pressed,
            NavKey::Left => self.keys.left = pressed,
            NavKey::Right => self.keys.right = pressed,
            NavKey::Up => self.keys.up = pressed,
            NavKey::Down => self.keys.down = pressed,
            NavKey::RollLeft => self.keys.roll_left = pressed,
            NavKey::RollRight => self.keys.roll_right = pressed,
            NavKey::Fast => self.keys.fast = pressed,
            NavKey::Escape => self.cancel |= pressed,
        }
    }

    /// Perte du focus : tout est relâché, glisser et clic en cours annulés (déplacements déjà cumulés gardés).
    fn release_all(&mut self) {
        self.left_down = false;
        self.right_down = false;
        self.middle_down = false;
        self.left_travel_px = None;
        self.keys = KeyState::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEWPORT: [u32; 2] = [1920, 1080];

    fn run(events: &[(RawInput, bool)]) -> InputAccumulator {
        events
            .iter()
            .fold(InputAccumulator::new(), |acc, (raw, consumed)| {
                acc.apply(*raw, *consumed)
            })
    }

    fn free(raw: RawInput) -> (RawInput, bool) {
        (raw, false)
    }

    fn btn(button: Button, pressed: bool) -> (RawInput, bool) {
        free(RawInput::Button { button, pressed })
    }

    fn mv(x: f64, y: f64) -> (RawInput, bool) {
        free(RawInput::CursorMoved([x, y]))
    }

    fn key(key: NavKey, pressed: bool) -> (RawInput, bool) {
        free(RawInput::Key { key, pressed })
    }

    #[test]
    fn left_drag_accumulates_drag_px() {
        let acc = run(&[
            mv(100.0, 100.0),
            mv(110.0, 95.0),
            btn(Button::Left, true),
            mv(130.0, 105.0),
            mv(125.0, 125.0),
        ]);
        let (input, _) = acc.take_frame(VIEWPORT);
        assert_eq!(input.drag_px, [-5.0 + 20.0, 20.0 + 10.0]);
        assert_eq!(input.pan_px, [0.0, 0.0]);
        let acc = run(&[mv(0.0, 0.0), mv(50.0, 50.0)]);
        assert_eq!(acc.take_frame(VIEWPORT).0.drag_px, [0.0, 0.0]);
    }

    #[test]
    fn right_or_middle_drag_accumulates_pan_px() {
        for button in [Button::Right, Button::Middle] {
            let acc = run(&[
                mv(10.0, 10.0),
                btn(button, true),
                mv(40.0, 5.0),
                mv(41.0, 7.0),
            ]);
            let (input, _) = acc.take_frame(VIEWPORT);
            assert_eq!(input.pan_px, [31.0, -3.0]);
            assert_eq!(input.drag_px, [0.0, 0.0]);
        }
        let acc = run(&[mv(0.0, 0.0), mv(9.0, 9.0)]);
        assert_eq!(acc.take_frame(VIEWPORT).0.pan_px, [0.0, 0.0]);
    }

    #[test]
    fn wheel_lines_and_pixels_become_notches() {
        let acc = run(&[free(RawInput::WheelLines(1.0))]);
        assert_eq!(acc.take_frame(VIEWPORT).0.scroll, 1.0);
        let acc = run(&[free(RawInput::WheelPixels(PIXELS_PER_WHEEL_LINE))]);
        assert_eq!(acc.take_frame(VIEWPORT).0.scroll, 1.0);
        let acc = run(&[
            free(RawInput::WheelLines(-2.0)),
            free(RawInput::WheelPixels(-20.0)),
        ]);
        assert_eq!(acc.take_frame(VIEWPORT).0.scroll, -2.5);
    }

    #[test]
    fn short_left_click_becomes_click_px_and_a_drag_does_not() {
        let click = run(&[
            mv(200.0, 300.0),
            btn(Button::Left, true),
            mv(202.0, 302.0),
            btn(Button::Left, false),
        ]);
        assert_eq!(click.take_frame(VIEWPORT).0.click_px, Some([202.0, 302.0]));
        let drag = run(&[
            mv(200.0, 300.0),
            btn(Button::Left, true),
            mv(205.0, 300.0),
            btn(Button::Left, false),
        ]);
        assert_eq!(drag.take_frame(VIEWPORT).0.click_px, None);
        let right = run(&[
            mv(1.0, 1.0),
            btn(Button::Right, true),
            btn(Button::Right, false),
        ]);
        assert_eq!(right.take_frame(VIEWPORT).0.click_px, None);
    }

    #[test]
    fn keys_map_by_physical_position() {
        let expected = [
            (KeyCode::KeyW, NavKey::Forward),
            (KeyCode::KeyS, NavKey::Back),
            (KeyCode::KeyA, NavKey::Left),
            (KeyCode::KeyD, NavKey::Right),
            (KeyCode::KeyR, NavKey::Up),
            (KeyCode::KeyF, NavKey::Down),
            (KeyCode::KeyQ, NavKey::RollLeft),
            (KeyCode::KeyE, NavKey::RollRight),
            (KeyCode::ShiftLeft, NavKey::Fast),
            (KeyCode::ShiftRight, NavKey::Fast),
            (KeyCode::Escape, NavKey::Escape),
        ];
        for (code, nav) in expected {
            assert_eq!(nav_key(code), Some(nav), "{code:?}");
        }
        assert_eq!(nav_key(KeyCode::KeyZ), None);
        assert_eq!(nav_key(KeyCode::Space), None);
        let acc = run(&[
            key(NavKey::Forward, true),
            key(NavKey::Left, true),
            key(NavKey::Up, true),
        ]);
        let keys = acc.take_frame(VIEWPORT).0.keys;
        assert!(keys.forward && keys.left && keys.up && !keys.back && !keys.right && !keys.down);
        let acc = run(&[
            key(NavKey::Down, true),
            key(NavKey::RollLeft, true),
            key(NavKey::RollRight, true),
            key(NavKey::Fast, true),
        ]);
        let keys = acc.take_frame(VIEWPORT).0.keys;
        assert!(keys.down && keys.roll_left && keys.roll_right && keys.fast);
        let (input, _) = run(&[key(NavKey::Escape, true)]).take_frame(VIEWPORT);
        assert!(input.cancel);
    }

    #[test]
    fn events_consumed_by_the_ui_do_not_reach_navigation_but_releases_do() {
        let acc = run(&[
            mv(0.0, 0.0),
            (
                RawInput::Button {
                    button: Button::Left,
                    pressed: true,
                },
                true,
            ),
            mv(30.0, 0.0),
            (RawInput::WheelLines(3.0), true),
            (
                RawInput::Key {
                    key: NavKey::Forward,
                    pressed: true,
                },
                true,
            ),
            (
                RawInput::Key {
                    key: NavKey::Escape,
                    pressed: true,
                },
                true,
            ),
        ]);
        let (input, _) = acc.take_frame(VIEWPORT);
        assert_eq!(input.drag_px, [0.0, 0.0]);
        assert_eq!(input.scroll, 0.0);
        assert!(!input.keys.forward && !input.cancel);
        // Appui non consommé, relâché consommé : appliqué, rien ne reste tenu.
        let acc = run(&[
            mv(0.0, 0.0),
            btn(Button::Right, true),
            key(NavKey::Forward, true),
            (
                RawInput::Button {
                    button: Button::Right,
                    pressed: false,
                },
                true,
            ),
            (
                RawInput::Key {
                    key: NavKey::Forward,
                    pressed: false,
                },
                true,
            ),
            mv(20.0, 0.0),
        ]);
        let (input, _) = acc.take_frame(VIEWPORT);
        assert_eq!(input.pan_px, [0.0, 0.0]);
        assert!(!input.keys.forward);
    }

    #[test]
    fn focus_lost_releases_everything() {
        let acc = run(&[
            mv(0.0, 0.0),
            btn(Button::Left, true),
            btn(Button::Right, true),
            btn(Button::Middle, true),
            key(NavKey::Forward, true),
            key(NavKey::Fast, true),
            free(RawInput::FocusLost),
            mv(2.0, 0.0),
            btn(Button::Left, false),
        ]);
        let (input, _) = acc.take_frame(VIEWPORT);
        assert_eq!(input.keys, KeyState::default());
        assert_eq!(input.drag_px, [0.0, 0.0]);
        assert_eq!(input.pan_px, [0.0, 0.0]);
        assert_eq!(input.click_px, None, "le glisser en cours est annulé");
    }

    #[test]
    fn take_frame_resets_deltas_and_keeps_held_keys() {
        let acc = run(&[
            mv(0.0, 0.0),
            btn(Button::Left, true),
            mv(10.0, 10.0),
            free(RawInput::WheelLines(2.0)),
            key(NavKey::Forward, true),
            key(NavKey::Escape, true),
        ]);
        let (first, next) = acc.take_frame(VIEWPORT);
        assert_eq!(first.drag_px, [10.0, 10.0]);
        assert_eq!(first.scroll, 2.0);
        assert!(first.keys.forward && first.cancel);
        assert_eq!(first.viewport_px, VIEWPORT);
        let (second, _) = next.take_frame([800, 600]);
        assert_eq!(second.drag_px, [0.0, 0.0]);
        assert_eq!(second.pan_px, [0.0, 0.0]);
        assert_eq!(second.scroll, 0.0);
        assert_eq!(second.click_px, None);
        assert!(!second.cancel);
        assert!(second.keys.forward, "touche tenue gardée");
        assert_eq!(second.viewport_px, [800, 600]);
        // Le bouton gauche reste tenu : le glisser continue à la trame suivante.
        let (third, _) = next
            .apply(RawInput::CursorMoved([15.0, 10.0]), false)
            .take_frame(VIEWPORT);
        assert_eq!(third.drag_px, [5.0, 0.0]);
    }
}

#[cfg(test)]
mod ui_keeps_tests {
    use super::*;

    #[test]
    fn the_wheel_crosses_a_marker_label_but_not_a_panel_and_the_buttons_stay_with_the_label() {
        let wheel = RawInput::WheelLines(1.0);
        let press = RawInput::Button {
            button: Button::Left,
            pressed: true,
        };
        assert!(
            !ui_keeps(&wheel, true, true),
            "molette sur un libellé : à la navigation"
        );
        assert!(
            ui_keeps(&wheel, true, false),
            "molette sur un panneau : à l'interface"
        );
        assert!(
            ui_keeps(&press, true, true),
            "appui sur un libellé : à l'interface"
        );
        assert!(
            !ui_keeps(&wheel, false, false),
            "non consommé : à la navigation"
        );
        // Et l'accumulateur applique bien la molette quand elle n'est plus consommée.
        let scrolled = InputAccumulator::new().apply(wheel, ui_keeps(&wheel, true, true));
        assert!(scrolled.take_frame([1920, 1080]).0.scroll > 0.0);
    }
}
