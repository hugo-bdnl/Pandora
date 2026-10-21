//! Test « garde FMA » (spec D1/D2) : aucune contraction `a*b+c` en FMA ne doit survenir.
//! Valeurs lues à l'exécution (`black_box`) pour lesquelles `fl(a*b)+c != fma(a,b,c)`.

use std::hint::black_box;

/// a = b = 1 + 2^-30, c = -(1 + 2^-29) : a*b = 1 + 2^-29 + 2^-60.
/// Non fusionné : fl(a*b) = 1 + 2^-29, somme = 0. Fusionné : 2^-60.
fn operands() -> (f64, f64, f64) {
    let eps = black_box(f64::from_bits(0x3E10_0000_0000_0000)); // 2^-30
    let a = 1.0 + eps;
    let c = -(1.0 + eps + eps);
    (black_box(a), black_box(a), black_box(c))
}

#[test]
fn product_then_sum_is_not_fused() {
    let (a, b, c) = operands();
    let product = a * b;
    let unfused = product + c;
    assert_eq!(
        unfused, 0.0,
        "contraction FMA détectée : a*b+c a été fusionné (D1)"
    );
}

/// Le résultat mathématique exact de `a*b + c` vaut 2^-60 (ci-dessus) : un résultat fusionné serait différent de
/// 0, donc la garde distingue bien FMA et non-FMA. La preuve par `mul_add` est dans
/// `crates/lab/tests/fma_discriminating.rs` (`mul_add` est interdit dans `sim`, D1).
#[test]
fn guard_is_discriminating() {
    let (a, b, c) = operands();
    let two_pow_minus_60 = f64::from_bits(0x3C30_0000_0000_0000);
    assert_ne!((a * b) + c, two_pow_minus_60);
}

#[test]
fn target_has_no_fma_feature() {
    let fma = black_box(cfg!(target_feature = "fma"));
    let avx = black_box(cfg!(target_feature = "avx"));
    assert!(!fma, "target-feature fma activée (D2)");
    assert!(!avx, "target-feature avx activée (D2)");
}

/// D6 : drapeaux FTZ / DAZ à 0 sur le fil de test (sondes avec opérandes lus à l'exécution, indépendantes de
/// `sim::fp_env` qui est un squelette en L0).
#[test]
fn ftz_and_daz_are_cleared() {
    let flushed = black_box(f64::MIN_POSITIVE) * black_box(0.5);
    assert!(flushed > 0.0, "FTZ actif (D6)");
    let tiny = black_box(f64::from_bits(1));
    let big = black_box(f64::from_bits(0x7E70_0000_0000_0000)); // 2^1000
    assert!(tiny * big > 0.0, "DAZ actif (D6)");
}
