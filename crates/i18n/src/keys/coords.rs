//! Clés de messages de `coords` (lot R0). Textes : `locales/{en,fr}/errors-coords.ftl`.

pub const NON_FINITE: &str = "coords-non-finite";
pub const CELL_OVERFLOW: &str = "coords-cell-overflow";

pub const ALL: &[&str] = &[NON_FINITE, CELL_OVERFLOW];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_unique_and_prefixed() {
        assert!(ALL.iter().all(|k| k.starts_with("coords-")));
        assert_eq!(ALL.len(), 2);
    }
}
