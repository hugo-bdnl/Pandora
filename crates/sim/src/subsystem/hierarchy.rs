//! Critères de rupture de la hiérarchie d'un sous-système (lunes-et-aplatissement.md § 6, ADR-0029 § 4) : `Unbound`,
//! `HillExit`, `Intrusion`. Évalués par [`SubsystemIntegrator`](super::SubsystemIntegrator) à la fin de chaque pas accepté, sur
//! l'état du sous-système et la sortie dense du global : l'instant d'une rupture est celui de la fin du pas où le critère est
//! vrai pour la première fois (pas de recherche de racine), donc une fonction de l'état seul, jamais de la cadence des
//! demandes ni du nombre de masses-tests (EF-03, ENF-08).
//!
//! `PlanetRemoved` et `LastMoonRemoved` ne sont pas des critères de pas : ce sont des événements (EF-20), que la région traite à
//! `t_e` (lot 1f : le système est replié à `t_e`, la dissolution est journalisée avec ce motif). [`first_break`] ne les rend
//! jamais.
//!
//! Seuil de Hill : `f_H = 0,5` ([`HILL_FRACTION`], lunes-et-aplatissement.md § 6, « `f_H = 0,5` : ordre de grandeur classique de la
//! limite de stabilité des orbites prograde (≈ 0,5 R_H) ; seuil de bascule de schéma, pas prédiction d'échappement »).

use crate::det_math;

/// Fraction du rayon de Hill au-delà de laquelle une lune n'est plus retenue (lunes-et-aplatissement.md § 6).
pub const HILL_FRACTION: f64 = 0.5;

/// Motif d'une rupture de hiérarchie (`HierarchyBreak`, ADR-0029 § 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BreakMotif {
    /// `eps_i = 1/2 |drho_i - drho_P|^2 - (mu_P' + mu_i) / |rho_i - rho_P| >= 0` (un `eps` NaN rompt).
    Unbound,
    /// `|rho_i - rho_P| > f_H R_H`.
    HillExit,
    /// Un corps massif du global (hors B) à moins de `R_H` du barycentre.
    Intrusion,
    /// La planète du système est retirée (EF-20, lot 1f) : événement, jamais un critère de pas.
    PlanetRemoved,
    /// La dernière lune du système est retirée (EF-20, lot 1f) : la planète seule n'est plus un système. Libellé provisoire,
    /// question ouverte au lot 1f (lunes-et-aplatissement.md § 6 ne nomme que `PlanetRemoved`).
    LastMoonRemoved,
}

impl BreakMotif {
    /// Étiquette stable du motif (charge utile du journal, rapport de dissolution).
    pub fn label(self) -> &'static str {
        match self {
            Self::Unbound => "unbound",
            Self::HillExit => "hill-exit",
            Self::Intrusion => "intrusion",
            Self::PlanetRemoved => "planet-removed",
            Self::LastMoonRemoved => "last-moon-removed",
        }
    }

    /// Motif d'une étiquette ([`Self::label`]).
    pub fn from_label(label: &str) -> Option<Self> {
        match label {
            "unbound" => Some(Self::Unbound),
            "hill-exit" => Some(Self::HillExit),
            "intrusion" => Some(Self::Intrusion),
            "planet-removed" => Some(Self::PlanetRemoved),
            "last-moon-removed" => Some(Self::LastMoonRemoved),
            _ => None,
        }
    }
}

/// Rupture constatée : fin du pas où le critère est devenu vrai, motif et membre (lune, `1..`) qui la cause (0 pour une
/// intrusion).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HierarchyBreak {
    pub t_tdb_s: f64,
    pub motif: BreakMotif,
    pub member: usize,
}

/// Réglage de la surveillance d'un sous-système.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HierarchyWatch {
    /// `f_H` ([`HILL_FRACTION`] en production).
    pub hill_fraction: f64,
    /// Indice du Soleil (primaire) dans le global ; `None` sans Soleil : `R_H` est indéfini, seul `Unbound` s'applique.
    pub sun: Option<usize>,
}

/// Premier critère vrai pour l'état `(pos, vel)` des membres (entrelacés, planète effective en tête, repère barycentrique du
/// système, GM `gm`), avec le global lu à l'instant du pas : `global_pos` (entrelacé, tous les corps), `global_gm`, indice du
/// barycentre `barycentre`. Ordre : pour chaque lune dans l'ordre, `Unbound` puis `HillExit` ; enfin `Intrusion`.
pub fn first_break(
    watch: &HierarchyWatch,
    gm: &[f64],
    pos: &[f64],
    vel: &[f64],
    global_pos: &[f64],
    global_gm: &[f64],
    barycentre: usize,
) -> Option<(BreakMotif, usize)> {
    let hill_radius = watch.sun.and_then(|s| {
        let (b, o) = (3 * barycentre, 3 * s);
        if global_pos.len() < b.max(o) + 3 || s >= global_gm.len() {
            return None;
        }
        let d = [
            global_pos[b] - global_pos[o],
            global_pos[b + 1] - global_pos[o + 1],
            global_pos[b + 2] - global_pos[o + 2],
        ];
        let distance = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        let mu_s: f64 = gm.iter().sum();
        let ratio = mu_s / (3.0 * global_gm[s]);
        // `!(x > 0)` : un GM nul ou NaN rend R_H indéfini (pas de critère de Hill).
        ratio
            .is_finite()
            .then_some(ratio)
            .filter(|r| *r > 0.0)
            .map(|r| distance * det_math::pow(r, 1.0 / 3.0))
    });
    let mu_planet = gm[0];
    for m in 1..gm.len() {
        let r = [
            pos[3 * m] - pos[0],
            pos[3 * m + 1] - pos[1],
            pos[3 * m + 2] - pos[2],
        ];
        let v = [
            vel[3 * m] - vel[0],
            vel[3 * m + 1] - vel[1],
            vel[3 * m + 2] - vel[2],
        ];
        let distance = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt();
        let energy =
            0.5 * (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]) - (mu_planet + gm[m]) / distance;
        // Écrit en positif : un `eps` NaN rompt (lunes-et-aplatissement.md § 6).
        let bound = energy < 0.0;
        if !bound {
            return Some((BreakMotif::Unbound, m));
        }
        if hill_radius.is_some_and(|rh| distance > watch.hill_fraction * rh) {
            return Some((BreakMotif::HillExit, m));
        }
    }
    if let Some(rh) = hill_radius {
        let b = 3 * barycentre;
        let n = global_pos.len() / 3;
        for j in (0..n).filter(|j| *j != barycentre) {
            let d = [
                global_pos[3 * j] - global_pos[b],
                global_pos[3 * j + 1] - global_pos[b + 1],
                global_pos[3 * j + 2] - global_pos[b + 2],
            ];
            let distance = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            if distance < rh {
                return Some((BreakMotif::Intrusion, 0));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const MU_JUPITER: f64 = 1.2668653e17;
    const MU_IO: f64 = 5.96e12;
    const MU_SUN: f64 = 1.3271244e20;

    fn watch() -> HierarchyWatch {
        HierarchyWatch {
            hill_fraction: HILL_FRACTION,
            sun: Some(0),
        }
    }

    /// Jupiter et Io sur une orbite circulaire autour du barycentre, Soleil à 5,2 au.
    fn scene(speed_factor: f64, io_distance_m: f64) -> (Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>) {
        let gm = vec![MU_JUPITER, MU_IO];
        let v = (MU_JUPITER / io_distance_m).sqrt() * speed_factor;
        let pos = vec![0.0, 0.0, 0.0, io_distance_m, 0.0, 0.0];
        let vel = vec![0.0, 0.0, 0.0, 0.0, v, 0.0];
        let au = 1.495978707e11;
        let global_pos = vec![0.0, 0.0, 0.0, 5.2 * au, 0.0, 0.0];
        (gm, pos, vel, global_pos)
    }

    #[test]
    fn a_circular_moon_is_bound_and_well_inside_the_hill_sphere() {
        let (gm, pos, vel, gpos) = scene(1.0, 4.2e8);
        let global_gm = [MU_SUN, MU_JUPITER + MU_IO];
        assert_eq!(
            first_break(&watch(), &gm, &pos, &vel, &gpos, &global_gm, 1),
            None
        );
    }

    #[test]
    fn the_escape_speed_is_unbound_and_the_strict_inequality_breaks_at_zero_energy() {
        let (gm, pos, vel, gpos) = scene(2.0_f64.sqrt() * 1.0001, 4.2e8);
        let global_gm = [MU_SUN, MU_JUPITER + MU_IO];
        assert_eq!(
            first_break(&watch(), &gm, &pos, &vel, &gpos, &global_gm, 1),
            Some((BreakMotif::Unbound, 1))
        );
        // Un `eps` NaN rompt aussi (lunes-et-aplatissement.md § 6).
        let mut vel_nan = vel.clone();
        vel_nan[4] = f64::NAN;
        assert_eq!(
            first_break(&watch(), &gm, &pos, &vel_nan, &gpos, &global_gm, 1),
            Some((BreakMotif::Unbound, 1))
        );
    }

    #[test]
    fn a_bound_moon_beyond_half_the_hill_radius_exits_the_hill_sphere() {
        // R_H(Jupiter, 5,2 au) = 0,355 au = 5,3e10 m ; 0,5 R_H = 2,7e10 m : orbite liée circulaire à 3e10 m.
        let (gm, pos, vel, gpos) = scene(1.0, 3.0e10);
        let global_gm = [MU_SUN, MU_JUPITER + MU_IO];
        assert_eq!(
            first_break(&watch(), &gm, &pos, &vel, &gpos, &global_gm, 1),
            Some((BreakMotif::HillExit, 1))
        );
        // Sans Soleil : pas de rayon de Hill, la même lune reste liée.
        let no_sun = HierarchyWatch {
            sun: None,
            ..watch()
        };
        assert_eq!(
            first_break(&no_sun, &gm, &pos, &vel, &gpos, &global_gm, 1),
            None
        );
    }

    #[test]
    fn a_massive_body_inside_the_hill_sphere_is_an_intrusion() {
        let (gm, pos, vel, mut gpos) = scene(1.0, 4.2e8);
        let au = 1.495978707e11;
        // Troisième corps du global à 0,1 au du barycentre.
        gpos.extend_from_slice(&[5.2 * au + 0.1 * au, 0.0, 0.0]);
        let global_gm = [MU_SUN, MU_JUPITER + MU_IO, 1.0e15];
        assert_eq!(
            first_break(&watch(), &gm, &pos, &vel, &gpos, &global_gm, 1),
            Some((BreakMotif::Intrusion, 0))
        );
    }

    #[test]
    fn labels_round_trip() {
        for m in [
            BreakMotif::Unbound,
            BreakMotif::HillExit,
            BreakMotif::Intrusion,
            BreakMotif::PlanetRemoved,
            BreakMotif::LastMoonRemoved,
        ] {
            assert_eq!(BreakMotif::from_label(m.label()), Some(m));
        }
        assert_eq!(BreakMotif::from_label("autre"), None);
    }
}
