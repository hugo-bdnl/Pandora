//! B0-7 : coût de lecture d'un membre (projection de `latest_into`) et taille d'une place de snapshot.

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use pandora_sim::constants::JULIAN_YEAR_S;

use super::data::{Scene, T0_TDB_S};
use super::population::{Population, generate};
use super::region::{Region, RegionOptions};
use super::report::median;
use super::systems::SystemBuild;

/// `latest_into` mesuré à l'ADR-0028 (banc `d93_host_presenter`) à 14 corps : boucle serrée et cadence de l'hôte (ms).
const BASELINE_TIGHT_MS: f64 = 0.26;
const BASELINE_CADENCE_MS: f64 = 0.55;
const LATEST_INTO_LIMIT_MS: f64 = 0.45;
const SNAPSHOT_PLACES: f64 = 81.0;
const SNAPSHOT_CAP_BYTES: f64 = 512.0 * 1024.0 * 1024.0;

fn time_reads(region: &Region, t: f64, n: usize, pause: Option<Duration>) -> Result<f64, String> {
    let mut out = Vec::new();
    let mut samples = Vec::with_capacity(n);
    for _ in 0..n {
        if let Some(p) = pause {
            std::thread::sleep(p);
        }
        let started = Instant::now();
        region.read_positions(t, &mut out)?;
        samples.push(started.elapsed().as_secs_f64() * 1e3);
    }
    Ok(median(&samples))
}

fn region(
    scene: &Scene,
    builds: &[SystemBuild],
    test_masses: usize,
    subsystems: bool,
) -> Result<Region, String> {
    let tm = generate(&scene.bodies[0], test_masses, Population::E11);
    let mut r = Region::new(
        scene,
        builds,
        &tm,
        RegionOptions {
            subsystems,
            threads: 1,
            prune: true,
        },
    )?;
    r.advance_to(T0_TDB_S + 0.3 * JULIAN_YEAR_S)?;
    Ok(r)
}

/// Tableau B0-7 et verdict.
///
/// # Errors
/// Échec d'intégration ou de lecture.
pub fn read_report(
    scene: &Scene,
    builds: &[SystemBuild],
    test_masses: usize,
) -> Result<(String, bool), String> {
    let with = region(scene, builds, test_masses, true)?;
    let without = region(scene, builds, test_masses, false)?;
    let t = T0_TDB_S + 0.15 * JULIAN_YEAR_S;
    let mut buf = Vec::new();
    with.read_positions(t, &mut buf)?;
    let n_with = buf.len();
    without.read_positions(t, &mut buf)?;
    let n_without = buf.len();
    let pause = Some(Duration::from_millis(6));
    let tight_with = time_reads(&with, t, 20_000, None)?;
    let tight_without = time_reads(&without, t, 20_000, None)?;
    let cad_with = time_reads(&with, t, 1_000, pause)?;
    let cad_without = time_reads(&without, t, 1_000, pause)?;
    let moons = (n_with - n_without).max(1) as f64;
    let marginal_tight = tight_with - tight_without;
    let marginal_cadence = cad_with - cad_without;
    let proj_tight = BASELINE_TIGHT_MS + marginal_tight;
    let proj_cadence = BASELINE_CADENCE_MS + marginal_cadence;
    let (g, sub, tmb) = with.snapshot_bytes();
    let place = (g + sub + tmb) as f64;
    let (g0, s0, t0) = without.snapshot_bytes();
    let place0 = (g0 + s0 + t0) as f64;
    let total = place * SNAPSHOT_PLACES;
    let ok_tight = proj_tight <= LATEST_INTO_LIMIT_MS;
    let ok_snap = total <= SNAPSHOT_CAP_BYTES;
    let mut s = String::new();
    let _ = writeln!(
        s,
        "| Grandeur | Valeur | Seuil | Verdict |\n|---|---|---|---|"
    );
    let _ = writeln!(
        s,
        "| Objets lus par la vue (sans / avec sous-systèmes) | {n_without} / {n_with} | 14 / 26 (ADR-0029 § 7) | - |"
    );
    let _ = writeln!(
        s,
        "| Lecture du prototype, boucle serrée (ms, médiane, sans / avec) | {tight_without:.4} / {tight_with:.4} | - | - |"
    );
    let _ = writeln!(
        s,
        "| Lecture du prototype, cadence de l'hôte (pause de 6 ms ; ms, médiane, sans / avec) | {cad_without:.4} / {cad_with:.4} | - | - |"
    );
    let _ = writeln!(
        s,
        "| Surcoût des {moons:.0} membres (ms ; boucle serrée / cadence) | {marginal_tight:.4} / {marginal_cadence:.4} | - | - |"
    );
    let _ = writeln!(
        s,
        "| Surcoût par membre (µs ; boucle serrée / cadence) | {:.2} / {:.2} | - | - |",
        marginal_tight / moons * 1e3,
        marginal_cadence / moons * 1e3
    );
    let _ = writeln!(
        s,
        "| Projection de `latest_into`, boucle serrée (ms) = {BASELINE_TIGHT_MS} (ADR-0028) + surcoût | {proj_tight:.3} | <= {LATEST_INTO_LIMIT_MS} | {} |",
        if ok_tight { "PASS" } else { "FAIL" }
    );
    let _ = writeln!(
        s,
        "| Projection de `latest_into`, cadence de l'hôte (ms) = {BASELINE_CADENCE_MS} (ADR-0028) + surcoût | {proj_cadence:.3} | <= {LATEST_INTO_LIMIT_MS} | information : le point de départ de l'ADR-0028 dépasse déjà le seuil |"
    );
    let _ = writeln!(
        s,
        "| Place de snapshot, {test_masses} masses-tests (octets : global + sous-systèmes + masses-tests ; total ; total sans sous-systèmes) | {g} + {sub} + {tmb} = {place:.0} ; {place0:.0} | - | - |"
    );
    let _ = writeln!(
        s,
        "| Surcoût d'une place dû aux sous-systèmes (octets) | {:.0} | - | - |",
        place - place0
    );
    let _ = writeln!(
        s,
        "| {SNAPSHOT_PLACES:.0} places (Mio) | {:.1} | <= 512 | {} |",
        total / 1_048_576.0,
        if ok_snap { "PASS" } else { "FAIL" }
    );
    Ok((s, ok_tight && ok_snap))
}
