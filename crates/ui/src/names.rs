//! Noms affichés des objets et entrées de l'index de recherche (lot U2c, plan U2 § 2.2 et § 2.6, EF-10b, D68).

use pandora_i18n::{Catalog, Lang};
use pandora_model::{CategoryRegistry, DynamicsRole, Object, ObjectStore};
use pandora_navigation::search::SearchEntry;

use crate::format::translate_if_known;

/// Nom affiché : clé `body-<nom anglais en minuscules>` si l'objet a un `horizons_id` et que la clé existe,
/// `Object::name` tel quel sinon (objet créé par l'utilisateur).
pub fn display_name(object: &Object, catalog: &Catalog) -> String {
    if object.horizons_id.is_some()
        && let Some(name) =
            translate_if_known(catalog, &format!("body-{}", object.name.to_lowercase()))
    {
        return name;
    }
    object.name.clone()
}

/// Un objet de l'index : ses noms anglais et français puis `Object::name`, sans doublon, dans cet ordre.
fn names_of(object: &Object, catalog: &Catalog) -> Vec<String> {
    let mut names: Vec<String> = Vec::with_capacity(3);
    for name in [
        display_name(object, &catalog.with_lang(Lang::En)),
        display_name(object, &catalog.with_lang(Lang::Fr)),
        object.name.clone(),
    ] {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

/// Entrées de l'index de recherche : tous les objets sauf les masses-tests (D68), dans l'ordre des identifiants.
pub fn search_entries(
    objects: &ObjectStore,
    categories: &CategoryRegistry,
    catalog: &Catalog,
) -> Vec<SearchEntry> {
    objects
        .iter()
        .filter(|o| {
            !categories
                .get(&o.category)
                .is_some_and(|c| c.dynamics_role() == DynamicsRole::TestMass)
        })
        .map(|o| SearchEntry {
            id: o.id,
            names: names_of(o, catalog),
        })
        .collect()
}
