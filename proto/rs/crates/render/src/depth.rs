//! Reverse-Z, plan lointain infini, D32 flottant, plan proche <= 0,05 m (F4). Constantes figées en G1 ;
//! les matrices de projection sont construites en G2.

pub use crate::device::DEPTH_FORMAT;

/// Valeur d'effacement de la profondeur (plan lointain, reverse-Z).
pub const CLEAR_DEPTH: f32 = 0.0;
/// Comparaison de profondeur des pipelines (reverse-Z : le plus grand est le plus proche).
pub const DEPTH_COMPARE: wgpu::CompareFunction = wgpu::CompareFunction::Greater;
/// Plan proche maximal admis (m).
pub const MAX_NEAR_M: f32 = 0.05;

#[cfg(test)]
mod tests {
    #[test]
    fn module_is_declared() {}

    #[test]
    fn reverse_z_conventions() {
        assert_eq!(super::CLEAR_DEPTH, 0.0);
        assert_eq!(super::DEPTH_COMPARE, wgpu::CompareFunction::Greater);
    }
}
