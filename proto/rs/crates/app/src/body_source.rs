//! Interface `BodySource { positions_at(t, out) }` (spec § 4.1) : faux source puis adaptateur `sim::runner` (G5).

/// Source de positions des corps (m, repère barycentrique), échantillonnée à un instant TDB.
pub trait BodySource {
    fn positions_at(&mut self, t_tdb_s: f64, out: &mut [[f64; 3]]);
}

/// Faux source : positions figées de `r1` (jusqu'à G5).
#[derive(Debug, Default)]
pub struct FrozenSource {}

impl BodySource for FrozenSource {
    fn positions_at(&mut self, _t_tdb_s: f64, _out: &mut [[f64; 3]]) {
        todo!("G2")
    }
}

#[cfg(test)]
mod tests {
    /// Test vide : le module est déclaré et compile (squelette L0).
    #[test]
    fn module_is_declared() {}
}
