//! Tests CPU de la construction des occultants et de la cohérence du shader (sans GPU). Les tests GPU sont dans
//! `gpu_tests.rs`.

#![allow(clippy::disallowed_methods)]

use glam::{DQuat, DVec3};
use pandora_coords::{CameraView, UniversePos};

use super::*;
use crate::frame::{BodyDraw, MaterialKey, RenderFrame};
use crate::photometry::AU_M;
use crate::photometry::SUN_RADIUS_M;

pub(super) const EARTH_R: f64 = 6_371_008.4;
pub(super) const MOON_R: f64 = 1_737_400.0;
const SUN_X: f64 = AU_M;

fn pos(v: DVec3) -> UniversePos {
    UniversePos::try_from_meters(v).expect("position finie")
}

pub(super) fn body(key: u64, center: DVec3, radius: f64, material: &str) -> BodyDraw {
    BodyDraw {
        key,
        position: pos(center),
        radius_m: radius,
        orientation: DQuat::IDENTITY,
        material: MaterialKey(material.to_owned()),
        shape: None,
        emission: (material == "sun").then(crate::Emission::sun),
        tint: None,
    }
}

fn frame<'a>(bodies: &'a [BodyDraw], scale: f64) -> RenderFrame<'a> {
    RenderFrame {
        camera: CameraView::looking_along(UniversePos::ORIGIN, DVec3::X, DVec3::Y, 1.0),
        // Fuite bornée et assumée (outil de test) : la frame emprunte ses sources.
        lights: vec![crate::LightSource::sun(pos(DVec3::new(SUN_X, 0.0, 0.0)))].leak(),
        bodies,
        points: &[],
        markers: &[],
        radius_scale: scale,
        t_tdb_s: 0.0,
        light_time: None,
    }
}

/// Terre à l'origine, Lune derrière elle (côté opposé au Soleil, +X vers le Soleil), à `lateral` m de l'axe.
fn eclipse_bodies(lateral: f64) -> [BodyDraw; 2] {
    [
        body(1, DVec3::ZERO, EARTH_R, "earth"),
        body(2, DVec3::new(-3.844e8, lateral, 0.0), MOON_R, "moon"),
    ]
}

#[test]
fn the_shadow_set_is_240_bytes_like_the_wgsl_struct() {
    assert_eq!(std::mem::size_of::<ShadowSet>(), 240);
}

#[test]
fn the_moon_in_the_earth_shadow_gets_an_enlarged_refracting_occluder() {
    let bodies = eclipse_bodies(0.0);
    let f = frame(&bodies, 1.0);
    let (set, stats) = shadow_set_for(&ShadowSources { frame: &f }, 1, DQuat::IDENTITY);
    assert_eq!(set.count(), 1);
    assert_eq!(stats, ShadowStats::default());
    // Terre relative à la Lune : +X, rayon agrandi de 1/85.
    assert!((f64::from(set.occ[0][0]) - 3.844e8).abs() < 100.0);
    let enlarged = EARTH_R * (1.0 + 1.0 / 85.0);
    assert!(
        (f64::from(set.occ[0][3]) - enlarged).abs() < 1.0,
        "{}",
        set.occ[0][3]
    );
    assert_eq!(set.aux[0][0], 1.0, "la Terre réfracte (Lune cuivrée)");
    // Le Soleil est le Soleil réel, jamais un occultant.
    assert!((f64::from(set.sun[3]) - SUN_RADIUS_M).abs() < 100.0);
    // La Lune est dans l'ombre : q < 1 sur l'axe.
    let q = copper_q(&set, 0, DVec3::ZERO).expect("dans le domaine");
    assert!((q - 0.0).abs() < 1e-3, "sur l'axe : q = {q}");
}

#[test]
fn the_earth_in_the_moons_shadow_gets_a_plain_occluder_without_refraction() {
    // Éclipse de Soleil : Lune entre le Soleil et la Terre.
    let bodies = [
        body(1, DVec3::ZERO, EARTH_R, "earth"),
        body(2, DVec3::new(3.844e8, 0.0, 0.0), MOON_R, "moon"),
    ];
    let f = frame(&bodies, 1.0);
    let (set, _) = shadow_set_for(&ShadowSources { frame: &f }, 0, DQuat::IDENTITY);
    assert_eq!(set.count(), 1);
    assert_eq!(set.aux[0][0], 0.0);
    assert!(
        (f64::from(set.occ[0][3]) - MOON_R).abs() < 1.0,
        "la Lune n'est pas agrandie"
    );
}

#[test]
fn an_occluder_whose_penumbra_cannot_reach_the_receiver_is_not_kept() {
    // Lune hors de l'ombre (à 20 rayons terrestres de l'axe) : ni occultante pour la Terre ni récepteur de son ombre.
    let bodies = eclipse_bodies(20.0 * EARTH_R);
    let f = frame(&bodies, 1.0);
    let sources = ShadowSources { frame: &f };
    assert_eq!(shadow_set_for(&sources, 1, DQuat::IDENTITY).0.count(), 0);
    // La Lune ne projette pas non plus d'ombre sur la Terre (Terre du côté éclairé de la Lune).
    assert_eq!(shadow_set_for(&sources, 0, DQuat::IDENTITY).0.count(), 0);
}

#[test]
fn the_sun_and_test_keys_never_take_part() {
    let bodies = [
        body(1, DVec3::ZERO, EARTH_R, "earth"),
        body(
            2,
            DVec3::new(-3.844e8, 0.0, 0.0),
            MOON_R,
            "test:sphere:ffffff",
        ),
        body(3, DVec3::new(SUN_X, 0.0, 0.0), 6.957e8, "sun"),
    ];
    let f = frame(&bodies, 1.0);
    let sources = ShadowSources { frame: &f };
    // Le Soleil occulterait la Terre s'il comptait : il est exclu ; la sphère de test aussi.
    assert_eq!(shadow_set_for(&sources, 0, DQuat::IDENTITY).0.count(), 0);
    assert_eq!(shadow_set_for(&sources, 1, DQuat::IDENTITY).0.count(), 0);
    assert_eq!(shadow_set_for(&sources, 2, DQuat::IDENTITY).0.count(), 0);
}

/// D116 : en mode d'affichage agrandi, ni ombre ni éclipse, Lune cuivrée comprise : ensemble vide pour tous les récepteurs,
/// donc `F = 1` en tout point (et rien à rendre de la lumière réfractée). L'identité des images est prouvée côté GPU
/// (`tests/shadows_eclipse.rs`).
#[test]
fn d116_the_enlarged_display_mode_has_no_shadow_at_all() {
    let bodies = eclipse_bodies(0.0);
    for scale in [1.000_001, 2.0, 20.0] {
        let f = frame(&bodies, scale);
        let sources = ShadowSources { frame: &f };
        for receiver in 0..2 {
            let (set, stats) = shadow_set_for(&sources, receiver, DQuat::IDENTITY);
            assert_eq!(
                set,
                ShadowSet::EMPTY,
                "échelle {scale}, récepteur {receiver}"
            );
            assert_eq!(stats, ShadowStats::default());
            for x in [
                DVec3::ZERO,
                DVec3::new(0.0, 1.0e6, 0.0),
                DVec3::new(2.0e6, 0.0, 0.0),
            ] {
                assert_eq!(cpu_sun_fraction(&set, x), 1.0);
                assert_eq!(copper_q(&set, 0, x), None);
            }
        }
    }
    // Contrôle négatif : à l'échelle réelle, la même scène a bien un occultant.
    let f = frame(&bodies, 1.0);
    assert_eq!(
        shadow_set_for(&ShadowSources { frame: &f }, 1, DQuat::IDENTITY)
            .0
            .count(),
        1
    );
}

#[test]
fn too_many_occluders_are_counted_and_the_closest_to_the_axis_are_kept() {
    // Six petits corps alignés derrière une grande sphère réceptrice : seuls MAX_OCCLUDERS sont retenus.
    let mut bodies = vec![body(0, DVec3::new(-5.0e8, 0.0, 0.0), 1.0e7, "mars")];
    for i in 0..6_u32 {
        let y = 1.0e6 * f64::from(i + 1);
        bodies.push(body(
            u64::from(i) + 1,
            DVec3::new(-1.0e8, y, 0.0),
            1.0e6,
            "moon",
        ));
    }
    let f = frame(&bodies, 1.0);
    let (set, stats) = shadow_set_for(&ShadowSources { frame: &f }, 0, DQuat::IDENTITY);
    assert_eq!(set.count(), MAX_OCCLUDERS);
    assert_eq!(stats.dropped_occluders, 2);
    // Les retenus sont les plus proches de l'axe : décalages relatifs en y de 1e6 à 4e6.
    let worst = (0..MAX_OCCLUDERS)
        .map(|i| f64::from(set.occ[i][1]).abs())
        .fold(0.0, f64::max);
    assert!(worst <= 4.0e6 + 1.0, "{worst}");
}

/// M2 : plus de coupure globale. Mille corps dans la frame : l'éclipse de la Lune dans l'ombre de la Terre reste calculée, et
/// la pénombre ne retient que les occultants qui peuvent la toucher.
#[test]
fn there_is_no_global_body_cap_and_the_eclipse_survives_a_thousand_bodies() {
    let mut bodies = Vec::from(eclipse_bodies(0.0));
    for i in 0..1000_u32 {
        // Corps éloignés de l'axe Soleil-Terre (de 1e10 à 1e11 m) : aucun ne touche la Terre ni la Lune.
        let a = f64::from(i) * 0.37;
        let r = 1.0e10 + 9.0e7 * f64::from(i);
        bodies.push(body(
            u64::from(i) + 10,
            DVec3::new(-2.0e9 + 5.0e8 * a.cos(), r * a.cos(), r * a.sin()),
            2.0e6,
            "mars",
        ));
    }
    let f = frame(&bodies, 1.0);
    let sources = ShadowSources { frame: &f };
    let mut plan = ShadowPlan::default();
    plan.build(&sources);
    assert_eq!(plan.participants(), 1002);
    let (set, stats) = plan.set_for(&sources, 1, DQuat::IDENTITY, None);
    assert_eq!(set.count(), 1, "la Terre occulte toujours la Lune");
    assert_eq!(stats, ShadowStats::default());
    assert_eq!(set.aux[0][0], 1.0);
}

/// Le pré-filtrage du plan (quantités précalculées en repère Soleil) retient exactement les couples de `penumbra_reach`.
#[test]
fn the_plan_filter_agrees_with_the_reference_penumbra_test() {
    let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
    let mut next = move || {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    let mut bodies = Vec::new();
    for i in 0..60_u64 {
        // Nuage de corps de 1e6 à 5e7 m de rayon dans une boule de 4e9 m, à 1 au du Soleil (axe +X).
        let c = DVec3::new(
            -1.0e9 + 2.0e9 * next(),
            4.0e8 * (next() - 0.5),
            4.0e8 * (next() - 0.5),
        );
        bodies.push(body(i, c, 1.0e7 + 1.5e8 * next(), "mars"));
    }
    let f = frame(&bodies, 1.0);
    let sources = ShadowSources { frame: &f };
    let mut plan = ShadowPlan::default();
    plan.build(&sources);
    let sun = UniversePos::delta_m(UniversePos::ORIGIN, f.lights[0].position);
    let mut checked = 0;
    for r in 0..bodies.len() {
        let (set, stats) = plan.set_for(&sources, r, DQuat::IDENTITY, None);
        let recv = UniversePos::delta_m(UniversePos::ORIGIN, bodies[r].position);
        let mut expected: Vec<f64> = (0..bodies.len())
            .filter(|&o| o != r)
            .filter_map(|o| {
                let occ = UniversePos::delta_m(UniversePos::ORIGIN, bodies[o].position);
                penumbra_reach(
                    sun - occ,
                    SUN_RADIUS_M,
                    bodies[o].radius_m,
                    recv - occ,
                    bodies[r].radius_m,
                )
            })
            .collect();
        expected.sort_by(f64::total_cmp);
        let n = expected.len();
        assert_eq!(
            set.count() + stats.dropped_occluders as usize,
            n,
            "récepteur {r}"
        );
        checked += n;
    }
    assert!(
        checked > 50,
        "le jeu d'essai doit contenir des couples pertinents : {checked}"
    );
}

/// m3 : les constantes WGSL du shader des sphères sont celles de Rust (comme pour `SH_GL_T`).
#[test]
fn the_sphere_shader_constants_are_the_rust_constants() {
    const SPHERE: &str = include_str!("../../shaders/planet/sphere.wgsl");
    let number = |name: &str| -> f64 {
        let start = SPHERE.find(&format!("const {name}")).expect(name);
        let line = SPHERE[start..].lines().next().expect("ligne");
        let value = line
            .split('=')
            .nth(1)
            .expect("=")
            .trim()
            .trim_end_matches(';');
        value
            .trim_end_matches(['u', 'f'])
            .parse()
            .unwrap_or_else(|_| panic!("{name} : {value}"))
    };
    assert_eq!(number("UMBRA_COUNT") as usize, umbra::Q_COUNT);
    assert!((number("UMBRA_Q_MAX") - umbra::Q_MAX).abs() < 1e-12);
    assert!((number("COPPER_T_MIN") / COPPER_T_MIN_M - 1.0).abs() < 1e-3);
    assert!((number("COPPER_T_MAX") / COPPER_T_MAX_M - 1.0).abs() < 1e-3);
    // Le tableau uniforme du profil (96 lignes) contient la table.
    assert!(SPHERE.contains("array<vec4<f32>, 96>"));
    const { assert!(umbra::Q_COUNT <= 96) };
    // Les constantes de la fonction d'ombre : nombre de nœuds de la quadrature et nombre d'occultants.
    assert!(SHADER_PART.contains(&format!("SHADOW_MAX_OCCLUDERS: u32 = {MAX_OCCLUDERS}u")));
}

#[test]
fn penumbra_reach_follows_the_outer_cone() {
    // Lune (rayon 1 737 km) à 1 au du Soleil ; récepteur ponctuel à 384 400 km derrière elle. Pénombre : rayon de la Lune
    // plus 384 400 km x tan(gamma), tan(gamma) ~ (R_s + R_m) / D = 4,65e-3 + 1,2e-5 : environ 3,5 millions de mètres.
    let sun_rel = DVec3::new(AU_M, 0.0, 0.0);
    let reach = |lateral: f64| {
        penumbra_reach(
            sun_rel,
            SUN_RADIUS_M,
            MOON_R,
            DVec3::new(-3.844e8, lateral, 0.0),
            0.0,
        )
    };
    assert!(reach(0.0).is_some());
    assert!(reach(3.4e6).is_some());
    assert!(
        reach(3.7e6).is_none(),
        "au-delà du rayon de pénombre de 3,52e6 m"
    );
    // Récepteur du côté Soleil de l'occultant : rien.
    assert!(
        penumbra_reach(
            sun_rel,
            SUN_RADIUS_M,
            MOON_R,
            DVec3::new(3.844e8, 0.0, 0.0),
            0.0
        )
        .is_none()
    );
}

#[test]
fn the_cpu_fraction_of_a_set_matches_the_disc_model_for_the_moon_in_the_umbra_and_penumbra() {
    let bodies = eclipse_bodies(0.0);
    let f = frame(&bodies, 1.0);
    let (set, _) = shadow_set_for(&ShadowSources { frame: &f }, 1, DQuat::IDENTITY);
    // Centre de la Lune : ombre pleine (r_u = 4 675 km). 4 000 km de l'axe : encore dans l'ombre. 5 500 km : pénombre.
    assert_eq!(cpu_sun_fraction(&set, DVec3::ZERO), 0.0);
    assert_eq!(cpu_sun_fraction(&set, DVec3::new(0.0, 4.0e6, 0.0)), 0.0);
    let pen = cpu_sun_fraction(&set, DVec3::new(0.0, 5.5e6, 0.0));
    assert!(pen > 0.0 && pen < 0.5, "{pen}");
    assert_eq!(cpu_sun_fraction(&set, DVec3::new(0.0, 2.0e7, 0.0)), 1.0);
}

#[test]
fn the_shadow_wgsl_is_valid_and_its_nodes_are_the_gauss_legendre_nodes() {
    let module = naga::front::wgsl::parse_str(SHADER_PART).expect("WGSL valide");
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .expect("module valide");
    // Les tableaux SH_GL_T et SH_GL_W du shader sont ceux de `disc::gauss_legendre_unit(8)`.
    let nodes = disc::gauss_legendre_unit(disc::GL_NODES);
    let parse = |name: &str| -> Vec<f64> {
        let start = SHADER_PART.find(name).expect("constante") + name.len();
        let body = &SHADER_PART[start..];
        let open = body.find('(').expect("(") + 1;
        let close = body.find(')').expect(")");
        body[open..close]
            .split(',')
            .filter_map(|t| t.trim().parse::<f64>().ok())
            .collect()
    };
    let (t, w) = (parse("SH_GL_T"), parse("SH_GL_W"));
    assert_eq!((t.len(), w.len()), (disc::GL_NODES, disc::GL_NODES));
    for (k, &(x, weight)) in nodes.iter().enumerate() {
        assert!((t[k] - x).abs() < 1e-7, "nœud {k} : {} / {x}", t[k]);
        assert!(
            (w[k] - weight).abs() < 1e-7,
            "poids {k} : {} / {weight}",
            w[k]
        );
    }
    // Constantes de l'assombrissement : celles de `photometry`.
    let [a0, a1, a2] = crate::photometry::SUN_LIMB_DARKENING;
    for (name, value) in [
        ("SH_A0: f32 =", a0),
        ("SH_A1: f32 =", a1),
        ("SH_A2: f32 =", a2),
    ] {
        let start = SHADER_PART.find(name).expect(name) + name.len();
        let end = SHADER_PART[start..].find(';').expect(";");
        let parsed: f64 = SHADER_PART[start..start + end]
            .trim()
            .parse()
            .expect("nombre");
        assert!((parsed - value).abs() < 1e-12, "{name}");
    }
    // `SH_TOTAL` recalculé depuis la loi, puis lu dans le shader (littéral f32 : 1e-7 près).
    let from_law = a0 / 2.0 + a1 / 3.0 + a2 / 4.0;
    assert!((from_law - disc::total_flux()).abs() < 1e-12);
    let start = SHADER_PART.find("SH_TOTAL: f32 =").expect("SH_TOTAL") + "SH_TOTAL: f32 =".len();
    let end = SHADER_PART[start..].find(';').expect(";");
    let total: f64 = SHADER_PART[start..start + end]
        .trim()
        .parse()
        .expect("nombre");
    assert!(
        (total - from_law).abs() < 1e-7,
        "SH_TOTAL {total} / {from_law}"
    );
}
