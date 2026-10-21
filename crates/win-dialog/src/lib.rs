//! Enveloppe FFI Win32 (D33, règle 5 d'ADR-0010) : `MessageBoxW` via `windows-sys` 0.52. `unsafe` permis dans ce
//! crate seulement (validation du `reviewer` en R0, CA-03).
#![deny(unsafe_code)] // R0 : `#[allow(unsafe_code)]` sur l'unique appel FFI
#![allow(clippy::disallowed_methods)] // hors chemin déterministe (clippy.toml)
#![allow(
    dead_code,
    unused_variables,
    unreachable_code,
    clippy::diverging_sub_expression
)] // squelette L0 : corps `unimplemented!()`, à retirer par le lot propriétaire

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogKind {
    Error,
    Warning,
}

/// Bloquant, sans fenêtre parente ; aucune erreur remontée (lot R0).
pub fn show(_kind: DialogKind, _title: &str, _body: &str) {
    unimplemented!("lot R0")
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
