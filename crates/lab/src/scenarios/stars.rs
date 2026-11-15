//! Scénario `stars` (CA-27) : dépend de la passe `stars` et du catalogue Gaia DR3 (lot R3). Non livré en R0.

use pandora_app::Driver;

use crate::Options;

pub fn create(_options: &Options) -> Result<Box<dyn Driver>, String> {
    Err("le scénario `stars` dépend de la passe `stars` et du catalogue (lot R3) : non disponible en R0".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[test]
    fn stars_is_explicitly_unavailable_until_r3() {
        let o = Options::parse_from(["pandora-lab", "--scenario", "stars", "--out", "o"]);
        assert!(create(&o).is_err());
    }
}
