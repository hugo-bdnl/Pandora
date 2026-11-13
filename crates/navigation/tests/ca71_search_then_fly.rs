//! CA-71 de bout en bout (EF-09, EF-10b) : on tape un nom, on vole vers l'objet, puis on le suit.
//! Tests e1 et e2 du plan U1 (§ 4, sous-lot U1d). Noms anglais des 14 corps : `data/bodies/bodies.json` ; noms
//! français écrits ici (Terre, Saturne, Vénus, Cérès) ; les noms définitifs viennent de `main.ftl` en U2.
//! Éphémérides synthétiques à 1 an par seconde murale : `tests/support` et `tests/flight_support`.
#![allow(clippy::disallowed_methods)] // D3 concerne la physique ; ces tests construisent des poses et des mesures

mod flight_support;
mod support;

use flight_support::*;
use pandora_model::ObjectId;
use pandora_navigation::search::{SearchEntry, SearchIndex};
use pandora_navigation::{CameraMode, CameraModeRequest, CameraRig, NavInput, NavTarget};
use support::*;

/// Les 14 corps de `data/bodies/bodies.json` (identifiant, nom anglais).
const BODY_NAMES: [(u64, &str); 14] = [
    (0, "Sun"),
    (1, "Mercury"),
    (2, "Venus"),
    (3, "Earth"),
    (4, "Moon"),
    (5, "Mars"),
    (6, "Jupiter"),
    (7, "Saturn"),
    (8, "Uranus"),
    (9, "Neptune"),
    (10, "Pluto"),
    (11, "Ceres"),
    (12, "Pallas"),
    (13, "Vesta"),
];
/// Noms français ajoutés (identifiant, nom).
const FRENCH_NAMES: [(u64, &str); 4] = [(3, "Terre"), (7, "Saturne"), (2, "Vénus"), (11, "Cérès")];
/// Altitudes de départ au-dessus de la surface de la Terre : 400 km, puis 36 000 km.
const START_ALTITUDES_M: [f64; 2] = [400.0e3, 36.0e6];
/// Requêtes qui doivent toutes désigner Saturne en premier.
const SATURN_QUERIES: [&str; 4] = ["Saturne", "Saturn", "SATURNE", "saturné"];
/// Fenêtre de durée d'un vol (s) demandée par e1.
const DURATION_RANGE_S: std::ops::RangeInclusive<f64> = 2.0..=6.0;
/// Images de suivi après l'arrivée et écart de distance toléré (EF-10b).
const FOLLOW_FRAMES: usize = 600;
const FOLLOW_TOLERANCE: f64 = 0.01;
/// Fraction de la hauteur d'écran visée pour le diamètre du disque, et sa tolérance relative.
const TARGET_FRACTION: f64 = 1.0 / 3.0;
const FRACTION_TOLERANCE: f64 = 0.05;

fn search_index() -> SearchIndex {
    let entries = BODY_NAMES
        .iter()
        .map(|(id, name)| SearchEntry {
            id: ObjectId(*id),
            names: std::iter::once((*name).to_owned())
                .chain(
                    FRENCH_NAMES
                        .iter()
                        .filter(|(french_id, _)| french_id == id)
                        .map(|(_, name)| (*name).to_owned()),
                )
                .collect(),
        })
        .collect();
    SearchIndex::new(entries)
}

/// Caméra en orbite autour de la Terre à `altitude_m` de sa surface, cibles de `sky` à l'instant 0.
fn orbiting_earth(sky: &Sky, altitude_m: f64) -> CameraRig {
    let t0 = sky.targets(0.0);
    let earth = target_of(&t0, EARTH);
    let rig = start_rig(&earth, START_DIR, earth.radius_m + altitude_m)
        .with_mode(CameraModeRequest::Orbit);
    let (rig, _) = rig.update(&neutral_input(), &t0, &[], FRAME_DT_S);
    assert_eq!(rig.mode(), CameraMode::Orbit { target: EARTH });
    rig
}

/// Mesures d'un vol suivi de 600 images de suivi.
#[derive(Debug)]
struct Landing {
    duration_s: f64,
    centre_px: f64,
    fraction: f64,
    follow_worst: f64,
}

/// État du temps mural : cibles à 1 an par seconde.
struct Clock {
    sky: Sky,
    wall_s: f64,
}

impl Clock {
    fn step(&mut self, rig: &CameraRig, input: &NavInput) -> (CameraRig, Vec<NavTarget>, bool) {
        self.wall_s += FRAME_DT_S;
        let targets = self.sky.targets(self.wall_s * YEAR_S);
        let (next, output) = rig.update(input, &targets, &[], FRAME_DT_S);
        (next, targets, output.arrived.is_some())
    }
}

/// Vol vers `target` jusqu'à `arrived`, puis 600 images de suivi ; mesures à l'arrivée.
fn fly_and_follow(clock: &mut Clock, start: &CameraRig, target: ObjectId) -> (CameraRig, Landing) {
    let mut rig = start.fly_to(target);
    let mut elapsed_s = 0.0;
    let targets = loop {
        let (next, targets, arrived) = clock.step(&rig, &neutral_input());
        rig = next;
        elapsed_s += FRAME_DT_S;
        if arrived {
            break targets;
        }
        assert!(
            elapsed_s < MAX_FLIGHT_S,
            "pas d'arrivée en {MAX_FLIGHT_S} s"
        );
    };
    assert_eq!(rig.mode(), CameraMode::Follow { target });
    let body = target_of(&targets, target);
    let view = rig.view();
    let distance = distance_m(&view, &body);
    let (centre_px, fraction) = (
        centre_error_px(&view, &body),
        projected_diameter_fraction(&view, &body),
    );
    let mut follow_worst = 0.0_f64;
    for _ in 0..FOLLOW_FRAMES {
        let (next, targets, arrived) = clock.step(&rig, &neutral_input());
        rig = next;
        assert!(!arrived, "arrived n'est émis qu'une fois");
        let d = distance_m(&rig.view(), &target_of(&targets, target));
        follow_worst = follow_worst.max((d / distance - 1.0).abs());
    }
    let landing = Landing {
        duration_s: elapsed_s,
        centre_px,
        fraction,
        follow_worst,
    };
    (rig, landing)
}

fn assert_landed(label: &str, landing: &Landing) {
    eprintln!(
        "e1 {label} : durée = {:.3} s, centrage = {:.4} px, fraction de hauteur = {:.4} (cible {TARGET_FRACTION:.4}), \
         écart de distance en suivi (600 images) = {:.3e}",
        landing.duration_s, landing.centre_px, landing.fraction, landing.follow_worst
    );
    assert!(
        DURATION_RANGE_S.contains(&landing.duration_s),
        "{label} : durée"
    );
    assert!(landing.centre_px <= 1.0, "{label} : centrage");
    assert!(
        (landing.fraction / TARGET_FRACTION - 1.0).abs() <= FRACTION_TOLERANCE,
        "{label} : diamètre projeté"
    );
    assert!(landing.follow_worst <= FOLLOW_TOLERANCE, "{label} : suivi");
}

/// Premier résultat de `query` : il doit être `expected`.
fn first_hit(index: &SearchIndex, query: &str, expected: ObjectId) -> ObjectId {
    let hits = index.query(query);
    let first = hits
        .first()
        .unwrap_or_else(|| panic!("aucun résultat pour {query:?}"));
    assert_eq!(
        first.id, expected,
        "premier résultat de {query:?} : {hits:?}"
    );
    first.id
}

/// Variable d'environnement du protocole § 6.2 (U1f) : dossier où écrire `ca71-profile.csv` et `ca71-summary.md`.
const PROFILE_DIR_VAR: &str = "PANDORA_U1_PROFILE_DIR";

/// Mesure U1f (§ 6.2), sans effet si la variable est absente. Rejoue le premier vol (« Saturne » depuis 400 km,
/// mêmes cibles à 1 an par seconde) à 1 ms par image et écrit le profil ; aucune assertion sur les valeurs.
fn write_profile_if_requested(start: &CameraRig, sixty_hz: &Landing) {
    let Some(dir) = std::env::var_os(PROFILE_DIR_VAR) else {
        return;
    };
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join(dir); // un chemin relatif s'entend depuis la racine du dépôt
    std::fs::create_dir_all(&dir).expect("création du dossier de profil");
    let sky = Sky::solar_system();
    let mut previous = start.view();
    let mut rig = start.fly_to(SATURN);
    let mut csv = String::from("t_s,dist_earth_m,dist_saturn_m,q_per_s,mode\n");
    let mut q_series = Vec::new();
    let mut elapsed_s = 0.0;
    let (view, targets) = loop {
        elapsed_s += FINE_DT_S;
        let targets = sky.targets(elapsed_s * YEAR_S);
        let (next, output) = rig.update(&neutral_input(), &targets, &[], FINE_DT_S);
        rig = next;
        let view = rig.view();
        let (earth, saturn) = (target_of(&targets, EARTH), target_of(&targets, SATURN));
        // `q` de `flight_support::perceptual_speeds`, avec les cibles de l'image (elles bougent à 1 an/s).
        let q = moved_m(&previous, &view)
            / (FINE_DT_S * window_m(aim_distance_m(&view, &earth, &saturn)));
        previous = view;
        q_series.push(q);
        csv.push_str(&format!(
            "{elapsed_s:.3},{:.6e},{:.6e},{q:.6e},{:?}\n",
            distance_m(&view, &earth),
            distance_m(&view, &saturn),
            rig.mode()
        ));
        if output.arrived.is_some() {
            break (view, targets);
        }
        assert!(
            elapsed_s < MAX_FLIGHT_S,
            "profil : pas d'arrivée en {MAX_FLIGHT_S} s"
        );
    };
    let saturn = target_of(&targets, SATURN);
    let (jump, q_max, q_first, q_last) = q_statistics(&q_series);
    let summary = format!(
        "# CA-71, profil du vol Terre -> Saturne (U1f, § 6.2)\n\n\
         Vol « Saturne » depuis 400 km d'altitude de la Terre, cibles synthétiques à 1 an par seconde. Profil : \
         `update` à 1 ms ; colonne 60 Hz : mesures du test e1 lui-même (images à 1/60 s).\n\n\
         | Grandeur | Valeur (1 ms) | Valeur (60 Hz, e1) |\n|---|---|---|\n\
         | Durée du vol (s) | {elapsed_s:.3} | {:.3} |\n\
         | Écart de centrage à l'arrivée (px) | {:.4} | {:.4} |\n\
         | Fraction de la hauteur d'écran (disque) | {:.4} | {:.4} |\n\
         | max abs(Δq) (1/s) | {jump:.4e} | |\n\
         | max q (1/s) | {q_max:.4e} | |\n\
         | max abs(Δq) / max q | {:.4} | |\n\
         | q au premier, au dernier échantillon (1/s) | {q_first:.3e}, {q_last:.3e} | |\n",
        sixty_hz.duration_s,
        centre_error_px(&view, &saturn),
        sixty_hz.centre_px,
        projected_diameter_fraction(&view, &saturn),
        sixty_hz.fraction,
        jump / q_max,
    );
    std::fs::write(dir.join("ca71-profile.csv"), csv).expect("écriture de ca71-profile.csv");
    std::fs::write(dir.join("ca71-summary.md"), summary).expect("écriture de ca71-summary.md");
}

#[test]
fn ca71_typing_saturne_then_saturn_from_an_earth_zoom_centres_and_follows_saturn() {
    let index = search_index();
    for altitude_m in START_ALTITUDES_M {
        for query in SATURN_QUERIES {
            let mut clock = Clock {
                sky: Sky::solar_system(),
                wall_s: 0.0,
            };
            let start = orbiting_earth(&clock.sky, altitude_m);
            let saturn = first_hit(&index, query, SATURN);
            let label = format!("{query:?} depuis {:.0} km", altitude_m / 1.0e3);
            let (rig, landing) = fly_and_follow(&mut clock, &start, saturn);
            assert_landed(&label, &landing);
            if altitude_m == START_ALTITUDES_M[0] && query == SATURN_QUERIES[0] {
                write_profile_if_requested(&start, &landing);
            }
            // Retour sur la Terre : on tape « Terre », on y vole, on la suit.
            let earth = first_hit(&index, "Terre", EARTH);
            let (rig, back) = fly_and_follow(&mut clock, &rig, earth);
            assert_landed(&format!("{label}, retour sur la Terre"), &back);
            assert_eq!(rig.mode(), CameraMode::Follow { target: EARTH });
        }
    }
}

#[test]
fn ca71_a_mouse_drag_during_the_flight_to_saturn_interrupts_it() {
    let index = search_index();
    for altitude_m in START_ALTITUDES_M {
        let mut clock = Clock {
            sky: Sky::solar_system(),
            wall_s: 0.0,
        };
        let start = orbiting_earth(&clock.sky, altitude_m);
        let saturn = first_hit(&index, "Saturne", SATURN);
        let mut rig = start.fly_to(saturn);
        for _ in 0..90 {
            let (next, _, arrived) = clock.step(&rig, &neutral_input());
            rig = next;
            assert!(!arrived);
        }
        assert_eq!(rig.mode(), CameraMode::FlyTo { target: SATURN });
        let drag = NavInput {
            drag_px: [40.0, -15.0],
            ..neutral_input()
        };
        let last = rig.view();
        let (mut rig, targets, arrived) = clock.step(&rig, &drag);
        assert!(!arrived, "pas d'arrivée à l'interruption");
        // Pas de saut : le glisser fait tourner la caméra sans la déplacer (comme f4, `ca71_flight.rs`).
        let nearest_altitude_m = targets
            .iter()
            .map(|t| surface_altitude_m(&last, t))
            .fold(f64::INFINITY, f64::min);
        let jump_m = moved_m(&last, &rig.view());
        eprintln!("e2 glisser : saut = {jump_m:.3e} m (altitude {nearest_altitude_m:.3e} m)");
        assert!(
            jump_m <= 1.0e-9 * nearest_altitude_m,
            "{altitude_m} m : saut de {jump_m} m à l'interruption"
        );
        assert_eq!(rig.mode(), CameraMode::Free, "{altitude_m} m");
        // Une seconde de plus sans entrée : reste libre, jamais d'arrivée.
        for _ in 0..60 {
            let (next, _, arrived) = clock.step(&rig, &neutral_input());
            rig = next;
            assert!(!arrived);
        }
        assert_eq!(rig.mode(), CameraMode::Free, "{altitude_m} m");
    }
}
