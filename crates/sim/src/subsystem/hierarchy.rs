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

/// `a_lim` : erreur d'accélération admise sur un intrus, qui voit un point au lieu des membres
/// (lunes-et-aplatissement.md § 6.0 : le niveau déjà accepté pour un système lié).
const INTRUSION_ACCEL_LIMIT_M_PER_S2: f64 = 1.0e-11;
/// Plancher de proximité, carré de `10¹⁰ m` (§ 6.0 : un intrus à moins de 650 km/s ne passe pas du seuil au centre en un pas).
const INTRUSION_FLOOR_M2: f64 = 1.0e20;
/// Carré du facteur `10` de `d < 10 r_max` (§ 6.0 : lunes très allégées).
const INTRUSION_ORBIT_MARGIN_SQUARED: f64 = 100.0;

/// Motif d'une rupture de hiérarchie (`HierarchyBreak`, ADR-0029 § 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BreakMotif {
    /// `eps_i = 1/2 |drho_i - drho_P|^2 - (mu_P' + mu_i) / |rho_i - rho_P| >= 0` (un `eps` NaN rompt).
    Unbound,
    /// `|rho_i - rho_P| > f_H R_H`.
    HillExit,
    /// Un corps massif du global (hors B) trop proche du barycentre : à moins de `R_H`, et aussi près au sens de § 6.0 si
    /// le barycentre n'est pas lié à l'étoile ; au sens de § 6.0 seul si `R_H` est indéfini.
    Intrusion,
    /// La planète du système est retirée (EF-20, lot 1f) : événement, jamais un critère de pas.
    PlanetRemoved,
    /// La dernière lune du système est retirée (EF-20, lot 1f) : la planète seule n'est plus un système. Libellé provisoire,
    /// question ouverte au lot 1f (lunes-et-aplatissement.md § 6 ne nomme que `PlanetRemoved`).
    LastMoonRemoved,
    /// Un membre du système est rompu (deux amas), ou la planète, ou une lune à figure propre, devient un amas (EVA § 2.4).
    Disrupted,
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
            Self::Disrupted => "disrupted",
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
            "disrupted" => Some(Self::Disrupted),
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
    /// Autres lunes (indices de membre `member + 1..`, bit `m` pour le membre `m`, `m < 64`) dont le critère est vrai au même
    /// instant, par motif (D137, EF-45 : une notification par lune libérée). [`first_break`] ne rend que la première ; ces
    /// masques ne changent ni l'instant ni le motif de la rupture, donc aucune trajectoire.
    pub others: OtherBreaks,
}

/// Lunes, autres que celle de [`HierarchyBreak::member`], dont `Unbound` ou `HillExit` est vrai au même instant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OtherBreaks {
    /// Bit `m` : le membre `m` est `Unbound`.
    pub unbound: u64,
    /// Bit `m` : le membre `m` est `HillExit` (et lié).
    pub hill_exit: u64,
}

/// Réglage de la surveillance d'un sous-système.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HierarchyWatch {
    /// `f_H` ([`HILL_FRACTION`] en production).
    pub hill_fraction: f64,
    /// Indice du Soleil (primaire) dans le global ; `None` sans Soleil : `R_H` est indéfini, `HillExit` ne s'applique pas
    /// et `Intrusion` ne juge que la proximité (§ 6.0).
    pub sun: Option<usize>,
}

/// Premier critère vrai pour l'état `(pos, vel)` des membres (entrelacés, planète effective en tête, repère barycentrique du
/// système, GM `gm`), avec le global lu à l'instant du pas : `global_pos` (entrelacé, tous les corps), `global_gm`, indice du
/// barycentre `barycentre`, et `global_velocity(j)`, vitesse du corps `j` au même instant (lue seulement pour B et l'étoile,
/// et seulement si un corps est à moins de `R_H`, § 6.0). Ordre : pour chaque lune dans l'ordre, `Unbound` puis `HillExit` ;
/// enfin `Intrusion`.
#[allow(clippy::too_many_arguments)]
pub fn first_break(
    watch: &HierarchyWatch,
    gm: &[f64],
    pos: &[f64],
    vel: &[f64],
    global_pos: &[f64],
    global_gm: &[f64],
    barycentre: usize,
    global_velocity: impl Fn(usize) -> [f64; 3],
) -> Option<(BreakMotif, usize)> {
    let hill_radius = system_hill_radius(watch, gm, global_pos, global_gm, barycentre);
    for m in 1..gm.len() {
        if let Some(motif) = member_motif(watch, hill_radius, gm, pos, vel, m) {
            return Some((motif, m));
        }
    }
    let intruded = match (hill_radius, watch.sun) {
        (Some(rh), Some(star)) => intrusion_in_hill_sphere(
            rh,
            (gm, pos),
            (global_pos, global_gm),
            (barycentre, star),
            global_velocity,
        ),
        _ => intrusion_by_proximity((gm, pos), (global_pos, global_gm), barycentre),
    };
    intruded.then_some((BreakMotif::Intrusion, 0))
}

/// `|r_j - r_B|²`, `m²`.
fn squared_distance_from_barycentre(global_pos: &[f64], barycentre: usize, j: usize) -> f64 {
    let b = 3 * barycentre;
    let d = [
        global_pos[3 * j] - global_pos[b],
        global_pos[3 * j + 1] - global_pos[b + 1],
        global_pos[3 * j + 2] - global_pos[b + 2],
    ];
    d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
}

/// `Intrusion` quand `R_H` est défini (§ 6.0, points 2 et 3) : `d < R_H` ; si B n'est pas lié à l'étoile, il faut en plus que
/// le corps soit proche. L'énergie de B n'est calculée qu'au premier corps trouvé dans la sphère : pour une planète liée,
/// la réponse est celle de `d < R_H` seul, au bit près.
fn intrusion_in_hill_sphere(
    hill_radius_m: f64,
    (gm, pos): (&[f64], &[f64]),
    (global_pos, global_gm): (&[f64], &[f64]),
    (barycentre, star): (usize, usize),
    global_velocity: impl Fn(usize) -> [f64; 3],
) -> bool {
    let mut proximity: Option<Option<Proximity>> = None;
    for j in (0..global_pos.len() / 3).filter(|j| *j != barycentre) {
        let d2 = squared_distance_from_barycentre(global_pos, barycentre, j);
        if d2.sqrt() < hill_radius_m {
            // `None` : B est lié à l'étoile (ou `E` est NaN), l'ancienne règle s'applique.
            let free = proximity.get_or_insert_with(|| {
                let mu_s: f64 = gm.iter().sum();
                let (vb, vs) = (global_velocity(barycentre), global_velocity(star));
                let v = [vb[0] - vs[0], vb[1] - vs[1], vb[2] - vs[2]];
                let distance =
                    squared_distance_from_barycentre(global_pos, barycentre, star).sqrt();
                let energy = 0.5 * (v[0] * v[0] + v[1] * v[1] + v[2] * v[2])
                    - (mu_s + global_gm[star]) / distance;
                (energy >= 0.0).then(|| Proximity::of(gm, pos))
            });
            if free
                .as_ref()
                .is_none_or(|p| p.is_near(d2, global_gm.get(j).copied().unwrap_or(0.0)))
            {
                return true;
            }
        }
    }
    false
}

/// `Intrusion` quand `R_H` est indéfini (§ 6.0, point 4) : la proximité seule.
fn intrusion_by_proximity(
    (gm, pos): (&[f64], &[f64]),
    (global_pos, global_gm): (&[f64], &[f64]),
    barycentre: usize,
) -> bool {
    let n = global_pos.len() / 3;
    if barycentre >= n {
        return false;
    }
    let proximity = Proximity::of(gm, pos);
    (0..n).filter(|j| *j != barycentre).any(|j| {
        let d2 = squared_distance_from_barycentre(global_pos, barycentre, j);
        proximity.is_near(d2, global_gm.get(j).copied().unwrap_or(0.0))
    })
}

/// `proche(j)` de § 6.0 : grandeurs du système, sommées dans l'ordre des membres.
struct Proximity {
    /// `mu_S`, `m³ s⁻²`.
    mu_system: f64,
    /// `Q = Σ_lunes mu_i |rho_i - rho_P|²`, `m⁵ s⁻²`.
    quadrupole: f64,
    /// `r_max²`, `m²`.
    r_max_squared: f64,
}

impl Proximity {
    fn of(gm: &[f64], pos: &[f64]) -> Self {
        let mut out = Self {
            mu_system: gm.iter().sum(),
            quadrupole: 0.0,
            r_max_squared: 0.0,
        };
        for m in 1..gm.len() {
            let r = [
                pos[3 * m] - pos[0],
                pos[3 * m + 1] - pos[1],
                pos[3 * m + 2] - pos[2],
            ];
            let r2 = r[0] * r[0] + r[1] * r[1] + r[2] * r[2];
            out.quadrupole += gm[m] * r2;
            out.r_max_squared = out.r_max_squared.max(r2);
        }
        out
    }

    /// `d⁴ a_lim mu_S < 3 Q max(mu_S, mu_j)` ou `d < 10 r_max` ou `d < 10¹⁰ m`, sur `d²`, sans racine.
    fn is_near(&self, d_squared: f64, mu_j: f64) -> bool {
        let d4 = d_squared * d_squared;
        d4 * INTRUSION_ACCEL_LIMIT_M_PER_S2 * self.mu_system
            < 3.0 * self.quadrupole * self.mu_system.max(mu_j)
            || d_squared < INTRUSION_ORBIT_MARGIN_SQUARED * self.r_max_squared
            || d_squared < INTRUSION_FLOOR_M2
    }
}

/// Les lunes `member + 1..` dont `Unbound` ou `HillExit` est vrai, pour le même état que [`first_break`] (mêmes arguments, même
/// critère, même code) : D137, une notification par lune libérée au même instant. Lecture seule.
#[allow(clippy::too_many_arguments)]
pub fn other_breaks(
    watch: &HierarchyWatch,
    gm: &[f64],
    pos: &[f64],
    vel: &[f64],
    global_pos: &[f64],
    global_gm: &[f64],
    barycentre: usize,
    member: usize,
) -> OtherBreaks {
    let hill_radius = system_hill_radius(watch, gm, global_pos, global_gm, barycentre);
    let mut others = OtherBreaks::default();
    for m in (member + 1)..gm.len().min(64) {
        match member_motif(watch, hill_radius, gm, pos, vel, m) {
            Some(BreakMotif::Unbound) => others.unbound |= 1 << m,
            Some(BreakMotif::HillExit) => others.hill_exit |= 1 << m,
            _ => {}
        }
    }
    others
}

/// `R_H = |r_B - r_sun| (mu_S / 3 mu_sun)^(1/3)` du système (`mu_S` = somme des GM de `gm`), `None` sans Soleil, hors du global ou
/// pour un rapport de GM nul, négatif ou non fini.
fn system_hill_radius(
    watch: &HierarchyWatch,
    gm: &[f64],
    global_pos: &[f64],
    global_gm: &[f64],
    barycentre: usize,
) -> Option<f64> {
    watch.sun.and_then(|s| {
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
        hill_radius_m(distance, mu_s, global_gm[s])
    })
}

/// `distance (mu_s / 3 mu_sun)^(1/3)` ; `None` si le rapport n'est pas fini et > 0 (un GM nul ou NaN rend `R_H` indéfini).
fn hill_radius_m(
    distance_to_sun_m: f64,
    mu_system_m3_per_s2: f64,
    mu_sun_m3_per_s2: f64,
) -> Option<f64> {
    let ratio = mu_system_m3_per_s2 / (3.0 * mu_sun_m3_per_s2);
    // `!(x > 0)` : un GM nul ou NaN rend R_H indéfini (pas de critère de Hill).
    ratio
        .is_finite()
        .then_some(ratio)
        .filter(|r| *r > 0.0)
        .map(|r| distance_to_sun_m * det_math::pow(r, 1.0 / 3.0))
}

/// Critère de la lune `m` (`Unbound` puis `HillExit`) pour l'état `(pos, vel)` des membres (planète en tête).
fn member_motif(
    watch: &HierarchyWatch,
    hill_radius: Option<f64>,
    gm: &[f64],
    pos: &[f64],
    vel: &[f64],
    m: usize,
) -> Option<BreakMotif> {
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
    couple_motif(watch.hill_fraction, hill_radius, gm[0], gm[m], r, v)
}

/// Le critère de § 6 pour une lune de position `r` et de vitesse `v` relatives à sa planète : énergie osculatrice à deux corps
/// `eps = |v|^2 / 2 - (mu_p + mu_m) / |r|` (un `eps` NaN rompt), puis sortie de la sphère de Hill.
fn couple_motif(
    hill_fraction: f64,
    hill_radius: Option<f64>,
    mu_planet: f64,
    mu_moon: f64,
    r: [f64; 3],
    v: [f64; 3],
) -> Option<BreakMotif> {
    let distance = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt();
    let energy = 0.5 * (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]) - (mu_planet + mu_moon) / distance;
    // Écrit en positif : un `eps` NaN rompt (lunes-et-aplatissement.md § 6).
    let bound = energy < 0.0;
    if !bound {
        return Some(BreakMotif::Unbound);
    }
    if hill_radius.is_some_and(|rh| distance > hill_fraction * rh) {
        return Some(BreakMotif::HillExit);
    }
    None
}

/// Critère de lune non liée (EF-45, D137) d'un COUPLE planète–lune du global, hors sous-système : celui de § 6 ([`couple_motif`]),
/// sur les états absolus `(position, vitesse, GM)` de la planète et de la lune. `R_H` est celui du couple : `r_B` est son
/// barycentre (pondéré par les GM), `mu_S = mu_p + mu_m` ; `sun` = `(position, GM)` du Soleil (`None` : pas de critère de Hill).
pub fn couple_break(
    hill_fraction: f64,
    sun: Option<([f64; 3], f64)>,
    planet: ([f64; 3], [f64; 3], f64),
    moon: ([f64; 3], [f64; 3], f64),
) -> Option<BreakMotif> {
    let (rp, vp, mu_p) = planet;
    let (rm, vm, mu_m) = moon;
    let mu_s = mu_p + mu_m;
    let hill_radius = sun.and_then(|(r_sun, mu_sun)| {
        let b: [f64; 3] = std::array::from_fn(|c| (mu_p * rp[c] + mu_m * rm[c]) / mu_s);
        let d = [b[0] - r_sun[0], b[1] - r_sun[1], b[2] - r_sun[2]];
        let distance = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        hill_radius_m(distance, mu_s, mu_sun)
    });
    let r = [rm[0] - rp[0], rm[1] - rp[1], rm[2] - rp[2]];
    let v = [vm[0] - vp[0], vm[1] - vp[1], vm[2] - vp[2]];
    couple_motif(hill_fraction, hill_radius, mu_p, mu_m, r, v)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MU_JUPITER: f64 = 1.2668653e17;
    const MU_IO: f64 = 5.96e12;
    const MU_SUN: f64 = 1.3271244e20;

    /// Global immobile : le système est lié à l'étoile.
    fn at_rest(_: usize) -> [f64; 3] {
        [0.0; 3]
    }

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
            first_break(&watch(), &gm, &pos, &vel, &gpos, &global_gm, 1, at_rest),
            None
        );
    }

    #[test]
    fn the_escape_speed_is_unbound_and_the_strict_inequality_breaks_at_zero_energy() {
        let (gm, pos, vel, gpos) = scene(2.0_f64.sqrt() * 1.0001, 4.2e8);
        let global_gm = [MU_SUN, MU_JUPITER + MU_IO];
        assert_eq!(
            first_break(&watch(), &gm, &pos, &vel, &gpos, &global_gm, 1, at_rest),
            Some((BreakMotif::Unbound, 1))
        );
        // Un `eps` NaN rompt aussi (lunes-et-aplatissement.md § 6).
        let mut vel_nan = vel.clone();
        vel_nan[4] = f64::NAN;
        assert_eq!(
            first_break(&watch(), &gm, &pos, &vel_nan, &gpos, &global_gm, 1, at_rest),
            Some((BreakMotif::Unbound, 1))
        );
    }

    #[test]
    fn a_bound_moon_beyond_half_the_hill_radius_exits_the_hill_sphere() {
        // R_H(Jupiter, 5,2 au) = 0,355 au = 5,3e10 m ; 0,5 R_H = 2,7e10 m : orbite liée circulaire à 3e10 m.
        let (gm, pos, vel, gpos) = scene(1.0, 3.0e10);
        let global_gm = [MU_SUN, MU_JUPITER + MU_IO];
        assert_eq!(
            first_break(&watch(), &gm, &pos, &vel, &gpos, &global_gm, 1, at_rest),
            Some((BreakMotif::HillExit, 1))
        );
        // Sans Soleil : pas de rayon de Hill, la même lune reste liée. L'ancien astre central, devenu un corps du global comme
        // un autre, est écarté à 100 au : à 5,2 au il serait proche (§ 6.0, `R_E` de cette orbite très large).
        let mut gpos = gpos;
        gpos[3] = 100.0 * 1.495978707e11;
        let no_sun = HierarchyWatch {
            sun: None,
            ..watch()
        };
        assert_eq!(
            first_break(&no_sun, &gm, &pos, &vel, &gpos, &global_gm, 1, at_rest),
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
            first_break(&watch(), &gm, &pos, &vel, &gpos, &global_gm, 1, at_rest),
            Some((BreakMotif::Intrusion, 0))
        );
    }

    #[test]
    fn the_other_moons_freed_at_the_same_state_are_listed_by_motif() {
        // Planète + trois lunes : la 1 et la 3 à la vitesse de libération, la 2 liée sur orbite circulaire.
        let gm = [MU_JUPITER, MU_IO, MU_IO, MU_IO];
        let d = 4.2e8;
        let v_circ = (MU_JUPITER / d).sqrt();
        let au = 1.495978707e11;
        let pos = vec![0.0, 0.0, 0.0, d, 0.0, 0.0, 0.0, d, 0.0, -d, 0.0, 0.0];
        let vel = vec![
            0.0,
            0.0,
            0.0,
            0.0,
            2.0 * v_circ,
            0.0,
            -v_circ,
            0.0,
            0.0,
            0.0,
            -2.0 * v_circ,
            0.0,
        ];
        let global_pos = [0.0, 0.0, 0.0, 5.2 * au, 0.0, 0.0];
        let global_gm = [MU_SUN, MU_JUPITER + 3.0 * MU_IO];
        let args = (&gm[..], &pos[..], &vel[..], &global_pos[..], &global_gm[..]);
        assert_eq!(
            first_break(&watch(), args.0, args.1, args.2, args.3, args.4, 1, at_rest),
            Some((BreakMotif::Unbound, 1))
        );
        let others = other_breaks(&watch(), args.0, args.1, args.2, args.3, args.4, 1, 1);
        assert_eq!(
            others.unbound,
            1 << 3,
            "la lune 3 est libérée, la 2 est liée"
        );
        assert_eq!(others.hill_exit, 0);
        // Aucune autre lune après la dernière.
        let none = other_breaks(&watch(), args.0, args.1, args.2, args.3, args.4, 1, 3);
        assert_eq!(none, OtherBreaks::default());
    }

    #[test]
    fn a_couple_uses_the_same_criterion_as_a_system_member() {
        // Terre-Lune : orbite circulaire à 3,844e8 m, Soleil à 1 au (GM de DE440, ordre de grandeur de la scène).
        let (mu_e, mu_m): (f64, f64) = (3.986004e14, 4.9028e12);
        let d: f64 = 3.844e8;
        let au = 1.495978707e11;
        let v_rel = ((mu_e + mu_m) / d).sqrt();
        let sun = Some(([0.0; 3], MU_SUN));
        let earth = ([au, 0.0, 0.0], [0.0, 29_780.0, 0.0], mu_e);
        let moon_at = |factor: f64| {
            (
                [au + d, 0.0, 0.0],
                [0.0, 29_780.0 + factor * v_rel, 0.0],
                mu_m,
            )
        };
        let call = |factor: f64, sun| couple_break(HILL_FRACTION, sun, earth, moon_at(factor));
        assert_eq!(call(1.0, sun), None, "orbite liée, à 0,26 R_H");
        assert_eq!(
            call(2.0_f64.sqrt() * 1.0001, sun),
            Some(BreakMotif::Unbound)
        );
        assert_eq!(
            call(f64::NAN, sun),
            Some(BreakMotif::Unbound),
            "eps NaN rompt"
        );
        // Même résultat que `first_break` sur le même état relatif (même énergie).
        let gm = vec![mu_e, mu_m];
        let pos = vec![au, 0.0, 0.0, au + d, 0.0, 0.0];
        let vel = vec![0.0, 29_780.0, 0.0, 0.0, 29_780.0 + 1.5 * v_rel, 0.0];
        let global_pos = vec![0.0, 0.0, 0.0, au, 0.0, 0.0];
        let global_gm = [MU_SUN, mu_e + mu_m];
        assert_eq!(
            first_break(
                &watch(),
                &gm,
                &pos,
                &vel,
                &global_pos,
                &global_gm,
                1,
                at_rest
            ),
            call(1.5, sun).map(|m| (m, 1))
        );
        // Orbite liée mais au-delà de 0,5 R_H (R_H = 1,5e9 m) : sortie de la sphère de Hill, sans Soleil elle reste liée.
        let far = |sun| {
            let d_far = 9.0e8;
            let v = ((mu_e + mu_m) / d_far).sqrt();
            couple_break(
                HILL_FRACTION,
                sun,
                earth,
                ([au + d_far, 0.0, 0.0], [0.0, 29_780.0 + v, 0.0], mu_m),
            )
        };
        assert_eq!(far(sun), Some(BreakMotif::HillExit));
        assert_eq!(far(None), None);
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
