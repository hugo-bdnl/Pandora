//! Localisation Fluent (ADR-0016) : catalogues EN / FR intégrés, clés `&str`. Sans dépendance interne.
#![forbid(unsafe_code)]
#![allow(clippy::disallowed_methods)] // hors chemin déterministe (clippy.toml)

pub mod catalog;
pub mod keys;

pub use catalog::{Arg, Catalog, I18nError, Lang, missing_keys};

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
