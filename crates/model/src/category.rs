//! Catégories d'objets et registre (ADR-0011), lot P7.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::error::ModelError;
use crate::ids::{CategoryId, MessageKey, PropertyKey};
use crate::object::{DynamicsRole, Object, RenderHint};
use crate::quantity::Unit;

#[derive(Debug, Clone, PartialEq)]
pub struct PropertySpec {
    pub key: PropertyKey,
    pub unit: Unit,
    pub required: bool,
    pub editable: bool,
    pub min_si: f64,
    pub max_si: f64,
}

pub trait Category: Send + Sync {
    fn id(&self) -> CategoryId;
    fn label(&self) -> MessageKey;
    fn properties(&self) -> &[PropertySpec];
    fn dynamics_role(&self) -> DynamicsRole;
    fn render_hint(&self, object: &Object) -> RenderHint;
    /// Défaut : contrôle des `PropertySpec` (voir [`validate_against_specs`]).
    fn validate(&self, object: &Object) -> Result<(), ModelError> {
        validate_against_specs(&self.id(), self.properties(), object)
    }
}

/// Contrôle d'un objet contre les `PropertySpec` de sa catégorie (ADR-0011 : valeur finie, unité, bornes).
///
/// Une grandeur absente de `specs` est acceptée (catégories extensibles) mais doit être finie. Les bornes sont
/// inclusives.
pub fn validate_against_specs(
    category: &CategoryId,
    specs: &[PropertySpec],
    object: &Object,
) -> Result<(), ModelError> {
    if &object.category != category {
        return Err(ModelError::UnknownCategory(object.category.clone()));
    }
    for (key, q) in &object.properties {
        if !q.value_si.is_finite() {
            return Err(ModelError::NonFinite(key.clone()));
        }
    }
    for spec in specs {
        let Some(q) = object.properties.get(&spec.key) else {
            if spec.required {
                return Err(ModelError::MissingProperty(spec.key.clone()));
            }
            continue;
        };
        if q.unit != spec.unit {
            return Err(ModelError::UnitMismatch(spec.key.clone()));
        }
        if !(spec.min_si..=spec.max_si).contains(&q.value_si) {
            return Err(ModelError::OutOfRange {
                key: spec.key.clone(),
                value_si: q.value_si,
            });
        }
    }
    Ok(())
}

/// Registre des catégories (ordre de `CategoryId`, déterministe). Valeur immuable : `register` rend un nouveau
/// registre.
#[derive(Clone, Default)]
pub struct CategoryRegistry {
    categories: BTreeMap<CategoryId, Arc<dyn Category>>,
}

impl std::fmt::Debug for CategoryRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.categories.keys()).finish()
    }
}

impl CategoryRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Doublon : erreur.
    pub fn register(mut self, c: Arc<dyn Category>) -> Result<Self, ModelError> {
        let id = c.id();
        if self.categories.contains_key(&id) {
            return Err(ModelError::DuplicateCategory(id));
        }
        self.categories.insert(id, c);
        Ok(self)
    }

    pub fn get(&self, id: &CategoryId) -> Option<&dyn Category> {
        self.categories.get(id).map(Arc::as_ref)
    }

    /// Ordre croissant de `CategoryId`.
    pub fn iter(&self) -> impl Iterator<Item = &dyn Category> {
        self.categories.values().map(Arc::as_ref)
    }
}
