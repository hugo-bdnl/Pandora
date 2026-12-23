//! Clés de messages du conteneur de partie de `scenario` (lot U4w, A-41, ADR-0027). Textes :
//! `locales/{en,fr}/errors-save.ftl`. Arguments : voir `SaveError::message_args`. Les arguments `detail` ne sont pas
//! dans les textes : `ui` les affiche sur une ligne à part (A-36). Les clés de cohérence du monde (`world-save-*`)
//! sont dans `keys/world.rs`.

pub const IO: &str = "save-io";
pub const TOO_LARGE: &str = "save-too-large";
pub const SIGNATURE: &str = "save-signature";
pub const VERSION_UNSUPPORTED: &str = "save-version-unsupported";
pub const STATE_OBSOLETE: &str = "save-state-obsolete";
/// Fichier d'E1.1, antérieur aux lunes (EF-46). Arguments : `version`.
pub const PRE_MOONS: &str = "save-pre-moons";
/// Partie d'avant le correctif des masses des systèmes de lunes (lot 4b). Sans argument.
pub const PRE_BARYCENTRE_GM: &str = "save-pre-barycentre-gm";
pub const SYNTAX: &str = "save-syntax";
pub const INVALID: &str = "save-invalid";
/// Arguments : `what` (`length`, `digest` ou `codec`).
pub const SECTION: &str = "save-section";

pub const ALL: &[&str] = &[
    IO,
    TOO_LARGE,
    SIGNATURE,
    VERSION_UNSUPPORTED,
    STATE_OBSOLETE,
    PRE_MOONS,
    PRE_BARYCENTRE_GM,
    SYNTAX,
    INVALID,
    SECTION,
];

#[cfg(test)]
mod tests {
    use super::ALL;

    const FR: &str = include_str!("../../locales/fr/errors-save.ftl");
    const EN: &str = include_str!("../../locales/en/errors-save.ftl");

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
        assert!(ALL.iter().all(|k| k.starts_with("save-")));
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
