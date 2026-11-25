//! Mesures de coût du banc B0 : débit physique (B0-2), coût des masses-tests avec la règle P-B (B0-5), débit après
//! dissolution (B0-6). Le temps est lu avec `Instant` autour des phases de [`Region`] ; les nombres de pas et
//! d'évaluations de force, eux, sont déterministes.

use std::fmt::Write as _;
use std::time::Instant;

use pandora_sim::constants::JULIAN_YEAR_S;

use super::data::{Scene, T0_TDB_S};
use super::population::{Population, generate};
use super::region::{PhaseTimes, Region, RegionOptions};
use super::report::median;
use super::systems::SystemBuild;

/// Une configuration de mesure de débit.
#[derive(Debug, Clone, Copy)]
pub struct PerfConfig {
    pub subsystems: bool,
    pub threads: usize,
    pub test_masses: usize,
    pub population: Population,
    /// Chauffe (années) avant la fenêtre mesurée.
    pub warm_years: f64,
    /// Fenêtre mesurée (années).
    pub years: f64,
}

/// Résultat d'une fenêtre de mesure.
#[derive(Debug, Clone, Copy)]
pub struct PerfResult {
    pub years: f64,
    pub wall_s: f64,
    pub phases: PhaseTimes,
    pub global_steps: u64,
    pub subsystem_steps: u64,
    pub test_mass_substeps: u64,
    pub test_mass_force_evals: u64,
}

impl PerfResult {
    /// Années simulées par seconde murale.
    pub fn years_per_s(&self) -> f64 {
        self.years / self.wall_s
    }
}

fn diff(a: PhaseTimes, b: PhaseTimes) -> PhaseTimes {
    PhaseTimes {
        global_s: b.global_s - a.global_s,
        subsystems_s: b.subsystems_s - a.subsystems_s,
        test_masses_s: b.test_masses_s - a.test_masses_s,
        other_s: b.other_s - a.other_s,
        member_copy_s: b.member_copy_s - a.member_copy_s,
    }
}

fn subsystem_steps(region: &Region) -> u64 {
    region.subsystems().map_or(0, |s| {
        s.systems()
            .iter()
            .map(pandora_sim::subsystem::SubsystemIntegrator::accepted_step_count)
            .sum::<u64>()
    })
}

/// Avance `region` de `years` à partir de son état courant et mesure la fenêtre.
///
/// # Errors
/// Échec d'intégration.
pub fn window(region: &mut Region, years: f64) -> Result<PerfResult, String> {
    let t_start = region.time_tdb_s();
    let before = (
        region.times,
        region.global_steps(),
        subsystem_steps(region),
        region.propagator().stats(),
    );
    let started = Instant::now();
    region.advance_to(t_start + years * JULIAN_YEAR_S)?;
    let wall_s = started.elapsed().as_secs_f64();
    let stats = region.propagator().stats();
    Ok(PerfResult {
        years,
        wall_s,
        phases: diff(before.0, region.times),
        global_steps: region.global_steps() - before.1,
        subsystem_steps: subsystem_steps(region) - before.2,
        test_mass_substeps: stats.steps - before.3.steps,
        test_mass_force_evals: stats.force_evals - before.3.force_evals,
    })
}

/// Région à T0 selon `cfg`, chauffée.
///
/// # Errors
/// Échec de construction ou d'intégration.
pub fn warmed_region(
    scene: &Scene,
    builds: &[SystemBuild],
    cfg: &PerfConfig,
) -> Result<Region, String> {
    let tm = generate(&scene.bodies[0], cfg.test_masses, cfg.population);
    let mut region = Region::new(
        scene,
        builds,
        &tm,
        RegionOptions {
            subsystems: cfg.subsystems,
            threads: cfg.threads,
            prune: true,
        },
    )?;
    region.advance_to(T0_TDB_S + cfg.warm_years * JULIAN_YEAR_S)?;
    Ok(region)
}

/// Une mesure : région neuve, chauffe, fenêtre.
///
/// # Errors
/// Échec d'intégration.
pub fn measure(
    scene: &Scene,
    builds: &[SystemBuild],
    cfg: &PerfConfig,
) -> Result<PerfResult, String> {
    let mut region = warmed_region(scene, builds, cfg)?;
    window(&mut region, cfg.years)
}

/// `repeats` mesures de la même configuration.
///
/// # Errors
/// Échec d'une mesure.
pub fn measure_repeated(
    scene: &Scene,
    builds: &[SystemBuild],
    cfg: &PerfConfig,
    repeats: usize,
) -> Result<Vec<PerfResult>, String> {
    (0..repeats).map(|_| measure(scene, builds, cfg)).collect()
}

fn min_of(v: &[PerfResult], f: impl Fn(&PerfResult) -> f64) -> f64 {
    v.iter().map(f).fold(f64::INFINITY, f64::min)
}

fn med_of(v: &[PerfResult], f: impl Fn(&PerfResult) -> f64) -> f64 {
    median(&v.iter().map(f).collect::<Vec<_>>())
}

/// B0-2 : débit physique, scène E1 + 12 lunes + `n` masses-tests, à 1 fil et à `threads` fils, avec la référence E1.1.
///
/// # Errors
/// Échec d'une mesure.
pub fn throughput_report(
    scene: &Scene,
    builds: &[SystemBuild],
    test_masses: usize,
    threads: &[usize],
    repeats: usize,
    years: f64,
) -> Result<(String, Vec<(usize, f64)>), String> {
    let mut s = String::new();
    let _ = writeln!(
        s,
        "| Configuration | Fils | Débit médian (an/s) | Débit minimal (an/s) | Débit maximal (an/s) | Global (s/an) | Sous-systèmes (s/an) | Masses-tests (s/an) | Autre (s/an) | Verdict (ENF-05 >= 1 an/s, médiane) |"
    );
    let _ = writeln!(s, "|---|---|---|---|---|---|---|---|---|---|");
    let mut medians = Vec::new();
    for &t in threads {
        for (label, subsystems) in [
            ("E1.1 (référence, sans lunes)", false),
            ("E1.2 (12 lunes, P-B)", true),
        ] {
            let cfg = PerfConfig {
                subsystems,
                threads: t,
                test_masses,
                population: Population::E11,
                warm_years: 0.1,
                years,
            };
            let runs = measure_repeated(scene, builds, &cfg, repeats)?;
            let med = med_of(&runs, PerfResult::years_per_s);
            let per_year = |f: fn(&PhaseTimes) -> f64| med_of(&runs, |r| f(&r.phases) / r.years);
            let verdict = if subsystems {
                if med >= 1.0 { "PASS" } else { "FAIL" }
            } else {
                "(référence)"
            };
            let _ = writeln!(
                s,
                "| {label} | {t} | {med:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {verdict} |",
                min_of(&runs, PerfResult::years_per_s),
                runs.iter().map(PerfResult::years_per_s).fold(0.0, f64::max),
                per_year(|p| p.global_s),
                per_year(|p| p.subsystems_s),
                per_year(|p| p.test_masses_s),
                per_year(|p| p.other_s),
            );
            if subsystems {
                medians.push((t, med));
            }
        }
    }
    Ok((s, medians))
}

/// Ligne du coût des masses-tests : population, fils, rapport des temps, rapport des évaluations de force.
pub type CostRow = (String, usize, f64, f64);

/// Plafond de la fenêtre mesurée de B0-5 (années) : borne la durée d'une mesure si le dénominateur est quasi nul.
const MAX_WINDOW_YEARS: f64 = 64.0;

/// Fenêtre (années entières, de 1 à [`MAX_WINDOW_YEARS`]) pour que la phase des masses-tests d'E1.1, de coût
/// `per_year_s` s/an, dure au moins `target_s` s : un dénominateur de ~0,1 s se mesure à quelques % près seulement.
fn years_for_target(target_s: f64, per_year_s: f64) -> f64 {
    if per_year_s.is_nan() || per_year_s <= 0.0 {
        return MAX_WINDOW_YEARS;
    }
    (target_s / per_year_s).ceil().clamp(1.0, MAX_WINDOW_YEARS)
}

/// Rapports E1.2 / E1.1 d'une population à un nombre de fils : le rapport des minima (verdict de D111), et la médiane
/// et l'étendue des rapports par répétition appariée (E1.1 et E1.2 mesurés l'un après l'autre dans la même ronde).
#[derive(Debug, Clone, Copy, PartialEq)]
struct PairedRatios {
    of_minima: f64,
    paired_median: f64,
    paired_min: f64,
    paired_max: f64,
}

impl PairedRatios {
    /// `e11[k]` et `e12[k]` : coûts (s/an) de la ronde `k`.
    fn of(e11: &[f64], e12: &[f64]) -> Self {
        let min = |v: &[f64]| v.iter().copied().fold(f64::INFINITY, f64::min);
        let paired: Vec<f64> = e12.iter().zip(e11).map(|(b, a)| b / a).collect();
        Self {
            of_minima: min(e12) / min(e11),
            paired_median: median(&paired),
            paired_min: min(&paired),
            paired_max: paired.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        }
    }
}

/// B0-5 : coût des masses-tests (phase « masses-tests » seule) avec P-B contre E1.1, même population.
///
/// La fenêtre de chaque mesure est calibrée (un pilote E1.1 jetable) pour que la phase des masses-tests d'E1.1 dure au
/// moins `target_s` s ; les rapports sont par an simulé. Les rondes alternent E1.1 puis E1.2, et E1.2 puis E1.1 (la
/// dérive thermique ou de charge touche les deux côtés pareil). Verdict : rapport des minima ; la médiane et l'étendue
/// des rapports appariés disent si le verdict est dans le bruit.
///
/// # Errors
/// Échec d'une mesure.
pub fn test_mass_cost_report(
    scene: &Scene,
    builds: &[SystemBuild],
    test_masses: usize,
    threads: &[usize],
    repeats: usize,
    target_s: f64,
) -> Result<(String, Vec<CostRow>), String> {
    let mut s = String::new();
    let _ = writeln!(
        s,
        "| Population | Fils | Années par mesure | Masses-tests E1.1 (s/an, minimum) | Masses-tests E1.2 P-B (s/an, minimum) | Rapport des minima (verdict) | Rapport médian (appariés) | Dispersion des rapports appariés (min-max) | Rapport des sous-pas | Rapport des évaluations de force | Seuil D111 | Verdict |"
    );
    let _ = writeln!(s, "|---|---|---|---|---|---|---|---|---|---|---|---|");
    let mut rows = Vec::new();
    for population in [Population::E11, Population::Stress] {
        for &t in threads {
            let cfg = |subsystems, years| PerfConfig {
                subsystems,
                threads: t,
                test_masses,
                population,
                warm_years: 0.1,
                years,
            };
            // Pilote jetable : coût d'E1.1 par an, d'où la fenêtre.
            let pilot = measure(scene, builds, &cfg(false, 1.0))?;
            let years = years_for_target(target_s, pilot.phases.test_mass_cost_s() / pilot.years);
            let mut runs = [Vec::new(), Vec::new()];
            for round in 0..repeats {
                // Ordre alterné d'une ronde à l'autre : E1.1 puis E1.2, puis E1.2 puis E1.1.
                let order = if round % 2 == 0 {
                    [false, true]
                } else {
                    [true, false]
                };
                for subsystems in order {
                    runs[usize::from(subsystems)].push(measure(
                        scene,
                        builds,
                        &cfg(subsystems, years),
                    )?);
                }
            }
            // Phase des masses-tests = propagation + copie des membres vers leurs anneaux annexes (elle n'existe que par
            // elles ; côté E1.1 elle est nulle).
            let per_year = |v: &[PerfResult]| -> Vec<f64> {
                v.iter()
                    .map(|r| r.phases.test_mass_cost_s() / r.years)
                    .collect()
            };
            let (c11, c12) = (per_year(&runs[0]), per_year(&runs[1]));
            let ratios = PairedRatios::of(&c11, &c12);
            let min = |v: &[f64]| v.iter().copied().fold(f64::INFINITY, f64::min);
            let steps = runs[1][0].test_mass_substeps as f64 / runs[0][0].test_mass_substeps as f64;
            let evals =
                runs[1][0].test_mass_force_evals as f64 / runs[0][0].test_mass_force_evals as f64;
            let name = match population {
                Population::E11 => "jeu d'E1.1 (même jeu, D111)",
                Population::Stress => "contrainte (moitié autour de Jupiter)",
            };
            // Le seuil D111 s'applique au jeu d'E1.1 ; la population de contrainte est une borne haute présentée.
            let ok = ratios.of_minima <= 1.2;
            let verdict = match population {
                Population::E11 if ok => "PASS",
                Population::E11 => "FAIL",
                Population::Stress if ok => "PASS (borne haute)",
                Population::Stress => "au-dessus (borne haute, hors jeu d'E1.1)",
            };
            let _ = writeln!(
                s,
                "| {name} | {t} | {years} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} - {:.3} | {steps:.4} | {evals:.4} | <= 1,2 | {verdict} |",
                min(&c11),
                min(&c12),
                ratios.of_minima,
                ratios.paired_median,
                ratios.paired_min,
                ratios.paired_max,
            );
            rows.push((name.to_owned(), t, ratios.of_minima, evals));
        }
    }
    Ok((s, rows))
}

/// B0-6 : débit avant et après la dissolution de Jupiter, saut d'état (TOL-69).
///
/// # Errors
/// Échec d'intégration.
pub fn dissolution_report(
    scene: &Scene,
    builds: &[SystemBuild],
    test_masses: usize,
    threads: usize,
    dissolve: &[usize],
    label: &str,
) -> Result<String, String> {
    let cfg = PerfConfig {
        subsystems: true,
        threads,
        test_masses,
        population: Population::E11,
        warm_years: 0.1,
        years: 0.4,
    };
    let mut region = warmed_region(scene, builds, &cfg)?;
    let before = window(&mut region, 0.4)?;
    // Instant de dissolution : fin du bloc validé (états exacts des masses-tests).
    let t_d = region.validated_time_tdb_s();
    let report = region.rebuild(t_d, |_| {}, dissolve)?;
    region.advance_to(t_d + 0.1 * JULIAN_YEAR_S)?;
    let after = window(&mut region, 1.0)?;
    let mut s = String::new();
    let _ = writeln!(
        s,
        "### Dissolution : {label} ({threads} fil(s), {test_masses} masses-tests)\n"
    );
    let _ = writeln!(s, "| Grandeur | Valeur |\n|---|---|");
    let _ = writeln!(
        s,
        "| Débit avant dissolution (an/s) | {:.3} |",
        before.years_per_s()
    );
    let _ = writeln!(
        s,
        "| Débit après dissolution (an/s) | {:.3} |",
        after.years_per_s()
    );
    let _ = writeln!(
        s,
        "| Pas du global par an, avant / après | {:.0} / {:.0} |",
        before.global_steps as f64 / before.years,
        after.global_steps as f64 / after.years
    );
    let _ = writeln!(
        s,
        "| Pas des sous-systèmes restants par an, avant / après | {:.0} / {:.0} |",
        before.subsystem_steps as f64 / before.years,
        after.subsystem_steps as f64 / after.years
    );
    let _ = writeln!(
        s,
        "| Sous-pas des masses-tests par an, avant / après | {:.0} / {:.0} |",
        before.test_mass_substeps as f64 / before.years,
        after.test_mass_substeps as f64 / after.years
    );
    let _ = writeln!(
        s,
        "| `dt_max` des masses-tests (D61 sur l'état global seul, D110) après | {} j |",
        report.dt_max_days
    );
    let _ = writeln!(s, "| Corps du global après | {} |", report.global_bodies);
    let _ = writeln!(
        s,
        "| Saut de position, de vitesse (écart de l'addition à la somme exacte) | {:.3e} m, {:.3e} m/s |",
        report.max_position_jump_m, report.max_velocity_jump_m_per_s
    );
    let _ = writeln!(
        s,
        "| Plus grand écart en ulp de la somme (TOL-69 : <= 0,5) | {:.3} |",
        report.max_jump_over_half_ulp
    );
    let _ = writeln!(
        s,
        "| `Sigma GM` : écart entre le GM du barycentre et la somme de ses membres (TOL-69 : 0) ; somme du global avant / après | {:e} ; {:e} / {:e} |",
        report.gm_system_mismatch_m3_per_s2, report.gm_sum_before, report.gm_sum_after
    );
    let jump_ok =
        report.max_jump_over_half_ulp <= 0.5 && report.gm_system_mismatch_m3_per_s2 == 0.0;
    let _ = writeln!(
        s,
        "| Verdict du saut (TOL-69) | {} |",
        if jump_ok { "PASS" } else { "FAIL" }
    );
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::super::data::{default_data_root, load_horizons, load_scene};
    use super::super::systems::build_all;
    use super::*;

    #[test]
    fn paired_ratio_statistics_give_min_of_minima_median_and_spread() {
        let e11 = [1.0, 2.0, 1.5];
        let e12 = [1.1, 2.6, 1.5];
        let r = PairedRatios::of(&e11, &e12);
        // Rapport des minima (règle du verdict) : 1,1 / 1,0.
        assert_eq!(r.of_minima, 1.1);
        // Rapports appariés : 1,1 ; 1,3 ; 1,0.
        assert_eq!((r.paired_min, r.paired_max), (1.0, 1.3));
        assert_eq!(r.paired_median, 1.1);
    }

    #[test]
    fn the_window_is_lengthened_until_the_denominator_lasts_the_target() {
        // 0,11 s/an, cible 1 s : 10 ans (arrondi au-dessus) ; jamais moins d'un an ni plus du plafond.
        assert_eq!(years_for_target(1.0, 0.11), 10.0);
        assert_eq!(years_for_target(1.0, 5.0), 1.0);
        assert_eq!(years_for_target(1.0, 1.0e-9), MAX_WINDOW_YEARS);
        assert_eq!(years_for_target(1.0, 0.0), MAX_WINDOW_YEARS);
    }

    fn fixtures() -> (Scene, Vec<SystemBuild>) {
        (
            load_scene(&default_data_root()).unwrap(),
            build_all(&load_horizons().unwrap()).unwrap(),
        )
    }

    /// La copie des membres vers les anneaux annexes n'existe qu'avec des masses-tests ET des sous-systèmes ; elle est
    /// imputée à la phase des masses-tests du rapport de coût (B0-5), sans sortir de « Autre » de B0-2.
    #[test]
    fn the_member_copy_belongs_to_the_test_mass_cost_only_when_test_masses_read_the_members() {
        let (scene, builds) = fixtures();
        let cfg = |subsystems, test_masses| PerfConfig {
            subsystems,
            threads: 1,
            test_masses,
            population: Population::E11,
            warm_years: 0.01,
            years: 0.3,
        };
        let with = measure(&scene, &builds, &cfg(true, 20)).unwrap().phases;
        assert!(with.member_copy_s > 0.0 && with.member_copy_s <= with.other_s);
        assert_eq!(
            with.test_mass_cost_s().to_bits(),
            (with.test_masses_s + with.member_copy_s).to_bits()
        );
        assert!(with.test_mass_cost_s() > with.test_masses_s);
        let alone = measure(&scene, &builds, &cfg(true, 0)).unwrap().phases;
        assert_eq!(alone.member_copy_s, 0.0);
        let e11 = measure(&scene, &builds, &cfg(false, 20)).unwrap().phases;
        assert_eq!(e11.member_copy_s, 0.0);
    }

    /// Avec sous-systèmes, la fenêtre compte des pas de sous-systèmes ; sans, aucun.
    #[test]
    fn a_window_counts_subsystem_steps_only_with_subsystems() {
        let (scene, builds) = fixtures();
        let cfg = |subsystems| PerfConfig {
            subsystems,
            threads: 1,
            test_masses: 20,
            population: Population::E11,
            warm_years: 0.01,
            years: 0.3,
        };
        let with = measure(&scene, &builds, &cfg(true)).unwrap();
        let without = measure(&scene, &builds, &cfg(false)).unwrap();
        assert!(with.subsystem_steps > 0);
        assert_eq!(without.subsystem_steps, 0);
        assert!(with.years_per_s() > 0.0 && without.years_per_s() > 0.0);
    }

    /// Dissolution de Jupiter : saut nul à l'arrondi et GM du barycentre égal à la somme des membres (TOL-69).
    #[test]
    fn dissolving_jupiter_passes_the_jump_check() {
        let (scene, builds) = fixtures();
        let jupiter = builds.iter().find(|b| b.source.name == "Jupiter").unwrap();
        let text = dissolution_report(
            &scene,
            &builds,
            20,
            1,
            &[jupiter.source.global_index],
            "Jupiter",
        )
        .unwrap();
        assert!(
            text.contains("| Verdict du saut (TOL-69) | PASS |"),
            "{text}"
        );
    }
}
