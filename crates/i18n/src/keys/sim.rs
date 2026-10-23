//! Clés de messages de `sim` (lot P1). Textes : `locales/{en,fr}/errors-sim.ftl`. Argument commun : `detail`
//! (texte technique de `SimError`, non traduit, pour le journal et le diagnostic).

pub const IO: &str = "sim-io";
pub const INVALID: &str = "sim-invalid";
pub const INTEGRATION: &str = "sim-integration";
pub const PRIMARY_WITHOUT_MASS: &str = "sim-primary-without-mass";

pub const ALL: &[&str] = &[IO, INVALID, INTEGRATION, PRIMARY_WITHOUT_MASS];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_unique_and_prefixed() {
        assert!(ALL.iter().all(|k| k.starts_with("sim-")));
        assert_eq!(ALL.len(), 4);
        let mut sorted = ALL.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), 4);
    }
}
