//! Modèle d'objets, catégories, grandeurs, provenance, régions, fidélité (ADR-0011 à ADR-0013). Sans GPU.
#![forbid(unsafe_code)]
#![allow(
    dead_code,
    unused_variables,
    unreachable_code,
    clippy::diverging_sub_expression
)] // squelette L0 : corps `unimplemented!()`, à retirer par le lot propriétaire

pub mod category;
pub mod error;
pub mod ids;
pub mod object;
pub mod provenance;
pub mod quantity;
pub mod region;
pub mod source;
pub mod state_vector;
pub mod store;

pub use category::{Category, CategoryRegistry, PropertySpec};
pub use error::ModelError;
pub use ids::{
    CategoryId, EventId, FileDigest, MessageKey, ModelId, ObjectId, PropertyKey, RegionId,
    Selection, SourceId, StarId,
};
pub use object::{DynamicsRole, Object, RenderHint};
pub use provenance::{BadgeKind, Original, Provenance};
pub use quantity::{Quantity, QuantityRef, Unit};
pub use region::{Fidelity, Region};
pub use source::{Source, SourceTable};
pub use state_vector::{SelectedState, StateVector};
pub use store::ObjectStore;

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
