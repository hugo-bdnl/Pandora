//! Outils des tests du créateur (E2.1, lot 3) : astres créés ajoutés à la scène de référence, réponse d'hôte fabriquée,
//! formulaire ouvert. Les nombres des réponses sont arbitraires : les lois sont testées dans `content` et `app`.

use std::collections::BTreeMap;

use pandora_i18n::{Catalog, Lang};
use pandora_model::{
    CategoryId, EventId, ModelId, Object, ObjectId, PropertyKey, Provenance, Quantity, RegionId,
    Unit,
};
use pandora_ui::creator::{
    Assessed, CreatorEvaluation, DefaultMark, HostFeed, Linked, LinkedValue,
};
use pandora_ui::panels::event_form::creator::CreatorState;
use pandora_ui::panels::event_form::{Form, FormRequest, FormState};
use pandora_ui::{EventLimits, UiView};

use super::support::Scene;

pub const STAR: ObjectId = ObjectId(100);
pub const PLANET: ObjectId = ObjectId(101);

/// Limites telles que l'application les remplit (valeurs de `content`, vérifiées dans `app`).
pub fn limits() -> EventLimits {
    EventLimits {
        mass_max_kg: 1.0e33,
        massive_mass_min_kg: 1.0,
        radius_max_m: 1.0e12,
        position_max_m: 1.0e15,
        speed_max_m_per_s: 2.997_924_58e7,
        star_domain_solar: (0.179, 31.0),
        name_max_chars: 64,
        ..EventLimits::default()
    }
}

pub fn scene() -> Scene {
    let mut scene = Scene::reference();
    scene.events.limits = limits();
    scene
}

pub fn quantity(value_si: f64, unit: Unit, provenance: Provenance) -> Quantity {
    Quantity {
        value_si,
        unit,
        provenance,
    }
}

pub fn created() -> Provenance {
    Provenance::Created { event: EventId(1) }
}

pub fn derived(model: &str) -> Provenance {
    Provenance::Derived {
        model: ModelId(model.to_owned()),
        inputs: Vec::new(),
    }
}

fn object(id: ObjectId, category: &str, name: &str, values: &[(&str, Quantity)]) -> Object {
    let properties: BTreeMap<_, _> = values
        .iter()
        .map(|(key, q)| (PropertyKey::new(key), q.clone()))
        .collect();
    Object {
        id,
        category: CategoryId::new(category),
        name: name.to_owned(),
        horizons_id: None,
        region: RegionId(0),
        provenance: created(),
        state_provenance: created(),
        properties,
    }
}

/// Ajoute à la scène l'étoile « Alpha » et la planète « Beta », créées.
pub fn with_creations(mut scene: Scene) -> Scene {
    let gm = |v| quantity(v, Unit::M3PerS2, created());
    let star = object(
        STAR,
        "star",
        "Alpha",
        &[
            ("gm", gm(1.327_124_4e20)),
            (
                "radius",
                quantity(6.957e8, Unit::M, derived("stellar-eker-2018")),
            ),
            (
                "effective_temperature",
                quantity(5772.0, Unit::K, derived("stellar-eker-2018")),
            ),
            (
                "luminosity",
                quantity(3.828e26, Unit::W, derived("stefan-boltzmann-luminosity")),
            ),
            (
                "rotation_period",
                quantity(2_192_832.0, Unit::S, derived("creator-convention")),
            ),
        ],
    );
    let planet = object(
        PLANET,
        "planet",
        "Beta",
        &[
            ("gm", gm(3.986e14)),
            (
                "radius",
                quantity(6.371e6, Unit::M, derived("planet-radius-f07-lf14")),
            ),
            (
                "ice_fraction",
                quantity(0.5, Unit::Dimensionless, created()),
            ),
            (
                "gas_fraction",
                quantity(0.0, Unit::Dimensionless, created()),
            ),
            (
                "bond_albedo",
                quantity(0.72, Unit::Dimensionless, derived("creator-convention")),
            ),
            (
                "rotation_period",
                quantity(86_164.0, Unit::S, derived("creator-convention")),
            ),
            (
                "obliquity",
                quantity(0.0, Unit::Rad, derived("creator-convention")),
            ),
        ],
    );
    let list = scene.objects.iter().cloned().chain([star, planet]);
    let objects = pandora_model::ObjectStore::empty()
        .with_objects(list.collect::<Vec<_>>(), &scene.categories)
        .expect("objets");
    scene.objects = objects;
    scene
}

pub fn catalog(lang: Lang) -> Catalog {
    super::support::catalog(lang)
}

/// Réponse favorable et muette : rien d'extrapolé, aucun avertissement.
pub fn quiet(state: &CreatorState) -> Assessed {
    let values = state
        .kind
        .linked()
        .iter()
        .map(|&linked| LinkedValue {
            linked,
            value_si: match linked {
                Linked::Radius => 6.371e6,
                Linked::Temperature => 5772.0,
                Linked::Albedo => 0.25,
                Linked::Rotation => 86_400.0,
                Linked::Obliquity => 0.0,
            },
            mark: DefaultMark::Law,
        })
        .collect();
    Assessed {
        payload: state.draft().map(|d| d.payload.clone()).unwrap_or_default(),
        values,
        years_per_s: 5.0,
        preview: true,
        ..Assessed::default()
    }
}

/// Formulaire ouvert sur `request`, saisie calculée.
pub fn open(view: &UiView<'_>, request: FormRequest, lang: Lang) -> FormState {
    let mut form = FormState::default();
    let _ = form.open(request, view, &catalog(lang));
    form.refresh_creator(view);
    form
}

pub fn state(form: &FormState) -> &CreatorState {
    match form.form() {
        Some(Form::Creator(state)) => state,
        other => panic!("formulaire du créateur attendu : {other:?}"),
    }
}

pub fn state_mut(form: &mut FormState) -> &mut CreatorState {
    match form.form_mut() {
        Some(Form::Creator(state)) => state,
        other => panic!("formulaire du créateur attendu : {other:?}"),
    }
}

/// Répond à la saisie courante, comme l'hôte, par `quiet` retouché par `tweak`.
pub fn answer(form: &mut FormState, view: &UiView<'_>, tweak: impl FnOnce(&mut Assessed)) {
    form.refresh_creator(view);
    let current = state(form);
    let revision = current.draft().expect("saisie lisible").revision;
    let mut assessed = quiet(current);
    tweak(&mut assessed);
    form.set_feed(HostFeed {
        evaluation: Some(CreatorEvaluation {
            revision,
            result: Ok(assessed),
            current_orbit: None,
        }),
        ..form.feed().clone()
    });
    form.refresh_creator(view);
}
