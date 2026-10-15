//! Écriture de `frames.csv` et `run.json` (spec § 4.3). Le harnais calcule toutes les statistiques à partir de
//! `frames.csv` ; le résumé de l'application n'est pas une preuve.
//!
//! Définitions : `t_wall_s` = début de la frame, en secondes depuis la première frame ; `cpu_frame_ms` = durée CPU de
//! la frame (début de la frame jusqu'au retour de `present`, attente de synchronisation verticale incluse) ;
//! `cpu_submit_ms` = préparation, enregistrement et soumission des commandes ; les durées GPU viennent des
//! timestamps (relues avec quelques frames de retard, jointes à leur frame).

use std::fmt::Write as _;
use std::path::Path;

use pandora_render::frame_graph::PASS_NAMES;
use pandora_render::timestamps::GpuSample;

/// Une ligne de `frames.csv`.
#[derive(Debug, Clone)]
pub struct FrameRow {
    pub frame: u64,
    pub t_wall_s: f64,
    pub cpu_frame_ms: f64,
    pub cpu_submit_ms: f64,
    pub gpu: Option<GpuSample>,
    pub sim_t_tdb_s: f64,
    pub sim_clamped: bool,
    pub cam_altitude_m: f64,
}

/// En-tête de `frames.csv`.
pub fn csv_header() -> String {
    let mut header = String::from("frame,t_wall_s,cpu_frame_ms,cpu_submit_ms,gpu_total_ms");
    for name in PASS_NAMES {
        let _ = write!(header, ",gpu_{name}_ms");
    }
    header.push_str(",sim_t_tdb_s,sim_clamped,cam_altitude_m");
    header
}

/// Contenu complet de `frames.csv`.
pub fn frames_csv(rows: &[FrameRow]) -> String {
    let mut out = csv_header();
    out.push('\n');
    for row in rows {
        let _ = write!(
            out,
            "{},{},{},{},",
            row.frame, row.t_wall_s, row.cpu_frame_ms, row.cpu_submit_ms
        );
        match &row.gpu {
            Some(gpu) => {
                let _ = write!(out, "{}", gpu.total_ms);
                for ms in gpu.pass_ms {
                    let _ = write!(out, ",{ms}");
                }
            }
            None => {
                out.push_str(&",".repeat(PASS_NAMES.len()));
            }
        }
        let _ = writeln!(
            out,
            ",{},{},{}",
            row.sim_t_tdb_s,
            u8::from(row.sim_clamped),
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

/// Commit courant (`git rev-parse HEAD`, suffixe `-dirty` si l'arbre est modifié) ou `unknown`.
pub fn git_commit() -> String {
    let run = |args: &[&str]| {
        std::process::Command::new("git")
            .args(args)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
    };
    match run(&["rev-parse", "HEAD"]) {
        Some(hash) => {
            let dirty = run(&["status", "--porcelain"]).is_some_and(|s| !s.is_empty());
            if dirty { format!("{hash}-dirty") } else { hash }
        }
        None => "unknown".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_is_declared() {}

    fn row(gpu: Option<GpuSample>) -> FrameRow {
        FrameRow {
            frame: 3,
            t_wall_s: 0.5,
            cpu_frame_ms: 1.25,
            cpu_submit_ms: 0.5,
            gpu,
            sim_t_tdb_s: 10.0,
            sim_clamped: false,
            cam_altitude_m: 0.0,
        }
    }

    #[test]
    fn header_follows_the_spec_column_order() {
        assert_eq!(
            csv_header(),
            "frame,t_wall_s,cpu_frame_ms,cpu_submit_ms,gpu_total_ms,gpu_atmosphere_lut_ms,gpu_planets_ms,\
             gpu_atmosphere_ms,gpu_stars_ms,gpu_galaxy_ms,gpu_tonemap_ms,gpu_ui_ms,\
             sim_t_tdb_s,sim_clamped,cam_altitude_m"
        );
    }

    #[test]
    fn every_row_has_as_many_fields_as_the_header() {
        let columns = csv_header().split(',').count();
        let sample = GpuSample {
            frame: 3,
            total_ms: 2.0,
            pass_ms: [0.1; 7],
        };
        for gpu in [Some(sample), None] {
            let csv = frames_csv(&[row(gpu)]);
            let line = csv.lines().nth(1).expect("une ligne de données");
            assert_eq!(line.split(',').count(), columns, "{line}");
        }
    }
}
