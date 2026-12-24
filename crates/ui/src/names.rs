//! Noms affichés des objets et entrées de l'index de recherche (lot U2c, plan U2 § 2.2 et § 2.6, EF-10b, D68).

use std::collections::BTreeMap;

use pandora_data::DataSet;
use pandora_data::initial::FIRST_RUNTIME_OBJECT_ID;
use pandora_data::testmasses::FIRST_TESTMASS_OBJECT_ID;
use pandora_i18n::keys::ui;
use pandora_i18n::{Catalog, Lang};
use pandora_model::{CategoryRegistry, DynamicsRole, Object, ObjectId, ObjectStore, Provenance};

use crate::ui::UiView;
use pandora_navigation::search::SearchEntry;

use crate::format::translate_if_known;

/// Noms (anglais) des corps de catégorie `moon` des données, par identifiant : lus une fois par l'hôte. Une lune absorbée
/// ou retirée n'est plus dans la table d'objets du monde ; cette table permet de la reconnaître et de la nommer encore.
pub type MoonNames = BTreeMap<ObjectId, String>;

/// Table d'objets lue par un cache. Elle est GARDÉE : son adresse, qui l'identifie, ne peut pas resservir pour une
/// autre table tant que le cache la compare (sinon un changement passerait inaperçu).
#[derive(Debug, Clone)]
pub(crate) struct KeptTable(ObjectStore);

impl KeptTable {
    pub(crate) fn of(objects: &ObjectStore) -> Self {
        Self(objects.clone())
    }
}

impl PartialEq for KeptTable {
    fn eq(&self, other: &Self) -> bool {
        self.0.table_id() == other.0.table_id()
    }
}

/// Noms (anglais) de tous les corps des données : un corps absorbé n'est plus dans la table d'objets, son rapport le nomme.
pub type BodyNames = BTreeMap<ObjectId, String>;

pub fn body_names(ds: &DataSet) -> BodyNames {
    ds.bodies.iter().map(|b| (b.id, b.name.clone())).collect()
}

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

/// Nom d'une partie d'un impact : l'objet s'il existe encore, sinon le corps des données, sinon le nom donné à sa
/// création, sinon « Astéroïde du catalogue » pour un petit corps du catalogue.
pub fn party_name(view: &UiView<'_>, catalog: &Catalog, id: u64) -> String {
    let object = ObjectId(id);
    if let Some(o) = view.objects.get(object) {
        return display_name(o, catalog);
    }
    if let Some(name) = view.body_names.get(&object) {
        return translate_if_known(catalog, &format!("body-{}", name.to_lowercase()))
            .unwrap_or_else(|| name.clone());
    }
    if (FIRST_TESTMASS_OBJECT_ID..FIRST_RUNTIME_OBJECT_ID).contains(&id) {
        return catalog.tr(ui::REPORT_CATALOG_BODY, &[]);
    }
    let created = view
        .event_log
        .iter()
        .filter(|e| e.payload.get("object").and_then(|v| v.as_u64()) == Some(id))
        .find_map(|e| e.payload.get("name").and_then(|v| v.as_str()));
    if let Some(name) = created {
        return name.to_owned();
    }
    shown_name(view, catalog, id)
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

/// Vrai si l'objet se cherche et se nomme à l'écran (D68, CA-208) : tout corps massif, et une masse-test seulement si
/// l'utilisateur l'a créée (provenance de l'objet `Created`, sans numéro Horizons ; elle la garde après modification,
/// rechargement et retour arrière). Les astéroïdes et comètes réels et les masses-tests générées restent hors liste.
pub fn is_listed(object: &Object, categories: &CategoryRegistry) -> bool {
    let test_mass = categories
        .get(&object.category)
        .is_some_and(|c| c.dynamics_role() == DynamicsRole::TestMass);
    !test_mass
        || (object.horizons_id.is_none() && matches!(object.provenance, Provenance::Created { .. }))
}

/// Entrées de l'index de recherche : les objets listés (`is_listed`), dans l'ordre des identifiants.
pub fn search_entries(
    objects: &ObjectStore,
    categories: &CategoryRegistry,
    catalog: &Catalog,
) -> Vec<SearchEntry> {
    objects
        .iter()
        .filter(|o| is_listed(o, categories))
        .map(|o| SearchEntry {
            id: o.id,
            names: names_of(o, catalog),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_table_never_equals_a_later_one() {
        // Sans la table gardée, l'allocateur rend souvent la même adresse à la table suivante.
        for _ in 0..200 {
            let first = ObjectStore::empty();
            let kept = KeptTable::of(&first);
            assert_eq!(kept, KeptTable::of(&first.clone()));
            drop(first);
            assert_ne!(kept, KeptTable::of(&ObjectStore::empty()));
        }
    }
}
