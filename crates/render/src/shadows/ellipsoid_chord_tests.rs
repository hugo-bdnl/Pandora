//! `TOL-70` (a), intégrale par cordes de la conique : balayage DENSE en `F` (200 valeurs de 0,005 à 0,995) pour des silhouettes
//! circulaires de rayon `R_o` de 3,37 (Lune au périgée de la Terre) à 19,9 rayons solaires, contre l'intégrale RADIALE exacte d'un
//! occultant circulaire (indépendante des cordes : `integrale de I(rho) arc(rho) rho d rho`, composite de Gauss-Legendre avec
//! changement de variable `sin²` aux extrémités à racine carrée). Le flux de la corde a des points anguleux là où la frontière
//! coupe le limbe : un balayage à 3 valeurs de `F` ne les voit pas (régression constatée à 32 nœuds sur [-1, 1] : 2,5e-4).

#![allow(clippy::disallowed_methods)]

use glam::DVec2;

use super::{Conic, chord_covered};
use crate::photometry::SUN_LIMB_DARKENING;
use crate::shadows::disc::{gauss_legendre_unit, total_flux};

/// Seuil de `TOL-70` (a).
const TOL_70_A: f64 = 1.0e-4;
const TARGETS: usize = 200;

/// Fraction masquée exacte (flux relatif) d'un occultant circulaire de rayon `r` centré à `d` du centre du Soleil (rayons solaires).
fn exact_covered_fraction(r: f64, d: f64) -> f64 {
    let [a0, a1, a2] = SUN_LIMB_DARKENING;
    let intensity =
        |rho: f64| a0 + a1 * (1.0 - rho * rho).max(0.0).sqrt() + a2 * (1.0 - rho * rho).max(0.0);
    let arc = |rho: f64| {
        if rho <= 0.0 {
            return 0.0;
        }
        let c = ((rho * rho + d * d - r * r) / (2.0 * rho * d)).clamp(-1.0, 1.0);
        2.0 * c.acos()
    };
    if r - d >= 1.0 {
        return 1.0;
    }
    if d - r >= 1.0 {
        return 0.0;
    }
    let nodes = gauss_legendre_unit(64);
    let mut flux = 0.0;
    // Sous `r - d` (si positif) : anneaux entiers masqués, `arc = 2 pi`, intégrande lisse.
    let start = (d - r).abs().max(0.0);
    let start = if r > d { r - d } else { start };
    if r > d {
        for &(t, w) in &nodes {
            let rho = start * t;
            flux += w * start * intensity(rho) * std::f64::consts::TAU * rho;
        }
    }
    // Au-delà : arc partiel, racine carrée à l'extrémité basse (changement de variable `sin²`).
    for &(t, w) in &nodes {
        let s = (0.5 * std::f64::consts::PI * t).sin().powi(2);
        let ds = std::f64::consts::FRAC_PI_2 * (std::f64::consts::PI * t).sin();
        let rho = start + (1.0 - start) * s;
        flux += w * (1.0 - start) * ds * intensity(rho) * arc(rho) * rho;
    }
    flux / (std::f64::consts::TAU * total_flux())
}

/// Conique circulaire `q = R² - |p - c|²`, `c = d (cos psi, sin psi)` (repère des cordes quelconque).
fn circle(r: f64, d: f64, psi: f64) -> Conic {
    Conic {
        q0: r * r - d * d,
        g: DVec2::new(2.0 * d * psi.cos(), 2.0 * d * psi.sin()),
        h: [-2.0, 0.0, -2.0],
    }
}

/// `d` pour lequel la fraction masquée exacte vaut `covered` (monotone décroissante en `d` sur [R - 1, R + 1]).
fn distance_for_covered(r: f64, covered: f64, d_min: f64) -> f64 {
    let (mut lo, mut hi) = (d_min, r + 1.0 - 1.0e-12);
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if exact_covered_fraction(r, mid) > covered {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

#[test]
fn the_exact_radial_reference_is_consistent() {
    // Silhouette qui recouvre tout le disque, qui n'en recouvre aucun, et demi-plan limite (R grand) : 1/2.
    assert!((exact_covered_fraction(5.0, 1.0) - 1.0).abs() < 1e-12);
    assert!(exact_covered_fraction(1.0, 3.0).abs() < 1e-12);
    // Cercle passant par le centre du Soleil, rayon 200 : presque un demi-plan, 1/2 à la courbure près (~1/R).
    let half = exact_covered_fraction(200.0, 200.0);
    assert!((half - 0.5).abs() < 0.01, "{half}");
    assert!(exact_covered_fraction(3.0, 3.5) > exact_covered_fraction(3.0, 3.9));
}

/// Valeurs de `F` visées : balayage uniforme dense et les deux bouts (1e-5 à 0,005 et 0,995 à 1 - 1e-5, progression géométrique).
fn f_targets() -> Vec<f64> {
    let mut v: Vec<f64> = (0..TARGETS)
        .map(|i| 0.005 + 0.99 * i as f64 / (TARGETS - 1) as f64)
        .collect();
    for k in 0..20 {
        let e = 1.0e-5 * (0.005_f64 / 1.0e-5).powf(k as f64 / 19.0);
        v.push(e);
        v.push(1.0 - e);
    }
    v
}

#[test]
fn tol_70_a_dense_sweep_of_the_chord_integral_against_the_exact_radial_integral() {
    let radii = [
        0.1, 0.15, 0.2, 0.3, 0.5, 0.8, 1.0, 1.5, 2.0, 3.0, 3.37, 3.44, 3.57, 3.85, 3.92, 4.0, 5.0,
        6.0, 7.0, 8.0, 10.0, 12.0, 15.0, 19.9,
    ];
    let mut worst_all: f64 = 0.0;
    for &r in &radii {
        let r: f64 = r;
        let mut worst = (0.0_f64, 0.0_f64);
        // Centre hors du disque solaire (sinon le chemin de production est celui de l'ellipse, `ellipse_covered`).
        let (mut count, d_min) = (0, (r - 1.0).max(1.0) + 1.0e-12);
        let covered_max = exact_covered_fraction(r, d_min);
        for (i, target_f) in f_targets().into_iter().enumerate() {
            if 1.0 - target_f > covered_max {
                continue; // hors d'atteinte : la silhouette est trop petite pour masquer autant
            }
            let d = distance_for_covered(r, 1.0 - target_f, d_min);
            let psi = 0.37 + 0.011 * i as f64;
            let model =
                1.0 - chord_covered(&circle(r, d, psi)) / (std::f64::consts::TAU * total_flux());
            count += 1;
            let error = (model - target_f).abs();
            if error > worst.0 {
                worst = (error, target_f);
            }
        }
        println!(
            "R_o {r:6.2} : pire |dF| {:.2e} (F {:.5}, {count} valeurs)",
            worst.0, worst.1
        );
        worst_all = worst_all.max(worst.0);
        assert!(
            worst.0 <= TOL_70_A,
            "TOL-70 (a), R_o {r} : {:.2e} à F {:.5}",
            worst.0,
            worst.1
        );
    }
    println!("pire sur tous les R_o : {worst_all:.2e}");
}

/// Conique elliptique `q = 1 - (p - c)^T S (p - c)` : demi-axes `a` et `a * ratio`, grand axe incliné de `tilt`, centre à `d` dans la direction `dir`.
fn ellipse(a: f64, ratio: f64, tilt: f64, d: f64, dir: f64) -> Conic {
    let (ct, st) = (tilt.cos(), tilt.sin());
    let (ia, ib) = (1.0 / (a * a), 1.0 / (a * a * ratio * ratio));
    let s = [
        ct * ct * ia + st * st * ib,
        ct * st * (ia - ib),
        st * st * ia + ct * ct * ib,
    ];
    let c = DVec2::new(d * dir.cos(), d * dir.sin());
    let sc = DVec2::new(s[0] * c.x + s[1] * c.y, s[1] * c.x + s[2] * c.y);
    Conic {
        q0: 1.0 - c.dot(sc),
        g: 2.0 * sc,
        h: [-2.0 * s[0], -2.0 * s[1], -2.0 * s[2]],
    }
}

/// Référence indépendante pour une conique quelconque : quadrature en angle (10 000 rayons, point milieu) autour du centre du Soleil, intégrale
/// radiale EXACTE de `I(rho) rho` sur les intervalles où `q > 0` (le trinôme en `rho` a deux racines), forme fermée de `integrale de I rho`.
fn polar_covered_fraction(conic: &Conic) -> f64 {
    let [a0, a1, a2] = SUN_LIMB_DARKENING;
    let cum = |r: f64| {
        a0 * r * r / 2.0
            + a1 * (1.0 - (1.0_f64 - r * r).max(0.0).powf(1.5)) / 3.0
            + a2 * (r * r / 2.0 - r.powi(4) / 4.0)
    };
    let n = 10_000;
    let dphi = std::f64::consts::TAU / n as f64;
    let mut sum = 0.0;
    for j in 0..n {
        let phi = (j as f64 + 0.5) * dphi;
        let u = DVec2::new(phi.cos(), phi.sin());
        let (qa, qb, qc) = (0.5 * conic.hess_quad(u), conic.g.dot(u), conic.q0);
        let disc = qb * qb - 4.0 * qa * qc;
        let mut cuts = vec![0.0, 1.0];
        if qa.abs() > 1e-300 && disc > 0.0 {
            let big = -0.5 * (qb + qb.signum() * disc.sqrt());
            for r in [big / qa, if big != 0.0 { qc / big } else { 0.0 }] {
                if r > 0.0 && r < 1.0 {
                    cuts.push(r);
                }
            }
        } else if qa.abs() <= 1e-300 && qb != 0.0 {
            let r = -qc / qb;
            if r > 0.0 && r < 1.0 {
                cuts.push(r);
            }
        }
        cuts.sort_by(f64::total_cmp);
        for w in cuts.windows(2) {
            let m = 0.5 * (w[0] + w[1]);
            if qa * m * m + qb * m + qc > 0.0 {
                sum += cum(w[1]) - cum(w[0]);
            }
        }
    }
    sum * dphi / (std::f64::consts::TAU * total_flux())
}

#[test]
fn the_polar_reference_agrees_with_the_exact_circle() {
    for (r, d) in [(3.6, 3.45), (0.3, 1.1), (1.0, 1.4)] {
        let polar = polar_covered_fraction(&circle(r, d, 0.9));
        assert!(
            (polar - exact_covered_fraction(r, d)).abs() < 2.0e-6,
            "{r} {d} {polar}"
        );
    }
}

#[test]
fn tol_70_a_ellipses_inclined_against_the_polar_quadrature() {
    // B/A de Saturne (pck00011, 0,902), de la Terre (0,9966) : silhouettes elliptiques inclinées, centre hors du disque solaire.
    let mut worst_all: f64 = 0.0;
    // 0,75 : hors domaine déclaré (aucun corps réel : Saturne, le plus aplati, a 0,902), mesuré sans assertion.
    for ratio in [0.902, 0.9966, 0.75] {
        for a in [0.1, 0.2, 0.3, 0.5, 1.0, 2.0, 3.37, 6.0, 12.0, 19.0] {
            let mut worst = (0.0_f64, 0.0_f64);
            for tilt in [0.4, 1.9] {
                let dir = 0.8 - tilt;
                let covered = |d: f64| polar_covered_fraction(&ellipse(a, ratio, tilt, d, dir));
                let covered_max = covered(1.0);
                for (i, target_f) in f_targets().into_iter().enumerate() {
                    if i < TARGETS && i % 8 != 0 {
                        continue; // balayage uniforme clairsemé, bouts de F entiers (la référence polaire est lente)
                    }
                    let target = 1.0 - target_f;
                    if target > covered_max {
                        continue;
                    }
                    let (mut lo, mut hi) = (1.0, a + 1.5);
                    for _ in 0..40 {
                        let mid = 0.5 * (lo + hi);
                        if covered(mid) > target {
                            lo = mid;
                        } else {
                            hi = mid;
                        }
                    }
                    let conic = ellipse(a, ratio, tilt, 0.5 * (lo + hi), dir);
                    let reference = 1.0 - polar_covered_fraction(&conic);
                    let model =
                        1.0 - chord_covered(&conic) / (std::f64::consts::TAU * total_flux());
                    if (model - reference).abs() > worst.0 {
                        worst = ((model - reference).abs(), reference);
                    }
                }
            }
            println!(
                "B/A {ratio} A {a:6.2} : pire |dF| {:.2e} (F {:.5})",
                worst.0, worst.1
            );
            if ratio < 0.9 {
                continue;
            }
            worst_all = worst_all.max(worst.0);
            assert!(
                worst.0 <= TOL_70_A,
                "TOL-70 (a), B/A {ratio} A {a} : {:.2e} à F {:.5}",
                worst.0,
                worst.1
            );
        }
    }
    println!("pire sur toutes les ellipses : {worst_all:.2e}");
}

#[test]
fn tol_70_a_small_inclined_silhouette_near_full_light_from_the_review() {
    // Conique de la contre-revue (R_o ~0,2, B/A 0,902) : la fausse position simple à 3 itérations donnait 4,7e-4 à F = 0,99878.
    let conic = Conic {
        q0: -35.6972313799,
        g: DVec2::new(64.047722434, -6.56062839752),
        h: [-55.8912838209, 5.7251363495, -55.563674611],
    };
    let reference = 1.0 - polar_covered_fraction(&conic);
    let model = 1.0 - chord_covered(&conic) / (std::f64::consts::TAU * total_flux());
    println!("conique de la revue : modèle {model:.6}, référence {reference:.6}");
    assert!((reference - 0.998783).abs() < 1.0e-5, "{reference}");
    assert!(
        (model - reference).abs() <= TOL_70_A,
        "{:.2e}",
        (model - reference).abs()
    );
}
