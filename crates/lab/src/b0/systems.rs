//! Les cinq sous-systèmes du banc B0 : constantes (GM, zonaux, figure, `R_PB`) et construction des conditions initiales
//! selon `docs/physics/lunes-et-aplatissement.md` § 4.1.
//!
//! Sources des constantes : `docs/physics/constantes.md` § « Corps d'E1.2 » (GM des éphémérides de satellites JUP365,
//! SAT441, URA182, NEP098, PLU060 ; zonaux et rayons de référence de la même éphéméride ; figure des Galiléennes de
//! JUP365 ; pôles IAU 2015 dans `pandora_sim::subsystem::pole`) et `lunes-et-aplatissement.md` § 5.1 (`R_PB`). Aucune
//! valeur n'est de mémoire : chacune est copiée de ces documents.

use std::sync::Arc;

use pandora_sim::constants::AU_M;
use pandora_sim::subsystem::{PoleModel, SubsystemInit, SystemModel};
use pandora_sim::testmass::{MemberOrbit, PbSystem};

use super::data::{Horizons, T0_TDB_S, Target};

/// km^3/s^2 vers m^3/s^2.
const KM3_TO_M3: f64 = 1.0e9;

/// Une lune de Galiléenne : numéro NAIF, rayon équatorial (km), J2, C22 (JUP365 `S#RADEQ`, `S#J2`, `S#C22`).
type Figure = (u32, f64, f64, f64);

/// Constantes d'un système.
#[derive(Debug, Clone, Copy)]
pub struct SystemSource {
    pub name: &'static str,
    /// Numéro NAIF du barycentre du système (5 à 9).
    pub barycentre: u32,
    /// Indice du barycentre dans le global d'E1.1.
    pub global_index: usize,
    /// GM de la planète seule, km^3/s^2.
    pub planet_gm_km3: f64,
    /// Numéro NAIF de la planète.
    pub planet: u32,
    /// Lunes membres (NAIF, GM km^3/s^2), dans l'ordre de `validation.md`.
    pub members: &'static [(u32, f64)],
    /// Lunes repliées dans la planète (NAIF, GM km^3/s^2).
    pub folded: &'static [(u32, f64)],
    pub r_ref_km: f64,
    pub j2: f64,
    pub j4: f64,
    pub pole: PoleModel,
    /// `R_PB` retenu, au (lunes-et-aplatissement.md § 5.1).
    pub r_pb_au: f64,
    /// Plancher de distance du plafond de pas `0,1 R_H` (au ; valeurs 2026 de lunes-et-aplatissement.md § 5.1).
    pub d_floor_au: f64,
    /// Figure propre des Galiléennes (§ 3.4).
    pub figure: &'static [Figure],
}

/// Les cinq systèmes, dans l'ordre des barycentres (l'ordre du hachage D7, ADR-0029 § 3).
pub const SYSTEMS: [SystemSource; 5] = [
    SystemSource {
        name: "Jupiter",
        barycentre: 5,
        global_index: 6,
        planet: 599,
        planet_gm_km3: 1.266865319003704e8,
        members: &[
            (501, 5959.915466180539),
            (502, 3202.712099607295),
            (503, 9887.832752719638),
            (504, 7179.283402579837),
        ],
        folded: &[
            (505, 0.1645634534798259),
            (514, 0.030148),
            (515, 0.000139),
            (516, 0.002501),
        ],
        r_ref_km: 71_492.0,
        j2: 1.46965063e-2,
        j4: -5.866085e-4,
        pole: PoleModel::JUPITER,
        r_pb_au: 1.31,
        d_floor_au: 0.0356,
        figure: &[
            (501, 1829.4, 1.8236e-3, 5.497e-4),
            (502, 1562.6, 4.389e-4, 1.324e-4),
            (503, 2631.2, 1.335e-4, 4.0e-5),
            (504, 2410.3, 3.66e-5, 1.0e-5),
        ],
    },
    SystemSource {
        name: "Saturne",
        barycentre: 6,
        global_index: 7,
        planet_gm_km3: 3.793120623436167e7,
        planet: 699,
        members: &[(606, 8978.137095521046)],
        folded: &[
            (601, 2.503488768152587),
            (602, 7.210366688598896),
            (603, 41.21352885489587),
            (604, 73.11607172482067),
            (605, 153.9417519146563),
            (612, 0.0004757419551776972),
        ],
        r_ref_km: 60_330.0,
        j2: 1.629061510215236e-2,
        j4: -9.351185734877162e-4,
        pole: PoleModel::SATURN,
        r_pb_au: 0.98,
        d_floor_au: 0.0435,
        figure: &[],
    },
    SystemSource {
        name: "Uranus",
        barycentre: 7,
        global_index: 8,
        planet_gm_km3: 5.793950610340896e6,
        planet: 799,
        members: &[
            (705, 4.10552724118156),
            (701, 83.43074677282458),
            (702, 85.40300422326412),
            (703, 222.8006351879754),
            (704, 214.2098399407347),
        ],
        folded: &[(715, 0.1275)],
        r_ref_km: 25_559.0,
        j2: 3.508966976546036e-3,
        j4: -3.579347133056984e-5,
        pole: PoleModel::URANUS,
        r_pb_au: 0.31,
        d_floor_au: 0.0476,
        figure: &[],
    },
    SystemSource {
        name: "Neptune",
        barycentre: 8,
        global_index: 9,
        planet_gm_km3: 6.835099968446816e6,
        planet: 899,
        members: &[(801, 1428.495462910464)],
        folded: &[
            (803, 0.008530281246540886),
            (804, 0.0235887319799217),
            (805, 0.1167318403814998),
            (806, 0.189898503906069),
            (807, 0.2548437405693583),
            (808, 2.583422379120727),
        ],
        r_ref_km: 24_764.0,
        j2: 3.536205996177839e-3,
        j4: -3.595236402334314e-5,
        pole: PoleModel::NEPTUNE,
        r_pb_au: 0.33,
        d_floor_au: 0.0771,
        figure: &[],
    },
    SystemSource {
        name: "Pluton",
        barycentre: 9,
        global_index: 10,
        planet_gm_km3: 869.3261226311508,
        planet: 999,
        members: &[(901, 106.1011388236118)],
        folded: &[],
        r_ref_km: 1.0,
        j2: 0.0,
        j4: 0.0,
        pole: PoleModel::PLUTO,
        r_pb_au: 0.040,
        d_floor_au: 0.0048,
        figure: &[],
    },
];

/// Un système construit : modèle, conditions initiales, paramètres P-B, et grandeurs de contrôle.
#[derive(Debug, Clone)]
pub struct SystemBuild {
    pub source: SystemSource,
    pub model: Arc<SystemModel>,
    pub init: SubsystemInit,
    pub pb: PbSystem,
    /// `mu_S`, somme des GM simulés (planète, repliées, membres), m^3/s^2 : le GM du barycentre dans le global.
    pub mu_system_m3_per_s2: f64,
    /// `Delta J2`, `Delta J4` des repliées retenues (§ 3.5).
    #[allow(dead_code)] // lu par les tests (Delta J_n du § 3.5)
    pub delta_j2: f64,
    #[allow(dead_code)] // lu par les tests
    pub delta_j4: f64,
    /// NAIF des repliées entrées dans `Delta J_n`.
    #[allow(dead_code)] // lu par les tests
    pub delta_j_folded: Vec<u32>,
    /// Vecteurs `w_k` de Horizons à T0 (planète effective d'abord, puis les membres) : états relatifs au barycentre `b`.
    #[allow(dead_code)] // lu par les tests
    pub planet_effective_w: [f64; 6],
}

fn target(group: &std::collections::BTreeMap<u32, Target>, naif: u32) -> Result<&Target, String> {
    group
        .get(&naif)
        .ok_or_else(|| format!("Horizons : corps {naif} absent"))
}

fn osculating_semi_major_axis(rel: [f64; 6], mu: f64) -> f64 {
    let r = (rel[0] * rel[0] + rel[1] * rel[1] + rel[2] * rel[2]).sqrt();
    let v2 = rel[3] * rel[3] + rel[4] * rel[4] + rel[5] * rel[5];
    1.0 / (2.0 / r - v2 / mu)
}

/// `Delta J2` et `Delta J4` des lunes repliées (§ 3.5), avec la condition d'emploi `a_f <= 0,5 r_min`.
fn folded_zonals(
    src: &SystemSource,
    planet_w: [f64; 6],
    member_w: &[[f64; 6]],
    folded_w: &[(u32, f64, [f64; 6])],
) -> (f64, f64, Vec<u32>) {
    let mu_p = src.planet_gm_km3 * KM3_TO_M3;
    let r_ref = src.r_ref_km * 1.0e3;
    let r_min = member_w
        .iter()
        .map(|w| {
            let d = [w[0] - planet_w[0], w[1] - planet_w[1], w[2] - planet_w[2]];
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
        })
        .fold(f64::INFINITY, f64::min);
    let (mut dj2, mut dj4, mut used) = (0.0, 0.0, Vec::new());
    for (naif, gm_km3, w) in folded_w {
        let rel = std::array::from_fn(|c| w[c] - planet_w[c]);
        let a_f = osculating_semi_major_axis(rel, mu_p + gm_km3 * KM3_TO_M3);
        if a_f <= 0.5 * r_min {
            let ratio = gm_km3 * KM3_TO_M3 / mu_p;
            let x = a_f / r_ref;
            dj2 += ratio / 2.0 * x * x;
            dj4 -= 3.0 * ratio / 8.0 * x * x * x * x;
            used.push(*naif);
        }
    }
    (dj2, dj4, used)
}

/// Construit le système `src` à T0 (lunes-et-aplatissement.md § 4.1).
///
/// # Errors
/// Corps absent des données Horizons.
pub fn build_system(src: &SystemSource, horizons: &Horizons) -> Result<SystemBuild, String> {
    let members_h = horizons
        .members
        .get(&src.barycentre)
        .ok_or("Horizons : système absent")?;
    let folded_h = horizons
        .folded
        .get(&src.barycentre)
        .ok_or("Horizons : repliées absentes")?;
    let w0 = |t: &Target| t.states[0];
    let planet_w = w0(target(members_h, src.planet)?);
    let member_w: Vec<[f64; 6]> = src
        .members
        .iter()
        .map(|(n, _)| target(members_h, *n).map(w0))
        .collect::<Result<_, _>>()?;
    let folded_w: Vec<(u32, f64, [f64; 6])> = src
        .folded
        .iter()
        .map(|(n, g)| target(folded_h, *n).map(|t| (*n, *g, w0(t))))
        .collect::<Result<_, _>>()?;

    // 1. Planète effective : mu_P' = mu_P + sum mu_f ; w_P' pondéré (ordre des numéros NAIF, celui de la table).
    let mu_p = src.planet_gm_km3 * KM3_TO_M3;
    let mut mu_eff = mu_p;
    let mut weighted = planet_w.map(|x| x * mu_p);
    for (_, g, w) in &folded_w {
        let mu_f = g * KM3_TO_M3;
        mu_eff += mu_f;
        for c in 0..6 {
            weighted[c] += mu_f * w[c];
        }
    }
    let planet_eff_w = weighted.map(|x| x / mu_eff);
    // 2. Centroïde c = (mu_P' w_P' + sum mu_m w_m) / mu_S.
    let mut gm = vec![mu_eff];
    let mut mu_s = mu_eff;
    let mut centroid = planet_eff_w.map(|x| x * mu_eff);
    for ((_, g), w) in src.members.iter().zip(&member_w) {
        let mu_m = g * KM3_TO_M3;
        gm.push(mu_m);
        mu_s += mu_m;
        for c in 0..6 {
            centroid[c] += mu_m * w[c];
        }
    }
    let centroid = centroid.map(|x| x / mu_s);
    // 3. rho_k = w_k - c.
    let rel = |w: [f64; 6]| -> ([f64; 3], [f64; 3]) {
        (
            [w[0] - centroid[0], w[1] - centroid[1], w[2] - centroid[2]],
            [w[3] - centroid[3], w[4] - centroid[4], w[5] - centroid[5]],
        )
    };
    let (mut rho, mut drho) = (Vec::new(), Vec::new());
    for w in std::iter::once(planet_eff_w).chain(member_w.iter().copied()) {
        let (r, v) = rel(w);
        rho.push(r);
        drho.push(v);
    }

    let (dj2, dj4, delta_used) = folded_zonals(src, planet_w, &member_w, &folded_w);
    let mut figure_k = vec![0.0; gm.len()];
    for (slot, (naif, _)) in src.members.iter().enumerate() {
        if let Some((_, r_km, j2s, c22)) = src.figure.iter().find(|f| f.0 == *naif) {
            figure_k[slot + 1] = (r_km * 1.0e3) * (r_km * 1.0e3) * (j2s / 2.0 + 3.0 * c22);
        }
    }
    let model = Arc::new(SystemModel {
        name: src.name.to_owned(),
        mu_planet_alone_m3_per_s2: mu_p,
        r_ref_m: src.r_ref_km * 1.0e3,
        j2_members: src.j2 + dj2,
        j4_members: src.j4 + dj4,
        j2_test_masses: src.j2,
        j4_test_masses: src.j4,
        pole: src.pole,
        figure_k_m2: figure_k,
        planet_1pn: true,
    });
    // Orbites osculatrices des membres autour de la planète effective à T0 (plafond de pas intérieur, D118).
    let member_orbits: Vec<MemberOrbit> = (0..gm.len())
        .map(|m| {
            if m == 0 {
                return MemberOrbit {
                    a_m: 0.0,
                    eccentricity: 0.0,
                    period_s: 0.0,
                    // Planète effective : rayon de référence (contact et limiteur sous `R_PB`).
                    radius_m: src.r_ref_km * 1.0e3,
                };
            }
            let r: [f64; 3] = std::array::from_fn(|c| rho[m][c] - rho[0][c]);
            let v: [f64; 3] = std::array::from_fn(|c| drho[m][c] - drho[0][c]);
            let mu = gm[0] + gm[m];
            let d = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt();
            let energy = 0.5 * (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]) - mu / d;
            let a = -mu / (2.0 * energy);
            let h = [
                r[1] * v[2] - r[2] * v[1],
                r[2] * v[0] - r[0] * v[2],
                r[0] * v[1] - r[1] * v[0],
            ];
            let h2 = h[0] * h[0] + h[1] * h[1] + h[2] * h[2];
            let naif = src.members[m - 1].0;
            MemberOrbit {
                a_m: a,
                eccentricity: (1.0 + 2.0 * energy * h2 / (mu * mu)).max(0.0).sqrt(),
                // Non liée (energie >= 0) : NaN, sautée par le plafond.
                period_s: if energy < 0.0 {
                    std::f64::consts::TAU * (a * a * a / mu).sqrt()
                } else {
                    f64::NAN
                },
                radius_m: src
                    .figure
                    .iter()
                    .find(|f| f.0 == naif)
                    .map_or(0.0, |f| f.1 * 1.0e3),
            }
        })
        .collect();
    // Quadripôle moyen de la piste (b) : lunes repliées (toutes) et portée `R_far` (§ 5.3).
    let folded_quadrupole: f64 = folded_w
        .iter()
        .map(|(_, gm_km3, w)| {
            let rel = std::array::from_fn(|c| w[c] - planet_w[c]);
            let mu_f = gm_km3 * KM3_TO_M3;
            let a_f = osculating_semi_major_axis(rel, mu_p + mu_f);
            if a_f.is_finite() && a_f > 0.0 {
                0.5 * mu_f * a_f * a_f
            } else {
                0.0
            }
        })
        .sum();
    let q_tot: f64 = mu_p * src.j2 * (src.r_ref_km * 1.0e3).powi(2)
        + folded_quadrupole
        + (1..gm.len())
            .map(|m| {
                let o = &member_orbits[m];
                if o.period_s.is_nan() {
                    0.0
                } else {
                    0.5 * (gm[0] * gm[m] / (gm[0] + gm[m])) * o.a_m * o.a_m
                }
            })
            .sum::<f64>();
    let pb = PbSystem {
        barycentre: src.global_index,
        r_pb_m: src.r_pb_au * AU_M,
        member_gm_m3_per_s2: gm.clone(),
        mu_planet_alone_m3_per_s2: mu_p,
        r_ref_m: src.r_ref_km * 1.0e3,
        j2: src.j2,
        j4: src.j4,
        pole: src.pole,
        member_orbits,
        d_floor_m: src.d_floor_au * AU_M,
        folded_quadrupole_m5_per_s2: folded_quadrupole,
        r_far_m: (3.0 * q_tot / 1.0e-15).powf(0.25),
    };
    let init = SubsystemInit {
        model: Arc::clone(&model),
        barycentre: src.global_index,
        gm_m3_per_s2: gm,
        rho_m: rho,
        drho_m_per_s: drho,
        t0_tdb_s: T0_TDB_S,
        eps: pandora_sim::constants::DEFAULT_EPS,
    };
    Ok(SystemBuild {
        source: *src,
        model,
        init,
        pb,
        mu_system_m3_per_s2: mu_s,
        delta_j2: dj2,
        delta_j4: dj4,
        delta_j_folded: delta_used,
        planet_effective_w: planet_eff_w,
    })
}

/// Les cinq systèmes construits.
///
/// # Errors
/// Voir [`build_system`].
pub fn build_all(horizons: &Horizons) -> Result<Vec<SystemBuild>, String> {
    SYSTEMS.iter().map(|s| build_system(s, horizons)).collect()
}

#[cfg(test)]
mod tests {
    use super::super::data::load_horizons;
    use super::*;

    fn builds() -> Vec<SystemBuild> {
        build_all(&load_horizons().unwrap()).unwrap()
    }

    /// Plus grande puissance de deux de jours <= `cap_s`, plafonnée à 32 j (D61).
    fn floor_days(cap_s: f64) -> f64 {
        let mut d = 32.0;
        while d * 86_400.0 > cap_s {
            d *= 0.5;
        }
        d
    }

    /// Valeurs de contrôle du plafond de pas intérieur `dt_in` (D118, lunes-et-aplatissement.md § 5.1).
    #[test]
    fn inner_step_cap_matches_the_documented_values() {
        let b = builds();
        let at = |name: &str, au: f64| {
            let sys = b.iter().find(|x| x.source.name == name).unwrap();
            floor_days(sys.pb.inner_step_cap_s(au * AU_M))
        };
        for au in [1.0, 1.31] {
            assert_eq!(at("Jupiter", au), 4.0, "{au}");
        }
        for au in [0.3, 0.65] {
            assert_eq!(at("Jupiter", au), 2.0, "{au}");
        }
        for au in [0.05, 0.1] {
            assert_eq!(at("Jupiter", au), 1.0, "{au}");
        }
        assert_eq!(at("Saturne", 0.97), 16.0);
        assert_eq!(at("Saturne", 0.3), 8.0);
        assert_eq!(at("Saturne", 0.65), 8.0);
        let r_pb = |n: &str| {
            b.iter()
                .find(|x| x.source.name == n)
                .unwrap()
                .source
                .r_pb_au
        };
        assert_eq!(at("Uranus", r_pb("Uranus")), 4.0);
        assert_eq!(at("Neptune", r_pb("Neptune")), 4.0);
        assert_eq!(at("Pluton", r_pb("Pluton")), 8.0);
    }

    #[test]
    fn system_gm_sums_match_the_documented_values() {
        // constantes.md : mu_S de JUP365, calcul pour SAT441, URA182, NEP098, calcul pour PLU060.
        let expected = [
            (1.267127618414429e8, 1e-12),
            (3.794046235714e7, 1e-9),
            (5.794560687594262e6, 1e-12),
            (6.836531640925204e6, 1e-12),
            (975.4272615, 1e-9),
        ];
        for (b, (km3, tol)) in builds().iter().zip(expected) {
            let rel = b.mu_system_m3_per_s2 / (km3 * KM3_TO_M3) - 1.0;
            assert!(rel.abs() < tol, "{} : {rel:e}", b.source.name);
        }
    }

    #[test]
    fn barycentre_is_at_the_origin_to_four_ulps_tol_60() {
        for b in builds() {
            let gm = &b.init.gm_m3_per_s2;
            for (set, label) in [
                (&b.init.rho_m, "position"),
                (&b.init.drho_m_per_s, "vitesse"),
            ] {
                for c in 0..3 {
                    let sum: f64 = gm.iter().zip(set).map(|(g, r)| g * r[c]).sum();
                    let biggest = set.iter().map(|r| r[c].abs()).fold(0.0, f64::max);
                    let ulp = f64::EPSILON * biggest;
                    assert!(
                        sum.abs() / b.mu_system_m3_per_s2 <= 4.0 * ulp,
                        "{} {label} {c} : {:e} > {:e}",
                        b.source.name,
                        sum.abs() / b.mu_system_m3_per_s2,
                        4.0 * ulp
                    );
                }
            }
        }
    }

    #[test]
    fn planetocentric_vectors_are_those_of_horizons_tol_61() {
        let h = load_horizons().unwrap();
        for b in builds() {
            let group = &h.members[&b.source.barycentre];
            for (k, (naif, _)) in b.source.members.iter().enumerate() {
                let w = group[naif].states[0];
                let pw = b.planet_effective_w;
                let expected = [w[0] - pw[0], w[1] - pw[1], w[2] - pw[2]];
                let got = [
                    b.init.rho_m[k + 1][0] - b.init.rho_m[0][0],
                    b.init.rho_m[k + 1][1] - b.init.rho_m[0][1],
                    b.init.rho_m[k + 1][2] - b.init.rho_m[0][2],
                ];
                for c in 0..3 {
                    assert!(
                        (got[c] - expected[c]).abs() < 1e-6,
                        "{} {naif}",
                        b.source.name
                    );
                }
            }
        }
    }

    #[test]
    fn saturn_folded_moons_give_the_documented_delta_j() {
        let b = &builds()[1];
        // lunes-et-aplatissement.md § 3.5 : Delta J2 = 2,076e-4, Delta J4 = -1,024e-2 (états du 2026-01-01).
        assert!((b.delta_j2 / 2.076e-4 - 1.0).abs() < 0.02, "{}", b.delta_j2);
        assert!(
            (b.delta_j4 / -1.024e-2 - 1.0).abs() < 0.02,
            "{}",
            b.delta_j4
        );
        assert_eq!(b.delta_j_folded, [601, 602, 603, 604, 605, 612]);
    }

    #[test]
    fn puck_is_folded_into_uranus_gm_without_a_delta_j() {
        let b = &builds()[2];
        assert!(b.delta_j_folded.is_empty());
        assert_eq!(b.delta_j2, 0.0);
        assert_eq!(b.init.gm_m3_per_s2.len(), 6);
        assert_eq!(
            b.init.gm_m3_per_s2[0],
            (5.793950610340896e6 + 0.1275) * KM3_TO_M3
        );
    }

    #[test]
    fn r_pb_table_agrees_with_the_quadrupole_definition() {
        // R_PB = (3 Q / a_lim)^(1/4), Q = sum mu_m a_m^2 + mu_P J2 R_ref^2, a_lim = 1e-13 m s^-2 (§ 5.1).
        let expected_au = [1.307, 0.972, 0.301, 0.329, 0.0395];
        for (b, want) in builds().iter().zip(expected_au) {
            let mut q = b.source.planet_gm_km3
                * KM3_TO_M3
                * b.source.j2
                * (b.source.r_ref_km * 1e3).powi(2);
            for k in 1..b.init.gm_m3_per_s2.len() {
                let d = [
                    b.init.rho_m[k][0] - b.init.rho_m[0][0],
                    b.init.rho_m[k][1] - b.init.rho_m[0][1],
                    b.init.rho_m[k][2] - b.init.rho_m[0][2],
                ];
                q += b.init.gm_m3_per_s2[k] * (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]);
            }
            let r_pb_au = (3.0 * q / 1.0e-13).powf(0.25) / AU_M;
            assert!(
                (r_pb_au / want - 1.0).abs() < 0.03,
                "{} : {r_pb_au} contre {want}",
                b.source.name
            );
            assert!(b.source.r_pb_au >= r_pb_au * 0.99, "{}", b.source.name);
        }
    }

    #[test]
    fn io_to_jupiter_distance_is_the_horizons_one() {
        let b = &builds()[0];
        let d = [
            b.init.rho_m[1][0] - b.init.rho_m[0][0],
            b.init.rho_m[1][1] - b.init.rho_m[0][1],
            b.init.rho_m[1][2] - b.init.rho_m[0][2],
        ];
        let r = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        assert!((r / 4.2226e8 - 1.0).abs() < 0.01, "{r}");
    }
}
