//! Position galactique du Soleil dans le repère d'univers (ENF-21, CA-50). Lot P7.
//!
//! Source unique : `docs/physics/constantes.md` § « Soleil dans la Galaxie » (lot A1 de la spec 003), construction
//! recommandée : repère d'univers **centré sur Sgr A\***, **axes ICRS** (aucune rotation des catalogues d'étoiles ni
//! des éphémérides), le Soleil et le barycentre du système solaire étant confondus à cette échelle (écart ≤ ~0,01 au,
//! soit ~10⁻⁹ `R0`, très en dessous de l'incertitude de `R0`).
//!
//! `r_SSB = −R0 û`, `û` = vecteur unitaire de Sgr A\* en ICRS (α = 17 h 45 min 40,0409 s, δ = −29° 00′ 28,118″,
//! J2000, [RB04]) ; `R0 = 8 275 pc` ([GRAV21] éq. 38), soit 2,553 398 × 10²⁰ m avec le parsec
//! (648 000/π) au exact ([B2] note 4, avec l'au exacte de l'IAU 2012 B2). Les valeurs ci-dessous sont celles du
//! document, à 7 chiffres significatifs (0,4 % d'incertitude sur `R0`, soit ~33 pc ≈ 10¹⁸ m : sans effet en E1.1, zoom limité à 10⁵ au, EF-09b).
//!
//! Limite connue : le Soleil est fixe dans ce repère ; sa vitesse galactique (~240 km/s) le déplace de ~0,025 pc par
//! siècle, hors de toute échelle visible en E1.1. Sgr A\* est assimilé au centre dynamique de la Galaxie.

use pandora_coords::UniversePos;
use pandora_coords::glam::DVec3;

/// Distance Soleil – Sgr A\* `R0` en mètres : 8 275 pc = 2,553 398 × 10²⁰ m (± 9 pc stat., ± 33 pc syst., 0,4 %).
pub const SUN_SGR_A_DISTANCE_M: f64 = 2.553_398e20;

/// Position du barycentre du système solaire dans un repère centré sur Sgr A\*, axes ICRS, en mètres :
/// `−R0 û`, `û = (−0,054 657 18 ; −0,872 843 98 ; −0,484 928 84)`.
pub const SOLAR_SYSTEM_GALACTIC_POSITION_M: [f64; 3] = [1.395_615e19, 2.228_718e20, 1.238_216e20];

/// Sources citées exactement comme dans `constantes.md` (références [GRAV21], [RB04], [B2]).
pub const SOLAR_SYSTEM_ORIGIN_SOURCE: &str = "GRAVITY Collaboration (Abuter, R., et al.) 2021, \
« Improved GRAVITY astrometric accuracy from modeling of optical aberrations », A&A 647:A59, \
doi:10.1051/0004-6361/202040208 (arXiv:2101.12098, éq. 38 et Table 3) pour R0 = 8 275 pc ; \
Reid, M. J., Brunthaler, A. 2004, « The Proper Motion of Sgr A*. II. The Mass of Sgr A* », ApJ 616:872, \
doi:10.1086/424960 (note de la Table 1) pour la direction de Sgr A* ; \
parsec = (648 000/π) au exact (IAU 2015 B2, Mamajek et al., arXiv:1510.06262, note 4 ; au exacte de l'IAU 2012 B2) ; construction : docs/physics/constantes.md, \
« Soleil dans la Galaxie (ENF-21, CA-50) »";

/// Origine de la région « système solaire » dans l'univers (ADR-0013 §1) : la position galactique du Soleil.
pub fn solar_system_origin() -> UniversePos {
    // Constantes finies, de l'ordre de 10^20 m, très en deçà de la plage des cellules (~10^31 m) : `try_from_meters`
    // ne peut pas échouer. Un échec serait une constante corrompue : arrêt explicite, jamais un repli sur l'origine.
    UniversePos::try_from_meters(DVec3::from_array(SOLAR_SYSTEM_GALACTIC_POSITION_M))
        .expect("position galactique du Soleil : constantes finies, dans la plage des cellules")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origin_is_not_the_fallback_value() {
        assert_ne!(solar_system_origin(), UniversePos::ORIGIN);
    }
}
