//! Clés de messages de `model` (lot P7). Textes : `locales/{en,fr}/errors-model.ftl`. Arguments : voir
//! `ModelError::message_args` (`category`, `object`, `key`, `value`).

pub const UNKNOWN_CATEGORY: &str = "model-unknown-category";
pub const DUPLICATE_CATEGORY: &str = "model-duplicate-category";
pub const DUPLICATE_OBJECT: &str = "model-duplicate-object";
pub const UNKNOWN_OBJECT: &str = "model-unknown-object";
pub const MISSING_PROPERTY: &str = "model-missing-property";
pub const OUT_OF_RANGE: &str = "model-out-of-range";
pub const NON_FINITE: &str = "model-non-finite";
pub const UNIT_MISMATCH: &str = "model-unit-mismatch";

pub const ALL: &[&str] = &[
    UNKNOWN_CATEGORY,
    DUPLICATE_CATEGORY,
    DUPLICATE_OBJECT,
    UNKNOWN_OBJECT,
    MISSING_PROPERTY,
    OUT_OF_RANGE,
    NON_FINITE,
    UNIT_MISMATCH,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_unique_and_prefixed() {
        assert!(ALL.iter().all(|k| k.starts_with("model-")));
        assert_eq!(ALL.len(), 8);
        let mut sorted = ALL.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), ALL.len());
    }
}
