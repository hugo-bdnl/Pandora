//! Sous-commande `impact` (lot P6a) : rapport d'impact d'un projectile sphérique sur une cible, mêmes lois que le
//! monde (`pandora_content::impact`). Par défaut : cas A d'impacts.md (météore de 10 m, 3000 kg/m³, 20 km/s, 45
//! degrés, sur la Lune). Ses arguments et son corps sont dans ce fichier seulement.

use std::process::ExitCode;

use pandora_content::impact::scalar::{Report, ScalarImpact, scalar_impact_report};
use serde_json::{Value, json};

use crate::args::positive_finite;

/// Angle en degrés dans ]0 ; 90] (refus par clap, code de sortie 2).
fn angle_degrees(text: &str) -> Result<f64, String> {
    let value = positive_finite(text)?;
    if value <= 90.0 {
        Ok(value)
    } else {
        Err(format!("`{text}` doit être dans ]0 ; 90] degrés"))
    }
}

#[derive(Debug, clap::Args)]
pub struct Args {
    /// Catégorie de la cible (`moon`, `planet`, `star`, ...).
    #[arg(long, default_value = "moon")]
    pub target_category: String,
    /// Identifiant Horizons de la cible (tables de surface, atmosphère, glace).
    #[arg(long, default_value = "301")]
    pub target_horizons_id: String,
    /// GM de la cible, m^3/s^2 (défaut : Lune, data/bodies/bodies.json, DE440).
    #[arg(long, default_value = "4902800118457.551", value_parser = positive_finite)]
    pub target_gm: f64,
    /// Rayon moyen de la cible, m (défaut : Lune, constantes.md).
    #[arg(long, default_value = "1737400", value_parser = positive_finite)]
    pub target_radius_m: f64,
    /// Rayon du projectile, m.
    #[arg(long, default_value = "10", value_parser = positive_finite)]
    pub projectile_radius_m: f64,
    /// Densité du projectile, kg/m^3.
    #[arg(long, default_value = "3000", value_parser = positive_finite)]
    pub projectile_density: f64,
    /// Vitesse relative au contact, m/s.
    #[arg(long, default_value = "20000", value_parser = positive_finite)]
    pub speed: f64,
    /// Angle à l'horizontale, degrés (90 = vertical).
    #[arg(long, default_value = "45", value_parser = angle_degrees)]
    pub angle_deg: f64,
    /// Sortie JSON (`pandora-impact/1`) au lieu du texte.
    #[arg(long)]
    pub json: bool,
}

fn report_of(args: &Args) -> Report {
    scalar_impact_report(&ScalarImpact {
        target_category: args.target_category.clone(),
        target_horizons_id: Some(args.target_horizons_id.clone()),
        target_gm_m3_per_s2: args.target_gm,
        target_radius_m: args.target_radius_m,
        projectile_radius_m: args.projectile_radius_m,
        projectile_density_kg_m3: args.projectile_density,
        speed_m_per_s: args.speed,
        angle_from_horizontal_rad: args.angle_deg.to_radians(),
    })
}

/// Rapport au format `pandora-impact/1`.
fn report_value(report: &Report) -> Value {
    json!({
        "schema": "pandora-impact/1",
        "title": report.title.0,
        "items": report.items.iter().map(|(key, q)| json!({
            "key": key.0,
            "value": q.value_si,
            "unit": format!("{:?}", q.unit),
            "badge": format!("{:?}", q.provenance.badge()),
        })).collect::<Vec<_>>(),
        "warnings": report.warnings.iter().map(|w| &w.0).collect::<Vec<_>>(),
    })
}

fn render_text(report: &Report) -> String {
    let mut text = format!("{}\n", report.title.0);
    for (key, q) in &report.items {
        text.push_str(&format!(
            "  {}: {:e} {:?} [{:?}]\n",
            key.0,
            q.value_si,
            q.unit,
            q.provenance.badge()
        ));
    }
    for warning in &report.warnings {
        text.push_str(&format!("  ! {}\n", warning.0));
    }
    text
}

pub fn run(args: Args) -> ExitCode {
    let report = report_of(&args);
    if args.json {
        println!("{}", report_value(&report));
    } else {
        print!("{}", render_text(&report));
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[derive(Debug, Parser)]
    struct Wrapper {
        #[command(flatten)]
        args: Args,
    }

    #[test]
    fn defaults_are_the_demo_case_a() {
        let w = Wrapper::try_parse_from(["x"]).unwrap();
        let value = report_value(&report_of(&w.args));
        assert_eq!(value["schema"], "pandora-impact/1");
        assert_eq!(value["title"], "event-report-impact");
        assert!(
            value["warnings"]
                .as_array()
                .unwrap()
                .contains(&json!("impact-regime-cratering"))
        );
    }

    #[test]
    fn invalid_angles_are_refused() {
        for bad in ["0", "91", "-5", "x"] {
            assert!(
                Wrapper::try_parse_from(["x", "--angle-deg", bad]).is_err(),
                "{bad}"
            );
        }
    }
}
