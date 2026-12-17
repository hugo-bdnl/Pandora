//! Lot 3c d'E1.2, CA-133 (clic) sur les positions réelles des 26 corps : un marqueur caché par un disque n'est pas cliquable ;
//! un marqueur devant un disque résolu est prioritaire ; le critère de sélection est celui du rendu (seuil de 2 px et
//! occultation, `render::markers::{needs_marker, is_occluded}`), en échelle réelle et agrandie (EF-12).

#![allow(clippy::disallowed_methods)] // D3 concerne la physique ; ces tests construisent des vues

mod support;

use pandora_app::bridge::{ShapeTable, bridge, label_anchors, radius_scale};
use pandora_app::product_camera::nav_targets_with;
use pandora_coords::glam::DVec3;
use pandora_coords::{CameraView, DEFAULT_FOV_Y_RAD, UniversePos};
use pandora_model::ObjectId;
use pandora_navigation::NavTarget;
use pandora_navigation::pick::{MARKER_PICK_RADIUS_PX, pick};
use pandora_render::markers::{apparent_diameter_px, is_occluded, needs_marker, project_to_px};
use pandora_ui::ScaleMode;
use pandora_world::FrameState;
use support::{Fixture, T0_TDB_S};

const VIEWPORT: [u32; 2] = [1920, 1080];

struct Sky {
    frame: FrameState,
    targets: Vec<NavTarget>,
    shapes: ShapeTable,
    ids: Vec<(String, ObjectId)>,
}

fn sky(scale: f64) -> Sky {
    let fx = Fixture::load();
    let world = fx.world(false);
    let frame = fx.frame_of(&world, T0_TDB_S);
    let shapes = ShapeTable::from_data(&fx.data);
    let (targets, _) = nav_targets_with(&frame, scale, &shapes);
    let ids = world
        .objects()
        .iter()
        .map(|o| (o.name.clone(), o.id))
        .collect();
    Sky {
        frame,
        targets,
        shapes,
        ids,
    }
}

impl Sky {
    fn id(&self, name: &str) -> ObjectId {
        self.ids.iter().find(|(n, _)| n == name).expect(name).1
    }
    fn pos(&self, id: ObjectId) -> UniversePos {
        self.frame
            .objects
            .iter()
            .find(|o| o.id == id)
            .expect("corps")
            .position
    }
    fn offset(&self, from: ObjectId, to: ObjectId) -> DVec3 {
        UniversePos::delta_m(self.pos(from), self.pos(to))
    }
}

fn camera_at(position: UniversePos, look_at: UniversePos) -> CameraView {
    let forward = UniversePos::delta_m(position, look_at).normalize();
    CameraView::looking_along(position, forward, DVec3::Z, DEFAULT_FOV_Y_RAD)
}

fn px(view: &CameraView, p: UniversePos) -> [f32; 2] {
    project_to_px(view, p, VIEWPORT).expect("devant la caméra")
}

fn dist(a: [f32; 2], b: [f32; 2]) -> f64 {
    f64::from((a[0] - b[0]).hypot(a[1] - b[1]))
}

/// Rayon apparent (px) du disque de `body` au rayon affiché `radius_m`.
fn disc_px(view: &CameraView, sky: &Sky, body: ObjectId, radius_m: f64) -> f64 {
    0.5 * apparent_diameter_px(view, sky.pos(body), radius_m, VIEWPORT[1])
}

fn radius_of(sky: &Sky, id: ObjectId) -> f64 {
    sky.targets
        .iter()
        .find(|t| t.id == id)
        .expect("cible")
        .radius_m
}

#[test]
fn ca133_a_marker_hidden_behind_a_disc_is_not_clickable_even_next_to_the_limb() {
    let sky = sky(1.0);
    let (jupiter, io) = (sky.id("Jupiter"), sky.id("Io"));
    // Caméra derrière Jupiter, vue depuis Io : Io est caché. On décale la caméra pour que le centre d'Io tombe 3 px à
    // l'intérieur du limbe ; le clic, 3 px à l'extérieur, est à 6 px (< 8 px) du marqueur caché.
    let back = sky.offset(io, jupiter).normalize();
    let lateral = back.cross(DVec3::Z).normalize();
    let distance_m = 3.0e9;
    let at = |shift_m: f64| -> CameraView {
        let position = sky
            .pos(jupiter)
            .try_add(back * distance_m + lateral * shift_m)
            .expect("position");
        camera_at(position, sky.pos(jupiter))
    };
    let (mut low, mut high) = (0.0, 6.0e8);
    for _ in 0..80 {
        let mid = 0.5 * (low + high);
        let view = at(mid);
        let r = disc_px(&view, &sky, jupiter, radius_of(&sky, jupiter));
        let offset = dist(px(&view, sky.pos(io)), px(&view, sky.pos(jupiter)));
        if offset < r - 3.0 {
            low = mid;
        } else {
            high = mid;
        }
    }
    let view = at(low);
    let r = disc_px(&view, &sky, jupiter, radius_of(&sky, jupiter));
    assert!(r > 10.0, "disque résolu attendu : {r} px");
    let (centre, io_px) = (px(&view, sky.pos(jupiter)), px(&view, sky.pos(io)));
    let unit = [
        (io_px[0] - centre[0]) / dist(io_px, centre) as f32,
        (io_px[1] - centre[1]) / dist(io_px, centre) as f32,
    ];
    let click = [
        centre[0] + unit[0] * (r as f32 + 3.0),
        centre[1] + unit[1] * (r as f32 + 3.0),
    ];
    assert!(
        dist(click, io_px) < MARKER_PICK_RADIUS_PX,
        "le clic est dans la prise du marqueur"
    );
    assert!(dist(click, centre) > r, "le clic est hors du disque");
    assert!(is_occluded(
        &view,
        sky.pos(io),
        &bridge(&sky.frame, &sky.shapes).bodies,
        1.0
    ));
    assert_eq!(
        pick(&view, VIEWPORT, click, &sky.targets),
        None,
        "Io est derrière Jupiter : non cliquable"
    );
    // Un clic dans le disque sélectionne Jupiter, jamais le marqueur caché.
    assert_eq!(pick(&view, VIEWPORT, io_px, &sky.targets), Some(jupiter));
}

#[test]
fn ca133_a_marker_in_front_of_a_resolved_disc_wins_the_click() {
    let sky = sky(1.0);
    let (jupiter, io) = (sky.id("Jupiter"), sky.id("Io"));
    // Caméra du côté d'Io : la lune passe devant le disque de Jupiter.
    let front = sky.offset(jupiter, io).normalize();
    let position = sky.pos(io).try_add(front * 3.0e9).expect("position");
    let view = camera_at(position, sky.pos(jupiter));
    let r = disc_px(&view, &sky, jupiter, radius_of(&sky, jupiter));
    assert!(r > 10.0, "disque résolu : {r} px");
    assert!(
        2.0 * disc_px(&view, &sky, io, radius_of(&sky, io)) < 2.0,
        "Io est un marqueur"
    );
    let io_px = px(&view, sky.pos(io));
    let centre = px(&view, sky.pos(jupiter));
    assert!(
        dist(io_px, centre) < r,
        "Io se projette sur le disque de Jupiter"
    );
    assert_eq!(pick(&view, VIEWPORT, io_px, &sky.targets), Some(io));
    // Hors de la prise du marqueur, le clic retombe sur le disque.
    let far = [io_px[0] + 9.5, io_px[1]];
    assert_eq!(pick(&view, VIEWPORT, far, &sky.targets), Some(jupiter));
}

// ---- Cohérence avec le rendu ---------------------------------------------------------------------------------------------------

/// Suite pseudo-aléatoire reproductible dans [0 ; 1[.
fn lcg(state: &mut u64) -> f64 {
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    (*state >> 11) as f64 / (1_u64 << 53) as f64
}

/// Pour chaque corps qui reçoit un marqueur du rendu (devant la caméra, < 2 px au rayon affiché), le clic sur son centre le
/// sélectionne si et seulement si le rendu le dessine (non occulté) : mêmes seuil et occultation côté rendu et côté sélection.
fn assert_pick_follows_render(scale_mode: ScaleMode) {
    let scale = radius_scale(scale_mode);
    let sky = sky(scale);
    let bridged = bridge(&sky.frame, &sky.shapes);
    let mut seed = 0xC0FFEE_u64;
    let (mut drawn, mut hidden, mut skipped) = (0, 0, 0);
    for system in ["Jupiter", "Saturn", "Uranus", "Neptune", "Pluto", "Earth"] {
        let planet = sky.id(system);
        for _ in 0..400 {
            let distance_m = 10f64.powf(7.5 + 3.5 * lcg(&mut seed));
            let direction = DVec3::new(
                lcg(&mut seed) - 0.5,
                lcg(&mut seed) - 0.5,
                lcg(&mut seed) - 0.5,
            )
            .try_normalize()
            .unwrap_or(DVec3::X);
            let Ok(position) = sky.pos(planet).try_add(direction * distance_m) else {
                continue;
            };
            // La caméra reste hors de toute sphère d'exclusion (elle ne peut pas y entrer).
            let outside = sky.targets.iter().all(|t| {
                UniversePos::delta_m(t.position, position).length() > t.radius_m + t.min_altitude_m
            });
            if !outside {
                continue;
            }
            let view = camera_at(position, sky.pos(planet));
            let anchors = label_anchors(
                &view,
                VIEWPORT,
                scale,
                &bridged.marker_sources,
                &bridged.bodies,
            );
            for source in &sky.frame.objects {
                let moon_radius = source.radius_m * scale;
                let Some(centre) = project_to_px(&view, source.position, VIEWPORT) else {
                    continue;
                };
                let on_screen =
                    (0.0..1920.0).contains(&centre[0]) && (0.0..1080.0).contains(&centre[1]);
                if !on_screen || !needs_marker(&view, source.position, moon_radius, VIEWPORT[1]) {
                    continue;
                }
                // Corps au même pixel (< 0,5 px) : le clic au centre n'en départage qu'un seul, parmi eux (identifiant).
                let same_pixel: Vec<ObjectId> = sky
                    .frame
                    .objects
                    .iter()
                    .filter(|o| {
                        o.id != source.id
                            && project_to_px(&view, o.position, VIEWPORT)
                                .is_some_and(|p| dist(p, centre) < 0.5)
                    })
                    .map(|o| o.id)
                    .collect();
                skipped += usize::from(!same_pixel.is_empty());
                let render_draws = !is_occluded(&view, source.position, &bridged.bodies, scale);
                let picked = pick(&view, VIEWPORT, centre, &sky.targets);
                // Le libellé suit le glyphe : un marqueur dessiné est libellé, un marqueur caché ne l'est pas.
                assert_eq!(
                    anchors.iter().any(|a| a.id == source.id),
                    render_draws,
                    "{scale_mode:?} {system} : libellé et glyphe divergent"
                );
                if render_draws {
                    drawn += 1;
                    assert!(
                        picked == Some(source.id)
                            || picked.is_some_and(|p| same_pixel.contains(&p)),
                        "{scale_mode:?} {system} : marqueur dessiné non cliquable ({picked:?})"
                    );
                } else {
                    hidden += 1;
                    assert_ne!(
                        picked,
                        Some(source.id),
                        "{scale_mode:?} {system} : marqueur caché cliqué"
                    );
                }
            }
        }
    }
    eprintln!("{scale_mode:?} : {drawn} marqueurs dessinés, {hidden} cachés, tous cohérents");
    assert!(
        drawn > 200 && hidden > 5,
        "{drawn} dessinés, {hidden} cachés"
    );
    eprintln!("{skipped} cas avec un autre corps au même pixel (départagés par identifiant)");
}

#[test]
fn ca133_selection_and_render_agree_on_threshold_and_occlusion_in_real_scale() {
    assert_pick_follows_render(ScaleMode::Real);
}

#[test]
fn ca133_selection_and_render_agree_on_threshold_and_occlusion_in_enlarged_mode() {
    assert_pick_follows_render(ScaleMode::Enlarged);
}

// ---- Les 12 lunes sont sélectionnables sur le disque et sur le marqueur (CA-132) -----------------------------------------------

const MOONS: [&str; 12] = [
    "Io", "Europa", "Ganymede", "Callisto", "Titan", "Miranda", "Ariel", "Umbriel", "Titania",
    "Oberon", "Triton", "Charon",
];

/// Planète de chaque lune (pour regarder la lune depuis le côté opposé à sa planète).
fn planet_of(moon: &str) -> &'static str {
    match moon {
        "Io" | "Europa" | "Ganymede" | "Callisto" => "Jupiter",
        "Titan" => "Saturn",
        "Miranda" | "Ariel" | "Umbriel" | "Titania" | "Oberon" => "Uranus",
        "Triton" => "Neptune",
        _ => "Pluto",
    }
}

#[test]
fn ca132_each_of_the_twelve_moons_is_picked_on_its_disc_and_on_its_marker() {
    let sky = sky(1.0);
    let mut checked_edges = 0;
    for moon_name in MOONS {
        let (moon, planet) = (sky.id(moon_name), sky.id(planet_of(moon_name)));
        let away = sky.offset(planet, moon).normalize();
        let radius_m = radius_of(&sky, moon);
        // Disque : la caméra à 8 rayons, du côté opposé à la planète ; le centre et le milieu du rayon sélectionnent la lune.
        let near = camera_at(
            sky.pos(moon)
                .try_add(away * 8.0 * radius_m)
                .expect("position"),
            sky.pos(moon),
        );
        let r = disc_px(&near, &sky, moon, radius_m);
        assert!(r > 50.0, "{moon_name} : disque résolu attendu ({r} px)");
        let centre = px(&near, sky.pos(moon));
        for click in [centre, [centre[0] + 0.7 * r as f32, centre[1]]] {
            assert_eq!(
                pick(&near, VIEWPORT, click, &sky.targets),
                Some(moon),
                "{moon_name} disque"
            );
        }
        // Marqueur : à 5 millions de km, sous 2 px ; le centre sélectionne la lune, et un clic à 6 px aussi tant qu'aucun autre
        // corps n'est plus proche de ce clic. Si un voisin gêne (Ariel et Umbriel, Charon et Pluton...), la caméra tourne autour
        // de la lune jusqu'à une vue dégagée : le bord de la prise est vérifié pour CHACUNE des 12 lunes.
        let mut verified = false;
        for (distance_m, turn) in [5.0e9, 2.5e9, 1.5e9]
            .into_iter()
            .flat_map(|d| (0..36).map(move |t| (d, t)))
        {
            let around = pandora_coords::glam::DQuat::from_axis_angle(
                DVec3::Z,
                f64::from(turn) * 10.0_f64.to_radians(),
            );
            let far = camera_at(
                sky.pos(moon)
                    .try_add(around * away * distance_m)
                    .expect("position"),
                sky.pos(moon),
            );
            if 2.0 * disc_px(&far, &sky, moon, radius_m) >= 2.0 {
                continue; // trop près : la lune serait un disque, pas un marqueur
            }
            let centre = px(&far, sky.pos(moon));
            assert_eq!(
                pick(&far, VIEWPORT, centre, &sky.targets),
                Some(moon),
                "{moon_name} marqueur, tour {turn}"
            );
            let edge = [centre[0], centre[1] - 6.0];
            let crowded = sky.frame.objects.iter().any(|o| {
                o.id != moon
                    && project_to_px(&far, o.position, VIEWPORT)
                        .is_some_and(|p| dist(p, edge) <= dist(centre, edge) + 0.5)
            });
            if !crowded {
                assert_eq!(
                    pick(&far, VIEWPORT, edge, &sky.targets),
                    Some(moon),
                    "{moon_name} marqueur, bord de la prise (tour {turn})"
                );
                verified = true;
                break;
            }
        }
        assert!(
            verified,
            "{moon_name} : aucune vue dégagée pour le clic à 6 px"
        );
        checked_edges += 1;
    }
    assert_eq!(
        checked_edges, 12,
        "le clic à 6 px est vérifié pour les 12 lunes"
    );
}

// ---- M1 : un marqueur voisin n'écrase pas le disque cliqué en son centre -----------------------------------------------------

/// Caméra à `distance_m` de Jupiter, dans le plan défini par Io : l'angle `phi` sépare la visée de la direction Jupiter -> Io, de
/// façon qu'Io soit devant le disque (côté caméra) et projeté à `distance * sin(phi)` du centre.
fn view_with_io_in_front(sky: &Sky, distance_m: f64, phi_rad: f64) -> CameraView {
    let (jupiter, io) = (sky.id("Jupiter"), sky.id("Io"));
    let e = sky.offset(jupiter, io).normalize();
    let p = e.cross(DVec3::Z).normalize();
    let dir = e * phi_rad.cos() + p * phi_rad.sin();
    camera_at(
        sky.pos(jupiter)
            .try_add(dir * distance_m)
            .expect("position"),
        sky.pos(jupiter),
    )
}

#[test]
fn m1_a_click_on_the_centre_of_a_resolved_disc_selects_it_even_with_a_marker_within_eight_pixels() {
    let mut checked = 0;
    for (scale_mode, distance_m) in [
        (ScaleMode::Real, 0.4 * 149_597_870_700.0),
        (ScaleMode::Enlarged, 149_597_870_700.0),
    ] {
        let scale = radius_scale(scale_mode);
        let sky = sky(scale);
        let (jupiter, io) = (sky.id("Jupiter"), sky.id("Io"));
        for target_px in [1.0, 2.0, 3.0, 4.0, 5.0, 6.0] {
            // sin(phi) = séparation voulue / séparation maximale (L f / d, f = H / (2 tan(fov/2)) px par radian).
            let focal = f64::from(VIEWPORT[1]) / (2.0 * (DEFAULT_FOV_Y_RAD / 2.0).tan());
            let separation_max = sky.offset(jupiter, io).length() * focal / distance_m;
            if target_px >= separation_max {
                continue;
            }
            let view = view_with_io_in_front(&sky, distance_m, (target_px / separation_max).asin());
            let (centre, io_px) = (px(&view, sky.pos(jupiter)), px(&view, sky.pos(io)));
            let gap = dist(centre, io_px);
            assert!(
                (gap - target_px).abs() < 0.6,
                "{scale_mode:?} : écart {gap} px pour {target_px}"
            );
            assert!(
                disc_px(&view, &sky, jupiter, radius_of(&sky, jupiter)) * 2.0 >= 2.0,
                "disque résolu"
            );
            assert!(
                2.0 * disc_px(&view, &sky, io, radius_of(&sky, io)) < 2.0,
                "Io est un marqueur"
            );
            let io_hidden = is_occluded(
                &view,
                sky.pos(io),
                &bridge(&sky.frame, &sky.shapes).bodies,
                scale,
            );
            assert_eq!(
                pick(&view, VIEWPORT, centre, &sky.targets),
                Some(jupiter),
                "{scale_mode:?}, Io à {gap:.1} px (caché : {io_hidden}) : le centre de Jupiter doit sélectionner Jupiter"
            );
            if !io_hidden {
                assert_eq!(
                    pick(&view, VIEWPORT, io_px, &sky.targets),
                    Some(io),
                    "Io reste sélectionnable en son centre"
                );
            }
            checked += 1;
        }
    }
    assert!(checked >= 6, "{checked} cas vérifiés");
}

#[test]
fn m1_a_small_resolved_disc_keeps_its_eight_pixel_reach_when_nothing_else_is_touched() {
    let sky = sky(1.0);
    let moon = sky.id("Ganymede");
    // Ganymède sous 4 px de diamètre : disque résolu (>= 2 px) mais petit.
    // Caméra sur le côté (ni devant ni derrière la lune par rapport à Jupiter) : aucun autre disque ne couvre la lune.
    let away = sky
        .offset(sky.id("Jupiter"), moon)
        .normalize()
        .cross(DVec3::Z)
        .normalize();
    let radius_m = radius_of(&sky, moon);
    let distance_m = radius_m * f64::from(VIEWPORT[1]) / (4.0 * (DEFAULT_FOV_Y_RAD / 2.0).tan());
    let view = camera_at(
        sky.pos(moon).try_add(away * distance_m).expect("position"),
        sky.pos(moon),
    );
    let r = disc_px(&view, &sky, moon, radius_m);
    assert!((1.0..4.0).contains(&r), "disque de {r} px de rayon");
    let c = px(&view, sky.pos(moon));
    for dx in [r as f32 + 2.0, 7.5] {
        assert_eq!(
            pick(&view, VIEWPORT, [c[0] + dx, c[1]], &sky.targets),
            Some(moon),
            "{dx} px du centre"
        );
    }
    assert_eq!(
        pick(&view, VIEWPORT, [c[0] + 8.5, c[1]], &sky.targets),
        None
    );
}

// ---- m2 : sélection et occultation suivent l'ellipsoïde dessiné -----------------------------------------------------------------

/// Pôle de Saturne et demi-axes affichés (échelle réelle), comme le rendu (`orientation * Y`).
struct Ring {
    pole: DVec3,
    a_m: f64,
    c_m: f64,
}

fn saturn_shape(sky: &Sky) -> Ring {
    let saturn = sky.id("Saturn");
    let sample = sky
        .frame
        .objects
        .iter()
        .find(|o| o.id == saturn)
        .expect("Saturne");
    let shape = sky
        .shapes
        .shape_of(saturn, sample.radius_m)
        .expect("aplatie");
    Ring {
        pole: sample.orientation * DVec3::Y,
        a_m: shape.equatorial_m,
        c_m: shape.polar_m(),
    }
}

/// Vue d'où Titan est aligné avec une droite qui passe près de Saturne, au-delà d'elle : cherche une direction de visée dont
/// la distance transversale au centre, mesurée dans l'espace étiré (celui de l'ellipsoïde dessiné), est au-dessus ou en dessous
/// de `a`, alors que la sphère de rayon moyen dit l'inverse. `ellipsoid_hides` : Titan caché par l'ellipsoïde mais pas par la
/// sphère (bande équatoriale) ; sinon visible pour l'ellipsoïde mais caché par la sphère (au-dessus du pôle).
fn titan_line_view(sky: &Sky, ring: &Ring, ellipsoid_hides: bool) -> CameraView {
    let (titan, saturn) = (sky.id("Titan"), sky.id("Saturn"));
    let mean_m = radius_of(sky, saturn);
    let stretch = ring.a_m / ring.c_m - 1.0;
    let to_centre = sky.offset(sky.id("Titan"), saturn);
    let mut seed = 0xFEED_u64;
    for _ in 0..200_000 {
        let jitter = DVec3::new(
            lcg(&mut seed) - 0.5,
            lcg(&mut seed) - 0.5,
            lcg(&mut seed) - 0.5,
        ) * 2.4
            * ring.a_m;
        let dir = (to_centre + jitter).normalize();
        let closest = to_centre - dir * to_centre.dot(dir);
        let stretched = closest + ring.pole * (stretch * closest.dot(ring.pole));
        let (rho_true, rho_drawn) = (closest.length(), stretched.length());
        let wanted = if ellipsoid_hides {
            rho_drawn < 0.997 * ring.a_m && rho_true > 1.003 * mean_m
        } else {
            rho_drawn > 1.003 * ring.a_m && rho_true < 0.997 * mean_m
        };
        if wanted && to_centre.dot(dir) > 0.0 {
            let camera = sky
                .pos(titan)
                .try_add(dir * (4.0 * to_centre.dot(dir)))
                .expect("caméra");
            return camera_at(camera, sky.pos(titan));
        }
    }
    panic!("aucune droite trouvée");
}

#[test]
fn m2_a_moon_just_above_the_pole_is_visible_and_one_behind_the_equatorial_band_is_hidden_on_both_sides()
 {
    let sky = sky(1.0);
    let (titan, saturn) = (sky.id("Titan"), sky.id("Saturn"));
    let ring = saturn_shape(&sky);
    let bridged = bridge(&sky.frame, &sky.shapes);
    let titan_pos = sky.pos(titan);
    // (nom, Titan caché par l'ellipsoïde dessiné ?)
    for (label, hidden) in [
        ("au-dessus du pôle", false),
        ("derrière la bande équatoriale", true),
    ] {
        let view = titan_line_view(&sky, &ring, hidden);
        assert!(
            needs_marker(&view, titan_pos, radius_of(&sky, titan), VIEWPORT[1]),
            "{label} : Titan est un marqueur"
        );
        assert_eq!(
            is_occluded(&view, titan_pos, &bridged.bodies, 1.0),
            hidden,
            "{label} : occultation du rendu"
        );
        let anchors = label_anchors(
            &view,
            VIEWPORT,
            1.0,
            &bridged.marker_sources,
            &bridged.bodies,
        );
        assert_eq!(
            anchors.iter().any(|a| a.id == titan),
            !hidden,
            "{label} : libellé"
        );
        let picked = pick(&view, VIEWPORT, px(&view, titan_pos), &sky.targets);
        if hidden {
            assert_eq!(
                picked,
                Some(saturn),
                "{label} : Titan caché ne se clique pas, Saturne si"
            );
        } else {
            assert_eq!(picked, Some(titan), "{label} : Titan visible se clique");
        }
    }
}
