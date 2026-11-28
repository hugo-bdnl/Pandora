//! Aides des tests du lot 1c d'E1.2 : jeu synthétique (plomberie) et anneau global immobile ; `scene` porte la scène réelle
//! (données de `data/`) et le montage global + sous-systèmes.
#![allow(dead_code)]

pub mod scene;

use pandora_sim::StepPolynomial;
use pandora_sim::constants::DEFAULT_EPS;
use pandora_sim::det_math;
use pandora_sim::subsystem::SubsystemSpec;
use pandora_sim::testmass::ring::PolynomialRing;

/// Jupiter, JUP365 et constantes.md (`GM`, `R_ref`, `J2`, `J4`) : valeurs de développement du banc B0, utilisées ici
/// comme données synthétiques (les tests de physique lisent `data/`).
const MU_JUPITER_M3_PER_S2: f64 = 1.266865319003704e17;
const R_REF_JUPITER_M: f64 = 71_492_000.0;
const J2_JUPITER: f64 = 1.46965063e-2;
const J4_JUPITER: f64 = -5.866085e-4;

/// Anneau d'une seule entrée de `span_s` secondes : `positions.len()` corps immobiles (polynôme sans accélération).
pub fn static_global_ring<const N: usize>(
    t0_tdb_s: f64,
    span_s: f64,
    positions: [[f64; 3]; N],
) -> PolynomialRing {
    let mut p = StepPolynomial::zeroed(3 * N);
    p.t0_tdb_s = t0_tdb_s;
    p.dt_s = span_s;
    p.t1_tdb_s = t0_tdb_s + span_s;
    for (j, x) in positions.iter().enumerate() {
        p.position_m[3 * j..3 * j + 3].copy_from_slice(x);
    }
    let mut ring = PolynomialRing::new(N);
    ring.push(&p, vec![[0.0; 3]; N]).expect("anneau");
    ring
}

/// Un système jovien synthétique : planète effective et 4 Galiléennes sur des orbites circulaires coplanaires, barycentre
/// à l'origine, pôle fixe, 1PN planétaire actif.
pub fn synthetic_spec(t0_tdb_s: f64) -> SubsystemSpec {
    let folded = 0.1973514535e9;
    let mu_eff = MU_JUPITER_M3_PER_S2 + folded;
    let moons = [
        (5.959915466180539e12, 4.218e8, 1.0e9),
        (3.202712099607295e12, 6.711e8, 4.4e8),
        (9.887832752719638e12, 1.0704e9, 6.6e8),
        (7.179283402579837e12, 1.8827e9, 9.0e8),
    ];
    let mut gm = Vec::new();
    let (mut rho, mut drho) = (vec![[0.0; 3]], vec![[0.0; 3]]);
    for (k, (mu, a, _)) in moons.iter().enumerate() {
        let phase = 0.7 * k as f64;
        let v = ((mu_eff + mu) / a).sqrt();
        gm.push(*mu);
        let (sin, cos) = (det_math::sin(phase), det_math::cos(phase));
        rho.push([a * cos, a * sin, 0.0]);
        drho.push([-v * sin, v * cos, 0.0]);
    }
    // Planète : recentrage pour que le barycentre soit à l'origine.
    for c in 0..3 {
        let (mut p, mut v) = (0.0, 0.0);
        for (m, mu) in gm.iter().enumerate() {
            p += mu * rho[m + 1][c];
            v += mu * drho[m + 1][c];
        }
        rho[0][c] = -p / mu_eff;
        drho[0][c] = -v / mu_eff;
    }
    let k = |r_km: f64, j2s: f64, c22: f64| (r_km * 1e3) * (r_km * 1e3) * (j2s / 2.0 + 3.0 * c22);
    SubsystemSpec {
        name: "Jupiter (synthétique)".into(),
        barycentre: 1,
        mu_planet_alone_m3_per_s2: MU_JUPITER_M3_PER_S2,
        mu_planet_effective_m3_per_s2: mu_eff,
        member_gm_m3_per_s2: gm,
        r_ref_m: R_REF_JUPITER_M,
        j2: J2_JUPITER,
        j4: J4_JUPITER,
        delta_j2: 4.2e-9,
        delta_j4: -2.0e-8,
        pole: fixed_pole(268.0, 64.5),
        figure_k_m2: vec![
            k(1829.4, 1.8236e-3, 5.497e-4),
            k(1562.6, 4.389e-4, 1.324e-4),
            k(2631.2, 1.335e-4, 4.0e-5),
            k(2410.3, 3.66e-5, 1.0e-5),
        ],
        planet_1pn: true,
        rho_m: rho,
        drho_m_per_s: drho,
        t0_tdb_s,
        eps: DEFAULT_EPS,
    }
}

/// Pôle constant (taux nuls) d'ascension droite et de déclinaison données, degrés.
pub fn fixed_pole(ra_deg: f64, dec_deg: f64) -> pandora_sim::IauPole {
    pandora_sim::IauPole::new(
        [ra_deg, 0.0, 0.0],
        [dec_deg, 0.0, 0.0],
        vec![],
        vec![],
        vec![],
    )
    .expect("pôle")
}
