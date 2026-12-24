//! EF-10b, CA-71 : l'index de recherche est construit depuis le catalogue (lot U2c, c10 à c12).

#[allow(dead_code)]
mod support;

use pandora_i18n::{Catalog, Lang};
use pandora_model::{
    CategoryId, Object, ObjectId, PropertyKey, Provenance, RegionId, Selection, SourceId, keys,
};
use pandora_navigation::search::{MAX_QUERY_CHARS, SearchIndex};
use pandora_ui::UiCommand;
use pandora_ui::names::{display_name, search_entries};
use pandora_ui::panels::search::{self, SearchCache};
use support::{Scene, catalog};

fn index_of(scene: &Scene, c: &Catalog) -> SearchIndex {
    SearchIndex::new(search_entries(&scene.objects, &scene.categories, c))
}

fn id_named(scene: &Scene, name: &str) -> ObjectId {
    scene
        .objects
        .iter()
        .find(|o| o.name == name)
        .expect("corps")
        .id
}

/// Une masse-test du jeu de données (les créées, elles, se cherchent : CA-208).
fn test_mass() -> Object {
    let provenance = Provenance::Real {
        source: SourceId(1),
    };
    Object {
        id: ObjectId(1 << 32),
        category: CategoryId::new("test_mass"),
        name: "TM-0001".to_owned(),
        horizons_id: Some("1;".to_owned()),
        region: RegionId(0),
        provenance: provenance.clone(),
        state_provenance: provenance,
        properties: Default::default(),
    }
}

#[test]
fn ca71_catalog_names_feed_the_search_index() {
    let scene = Scene::reference();
    let saturn = id_named(&scene, "Saturn");
    let ceres = id_named(&scene, "Ceres");
    for lang in [Lang::En, Lang::Fr] {
        let index = index_of(&scene, &catalog(lang));
        for text in ["Saturne", "Saturn", "saturne"] {
            assert_eq!(
                index.query(text).first().map(|h| h.id),
                Some(saturn),
                "{text}"
            );
        }
        for text in ["ceres", "Cérès", "CÉRÈS"] {
            assert_eq!(
                index.query(text).first().map(|h| h.id),
                Some(ceres),
                "{text}"
            );
        }
    }
}

#[test]
fn ca71_no_test_mass_is_indexed() {
    let mut scene = Scene::reference();
    scene.objects = scene
        .objects
        .with_object(test_mass(), &scene.categories)
        .expect("masse-test");
    let en = catalog(Lang::En);
    let entries = search_entries(&scene.objects, &scene.categories, &en);
    assert_eq!(entries.len(), 26);
    assert!(entries.iter().all(|e| e.id != ObjectId(1 << 32)));
    assert!(index_of(&scene, &en).query("TM-0001").is_empty());
    assert_eq!(display_name(&test_mass(), &catalog(Lang::Fr)), "TM-0001");
}

#[test]
fn entries_carry_both_languages_without_duplicates() {
    let scene = Scene::reference();
    let entries = search_entries(&scene.objects, &scene.categories, &catalog(Lang::En));
    let of = |name: &str| {
        let id = id_named(&scene, name);
        entries.iter().find(|e| e.id == id).expect("entrée").clone()
    };
    assert_eq!(of("Saturn").names, ["Saturn", "Saturne"]);
    assert_eq!(of("Moon").names, ["Moon", "Lune"]);
    for e in &entries {
        let mut sorted = e.names.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), e.names.len());
    }
}

#[test]
fn choosing_a_search_hit_flies_to_and_selects() {
    let scene = Scene::reference();
    let c = catalog(Lang::Fr);
    let cache = SearchCache::new().refreshed(&scene.objects, &scene.categories, &c);
    let model = search::model(&cache, "satu", &scene.objects, &c);
    let saturn = id_named(&scene, "Saturn");
    assert_eq!(model.hits.first().map(|h| h.id), Some(saturn));
    assert_eq!(model.hits[0].label, "Saturne");
    assert_eq!(
        model.choose(0),
        vec![
            UiCommand::FlyTo(saturn),
            UiCommand::Select(Some(Selection::Object(saturn)))
        ]
    );
    assert!(model.choose(99).is_empty());
    let none = search::model(&cache, "zzzzzz", &scene.objects, &c);
    assert!(none.hits.is_empty());
    let expected = c.tr(pandora_i18n::keys::ui::SEARCH_NO_RESULT, &[]);
    assert_eq!(none.no_result, Some(expected));
    assert!(
        search::model(&cache, "  ", &scene.objects, &c)
            .no_result
            .is_none()
    );
}

#[test]
fn the_query_is_bounded_at_the_boundary() {
    let long = "é".repeat(1_000);
    assert_eq!(search::clamp_query(&long).chars().count(), MAX_QUERY_CHARS);
    assert_eq!(search::clamp_query("Mars"), "Mars");
}

#[test]
fn the_index_is_rebuilt_only_when_the_store_changes() {
    let scene = Scene::reference();
    let c = catalog(Lang::En);
    let cache = SearchCache::new().refreshed(&scene.objects, &scene.categories, &c);
    assert_eq!(cache.builds(), 1);
    let cache = cache.refreshed(&scene.objects, &scene.categories, &c);
    let same_table = scene.objects.clone();
    let cache = cache.refreshed(&same_table, &scene.categories, &c);
    assert_eq!(cache.builds(), 1);
    // Changer de langue ne reconstruit pas non plus : l'index porte les deux langues.
    let cache = cache.refreshed(&scene.objects, &scene.categories, &catalog(Lang::Fr));
    assert_eq!(cache.builds(), 1);
    let earth = scene.earth();
    let key = PropertyKey::new(keys::RADIUS);
    let radius = scene.objects.get(earth).expect("Terre").properties[&key].clone();
    let changed = scene
        .objects
        .with_property(earth, key, radius, &scene.categories)
        .expect("modification");
    let cache = cache.refreshed(&changed, &scene.categories, &c);
    assert_eq!(cache.builds(), 2);
}

/// Une table libérée puis réallouée à la même adresse ne doit pas faire croire l'index à jour (ABA sur l'adresse).
#[test]
fn a_replaced_table_gives_a_rebuilt_index() {
    let scene = Scene::reference();
    let c = catalog(Lang::En);
    let earth = scene.earth();
    let mut cache = SearchCache::new();
    let mut expected_builds = 0;
    for round in 0..200 {
        // Tables jetables, de taille identique : l'allocateur réutilise volontiers l'adresse précédente.
        let store = if round % 2 == 0 {
            scene.objects.without(earth).expect("suppression")
        } else {
            scene.objects.clone().with_min_next_id(10_000 + round)
        };
        cache = cache.refreshed(&store, &scene.categories, &c);
        expected_builds += 1;
        assert_eq!(cache.builds(), expected_builds, "tour {round}");
        let found = !cache.index().query("Earth").is_empty();
        assert_eq!(found, round % 2 == 1, "tour {round}");
    }
}
