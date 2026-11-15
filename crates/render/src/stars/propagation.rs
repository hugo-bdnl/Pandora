//! Miroir CPU, en f32, de la géométrie du sommet de `stars.wgsl` (`plan-r3.md` § 2.3).
//!
//! La formule est celle de `StarRecord::direction_icrf_at` (mouvement d'espace à vitesse radiale nulle, amendement A-1)
//! puis la parallaxe de la caméra. Le test compare ce miroir à la référence f64 ; les tests GPU (`tests/r3_stars.rs`)
//! comparent ensuite le shader à la référence f64 : si le shader et le miroir divergent, l'un des deux le dit.

/// Époque du catalogue : J2016,0 en secondes TDB depuis J2000 (`docs/physics/catalogue-etoiles.md` § 8). Même valeur que
/// `pandora_data::stars::STAR_EPOCH_TDB_S` (`render` ne dépend pas de `data` ; l'égalité est à vérifier côté `app`).
pub const STAR_EPOCH_TDB_S: f64 = 504_921_600.0;

/// Année julienne (s), IAU.
pub const JULIAN_YEAR_S: f64 = 31_557_600.0;

/// Direction et éclairement d'une étoile vus de la caméra.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Seen {
    /// Direction unitaire caméra -> étoile (ICRF).
    pub direction: [f32; 3],
    /// Distance caméra -> étoile (pc).
    pub distance_pc: f32,
    /// Facteur d'éclairement `(d_catalogue / d_caméra)²`.
    pub flux_factor: f32,
}

fn length(v: [f32; 3]) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn normalize(v: [f32; 3]) -> [f32; 3] {
    let n = length(v);
    [v[0] / n, v[1] / n, v[2] / n]
}

/// Géométrie du sommet : `u = normalise(û₀ + μ⃗ Δt)`, `p = d_cat u - obs`, direction `p / |p|`, facteur `(d_cat / |p|)²`.
pub fn seen_from(
    direction_epoch: [f32; 3],
    proper_motion_rad_per_yr: [f32; 3],
    distance_pc: f32,
    dt_yr: f32,
    observer_pc: [f32; 3],
) -> Seen {
    let u = normalize([
        direction_epoch[0] + proper_motion_rad_per_yr[0] * dt_yr,
        direction_epoch[1] + proper_motion_rad_per_yr[1] * dt_yr,
        direction_epoch[2] + proper_motion_rad_per_yr[2] * dt_yr,
    ]);
    let p = [
        distance_pc * u[0] - observer_pc[0],
        distance_pc * u[1] - observer_pc[1],
        distance_pc * u[2] - observer_pc[2],
    ];
    let d = length(p);
    let ratio = distance_pc / d;
    Seen {
        direction: [p[0] / d, p[1] / d, p[2] / d],
        distance_pc: d,
        flux_factor: ratio * ratio,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn normalise(v: [f64; 3]) -> [f64; 3] {
        let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        [v[0] / n, v[1] / n, v[2] / n]
    }

    /// Référence f64 : `StarRecord::direction_icrf_at` puis parallaxe.
    fn reference(
        u0: [f64; 3],
        pm: [f64; 3],
        d_pc: f64,
        dt_yr: f64,
        obs: [f64; 3],
    ) -> ([f64; 3], f64) {
        let u = normalise([
            u0[0] + pm[0] * dt_yr,
            u0[1] + pm[1] * dt_yr,
            u0[2] + pm[2] * dt_yr,
        ]);
        let p = [
            d_pc * u[0] - obs[0],
            d_pc * u[1] - obs[1],
            d_pc * u[2] - obs[2],
        ];
        let n = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
        ([p[0] / n, p[1] / n, p[2] / n], n)
    }

    fn angle_px(a: [f64; 3], b: [f64; 3]) -> f64 {
        let cross = [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ];
        let sin = (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt();
        let cos = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        // 1 px = 60° / 1080 (1080p, champ vertical 60°, au centre : `catalogue-etoiles.md` § 5 : 112,5").
        sin.atan2(cos) / (60f64.to_radians() / 1080.0)
    }

    fn f32s(v: [f64; 3]) -> [f32; 3] {
        [v[0] as f32, v[1] as f32, v[2] as f32]
    }

    #[test]
    fn gpu_proper_motion_matches_cpu_reference_1976_2076() {
        // Étoiles d'essai : Barnard (10,3 "/an), Kapteyn (8,6 "/an, δ = -45°), un pôle (pas de singularité), une étoile
        // ordinaire. 1" = 4,848e-6 rad.
        let arcsec = std::f64::consts::PI / 648_000.0;
        let cases = [
            (269.45_f64, 4.69_f64, [-0.80, 10.33], 1.83),
            (77.0, -45.0, [6.5, -5.7], 3.9),
            (10.0, 89.9, [0.2, 0.1], 1000.0),
            (200.0, -60.0, [-3.68, 0.48], 1.34),
            (123.0, 20.0, [0.003, -0.002], 300.0),
        ];
        for (ra_deg, dec_deg, mu_arcsec, d_pc) in cases {
            let (ra, dec) = (ra_deg.to_radians(), dec_deg.to_radians());
            let u0 = [dec.cos() * ra.cos(), dec.cos() * ra.sin(), dec.sin()];
            let e_ra = [-ra.sin(), ra.cos(), 0.0];
            let e_dec = [-dec.sin() * ra.cos(), -dec.sin() * ra.sin(), dec.cos()];
            let pm = [0, 1, 2].map(|i| (mu_arcsec[0] * e_ra[i] + mu_arcsec[1] * e_dec[i]) * arcsec);
            for dt_yr in [-40.0, 0.0, 10.0, 60.0] {
                for obs in [[0.0; 3], [0.0, 0.0, 0.49], [-0.1, 0.2, 0.3]] {
                    let (want, want_d) = reference(u0, pm, d_pc, dt_yr, obs);
                    let got = seen_from(f32s(u0), f32s(pm), d_pc as f32, dt_yr as f32, f32s(obs));
                    let g = [0, 1, 2].map(|i| f64::from(got.direction[i]));
                    let err = angle_px(want, g);
                    assert!(
                        err <= 0.05,
                        "({ra_deg}, {dec_deg}) Δt {dt_yr} an, obs {obs:?} : {err} px"
                    );
                    assert!((f64::from(got.distance_pc) / want_d - 1.0).abs() < 1e-5);
                    let factor = (d_pc / want_d).powi(2);
                    assert!((f64::from(got.flux_factor) / factor - 1.0).abs() < 1e-4);
                }
            }
        }
    }

    #[test]
    fn parallax_moves_the_nearest_star_by_the_geometric_angle() {
        // Proxima : 1,30 pc, vue de 0,4848 pc (10^5 au) perpendiculairement : déplacement atan(0,4848 / 1,30) = 20,4°.
        let got = seen_from([1.0, 0.0, 0.0], [0.0; 3], 1.30, 0.0, [0.0, 0.4848, 0.0]);
        let shift = f64::from(-got.direction[1])
            .atan2(f64::from(got.direction[0]))
            .to_degrees();
        assert!((shift - 20.46).abs() < 0.05, "{shift}°");
        // Éclairement : (1,30 / |p|)², |p| = 1,3875 -> 0,878.
        assert!(
            (f64::from(got.flux_factor) - 0.878).abs() < 2e-3,
            "{}",
            got.flux_factor
        );
    }
}
