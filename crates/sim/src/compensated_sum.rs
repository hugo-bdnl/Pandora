//! Sommation compensée (Rein & Spiegel 2015 section 3.2 ; Kahan 1965 ; Dekker 1971). Portage du prototype (`feat/proto-departage`).
//!
//! Mutation sur place (règle 5) : `kahan_add` met à jour ses arguments, c'est une brique de la boucle chaude.

/// Pas de Kahan : `*sum += inc`, la partie de poids faible perdue étant reportée dans `*comp`
/// (valeur vraie = `*sum - *comp`).
#[inline(always)]
pub fn kahan_add(sum: &mut f64, comp: &mut f64, inc: f64) {
    let y = inc - *comp;
    let s = *sum + y;
    *comp = s - *sum - y;
    *sum = s;
}

/// Diviseur de Veltkamp 2^27 + 1 pour f64.
const VELTKAMP_SPLITTER: f64 = 134_217_729.0;

/// Erreur d'arrondi exacte `e` du produit `p = fl(a * b)` : a * b = p + e (Dekker 1971). Pas de FMA (D1).
/// Valable en l'absence de débordement dans la découpe.
#[inline(always)]
pub fn two_product_error(a: f64, b: f64, p: f64) -> f64 {
    let t = VELTKAMP_SPLITTER * a;
    let a_hi = t - (t - a);
    let a_lo = a - a_hi;
    let t = VELTKAMP_SPLITTER * b;
    let b_hi = t - (t - b);
    let b_lo = b - b_hi;
    a_hi * b_hi - p + a_hi * b_lo + a_lo * b_hi + a_lo * b_lo
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kahan_recovers_small_increments() {
        let (mut sum, mut comp) = (1.0_f64, 0.0_f64);
        for _ in 0..1_000_000 {
            kahan_add(&mut sum, &mut comp, 1e-16);
        }
        // 1e6 x 1e-16 = 1e-10 ; sans compensation la somme resterait exactement 1.
        assert!((sum - comp - (1.0 + 1e-10)).abs() < 1e-15);
        assert!(sum > 1.0);
    }

    #[test]
    fn two_product_error_is_exact() {
        let a = 1.0 + f64::from_bits(0x3E10_0000_0000_0000); // 1 + 2^-30
        let b = a;
        let p = a * b;
        // a*b = 1 + 2^-29 + 2^-60 ; p = 1 + 2^-29 ; erreur = 2^-60.
        assert_eq!(
            two_product_error(a, b, p),
            f64::from_bits(0x3C30_0000_0000_0000)
        ); // 2^-60
    }
}
