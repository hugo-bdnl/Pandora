//! Contrôle d'accélération de la piste (b) (lunes-et-aplatissement.md § 5.3) : `|a_B,Q - <a_membres + a_Z>_T|` à `R_PB` et
//! `2 R_PB`, 26 directions, moyenne sur la période du membre le plus lent. Le quadripôle moyen doit retomber au résidu des
//! termes négligés, très sous `a_lim` = 1e-13 m/s^2 ; l'écart du barycentre seul (sans la piste) est donné pour comparaison.

use std::fmt::Write as _;

use pandora_sim::subsystem::terms::zonal_acceleration;
use pandora_sim::testmass::{quadrupole_acceleration_delta, quadrupole_moments};

use super::data::{Scene, T0_TDB_S};
use super::region::{Region, RegionOptions};
use super::systems::SystemBuild;

const A_LIM: f64 = 1.0e-13;
const SAMPLES: usize = 96;

/// Un instant d'échantillonnage : temps TDB, positions et vitesses des membres relatives au barycentre.
type Sample = (f64, Vec<[f64; 3]>, Vec<[f64; 3]>);

fn norm(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

/// Les 26 directions du cube unité (sans l'origine), normalisées.
fn directions() -> Vec<[f64; 3]> {
    let mut out = Vec::new();
    for i in -1..=1 {
        for j in -1..=1 {
            for k in -1..=1 {
                if (i, j, k) != (0, 0, 0) {
                    let v = [f64::from(i), f64::from(j), f64::from(k)];
                    let n = norm(v);
                    out.push([v[0] / n, v[1] / n, v[2] / n]);
                }
            }
        }
    }
    out
}

/// Rapport du contrôle d'accélération : un tableau par système.
///
/// # Errors
/// Échec de construction de la région ou de lecture des sous-systèmes.
pub fn farcheck_report(
    scene: &Scene,
    builds: &[SystemBuild],
) -> Result<(String, f64, f64), String> {
    let mut region = Region::new(
        scene,
        builds,
        &(Vec::new(), Vec::new()),
        RegionOptions {
            subsystems: true,
            threads: 1,
            prune: false,
        },
    )?;
    let t_start = T0_TDB_S + 5.0 * 86_400.0;
    let longest = builds
        .iter()
        .flat_map(|b| b.pb.member_orbits.iter().map(|o| o.period_s))
        .filter(|p| p.is_finite())
        .fold(0.0, f64::max);
    region.advance_to(t_start + longest + 30.0 * 86_400.0)?;
    let mut s = String::new();
    let (mut ratio_q, mut ratio_b) = (0.0_f64, 0.0_f64);
    let _ = writeln!(
        s,
        "| Système | `d` | Période moyennée (j) | Pire écart de la piste (b) (m/s^2) | Pire écart du barycentre seul (m/s^2) | Rapport à `a_lim` (b) | Rapport à `a_lim` (barycentre seul) |\n|---|---|---|---|---|---|---|"
    );
    for (slot, b) in builds.iter().enumerate() {
        let sys = &b.pb;
        let period = sys
            .member_orbits
            .iter()
            .map(|o| o.period_s)
            .filter(|p| p.is_finite())
            .fold(0.0, f64::max);
        let samples: Vec<Sample> = (0..SAMPLES)
            .map(|k| {
                let t = t_start + period * k as f64 / SAMPLES as f64;
                let state = region.subsystem_state_at(slot, t)?;
                let rho = state.bodies.iter().map(|b| b.position_m).collect();
                let drho = state.bodies.iter().map(|b| b.velocity_m_per_s).collect();
                Ok::<_, String>((t, rho, drho))
            })
            .collect::<Result<_, _>>()?;
        let moments = quadrupole_moments(
            sys,
            sys.pole.direction_at(samples[0].0),
            &samples[0].1,
            &samples[0].2,
        );
        let mu_s: f64 = sys.member_gm_m3_per_s2.iter().sum();
        for factor in [1.0, 2.0] {
            let d = factor * sys.r_pb_m;
            let (mut worst_q, mut worst_b) = (0.0_f64, 0.0_f64);
            for dir in directions() {
                let x = [d * dir[0], d * dir[1], d * dir[2]];
                let mut mean = [0.0_f64; 3];
                for (t, rho, _) in &samples {
                    let pole = sys.pole.direction_at(*t);
                    let mut a = zonal_acceleration(
                        [x[0] - rho[0][0], x[1] - rho[0][1], x[2] - rho[0][2]],
                        pole,
                        sys.mu_planet_alone_m3_per_s2,
                        sys.r_ref_m,
                        sys.j2,
                        sys.j4,
                    );
                    for (m, r) in rho.iter().enumerate() {
                        let dx = [r[0] - x[0], r[1] - x[1], r[2] - x[2]];
                        let n = norm(dx);
                        let f = sys.member_gm_m3_per_s2[m] / (n * n * n);
                        for c in 0..3 {
                            a[c] += f * dx[c];
                        }
                    }
                    for c in 0..3 {
                        mean[c] += a[c] / SAMPLES as f64;
                    }
                }
                let r3 = d * d * d;
                let a_b: [f64; 3] = std::array::from_fn(|c| -mu_s * x[c] / r3);
                let dq = quadrupole_acceleration_delta(&moments, x);
                let diff = |a: [f64; 3]| norm(std::array::from_fn(|c| a[c] - mean[c]));
                worst_b = worst_b.max(diff(a_b));
                worst_q = worst_q.max(diff(std::array::from_fn(|c| a_b[c] + dq[c])));
            }
            ratio_q = ratio_q.max(worst_q / A_LIM);
            ratio_b = ratio_b.max(worst_b / A_LIM);
            let _ = writeln!(
                s,
                "| {} | {} `R_PB` | {:.2} | {worst_q:.2e} | {worst_b:.2e} | {:.3} | {:.3} |",
                b.source.name,
                factor,
                period / 86_400.0,
                worst_q / A_LIM,
                worst_b / A_LIM
            );
        }
    }
    Ok((s, ratio_q, ratio_b))
}

#[cfg(test)]
mod tests {
    use super::super::data::{default_data_root, load_horizons, load_scene};
    use super::super::systems::build_all;
    use super::*;

    /// TOL-72 : le barycentre seul reste sous `a_lim` à `R_PB` et au-delà ; la piste (b) retombe très en dessous.
    #[test]
    fn the_far_field_error_is_under_a_lim_and_the_quadrupole_track_is_far_below() {
        let scene = load_scene(&default_data_root()).unwrap();
        let builds = build_all(&load_horizons().unwrap()).unwrap();
        let (table, ratio_q, ratio_b) = farcheck_report(&scene, &builds).unwrap();
        assert!(
            ratio_b <= 1.0,
            "barycentre seul : {ratio_b}
{table}"
        );
        assert!(
            ratio_q <= 0.1 * ratio_b,
            "piste (b) : {ratio_q}
{table}"
        );
    }
}
