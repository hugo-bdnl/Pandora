//! Catégories d'objets et registre (ADR-0011), lot P7.
#![expect(unused_variables, dead_code)]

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
    /// Défaut : contrôle des `PropertySpec` (lot P7).
    fn validate(&self, object: &Object) -> Result<(), ModelError> {
        unimplemented!("lot P7")
    }
}

pub struct CategoryRegistry {
    categories: BTreeMap<CategoryId, Arc<dyn Category>>,
}

impl CategoryRegistry {
    #[allow(clippy::new_without_default)] // squelette L0 : `Default` à décider par P7
    pub fn new() -> Self {
        unimplemented!("lot P7")
    }

    /// Doublon : erreur.
    pub fn register(self, c: Arc<dyn Category>) -> Result<Self, ModelError> {
        unimplemented!("lot P7")
    }

    pub fn get(&self, id: &CategoryId) -> Option<&dyn Category> {
        unimplemented!("lot P7")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
