//! Température d'équilibre, sans atmosphère (CRA § 3, TX-15) : `T = [ (1-A)/(4 σ) Σ L_k / (4 π d_k²) ]^(1/4)`, flux
//! additionnés sur les étoiles de la région à l'instant affiché. Valeur calculée à la lecture, jamais stockée.

use pandora_model::emission::Emission;
use pandora_sim::constants::STEFAN_BOLTZMANN_W_PER_M2_K4;

/// Température en K pour l'albédo de Bond `bond_albedo` (dans [0 ; 1]) et les étoiles `(émission, distance centre à
/// centre en m)`. La luminosité est celle de [`Emission`] (rayon et température en vigueur), jamais celle du magasin.
///
/// `None` : aucune étoile (« — »). `Some(0.0)` : albédo 1. Une distance nulle ou non finie est ignorée (le corps lui-même).
pub fn equilibrium_temperature_k(bond_albedo: f64, stars: &[(Emission, f64)]) -> Option<f64> {
    let mut flux_w_per_m2 = None;
    for (emission, distance_m) in stars {
        if distance_m.is_finite() && *distance_m > 0.0 {
            let flux =
                emission.luminosity_w / (4.0 * std::f64::consts::PI * distance_m * distance_m);
            flux_w_per_m2 = Some(flux_w_per_m2.unwrap_or(0.0) + flux);
        }
    }
    flux_w_per_m2.map(|flux| {
        let fourth_power =
            (1.0 - bond_albedo).max(0.0) * flux / (4.0 * STEFAN_BOLTZMANN_W_PER_M2_K4);
        fourth_power.sqrt().sqrt()
    })
}
