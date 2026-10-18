//! Assemblage des shaders d'atmosphère : préambule de constantes physiques (généré depuis `AtmosphereParams`) +
//! fonctions communes + corps du shader. Les fichiers `*.part.wgsl` ne sont pas des modules complets : ils sont
//! validés ici (naga) après assemblage.

use super::params::AtmosphereParams;

pub const COMMON: &str = include_str!("../../shaders/atmosphere/common.part.wgsl");
pub const TRANSMITTANCE: &str = include_str!("../../shaders/atmosphere/transmittance.part.wgsl");
pub const MULTISCAT: &str = include_str!("../../shaders/atmosphere/multiscat.part.wgsl");
pub const IRRADIANCE: &str = include_str!("../../shaders/atmosphere/irradiance.part.wgsl");
pub const SKYVIEW: &str = include_str!("../../shaders/atmosphere/skyview.part.wgsl");
pub const AERIAL: &str = include_str!("../../shaders/atmosphere/aerial.part.wgsl");
pub const COMPOSITE: &str = include_str!("../../shaders/atmosphere/composite.part.wgsl");
pub const PLANETS: &str = include_str!("../../shaders/planet/planets.part.wgsl");

/// Préambule + fonctions communes + `body`.
pub fn assemble(params: &AtmosphereParams, body: &str) -> String {
    format!("{}\n{COMMON}\n{body}", params.wgsl_prelude())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::atmosphere::params::EARTH_RADIUS_KM;

    fn validate(name: &str, source: &str) {
        let module = naga::front::wgsl::parse_str(source)
            .unwrap_or_else(|e| panic!("{name} : {}", e.emit_to_string(source)));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{name} : {e:?}"));
    }

    #[test]
    fn module_is_declared() {}

    #[test]
    fn assembled_shaders_are_valid() {
        let params = AtmosphereParams::earth(EARTH_RADIUS_KM);
        for (name, body) in [
            ("transmittance", TRANSMITTANCE),
            ("multiscat", MULTISCAT),
            ("irradiance", IRRADIANCE),
            ("skyview", SKYVIEW),
            ("aerial", AERIAL),
            ("composite", COMPOSITE),
            ("planets", PLANETS),
        ] {
            validate(name, &assemble(&params, body));
        }
    }
}
