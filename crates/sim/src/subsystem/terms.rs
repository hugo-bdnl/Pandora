//! Termes de force propres aux sous-systèmes (lunes-et-aplatissement.md § 3.3 à 3.6) : zonal J2 et J4 de la planète,
//! figure propre des Galiléennes, 1PN de la planète. Fonctions pures de nombres, sans tampon.
//!
//! Prototype B0 (lot 0d) : ce n'est pas le code de production du lot 1b (`crates/sim/src/forces_zonal.rs`).

use crate::forces::solar_post_newtonian_on_test_mass;

/// Accélération zonale (J2 et J4) d'une planète sur un corps à `r` (vecteur planète vers corps), pôle unitaire `pole` :
///
/// `a = sum_{n in {2, 4}} mu J_n R^n / r^(n+2) [ (n+1) P_n(z) r_hat - P_n'(z) (k - z r_hat) ]`, `z = r_hat . k`.
///
/// C'est `-grad` du potentiel perturbateur `+ mu J_n R^n P_n(z) / r^(n+1)` (harmoniques non normalisés). Contrôles de
/// signe : équateur `a = -(3/2) mu J2 R^2 / r^4 r_hat` ; pôle `a = +3 mu J2 R^2 / r^4 r_hat`.
pub fn zonal_acceleration(
    r: [f64; 3],
    pole: [f64; 3],
    mu_m3_per_s2: f64,
    r_ref_m: f64,
    j2: f64,
    j4: f64,
) -> [f64; 3] {
    let r2 = r[0] * r[0] + r[1] * r[1] + r[2] * r[2];
    let rn = r2.sqrt();
    let inv = 1.0 / rn;
    let rh = [r[0] * inv, r[1] * inv, r[2] * inv];
    let z = rh[0] * pole[0] + rh[1] * pole[1] + rh[2] * pole[2];
    let z2 = z * z;
    // n = 2 : P2 = (3 z^2 - 1) / 2, P2' = 3 z.
    let p2 = 0.5 * (3.0 * z2 - 1.0);
    let dp2 = 3.0 * z;
    // n = 4 : P4 = (35 z^4 - 30 z^2 + 3) / 8, P4' = (140 z^3 - 60 z) / 8.
    let p4 = (35.0 * z2 * z2 - 30.0 * z2 + 3.0) / 8.0;
    let dp4 = (140.0 * z2 * z - 60.0 * z) / 8.0;
    let r_ref2 = r_ref_m * r_ref_m;
    let inv2 = inv * inv;
    // mu J2 R^2 / r^4 et mu J4 R^4 / r^6.
    let c2 = mu_m3_per_s2 * j2 * r_ref2 * inv2 * inv2;
    let c4 = mu_m3_per_s2 * j4 * r_ref2 * r_ref2 * inv2 * inv2 * inv2;
    let (radial, polar) = (3.0 * p2 * c2 + 5.0 * p4 * c4, dp2 * c2 + dp4 * c4);
    // - P_n' (k - z r_hat) = -P_n' k + P_n' z r_hat.
    let along_r = radial + polar * z;
    [
        along_r * rh[0] - polar * pole[0],
        along_r * rh[1] - polar * pole[1],
        along_r * rh[2] - polar * pole[2],
    ]
}

/// Terme radial de la figure propre d'une lune synchrone (§ 3.4) : accélération de la LUNE,
/// `a_s = -3 mu_P K_s r / r^5`, `r` = lune moins planète, `K_s = R_s^2 (J2_s / 2 + 3 C22_s)` en m^2. La réaction sur la
/// planète est `-(mu_s / mu_P) a_s` (troisième loi).
pub fn figure_acceleration(r: [f64; 3], mu_planet_m3_per_s2: f64, k_m2: f64) -> [f64; 3] {
    let r2 = r[0] * r[0] + r[1] * r[1] + r[2] * r[2];
    let r5 = r2 * r2 * r2.sqrt();
    let f = -3.0 * mu_planet_m3_per_s2 * k_m2 / r5;
    [f * r[0], f * r[1], f * r[2]]
}

/// 1PN de la planète sur une lune (§ 3.6) : même terme que celui du Soleil, `r` et `v` relatifs à la planète de GM
/// `mu_planet_m3_per_s2`.
pub fn planet_post_newtonian(r: [f64; 3], v: [f64; 3], mu_planet_m3_per_s2: f64) -> [f64; 3] {
    solar_post_newtonian_on_test_mass(r, v, mu_planet_m3_per_s2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::SPEED_OF_LIGHT_M_PER_S;

    const MU: f64 = 1.266865319003704e17;
    const RREF: f64 = 71_492_000.0;
    const J2: f64 = 1.46965063e-2;
    const J4: f64 = -5.866085e-4;

    fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
    }

    /// Potentiel perturbateur `+ mu sum J_n R^n P_n(z) / r^(n+1)` (énergie potentielle par masse, `a = -grad`).
    fn perturbing_potential(r: [f64; 3], k: [f64; 3]) -> f64 {
        let rn = dot(r, r).sqrt();
        let z = dot(r, k) / rn;
        let p2 = 0.5 * (3.0 * z * z - 1.0);
        let p4 = (35.0 * (z * z * z * z) - 30.0 * z * z + 3.0) / 8.0;
        MU * J2 * RREF * RREF * p2 / (rn * rn * rn)
            + MU * J4 * RREF * RREF * RREF * RREF * p4 / (rn * rn * rn * rn * rn)
    }

    #[test]
    fn equator_and_pole_signs_follow_the_documented_closed_forms() {
        let k = [0.0, 0.0, 1.0];
        let d = 4.2e8;
        let eq = zonal_acceleration([d, 0.0, 0.0], k, MU, RREF, J2, 0.0);
        let expected = -1.5 * MU * J2 * RREF * RREF / (d * d * d * d);
        assert!((eq[0] / expected - 1.0).abs() < 1e-14, "{eq:?}");
        assert!(eq[1] == 0.0 && eq[2].abs() < 1e-30);
        let pole = zonal_acceleration([0.0, 0.0, d], k, MU, RREF, J2, 0.0);
        let expected = 3.0 * MU * J2 * RREF * RREF / (d * d * d * d);
        assert!((pole[2] / expected - 1.0).abs() < 1e-14, "{pole:?}");
    }

    #[test]
    fn zonal_acceleration_is_minus_the_gradient_of_the_perturbing_potential() {
        // Pôle incliné, point général : différences finies centrées d'ordre 4 sur le potentiel.
        let k = {
            let v = [0.3_f64, -0.2, 0.9];
            let n = dot(v, v).sqrt();
            [v[0] / n, v[1] / n, v[2] / n]
        };
        let r = [3.1e8, -2.4e8, 1.7e8];
        let a = zonal_acceleration(r, k, MU, RREF, J2, J4);
        let h = 1.0e3;
        for c in 0..3 {
            let phi = |s: f64| {
                let mut x = r;
                x[c] += s;
                perturbing_potential(x, k)
            };
            let grad = (8.0 * (phi(h) - phi(-h)) - (phi(2.0 * h) - phi(-2.0 * h))) / (12.0 * h);
            let scale = a.iter().map(|v| v.abs()).fold(0.0, f64::max);
            assert!(
                (a[c] + grad).abs() < 1e-7 * scale,
                "c={c} a={} -grad={}",
                a[c],
                -grad
            );
        }
    }

    #[test]
    fn zonal_term_without_j2_and_j4_is_zero() {
        let a = zonal_acceleration([1e8, 2e8, 3e8], [0.0, 0.6, 0.8], MU, RREF, 0.0, 0.0);
        assert_eq!(a, [0.0; 3]);
    }

    #[test]
    fn figure_term_shifts_the_circular_mean_motion_as_documented() {
        // Orbite circulaire r : n^2 r = mu / r^2 + 3 mu K / r^4  =>  n^2 / n_kepler^2 = 1 + 3 K / r^2.
        let (r, k) = (
            4.2e8,
            (1829.4e3_f64 * 1829.4e3_f64) * (1.8236e-3 / 2.0 + 3.0 * 5.497e-4),
        );
        let a = figure_acceleration([r, 0.0, 0.0], MU, k);
        assert!(a[0] < 0.0 && a[1] == 0.0 && a[2] == 0.0);
        let ratio = -a[0] / (MU / (r * r));
        assert!((ratio - 3.0 * k / (r * r)).abs() < 1e-12 * ratio);
        // Valeur citée au § 1 : (R/r)^2 (J2/2 + 3 C22) 3 = 1,45e-7 pour Io.
        assert!((ratio / 1.45e-7 - 1.0).abs() < 0.05, "{ratio}");
    }

    #[test]
    fn planet_post_newtonian_matches_the_closed_form_for_a_circular_orbit() {
        let (mu, r) = (MU, 4.2e8);
        let v = (mu / r).sqrt();
        let a = planet_post_newtonian([r, 0.0, 0.0], [0.0, v, 0.0], mu);
        let expected =
            3.0 * mu * mu / (SPEED_OF_LIGHT_M_PER_S * SPEED_OF_LIGHT_M_PER_S * r * r * r);
        assert!((a[0] / expected - 1.0).abs() < 1e-14);
    }
}
