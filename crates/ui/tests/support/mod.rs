//! Scène de référence des tests de l'interface (lot U2c, 26 corps depuis le lot 3a d'E1.2), des catégories de test, des
//! régions et une conversion UTC factice exacte. Aucune dépendance nouvelle : la position de l'état sélectionné est
//! l'origine d'une `Region` lue en JSON.

pub mod events;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use pandora_data::{DataSet, initial_conditions, load, locate_root};
use pandora_i18n::{Catalog, Lang};
use pandora_model::{
    Category, CategoryId, CategoryRegistry, DynamicsRole, Fidelity, MessageKey, ModelId, Object,
    ObjectId, ObjectStore, PropertySpec, Region, RenderHint, SelectedState, Selection, SourceTable,
    StateVector,
};
use pandora_navigation::CameraModeRequest;
use pandora_ui::{PlanetMasses, ScaleMode, UiView, UtcView, planet_masses};

/// G de CODATA 2022, m3 kg-1 s-2 (la valeur que l'hôte fournit dans `UiView`).
pub const G: f64 = 6.674_30e-11;

pub fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

struct TestCategory {
    id: &'static str,
    label: &'static str,
    role: DynamicsRole,
}

impl Category for TestCategory {
    fn id(&self) -> CategoryId {
        CategoryId::new(self.id)
    }
    fn label(&self) -> MessageKey {
        MessageKey::from_static(self.label)
    }
    fn properties(&self) -> &[PropertySpec] {
        &[]
    }
    fn dynamics_role(&self) -> DynamicsRole {
        self.role
    }
    fn render_hint(&self, _object: &Object) -> RenderHint {
        RenderHint::Point
    }
}

pub fn categories() -> CategoryRegistry {
    use pandora_i18n::keys::ui;
    let all = [
        ("star", ui::CATEGORY_STAR, DynamicsRole::Massive),
        ("planet", ui::CATEGORY_PLANET, DynamicsRole::Massive),
        ("moon", ui::CATEGORY_MOON, DynamicsRole::Massive),
        (
            "dwarf_planet",
            ui::CATEGORY_DWARF_PLANET,
            DynamicsRole::Massive,
        ),
        ("asteroid", ui::CATEGORY_ASTEROID, DynamicsRole::Massive),
        (
            "debris_cluster",
            ui::CATEGORY_DEBRIS_CLUSTER,
            DynamicsRole::Massive,
        ),
        ("test_mass", ui::CATEGORY_TEST_MASS, DynamicsRole::TestMass),
    ];
    all.into_iter()
        .fold(CategoryRegistry::new(), |reg, (id, label, role)| {
            reg.register(std::sync::Arc::new(TestCategory { id, label, role }))
                .expect("categorie unique")
        })
}

pub fn region(fidelity: Fidelity) -> Region {
    let fidelity = match fidelity {
        Fidelity::NBody => "NBody",
        Fidelity::Analytic => "Analytic",
        Fidelity::Frozen => "Frozen",
    };
    serde_json::from_value(serde_json::json!({
        "id": 0,
        "name": "Solar System",
        "origin": {"cell": [0, 0, 0], "offset_m": [0.0, 0.0, 0.0]},
        "fidelity": fidelity,
        "primary": 0,
    }))
    .expect("region")
}

/// Date TDB (s depuis J2000) lue comme UTC : conversion factice mais exacte et inversible.
pub fn fake_utc(t_tdb_s: f64) -> Option<UtcView> {
    if !t_tdb_s.is_finite() {
        return None;
    }
    let whole = t_tdb_s.floor();
    let seconds = whole as i64 + 43_200;
    let days = seconds.div_euclid(86_400) + 10_957;
    let in_day = seconds.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    Some(UtcView {
        year: year as i32,
        month: month as u8,
        day: day as u8,
        hour: (in_day / 3_600) as u8,
        minute: (in_day % 3_600 / 60) as u8,
        second: (in_day % 60) as f64 + (t_tdb_s - whole),
    })
}

pub struct Scene {
    pub objects: ObjectStore,
    pub regions: Vec<Region>,
    pub sources: SourceTable,
    pub categories: CategoryRegistry,
    pub states: BTreeMap<ObjectId, SelectedState>,
    pub t_tdb_s: f64,
    pub grid_epoch_tdb_s: f64,
    pub events: events::EventsFixture,
    pub planet_masses: PlanetMasses,
    pub map_coverages: pandora_ui::MapCoverages,
    pub moon_names: pandora_ui::MoonNames,
    pub body_names: pandora_ui::BodyNames,
}

impl Scene {
    /// Les 26 corps d'E1.2 à J2000 (planètes au corps, 12 lunes), états héliocentriques depuis la grille Horizons.
    pub fn reference() -> Self {
        let root = locate_root(Some(&workspace_root()), Path::new(".")).expect("racine de data/");
        let set: DataSet = load(&root).expect("data/");
        let initial = initial_conditions(&root, &set, 0.0).expect("conditions initiales");
        let categories = categories();
        let regions = vec![region(Fidelity::NBody)];
        let sun: StateVector = initial.objects[0].1;
        let mut states = BTreeMap::new();
        for (object, state) in &initial.objects {
            let rel = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
            let helio = StateVector {
                position_m: rel(state.position_m, sun.position_m),
                velocity_m_per_s: rel(state.velocity_m_per_s, sun.velocity_m_per_s),
            };
            let p = helio.position_m;
            states.insert(
                object.id,
                SelectedState {
                    position: regions[0].origin,
                    local: *state,
                    heliocentric: Some(helio),
                    distance_to_sun_m: Some((p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt()),
                    provenance: object.state_provenance.clone(),
                    state_anchor_tdb_s: initial.grid_epoch_tdb_s,
                    model: ModelId("ias15-nbody".to_owned()),
                },
            );
        }
        let objects = ObjectStore::empty()
            .with_objects(initial.objects.iter().map(|(o, _)| o.clone()), &categories)
            .expect("objets");
        Self {
            objects,
            regions,
            sources: set.sources.clone(),
            categories,
            states,
            t_tdb_s: initial.t0_tdb_s,
            grid_epoch_tdb_s: initial.grid_epoch_tdb_s,
            events: events::EventsFixture::default(),
            planet_masses: planet_masses(&set),
            map_coverages: pandora_ui::MapCoverages::new(),
            moon_names: pandora_ui::moon_names(&set),
            body_names: pandora_ui::body_names(&set),
        }
    }

    pub fn with_fidelity(mut self, fidelity: Fidelity) -> Self {
        self.regions = vec![region(fidelity)];
        self
    }

    pub fn ids(&self) -> Vec<ObjectId> {
        self.objects.iter().map(|o| o.id).collect()
    }

    pub fn earth(&self) -> ObjectId {
        self.objects
            .iter()
            .find(|o| o.name == "Earth")
            .expect("Terre")
            .id
    }

    pub fn view<'a>(
        &'a self,
        selected: Option<ObjectId>,
        state: Option<&'a SelectedState>,
        exact: bool,
    ) -> UiView<'a> {
        UiView {
            objects: &self.objects,
            regions: &self.regions,
            sources: &self.sources,
            categories: &self.categories,
            t_tdb_s: self.t_tdb_s,
            warp_s_per_s: 1.0,
            paused: false,
            scale_mode: ScaleMode::Real,
            camera_mode: CameraModeRequest::Orbit,
            selected: selected.map(Selection::Object),
            selected_state: state,
            selected_star: None,
            notices: &[],
            credits_markdown: "",
            earliest_tdb_s: self.t_tdb_s,
            clamped: false,
            range_end: false,
            replay_fraction: None,
            selected_state_exact: exact,
            utc_of: fake_utc,
            g_m3_per_kg_s2: G,
            planet_masses: &self.planet_masses,
            moon_names: &self.moon_names,
            body_names: &self.body_names,
            event_log: &self.events.log,
            event_statuses: &self.events.statuses,
            event_limits: &self.events.limits,
            spawn_presets: &self.events.presets,
            tdb_of_text: events::no_date,
            file: pandora_ui::FileView::default(),
            camera_arrived: None,
            marker_anchors: &[],
            map_coverages: &self.map_coverages,
            unmapped_anchors: &[],
        }
    }

    /// Vue sur `id` avec son état publié exact.
    pub fn view_of(&self, id: ObjectId) -> UiView<'_> {
        self.view(Some(id), self.states.get(&id), true)
    }
}

pub fn catalog(lang: Lang) -> Catalog {
    Catalog::new(lang).expect("catalogue").with_lang(lang)
}
