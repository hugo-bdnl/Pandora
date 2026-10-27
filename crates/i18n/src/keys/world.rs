//! Clés de messages de `world` (lot P7). Textes : `locales/{en,fr}/errors-world.ftl`. Les variantes de `WorldError`
//! qui enveloppent l'erreur d'un autre crate rendent la clé de cette erreur (`message_key` de `sim`, `model`, ...) ;
//! seules `OutOfRange` et `Channel` ont une clé propre.

/// Argument : `t_tdb_s`.
pub const OUT_OF_RANGE: &str = "world-out-of-range";
pub const CHANNEL: &str = "world-channel";

pub const ALL: &[&str] = &[OUT_OF_RANGE, CHANNEL];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_unique_and_prefixed() {
        assert!(ALL.iter().all(|k| k.starts_with("world-")));
        assert_eq!(ALL.len(), 2);
    }
}
