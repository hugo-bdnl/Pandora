//! Écriture de `frames.csv` et `run.json` (`pandora-run/2`, format lu par `tools/harness`). Le harnais calcule toutes
//! les statistiques à partir de `frames.csv` ; le résumé de l'application n'est pas une preuve.
//!
//! Définitions : `t_wall_s` = début de la frame, en secondes depuis la première frame ; `cpu_frame_ms` = durée CPU de
//! la frame (début de la frame jusqu'au retour de `present`, attentes comprises) ; `cpu_wait_ms` = attentes de
//! synchronisation (acquisition, résultats GPU des timestamps, présentation) ; `cpu_active_ms` = `cpu_frame_ms` moins
//! `cpu_wait_ms` ; `cpu_submit_ms` = préparation des instances, enregistrement et soumission des commandes (définition
//! CA-28) ; `sim_clamped` = l'instant voulu a été borné à la plage (ou à l'avance du monde) ; `sim_stale` = l'image
//! affiche un instant différent de l'instant voulu ([`is_stale`], D93) ; les durées GPU viennent des timestamps (relues avec quelques frames de retard, jointes à leur frame).

use std::fmt::Write as _;
use std::path::Path;

use pandora_render::frame_graph::PASS_NAMES;
use pandora_render::timestamps::GpuSample;

/// Schéma de `run.json`.
pub const RUN_SCHEMA: &str = "pandora-run/2";

/// Commit du build (suffixe `-dirty` si l'arbre était modifié), embarqué par `build.rs`.
pub const GIT_COMMIT: &str = env!("PANDORA_GIT_COMMIT");

/// Fréquence de l'écran en Hz depuis la valeur de winit (`MonitorHandle::refresh_rate_millihertz`) ; `None` si le
/// système ne la fournit pas (ou la donne nulle) : jamais une valeur supposée.
pub fn refresh_hz_from_millihertz(millihertz: Option<u32>) -> Option<f64> {
    millihertz.filter(|&m| m > 0).map(|m| f64::from(m) / 1000.0)
}

/// Colonne `sim_stale` (D93) : vrai si l'image affiche un instant différent de l'instant voulu. `wanted_tdb_s` est
/// l'instant demandé à l'hôte (`HostHandle::present_tdb_s`, déjà borné : `sim_clamped` est une autre cause, voir
/// `bounded_target_tdb_s`) et `shown_tdb_s` celui que porte l'image reçue (`FrameState::t_tdb_s`). Les deux causes sont
/// le repli sur l'image de secours (monde occupé, patience épuisée) et la publication à l'instant du monde (instant voulu
/// pas encore produit ou déjà élagué) : dans les deux cas `latest_into` rend faux et l'image porte un autre instant.
/// Comparaison bit à bit : en pause, une image de secours prise au même instant n'est pas périmée.
pub fn is_stale(wanted_tdb_s: f64, shown_tdb_s: f64) -> bool {
    shown_tdb_s.to_bits() != wanted_tdb_s.to_bits()
}

/// Une ligne de `frames.csv`.
#[derive(Debug, Clone)]
pub struct FrameRow {
    pub frame: u64,
    pub t_wall_s: f64,
    pub cpu_frame_ms: f64,
    pub cpu_wait_ms: f64,
    pub cpu_submit_ms: f64,
    pub gpu: Option<GpuSample>,
    pub sim_t_tdb_s: f64,
    pub sim_clamped: bool,
    /// Vrai si l'image n'affiche pas l'instant voulu (repli sur le cache, publication en retard) : voir [`is_stale`].
    pub sim_stale: bool,
    pub cam_altitude_m: f64,
}

impl FrameRow {
    /// CPU actif du fil de rendu : la frame moins ses attentes (jamais négatif).
    pub fn cpu_active_ms(&self) -> f64 {
        (self.cpu_frame_ms - self.cpu_wait_ms).max(0.0)
    }
}

/// En-tête de `frames.csv`.
pub fn csv_header() -> String {
    let mut header = String::from(
        "frame,t_wall_s,cpu_frame_ms,cpu_active_ms,cpu_wait_ms,cpu_submit_ms,gpu_total_ms",
    );
    for name in PASS_NAMES {
        let _ = write!(header, ",gpu_{name}_ms");
    }
    header.push_str(",sim_t_tdb_s,sim_clamped,sim_stale,cam_altitude_m");
    header
}

/// Contenu complet de `frames.csv`.
pub fn frames_csv(rows: &[FrameRow]) -> String {
    let mut out = csv_header();
    out.push('\n');
    for row in rows {
        let _ = write!(
            out,
            "{},{},{},{},{},{},",
            row.frame,
            row.t_wall_s,
            row.cpu_frame_ms,
            row.cpu_active_ms(),
            row.cpu_wait_ms,
            row.cpu_submit_ms
        );
        match &row.gpu {
            Some(gpu) => {
                let _ = write!(out, "{}", gpu.total_ms);
                for ms in gpu.pass_ms {
                    let _ = write!(out, ",{ms}");
                }
            }
            None => out.push_str(&",".repeat(PASS_NAMES.len())),
        }
        let _ = writeln!(
            out,
            ",{},{},{},{}",
            row.sim_t_tdb_s,
            u8::from(row.sim_clamped),
            u8::from(row.sim_stale),
            row.cam_altitude_m
        );
    }
    out
}

/// Écrit `frames.csv` et `run.json` dans `dir` (créé si besoin).
pub fn write_outputs(
    dir: &Path,
    rows: &[FrameRow],
    run_json: &serde_json::Value,
) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("création de {} : {e}", dir.display()))?;
    let csv_path = dir.join("frames.csv");
    std::fs::write(&csv_path, frames_csv(rows))
        .map_err(|e| format!("écriture de {} : {e}", csv_path.display()))?;
    let json_path = dir.join("run.json");
    let text = serde_json::to_string_pretty(run_json).map_err(|e| format!("run.json : {e}"))?;
    std::fs::write(&json_path, text)
        .map_err(|e| format!("écriture de {} : {e}", json_path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(gpu: Option<GpuSample>) -> FrameRow {
        FrameRow {
            frame: 3,
            t_wall_s: 0.5,
            cpu_frame_ms: 1.25,
            cpu_wait_ms: 0.25,
            cpu_submit_ms: 0.5,
            gpu,
            sim_t_tdb_s: 10.0,
            sim_clamped: false,
            sim_stale: false,
            cam_altitude_m: 0.0,
        }
    }

    #[test]
    fn header_has_the_columns_of_the_harness() {
        assert_eq!(
            csv_header(),
            "frame,t_wall_s,cpu_frame_ms,cpu_active_ms,cpu_wait_ms,cpu_submit_ms,gpu_total_ms,\
             gpu_atmosphere_lut_ms,gpu_planets_ms,gpu_atmosphere_ms,gpu_stars_ms,gpu_overlay_ms,gpu_tonemap_ms,gpu_ui_ms,\
             sim_t_tdb_s,sim_clamped,sim_stale,cam_altitude_m"
        );
    }

    #[test]
    fn every_row_has_as_many_fields_as_the_header() {
        let columns = csv_header().split(',').count();
        let sample = GpuSample {
            frame: 3,
            total_ms: 2.0,
            pass_ms: [0.1; PASS_NAMES.len()],
        };
        for gpu in [Some(sample), None] {
            let csv = frames_csv(&[row(gpu)]);
            let line = csv.lines().nth(1).expect("une ligne de données");
            assert_eq!(line.split(',').count(), columns, "{line}");
        }
    }

    #[test]
    fn sim_stale_is_written_next_to_sim_clamped_as_zero_or_one() {
        let header = csv_header();
        let names: Vec<&str> = header.split(',').collect();
        let clamped = names.iter().position(|n| *n == "sim_clamped").unwrap();
        assert_eq!(names[clamped + 1], "sim_stale");
        for (clamped_row, stale_row) in [(false, false), (true, false), (false, true), (true, true)]
        {
            let r = FrameRow {
                sim_clamped: clamped_row,
                sim_stale: stale_row,
                ..row(None)
            };
            let csv = frames_csv(&[r]);
            let fields: Vec<&str> = csv.lines().nth(1).unwrap().split(',').collect();
            assert_eq!(fields[clamped], u8::from(clamped_row).to_string());
            assert_eq!(fields[clamped + 1], u8::from(stale_row).to_string());
        }
    }

    #[test]
    fn a_frame_is_stale_when_it_does_not_show_the_wanted_instant() {
        // Image exacte à l'instant voulu.
        assert!(!is_stale(100.0, 100.0));
        // Repli sur le cache ou publication à l'instant du monde (en retard) : l'instant montré est ancien.
        assert!(is_stale(100.0, 90.0));
        // Instant montré en avance sur le voulu : différent, donc périmé aussi.
        assert!(is_stale(100.0, 100.000_001));
        // Un instant voulu borné n'est pas périmé : l'instant voulu est déjà le borné (`sim_clamped` le dit).
        assert!(!is_stale(5.0e9, 5.0e9));
        // Pause : une image de secours prise au même instant montre le bon instant.
        assert!(!is_stale(0.0, 0.0));
    }

    #[test]
    fn active_plus_wait_never_exceeds_the_frame() {
        let r = row(None);
        assert!((r.cpu_active_ms() + r.cpu_wait_ms - r.cpu_frame_ms).abs() < 1e-12);
        let waiting = FrameRow {
            cpu_wait_ms: 5.0,
            ..r
        };
        assert_eq!(waiting.cpu_active_ms(), 0.0);
    }

    #[test]
    fn refresh_rate_converts_millihertz_and_rejects_unknown() {
        assert_eq!(refresh_hz_from_millihertz(Some(144_000)), Some(144.0));
        assert_eq!(refresh_hz_from_millihertz(Some(59_940)), Some(59.94));
        assert_eq!(refresh_hz_from_millihertz(Some(0)), None);
        assert_eq!(refresh_hz_from_millihertz(None), None);
    }

    #[test]
    fn the_commit_is_embedded() {
        assert!(!GIT_COMMIT.is_empty());
    }
}
