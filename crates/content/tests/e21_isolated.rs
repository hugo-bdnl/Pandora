//! E2.1 lot 5 (CA-199, `TOL-86` (a)) : distance minimale d'un système isolé, CRA § 8.

use pandora_content::creator::{
    ISOLATED_MAX_DISTANCE_M, isolated_minimum_distance_m, isolated_required_distance_m,
};
use pandora_sim::constants::AU_M;

#[test]
fn ca_199_the_minimum_distance_follows_the_formula_at_the_five_masses() {
    // (M en M☉, tableau de CRA § 8 en au, arrondi à l'au).
    for (mass, table_au) in [
        (12.0, 50_000.0),
        (20.0, 59_282.0),
        (31.0, 68_606.0),
        (50.0, 80_457.0),
        (70.0, 90_007.0),
    ] {
        let measured = isolated_minimum_distance_m(mass);
        // Indépendant de la racine cubique du code : (d / 5 × 10⁴ au)³ = max(1, M / 12), écart relatif sur d = un tiers.
        let ratio = measured / (5.0e4 * AU_M);
        let error = (ratio * ratio * ratio / f64::max(1.0, mass / 12.0) - 1.0).abs() / 3.0;
        println!("TOL-86 (a) M = {mass} M☉ : écart relatif {error:e} (tolérance 1e-12)");
        assert!(error <= 1.0e-12);
        assert!(
            (measured / AU_M - table_au).abs() < 1.0,
            "{}",
            measured / AU_M
        );
    }
    assert_eq!(
        isolated_minimum_distance_m(0.1),
        isolated_minimum_distance_m(12.0)
    );
}

#[test]
fn ca_199_no_room_above_the_limit_mass() {
    assert!(isolated_minimum_distance_m(69.98) < ISOLATED_MAX_DISTANCE_M);
    assert!(isolated_minimum_distance_m(69.99) > ISOLATED_MAX_DISTANCE_M);
    assert_eq!(isolated_required_distance_m(200.0), ISOLATED_MAX_DISTANCE_M);
}
