//! Binaire `pandora-lab` : scénarios de mesure `path|jitter|zfight|drawcalls|stars` (ADR-0017), lot R0.
#![forbid(unsafe_code)]
#![allow(clippy::disallowed_methods)] // hors chemin déterministe (clippy.toml)
#![allow(
    dead_code,
    unused_variables,
    unreachable_code,
    clippy::diverging_sub_expression
)] // squelette L0 : corps `unimplemented!()`, à retirer par le lot propriétaire

mod scenarios;

fn main() -> std::process::ExitCode {
    unimplemented!("lot R0")
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
