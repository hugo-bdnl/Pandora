//! Systèmes du jeu de cas de CRA § 6 (TOL-87) et verdict attendu de chacun.

use pandora_content::creator::{Criterion, Host, SystemBody};

use super::*;

pub const R_STAR: f64 = 6.901_344e8;
pub const P3: f64 = 3.0 * MEARTH;
pub const MOON: f64 = 1.23e-4 * MEARTH;
pub const R_MOON: f64 = 3.0e5;

pub fn planets(list: &[(f64, f64, f64)]) -> Vec<SystemBody> {
    let mut system = vec![root_star()];
    for (n, (gm, a, e)) in list.iter().enumerate() {
        place(
            &mut system,
            1 + n as u64,
            *gm,
            RE,
            Host::Body(id(0)),
            orbit(a * AU, *e, 0.0, 45.0 * n as f64),
        );
    }
    system
}

/// Planète (1 M⊕ autour de 1 M☉ à 1 au, excentricité `e_p`) et une lune à `fraction` de `R_H`.
pub fn moon(fraction: f64, e_planet: f64, inclination_deg: f64) -> Vec<SystemBody> {
    eccentric_moon(fraction, e_planet, inclination_deg, 0.0)
}

/// La même, lune d'excentricité `e_moon` partie de son périastre.
pub fn eccentric_moon(
    fraction: f64,
    e_planet: f64,
    inclination_deg: f64,
    e_moon: f64,
) -> Vec<SystemBody> {
    let mut system = planets(&[(MEARTH, 1.0, e_planet)]);
    let r_h = AU * pandora_sim::det_math::cbrt(MEARTH / (3.0 * MSUN));
    place(
        &mut system,
        2,
        MOON,
        R_MOON,
        Host::Body(id(1)),
        orbit(fraction * r_h, e_moon, inclination_deg, 0.0),
    );
    system
}

/// Deux étoiles, puis une planète de 3 M⊕ autour de la première (série C) ou de la paire (série D).
pub fn binary(m_b: f64, a_b: f64, e_b: f64, a_planet: f64, around_pair: bool) -> Vec<SystemBody> {
    inclined_binary(m_b, a_b, e_b, around_pair, (a_planet, 0.0, 0.0))
}

/// La même, planète `(a en au, e, i en degrés)`.
pub fn inclined_binary(
    m_b: f64,
    a_b: f64,
    e_b: f64,
    around_pair: bool,
    planet: (f64, f64, f64),
) -> Vec<SystemBody> {
    let mut system = vec![root_star()];
    place(
        &mut system,
        1,
        m_b * MSUN,
        R_STAR,
        Host::Body(id(0)),
        orbit(a_b * AU, e_b, 0.0, 0.0),
    );
    let host = if around_pair {
        Host::Pair(id(0), id(1))
    } else {
        Host::Body(id(0))
    };
    let (a_planet, e_planet, inclination_deg) = planet;
    place(
        &mut system,
        2,
        P3,
        RE,
        host,
        orbit(a_planet * AU, e_planet, inclination_deg, 90.0),
    );
    system
}

/// Deux Jupiter circulaires autour de 1 M☉, l'extérieur incliné sur l'intérieur.
pub fn twin_jupiters(a_outer_au: f64, inclination_deg: f64) -> Vec<SystemBody> {
    let mut system = planets(&[(MJUPITER, 5.2, 0.0)]);
    place(
        &mut system,
        2,
        MJUPITER,
        RE,
        Host::Body(id(0)),
        orbit(a_outer_au * AU, 0.0, inclination_deg, 45.0),
    );
    system
}

/// Étoile de 1 M☉ posée à 0,2 au autour du Soleil, à `phase_deg` d'une Terre circulaire non modifiée à 1 au.
pub fn star_inside(phase_deg: f64) -> Vec<SystemBody> {
    let mut system = planets(&[(MEARTH, 1.0, 0.0)]);
    system[1] = SystemBody {
        changed: false,
        centre: None,
        ..system[1]
    };
    place(
        &mut system,
        2,
        MSUN,
        R_STAR,
        Host::Body(id(0)),
        orbit(0.2 * AU, 0.0, 0.0, phase_deg),
    );
    system
}

/// Ce que le tableau de CRA § 6 attend d'un cas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Expected {
    Nothing,
    Warns(Criterion),
    NotEvaluated(&'static [u64]),
}

pub fn case_set() -> Vec<(&'static str, Vec<SystemBody>, Expected)> {
    use Criterion::{S3, S4, S5, S6, S7};
    let e = MEARTH;
    let j = MJUPITER;
    [
        (
            "A1",
            planets(&[(0.815 * e, 0.7233, 0.0), (e, 1.0, 0.0)]),
            Expected::Nothing,
        ),
        (
            "A6",
            planets(&[(e, 1.0, 0.0), (e, 1.1, 0.0)]),
            Expected::Nothing,
        ),
        (
            "A2",
            planets(&[(j, 5.2, 0.05), (j, 9.6, 0.05)]),
            Expected::Nothing,
        ),
        (
            "A3",
            planets(&[(j, 5.2, 0.0), (j, 5.8, 0.0)]),
            Expected::Warns(S3),
        ),
        (
            "A4",
            planets(&[(10.0 * e, 1.0, 0.0), (10.0 * e, 1.05, 0.0)]),
            Expected::Warns(S3),
        ),
        (
            "A5",
            planets(&[(j, 1.0, 0.0), (j, 1.3, 0.4)]),
            Expected::Warns(S3),
        ),
        ("B1", moon(0.257, 0.0, 0.0), Expected::Nothing),
        ("B2", moon(0.35, 0.0, 0.0), Expected::Nothing),
        ("B3", moon(0.55, 0.0, 0.0), Expected::Warns(S4)),
        ("B7", moon(0.15, 0.5, 0.0), Expected::Nothing),
        ("B4", moon(0.25, 0.5, 0.0), Expected::Warns(S4)),
        ("B5", moon(0.6, 0.0, 180.0), Expected::Nothing),
        ("B6", moon(1.1, 0.0, 180.0), Expected::Warns(S5)),
        ("C1", binary(1.0, 20.0, 0.5, 1.0, false), Expected::Nothing),
        (
            "C2",
            binary(1.0, 20.0, 0.5, 4.0, false),
            Expected::Warns(S6),
        ),
        ("C3", binary(1.0, 10.0, 0.0, 1.0, false), Expected::Nothing),
        (
            "C4",
            binary(1.0, 10.0, 0.0, 5.2, false),
            Expected::Warns(S6),
        ),
        ("C5", binary(0.3, 40.0, 0.2, 5.2, false), Expected::Nothing),
        ("D1", binary(1.0, 0.2, 0.0, 1.0, true), Expected::Nothing),
        ("D2", binary(1.0, 0.2, 0.0, 0.36, true), Expected::Warns(S7)),
        ("D3", binary(1.0, 1.0, 0.5, 5.0, true), Expected::Nothing),
        ("D4", binary(1.0, 1.0, 0.5, 2.5, true), Expected::Warns(S7)),
        ("E1", star_inside(180.0), Expected::Warns(S7)),
        ("E2", star_inside(90.0), Expected::NotEvaluated(&[1])),
    ]
    .into_iter()
    .chain(inclined_cases())
    .collect()
}

/// Cas F à I : orbites rétrogrades et inclinées.
fn inclined_cases() -> Vec<(&'static str, Vec<SystemBody>, Expected)> {
    use Criterion::{S4, S5, S6, S7};
    use Expected::{NotEvaluated, Nothing, Warns};
    let moon_at = |f: f64, i: f64| moon(f, 0.0, i);
    let s_type = |e_b: f64, a: f64, i: f64| inclined_binary(1.0, 20.0, e_b, false, (a, 0.0, i));
    let p_type = |e_b: f64, a: f64, i: f64| inclined_binary(1.0, 1.0, e_b, true, (a, 0.0, i));
    vec![
        ("F1", moon_at(0.75, 180.0), NotEvaluated(&[2])),
        ("F2", eccentric_moon(0.25, 0.0, 180.0, 0.8), Nothing),
        ("F3", moon_at(0.3, 60.0), NotEvaluated(&[2])),
        ("F4", moon_at(0.2, 90.0), NotEvaluated(&[2])),
        ("F5", moon_at(0.72, 60.0), Warns(S4)),
        ("F6", moon_at(0.72, 120.0), Warns(S5)),
        ("G1", s_type(0.0, 6.6, 180.0), Nothing),
        ("G2", s_type(0.0, 9.0, 180.0), NotEvaluated(&[2])),
        ("G3", s_type(0.0, 13.0, 180.0), Warns(S6)),
        ("G4", s_type(0.0, 2.0, 90.0), NotEvaluated(&[2])),
        ("G5", s_type(0.0, 8.4, 90.0), Warns(S6)),
        ("G6", s_type(0.5, 2.8, 180.0), Nothing),
        ("H1", p_type(0.0, 1.45, 180.0), Nothing),
        ("H2", p_type(0.0, 1.2, 180.0), NotEvaluated(&[2])),
        ("H3", p_type(0.5, 1.7, 180.0), Warns(S7)),
        ("H4", p_type(0.5, 3.0, 180.0), Nothing),
        ("H5", p_type(0.0, 2.3, 90.0), NotEvaluated(&[2])),
        ("H6", p_type(0.0, 1.5, 90.0), Warns(S7)),
        ("I1", twin_jupiters(5.8, 180.0), NotEvaluated(&[1, 2])),
        ("I2", twin_jupiters(10.4, 90.0), NotEvaluated(&[1, 2])),
        ("I3", twin_jupiters(10.4, 180.0), Nothing),
    ]
}
