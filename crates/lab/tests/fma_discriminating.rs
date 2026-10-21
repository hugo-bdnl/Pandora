//! D1 : preuve que les opérandes de la garde FMA (`sim/tests/fma_guard.rs`) distinguent FMA et non-FMA.
//! Hors chemin déterministe : `mul_add` y est permis.
#![allow(clippy::disallowed_methods)]

use std::hint::black_box;

#[test]
fn fused_and_unfused_results_differ_on_the_guard_operands() {
    let eps = black_box(f64::from_bits(0x3E10_0000_0000_0000)); // 2^-30
    let a = black_box(1.0 + eps);
    let c = black_box(-(1.0 + eps + eps));
    let fused = a.mul_add(a, c);
    assert_eq!(fused, f64::from_bits(0x3C30_0000_0000_0000)); // 2^-60
    assert_ne!(fused, (a * a) + c);
}
