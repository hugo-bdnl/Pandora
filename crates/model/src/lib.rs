//! Modèle d'objets, catégories, grandeurs, provenance, régions, fidélité (ADR-0011 à ADR-0013). Sans GPU.
#![forbid(unsafe_code)]

pub mod category;
pub mod composition;
pub mod emission;
pub mod error;
pub mod galactic;
pub mod ids;
pub mod object;
pub mod provenance;
pub mod quantity;
pub mod region;
pub mod source;
pub mod state_vector;
pub mod store;

pub use category::{Category, CategoryRegistry, PropertySpec, validate_against_specs};
pub use composition::{Composition, CompositionClass, UniformTint};
pub use emission::{Emission, EmissionModel};
pub use error::ModelError;
pub use ids::{
    CategoryId, EventId, FileDigest, MessageKey, ModelId, ObjectId, PropertyKey, RegionId,
    Selection, SourceId, StarId, keys,
};
pub use object::{DynamicsRole, Object, RenderHint};
pub use provenance::{BadgeKind, DerivedInput, Original, Provenance};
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
