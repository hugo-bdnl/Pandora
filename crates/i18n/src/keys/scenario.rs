//! Clés de messages de `scenario` (lot P8a). Textes : `locales/{en,fr}/errors-scenario.ftl`. Arguments : voir
//! `ImportError::message_args`, `ExportError::message_args` et `ImportWarning::message_args`.

pub const TOO_LARGE: &str = "scenario-too-large";
pub const IO: &str = "scenario-io";
pub const SYNTAX: &str = "scenario-syntax";
pub const UNKNOWN_FORMAT: &str = "scenario-unknown-format";
pub const UNSUPPORTED_VERSION: &str = "scenario-unsupported-version";
/// Fichier d'E1.1, antérieur aux lunes (EF-46). Arguments : `version`.
pub const PRE_MOONS: &str = "scenario-pre-moons";
pub const INVALID: &str = "scenario-invalid";
pub const DUPLICATE_ID: &str = "scenario-duplicate-id";
pub const ID_COLLISION: &str = "scenario-id-collision";
pub const EPOCH_OUT_OF_RANGE: &str = "scenario-epoch-out-of-range";
pub const UNKNOWN_MESSAGE_KEY: &str = "scenario-unknown-message-key";
pub const EVENT_INVALID: &str = "scenario-event-invalid";
pub const LIMIT_EXCEEDED: &str = "scenario-limit-exceeded";
pub const NON_FINITE: &str = "scenario-non-finite";
pub const SIMULATION_EVENT: &str = "scenario-simulation-event";
pub const UNKNOWN_GENERATOR: &str = "scenario-unknown-generator";
pub const EXPORT_IO: &str = "scenario-export-io";
pub const EXPORT_NON_FINITE: &str = "scenario-export-non-finite";
pub const EXPORT_TOO_LARGE: &str = "scenario-export-too-large";
pub const EXPORT_LIMIT_EXCEEDED: &str = "scenario-export-limit-exceeded";
pub const WARNING_DATA_DIGEST: &str = "scenario-warning-data-digest";
pub const WARNING_GENERATOR_VERSION: &str = "scenario-warning-generator-version";
pub const WARNING_OTHER_BUILD: &str = "scenario-warning-other-build";

pub const ALL: &[&str] = &[
    TOO_LARGE,
    IO,
    SYNTAX,
    UNKNOWN_FORMAT,
    UNSUPPORTED_VERSION,
    PRE_MOONS,
    INVALID,
    DUPLICATE_ID,
    ID_COLLISION,
    EPOCH_OUT_OF_RANGE,
    UNKNOWN_MESSAGE_KEY,
    EVENT_INVALID,
    LIMIT_EXCEEDED,
    NON_FINITE,
    SIMULATION_EVENT,
    UNKNOWN_GENERATOR,
    EXPORT_IO,
    EXPORT_NON_FINITE,
    EXPORT_TOO_LARGE,
    EXPORT_LIMIT_EXCEEDED,
    WARNING_DATA_DIGEST,
    WARNING_GENERATOR_VERSION,
    WARNING_OTHER_BUILD,
];

#[cfg(test)]
mod tests {
    use super::ALL;

    const FR: &str = include_str!("../../locales/fr/errors-scenario.ftl");
    const EN: &str = include_str!("../../locales/en/errors-scenario.ftl");

    /// `(clé, variables triées)` de chaque message d'un fichier `.ftl` (une ligne par message).
    fn messages(text: &str) -> Vec<(String, Vec<String>)> {
        let mut out: Vec<(String, Vec<String>)> = text
            .lines()
            .filter(|l| !l.starts_with('#') && l.contains(" = "))
            .map(|l| {
                let (key, body) = l.split_once(" = ").expect("clé = texte");
                let mut vars: Vec<String> = body
                    .split("{ $")
                    .skip(1)
                    .map(|rest| rest.split_once(" }").expect("variable fermée").0.to_owned())
                    .collect();
                vars.sort_unstable();
                vars.dedup();
                (key.to_owned(), vars)
            })
            .collect();
        out.sort();
        out
    }

    #[test]
    fn keys_are_unique_and_prefixed() {
        let mut keys = ALL.to_vec();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), ALL.len());
        assert!(ALL.iter().all(|k| k.starts_with("scenario-")));
    }

    #[test]
    fn every_key_has_a_message_in_both_languages_with_the_same_variables() {
        let (fr, en) = (messages(FR), messages(EN));
        assert_eq!(
            fr, en,
            "mêmes clés et mêmes variables en français et en anglais"
        );
        let mut defined: Vec<&str> = fr.iter().map(|(k, _)| k.as_str()).collect();
        defined.sort_unstable();
        let mut registered = ALL.to_vec();
        registered.sort_unstable();
        assert_eq!(defined, registered, "clés enregistrées = clés des .ftl");
    }
}
