//! Magasin d'objets immuable à partage structurel (lot P7).
#![expect(
    unused_variables,
    dead_code,
    unreachable_code,
    clippy::diverging_sub_expression
)]

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::category::CategoryRegistry;
use crate::error::ModelError;
use crate::ids::{ObjectId, PropertyKey};
use crate::object::Object;
use crate::provenance::Provenance;
use crate::quantity::Quantity;

#[derive(Debug, Clone)]
pub struct ObjectStore {
    objects: Arc<BTreeMap<ObjectId, Arc<Object>>>,
    next_id: u64,
}

impl ObjectStore {
    pub fn empty() -> Self {
        unimplemented!("lot P7")
    }

    pub fn get(&self, id: ObjectId) -> Option<&Object> {
        unimplemented!("lot P7")
    }

    /// Ordre croissant d'`ObjectId` (déterminisme).
    pub fn iter(&self) -> impl Iterator<Item = &Object> {
        let it: std::iter::Empty<&Object> = unimplemented!("lot P7");
        it
    }

    /// Id déjà présent : erreur.
    pub fn with_object(&self, o: Object, reg: &CategoryRegistry) -> Result<Self, ModelError> {
        unimplemented!("lot P7")
    }

    pub fn without(&self, id: ObjectId) -> Result<Self, ModelError> {
        unimplemented!("lot P7")
    }

    pub fn with_property(
        &self,
        id: ObjectId,
        key: PropertyKey,
        q: Quantity,
        reg: &CategoryRegistry,
    ) -> Result<Self, ModelError> {
        unimplemented!("lot P7")
    }

    pub fn with_state_provenance(&self, id: ObjectId, p: Provenance) -> Result<Self, ModelError> {
        unimplemented!("lot P7")
    }

    pub fn next_id(&self) -> ObjectId {
        unimplemented!("lot P7")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
