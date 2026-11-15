//! Clés de messages de `render` (lot R0). Textes : `locales/{en,fr}/errors-render.ftl`.

pub const NO_ADAPTER: &str = "render-no-adapter";
pub const DRIVER_TOO_OLD: &str = "render-driver-too-old";
pub const SURFACE: &str = "render-surface";
pub const DEVICE: &str = "render-device";

pub const ALL: &[&str] = &[NO_ADAPTER, DRIVER_TOO_OLD, SURFACE, DEVICE];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_prefixed() {
        assert!(ALL.iter().all(|k| k.starts_with("render-")));
    }
}
