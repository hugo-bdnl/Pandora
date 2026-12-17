//! CA-139 (suivi 9, EF-09b « la caméra ne traverse jamais un corps ») : caméra immobile en mode libre, un corps rapide
//! (Terre puis Io à 1 an/s, soit `YEAR_S / 60` de temps simulé par image à 60 images/s) dont le segment de déplacement
//! entre deux images contient la caméra. 100 configurations par corps, TOUTES avec la caméra exactement sur le segment (décalage
//! latéral nul ; le nombre exécuté est asserté) ; la distance au corps est celle à l'ELLIPSOÏDE
//! (`TOL-78` (b), oracle recopié dans ce fichier : balayage fin de l'angle puis raffinement, indépendant d'Eberly).
//! Constantes : Terre `a` = 6 378 136,6 m (`RE` de DE440, `docs/physics/constantes.md`), `c` tel que le rayon de même volume
//! soit `radius_m` (données) ; Jupiter, Io : orbites circulaires, ils ne fixent que l'ordre de grandeur du déplacement par
//! image, pas un résultat. Demi-grands axes (relus par le propriétaire le 2026-12-15) : Io `a` = 421 800 km (JPL SSD, mean
//! satellite elements, JUP365, époque 2000-01-01.5, https://ssd.jpl.nasa.gov/sats/elem/) ; Jupiter `a` = 5,20288700 au (JPL SSD,
//! approximate positions, table 1, https://ssd.jpl.nasa.gov/planets/approx_pos.html). Périodes par la 3e loi de Kepler,
//! `P = 2 pi sqrt(a^3 / GM)`, avec les GM de `docs/physics/constantes.md` (« GM (dynamique) », DE440) : Soleil 1,327 124 400
//! 412 794 7e20 m^3/s^2 (Jupiter), système de Jupiter 1,267 127 641e17 m^3/s^2 (Io ; la masse d'Io est négligée devant celle du
//! système, ce qui suffit à l'ordre de grandeur).
#![allow(clippy::disallowed_methods)] // D3 concerne la physique ; ces tests construisent des poses et des mesures

mod support;

use glam::DVec3;
use pandora_coords::{CameraView, UniversePos};
use pandora_model::ObjectId;
use pandora_model::galactic::solar_system_origin;
use pandora_navigation::{CameraModeRequest, CameraRig, NavTarget, Oblate, min_altitude_m};
use support::*;

const DT_S: f64 = 1.0 / 60.0;
const FRAME_SIM_S: f64 = YEAR_S / 60.0;
const TOL_78_B_M: f64 = 1.0e-6;
const CONFIGS: usize = 100;
const EARTH_EQUATORIAL_M: f64 = 6_378_136.6;
const IO_RADIUS_M: f64 = 1_821_490.0;
const IO_ORBIT_M: f64 = 421_800_000.0;
const JUPITER_ORBIT_M: f64 = 5.202_887_00 * AU_M;
/// GM du Soleil (m^3/s^2), DE440, `docs/physics/constantes.md`.
const GM_SUN_M3_PER_S2: f64 = 1.327_124_400_412_794_7e20;
/// GM du système de Jupiter (m^3/s^2), DE440, `docs/physics/constantes.md`.
const GM_JUPITER_SYSTEM_M3_PER_S2: f64 = 1.267_127_641e17;

/// Période (s) d'une orbite circulaire de rayon `a_m` autour de `gm` : 3e loi de Kepler.
fn kepler_period_s(a_m: f64, gm_m3_per_s2: f64) -> f64 {
    std::f64::consts::TAU * (a_m.powi(3) / gm_m3_per_s2).sqrt()
}

#[derive(Clone, Copy)]
struct Moving {
    id: ObjectId,
    horizons_id: &'static str,
    radius_m: f64,
    shape: Option<Oblate>,
    /// Position (m, origine du système solaire) à `t_s`.
    at: fn(f64) -> DVec3,
}

fn circle(radius_m: f64, period_s: f64, phase_rad: f64, t_s: f64) -> DVec3 {
    let angle = phase_rad + std::f64::consts::TAU * t_s / period_s;
    let e2 = ecliptic_north().cross(DVec3::X);
    radius_m * (angle.cos() * DVec3::X + angle.sin() * e2)
}

fn earth_at(t_s: f64) -> DVec3 {
    circle(AU_M, YEAR_S, 0.3, t_s)
}

fn io_at(t_s: f64) -> DVec3 {
    circle(
        JUPITER_ORBIT_M,
        kepler_period_s(JUPITER_ORBIT_M, GM_SUN_M3_PER_S2),
        0.7,
        t_s,
    ) + circle(
        IO_ORBIT_M,
        kepler_period_s(IO_ORBIT_M, GM_JUPITER_SYSTEM_M3_PER_S2),
        1.9,
        t_s,
    )
}

fn earth() -> Moving {
    let r = 6_371_008.4;
    Moving {
        id: EARTH,
        horizons_id: "399",
        radius_m: r,
        shape: Some(Oblate {
            equatorial_m: EARTH_EQUATORIAL_M,
            polar_m: r * r * r / (EARTH_EQUATORIAL_M * EARTH_EQUATORIAL_M),
            pole: DVec3::new(0.1, 0.3, 0.95).normalize(),
        }),
        at: earth_at,
    }
}

fn io() -> Moving {
    Moving {
        id: ObjectId(501),
        horizons_id: "501",
        radius_m: IO_RADIUS_M,
        shape: None,
        at: io_at,
    }
}

impl Moving {
    fn target(&self, offset_m: DVec3) -> NavTarget {
        NavTarget {
            id: self.id,
            position: solar_system_origin().try_add(offset_m).unwrap(),
            radius_m: self.radius_m,
            min_altitude_m: min_altitude_m(Some(self.horizons_id), self.radius_m),
            is_light_source: false,
            shape: self.shape,
        }
    }

    /// Altitude (m) de `pos` au-dessus de la surface du corps `t` (distance à l'ellipsoïde, négative dedans).
    fn altitude_m(&self, pos: UniversePos, t: &NavTarget) -> f64 {
        let rel = UniversePos::delta_m(t.position, pos);
        match self.shape {
            None => rel.length() - self.radius_m,
            Some(s) => ellipsoid_distance_m(s, rel),
        }
    }
}

/// Distance signée à l'ellipsoïde de révolution : minimum de la distance à l'ellipse méridienne, par balayage puis
/// raffinement par section dorée ; signe par l'équation implicite.
fn ellipsoid_distance_m(s: Oblate, rel: DVec3) -> f64 {
    let (a, c) = (s.equatorial_m, s.polar_m);
    let z = rel.dot(s.pole).abs();
    let rho = (rel - s.pole * rel.dot(s.pole)).length();
    let f = |t: f64| (rho - a * t.cos()).hypot(z - c * t.sin());
    const STEPS: usize = 20_000;
    let h = std::f64::consts::FRAC_PI_2 / STEPS as f64;
    let best = (0..=STEPS)
        .min_by(|&i, &j| f(i as f64 * h).total_cmp(&f(j as f64 * h)))
        .unwrap() as f64
        * h;
    let (mut lo, mut hi) = (
        (best - h).max(0.0),
        (best + h).min(std::f64::consts::FRAC_PI_2),
    );
    let phi = 0.618_033_988_749_894_9;
    for _ in 0..100 {
        let (m1, m2) = (hi - phi * (hi - lo), lo + phi * (hi - lo));
        if f(m1) < f(m2) {
            hi = m2;
        } else {
            lo = m1;
        }
    }
    let d = f(0.5 * (lo + hi));
    if (rho / a).powi(2) + (z / c).powi(2) < 1.0 {
        -d
    } else {
        d
    }
}

/// Distance (m) du point `p` au segment `a -> b` (repère de l'origine du système solaire).
fn segment_distance_m(a: DVec3, b: DVec3, p: DVec3) -> f64 {
    let v = b - a;
    let s = ((p - a).dot(v) / v.length_squared()).clamp(0.0, 1.0);
    (p - (a + v * s)).length()
}

fn free_rig_at(position: UniversePos) -> CameraRig {
    CameraRig::new(CameraView::looking_along(
        position,
        DVec3::X,
        ecliptic_north(),
        std::f64::consts::FRAC_PI_3,
    ))
    .with_mode(CameraModeRequest::Free)
}

#[derive(Default)]
struct Tally {
    /// Le corps finit sur la caméra (elle serait dedans sans protection).
    engulfed: usize,
    /// Le corps passe sur la caméra et finit au-delà.
    overshot: usize,
    min_margin_m: f64,
    /// Configurations réellement exécutées (les autres : caméra déjà dans la zone avant le déplacement).
    executed: usize,
}

/// 100 configurations de `body` : la caméra est exactement sur le segment de déplacement.
fn run(body: Moving, seed: u64) -> Tally {
    let mut rng = Lcg(seed);
    let mut tally = Tally {
        min_margin_m: f64::INFINITY,
        ..Tally::default()
    };
    for i in 0..CONFIGS {
        let t0 = rng.range(0.0, 10.0 * YEAR_S);
        let (p0, p1) = ((body.at)(t0), (body.at)(t0 + FRAME_SIM_S));
        let (from, to) = (body.target(p0), body.target(p1));
        let zone_m = from
            .radius_m
            .max(body.shape.map_or(0.0, |s| s.equatorial_m))
            + from.min_altitude_m;
        let d = p1 - p0;
        // Un cas sur deux : la caméra tout près de l'arrivée (le corps finit sur elle) ; sinon, n'importe où sur le segment.
        let s = if i % 2 == 0 {
            1.0 - rng.range(0.0, 1.2) * zone_m / d.length()
        } else {
            rng.range(0.0, 1.0)
        };
        let camera = solar_system_origin()
            .try_add(p0 + d * s.clamp(0.0, 1.0))
            .unwrap();
        if body.altitude_m(camera, &from) < from.min_altitude_m {
            continue; // la caméra serait déjà dans la zone avant le déplacement : hors du cas testé
        }
        tally.executed += 1;
        let would_be_inside = body.altitude_m(camera, &to) < to.min_altitude_m;
        let swept = segment_distance_m(p0, p1, UniversePos::delta_m(solar_system_origin(), camera))
            < zone_m;
        // Image 1 : le corps en `p0` ; image 2 : en `p1`. Caméra immobile, aucune entrée.
        let rig = free_rig_at(camera);
        let (rig, _) = rig.update(&neutral_input(), &[from], &[], DT_S);
        let (rig, _) = rig.update(&neutral_input(), &[to], &[], DT_S);
        let end = rig.view().position;
        let margin = body.altitude_m(end, &to) - to.min_altitude_m;
        assert!(
            margin >= -TOL_78_B_M,
            "{:?} #{i} : caméra dans la zone après l'image, marge {margin} m",
            body.id
        );
        tally.min_margin_m = tally.min_margin_m.min(margin);
        if would_be_inside {
            tally.engulfed += 1;
        } else if swept {
            tally.overshot += 1;
            assert_eq!(
                end, camera,
                "{:?} #{i} : caméra déplacée sans nécessité",
                body.id
            );
        }
    }
    tally
}

#[test]
fn e12_3d_a_fast_earth_never_ends_on_a_still_camera() {
    let tally = run(earth(), 139);
    assert_eq!(tally.executed, CONFIGS, "configurations exécutées");
    println!(
        "Terre : sur la caméra {}, au-delà {}, marge min {} m",
        tally.engulfed, tally.overshot, tally.min_margin_m
    );
    assert!(
        tally.engulfed >= 20 && tally.overshot >= 20,
        "couverture : {} / {}",
        tally.engulfed,
        tally.overshot
    );
}

#[test]
fn e12_3d_a_fast_io_never_ends_on_a_still_camera() {
    let tally = run(io(), 1391);
    assert_eq!(tally.executed, CONFIGS, "configurations exécutées");
    println!(
        "Io : sur la caméra {}, au-delà {}, marge min {} m",
        tally.engulfed, tally.overshot, tally.min_margin_m
    );
    assert!(
        tally.engulfed >= 20 && tally.overshot >= 20,
        "couverture : {} / {}",
        tally.engulfed,
        tally.overshot
    );
}
