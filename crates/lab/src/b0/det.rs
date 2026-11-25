//! B0-4 : déterminisme. Hachages D7 identiques à 1, 2, 3 et 6 fils, et hachage du global inchangé avec ou sans
//! sous-systèmes (D103).

use std::fmt::Write as _;

use pandora_sim::constants::JULIAN_YEAR_S;
use pandora_sim::state_hash::state_hash;

use super::data::{Scene, T0_TDB_S};
use super::population::{Population, generate};
use super::region::{Hashes, Region, RegionOptions};
use super::systems::SystemBuild;

fn hex(h: &[u8; 32]) -> String {
    h.iter().take(8).fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

fn run(
    scene: &Scene,
    builds: &[SystemBuild],
    test_masses: usize,
    years: f64,
    subsystems: bool,
    threads: usize,
) -> Result<Hashes, String> {
    let tm = generate(&scene.bodies[0], test_masses, Population::E11);
    let mut region = Region::new(
        scene,
        builds,
        &tm,
        RegionOptions {
            subsystems,
            threads,
            prune: true,
        },
    )?;
    region.advance_to(T0_TDB_S + years * JULIAN_YEAR_S)?;
    let t = region.validated_time_tdb_s();
    region.hashes_at(t)
}

/// Tableau B0-4 et verdict global.
///
/// # Errors
/// Échec d'intégration.
pub fn determinism_report(
    scene: &Scene,
    builds: &[SystemBuild],
    test_masses: usize,
    years: f64,
) -> Result<(String, bool), String> {
    let mut s = String::new();
    let _ = writeln!(
        s,
        "| Configuration | Fils | Hachage global | Hachage sous-systèmes | Hachage masses-tests | Hachage de l'ensemble | Identique au cas 1 fil |\n|---|---|---|---|---|---|---|"
    );
    let mut ok = true;
    let mut reference: Option<Hashes> = None;
    for threads in [1, 2, 3, 6] {
        let h = run(scene, builds, test_masses, years, true, threads)?;
        let same = reference.as_ref().is_none_or(|r| *r == h);
        ok &= same;
        let verdict = if reference.is_none() {
            "(référence)"
        } else if same {
            "oui"
        } else {
            "NON"
        };
        let _ = writeln!(
            s,
            "| avec sous-systèmes | {threads} | {} | {} | {} | {} | {verdict} |",
            hex(&h.global),
            hex(&h.subsystems),
            hex(&h.test_masses),
            hex(&h.all),
        );
        reference.get_or_insert(h);
    }
    let _ = reference.ok_or("aucune exécution")?;
    // Global d'E1.2 avec et sans sous-systèmes, sans masses-tests, lu au même instant : forçage à sens unique.
    let t_read = T0_TDB_S + 0.9 * years * JULIAN_YEAR_S;
    let mut globals = Vec::new();
    for attached in [true, false] {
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
        if !attached {
            region.detach_subsystems();
        }
        region.advance_to(T0_TDB_S + years * JULIAN_YEAR_S)?;
        globals.push(region.global_state_at(t_read).map(|st| state_hash(&st))?);
    }
    let same = globals[0] == globals[1];
    ok &= same;
    let _ = writeln!(
        s,
        "| global d'E1.2 sans masses-tests, avec sous-systèmes | 1 | {} | - | - | - | - |",
        hex(&globals[0])
    );
    let _ = writeln!(
        s,
        "| global d'E1.2 sans masses-tests, sous-systèmes retirés | 1 | {} | - | - | - | global {} le cas avec |",
        hex(&globals[1]),
        if same {
            "identique à"
        } else {
            "DIFFÉRENT de"
        }
    );
    let _ = writeln!(
        s,
        "\nVerdict B0-4 : {} ({test_masses} masses-tests, {years} an).",
        if ok { "PASS" } else { "FAIL" }
    );
    Ok((s, ok))
}

#[cfg(test)]
mod tests {
    use super::super::data::{default_data_root, load_horizons, load_scene};
    use super::super::systems::build_all;
    use super::*;

    /// B0-4 en petit : 40 masses-tests, 0,02 an, mêmes hachages à 1, 2, 3 et 6 fils, global inchangé sans sous-systèmes.
    #[test]
    fn hashes_are_identical_across_threads_and_with_or_without_subsystems() {
        let scene = load_scene(&default_data_root()).unwrap();
        let builds = build_all(&load_horizons().unwrap()).unwrap();
        let (table, ok) = determinism_report(&scene, &builds, 40, 0.02).unwrap();
        assert!(ok, "{table}");
        assert!(table.contains("sous-systèmes retirés"), "{table}");
    }
}
