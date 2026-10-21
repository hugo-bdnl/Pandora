//! Localisation Fluent (ADR-0016) : catalogues EN / FR intégrés, clés `&str`. Sans dépendance interne.
#![forbid(unsafe_code)]
#![allow(clippy::disallowed_methods)] // hors chemin déterministe (clippy.toml)
#![allow(
    dead_code,
    unused_variables,
    unreachable_code,
    clippy::diverging_sub_expression
)] // squelette L0 : corps `unimplemented!()`, à retirer par le lot propriétaire

pub mod catalog;
pub mod keys;

pub use catalog::{Arg, Catalog, I18nError, Lang, missing_keys};

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
