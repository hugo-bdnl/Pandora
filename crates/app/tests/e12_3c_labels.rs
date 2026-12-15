//! Lot 3c d'E1.2, CA-133 sur le monde réel (26 corps) : près de Jupiter et de ses 4 lunes, puis d'Uranus et de ses 5 lunes,
//! vus de 1 au sous plusieurs orientations et à plusieurs dates, aucun couple de libellés affichés ne se chevauche, chaque
//! marqueur dessiné est dans un libellé, et chaque lune d'un groupe est dans la liste du groupe (2 clics au plus).
//! Les marqueurs viennent de `bridge::label_anchors` (la même définition que le glyphe), les rectangles de `marker_labels::place`
//! (les polices d'egui). Coût CPU de la mise en page : mesuré en fin de fichier.
#![allow(clippy::disallowed_methods)] // ce test chronomètre

mod support;

use egui_winit::egui;

use std::time::Instant;

use pandora_app::bridge::{ShapeTable, bridge, label_anchors, radius_scale};
use pandora_coords::glam::DVec3;
use pandora_coords::{CameraView, DEFAULT_FOV_Y_RAD, UniversePos};
use pandora_i18n::{Catalog, Lang};
use pandora_model::ObjectId;
use pandora_ui::ScaleMode;
use pandora_ui::marker_labels::{LabelState, Placed, place};
use support::{Fixture, Scene, T0_TDB_S};

const VIEWPORT: [u32; 2] = [1920, 1080];
const AU_M: f64 = 149_597_870_700.0;

fn egui_frame(ctx: &egui::Context, f: impl FnOnce(&egui::Context)) {
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1920.0, 1080.0),
        )),
        ..Default::default()
    };
    let mut f = Some(f);
    let mut output = ctx.run_ui(raw, |ui| {
        if let Some(f) = f.take() {
            f(&ui.ctx().clone());
        }
    });
    output.textures_delta.clear();
}

/// Directions réparties sur la sphère (spirale de Fibonacci), la même pour tous.
fn directions(n: usize) -> Vec<DVec3> {
    let golden = std::f64::consts::PI * (3.0 - 5f64.sqrt());
    (0..n)
        .map(|i| {
            let z = 1.0 - 2.0 * (i as f64 + 0.5) / n as f64;
            let r = (1.0 - z * z).sqrt();
            DVec3::new(
                r * (golden * i as f64).cos(),
                r * (golden * i as f64).sin(),
                z,
            )
        })
        .collect()
}

struct Case {
    placed: Vec<Placed>,
    anchors: Vec<ObjectId>,
}

/// Une vue sur `planet` depuis `distance_m`, dans la direction `dir` ; `shift` décale le regard (la planète n'est pas au centre).
#[allow(clippy::too_many_arguments)] // aide de test : une vue = planète, direction, distance, décalage, échelle
fn labels_of(
    ctx: &egui::Context,
    fx: &Fixture,
    world: &pandora_world::World,
    scale_mode: ScaleMode,
    planet: &str,
    dir: DVec3,
    distance_m: f64,
    shift: f64,
    state: &mut LabelState,
) -> Case {
    let frame = fx.frame_of(world, world.time_tdb_s());
    let scale = radius_scale(scale_mode);
    let bridged = bridge(&frame, &ShapeTable::from_data(&fx.data));
    let id = world
        .objects()
        .iter()
        .find(|o| o.name == planet)
        .expect("planète")
        .id;
    let centre = frame
        .objects
        .iter()
        .find(|o| o.id == id)
        .expect("corps")
        .position;
    let position = centre.try_add(dir * distance_m).expect("position");
    let forward = UniversePos::delta_m(position, centre).normalize();
    let up = if forward.dot(DVec3::Z).abs() > 0.99 {
        DVec3::Y
    } else {
        DVec3::Z
    };
    let right = forward.cross(up).normalize();
    let aim = centre.try_add(right * shift * distance_m).expect("visée");
    let view = CameraView::looking_along(
        position,
        UniversePos::delta_m(position, aim).normalize(),
        up,
        DEFAULT_FOV_Y_RAD,
    );
    let anchors = label_anchors(
        &view,
        VIEWPORT,
        scale,
        &bridged.marker_sources,
        &bridged.bodies,
    );
    let scene = Scene::of_world(fx, world, None);
    let mut ui_view = scene.view(None);
    ui_view.marker_anchors = &anchors;
    let catalog = Catalog::new(Lang::En).expect("catalogue");
    let mut placed = Vec::new();
    egui_frame(ctx, |ctx| placed = place(ctx, state, &ui_view, &catalog));
    Case {
        placed,
        anchors: anchors.iter().map(|a| a.id).collect(),
    }
}

fn assert_case(case: &Case, label: &str) {
    for (a, p) in case.placed.iter().enumerate() {
        for q in &case.placed[a + 1..] {
            assert!(
                !p.rect.intersects(q.rect),
                "{label} : « {} » et « {} » se chevauchent ({:?} / {:?})",
                p.text,
                q.text,
                p.rect,
                q.rect
            );
        }
    }
    // Chaque marqueur dessiné (hors masses-tests) est dans un libellé, et dans un seul : à un clic (libellé simple) ou deux
    // (libellé de groupe puis liste, qui contient tous les membres).
    let mut labelled: Vec<ObjectId> = case.placed.iter().flat_map(|p| p.members.clone()).collect();
    labelled.sort();
    let mut drawn = case.anchors.clone();
    drawn.sort();
    assert_eq!(labelled, drawn, "{label}");
}

#[test]
fn ca133_no_two_displayed_labels_overlap_around_jupiter_and_uranus_seen_from_one_au() {
    let fx = Fixture::load();
    let ctx = egui::Context::default();
    let mut world = fx.world(false);
    let (mut cases, mut grouped, mut largest) = (0, 0, 0);
    for days in [0.0, 20.0, 100.0] {
        world
            .advance_to(T0_TDB_S + days * 86_400.0)
            .expect("avance");
        for planet in ["Jupiter", "Uranus"] {
            for (n, dir) in directions(24).into_iter().enumerate() {
                for shift in [0.0, 0.3, -0.45] {
                    let mut state = LabelState::default();
                    let case = labels_of(
                        &ctx,
                        &fx,
                        &world,
                        ScaleMode::Real,
                        planet,
                        dir,
                        AU_M,
                        shift,
                        &mut state,
                    );
                    assert_case(
                        &case,
                        &format!("{planet} J+{days} dir {n} décalage {shift}"),
                    );
                    cases += 1;
                    for p in &case.placed {
                        grouped += usize::from(p.members.len() > 1);
                        largest = largest.max(p.members.len());
                    }
                }
            }
        }
    }
    eprintln!("{cases} vues, {grouped} libellés de groupe, plus grand groupe : {largest} corps");
    assert!(
        grouped > 50 && largest >= 5,
        "le test doit exercer le regroupement"
    );
}

#[test]
fn ca133_the_group_of_a_planet_is_named_after_the_planet_with_its_hidden_count() {
    let fx = Fixture::load();
    let ctx = egui::Context::default();
    let world = fx.world(false);
    // De face, à 1 au : la planète et toutes ses lunes sont dans un seul libellé « Jupiter +4 », « Uranus +5 ».
    for (planet, text) in [("Jupiter", "Jupiter +4"), ("Uranus", "Uranus +5")] {
        let mut found = false;
        for dir in directions(24) {
            let case = labels_of(
                &ctx,
                &fx,
                &world,
                ScaleMode::Real,
                planet,
                dir,
                AU_M,
                0.0,
                &mut LabelState::default(),
            );
            found |= case.placed.iter().any(|p| p.text == text);
        }
        assert!(found, "{text} jamais obtenu");
    }
}

#[test]
fn ca133_labels_separate_when_the_camera_comes_closer_and_stay_clear_of_each_other() {
    let fx = Fixture::load();
    let ctx = egui::Context::default();
    let world = fx.world(false);
    let mut ratios = Vec::new();
    for distance_au in [1.0, 0.1, 0.03] {
        let (mut shown, mut markers) = (0, 0);
        for dir in directions(12) {
            let case = labels_of(
                &ctx,
                &fx,
                &world,
                ScaleMode::Real,
                "Jupiter",
                dir,
                distance_au * AU_M,
                0.0,
                &mut LabelState::default(),
            );
            assert_case(&case, &format!("Jupiter à {distance_au} au"));
            shown += case.placed.len();
            markers += case.anchors.len();
        }
        ratios.push(shown as f64 / markers as f64);
        eprintln!("à {distance_au} au : {shown} libellés pour {markers} marqueurs");
    }
    assert!(
        ratios[0] < ratios[1] && ratios[1] < ratios[2],
        "les libellés se séparent en s'approchant : {ratios:?}"
    );
}

#[test]
fn ca133_in_enlarged_mode_labels_follow_the_displayed_radii() {
    let fx = Fixture::load();
    let ctx = egui::Context::default();
    let mut world = fx.world(false);
    world
        .advance_to(T0_TDB_S + 10.0 * 86_400.0)
        .expect("avance");
    let (mut cases, mut hidden_by_disc) = (0, 0);
    for planet in ["Jupiter", "Uranus"] {
        for dir in directions(24) {
            let real = labels_of(
                &ctx,
                &fx,
                &world,
                ScaleMode::Real,
                planet,
                dir,
                AU_M,
                0.0,
                &mut LabelState::default(),
            );
            let big = labels_of(
                &ctx,
                &fx,
                &world,
                ScaleMode::Enlarged,
                planet,
                dir,
                AU_M,
                0.0,
                &mut LabelState::default(),
            );
            assert_case(&big, &format!("{planet} agrandi"));
            // Rayon agrandi : la planète (disque de 20 R) n'est plus un marqueur ; les lunes qu'elle cache disparaissent.
            assert!(big.anchors.len() <= real.anchors.len(), "{planet}");
            hidden_by_disc += real.anchors.len() - big.anchors.len();
            cases += 1;
        }
    }
    eprintln!("{cases} vues agrandies, {hidden_by_disc} marqueurs retirés par le rayon agrandi");
    assert!(hidden_by_disc > 0);
}

#[test]
fn indicative_cpu_cost_of_labels_and_grouping_per_frame() {
    let fx = Fixture::load();
    let world = fx.world(false);
    let frame = fx.frame_of(&world, T0_TDB_S);
    let bridged = bridge(&frame, &ShapeTable::from_data(&fx.data));
    // Le pire cas : le système solaire vu de loin, les 26 corps en marqueurs, dont deux gros groupes.
    let centre = frame
        .objects
        .iter()
        .find(|o| o.id.0 == 0)
        .map_or(UniversePos::ORIGIN, |o| o.position);
    let position = centre
        .try_add(DVec3::new(0.3, -0.2, 0.9).normalize() * 30.0 * AU_M)
        .expect("position");
    let view = CameraView::looking_along(
        position,
        UniversePos::delta_m(position, centre).normalize(),
        DVec3::Z,
        DEFAULT_FOV_Y_RAD,
    );
    let anchors = label_anchors(
        &view,
        VIEWPORT,
        1.0,
        &bridged.marker_sources,
        &bridged.bodies,
    );
    let scene = Scene::of_world(&fx, &world, None);
    let mut ui_view = scene.view(None);
    ui_view.marker_anchors = &anchors;
    let catalog = Catalog::new(Lang::En).expect("catalogue");
    let ctx = egui::Context::default();
    let mut state = LabelState::default();
    let (mut samples_us, mut shown) = (Vec::new(), 0);
    for _ in 0..2_000 {
        egui_frame(&ctx, |ctx| {
            let started = Instant::now();
            let placed = place(ctx, &mut state, &ui_view, &catalog);
            samples_us.push(started.elapsed().as_secs_f64() * 1.0e6);
            shown = placed.len();
        });
    }
    samples_us.sort_by(f64::total_cmp);
    let (median, p99) = (samples_us[1_000], samples_us[1_980]);
    eprintln!(
        "coût des libellés : {} marqueurs, {shown} libellés, médiane {median:.1} us, p99 {p99:.1} us par image",
        anchors.len()
    );
    assert!(median < 500.0, "médiane {median} us");
}
