//! Noms affichés des objets et entrées de l'index de recherche (lot U2c, plan U2 § 2.2 et § 2.6, EF-10b, D68).

use std::collections::BTreeMap;

use pandora_data::DataSet;
use pandora_data::initial::FIRST_RUNTIME_OBJECT_ID;
use pandora_data::testmasses::FIRST_TESTMASS_OBJECT_ID;
use pandora_events::{DEBRIS_PROPERTY, EventEnvelope, is_real_visitor};
use pandora_i18n::keys::{disruption as tx, ui};
use pandora_i18n::{Arg, Catalog, Lang};
use pandora_model::{
    CategoryRegistry, DynamicsRole, Object, ObjectId, ObjectStore, PropertyKey, Provenance,
};

use crate::ui::UiView;
use crate::visitor::is_real_id;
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

/// Visiteurs réels compris : supprimé ou absorbé, un visiteur garde son nom.
pub fn body_names(ds: &DataSet) -> BodyNames {
    let visitors = ds.visitors.iter().flat_map(|set| &set.visitors);
    ds.bodies
        .iter()
        .map(|b| (b.id, b.name.clone()))
        .chain(visitors.map(|v| (v.id, v.name.clone())))
        .collect()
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

/// Plage des identifiants des seconds amas d'une rupture (`content::events::disruption`) : sous le premier identifiant
/// d'exécution, dans la plage des masses-tests. Leur décalage redonne l'astre rompu (test de bout en bout d'`app`).
const FRAGMENT_ID_BASE: u64 = 1 << 31;
const FRAGMENT_ID_SPAN: u64 = 1 << 30;
/// Type d'événement d'une rupture (`content::events::disruption::KIND`).
pub(crate) const KIND_DISRUPTION: &str = "disruption";

/// Astre rompu dont `id` est le second amas ; `None` pour tout autre identifiant.
pub fn fragment_of(id: u64) -> Option<u64> {
    let offset = id
        .checked_sub(FRAGMENT_ID_BASE)
        .filter(|o| *o < 2 * FRAGMENT_ID_SPAN)?;
    Some(match offset.checked_sub(FRAGMENT_ID_SPAN) {
        None => offset,
        Some(runtime) => FIRST_RUNTIME_OBJECT_ID + runtime,
    })
}

/// Masse-test du catalogue (ou de charge) : ni un corps des données, ni un objet créé, ni un second amas.
pub fn is_catalog_body(id: u64) -> bool {
    (FIRST_TESTMASS_OBJECT_ID..FIRST_RUNTIME_OBJECT_ID).contains(&id)
        && fragment_of(id).is_none()
        && !is_real_id(id)
}

/// L'objet est-il un amas de débris ?
pub fn is_cluster(object: &Object) -> bool {
    object
        .properties
        .contains_key(&PropertyKey::new(DEBRIS_PROPERTY))
}

/// Rupture au journal qui nomme `id` et que l'hôte n'ignore pas, à la date affichée.
fn disruption_of<'a>(view: &UiView<'a>, id: u64) -> Option<&'a EventEnvelope> {
    let names =
        |e: &EventEnvelope| e.payload.get("object").and_then(serde_json::Value::as_u64) == Some(id);
    view.event_log.iter().find(|e| {
        e.kind.0 == KIND_DISRUPTION
            && e.epoch_tdb_s <= view.t_tdb_s
            && !view.event_statuses.skipped.contains_key(&e.id)
            && names(e)
    })
}

/// Jusqu'à quelle date `id` a été une lune : infinie si elle l'est encore, celle de sa rupture sinon ; `None` : jamais.
pub(crate) fn moon_until(view: &UiView<'_>, id: u64) -> Option<f64> {
    if is_moon(view, id) {
        return Some(f64::INFINITY);
    }
    let broken = disruption_of(view, id)?;
    let recorded = broken.payload.pointer("/record/category");
    let moon = view.moon_names.contains_key(&ObjectId(id))
        || recorded.and_then(serde_json::Value::as_str) == Some(MOON_CATEGORY);
    moon.then_some(broken.epoch_tdb_s)
}

/// Vrai si `id` est une lune : catégorie `moon` dans le monde, sinon (absorbée, retirée) présente dans les données et
/// jamais rompue.
pub fn is_moon(view: &UiView<'_>, id: u64) -> bool {
    match view.objects.get(ObjectId(id)) {
        Some(o) => o.category.0 == MOON_CATEGORY,
        None => view.moon_names.contains_key(&ObjectId(id)) && disruption_of(view, id).is_none(),
    }
}

/// Nom tel que les polices d'egui peuvent le dessiner : aucune n'a l'okina (U+02BB, « ʻOumuamua »), Ubuntu a la
/// guillemet ouvrante simple (U+2018), de même dessin. La recherche ignore les deux.
pub(crate) fn legible(name: &str) -> String {
    name.replace('\u{2bb}', "\u{2018}")
}

fn data_name(catalog: &Catalog, name: &str) -> String {
    translate_if_known(catalog, &format!("body-{}", name.to_lowercase()))
        .unwrap_or_else(|| legible(name))
}

/// Nom donné à la création d'un objet qui n'est plus au monde.
fn created_name<'a>(view: &UiView<'a>, id: u64) -> Option<&'a str> {
    view.event_log
        .iter()
        .filter(|e| e.payload.get("object").and_then(|v| v.as_u64()) == Some(id))
        .find_map(|e| e.payload.get("name").and_then(|v| v.as_str()))
}

pub(crate) fn cluster_name(catalog: &Catalog, body: &str, second: bool) -> String {
    let key = if second {
        tx::SECOND_CLUSTER
    } else {
        tx::CLUSTER
    };
    catalog.tr(key, &[("name", Arg::Str(body))])
}

/// Nom du second amas d'un astre nommé `name` par le moteur : traduit si l'astre vient des données.
pub(crate) fn second_cluster_name(catalog: &Catalog, of: u64, name: &str) -> String {
    let body = if of < FIRST_RUNTIME_OBJECT_ID {
        data_name(catalog, name)
    } else {
        name.to_owned()
    };
    cluster_name(catalog, &body, true)
}

/// Nom d'un objet qui n'est plus au monde, amas compris ; `None` si rien ne le nomme.
fn gone_name(view: &UiView<'_>, catalog: &Catalog, id: u64) -> Option<String> {
    let known = |id: u64| {
        view.body_names
            .get(&ObjectId(id))
            .or_else(|| view.moon_names.get(&ObjectId(id)))
            .map(|name| data_name(catalog, name))
            .or_else(|| created_name(view, id).map(str::to_owned))
    };
    if let Some(of) = fragment_of(id) {
        let body = known(of).unwrap_or_else(|| format!("#{of}"));
        return Some(cluster_name(catalog, &body, true));
    }
    let name = known(id)?;
    Some(if disruption_of(view, id).is_some() {
        cluster_name(catalog, &name, false)
    } else {
        name
    })
}

/// Nom affiché d'un objet par identifiant : son nom courant s'il existe, sinon celui des données (traduit) ou de sa
/// création, sinon `#id`.
pub fn shown_name(view: &UiView<'_>, catalog: &Catalog, id: u64) -> String {
    if let Some(o) = view.objects.get(ObjectId(id)) {
        return display_name(o, catalog);
    }
    gone_name(view, catalog, id).unwrap_or_else(|| format!("#{id}"))
}

/// Nom d'une partie d'un impact : l'objet s'il existe encore, sinon le corps des données, sinon le nom donné à sa
/// création, sinon « Astéroïde du catalogue » pour un petit corps du catalogue.
pub fn party_name(view: &UiView<'_>, catalog: &Catalog, id: u64) -> String {
    if let Some(o) = view.objects.get(ObjectId(id)) {
        return display_name(o, catalog);
    }
    if is_catalog_body(id) {
        return catalog.tr(ui::REPORT_CATALOG_BODY, &[]);
    }
    gone_name(view, catalog, id).unwrap_or_else(|| format!("#{id}"))
}

/// Nom affiché : clé `body-<nom anglais en minuscules>` si l'objet a un `horizons_id` et que la clé existe,
/// `Object::name` tel quel sinon (objet créé par l'utilisateur). Un amas de débris le dit, et le second amas d'un astre
/// se distingue du premier.
pub fn display_name(object: &Object, catalog: &Catalog) -> String {
    if let Some(of) = fragment_of(object.id.0).filter(|_| is_cluster(object)) {
        return second_cluster_name(catalog, of, &object.name);
    }
    let name = if object.horizons_id.is_some() {
        data_name(catalog, &object.name)
    } else {
        legible(&object.name)
    };
    if is_cluster(object) {
        cluster_name(catalog, &name, false)
    } else {
        crate::remnant::name_of(object, &name, catalog).unwrap_or(name)
    }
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
        || is_real_visitor(object)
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
