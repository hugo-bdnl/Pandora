//! D6 : drapeaux FTZ / DAZ du MXCSR à 0 sur le fil physique (spec 002 § 2.4).
//!
//! `unsafe` est interdit dans `sim` : le registre n'est donc pas lu, le comportement est sondé. Avec FTZ
//! (flush-to-zero), un résultat dénormalisé est remplacé par 0 ; avec DAZ (denormals-are-zero), une entrée
//! dénormalisée est lue comme 0. Les deux sondes utilisent des opérandes lus à l'exécution (`black_box`) pour
//! que le compilateur ne les évalue pas à la compilation.

use std::hint::black_box;

use crate::state::SimError;

/// État observé de l'environnement flottant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FloatEnv {
    /// Les résultats dénormalisés sont vidés à 0.
    pub flush_to_zero: bool,
    /// Les entrées dénormalisées sont lues comme 0.
    pub denormals_are_zero: bool,
}

/// Sonde le fil courant.
pub fn probe() -> FloatEnv {
    // FTZ : MIN_POSITIVE / 2 est dénormalisé ; non nul si FTZ est inactif.
    let flushed = black_box(f64::MIN_POSITIVE) * black_box(0.5) == 0.0;
    // DAZ : le plus petit dénormalisé (2^-1074) fois 2^1000 vaut 2^-74, normal ; nul si DAZ est actif.
    let tiny = black_box(f64::from_bits(1));
    let big = black_box(f64::from_bits(0x7E70_0000_0000_0000)); // 2^1000
    let denormal_input_zeroed = tiny * big == 0.0;
    FloatEnv {
        flush_to_zero: flushed,
        denormals_are_zero: denormal_input_zeroed,
    }
}

/// Vérifie D6 à partir d'une sonde donnée.
///
/// # Errors
/// FTZ ou DAZ actif.
pub fn check_with(env: FloatEnv) -> Result<(), SimError> {
    if env.flush_to_zero || env.denormals_are_zero {
        return Err(SimError::Integration(format!(
            "D6 : environnement flottant non conforme (FTZ = {}, DAZ = {}) ; ils doivent valoir 0",
            env.flush_to_zero, env.denormals_are_zero
        )));
    }
    Ok(())
}

/// Vérifie D6 sur le fil courant (à appeler au démarrage de chaque fil de calcul).
///
/// # Errors
/// FTZ ou DAZ actif sur ce fil.
pub fn check() -> Result<(), SimError> {
    check_with(probe())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_thread_has_ftz_and_daz_cleared() {
        assert_eq!(
            probe(),
            FloatEnv {
                flush_to_zero: false,
                denormals_are_zero: false
            }
        );
        assert!(check().is_ok());
    }

    #[test]
    fn probe_discriminates_denormal_arithmetic() {
        // Garde de la sonde : sans FTZ/DAZ, le produit dénormalisé est bien non nul.
        let d = black_box(f64::MIN_POSITIVE) * black_box(0.5);
        assert!(d > 0.0 && d < f64::MIN_POSITIVE);
    }

    #[test]
    fn active_ftz_or_daz_is_refused_explicitly() {
        for env in [
            FloatEnv {
                flush_to_zero: true,
                denormals_are_zero: false,
            },
            FloatEnv {
                flush_to_zero: false,
                denormals_are_zero: true,
            },
            FloatEnv {
                flush_to_zero: true,
                denormals_are_zero: true,
            },
        ] {
            let err = check_with(env).expect_err("doit être refusé");
            assert!(err.to_string().contains("D6"));
        }
    }
}
