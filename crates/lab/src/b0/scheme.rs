//! B0-1 (pas par an) et B0-3 (écart sous-systèmes contre intégration d'un bloc, TOL-66), avec l'écart des lunes à
//! Horizons (valeurs d'oracle de `lunes-et-aplatissement.md` § 9, `TOL-63`).
//!
//! Même physique et même état initial pour les deux schémas : les forces supplémentaires (zonal J2/J4 avec `Delta J_n`,
//! figure des Galiléennes, 1PN de la planète) sont celles de `SystemModel` dans les deux cas, la marée solaire et
//! planétaire étant exacte dans le bloc et lue sur le global dans les sous-systèmes.

use std::fmt::Write as _;

use pandora_sim::constants::JULIAN_YEAR_S;
use pandora_sim::integrator::{Integrator, step_natural};
use pandora_sim::subsystem::{BlockIntegrator, BlockSystem};
use pandora_sim::{BodyState, ForceKernel, ForceModel, Ias15, Ias15Config, State};

use super::data::{Horizons, Scene, T0_TDB_S};
use super::region::{Region, RegionOptions};
use super::systems::SystemBuild;

fn sim(e: pandora_sim::SimError) -> String {
    e.to_string()
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

fn forces() -> ForceModel {
    ForceModel {
        kernel: ForceKernel::Pairwise,
        solar_1pn: true,
    }
}

/// État initial du bloc : les barycentres de systèmes remplacés par la planète (même indice), les lunes ajoutées en fin
/// d'état dans l'ordre `(système, membre)`, états absolus `r_B + rho_k` (ADR-0029 § 4).
pub fn block_initial_state(scene: &Scene, builds: &[SystemBuild]) -> (State, Vec<BlockSystem>) {
    let overrides: Vec<(usize, f64)> = builds
        .iter()
        .map(|b| (b.source.global_index, b.mu_system_m3_per_s2))
        .collect();
    let mut state = scene.state(&overrides);
    let mut systems = Vec::new();
    for b in builds {
        let bary = b.source.global_index;
        let (r_b, v_b) = (
            scene.bodies[bary].position_m,
            scene.bodies[bary].velocity_m_per_s,
        );
        let mut members = vec![bary];
        for m in 0..b.init.gm_m3_per_s2.len() {
            let body = BodyState {
                position_m: std::array::from_fn(|c| r_b[c] + b.init.rho_m[m][c]),
                velocity_m_per_s: std::array::from_fn(|c| v_b[c] + b.init.drho_m_per_s[m][c]),
                gm_m3_per_s2: b.init.gm_m3_per_s2[m],
                radius_m: 0.0,
            };
            if m == 0 {
                state.bodies[bary] = BodyState {
                    radius_m: state.bodies[bary].radius_m,
                    ..body
                };
            } else {
                members.push(state.bodies.len());
                state.bodies.push(body);
            }
        }
        systems.push(BlockSystem {
            model: b.model.clone(),
            members,
        });
    }
    (state, systems)
}

/// Pas par an (B0-1) : global d'E1.1, global d'E1.2, chaque sous-système, bloc.
#[derive(Debug, Clone)]
pub struct StepCounts {
    pub years: f64,
    pub global_e11: u64,
    pub global_e12: u64,
    /// Par système : nom, pas, période képlérienne du membre le plus rapide (jours).
    pub systems: Vec<(String, u64, f64)>,
    pub block: u64,
    pub block_bodies: usize,
}

fn count_ring_steps(ring: &pandora_sim::testmass::ring::PolynomialRing, t_end: f64) -> u64 {
    (0..ring.len())
        .filter(|&k| ring.entry(k).is_some_and(|e| e.poly.t0_tdb_s < t_end))
        .count() as u64
}

/// Période képlérienne (jours) du membre le plus rapide, depuis les états initiaux planétocentriques.
fn fastest_period_days(b: &SystemBuild) -> f64 {
    let mut best = f64::INFINITY;
    for m in 1..b.init.gm_m3_per_s2.len() {
        let r = [0, 1, 2].map(|c| b.init.rho_m[m][c] - b.init.rho_m[0][c]);
        let v = [0, 1, 2].map(|c| b.init.drho_m_per_s[m][c] - b.init.drho_m_per_s[0][c]);
        let mu = b.init.gm_m3_per_s2[0] + b.init.gm_m3_per_s2[m];
        let rn = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt();
        let v2 = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
        let a = 1.0 / (2.0 / rn - v2 / mu);
        best = best.min(std::f64::consts::TAU * (a * a * a / mu).sqrt() / 86_400.0);
    }
    best
}

/// B0-1 : nombre de pas acceptés dont le début précède `T0 + years` (années juliennes).
///
/// # Errors
/// Échec d'un intégrateur.
pub fn count_steps(
    scene: &Scene,
    builds: &[SystemBuild],
    years: f64,
) -> Result<StepCounts, String> {
    let t_end = T0_TDB_S + years * JULIAN_YEAR_S;
    // Global d'E1.1 : GM de DE440, pas de sous-systèmes.
    let mut e11 = Ias15::new(Ias15Config::default()).map_err(sim)?;
    e11.reset(&scene.state(&[]), forces()).map_err(sim)?;
    while e11.time_tdb_s() < t_end {
        step_natural(&mut e11).map_err(sim)?;
    }
    // E1.2 : global (GM = mu_S) et sous-systèmes, anneaux gardés.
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
    region.advance_to(t_end)?;
    let set = region.subsystems().ok_or("sous-systèmes absents")?;
    let systems = set
        .systems()
        .iter()
        .zip(builds)
        .map(|(s, b)| {
            (
                b.source.name.to_owned(),
                count_ring_steps(s.ring(), t_end),
                fastest_period_days(b),
            )
        })
        .collect();
    let global_e12 = count_ring_steps(region.propagator().ring(), t_end);
    // Bloc : toutes les lunes dans l'intégrateur.
    let (state, block_systems) = block_initial_state(scene, builds);
    let mut block = BlockIntegrator::new(
        &state,
        forces(),
        block_systems,
        pandora_sim::constants::DEFAULT_EPS,
    )
    .map_err(sim)?;
    block.advance_past(t_end).map_err(sim)?;
    Ok(StepCounts {
        years,
        global_e11: e11.accepted_step_count(),
        global_e12,
        systems,
        block: block.accepted_step_count(),
        block_bodies: state.bodies.len(),
    })
}

/// Oracle de l'astrophysicist, pas par an (ADR-0029, `lunes-et-aplatissement.md` § 3.2).
pub const ORACLE_STEPS: [(&str, u64); 5] = [
    ("Jupiter", 7411),
    ("Saturne", 825),
    ("Uranus", 9275),
    ("Neptune", 2491),
    ("Pluton", 2058),
];
/// Oracle : global d'E1.1 et bloc (Io).
pub const ORACLE_GLOBAL_STEPS: u64 = 290;
pub const ORACLE_BLOCK_STEPS: u64 = 9271;

/// Une ligne du tableau d'écarts (km).
#[derive(Debug, Clone)]
pub struct GapRow {
    pub kind: &'static str,
    pub name: String,
    pub system: String,
    pub gap_1y_km: f64,
    pub gap_10y_km: f64,
}

/// Écart d'une lune à Horizons, planétocentrique (km).
#[derive(Debug, Clone)]
pub struct HorizonsRow {
    pub moon: String,
    pub system: String,
    pub gap_1y_km: f64,
    pub gap_10y_km: f64,
}

/// Résultat de B0-3 et de la comparaison à Horizons.
#[derive(Debug, Clone)]
pub struct SchemeReport {
    pub gaps: Vec<GapRow>,
    pub horizons: Vec<HorizonsRow>,
}

/// Positions du schéma sous-systèmes à `t` : global (14 corps, barycentres) et membres absolus par système.
struct SubSchemeAt {
    global: Vec<[f64; 3]>,
    /// Par système : `rho` (barycentriques) des membres, planète effective en tête.
    rho: Vec<Vec<[f64; 3]>>,
}

fn read_sub_scheme(region: &Region, builds: &[SystemBuild], t: f64) -> Result<SubSchemeAt, String> {
    let global = region
        .global_state_at(t)?
        .bodies
        .iter()
        .map(|b| b.position_m)
        .collect();
    let rho = (0..builds.len())
        .map(|slot| {
            region
                .subsystem_state_at(slot, t)
                .map(|s| s.bodies.iter().map(|b| b.position_m).collect())
        })
        .collect::<Result<_, _>>()?;
    Ok(SubSchemeAt { global, rho })
}

/// B0-3 : écart des deux schémas à `+ 1 an` et `+ 10 ans` (années juliennes), plus l'écart des lunes à Horizons.
///
/// # Errors
/// Échec d'un intégrateur, instant non couvert.
pub fn compare_schemes(
    scene: &Scene,
    builds: &[SystemBuild],
    horizons: &Horizons,
) -> Result<SchemeReport, String> {
    let instants = [1.0, 10.0].map(|y| T0_TDB_S + y * JULIAN_YEAR_S);
    let mut region = Region::new(
        scene,
        builds,
        &(Vec::new(), Vec::new()),
        RegionOptions {
            subsystems: true,
            threads: 1,
            prune: true,
        },
    )?;
    let (state, block_systems) = block_initial_state(scene, builds);
    let mut block = BlockIntegrator::new(
        &state,
        forces(),
        block_systems.clone(),
        pandora_sim::constants::DEFAULT_EPS,
    )
    .map_err(sim)?;
    let mut per_instant = Vec::new();
    for t in instants {
        region.advance_to(t)?;
        block.advance_past(t).map_err(sim)?;
        let sub = read_sub_scheme(&region, builds, t)?;
        let (block_pos, _) = block.state_at(t).map_err(sim)?;
        per_instant.push((sub, block_pos));
    }
    let km = |m: f64| m / 1.0e3;
    let mut gaps = Vec::new();
    let mut horizons_rows = Vec::new();
    for (k, b) in builds.iter().enumerate() {
        let members = &block_systems[k].members;
        let name = b.source.name.to_owned();
        let mu = &b.init.gm_m3_per_s2;
        let mu_s: f64 = mu.iter().sum();
        let (mut g_bary, mut g_planet, mut g_moons) = ([0.0; 2], [0.0; 2], Vec::new());
        for (i, (sub, block_pos)) in per_instant.iter().enumerate() {
            let r_b = sub.global[b.source.global_index];
            let mut centre = [0.0; 3];
            for (m, &idx) in members.iter().enumerate() {
                for c in 0..3 {
                    centre[c] += mu[m] * block_pos[idx][c] / mu_s;
                }
            }
            g_bary[i] = km(dist(r_b, centre));
            let planet_block = block_pos[members[0]];
            let planet_sub = sub.rho[k][0];
            g_planet[i] = 0.0;
            for (m, &idx) in members.iter().enumerate().skip(1) {
                let block_rel = [0, 1, 2].map(|c| block_pos[idx][c] - planet_block[c]);
                let sub_rel = [0, 1, 2].map(|c| sub.rho[k][m][c] - planet_sub[c]);
                if g_moons.len() < m {
                    g_moons.push([0.0; 2]);
                }
                g_moons[m - 1][i] = km(dist(block_rel, sub_rel));
            }
        }
        gaps.push(GapRow {
            kind: "barycentre",
            name: name.clone(),
            system: name.clone(),
            gap_1y_km: g_bary[0],
            gap_10y_km: g_bary[1],
        });
        for (m, g) in g_moons.iter().enumerate() {
            gaps.push(GapRow {
                kind: "lune planétocentrique",
                name: format!("{}", b.source.members[m].0),
                system: name.clone(),
                gap_1y_km: g[0],
                gap_10y_km: g[1],
            });
        }
        // Écart à Horizons : (rho_m - rho_P')_sim contre (w_m - w_P) (planète au centre), à +1 et +10 ans.
        let group = &horizons.members[&b.source.barycentre];
        for (m, (naif, _)) in b.source.members.iter().enumerate() {
            let mut row = HorizonsRow {
                moon: naif.to_string(),
                system: name.clone(),
                gap_1y_km: 0.0,
                gap_10y_km: 0.0,
            };
            for (i, (sub, _)) in per_instant.iter().enumerate() {
                let w_m = group[naif].states[i + 1];
                let w_p = group[&b.source.planet].states[i + 1];
                let want = [0, 1, 2].map(|c| w_m[c] - w_p[c]);
                let got = [0, 1, 2].map(|c| sub.rho[k][m + 1][c] - sub.rho[k][0][c]);
                let gap = km(dist(want, got));
                if i == 0 {
                    row.gap_1y_km = gap;
                } else {
                    row.gap_10y_km = gap;
                }
            }
            horizons_rows.push(row);
        }
        let _ = g_planet;
    }
    // Autres corps massifs du global (c) : le Soleil, les planètes intérieures, Mars, les astéroïdes.
    for (j, body) in scene.bodies.iter().enumerate() {
        if builds.iter().any(|b| b.source.global_index == j) {
            continue;
        }
        let mut row = GapRow {
            kind: "autre corps massif",
            name: body.name.clone(),
            system: String::from("global"),
            gap_1y_km: 0.0,
            gap_10y_km: 0.0,
        };
        for (i, (sub, block_pos)) in per_instant.iter().enumerate() {
            let gap = km(dist(sub.global[j], block_pos[j]));
            if i == 0 {
                row.gap_1y_km = gap;
            } else {
                row.gap_10y_km = gap;
            }
        }
        gaps.push(row);
    }
    Ok(SchemeReport {
        gaps,
        horizons: horizons_rows,
    })
}

/// Seuils de `TOL-66` (km, à + 1 an et + 10 ans) par catégorie (tolerances.md).
pub fn tol_66(kind: &str, barycentre: bool) -> (f64, f64) {
    match (kind, barycentre) {
        ("barycentre", _) => (0.2, 10.0),
        ("lune planétocentrique", _) => (1.0, 10.0),
        _ => (0.05, 2.0),
    }
}

/// Oracle de l'astrophysicist pour l'écart à Horizons (km, + 1 an et + 10 ans), § 9 : lunes de D99.
pub fn oracle_horizons(naif: u32) -> Option<(f64, f64)> {
    Some(match naif {
        501 => (6.7, 9.4),
        502 => (2.4, 18.9),
        503 => (1.8, 14.1),
        504 => (9.3, 93.9),
        606 => (161.0, 1558.0),
        801 => (6.8, 71.4),
        901 => (2.3, 22.7),
        705 => (13.8, 129.0),
        701 => (7.8, 69.0),
        702 => (6.3, 62.0),
        703 => (8.6, 85.0),
        704 => (0.4, 4.7),
        _ => return None,
    })
}

/// Seuils d'alerte de `TOL-63` (km, + 1 an et + 10 ans).
pub fn tol_63(naif: u32) -> Option<(f64, f64)> {
    Some(match naif {
        501 => (20.0, 30.0),
        502 => (10.0, 60.0),
        503 => (6.0, 45.0),
        504 => (30.0, 300.0),
        606 => (500.0, 5000.0),
        801 => (25.0, 220.0),
        901 => (7.0, 70.0),
        705 => (40.0, 400.0),
        701 => (25.0, 210.0),
        702 => (20.0, 190.0),
        703 => (26.0, 260.0),
        704 => (2.0, 15.0),
        _ => return None,
    })
}

impl StepCounts {
    /// Tableau Markdown de B0-1.
    pub fn markdown(&self) -> String {
        let mut s = String::new();
        let _ = writeln!(
            s,
            "| Élément | Pas par an (mesure) | Oracle | Écart | Période du membre le plus rapide (j) | Pas par période (mesure / oracle) |"
        );
        let _ = writeln!(s, "|---|---|---|---|---|---|");
        let per_year = |n: u64| n as f64 / self.years;
        let pct = |m: f64, o: u64| format!("{:+.1} %", 100.0 * (m / o as f64 - 1.0));
        let _ = writeln!(
            s,
            "| Global d'E1.1 (14 corps) | {:.0} | {} | {} | - | - |",
            per_year(self.global_e11),
            ORACLE_GLOBAL_STEPS,
            pct(per_year(self.global_e11), ORACLE_GLOBAL_STEPS)
        );
        let _ = writeln!(
            s,
            "| Global d'E1.2 (barycentres, GM = mu_S) | {:.0} | {} | {} | - | - |",
            per_year(self.global_e12),
            ORACLE_GLOBAL_STEPS,
            pct(per_year(self.global_e12), ORACLE_GLOBAL_STEPS)
        );
        for (name, n, period) in &self.systems {
            let oracle = ORACLE_STEPS
                .iter()
                .find(|(o, _)| o == name)
                .map_or(0, |(_, v)| *v);
            let orbits = self.years * 365.25 / period;
            let _ = writeln!(
                s,
                "| Sous-système {name} | {:.0} | {oracle} | {} | {period:.3} | {:.1} / {:.1} |",
                per_year(*n),
                pct(per_year(*n), oracle),
                *n as f64 / orbits,
                oracle as f64 * self.years / orbits
            );
        }
        let _ = writeln!(
            s,
            "| Bloc ({} corps ; oracle de 9 271 avec Miranda, D118) | {:.0} | {} | {} | - | - |",
            self.block_bodies,
            per_year(self.block),
            ORACLE_BLOCK_STEPS,
            pct(per_year(self.block), ORACLE_BLOCK_STEPS)
        );
        s
    }
}

impl SchemeReport {
    /// Tableaux Markdown de B0-3 (écart schéma, TOL-66) puis de l'écart à Horizons (TOL-63).
    pub fn markdown(&self) -> String {
        let mut s = String::new();
        let _ = writeln!(
            s,
            "| Catégorie | Corps | Système | + 1 an (km) | + 10 ans (km) | TOL-66 (km) | Verdict |"
        );
        let _ = writeln!(s, "|---|---|---|---|---|---|---|");
        for r in &self.gaps {
            let (t1, t10) = tol_66(r.kind, r.kind == "barycentre");
            let ok = r.gap_1y_km <= t1 && r.gap_10y_km <= t10;
            let _ = writeln!(
                s,
                "| {} | {} | {} | {:.4} | {:.4} | {t1} / {t10} | {} |",
                r.kind,
                r.name,
                r.system,
                r.gap_1y_km,
                r.gap_10y_km,
                if ok { "PASS" } else { "FAIL" }
            );
        }
        let _ = writeln!(
            s,
            "\nÉcart planétocentrique à Horizons (`500@b`), et oracle de l'astrophysicist :\n"
        );
        let _ = writeln!(
            s,
            "| Lune (NAIF) | Système | + 1 an (km) | + 10 ans (km) | Oracle 1 / 10 ans (km) | TOL-63 alerte 1 / 10 ans (km) | Verdict alerte |"
        );
        let _ = writeln!(s, "|---|---|---|---|---|---|---|");
        for r in &self.horizons {
            let naif: u32 = r.moon.parse().unwrap_or(0);
            let oracle =
                oracle_horizons(naif).map_or("-".to_owned(), |(a, b)| format!("{a} / {b}"));
            let (tol, verdict) = tol_63(naif).map_or(("-".to_owned(), "-"), |(a, b)| {
                (
                    format!("{a} / {b}"),
                    if r.gap_1y_km <= a && r.gap_10y_km <= b {
                        "PASS"
                    } else {
                        "dépassé"
                    },
                )
            });
            let _ = writeln!(
                s,
                "| {} | {} | {:.2} | {:.2} | {oracle} | {tol} | {verdict} |",
                r.moon, r.system, r.gap_1y_km, r.gap_10y_km
            );
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::super::data::{default_data_root, load_horizons, load_scene};
    use super::super::systems::build_all;
    use super::*;

    #[test]
    fn block_initial_state_has_twenty_six_bodies_and_the_same_gm_sum_as_the_global() {
        let scene = load_scene(&default_data_root()).unwrap();
        let builds = build_all(&load_horizons().unwrap()).unwrap();
        let (state, systems) = block_initial_state(&scene, &builds);
        assert_eq!(state.bodies.len(), 14 + 12);
        assert_eq!(systems.len(), 5);
        let overrides: Vec<(usize, f64)> = builds
            .iter()
            .map(|b| (b.source.global_index, b.mu_system_m3_per_s2))
            .collect();
        let global = scene.state(&overrides);
        let sum = |s: &State| s.bodies.iter().map(|b| b.gm_m3_per_s2).sum::<f64>();
        // Même somme à l'arrondi de l'ordre de sommation près (le bloc scinde chaque GM de barycentre).
        assert!((sum(&state) / sum(&global) - 1.0).abs() < 1e-14);
        // Planètes aux indices des barycentres, lunes ajoutées dans l'ordre (système, membre).
        assert_eq!(systems[0].members, [6, 14, 15, 16, 17]);
        assert_eq!(systems[1].members, [7, 18]);
        assert_eq!(systems[2].members, [8, 19, 20, 21, 22, 23]);
    }

    #[test]
    fn an_oracle_and_a_tolerance_exist_for_each_of_the_twelve_moons() {
        for naif in [501, 502, 503, 504, 606, 801, 901, 705, 701, 702, 703, 704] {
            assert!(
                oracle_horizons(naif).is_some() && tol_63(naif).is_some(),
                "{naif}"
            );
        }
    }
}
