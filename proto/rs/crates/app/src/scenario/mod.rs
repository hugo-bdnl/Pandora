//! Scénarios de l'application (spec § 4.3).

pub mod drawcalls;
pub mod free;
pub mod jitter;
pub mod path;
pub mod shots;
pub mod stars;
pub mod zfight;

#[cfg(test)]
mod tests {
    /// Test vide : le module est déclaré et compile (squelette L0).
    #[test]
    fn module_is_declared() {}
}
