//! Lot 3a d'E1.2 (CA-130, CA-131, EF-02 (3) et (4), EF-10, EF-44, EF-33) : le panneau montre la masse de la planète seule,
//! avec sa propre source ; la masse effective de la dynamique et les lunes comprises sont dites dans le détail, seulement
//! quand elles diffèrent ; plus de « masse du système ».

#[allow(dead_code)]
mod support;

use std::path::Path;
use std::sync::Arc;

use pandora_data::{BodyRecord, DataSet, load, locate_root};
use pandora_i18n::keys::ui;
use pandora_i18n::{Catalog, Lang};
use pandora_model::{
    BadgeKind, EventId, ObjectId, Original, PropertyKey, Provenance, Quantity, keys,
};
use pandora_ui::panels::event_form::modify::ModifyState;
use pandora_ui::panels::event_form::number::parse_number;
use pandora_ui::panels::inspector::{self, Row};
use support::{G, Scene, catalog, workspace_root};

const NAME: usize = 0;
const MASS: usize = 1;

fn data() -> DataSet {
    let root = locate_root(Some(&workspace_root()), Path::new(".")).expect("racine de data/");
    load(&root).expect("data/")
}

fn record(ds: &DataSet, name: &str) -> BodyRecord {
    ds.bodies
        .iter()
        .find(|b| b.name == name)
        .expect("corps")
        .clone()
}

fn id_of(scene: &Scene, name: &str) -> ObjectId {
    scene
        .objects
        .iter()
        .find(|o| o.name == name)
        .expect("corps")
        .id
}

fn rows_of(scene: &Scene, id: ObjectId, c: &Catalog) -> Vec<Row> {
    inspector::rows(&scene.view_of(id), c)
        .expect("panneau")
        .rows
}

fn source_citation(scene: &Scene, q: &Quantity) -> String {
    let Provenance::Real { source } = q.provenance else {
        panic!("GM réel attendu : {:?}", q.provenance);
    };
    scene.sources.get(source).expect("source").citation.clone()
}

#[test]
fn the_scene_has_the_26_bodies_of_e12() {
    assert_eq!(Scene::reference().ids().len(), 26);
}

/// CA-130 : Jupiter, masse = GM de la planète seule / G, badge réel, source propre ; FR et EN.
#[test]
fn jupiter_shows_the_planet_alone_with_its_own_source() {
    let ds = data();
    let scene = Scene::reference();
    let jupiter = record(&ds, "Jupiter");
    let alone = jupiter.gm_display_m3_per_s2.clone().expect("GM affiché");
    let citation = source_citation(&scene, &alone);
    for lang in [Lang::En, Lang::Fr] {
        let c = catalog(lang);
        let mass = &rows_of(&scene, jupiter.id, &c)[MASS];
        assert_eq!(mass.label, c.tr(ui::ROW_MASS, &[]));
        assert_eq!(mass.kind, BadgeKind::Real, "{lang:?}");
        assert_eq!(mass.badge, c.tr(ui::BADGE_REAL, &[]));
        assert_eq!(mass.value_si, Some(alone.value_si / G));
        assert!(mass.detail.contains(&citation), "{}", mass.detail);
        assert!(!mass.detail.contains('⟦'), "{}", mass.detail);
        // La dynamique emploie une autre masse (lunes repliées) : le détail le dit et nomme les lunes.
        assert!(
            mass.value_si.expect("masse") < jupiter.gm_m3_per_s2.value_si / G,
            "la masse affichée est inférieure à l'effective"
        );
    }
    let en = &rows_of(&scene, jupiter.id, &catalog(Lang::En))[MASS];
    assert!(en.detail.contains("effective mass"), "{}", en.detail);
    for moon in ["Amalthea", "Thebe", "Adrastea", "Metis"] {
        assert!(en.detail.contains(moon), "{moon} : {}", en.detail);
    }
    let fr = &rows_of(&scene, jupiter.id, &catalog(Lang::Fr))[MASS];
    assert!(fr.detail.contains("masse effective"), "{}", fr.detail);
    for moon in ["Amalthée", "Thébé", "Adrastée", "Métis"] {
        assert!(fr.detail.contains(moon), "{moon} : {}", fr.detail);
    }
}

/// CA-131 : Mars (GM de DE440 avec Phobos et Déimos, affichage MAR099 seule), les quatre autres planètes à lunes
/// repliées, puis les cas sans mention (Terre, Pluton, lunes simulées, Soleil).
#[test]
fn the_effective_mass_is_told_only_where_it_differs() {
    let ds = data();
    let scene = Scene::reference();
    let with_moons = [
        (
            "Mars",
            ["Phobos", "Deimos"].as_slice(),
            ["Phobos", "Déimos"].as_slice(),
        ),
        (
            "Saturn",
            &["Mimas", "Enceladus", "Tethys", "Dione", "Rhea", "Helene"],
            &["Mimas", "Encelade", "Téthys", "Dioné", "Rhéa", "Hélène"],
        ),
        ("Uranus", &["Puck"], &["Puck"]),
        (
            "Neptune",
            &[
                "Naiad", "Thalassa", "Despina", "Galatea", "Larissa", "Proteus",
            ],
            &[
                "Naïade", "Thalassa", "Despina", "Galatée", "Larissa", "Protée",
            ],
        ),
    ];
    for (name, en_moons, fr_moons) in with_moons {
        let body = record(&ds, name);
        let alone = body.gm_display_m3_per_s2.clone().expect("GM affiché");
        let citation = source_citation(&scene, &alone);
        for (lang, moons, marker) in [
            (Lang::En, en_moons, "effective mass"),
            (Lang::Fr, fr_moons, "masse effective"),
        ] {
            let mass = &rows_of(&scene, body.id, &catalog(lang))[MASS];
            assert_eq!(mass.kind, BadgeKind::Real, "{name}");
            assert_eq!(mass.value_si, Some(alone.value_si / G), "{name}");
            assert!(mass.detail.contains(&citation), "{name}: {}", mass.detail);
            assert!(mass.detail.contains(marker), "{name}: {}", mass.detail);
            for moon in moons {
                assert!(mass.detail.contains(moon), "{name} {moon}: {}", mass.detail);
            }
        }
    }
    for name in ["Earth", "Pluto", "Io", "Titan", "Charon", "Sun", "Moon"] {
        for (lang, marker) in [(Lang::En, "effective"), (Lang::Fr, "effective")] {
            let mass = &rows_of(&scene, id_of(&scene, name), &catalog(lang))[MASS];
            assert!(
                !mass.detail.contains(marker),
                "{name} {lang:?}: {}",
                mass.detail
            );
            assert_eq!(mass.kind, BadgeKind::Real, "{name}");
        }
    }
}

/// Après un événement de masse (EF-16) : valeur modifiée, badge « modifié (événement n) », origine et source d'origine
/// consultables ; la valeur est celle de la dynamique, la même que préremplit le formulaire de modification.
#[test]
fn after_a_mass_event_the_panel_shows_the_modified_value_not_the_original() {
    let ds = data();
    let mut scene = Scene::reference();
    let jupiter = record(&ds, "Jupiter");
    let key = PropertyKey::new(keys::GM);
    let original = scene.objects.get(jupiter.id).expect("Jupiter").properties[&key].clone();
    let citation = source_citation(
        &scene,
        &jupiter.gm_display_m3_per_s2.clone().expect("GM affiché"),
    );
    let modified = Quantity {
        value_si: original.value_si * 2.0,
        unit: original.unit,
        provenance: Provenance::Modified {
            event: EventId(3),
            original: Arc::new(Original::Quantity(original.clone())),
            rule: None,
        },
    };
    scene.objects = scene
        .objects
        .with_property(jupiter.id, key, modified, &scene.categories)
        .expect("modification");
    let doubled = 2.0 * original.value_si / G;
    for (lang, event, origin_value, alone_label) in [
        (Lang::En, "event 3", "1.898 × 10²⁷ kg", "planet alone"),
        (Lang::Fr, "événement 3", "1,898 × 10²⁷ kg", "planète seule"),
    ] {
        let c = catalog(lang);
        let mass = &rows_of(&scene, jupiter.id, &c)[MASS];
        assert_eq!(mass.kind, BadgeKind::Modified);
        assert_eq!(mass.badge, c.tr(ui::BADGE_MODIFIED, &[]));
        assert_eq!(mass.value_si, Some(doubled), "pas la masse d'origine");
        assert!(mass.detail.contains(event), "{}", mass.detail);
        assert!(mass.detail.contains(origin_value), "{}", mass.detail);
        assert!(mass.detail.contains(alone_label), "{}", mass.detail);
        assert!(mass.detail.contains(&citation), "{}", mass.detail);
        assert!(!mass.detail.contains("effective mass"), "{}", mass.detail);
        assert!(!mass.detail.contains('⟦'), "{}", mass.detail);
    }
    // Cohérence avec le formulaire : même grandeur (masse de la dynamique) une fois la masse modifiée.
    let view = scene.view_of(jupiter.id);
    let form = ModifyState::new(&view, jupiter.id).expect("formulaire");
    let panel = rows_of(&scene, jupiter.id, &catalog(Lang::En))[MASS]
        .value_si
        .expect("masse");
    let prefilled = parse_number(&form.mass).expect("masse du formulaire");
    assert!(
        ((prefilled - panel) / panel).abs() < 1e-5,
        "{prefilled} {panel}"
    );
}

/// Avant tout événement, le formulaire part de la masse que la dynamique emploie (effective) : elle diffère de la
/// planète seule du panneau pour Jupiter (décision exposée au rapport).
#[test]
fn before_any_event_the_form_starts_from_the_effective_mass() {
    let ds = data();
    let scene = Scene::reference();
    let jupiter = record(&ds, "Jupiter");
    let view = scene.view_of(jupiter.id);
    let form = ModifyState::new(&view, jupiter.id).expect("formulaire");
    let prefilled = parse_number(&form.mass).expect("masse");
    let effective = jupiter.gm_m3_per_s2.value_si / G;
    assert!(((prefilled - effective) / effective).abs() < 1e-5);
    let shown = rows_of(&scene, jupiter.id, &catalog(Lang::En))[MASS]
        .value_si
        .expect("masse");
    // L'écart (2 × 10⁻⁹) est sous les six chiffres affichés : il se vérifie sur la valeur non arrondie.
    assert!(shown < effective);
}

/// CA-132 (volet noms) : les 12 lunes s'affichent dans le panneau, « Europe » en FR et « Europa » en EN.
#[test]
fn the_twelve_moons_are_named_in_the_panel() {
    let ds = data();
    let scene = Scene::reference();
    let moons: Vec<&BodyRecord> = ds
        .bodies
        .iter()
        .filter(|b| b.category.0 == "moon" && b.name != "Moon")
        .collect();
    assert_eq!(moons.len(), 12);
    for moon in moons {
        let en = &rows_of(&scene, moon.id, &catalog(Lang::En))[NAME];
        assert_eq!(en.value, moon.name);
        assert!(!en.value.contains('⟦'));
        let fr = &rows_of(&scene, moon.id, &catalog(Lang::Fr))[NAME];
        assert!(!fr.value.contains('⟦'), "{}", fr.value);
    }
    let europa = id_of(&scene, "Europa");
    assert_eq!(
        rows_of(&scene, europa, &catalog(Lang::Fr))[NAME].value,
        "Europe"
    );
    assert_eq!(
        rows_of(&scene, europa, &catalog(Lang::En))[NAME].value,
        "Europa"
    );
}

/// CA-130 (revue automatisée) : aucun code de choix par `horizons_id` 1 à 9 ni test « barycentre » dans les sources de l'interface.
#[test]
fn the_interface_has_no_horizons_id_choice_for_barycentres() {
    fn scan(dir: &Path, hits: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).expect("dossier") {
            let path = entry.expect("entrée").path();
            if path.is_dir() {
                scan(&path, hits);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let text = std::fs::read_to_string(&path).expect("fichier");
                for banned in [
                    "BARYCENTRE_IDS",
                    "is_system_barycentre",
                    "ROW_MASS_SYSTEM",
                    "DETAIL_SYSTEM_GM",
                ] {
                    if text.contains(banned) {
                        hits.push(format!("{banned} dans {}", path.display()));
                    }
                }
            }
        }
    }
    let mut hits = Vec::new();
    scan(&workspace_root().join("crates/ui/src"), &mut hits);
    assert!(hits.is_empty(), "{hits:?}");
}

/// Le GM de `name` réécrit par l'événement 3 à `factor` fois sa valeur.
fn scene_with_gm_event(id: ObjectId, factor: f64) -> (Scene, f64) {
    let mut scene = Scene::reference();
    let key = PropertyKey::new(keys::GM);
    let original = scene.objects.get(id).expect("corps").properties[&key].clone();
    let value_si = original.value_si * factor;
    let modified = Quantity {
        value_si,
        unit: original.unit,
        provenance: Provenance::Modified {
            event: EventId(3),
            original: Arc::new(Original::Quantity(original)),
            rule: None,
        },
    };
    scene.objects = scene
        .objects
        .with_property(id, key, modified, &scene.categories)
        .expect("modification");
    (scene, value_si)
}

/// Revue du lot 3a (majeur) : un événement qui réécrit la même valeur reste « modifié » (EF-44), jamais « réel ».
#[test]
fn an_event_that_writes_the_same_mass_is_still_shown_as_modified() {
    let jupiter = record(&data(), "Jupiter");
    let (scene, gm) = scene_with_gm_event(jupiter.id, 1.0);
    for (lang, event) in [(Lang::En, "event 3"), (Lang::Fr, "événement 3")] {
        let mass = &rows_of(&scene, jupiter.id, &catalog(lang))[MASS];
        assert_eq!(mass.kind, BadgeKind::Modified, "{lang:?}");
        assert_eq!(mass.value_si, Some(gm / G), "masse effective");
        assert!(mass.detail.contains(event), "{}", mass.detail);
    }
}

/// Revue du lot 3a (mineur) : le GM d'origine de Mars est `Real` (lunes non détaillées dans sa provenance) ; après un
/// événement, la planète seule, sa source et les lunes comprises restent consultables.
#[test]
fn after_a_mass_event_mars_still_tells_the_planet_alone_and_its_moons() {
    let ds = data();
    let mars = record(&ds, "Mars");
    let (scene, _) = scene_with_gm_event(mars.id, 2.0);
    let citation = source_citation(&scene, &mars.gm_display_m3_per_s2.clone().expect("GM"));
    for (lang, moons) in [
        (Lang::En, ["Phobos", "Deimos"]),
        (Lang::Fr, ["Phobos", "Déimos"]),
    ] {
        let mass = &rows_of(&scene, mars.id, &catalog(lang))[MASS];
        assert_eq!(mass.kind, BadgeKind::Modified);
        assert!(mass.detail.contains(&citation), "{}", mass.detail);
        assert!(!mass.detail.contains('⟦'), "{}", mass.detail);
        for moon in moons {
            assert!(mass.detail.contains(moon), "{moon} : {}", mass.detail);
        }
    }
}
