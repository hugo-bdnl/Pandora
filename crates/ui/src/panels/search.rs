//! Recherche d'objets (lot U2c, EF-10b, D68) : modèle pur, puis dessin egui.

use pandora_i18n::Catalog;
use pandora_i18n::keys::ui;
use pandora_model::{CategoryRegistry, ObjectId, ObjectStore, Selection};
use pandora_navigation::search::{MAX_QUERY_CHARS, SearchEntry, SearchIndex};

use crate::command::UiCommand;
use crate::names::{display_name, search_entries};
use crate::visitor::VisitorEntry;

/// Index de recherche et la table qu'il indexe. Le cache GARDE un clone du magasin : la table reste vivante, son
/// adresse (`ObjectStore::table_id`) ne peut donc pas être réattribuée à une autre table (pas d'ABA). Valeur remplacée par `refreshed`, jamais
/// mutée : l'index porte les noms des deux langues, la langue n'entre donc pas dans la clé.
#[derive(Debug, Clone)]
pub struct SearchCache {
    indexed: Option<ObjectStore>,
    index: SearchIndex,
    builds: u32,
    absent: Vec<ObjectId>,
}

impl Default for SearchCache {
    fn default() -> Self {
        Self::new()
    }
}

impl SearchCache {
    /// Cache vide : aucun objet indexé.
    pub fn new() -> Self {
        Self {
            indexed: None,
            index: SearchIndex::new(Vec::new()),
            builds: 0,
            absent: Vec::new(),
        }
    }

    /// Reconstruit l'index si la table d'objets a changé (événement, saut), le garde sinon.
    pub fn refreshed(
        self,
        objects: &ObjectStore,
        categories: &CategoryRegistry,
        catalog: &Catalog,
    ) -> Self {
        self.refreshed_with(objects, categories, catalog, &[])
    }

    /// [`Self::refreshed`], complété des visiteurs qu'une partie d'avant leur ajout ne contient pas (TX-62).
    pub fn refreshed_with(
        self,
        objects: &ObjectStore,
        categories: &CategoryRegistry,
        catalog: &Catalog,
        absent: &[VisitorEntry],
    ) -> Self {
        let ids: Vec<ObjectId> = absent.iter().map(|v| v.id).collect();
        let fresh = self.absent == ids
            && self
                .indexed
                .as_ref()
                .is_some_and(|kept| kept.table_id() == objects.table_id());
        if fresh {
            return self;
        }
        Self {
            indexed: Some(objects.clone()),
            index: SearchIndex::new(
                search_entries(objects, categories, catalog)
                    .into_iter()
                    .chain(absent.iter().map(|v| SearchEntry {
                        id: v.id,
                        names: vec![v.name.clone()],
                    }))
                    .collect(),
            ),
            absent: ids,
            builds: self.builds + 1,
        }
    }

    pub fn index(&self) -> &SearchIndex {
        &self.index
    }

    /// Nombre de reconstructions de l'index depuis la création.
    pub fn builds(&self) -> u32 {
        self.builds
    }
}

/// Une suggestion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HitRow {
    pub id: ObjectId,
    /// Nom affiché dans la langue courante (pas le nom saisi dans l'autre langue).
    pub label: String,
}

/// Suggestions pour un texte saisi : au plus `MAX_HITS`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchModel {
    pub hits: Vec<HitRow>,
    /// « Aucun corps » : texte non vide sans résultat.
    pub no_result: Option<String>,
}

impl SearchModel {
    /// Commandes du choix de la suggestion `index` : le vol puis la sélection. Hors plage : aucune.
    pub fn choose(&self, index: usize) -> Vec<UiCommand> {
        match self.hits.get(index) {
            Some(hit) => vec![
                UiCommand::FlyTo(hit.id),
                UiCommand::Select(Some(Selection::Object(hit.id))),
            ],
            None => Vec::new(),
        }
    }
}

/// Texte saisi borné à `MAX_QUERY_CHARS` caractères (validation à la frontière).
pub fn clamp_query(query: &str) -> String {
    query.chars().take(MAX_QUERY_CHARS).collect()
}

pub fn model(
    cache: &SearchCache,
    query: &str,
    objects: &ObjectStore,
    catalog: &Catalog,
) -> SearchModel {
    let query = clamp_query(query);
    let hits: Vec<HitRow> = cache
        .index()
        .query(&query)
        .into_iter()
        .map(|hit| HitRow {
            id: hit.id,
            label: objects
                .get(hit.id)
                .map_or(hit.matched_name, |o| display_name(o, catalog)),
        })
        .collect();
    let no_result = (hits.is_empty() && !query.trim().is_empty())
        .then(|| catalog.tr(ui::SEARCH_NO_RESULT, &[]));
    SearchModel { hits, no_result }
}

/// Champ de recherche et suggestions. Un choix (clic, ou Entrée sur la première suggestion) vide le champ.
pub fn show(
    ui: &mut egui::Ui,
    query: &mut String,
    cache: &SearchCache,
    objects: &ObjectStore,
    catalog: &Catalog,
) -> Vec<UiCommand> {
    let edit = egui::TextEdit::singleline(query)
        .hint_text(catalog.tr(ui::SEARCH_HINT, &[]))
        .char_limit(MAX_QUERY_CHARS);
    let response = ui
        .add(edit)
        .on_hover_text(catalog.tr(ui::SEARCH_LABEL, &[]));
    let model = model(cache, query, objects, catalog);
    let enter = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    let mut chosen = if enter { model.choose(0) } else { Vec::new() };
    for (index, hit) in model.hits.iter().enumerate() {
        if ui.button(&hit.label).clicked() {
            chosen = model.choose(index);
        }
    }
    if let Some(message) = &model.no_result {
        ui.weak(message);
    }
    if !chosen.is_empty() {
        query.clear();
    }
    chosen
}
