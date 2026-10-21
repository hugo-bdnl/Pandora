//! Options de ligne de commande de `pandora` : `[--root DIR] [--metrics DIR] [--present-mode ...]
//! [--force-no-adapter] [--validation]` (lot R0).

use crate::AppConfig;

/// Analyse `std::env::args` (fonction interne ajoutée par L0 pour `main.rs`).
pub fn parse_from_env() -> AppConfig {
    unimplemented!("lot R0")
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
