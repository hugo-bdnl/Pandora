//! Lot 3c d'E1.2, CA-132 : les 12 lunes dans la recherche, le vol et la limite d'altitude, sur les données réelles (26 corps).
//!
//! - recherche : FR et EN, sans casse ni accents (« Europe », « Europa », « ganymede », « Miranda ») ;
//! - altitude minimale : 0,1 rayon équatorial depuis la surface de l'ELLIPSOÏDE (§ 4.2, TOL-78 (b), distance de
//!   `sim::ellipsoid`), la Terre gardant ses 400 km (D39) ;
//! - vol vers chacune des 12 lunes : 2 à 6 s (EF-10b), sans entrer dans la sphère d'exclusion d'un corps, vitesse sans saut.

#![allow(clippy::disallowed_methods)] // D3 concerne la physique ; ces tests construisent des vues et des mesures

mod support;

use pandora_app::bridge::ShapeTable;
use pandora_app::product_camera::{initial_rig, nav_targets, nav_targets_with};
use pandora_coords::glam::DVec3;
use pandora_coords::{CameraView, DEFAULT_FOV_Y_RAD, UniversePos};
use pandora_i18n::{Catalog, Lang};
use pandora_model::ObjectId;
use pandora_navigation::search::SearchIndex;
use pandora_navigation::{CameraMode, CameraModeRequest, CameraRig, KeyState, NavInput, NavTarget};
use pandora_sim::ellipsoid::Ellipsoid;
use pandora_ui::names::search_entries;
use pandora_world::FrameState;
use support::{Fixture, T0_TDB_S};

const MOONS: [&str; 12] = [
    "Io", "Europa", "Ganymede", "Callisto", "Titan", "Miranda", "Ariel", "Umbriel", "Titania",
    "Oberon", "Triton", "Charon",
];
/// Pas des vols mesurés : 1 ms, comme `ca71_flight` (continuité de la vitesse perceptive).
const FINE_DT_S: f64 = 0.001;
/// Planètes aplaties de pck00011 (Mercure, Terre, Mars, Jupiter, Saturne, Uranus, Neptune) : identifiants Horizons.
const FLAT_PLANETS: [&str; 7] = ["199", "399", "499", "599", "699", "799", "899"];

struct Sky {
    fx: Fixture,
    moons: Vec<(String, ObjectId)>,
    frame: FrameState,
    shapes: ShapeTable,
}

fn sky() -> Sky {
    let fx = Fixture::load();
    let world = fx.world(false);
    let mut frame = FrameState {
        t_tdb_s: T0_TDB_S,
        objects: Vec::new(),
        test_mass_positions: Vec::new(),
        fidelity_by_region: Vec::new(),
    };
    world.publish(T0_TDB_S, &mut frame).expect("image du monde");
    assert_eq!(frame.objects.len(), 26, "14 corps massifs et 12 lunes");
    let shapes = ShapeTable::from_data(&fx.data);
    let moons = MOONS
        .iter()
        .map(|m| {
            let id = world
                .objects()
                .iter()
                .find(|o| o.name == *m)
                .expect("lune")
                .id;
            ((*m).to_owned(), id)
        })
        .collect();
    Sky {
        fx,
        moons,
        frame,
        shapes,
    }
}

fn id_of(frame: &FrameState, horizons: &str) -> ObjectId {
    frame
        .objects
        .iter()
        .find(|o| o.horizons_id.as_deref() == Some(horizons))
        .unwrap_or_else(|| panic!("{horizons}"))
        .id
}

fn moon_ids(sky: &Sky) -> Vec<(String, ObjectId)> {
    sky.moons.clone()
}

// ---- Recherche ----------------------------------------------------------------------------------------------------------------

fn strip_accents(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            'é' | 'è' | 'ê' => 'e',
            'É' | 'È' => 'E',
            other => other,
        })
        .collect()
}

#[test]
fn ca132_the_twelve_moons_are_found_in_french_and_english_without_case_or_accents() {
    let sky = sky();
    let world = sky.fx.world(false);
    let catalog = Catalog::new(Lang::En).expect("catalogue");
    let index = SearchIndex::new(search_entries(
        world.objects(),
        &sky.fx.registries.categories,
        &catalog,
    ));
    // Les cas de l'énoncé.
    let named = moon_ids(&sky);
    let id = |name: &str| named.iter().find(|(n, _)| n == name).expect("lune").1;
    for (text, expected) in [
        ("Europe", "Europa"),
        ("Europa", "Europa"),
        ("ganymede", "Ganymede"),
        ("GANYMÈDE", "Ganymede"),
        ("Miranda", "Miranda"),
    ] {
        assert_eq!(
            index.query(text).first().map(|h| h.id),
            Some(id(expected)),
            "{text}"
        );
    }
    // Chacune des 12, par son nom anglais et son nom français, en trois graphies.
    for lang in [Lang::En, Lang::Fr] {
        let c = catalog.with_lang(lang);
        for (english, moon) in &named {
            let object = world.objects().get(*moon).expect("lune");
            let shown = pandora_ui::names::display_name(object, &c);
            for text in [
                shown.clone(),
                shown.to_lowercase(),
                strip_accents(&shown.to_uppercase()),
            ] {
                let hits = index.query(&text);
                assert_eq!(
                    hits.first().map(|h| h.id),
                    Some(*moon),
                    "{english} cherchée « {text} » ({lang:?}) : {hits:?}"
                );
            }
        }
    }
    // Les masses-tests restent hors recherche (D68).
    assert!(index.query("test").iter().all(|h| {
        world
            .objects()
            .get(h.id)
            .is_some_and(|o| o.category.0 != "test_mass")
    }));
}

// ---- Altitude minimale sur un corps aplati ---------------------------------------------------------------------------------------

/// Un corps aplati du monde réel : ellipsoïde AFFICHÉ (échelle comprise), pôle du rendu (`orientation * Y`), centre.
struct Flat {
    horizons: &'static str,
    id: ObjectId,
    ellipsoid: Ellipsoid,
    pole: DVec3,
    centre: UniversePos,
    /// Altitude minimale exigée (m) : 0,1 rayon équatorial RÉEL, 400 km pour la Terre.
    wanted_m: f64,
}

impl Flat {
    /// Altitude (m) de `position` au-dessus de l'ellipsoïde : `TOL-78` (b), distance de `sim::ellipsoid`.
    fn altitude_m(&self, position: UniversePos) -> f64 {
        let rel = UniversePos::delta_m(self.centre, position);
        self.ellipsoid
            .signed_distance_icrf(rel.to_array(), self.pole.to_array())
    }

    /// Directions du pôle nord, de latitude 45°, de l'équateur et du pôle sud.
    fn directions(&self) -> [(&'static str, DVec3); 4] {
        let equator = self.pole.any_orthonormal_vector();
        [
            ("pôle nord", self.pole),
            ("45 degrés", (self.pole + equator).normalize()),
            ("équateur", equator),
            ("pôle sud", -self.pole),
        ]
    }
}

fn flat_bodies(sky: &Sky, scale: f64) -> Vec<Flat> {
    FLAT_PLANETS
        .iter()
        .map(|horizons| {
            let id = id_of(&sky.frame, horizons);
            let sample = sky
                .frame
                .objects
                .iter()
                .find(|o| o.id == id)
                .expect("corps");
            let real = sky.shapes.shape_of(id, sample.radius_m).expect("aplatie");
            let drawn = real.scaled(scale);
            Flat {
                horizons,
                id,
                ellipsoid: Ellipsoid::new(drawn.equatorial_m, drawn.polar_m()).expect("ellipsoïde"),
                // Le rendu (`sphere.wgsl`, `shadows/ellipsoid.rs`) prend l'axe Y du repère du corps comme pôle.
                pole: sample.orientation * DVec3::Y,
                centre: sample.position,
                wanted_m: if *horizons == "399" {
                    400_000.0
                } else {
                    0.1 * real.equatorial_m
                },
            }
        })
        .collect()
}

fn forward_keys() -> NavInput {
    NavInput {
        keys: KeyState {
            forward: true,
            ..KeyState::default()
        },
        ..neutral()
    }
}

/// Caméra libre à `distance_m` du centre de `body` dans la direction `dir`, regardant le corps.
fn free_camera_at(body: &Flat, dir: DVec3, distance_m: f64) -> CameraRig {
    let position = body.centre.try_add(dir * distance_m).expect("position");
    let up = if dir.dot(DVec3::Z).abs() > 0.99 {
        DVec3::Y
    } else {
        DVec3::Z
    };
    CameraRig::new(CameraView::looking_along(
        position,
        -dir,
        up,
        DEFAULT_FOV_Y_RAD,
    ))
}

#[test]
fn m2_free_flight_toward_a_flat_body_stops_at_the_minimum_altitude_from_the_ellipsoid_at_every_latitude()
 {
    let sky = sky();
    let (targets, _) = nav_targets_with(&sky.frame, 1.0, &sky.shapes);
    let mut rows = Vec::new();
    for body in flat_bodies(&sky, 1.0) {
        for (label, dir) in body.directions() {
            let mut rig = free_camera_at(&body, dir, 3.0 * body.ellipsoid.equatorial_m());
            let mut published = f64::NAN;
            for _ in 0..900 {
                let (next, out) = rig.update(&forward_keys(), &targets, &[], 1.0 / 60.0);
                rig = next;
                published = out.altitude_m.unwrap_or(f64::NAN);
            }
            let altitude = body.altitude_m(rig.view().position);
            rows.push(format!(
                "{} {label} : {:.0} m (minimum {:.0} m)",
                body.horizons, altitude, body.wanted_m
            ));
            assert!(
                altitude >= body.wanted_m - 0.01,
                "{} {label} : {altitude} m sous le minimum {} m",
                body.horizons,
                body.wanted_m
            );
            assert!(
                altitude <= body.wanted_m + 2.0,
                "{} {label} : arrêtée trop haut ({altitude} m pour {} m)",
                body.horizons,
                body.wanted_m
            );
            // L'altitude publiée est la distance à l'ellipsoïde (TOL-78 (b)), pas à une sphère.
            assert!(
                (published - altitude).abs() < 0.01,
                "{} {label} : publiée {published}, ellipsoïde {altitude}",
                body.horizons
            );
        }
    }
    eprintln!("altitudes d'arrêt, vol libre :\n{}", rows.join("\n"));
}

#[test]
fn m2_orbit_zoom_reaches_the_minimum_at_the_pole_and_follows_the_ellipsoid_without_a_jump() {
    let sky = sky();
    let (targets, _) = nav_targets_with(&sky.frame, 1.0, &sky.shapes);
    for body in flat_bodies(&sky, 1.0) {
        let start = body.pole;
        let rig = free_camera_at(&body, start, 3.0 * body.ellipsoid.equatorial_m())
            .with_mode(CameraModeRequest::Orbit);
        let (mut rig, _) = rig.update(&neutral(), &targets, &[], 1.0 / 60.0);
        let zoom_in = NavInput {
            scroll: 3.0,
            ..neutral()
        };
        for _ in 0..600 {
            rig = rig.update(&zoom_in, &targets, &[], 1.0 / 60.0).0;
        }
        let at_pole = body.altitude_m(rig.view().position);
        assert!(
            (body.wanted_m - 0.01..=body.wanted_m * 1.0001 + 1.0).contains(&at_pole),
            "{} : zoom maximal depuis le pôle : {at_pole} m pour un minimum de {} m",
            body.horizons,
            body.wanted_m
        );
        // Glissé vertical continu : la caméra passe de l'hémisphère nord à l'équateur puis au sud, sans jamais entrer dans la
        // zone, et sa distance au centre ne saute pas d'une image à l'autre.
        let sweep = |dy: f32| NavInput {
            drag_px: [0.0, dy],
            ..neutral()
        };
        // 3 px de glissé = 0,0087 rad par image ; la frontière varie d'au plus (a - c) par radian (marge 1,5).
        let step_limit_m = 1.5
            * (std::f64::consts::PI * 3.0 / 1080.0)
            * (body.ellipsoid.equatorial_m() - body.ellipsoid.polar_m())
            + 50.0;
        let mut previous = UniversePos::delta_m(body.centre, rig.view().position).length();
        let mut lowest = f64::INFINITY;
        for frame in 0..1_300 {
            let drag = sweep(if frame < 400 { 3.0 } else { -3.0 });
            rig = rig.update(&drag, &targets, &[], 1.0 / 60.0).0;
            let altitude = body.altitude_m(rig.view().position);
            lowest = lowest.min(altitude);
            let distance = UniversePos::delta_m(body.centre, rig.view().position).length();
            assert!(
                altitude >= body.wanted_m - 0.01,
                "{} : {altitude} m sous {}",
                body.horizons,
                body.wanted_m
            );
            assert!(
                (distance - previous).abs() <= step_limit_m,
                "{} : saut de {} m",
                body.horizons,
                distance - previous
            );
            previous = distance;
        }
        assert!(lowest.is_finite());
    }
}

#[test]
fn m2_a_flight_to_a_flat_planet_never_enters_the_zone_and_arrives_outside_it() {
    let sky = sky();
    let (targets, _) = nav_targets_with(&sky.frame, 1.0, &sky.shapes);
    let start = orbiting_earth(&sky, &targets);
    let earth = id_of(&sky.frame, "399");
    for body in flat_bodies(&sky, 1.0).into_iter().filter(|b| b.id != earth) {
        let flight = fly(&start, earth, body.id, &targets, FINE_DT_S);
        assert_flight(&format!("Terre -> {}", body.horizons), &flight, body.id);
    }
}

#[test]
fn m2_a_sphere_keeps_its_previous_behaviour_and_the_enlarged_mode_follows_the_drawn_ellipsoid() {
    let sky = sky();
    // Vénus et les lunes : aucune forme, exclusion identique à `nav_targets`.
    let plain = nav_targets(&sky.frame, 1.0).0;
    let shaped = nav_targets_with(&sky.frame, 1.0, &sky.shapes).0;
    for t in &shaped {
        if !FLAT_PLANETS.iter().any(|h| id_of(&sky.frame, h) == t.id) {
            assert_eq!(plain.iter().find(|p| p.id == t.id), Some(t), "{:?}", t.id);
            assert!(t.shape.is_none());
        }
    }
    // Mode agrandi : l'ellipsoïde dessiné est 20 fois plus grand, le minimum reste 0,1 rayon réel.
    let scale = 20.0;
    let (enlarged, _) = nav_targets_with(&sky.frame, scale, &sky.shapes);
    for body in flat_bodies(&sky, scale) {
        let target = enlarged.iter().find(|t| t.id == body.id).expect("cible");
        let shape = target.shape.expect("forme");
        assert!((shape.equatorial_m - body.ellipsoid.equatorial_m()).abs() < 1.0e-6);
        assert!((shape.polar_m - body.ellipsoid.polar_m()).abs() < 1.0e-6);
        assert!(
            (shape.pole - body.pole).length() < 1.0e-12,
            "pôle du rendu (Y)"
        );
        assert!(
            (target.min_altitude_m - body.wanted_m).abs() < 1.0e-6,
            "{}",
            body.horizons
        );
    }
}

// ---- Vol ----------------------------------------------------------------------------------------------------------------------

fn neutral() -> NavInput {
    pandora_app::nav_input::InputAccumulator::new()
        .take_frame([1600, 900])
        .0
}

struct Flight {
    duration_s: f64,
    least_clearance_m: f64,
    /// Plus grand saut de la vitesse perceptive entre deux pas, et son maximum (1/s).
    q_jump: f64,
    q_max: f64,
    arrived: Option<ObjectId>,
}

/// Distance (m) de la caméra au point visé de la droite `source -> target` (même reconstruction que les tests de vol de
/// `navigation`, `flight_support::aim_distance_m`) ; quasi colinéaire : distance à la cible.
fn aim_distance_m(view: &CameraView, source: &NavTarget, target: &NavTarget) -> f64 {
    let cam = UniversePos::delta_m(source.position, view.position);
    let to_target = UniversePos::delta_m(source.position, target.position);
    let e = to_target.normalize();
    let f = view.forward();
    let (b, d, ec) = (f.dot(e), f.dot(cam), e.dot(cam));
    let denom = 1.0 - b * b;
    if denom > 1.0e-6 {
        (b * ec - d) / denom
    } else {
        (cam - to_target).length()
    }
}

/// Vol de `rig` (qui part de `source`) vers `target` dans l'image figée `targets`, au pas `dt_s`. La continuité se juge sur
/// la vitesse perceptive `q = |dx| / (dt w)` (`w` : largeur de la vue au point visé), comme `ca71_flight`.
fn fly(
    rig: &CameraRig,
    source: ObjectId,
    target: ObjectId,
    targets: &[NavTarget],
    dt_s: f64,
) -> Flight {
    let find = |id| *targets.iter().find(|t| t.id == id).expect("cible");
    let (s, t) = (find(source), find(target));
    let mut rig = rig.fly_to(target);
    let (mut previous, mut elapsed_s) = (rig.view(), 0.0);
    let mut q = Vec::new();
    let mut least_clearance_m = f64::INFINITY;
    let mut arrived = None;
    while elapsed_s < 8.0 && arrived.is_none() {
        let (next, out) = rig.update(&neutral(), targets, &[], dt_s);
        rig = next;
        elapsed_s += dt_s;
        let view = rig.view();
        let width = 2.0 * aim_distance_m(&view, &s, &t) * (view.fov_y_rad / 2.0).tan();
        q.push(UniversePos::delta_m(previous.position, view.position).length() / (dt_s * width));
        previous = view;
        for body in targets {
            let distance = UniversePos::delta_m(body.position, view.position).length();
            least_clearance_m =
                least_clearance_m.min(distance - (body.radius_m + body.min_altitude_m));
        }
        arrived = out.arrived;
    }
    let q_max = q.iter().copied().fold(0.0, f64::max);
    let q_jump = q
        .windows(2)
        .map(|p| (p[1] - p[0]).abs())
        .fold(0.0, f64::max);
    Flight {
        duration_s: elapsed_s,
        least_clearance_m,
        q_jump,
        q_max,
        arrived,
    }
}

fn assert_flight(label: &str, flight: &Flight, target: ObjectId) {
    eprintln!(
        "{label}: {:.3} s, dégagement minimal {:.0} m, saut de q {:.2e} pour q max {:.2e}",
        flight.duration_s, flight.least_clearance_m, flight.q_jump, flight.q_max
    );
    assert_eq!(flight.arrived, Some(target), "{label} : pas d'arrivée");
    assert!(
        (2.0 - 1.0e-9..=6.0 + FINE_DT_S).contains(&flight.duration_s),
        "{label} : {} s hors des bornes d'EF-10b",
        flight.duration_s
    );
    assert!(
        flight.least_clearance_m >= -1.0,
        "{label} : la caméra entre dans une sphère d'exclusion ({} m)",
        flight.least_clearance_m
    );
    // EF-10b, vitesse continue : critère de `ca71_flight` (saut d'au plus 2 % du maximum).
    assert!(
        flight.q_jump <= 0.02 * flight.q_max,
        "{label} : saut de vitesse perceptive {} pour un maximum de {}",
        flight.q_jump,
        flight.q_max
    );
}

fn orbiting_earth(sky: &Sky, targets: &[NavTarget]) -> CameraRig {
    let rig = initial_rig(&sky.frame, 1.0).expect("Terre");
    rig.update(&neutral(), targets, &[], 0.0).0
}

#[test]
fn ca132_the_camera_flies_to_each_of_the_twelve_moons_within_the_bounds_and_through_no_body() {
    let sky = sky();
    let (targets, _) = nav_targets_with(&sky.frame, 1.0, &sky.shapes);
    let start = orbiting_earth(&sky, &targets);
    let earth = id_of(&sky.frame, "399");
    for (name, moon) in moon_ids(&sky) {
        let flight = fly(&start, earth, moon, &targets, FINE_DT_S);
        assert_flight(&format!("Terre -> {name}"), &flight, moon);
    }
}

/// Rig en orbite autour de `moon` : un premier vol, mené à son terme.
fn arrived_at(start: &CameraRig, moon: ObjectId, targets: &[NavTarget]) -> CameraRig {
    let mut rig = start.fly_to(moon);
    for _ in 0..8_000 {
        let (next, out) = rig.update(&neutral(), targets, &[], FINE_DT_S);
        rig = next;
        if out.arrived.is_some() {
            return rig;
        }
    }
    panic!("pas d'arrivée");
}

#[test]
fn ca132_the_camera_flies_from_a_moon_to_a_sibling_or_a_far_moon() {
    let sky = sky();
    let (targets, _) = nav_targets_with(&sky.frame, 1.0, &sky.shapes);
    let named = moon_ids(&sky);
    let id = |name: &str| named.iter().find(|(n, _)| n == name).expect("lune").1;
    let start = orbiting_earth(&sky, &targets);
    for (from, to) in [
        ("Io", "Europa"),
        ("Ganymede", "Callisto"),
        ("Miranda", "Oberon"),
        ("Triton", "Charon"),
        ("Titan", "Io"),
    ] {
        let at_source = arrived_at(&start, id(from), &targets);
        assert_eq!(at_source.mode(), CameraMode::Follow { target: id(from) });
        let flight = fly(&at_source, id(from), id(to), &targets, FINE_DT_S);
        assert_flight(&format!("{from} -> {to}"), &flight, id(to));
    }
}
