//! Noms affichés des objets et entrées de l'index de recherche (lot U2c, plan U2 § 2.2 et § 2.6, EF-10b, D68).

use std::collections::BTreeMap;

use pandora_data::DataSet;
use pandora_i18n::{Catalog, Lang};
use pandora_model::{CategoryRegistry, DynamicsRole, Object, ObjectId, ObjectStore};

use crate::ui::UiView;
use pandora_navigation::search::SearchEntry;

use crate::format::translate_if_known;

/// Noms (anglais) des corps de catégorie `moon` des données, par identifiant : lus une fois par l'hôte. Une lune absorbée
/// ou retirée n'est plus dans la table d'objets du monde ; cette table permet de la reconnaître et de la nommer encore.
pub type MoonNames = BTreeMap<ObjectId, String>;

/// Catégorie des lunes (`content::categories::Moon`).
const MOON_CATEGORY: &str = "moon";

/// Table des lunes des données (EF-45).
pub fn moon_names(ds: &DataSet) -> MoonNames {
    ds.bodies
        .iter()
        .filter(|b| b.category.0 == MOON_CATEGORY)
        .map(|b| (b.id, b.name.clone()))
        .collect()
}

/// Vrai si `id` est une lune : catégorie `moon` dans le monde, sinon (absorbée, retirée) présente dans les données.
pub fn is_moon(view: &UiView<'_>, id: u64) -> bool {
    match view.objects.get(ObjectId(id)) {
        Some(o) => o.category.0 == MOON_CATEGORY,
        None => view.moon_names.contains_key(&ObjectId(id)),
    }
}

/// Nom affiché d'un objet par identifiant : son nom courant s'il existe, sinon celui des données (traduit), sinon `#id`.
pub fn shown_name(view: &UiView<'_>, catalog: &Catalog, id: u64) -> String {
    if let Some(o) = view.objects.get(ObjectId(id)) {
        return display_name(o, catalog);
    }
    match view.moon_names.get(&ObjectId(id)) {
        Some(name) => translate_if_known(catalog, &format!("body-{}", name.to_lowercase()))
            .unwrap_or_else(|| name.clone()),
        None => format!("#{id}"),
    }
}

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
