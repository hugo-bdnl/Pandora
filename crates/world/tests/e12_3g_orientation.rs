//! Lot 3g d'E1.2 (D136, CA-128, `TOL-80`) : orientation publiée de chaque corps, au travers du produit (monde, vue de publication,
//! hôte). Référence : `docs/physics/orientation-corps.md` § 8.1 (12 cas, colonnes Horizons et « Modèle »).
//!
//! | Test | Contrôle |
//! |---|---|
//! | `e12_3g_the_twelve_cases_match_horizons` | `TOL-80` (a) : axe, longitude et latitude contre Horizons (quantités 32 et 14) |
//! | `e12_3g_the_twelve_cases_match_the_model_columns` | `TOL-80` (b) : mêmes grandeurs contre les colonnes « Modèle », 3e-5 degré |
//! | `e12_3g_the_render_axis_is_the_zonal_pole_for_every_body` | `TOL-80` (c) : `q * Y` = `IauPole::direction_at` (1e-12 rad), 26 corps ; et `World::zonal_pole` |
//! | `e12_3g_the_identity_fails_every_case` | `TOL-80` (d) : avec `DQuat::IDENTITY`, (a) échoue sur chacun des 12 cas, axe >= 85,8 degrés |
//! | `e12_3g_the_view_and_the_world_publish_the_same_bits` | `World::publish` et `PublishView::publish` : mêmes quaternions, bit à bit |
//! | `e12_3g_saturn_subsolar_latitude_is_minus_6_29_degrees` | latitude subsolaire de Saturne le 2026-07-01 : -6,29 degrés |
//! | `e12_3g_uranus_lies_on_its_side` | Uranus : pôle à 82,23 degrés de la normale de l'orbite, latitude subsolaire 72,3 degrés |
//! | `e12_3g_synchronous_bodies_show_the_same_face_to_their_planet` | Lune (8 degrés), Io, Titan, Triton, Charon... (6 degrés) : longitude sous la planète |
//! | `e12_3g_the_same_date_gives_the_same_bits_after_a_rewind_and_a_jump` | retour arrière, pause, saut : fonction pure de `t` |
//! | `e12_3g_a_created_body_named_earth_is_not_oriented` | corps créé nommé « Earth » : identité ; la vraie Terre non |
//! | `e12_3g_a_body_without_elements_stays_unrotated` | Soleil sans élément dans les données : identité |
//! | `e12_3g_a_loaded_game_and_an_imported_scenario_are_oriented_like_the_live_world` | partie rechargée, scénario importé : mêmes quaternions que le monde vivant |
//! | `e12_3g_the_host_publishes_the_orientation_at_the_frame_time` | hôte : image à `t` du saut, orientation à `t` |

mod p5a_common;
mod p6d_common;
mod p8b_common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use glam::{DQuat, DVec3};
use p5a_common::{Fixture, default_policy, new_bare_world_at, new_world};
use pandora_model::ObjectId;
use pandora_sim::constants::DAY_S;
use pandora_sim::det_math::{atan2, sin};
use pandora_world::host::{HostCommand, spawn};
use pandora_world::orientation::{orientation_at, orientation_pole};
use pandora_world::zonal::iau_pole;
use pandora_world::{FrameState, ObjectSample, World};
use serde_json::json;

/// Un cas de `orientation-corps.md` § 8.1.
struct Case {
    name: &'static str,
    /// Numéro Horizons de l'objet du produit.
    body: &'static str,
    /// Date : indice de `DATES`.
    date: usize,
    /// `t` au corps, s TDB.
    t_s: f64,
    /// Direction ICRF unitaire du corps vers l'observateur.
    u: [f64; 3],
    /// Horizons : longitude est, latitude centrique, pôle alpha, delta (degrés).
    hz: [f64; 4],
    /// Colonnes « Modèle ».
    model: [f64; 4],
    kind: Kind,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Iau,
    Moon,
    Earth,
}

const DATES: [&str; 3] = ["1976-07-01", "2026-07-01", "2076-07-01"];

#[rustfmt::skip]
const CASES: [Case; 12] = [
    Case { name: "Terre 2026", body: "399", date: 1, t_s: 836_178_692.717, u: [-0.161_711_225, 0.905_430_095, 0.392_486_717],
        hz: [3.38081, 23.08476, 0.63536, 89.85156], model: [3.46634, 23.08286, 359.83015, 89.85241], kind: Kind::Earth },
    Case { name: "Terre 1976", body: "399", date: 0, t_s: -741_658_107.349, u: [-0.175_142_320, 0.903_281_432, 0.391_673_106],
        hz: [3.27015, 23.08084, 181.08214, 89.87043], model: [3.33269, 23.08316, 0.15065, 90.13090], kind: Kind::Earth },
    Case { name: "Lune 2026", body: "301", date: 1, t_s: 836_179_198.656, u: [-0.435_115_560, 0.804_618_796, 0.404_058_217],
        hz: [356.78202, 3.85791, 271.87964, 67.95253], model: [356.78003, 3.85778, 271.87897, 67.95227], kind: Kind::Moon },
    Case { name: "Mars 2076", body: "499", date: 2, t_s: 2_414_101_622.253, u: [0.680_586_350, 0.672_704_736, 0.290_293_918],
        hz: [161.76522, 15.12418, 317.59800, 52.83920], model: [161.76527, 15.12418, 317.59800, 52.83920], kind: Kind::Iau },
    Case { name: "Jupiter 2026", body: "599", date: 1, t_s: 836_176_567.078, u: [0.556_085_690, -0.758_921_887, -0.338_830_747],
        hz: [79.72659, 0.72458, 268.05767, 64.49668], model: [79.72899, 0.72458, 268.05767, 64.49668], kind: Kind::Iau },
    Case { name: "Saturne 2026", body: "699", date: 1, t_s: 836_174_478.095, u: [-0.990_160_457, -0.139_148_234, -0.014_833_673],
        hz: [119.22382, -6.29187, 40.57946, 83.53594], model: [119.22571, -6.29187, 40.57946, 83.53594], kind: Kind::Iau },
    Case { name: "Uranus 2026", body: "799", date: 1, t_s: 836_169_490.466, u: [-0.475_514_975, -0.808_264_556, -0.347_266_347],
        hz: [246.74882, 72.31501, 257.31100, -15.17500], model: [246.74833, 72.31501, 257.31100, -15.17500], kind: Kind::Iau },
    Case { name: "Io 2026", body: "501", date: 1, t_s: 836_179_198.593, u: [0.996_394_972, 0.069_388_162, 0.048_809_242],
        hz: [0.07835, -0.00224, 268.10249, 64.48280], model: [0.07836, -0.00224, 268.10249, 64.48280], kind: Kind::Iau },
    Case { name: "Titan 2026", body: "606", date: 1, t_s: 836_179_195.848, u: [0.509_348_998, -0.860_467_616, 0.012_612_691],
        hz: [4.55015, -0.29198, 39.48270, 83.42790], model: [4.55016, -0.29198, 39.48270, 83.42790], kind: Kind::Iau },
    Case { name: "Miranda 2076", body: "705", date: 2, t_s: 2_414_102_399.566, u: [-0.901_655_702, 0.277_546_939, -0.331_639_400],
        hz: [1.51043, -0.17974, 256.95753, -10.87489], model: [1.51043, -0.17974, 256.95753, -10.87489], kind: Kind::Iau },
    Case { name: "Triton 1976", body: "801", date: 0, t_s: -741_657_601.183, u: [-0.927_166_339, -0.365_170_679, 0.083_743_383],
        hz: [2.70962, 0.02164, 293.30776, 20.84461], model: [2.70962, 0.02164, 293.30776, 20.84461], kind: Kind::Iau },
    Case { name: "Neptune 2076", body: "899", date: 2, t_s: 2_414_087_443.176, u: [0.389_564_280, -0.848_923_948, -0.357_166_350],
        hz: [122.18612, 25.84150, 299.78972, 43.05741], model: [122.18664, 25.84150, 299.78972, 43.05741], kind: Kind::Iau },
];

fn deg(rad: f64) -> f64 {
    rad.to_degrees()
}

fn asin(x: f64) -> f64 {
    atan2(x, (1.0 - x * x).max(0.0).sqrt())
}

/// Direction ICRF d'ascension droite et déclinaison données (degrés).
fn direction(alpha_deg: f64, delta_deg: f64) -> DVec3 {
    let (a, d) = (alpha_deg.to_radians(), delta_deg.to_radians());
    let cos_d = pandora_sim::det_math::cos(d);
    DVec3::new(
        cos_d * pandora_sim::det_math::cos(a),
        cos_d * sin(a),
        sin(d),
    )
}

/// Angle entre deux directions, degrés (stable aux petits angles).
fn angle_deg(a: DVec3, b: DVec3) -> f64 {
    deg(atan2(a.cross(b).length(), a.dot(b)))
}

fn wrap_deg(x: f64) -> f64 {
    (x + 180.0).rem_euclid(360.0) - 180.0
}

/// Longitude est et latitude (degrés) du point de la surface vu dans la direction ICRF `u`, orientation `q` (§ 8.1).
fn lon_lat(q: DQuat, u: DVec3) -> (f64, f64) {
    let b = q.inverse() * u;
    (deg(atan2(-b.z, b.x)).rem_euclid(360.0), deg(asin(b.y)))
}

/// Écarts d'un quaternion à une référence `[lon, lat, alpha, delta]` : (axe, longitude, latitude), degrés.
fn gaps(q: DQuat, u: DVec3, reference: [f64; 4]) -> (f64, f64, f64) {
    let (lon, lat) = lon_lat(q, u);
    let axis = angle_deg(q * DVec3::Y, direction(reference[2], reference[3]));
    (
        axis,
        wrap_deg(lon - reference[0]).abs(),
        (lat - reference[1]).abs(),
    )
}

fn empty_frame() -> FrameState {
    FrameState {
        t_tdb_s: 0.0,
        objects: Vec::new(),
        test_mass_positions: Vec::new(),
        fidelity_by_region: Vec::new(),
    }
}

fn sample_of<'a>(frame: &'a FrameState, horizons_id: &str) -> &'a ObjectSample {
    frame
        .objects
        .iter()
        .find(|o| o.horizons_id.as_deref() == Some(horizons_id))
        .unwrap_or_else(|| panic!("objet {horizons_id} absent de l'image"))
}

/// Monde sans masse-test qui couvre `[t_lo ; t_hi]`.
fn world_covering(fx: &Fixture, t_lo: f64, t_hi: f64) -> World {
    let mut world = new_bare_world_at(fx, t_lo - 3600.0, 2);
    world.advance_to(t_hi + 3600.0).expect("avance");
    world
}

/// Un monde par date de `DATES`, couvrant tous les cas de la date.
fn worlds(fx: &Fixture) -> Vec<World> {
    (0..DATES.len())
        .map(|date| {
            let times = CASES.iter().filter(|c| c.date == date).map(|c| c.t_s);
            let lo = times.clone().fold(f64::INFINITY, f64::min);
            let hi = times.fold(f64::NEG_INFINITY, f64::max);
            world_covering(fx, lo, hi)
        })
        .collect()
}

/// Orientation publiée par le monde du cas, à `t` du cas.
fn published(world: &World, case: &Case) -> DQuat {
    let mut frame = empty_frame();
    world.publish(case.t_s, &mut frame).expect("publication");
    assert_eq!(frame.t_tdb_s, case.t_s);
    sample_of(&frame, case.body).orientation
}

fn tolerance_a(kind: Kind) -> (f64, f64, f64) {
    match kind {
        Kind::Iau => (0.001, 0.005, 0.005),
        Kind::Moon => (0.01, 0.01, 0.01),
        Kind::Earth => (0.005, 0.25, 0.005),
    }
}

#[test]
fn e12_3g_the_twelve_cases_match_horizons() {
    let fx = Fixture::load();
    let worlds = worlds(&fx);
    println!("cas | axe (deg) | lon (deg) | lat (deg) | tolérance axe/lon/lat");
    for case in &CASES {
        let q = published(&worlds[case.date], case);
        let (axis, lon, lat) = gaps(q, DVec3::from_array(case.u), case.hz);
        let (t_axis, t_lon, t_lat) = tolerance_a(case.kind);
        println!(
            "{} ({}) | {axis:.6} | {lon:.6} | {lat:.6} | {t_axis} / {t_lon} / {t_lat}",
            case.name, DATES[case.date]
        );
        assert!(axis <= t_axis, "{} : axe {axis}", case.name);
        assert!(lon <= t_lon, "{} : longitude {lon}", case.name);
        assert!(lat <= t_lat, "{} : latitude {lat}", case.name);
    }
}

#[test]
fn e12_3g_the_twelve_cases_match_the_model_columns() {
    let fx = Fixture::load();
    let worlds = worlds(&fx);
    for case in &CASES {
        let q = published(&worlds[case.date], case);
        let (axis, lon, lat) = gaps(q, DVec3::from_array(case.u), case.model);
        println!(
            "{} | modèle : axe {axis:.2e} lon {lon:.2e} lat {lat:.2e}",
            case.name
        );
        for (what, gap) in [("axe", axis), ("longitude", lon), ("latitude", lat)] {
            assert!(gap <= 3.0e-5, "{} : {what} {gap} degré", case.name);
        }
    }
}

#[test]
fn e12_3g_the_identity_fails_every_case() {
    // Contrôle négatif (CA-128, TOL-80 (d)) : la même mesure avec `DQuat::IDENTITY` doit sortir de (a) sur chaque cas.
    for case in &CASES {
        let (axis, lon, lat) = gaps(DQuat::IDENTITY, DVec3::from_array(case.u), case.hz);
        let (t_axis, t_lon, t_lat) = tolerance_a(case.kind);
        assert!(
            axis > t_axis || lon > t_lon || lat > t_lat,
            "{} : l'identité passerait (a)",
            case.name
        );
        assert!(axis >= 85.8, "{} : axe de l'identité {axis}", case.name);
    }
}

#[test]
fn e12_3g_the_render_axis_is_the_zonal_pole_for_every_body() {
    let fx = Fixture::load();
    let worlds = worlds(&fx);
    let poles = fx.ds.subsystems.as_ref().expect("subsystems.json").poles();
    let mut checked = 0;
    for (date, world) in worlds.iter().enumerate() {
        let case = CASES.iter().find(|c| c.date == date).expect("un cas");
        let mut frame = empty_frame();
        world.publish(case.t_s, &mut frame).expect("publication");
        for object in &frame.objects {
            let hid = object.horizons_id.as_deref().expect("numéro Horizons");
            let (_, pole) = poles
                .iter()
                .find(|(h, _)| *h == hid)
                .unwrap_or_else(|| panic!("{hid} sans élément"));
            // Le pôle du zonal : `iau_pole` (le constructeur du champ zonal, sans W), `direction_at(t)`.
            let zonal = DVec3::from_array(iau_pole(pole).expect("pôle").direction_at(case.t_s));
            let axis = object.orientation * DVec3::Y;
            let gap = atan2(zonal.cross(axis).length(), zonal.dot(axis));
            assert!(gap <= 1.0e-12, "{hid} à {} : {gap} rad", DATES[date]);
            // Et la lecture du monde (panneau EF-44) pour les corps aplatis.
            if let Some(from_world) = world.zonal_pole(object.id, case.t_s).expect("pôle") {
                let from_world = DVec3::from_array(from_world);
                assert!(
                    atan2(from_world.cross(axis).length(), from_world.dot(axis)) <= 1.0e-12,
                    "{hid} : zonal_pole"
                );
                assert_eq!(from_world.to_array(), zonal.to_array(), "{hid}");
            }
            checked += 1;
        }
    }
    assert_eq!(checked, 3 * 26, "26 corps, 3 dates");
}

#[test]
fn e12_3g_the_view_and_the_world_publish_the_same_bits() {
    let fx = Fixture::load();
    let world = world_covering(&fx, 836_169_000.0, 836_180_000.0);
    let view = world.publication_view().expect("vue de publication");
    let mut from_world = empty_frame();
    let mut from_view = empty_frame();
    for t in [836_169_490.466, 836_174_478.095, 836_179_198.593] {
        world.publish(t, &mut from_world).expect("monde");
        view.publish(t, &mut from_view).expect("vue");
        assert_eq!(from_world.objects.len(), 26);
        for (a, b) in from_world.objects.iter().zip(&from_view.objects) {
            assert_eq!(a.id, b.id);
            assert_eq!(
                a.orientation.to_array().map(f64::to_bits),
                b.orientation.to_array().map(f64::to_bits),
                "{:?}",
                a.horizons_id
            );
            assert_ne!(a.orientation, DQuat::IDENTITY, "{:?}", a.horizons_id);
        }
    }
}

/// Image du monde de `world` à `t_s`.
fn frame_at(world: &World, t_s: f64) -> FrameState {
    let mut frame = empty_frame();
    world.publish(t_s, &mut frame).expect("publication");
    frame
}

/// Direction ICRF de `from` vers `to` dans l'image.
fn towards(frame: &FrameState, from: &str, to: &str) -> DVec3 {
    let (a, b) = (sample_of(frame, from), sample_of(frame, to));
    pandora_coords::UniversePos::delta_m(a.position, b.position).normalize()
}

#[test]
fn e12_3g_saturn_subsolar_latitude_is_minus_6_29_degrees() {
    let fx = Fixture::load();
    let t = 836_179_200.0; // 2026-07-01 12:00 TT
    let world = world_covering(&fx, t, t);
    let frame = frame_at(&world, t);
    let saturn = sample_of(&frame, "699");
    let (_, lat) = lon_lat(saturn.orientation, towards(&frame, "699", "10"));
    assert!((lat + 6.29).abs() <= 0.02, "latitude subsolaire {lat}");
    // L'identité donnerait un pôle dans le plan de l'équateur céleste : latitude subsolaire sans rapport.
    let (_, lat_identity) = lon_lat(DQuat::IDENTITY, towards(&frame, "699", "10"));
    assert!((lat_identity + 6.29).abs() > 1.0, "{lat_identity}");
}

#[test]
fn e12_3g_uranus_lies_on_its_side() {
    let fx = Fixture::load();
    let t = 836_179_200.0;
    let world = world_covering(&fx, t, t);
    let frame = frame_at(&world, t);
    let uranus = sample_of(&frame, "799");
    let (_, lat) = lon_lat(uranus.orientation, towards(&frame, "799", "10"));
    assert!((lat - 72.315).abs() <= 0.05, "latitude subsolaire {lat}");
    // Pôle contre la normale de l'orbite (position et vitesse héliocentriques de la planète) : 82,23 degrés (§ 8, bon sens).
    let state = world.state_at(uranus.id, t).expect("état");
    let helio = state.heliocentric.expect("héliocentrique");
    let normal = DVec3::from_array(helio.position_m)
        .cross(DVec3::from_array(helio.velocity_m_per_s))
        .normalize();
    let tilt = angle_deg(uranus.orientation * DVec3::Y, normal);
    assert!((tilt - 82.23).abs() <= 0.1, "{tilt}");
    // Les autres planètes (même tableau) : Saturne 26,73, Neptune 28,35, Jupiter 3,12, Terre 23,44, Mars 25,20.
    for (hid, expected) in [
        ("699", 26.73),
        ("899", 28.35),
        ("599", 3.12),
        ("399", 23.44),
        ("499", 25.20),
    ] {
        let o = sample_of(&frame, hid);
        let s = world
            .state_at(o.id, t)
            .expect("état")
            .heliocentric
            .expect("hélio");
        let n = DVec3::from_array(s.position_m)
            .cross(DVec3::from_array(s.velocity_m_per_s))
            .normalize();
        let tilt = angle_deg(o.orientation * DVec3::Y, n);
        assert!(
            (tilt - expected).abs() <= 0.1,
            "{hid} : {tilt} contre {expected}"
        );
    }
}

#[test]
fn e12_3g_synchronous_bodies_show_the_same_face_to_their_planet() {
    let fx = Fixture::load();
    let worlds = worlds(&fx);
    // (lune, planète, tolérance de longitude en degrés) : § 8, « 8 degrés pour la Lune et 6 pour les autres ».
    let pairs = [
        ("301", "399", 8.0),
        ("501", "599", 6.0),
        ("502", "599", 6.0),
        ("503", "599", 6.0),
        ("504", "599", 6.0),
        ("606", "699", 6.0),
        ("801", "899", 6.0),
        ("901", "999", 6.0),
        ("705", "799", 6.0),
        ("701", "799", 6.0),
        ("702", "799", 6.0),
        ("703", "799", 6.0),
        ("704", "799", 6.0),
    ];
    let mut identity_misses = 0;
    for (date, world) in worlds.iter().enumerate() {
        let t = CASES.iter().find(|c| c.date == date).expect("cas").t_s;
        let frame = frame_at(world, t);
        for (moon, planet, tol) in pairs {
            let q = sample_of(&frame, moon).orientation;
            let (lon, lat) = lon_lat(q, towards(&frame, moon, planet));
            assert!(
                wrap_deg(lon).abs() <= tol,
                "{moon} vu de {planet} le {} : longitude {lon}",
                DATES[date]
            );
            assert!(lat.abs() <= 7.5, "{moon} : latitude {lat}");
            // Contrôle négatif : l'identité ne tourne aucune face vers la planète (la longitude tombe où elle veut).
            let (lon_identity, _) = lon_lat(DQuat::IDENTITY, towards(&frame, moon, planet));
            identity_misses += usize::from(wrap_deg(lon_identity).abs() > tol);
        }
    }
    println!("identité : {identity_misses} faces sur 39 hors tolérance");
    assert!(identity_misses >= 30, "{identity_misses}");
    // Io sous Jupiter le 2026-07-01 : longitude ~0 (colonne Horizons : 0,078).
    let frame = frame_at(&worlds[1], CASES[7].t_s);
    let (lon, _) = lon_lat(
        sample_of(&frame, "501").orientation,
        towards(&frame, "501", "599"),
    );
    assert!(wrap_deg(lon).abs() <= 2.0, "Io : {lon}");
}

#[test]
fn e12_3g_the_same_date_gives_the_same_bits_after_a_rewind_and_a_jump() {
    let fx = Fixture::load();
    let t0 = p5a_common::t0();
    let mut world = new_bare_world_at(&fx, t0, 2);
    world.advance_to(t0 + 3.0 * DAY_S).expect("avance");
    let bits = |frame: &FrameState| -> Vec<[u64; 4]> {
        frame
            .objects
            .iter()
            .map(|o| o.orientation.to_array().map(f64::to_bits))
            .collect()
    };
    let at = t0 + 1.5 * DAY_S;
    let first = bits(&frame_at(&world, at));
    // Pause : la même date publiée de nouveau.
    assert_eq!(first, bits(&frame_at(&world, at)));
    // Une autre date, puis retour : mêmes bits ; et la date a bien changé l'orientation.
    let later = bits(&frame_at(&world, t0 + 2.9 * DAY_S));
    assert_ne!(first, later);
    // Retour arrière du monde, puis la même date.
    world.rewind_to(t0 + 1.0 * DAY_S).expect("retour arrière");
    assert_eq!(first, bits(&frame_at(&world, at)).as_slice());
    // Saut de date : le monde reconstruit publie, à la date cible, ce que publie un monde construit là.
    let target = t0 + 200.0 * DAY_S;
    world
        .jump_to_confirmed(&fx.root, &fx.ds, target)
        .expect("saut");
    let jumped = frame_at(&world, target);
    let fresh = frame_at(&world_covering(&fx, target, target), target);
    assert_eq!(bits(&jumped), bits(&fresh));
    assert!(
        jumped
            .objects
            .iter()
            .all(|o| o.orientation != DQuat::IDENTITY)
    );
}

#[test]
fn e12_3g_a_created_body_named_earth_is_not_oriented() {
    let fx = Fixture::load();
    let t0 = p5a_common::t0();
    // Registres livrés de `content` : le type `spawn-body` y est.
    let mut world = p6d_common::world(&fx, 2);
    let payload = json!({
        "object": p6d_common::OBJECT_PLACEHOLDER, "kind": "planet", "name": "Earth", "region": 0,
        "mass_kg": 5.972e24, "radius_m": 6.371e6,
        "trajectory": { "frame": "barycentric",
            "state": { "position_m": [-1.0e13, 2.0e12, 0.0], "velocity_m_per_s": [0.0, 0.0, 0.0] } },
    });
    let event = world
        .submit(p5a_common::kind("spawn-body"), t0 + DAY_S, payload)
        .expect("saisie");
    world.advance_to(t0 + 3.0 * DAY_S).expect("avance");
    assert_eq!(
        world.event_status(event),
        Some(pandora_world::EventStatus::Applied)
    );
    let frame = frame_at(&world, t0 + 2.0 * DAY_S);
    let created: Vec<&ObjectSample> = frame
        .objects
        .iter()
        .filter(|o| world.objects().get(o.id).is_some_and(|x| x.name == "Earth"))
        .collect();
    assert_eq!(created.len(), 2, "la vraie Terre et la créée");
    let real: Vec<&&ObjectSample> = created
        .iter()
        .filter(|o| o.horizons_id.as_deref() == Some("399"))
        .collect();
    let spawned: Vec<&&ObjectSample> = created
        .iter()
        .filter(|o| o.horizons_id.as_deref() != Some("399"))
        .collect();
    assert_eq!(real.len(), 1);
    assert_eq!(spawned.len(), 1);
    assert_ne!(real[0].orientation, DQuat::IDENTITY);
    assert_eq!(spawned[0].orientation, DQuat::IDENTITY);
    assert!(spawned[0].id >= ObjectId(1 << 32));
}

#[test]
fn e12_3g_a_body_without_elements_stays_unrotated() {
    let mut fx = Fixture::load();
    let subs = fx.ds.subsystems.as_mut().expect("subsystems.json");
    subs.orientations.retain(|o| o.horizons_id != "10");
    let t = 836_179_200.0;
    let world = world_covering(&fx, t, t);
    let frame = frame_at(&world, t);
    assert_eq!(sample_of(&frame, "10").orientation, DQuat::IDENTITY);
    assert_ne!(sample_of(&frame, "399").orientation, DQuat::IDENTITY);
}

#[test]
fn e12_3g_the_host_publishes_the_orientation_at_the_frame_time() {
    let fx = Fixture::load();
    let table_pole = {
        let subs = fx.ds.subsystems.as_ref().expect("subsystems.json");
        let poles = subs.poles();
        let (_, saturn) = poles.iter().find(|(h, _)| *h == "699").expect("Saturne");
        orientation_pole(saturn).expect("pôle")
    };
    let t0 = p5a_common::t0();
    let world = new_world(&fx, 2, default_policy());
    let host = spawn(world, fx.root, Arc::new(fx.ds)).expect("hôte");
    let deadline = Instant::now() + Duration::from_secs(120);
    host.send(HostCommand::Pause(true)).unwrap();
    while !host.clock().is_paused() {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(2));
    }
    // Saut de date : l'image prise à la date cible porte l'orientation de cette date.
    let target = t0 + 300.0 * DAY_S;
    host.send(HostCommand::JumpConfirmed(target)).unwrap();
    while host.earliest_tdb_s() != target {
        assert!(Instant::now() < deadline, "saut");
        std::thread::sleep(Duration::from_millis(2));
    }
    let mut frame = empty_frame();
    host.request_frame(target, false);
    host.take_frame(&mut frame);
    assert_eq!(frame.t_tdb_s, target);
    let saturn = sample_of(&frame, "699");
    assert_eq!(saturn.orientation, orientation_at(&table_pole, target));
    assert_ne!(saturn.orientation, DQuat::IDENTITY);
    host.stop().unwrap();
}

#[test]
fn e12_3g_a_loaded_game_and_an_imported_scenario_are_oriented_like_the_live_world() {
    use pandora_scenario::Settings;
    use pandora_world::GameMeta;
    let env = p8b_common::Env::load();
    let mut live = env.world(2);
    let t0 = p8b_common::t0();
    live.advance_to(t0 + 2.0 * DAY_S).expect("avance");
    let at = t0 + 1.0 * DAY_S;
    let expected = frame_at(&live, at);
    let meta = GameMeta {
        app_version: "0.0.0-test".to_owned(),
        build_id: "test-build".to_owned(),
        settings: Settings {
            solar_1pn: true,
            warp_s_per_s: 86_400.0,
            paused: true,
        },
        view: None,
    };
    let file = live.to_game(&meta).expect("partie");
    let (loaded, _) = World::from_game(
        p8b_common::registries(),
        &env.build(2, pandora_world::snapshots::SnapshotPolicy::default()),
        &file,
        &[],
    )
    .expect("chargement");
    let mut loaded = loaded;
    loaded.advance_to(t0 + 2.0 * DAY_S).expect("avance");
    let got = frame_at(&loaded, at);
    assert_eq!(expected.objects.len(), got.objects.len());
    for (a, b) in expected.objects.iter().zip(&got.objects) {
        assert_ne!(a.orientation, DQuat::IDENTITY, "{:?}", a.horizons_id);
        assert_eq!(
            a.orientation.to_array().map(f64::to_bits),
            b.orientation.to_array().map(f64::to_bits),
            "partie rechargée : {:?}",
            a.horizons_id
        );
    }
    // Scénario importé (même chemin que `jump_to` et le démarrage) : `p8b_common::through_file` puis `import`.
    let (scenario, _) = p8b_common::through_file(&live, t0 + 2.0 * DAY_S, "e12-3g");
    let (mut imported, _) = p8b_common::import(&env, &scenario, 2);
    imported.advance_to(t0 + 2.0 * DAY_S).expect("avance");
    let got = frame_at(&imported, at);
    for (a, b) in expected.objects.iter().zip(&got.objects) {
        assert_eq!(
            a.orientation.to_array().map(f64::to_bits),
            b.orientation.to_array().map(f64::to_bits),
            "scénario importé : {:?}",
            a.horizons_id
        );
    }
}
