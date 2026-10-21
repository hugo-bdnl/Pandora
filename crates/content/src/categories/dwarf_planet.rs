//! Catégorie `dwarf_planet` (lot P7).
#![expect(unused_variables)]

use pandora_model::{
    Category, CategoryId, DynamicsRole, MessageKey, Object, PropertySpec, RenderHint,
};

#[derive(Debug, Clone, Copy, Default)]
pub struct DwarfPlanet;

impl Category for DwarfPlanet {
    fn id(&self) -> CategoryId {
        unimplemented!("lot P7")
    }

    fn label(&self) -> MessageKey {
        unimplemented!("lot P7")
    }

    fn properties(&self) -> &[PropertySpec] {
        unimplemented!("lot P7")
    }

    fn dynamics_role(&self) -> DynamicsRole {
        unimplemented!("lot P7")
    }

    fn render_hint(&self, object: &Object) -> RenderHint {
        unimplemented!("lot P7")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
