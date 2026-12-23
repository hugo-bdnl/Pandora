//! Lot 2e d'E1.2 : le plan d'ombres lit les positions RETARDÉES d'une `LightTimeSource` (CA-122, volet rendu), sans GPU.
//! La preuve de bout en bout (vue de publication, scène à 26 corps) est dans `crates/app/tests/e12_2e_light_time.rs`.

#![allow(clippy::disallowed_methods)]

use std::cell::Cell;

use glam::{DQuat, DVec3};
use pandora_coords::{CameraView, UniversePos};

use super::tests::{EARTH_R, MOON_R, body};
use super::*;
use crate::frame::{BodyDraw, RenderFrame};
use crate::photometry::AU_M;
use crate::photometry::SUN_RADIUS_M;

const C_M_PER_S: f64 = 299_792_458.0;
const SUN_X: f64 = AU_M;

fn pos(v: DVec3) -> UniversePos {
    UniversePos::try_from_meters(v).expect("position finie")
}

/// Source de référence : chaque corps a une vitesse constante `v` ; sa position retardée pour le récepteur `x` est
/// `r(t) - v tau`, `tau = |x - r(t)| / c` (une application du point fixe, suffisante à `v/c <= 3e-4` pour ces tests). `None` dans
/// `broken` : lecture impossible. Compte les appels.
#[derive(Debug)]
struct Uniform {
    sun: UniversePos,
    sun_velocity: DVec3,
    bodies: Vec<(u64, UniversePos, DVec3)>,
    broken: Vec<u64>,
    sun_broken: bool,
    speed_bound: f64,
    calls: Cell<usize>,
}

impl Uniform {
    fn new(frame_sun: UniversePos, bodies: &[BodyDraw], velocities: &[(u64, DVec3)]) -> Self {
        Self {
            sun: frame_sun,
            sun_velocity: DVec3::ZERO,
            bodies: bodies
                .iter()
                .map(|b| {
                    let v = velocities
                        .iter()
                        .find(|(k, _)| *k == b.key)
                        .map_or(DVec3::ZERO, |(_, v)| *v);
                    (b.key, b.position, v)
                })
                .collect(),
            broken: Vec::new(),
            sun_broken: false,
            speed_bound: V_OVER_C_MAX,
            calls: Cell::new(0),
        }
    }

    fn retarded(receiver: UniversePos, at: UniversePos, v: DVec3) -> UniversePos {
        let tau = UniversePos::delta_m(receiver, at).length() / C_M_PER_S;
        at.try_add(-v * tau).expect("position finie")
    }
}

impl LightTimeSource for Uniform {
    fn light(&self, receiver: UniversePos, _t: f64, _key: u64) -> Option<UniversePos> {
        self.calls.set(self.calls.get() + 1);
        (!self.sun_broken).then(|| Self::retarded(receiver, self.sun, self.sun_velocity))
    }

    fn max_speed_over_c(&self) -> f64 {
        self.speed_bound
    }

    fn body(&self, receiver: UniversePos, _t: f64, key: u64) -> Option<UniversePos> {
        self.calls.set(self.calls.get() + 1);
        if self.broken.contains(&key) {
            return None;
        }
        let (_, at, v) = self.bodies.iter().find(|(k, _, _)| *k == key)?;
        Some(Self::retarded(receiver, *at, *v))
    }
}

fn frame<'a>(
    bodies: &'a [BodyDraw],
    scale: f64,
    light: Option<&'a dyn LightTimeSource>,
) -> RenderFrame<'a> {
    RenderFrame {
        camera: CameraView::looking_along(UniversePos::ORIGIN, DVec3::X, DVec3::Y, 1.0),
        // Fuite bornée et assumée (outil de test) : la frame emprunte ses sources.
        lights: vec![crate::LightSource::sun(pos(DVec3::new(SUN_X, 0.0, 0.0)))].leak(),
        bodies,
        points: &[],
        markers: &[],
        radius_scale: scale,
        t_tdb_s: 0.0,
        light_time: light,
    }
}

fn f32_of(v: DVec3) -> [f32; 3] {
    v.as_vec3().to_array()
}

/// Terre à l'origine, Lune sur l'axe Soleil-Terre côté Soleil à `y` m de l'axe (éclipse de Soleil) ou derrière (`x < 0`).
fn earth_moon(moon_x: f64, moon_y: f64) -> [BodyDraw; 2] {
    [
        body(1, DVec3::ZERO, EARTH_R, "earth"),
        body(2, DVec3::new(moon_x, moon_y, 0.0), MOON_R, "moon"),
    ]
}

#[test]
fn the_occluder_and_the_sun_are_read_at_their_retarded_position() {
    let bodies = earth_moon(3.844e8, 0.0);
    // v/c = 2,7e-4 : décalage de la Lune sur la Terre `v tau` = 1,0e5 m ; vitesse du Soleil fictive (3e6 m/s) pour que son
    // décalage dépasse le pas du f32 à 1 au (16 km).
    let mut source = Uniform::new(
        pos(DVec3::new(SUN_X, 0.0, 0.0)),
        &bodies,
        &[(2, DVec3::new(0.0, 8.0e4, 0.0))],
    );
    source.sun_velocity = DVec3::new(0.0, 3.0e6, 0.0);
    let f = frame(&bodies, 1.0, Some(&source));
    let (set, stats) = shadow_set_for(&ShadowSources { frame: &f }, 0, DQuat::IDENTITY);
    assert_eq!(stats, ShadowStats::default());
    assert_eq!(set.count(), 1);
    let earth = bodies[0].position;
    let moon_ret = Uniform::retarded(earth, bodies[1].position, DVec3::new(0.0, 8.0e4, 0.0));
    let want = f32_of(UniversePos::delta_m(earth, moon_ret));
    assert_eq!(&set.occ[0][..3], &want, "occultant lu retardé");
    let geometric = f32_of(UniversePos::delta_m(earth, bodies[1].position));
    assert!(
        (set.occ[0][1] - geometric[1]).abs() > 5.0e4,
        "la position retardée diffère de la géométrique d'environ 1e5 m"
    );
    let sun_ret = Uniform::retarded(earth, f.lights[0].position, source.sun_velocity);
    assert_eq!(&set.sun[..3], &f32_of(UniversePos::delta_m(earth, sun_ret)));
    assert!(
        set.sun[1].abs() > 1.0e9,
        "Soleil retardé : {} (géométrique : 0)",
        set.sun[1]
    );
}

#[test]
fn the_delay_depends_on_the_receiver() {
    // La même Lune, vue de la Terre (tau = 1,28 s) et d'un récepteur à 1 au (tau = 500 s) : deux positions différentes.
    let bodies = [
        body(1, DVec3::ZERO, EARTH_R, "earth"),
        body(2, DVec3::new(3.844e8, 0.0, 0.0), MOON_R, "moon"),
        body(3, DVec3::new(-3.844e8, 0.0, 0.0), 1.0e6, "mars"),
    ];
    let source = Uniform::new(
        pos(DVec3::new(SUN_X, 0.0, 0.0)),
        &bodies,
        &[(2, DVec3::new(0.0, 8.0e4, 0.0))],
    );
    let near = source.body(bodies[0].position, 0.0, 2).expect("lecture");
    let far = source.body(bodies[2].position, 0.0, 2).expect("lecture");
    assert!(UniversePos::delta_m(near, far).length() > 1.0e4);
}

#[test]
fn a_zero_velocity_source_changes_nothing_bit_for_bit() {
    let bodies = earth_moon(-3.844e8, 1.0e6);
    let source = Uniform::new(pos(DVec3::new(SUN_X, 0.0, 0.0)), &bodies, &[]);
    let plain = frame(&bodies, 1.0, None);
    let timed = frame(&bodies, 1.0, Some(&source));
    for receiver in 0..2 {
        let a = shadow_set_for(&ShadowSources { frame: &plain }, receiver, DQuat::IDENTITY);
        let b = shadow_set_for(&ShadowSources { frame: &timed }, receiver, DQuat::IDENTITY);
        assert_eq!(a, b, "récepteur {receiver}");
    }
}

/// Plus grande latéralité de la Lune (derrière la Terre, `x < 0`) que la pénombre de la Terre touche, par bissection sur
/// `penumbra_reach` (référence géométrique).
fn lateral_reach_m() -> f64 {
    let hit = |y: f64| {
        penumbra_reach(
            DVec3::new(SUN_X, 0.0, 0.0),
            SUN_RADIUS_M,
            EARTH_R * (1.0 + shadow_radius_enlargement("earth")),
            DVec3::new(-3.844e8, y, 0.0),
            MOON_R,
        )
        .is_some()
    };
    let (mut lo, mut hi) = (0.0, 1.0e9);
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if hit(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

#[test]
fn a_pair_only_the_retarded_position_touches_survives_the_prefilter() {
    let reach = lateral_reach_m();
    // Géométriquement hors de la pénombre de 50 km ; la Terre retardée (v tau = 1,0e5 m vers la Lune) la touche.
    let bodies = earth_moon(-3.844e8, reach + 5.0e4);
    let plain = frame(&bodies, 1.0, None);
    assert_eq!(
        shadow_set_for(&ShadowSources { frame: &plain }, 1, DQuat::IDENTITY)
            .0
            .count(),
        0,
        "contrôle négatif : sans retard, la Lune est hors de la pénombre"
    );
    let source = Uniform::new(
        plain.lights[0].position,
        &bodies,
        &[(1, DVec3::new(0.0, -8.0e4, 0.0))],
    );
    let timed = frame(&bodies, 1.0, Some(&source));
    let (set, stats) = shadow_set_for(&ShadowSources { frame: &timed }, 1, DQuat::IDENTITY);
    assert_eq!(set.count(), 1, "la paire retardée est gardée");
    assert_eq!(stats.light_time_fallbacks, 0);
}

#[test]
fn an_unreadable_pair_falls_back_to_the_geometric_position_and_is_counted() {
    let bodies = earth_moon(3.844e8, 0.0);
    let v = [(2, DVec3::new(0.0, 8.0e4, 0.0))];
    let plain = frame(&bodies, 1.0, None);
    let geometric = shadow_set_for(&ShadowSources { frame: &plain }, 0, DQuat::IDENTITY).0;

    let mut source = Uniform::new(plain.lights[0].position, &bodies, &v);
    source.broken = vec![2];
    let f = frame(&bodies, 1.0, Some(&source));
    let (set, stats) = shadow_set_for(&ShadowSources { frame: &f }, 0, DQuat::IDENTITY);
    assert_eq!(set, geometric, "repli : la position géométrique à t");
    assert_eq!(stats.light_time_fallbacks, 1, "l'occultant");

    let mut source = Uniform::new(plain.lights[0].position, &bodies, &v);
    source.sun_broken = true;
    let f = frame(&bodies, 1.0, Some(&source));
    let (set, stats) = shadow_set_for(&ShadowSources { frame: &f }, 0, DQuat::IDENTITY);
    assert_eq!(stats.light_time_fallbacks, 1, "le Soleil");
    assert_eq!(set.sun, geometric.sun, "Soleil géométrique");
    assert_ne!(set.occ[0], geometric.occ[0], "l'occultant reste retardé");
}

#[test]
fn d116_the_enlarged_mode_never_reads_the_light_time() {
    let bodies = earth_moon(3.844e8, 0.0);
    let source = Uniform::new(pos(DVec3::new(SUN_X, 0.0, 0.0)), &bodies, &[]);
    for scale in [1.000_001, 20.0] {
        let f = frame(&bodies, scale, Some(&source));
        let sources = ShadowSources { frame: &f };
        let mut plan = ShadowPlan::default();
        plan.build(&sources);
        for receiver in 0..2 {
            let (set, stats) = plan.set_for(&sources, receiver, DQuat::IDENTITY, None);
            assert_eq!(set, ShadowSet::EMPTY);
            assert_eq!(stats, ShadowStats::default());
        }
    }
    assert_eq!(
        source.calls.get(),
        0,
        "aucun retard calculé en mode agrandi"
    );
    // Contrôle négatif : à l'échelle réelle la même source est lue.
    let f = frame(&bodies, 1.0, Some(&source));
    let _ = shadow_set_for(&ShadowSources { frame: &f }, 0, DQuat::IDENTITY);
    assert!(source.calls.get() >= 2, "Soleil et occultant");
}

/// Pré-filtre sans perte : sur un nuage de corps aux vitesses tirées jusqu'à `v/c = 2,9e-4`, l'ensemble d'occultants du plan
/// (pré-filtre géométrique avec marge, puis test exact sur les positions retardées) est celui d'un balayage exhaustif des paires
/// sur les positions retardées (`penumbra_reach` de référence), et les paires lues sont bien moins nombreuses que les paires
/// possibles.
#[test]
fn the_prefilter_loses_no_pair_the_retarded_positions_touch() {
    let mut seed = 0x1234_5678_9ABC_DEF1_u64;
    let mut next = move || {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    let mut bodies = Vec::new();
    let mut velocities = Vec::new();
    for i in 0..60_u64 {
        let c = DVec3::new(
            -1.0e9 + 2.0e9 * next(),
            4.0e8 * (next() - 0.5),
            4.0e8 * (next() - 0.5),
        );
        bodies.push(body(i, c, 1.0e7 + 1.5e8 * next(), "mars"));
        let dir = DVec3::new(next() - 0.5, next() - 0.5, next() - 0.5).normalize();
        velocities.push((i, dir * 2.9e-4 * C_M_PER_S));
    }
    let sun = pos(DVec3::new(SUN_X, 0.0, 0.0));
    let source = Uniform::new(sun, &bodies, &velocities);
    let f = frame(&bodies, 1.0, Some(&source));
    let sources = ShadowSources { frame: &f };
    let mut plan = ShadowPlan::default();
    plan.build(&sources);
    let mut total_hits = 0;
    let mut reads = 0;
    for r in 0..bodies.len() {
        let recv = bodies[r].position;
        let sun_ret = Uniform::retarded(recv, sun, DVec3::ZERO);
        let mut expected: Vec<(f64, DVec3)> = (0..bodies.len())
            .filter(|&o| o != r)
            .filter_map(|o| {
                let ret = Uniform::retarded(recv, bodies[o].position, velocities[o].1);
                penumbra_reach(
                    UniversePos::delta_m(ret, sun_ret),
                    SUN_RADIUS_M,
                    bodies[o].radius_m,
                    UniversePos::delta_m(ret, recv),
                    bodies[r].radius_m,
                )
                .map(|score| (score, UniversePos::delta_m(recv, ret)))
            })
            .collect();
        expected.sort_by(|a, b| a.0.total_cmp(&b.0));
        source.calls.set(0);
        let (set, stats) = plan.set_for(&sources, r, DQuat::IDENTITY, None);
        reads += source.calls.get();
        let kept = expected.len().min(MAX_OCCLUDERS);
        assert_eq!(set.count(), kept, "récepteur {r}");
        assert_eq!(stats.dropped_occluders as usize, expected.len() - kept);
        for (i, (_, rel)) in expected.iter().take(kept).enumerate() {
            let got = DVec3::new(
                f64::from(set.occ[i][0]),
                f64::from(set.occ[i][1]),
                f64::from(set.occ[i][2]),
            );
            assert!(
                (got - *rel).length() <= 1.0e-6 * rel.length() + 1.0,
                "récepteur {r}, occultant {i}"
            );
        }
        total_hits += expected.len();
    }
    assert!(
        total_hits > 20,
        "la scène doit contenir des paires touchées ({total_hits})"
    );
    let exhaustive = bodies.len() * bodies.len();
    assert!(
        reads * 3 < exhaustive,
        "le pré-filtre doit éviter la plupart des lectures : {reads} sur {exhaustive}"
    );
}

#[test]
fn the_prefilter_margin_bounds_the_displacement_of_the_two_ends() {
    // Terre-Lune : décalage de la Lune au plus 3e-4 x 3,844e8 = 1,15e5 m ; la marge le couvre (facteur 2 et pente du cône).
    let margin = prefilter_margin_m(3.844e8, AU_M, 3.844e8, AU_M, V_OVER_C_MAX);
    assert!(margin > V_OVER_C_MAX * 3.844e8);
    assert!(margin.is_finite());
}

/// Revue m2 : un corps de 0,05 c (les événements acceptent jusqu'à 0,1 c) dont l'ombre n'atteint le récepteur qu'à sa position
/// retardée. Avec la borne plancher de 3e-4 le pré-filtre perd la paire ; avec la borne de l'image elle est gardée.
#[test]
fn a_fast_body_is_kept_with_the_speed_bound_of_the_image_and_lost_with_the_floor() {
    let reach = lateral_reach_m();
    // Terre rapide : `v tau` = 0,05 c x 1,28 s = 1,9e7 m vers la Lune, qui est à 1,5e7 m de la pénombre géométrique.
    let bodies = earth_moon(-3.844e8, reach + 1.5e7);
    let velocity = [(1, DVec3::new(0.0, -0.05 * C_M_PER_S, 0.0))];
    let mut source = Uniform::new(pos(DVec3::new(SUN_X, 0.0, 0.0)), &bodies, &velocity);
    let count = |source: &Uniform| {
        let f = frame(&bodies, 1.0, Some(source));
        shadow_set_for(&ShadowSources { frame: &f }, 1, DQuat::IDENTITY)
            .0
            .count()
    };
    assert_eq!(count(&source), 0, "borne plancher : paire perdue");
    source.speed_bound = 0.05 * 1.5;
    assert_eq!(count(&source), 1, "borne de l'image : paire gardée");
}
