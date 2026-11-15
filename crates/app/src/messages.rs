//! Textes des boîtes de dialogue de démarrage, FR et EN ensemble (le `Catalog` de `i18n` n'existe qu'à partir de U2 et
//! l'exécutable n'a pas de console). Les messages de `RenderError` viennent des fichiers
//! `crates/i18n/locales/{en,fr}/errors-render.ftl` (même source que l'interface) ; un analyseur minimal lit les lignes
//! `clé = texte { $argument }`. À remplacer par `Catalog::tr` quand U2 est livré.

use pandora_render::RenderError;

const RENDER_EN: &str = include_str!("../../i18n/locales/en/errors-render.ftl");
const RENDER_FR: &str = include_str!("../../i18n/locales/fr/errors-render.ftl");

/// Titre des boîtes de dialogue.
pub const TITLE: &str = "Pandora";

/// Texte brut d'une clé dans une ressource Fluent simple (une ligne par message).
fn lookup<'a>(resource: &'a str, key: &str) -> Option<&'a str> {
    resource.lines().find_map(|line| {
        let (k, v) = line.split_once('=')?;
        (k.trim() == key).then(|| v.trim())
    })
}

/// Remplace `{ $nom }` par la valeur de l'argument correspondant.
fn substitute(template: &str, args: &[(String, String)]) -> String {
    args.iter()
        .fold(template.to_owned(), |text, (name, value)| {
            text.replace(&format!("{{ ${name} }}"), value)
        })
}

/// Message `key` dans les deux langues, anglais d'abord. Clé inconnue : la clé elle-même (jamais de panique).
pub fn bilingual(key: &str, args: &[(String, String)]) -> String {
    let one = |resource: &str| {
        lookup(resource, key).map_or_else(|| format!("⟦{key}⟧"), |t| substitute(t, args))
    };
    format!("{}\n\n{}", one(RENDER_EN), one(RENDER_FR))
}

/// Message d'une erreur de rendu, FR et EN.
pub fn render_error(error: &RenderError) -> String {
    bilingual(error.message_key(), &error.message_args())
}

/// Données introuvables : `searched` est le dossier de départ de la recherche.
pub fn data_not_found(searched: &str) -> String {
    format!(
        "Data folder not found (looked for data/sources.json from {searched}). Start Pandora from its folder or pass --root.\n\n\
         Dossier de données introuvable (data/sources.json cherché depuis {searched}). Lancez Pandora depuis son dossier ou utilisez --root."
    )
}

/// Échec de démarrage non classé (fenêtre, surface, boucle d'événements...).
pub fn startup_failure(detail: &str) -> String {
    format!("Pandora could not start: {detail}\n\nPandora n'a pas pu démarrer : {detail}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_adapter_message_has_both_languages_and_the_reason() {
        let text = render_error(&RenderError::NoCompatibleAdapter {
            reason: "aucun Vulkan".into(),
        });
        assert!(text.contains("No compatible graphics adapter"), "{text}");
        assert!(
            text.contains("Aucun adaptateur graphique compatible"),
            "{text}"
        );
        assert_eq!(text.matches("aucun Vulkan").count(), 2);
        assert!(!text.contains("{ $"));
    }

    #[test]
    fn every_render_key_exists_in_both_languages() {
        for key in pandora_i18n::keys::render::ALL {
            assert!(lookup(RENDER_EN, key).is_some(), "{key} (en)");
            assert!(lookup(RENDER_FR, key).is_some(), "{key} (fr)");
        }
    }

    #[test]
    fn unknown_keys_do_not_panic() {
        assert!(bilingual("nope", &[]).contains("⟦nope⟧"));
    }
}
