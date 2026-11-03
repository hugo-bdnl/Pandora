//! Grille dyadique des pas de masses-tests (lot P3 ; masses-tests-pas-decouples.md § 2.3 ; ADR-0009 règle 2).
//!
//! Fonctions pures, sans état. Les temps sont RELATIFS à l'origine de grille `t_g` (jamais en TDB absolu : l'ulp de
//! 3 x 10^9 s vaut 5 x 10^-7 s, § 2.2). Le niveau `l` a le pas `dt_l = dt_max / 2^l` et les points de grille
//! `k dt_l` ; toutes les grilles contiennent les multiples de `dt_max`, donc un pas ne chevauche jamais une
//! frontière de bloc. Avec `dt_max` = 675 x 2^12 s, `k dt_l` est exact en f64.
//!
//! Pas par blocs : Dehnen & Read 2011, arXiv:1105.1082 § 2.3.3 (qui cite Makino 1991, PASJ 43:859, non relu).
// `!(x > y)` : volontairement sensible au NaN ; indices = arithmétique de composantes entrelacées.
#![allow(clippy::needless_range_loop, clippy::neg_cmp_op_on_partial_ord)]

use crate::constants::TEST_MASS_MIN_STEP_S;

/// Sens de propagation : `Forward` (temps croissant) ou `Backward` (CA-12, tir visé EF-23).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Forward,
    Backward,
}

/// Pas du niveau `level` : `dt_max / 2^level` (exact : division par une puissance de deux).
pub fn level_step_s(dt_max_s: f64, level: u32) -> f64 {
    dt_max_s / (1_u64 << level.min(62)) as f64
}

/// Plus petit niveau `l` de `[0, level_max]` tel que `dt_l <= wanted_step_s`. Un pas voulu nul, négatif ou minuscule
/// donne le niveau le plus profond (le test intra-pas d'EF-24 couvre ce qui est en dessous, § 2.3). Un pas voulu
/// `NaN` donne aussi le niveau le plus profond : la prudence, jamais un pas non borné.
pub fn choose_level(dt_max_s: f64, wanted_step_s: f64, level_max: u32) -> u32 {
    if wanted_step_s >= dt_max_s {
        return 0;
    }
    if !(wanted_step_s > 0.0) {
        return level_max;
    }
    let mut level = 0;
    while level < level_max && level_step_s(dt_max_s, level) > wanted_step_s {
        level += 1;
    }
    level
}

/// Fin d'un pas du niveau de pas `level_step_s` qui part de `t_rel_s` : le prochain point de grille strictement après
/// `t_rel_s` (strictement avant en sens `Backward`), au suivant si le pas serait plus court que 1 microseconde. Si
/// `t_rel_s` n'est pas sur la grille de ce niveau, le pas est plus court que `level_step_s` : une particule ne
/// remonte à un niveau plus grossier qu'en un point de la grille plus grossière.
pub fn step_end_rel_s(t_rel_s: f64, level_step_s: f64, direction: Direction) -> f64 {
    match direction {
        Direction::Forward => {
            let mut k = (t_rel_s / level_step_s).floor() + 1.0;
            let mut end = k * level_step_s;
            if end - t_rel_s < TEST_MASS_MIN_STEP_S {
                k += 1.0;
                end = k * level_step_s;
            }
            end
        }
        Direction::Backward => {
            let mut k = (t_rel_s / level_step_s).ceil() - 1.0;
            let mut end = k * level_step_s;
            if t_rel_s - end < TEST_MASS_MIN_STEP_S {
                k -= 1.0;
                end = k * level_step_s;
            }
            end
        }
    }
}

/// Fin du bloc qui contient `t_rel_s` en sens avant : le plus petit multiple de `dt_max` supérieur ou égal à
/// `t_rel_s` (un instant sur la frontière est sa propre fin).
pub fn block_end_rel_s(t_rel_s: f64, dt_max_s: f64) -> f64 {
    (t_rel_s / dt_max_s).ceil() * dt_max_s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::{DAY_S, TEST_MASS_DT_MAX_S, TEST_MASS_LEVEL_MAX};

    const H: f64 = TEST_MASS_DT_MAX_S;

    #[test]
    fn dt_max_is_675_times_2_pow_12_seconds_so_the_grid_is_exact() {
        assert_eq!(H, 675.0 * 4096.0);
        for level in 0..=TEST_MASS_LEVEL_MAX {
            let dt = level_step_s(H, level);
            // 2^31 divise 675 x 2^12 x 2^19 : les entiers k dt_l restent exacts jusqu'à 2^53.
            assert_eq!(dt * (1_u64 << level) as f64, H);
        }
        assert!((level_step_s(H, TEST_MASS_LEVEL_MAX) - 1.287e-3).abs() < 1e-5);
    }

    #[test]
    fn choose_level_is_the_smallest_level_not_above_the_wanted_step() {
        assert_eq!(choose_level(H, 100.0 * DAY_S, 31), 0);
        assert_eq!(choose_level(H, H, 31), 0);
        assert_eq!(choose_level(H, 0.999 * H, 31), 1);
        assert_eq!(choose_level(H, H / 2.0, 31), 1);
        assert_eq!(choose_level(H, 10.0 * DAY_S, 31), 2); // 32 / 4 = 8 j <= 10 j < 16 j
        for level in 0..=31_u32 {
            let dt = level_step_s(H, level);
            assert_eq!(choose_level(H, dt, 31), level);
        }
        assert_eq!(choose_level(H, 0.0, 31), 31);
        assert_eq!(choose_level(H, -5.0, 31), 31);
        assert_eq!(choose_level(H, f64::NAN, 31), 31);
        assert_eq!(choose_level(H, 1.0e-9, 31), 31);
        assert_eq!(choose_level(H, 1.0e-9, 12), 12);
    }

    #[test]
    fn forward_step_ends_on_the_next_grid_point_of_its_level() {
        let dt = level_step_s(H, 2);
        assert_eq!(step_end_rel_s(0.0, dt, Direction::Forward), dt);
        assert_eq!(step_end_rel_s(dt, dt, Direction::Forward), 2.0 * dt);
        // Départ non aligné : pas plus court (montée seulement aux points de synchronisation).
        assert_eq!(step_end_rel_s(0.3 * dt, dt, Direction::Forward), dt);
        assert_eq!(step_end_rel_s(5.5 * dt, dt, Direction::Forward), 6.0 * dt);
    }

    #[test]
    fn a_step_shorter_than_one_microsecond_goes_to_the_following_point() {
        let dt = level_step_s(H, 3);
        let almost = dt - 2.0e-7;
        assert_eq!(step_end_rel_s(almost, dt, Direction::Forward), 2.0 * dt);
        assert_eq!(step_end_rel_s(-almost, dt, Direction::Backward), -2.0 * dt);
    }

    #[test]
    fn backward_step_ends_on_the_previous_grid_point_and_the_grid_extends_to_the_past() {
        let dt = level_step_s(H, 4);
        assert_eq!(step_end_rel_s(dt, dt, Direction::Backward), 0.0);
        assert_eq!(step_end_rel_s(0.0, dt, Direction::Backward), -dt);
        assert_eq!(step_end_rel_s(-0.5 * dt, dt, Direction::Backward), -dt);
        assert_eq!(step_end_rel_s(3.5 * dt, dt, Direction::Backward), 3.0 * dt);
        // Aller puis retour sur la même grille : symétrie des points.
        assert_eq!(step_end_rel_s(-dt, dt, Direction::Forward), 0.0);
    }

    #[test]
    fn block_end_is_the_smallest_multiple_of_dt_max_not_before_t() {
        assert_eq!(block_end_rel_s(0.0, H), 0.0);
        assert_eq!(block_end_rel_s(1.0, H), H);
        assert_eq!(block_end_rel_s(H, H), H);
        assert_eq!(block_end_rel_s(H + 1.0, H), 2.0 * H);
        assert_eq!(block_end_rel_s(-1.0, H), 0.0);
    }

    #[test]
    fn every_grid_contains_the_block_boundaries() {
        for level in 0..=TEST_MASS_LEVEL_MAX {
            let dt = level_step_s(H, level);
            let k = (1_u64 << level) as f64;
            // Le point de grille du niveau juste avant la frontière suivante tombe exactement sur elle.
            assert_eq!(step_end_rel_s(H - dt, dt, Direction::Forward), H);
            assert_eq!(k * dt, H);
        }
    }
}
