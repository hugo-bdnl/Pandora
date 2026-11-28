//! Sensibilité du modèle (explication des écarts avec l'oracle de l'astrophysicist, CA-90) : pour chaque terme de
//! force retiré, les pas par an de chaque système et l'écart de chaque lune à Horizons à + 1 an.

use std::fmt::Write as _;
use std::sync::Arc;

use pandora_sim::constants::JULIAN_YEAR_S;
use pandora_sim::subsystem::{SubsystemIntegrator, SystemModel, TideField};

use super::data::{Horizons, Scene, T0_TDB_S};
use super::region::{Region, RegionOptions};
use super::systems::SystemBuild;

/// Variante du modèle d'un sous-système.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    Full,
    NoTide,
    NoPlanet1pn,
    NoJ4,
    NoDeltaJ,
    NoZonal,
    NoFigure,
    PoleShifted,
}

impl Variant {
    pub const ALL: [Self; 8] = [
        Self::Full,
        Self::NoTide,
        Self::NoPlanet1pn,
        Self::NoJ4,
        Self::NoDeltaJ,
        Self::NoZonal,
        Self::NoFigure,
        Self::PoleShifted,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Full => "modèle complet",
            Self::NoTide => "sans marée externe",
            Self::NoPlanet1pn => "sans 1PN de la planète",
            Self::NoJ4 => "sans J4",
            Self::NoDeltaJ => "sans Delta J_n des repliées",
            Self::NoZonal => "sans zonal (J2 = J4 = 0)",
            Self::NoFigure => "sans figure des Galiléennes",
            Self::PoleShifted => "pôle décalé de + 0,05 degré en déclinaison",
        }
    }

    fn apply(self, b: &SystemBuild) -> Arc<SystemModel> {
        let mut m = (*b.model).clone();
        match self {
            Self::Full | Self::NoTide => {}
            Self::NoPlanet1pn => m.planet_1pn = false,
            Self::NoJ4 => m.j4_members = 0.0,
            Self::NoDeltaJ => {
                m.j2_members = b.source.j2;
                m.j4_members = b.source.j4;
            }
            Self::NoZonal => {
                m.j2_members = 0.0;
                m.j4_members = 0.0;
            }
            Self::NoFigure => m.figure_k_m2 = vec![0.0; m.figure_k_m2.len()],
            Self::PoleShifted => {
                let mut pole = b.source.pole;
                pole.dec0_deg += 0.05;
                m.pole = pole.to_iau_pole();
            }
        }
        Arc::new(m)
    }
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

/// Sensibilité : pour chaque variante et chaque système, pas par an et écart (km) de chaque lune à Horizons à + 1 an.
///
/// # Errors
/// Échec d'intégration.
pub fn ablation_report(
    scene: &Scene,
    builds: &[SystemBuild],
    horizons: &Horizons,
) -> Result<String, String> {
    let t_end = T0_TDB_S + JULIAN_YEAR_S;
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
    region.advance_to(t_end + 40.0 * 86_400.0)?;
    let ring = region.propagator().ring();
    let gm_global = region.propagator().config().gm_m3_per_s2.clone();
    let zero_gm = vec![0.0; gm_global.len()];
    let mut out = String::new();
    let _ = writeln!(
        out,
        "| Variante | Système | Pas par an | Écart à Horizons à + 1 an par lune (km) |"
    );
    let _ = writeln!(out, "|---|---|---|---|");
    for variant in Variant::ALL {
        for b in builds {
            let mut init = b.init.clone();
            init.model = variant.apply(b);
            let mut it = SubsystemIntegrator::new(&init, false).map_err(|e| e.to_string())?;
            let tide = TideField {
                ring,
                ring_origin_tdb_s: T0_TDB_S,
                global_gm_m3_per_s2: if variant == Variant::NoTide {
                    &zero_gm
                } else {
                    &gm_global
                },
                barycentre: b.source.global_index,
                primary_1pn: Some(0),
            };
            it.advance_past(&tide, t_end).map_err(|e| e.to_string())?;
            let steps = it.accepted_step_count();
            let (pos, _) = it.state_at(t_end).map_err(|e| e.to_string())?;
            let group = &horizons.members[&b.source.barycentre];
            let mut gaps = Vec::new();
            for (m, (naif, _)) in b.source.members.iter().enumerate() {
                let w_m = group[naif].states[1];
                let w_p = group[&b.source.planet].states[1];
                let want = [0, 1, 2].map(|c| w_m[c] - w_p[c]);
                let got = [0, 1, 2].map(|c| pos[m + 1][c] - pos[0][c]);
                gaps.push(format!("{naif} : {:.2}", dist(want, got) / 1.0e3));
            }
            let _ = writeln!(
                out,
                "| {} | {} | {steps} | {} |",
                variant.label(),
                b.source.name,
                gaps.join(", ")
            );
        }
    }
    Ok(out)
}
