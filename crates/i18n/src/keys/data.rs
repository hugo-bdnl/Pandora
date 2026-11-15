//! Clés de messages de `data` (lot P2). Textes : `locales/{en,fr}/errors-data.ftl`. Arguments : voir
//! `DataError::message_args` (`path`, `message`, `t_tdb_s`, `expected`, `actual`).

pub const ROOT_NOT_FOUND: &str = "data-root-not-found";
pub const IO: &str = "data-io";
pub const SCHEMA: &str = "data-schema";
pub const OUT_OF_RANGE: &str = "data-out-of-range";
pub const MISSING_SOURCE: &str = "data-missing-source";
pub const DIGEST_MISMATCH: &str = "data-digest-mismatch";
/// Avertissement (pas une erreur) : jeu complet des masses-tests absent, repli sur l'échantillon (ADR-0019 point 4).
/// Argument : `path` (l'index du jeu complet qui manque).
pub const TESTMASSES_SAMPLE_FALLBACK: &str = "data-testmasses-sample-fallback";

pub const ALL: &[&str] = &[
    ROOT_NOT_FOUND,
    IO,
    SCHEMA,
    OUT_OF_RANGE,
    MISSING_SOURCE,
    DIGEST_MISMATCH,
    TESTMASSES_SAMPLE_FALLBACK,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_unique_and_prefixed() {
        assert!(ALL.iter().all(|k| k.starts_with("data-")));
        assert_eq!(ALL.len(), 7);
    }
}
