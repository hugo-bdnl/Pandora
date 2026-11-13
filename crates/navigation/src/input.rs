//! Entrée de navigation validée à la frontière (lot U1a) : `NavInput` brut -> `SafeInput`, jamais de NaN ni de
//! valeur démesurée au-delà de ce point. `dt` est validé ici aussi (secondes murales).

use crate::rig::{KeyState, NavInput};

/// Un glisser ne compte pas pour plus de 10 fois la taille de la fenêtre dans l'image.
pub(crate) const MAX_DRAG_WINDOWS: f64 = 10.0;
/// La molette ne compte pas pour plus de 50 crans par image.
pub(crate) const MAX_SCROLL_NOTCHES: f64 = 50.0;
/// Durée d'image maximale prise en compte (s) : un arrêt de l'image (import, saut de date) ne provoque pas de bond.
pub(crate) const MAX_FRAME_DT_S: f64 = 0.1;

/// Entrée de l'image, sûre : tous les nombres sont finis et bornés.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SafeInput {
    /// Glisser bouton gauche (px) ; nul si la fenêtre est vide.
    pub drag_px: [f64; 2],
    /// Glisser bouton droit ou du milieu (px) ; nul si la fenêtre est vide.
    pub pan_px: [f64; 2],
    /// Crans de molette (`+` = vers l'avant), bornés à ± 50.
    pub scroll_notches: f64,
    pub keys: KeyState,
    pub click_px: Option<[f64; 2]>,
    pub viewport_px: [u32; 2],
    pub cancel: bool,
}

/// `value` si finie, sinon 0, bornée à `[-limit ; limit]`.
fn finite_clamped(value: f64, limit: f64) -> f64 {
    if value.is_finite() {
        value.clamp(-limit, limit)
    } else {
        0.0
    }
}

/// Un déplacement en pixels par axe : borné à `MAX_DRAG_WINDOWS` fenêtres, nul si la fenêtre est vide.
fn safe_motion_px(raw: [f32; 2], viewport_px: [u32; 2]) -> [f64; 2] {
    let [w, h] = viewport_px.map(f64::from);
    if w == 0.0 || h == 0.0 {
        return [0.0; 2];
    }
    [
        finite_clamped(f64::from(raw[0]), MAX_DRAG_WINDOWS * w),
        finite_clamped(f64::from(raw[1]), MAX_DRAG_WINDOWS * h),
    ]
}

impl From<&NavInput> for SafeInput {
    fn from(raw: &NavInput) -> Self {
        let click_px = raw
            .click_px
            .filter(|p| p.iter().all(|c| c.is_finite()))
            .map(|p| p.map(f64::from));
        Self {
            drag_px: safe_motion_px(raw.drag_px, raw.viewport_px),
            pan_px: safe_motion_px(raw.pan_px, raw.viewport_px),
            scroll_notches: finite_clamped(f64::from(raw.scroll), MAX_SCROLL_NOTCHES),
            keys: raw.keys,
            click_px,
            viewport_px: raw.viewport_px,
            cancel: raw.cancel,
        }
    }
}

impl SafeInput {
    /// Hauteur de la fenêtre en pixels (le glisser est exprimé en hauteurs d'écran).
    pub(crate) fn height_px(&self) -> f64 {
        f64::from(self.viewport_px[1])
    }

    /// Une action de l'utilisateur interrompt un vol : glisser, déplacement, molette, clic, touche de mouvement ou
    /// de roulis, Échap. La touche Maj seule n'est pas une action.
    pub(crate) fn is_user_action(&self) -> bool {
        self.drag_px != [0.0; 2]
            || self.wants_free_navigation()
            || self.wants_roll()
            || self.scroll_notches != 0.0
            || self.click_px.is_some()
            || self.cancel
    }

    /// Roulis (Q/E) : disponible en orbite et en suivi (tableau Q2), il ne quitte pas le corps.
    pub(crate) fn wants_roll(&self) -> bool {
        self.keys.roll_left || self.keys.roll_right
    }

    /// Déplacement latéral ou touche de mouvement : quitte le corps et passe en navigation libre.
    pub(crate) fn wants_free_navigation(&self) -> bool {
        let k = &self.keys;
        self.pan_px != [0.0; 2] || k.forward || k.back || k.left || k.right || k.up || k.down
    }
}

/// `dt` de l'image, validé : non fini ou négatif -> 0 ; au-delà de `MAX_FRAME_DT_S` -> `MAX_FRAME_DT_S`.
pub(crate) fn sanitize_dt_s(dt_s: f64) -> f64 {
    if dt_s.is_finite() && dt_s > 0.0 {
        dt_s.min(MAX_FRAME_DT_S)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw() -> NavInput {
        NavInput {
            drag_px: [0.0; 2],
            pan_px: [0.0; 2],
            scroll: 0.0,
            keys: KeyState::default(),
            click_px: None,
            viewport_px: [1920, 1080],
            cancel: false,
        }
    }

    #[test]
    fn non_finite_fields_become_zero() {
        let input = NavInput {
            drag_px: [f32::NAN, f32::INFINITY],
            pan_px: [f32::NEG_INFINITY, 1.0],
            scroll: f32::NAN,
            click_px: Some([f32::NAN, 1.0]),
            ..raw()
        };
        let safe = SafeInput::from(&input);
        assert_eq!(safe.drag_px, [0.0; 2]);
        assert_eq!(safe.pan_px, [0.0, 1.0]);
        assert_eq!(safe.scroll_notches, 0.0);
        assert_eq!(safe.click_px, None);
    }

    #[test]
    fn motion_and_scroll_are_bounded() {
        let input = NavInput {
            drag_px: [1.0e9, -1.0e9],
            scroll: -1.0e9,
            ..raw()
        };
        let safe = SafeInput::from(&input);
        assert_eq!(safe.drag_px, [19_200.0, -10_800.0]);
        assert_eq!(safe.scroll_notches, -50.0);
    }

    #[test]
    fn an_empty_window_ignores_rotation_and_pan() {
        let input = NavInput {
            drag_px: [5.0, 5.0],
            pan_px: [5.0, 5.0],
            viewport_px: [0, 1080],
            ..raw()
        };
        let safe = SafeInput::from(&input);
        assert_eq!((safe.drag_px, safe.pan_px), ([0.0; 2], [0.0; 2]));
        assert!(!safe.is_user_action());
    }

    #[test]
    fn user_actions_are_detected_but_shift_alone_is_not_one() {
        assert!(!SafeInput::from(&raw()).is_user_action());
        let fast = NavInput {
            keys: KeyState {
                fast: true,
                ..KeyState::default()
            },
            ..raw()
        };
        assert!(!SafeInput::from(&fast).is_user_action());
        for input in [
            NavInput {
                drag_px: [1.0, 0.0],
                ..raw()
            },
            NavInput {
                pan_px: [0.0, 1.0],
                ..raw()
            },
            NavInput {
                scroll: 1.0,
                ..raw()
            },
            NavInput {
                click_px: Some([1.0, 1.0]),
                ..raw()
            },
            NavInput {
                cancel: true,
                ..raw()
            },
            NavInput {
                keys: KeyState {
                    roll_left: true,
                    ..KeyState::default()
                },
                ..raw()
            },
        ] {
            assert!(SafeInput::from(&input).is_user_action(), "{input:?}");
        }
    }

    #[test]
    fn roll_is_an_action_but_does_not_leave_the_body() {
        let roll = NavInput {
            keys: KeyState {
                roll_right: true,
                ..KeyState::default()
            },
            ..raw()
        };
        let safe = SafeInput::from(&roll);
        assert!(safe.wants_roll() && safe.is_user_action());
        assert!(!safe.wants_free_navigation());
    }

    #[test]
    fn dt_is_validated() {
        assert_eq!(sanitize_dt_s(0.016), 0.016);
        assert_eq!(sanitize_dt_s(10.0), MAX_FRAME_DT_S);
        for bad in [f64::NAN, -1.0, f64::INFINITY, f64::NEG_INFINITY, 0.0] {
            assert_eq!(sanitize_dt_s(bad), 0.0);
        }
    }
}
