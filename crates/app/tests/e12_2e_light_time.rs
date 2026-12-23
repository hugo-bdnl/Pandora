//! Lot 2e d'E1.2 : le temps de lumière dans le rendu des ombres (EF-04b (3), CA-122 volet rendu, `TOL-71`).
//!
//! Deux chemins, sans GPU :
//! - `the_shadow_set_holds_the_retarded_galileans_and_the_negative_control_fails` : vue de publication -> `ViewLight` ->
//!   `RenderFrame::light_time` -> `ShadowPlan` -> `ShadowSet`, sur la scène à 26 corps (Jupiter et les Galiléennes) ;
//! - `the_host_frame_carries_the_light_source_of_its_own_view` : l'hôte RÉEL (`take_frame`, `HostHandle::frame_view`) par
//!   `product::read_host_frame_with_light`, fonction que `ProductSource::fetch_frame` appelle telle quelle.
//!
//! Limite : ne sont PAS exercés ici, faute de fenêtre et de GPU, `ProductSource::light_time` (une ligne : `ViewLight::source`,
//! testé) et la ligne de `shell::redraw` qui pose `RenderFrame::light_time` depuis `FrameSource::light_time`. Les débrancher ne
//! fait échouer aucun test ; ils sont couverts par la relecture seulement. Le `RenderFrame` des tests est construit comme celui
//! du shell.
//!
//! Précision. `ShadowSet` est en f32 : à 4 10^8 - 1,9 10^9 m (Galiléennes vues de Jupiter) le pas est de 32 à 128 m, à 7,8 10^11 m
//! (Soleil vu de Jupiter) de 65 km. On ne peut donc PAS y lire 1 m. La preuve se fait en deux temps :
//! 1. en f64, `ViewLight` (la lecture que le plan reçoit) contre la solution itérée à convergence de la vue : `TOL-71`, 1 m ;
//! 2. le `ShadowSet` contient l'arrondi f32 EXACT (au pas f32 près) de cette solution, alors que la lecture sans retard s'en
//!    écarte de `|v| tau` (kilomètres) : des dizaines à des milliers de pas f32. Le Soleil, dont le décalage est sous le pas
//!    f32 de 65 km, n'est vérifié qu'en f64 (point 1, avec son contrôle négatif en f64) et à l'arrondi f32 près.

mod support;

use std::sync::Arc;

use pandora_app::bridge::{ShapeTable, bridge};
use pandora_app::light_time::ViewLight;
use pandora_app::product::read_host_frame_with_light;
use pandora_coords::UniversePos;
use pandora_coords::glam::{DQuat, DVec3};
use pandora_events::EventKind;
use pandora_model::{ObjectId, PropertyKey};
use pandora_render::shadows::{
    LightTimeSource, ShadowSet, ShadowSources, ShadowStats, penumbra_reach, shadow_set_for,
};
use pandora_render::{BodyDraw, CameraView, RenderFrame};
use pandora_sim::constants::DAY_S;
use pandora_world::{FrameState, HostCommand, PublishView, World};
use serde_json::json;
use support::{Fixture, SUN, T0_TDB_S};

const JUPITER: ObjectId = ObjectId(6);
const GALILEANS: [(&str, ObjectId); 4] = [
    ("Io", ObjectId(14)),
    ("Europe", ObjectId(15)),
    ("Ganymède", ObjectId(16)),
    ("Callisto", ObjectId(17)),
];
/// `TOL-71`, position.
const TOL71_M: f64 = 1.0;
/// Solution « itérée à convergence » (comme `crates/world/tests/e12_1e_light_time.rs`).
const CONVERGED: usize = 40;

fn t(days: f64) -> f64 {
    T0_TDB_S + days * DAY_S
}

struct Scene {
    view: Arc<PublishView>,
    state: FrameState,
    bodies: Vec<BodyDraw>,
    lights: Vec<pandora_render::LightSource>,
    sun: UniversePos,
    light: ViewLight,
}

impl Scene {
    fn at(world: &World, shapes: &ShapeTable, at: f64) -> Self {
        let view = world.publication_view().expect("vue de publication");
        let mut state = FrameState {
            t_tdb_s: 0.0,
            objects: Vec::new(),
            test_mass_positions: Vec::new(),
            fidelity_by_region: Vec::new(),
        };
        view.publish(at, &mut state).expect("image");
        let bridged = bridge(&state, shapes);
        let mut light = ViewLight::default();
        light.set_frame(Some(Arc::clone(&view)), &state);
        Self {
            view,
            state,
            bodies: bridged.bodies,
            lights: bridged.lights,
            sun: bridged.sun.expect("Soleil"),
            light,
        }
    }

    fn index_of(&self, id: ObjectId) -> usize {
        self.bodies
            .iter()
            .position(|b| b.key == id.0)
            .expect("corps dessiné")
    }

    fn position_of(&self, id: ObjectId) -> UniversePos {
        self.bodies[self.index_of(id)].position
    }

    /// `RenderFrame` de production (`shell.rs`), avec ou sans temps de lumière, à l'échelle `scale`.
    fn frame<'a>(&'a self, scale: f64, timed: bool) -> RenderFrame<'a> {
        RenderFrame {
            camera: CameraView::looking_along(UniversePos::ORIGIN, DVec3::X, DVec3::Y, 1.0),
            lights: &self.lights,
            bodies: &self.bodies,
            points: &[],
            markers: &[],
            radius_scale: scale,
            t_tdb_s: self.state.t_tdb_s,
            light_time: timed.then_some(&self.light as &dyn LightTimeSource),
        }
    }

    fn set(&self, receiver: ObjectId, scale: f64, timed: bool) -> (ShadowSet, ShadowStats) {
        let frame = self.frame(scale, timed);
        shadow_set_for(
            &ShadowSources { frame: &frame },
            self.index_of(receiver),
            DQuat::IDENTITY,
        )
    }

    /// Solution itérée à convergence (référence de `TOL-71`) de `id` vu de `receiver`.
    fn converged(&self, receiver: UniversePos, id: ObjectId) -> UniversePos {
        let mut out = Vec::new();
        self.view
            .retarded_with(receiver, self.state.t_tdb_s, &[id], CONVERGED, &mut out)
            .expect("référence");
        out[0].position
    }
}

fn world_at(fx: &Fixture, days: f64) -> World {
    let mut world = fx.world(false);
    world.advance_to(t(days)).expect("avance");
    world
}

/// Score de pénombre de la lune `moon` sur Jupiter, positions GÉOMÉTRIQUES (pour choisir l'instant d'un transit d'ombre).
fn geometric_score(scene: &Scene, moon: ObjectId) -> Option<f64> {
    let (m, j) = (scene.position_of(moon), scene.position_of(JUPITER));
    penumbra_reach(
        UniversePos::delta_m(m, scene.sun),
        pandora_render::photometry::SUN_RADIUS_M,
        scene.bodies[scene.index_of(moon)].radius_m,
        UniversePos::delta_m(m, j),
        scene.bodies[scene.index_of(JUPITER)].radius_m,
    )
}

fn f32_step(x: f32) -> f64 {
    f64::from(f32::EPSILON) * f64::from(x.abs())
}

/// Un instant par Galiléenne où son ombre touche Jupiter le plus près de l'axe (balayage de `t(30)` à `t(30) + 20 j`, pas de
/// 30 min), `None` si aucun transit sur la fenêtre.
fn transit_instants(
    world: &World,
    shapes: &ShapeTable,
) -> Vec<(&'static str, ObjectId, Option<f64>)> {
    let mut best: Vec<(f64, f64)> = vec![(f64::INFINITY, 0.0); GALILEANS.len()];
    let start = t(30.0);
    for step in 0..960 {
        let at = start + f64::from(step) * 1800.0;
        let scene = Scene::at(world, shapes, at);
        for (k, (_, id)) in GALILEANS.iter().enumerate() {
            if let Some(score) = geometric_score(&scene, *id)
                && score < best[k].0
            {
                best[k] = (score, at);
            }
        }
    }
    GALILEANS
        .iter()
        .zip(best)
        .map(|((name, id), (score, at))| (*name, *id, score.is_finite().then_some(at)))
        .collect()
}

#[test]
fn the_shadow_set_holds_the_retarded_galileans_and_the_negative_control_fails() {
    let fx = Fixture::load();
    let world = world_at(&fx, 60.0);
    assert_eq!(world.objects().iter().count(), 26, "scène de référence");
    let shapes = ShapeTable::from_data(&fx.data);
    let instants = transit_instants(&world, &shapes);
    let mut checked = 0;
    for (name, id, at) in instants {
        let Some(at) = at else {
            println!(
                "{name} : aucun transit d'ombre sur Jupiter dans la fenêtre de balayage (non vérifié)"
            );
            continue;
        };
        let scene = Scene::at(&world, &shapes, at);
        let jupiter = scene.position_of(JUPITER);
        let moon = scene.position_of(id);
        let reference = scene.converged(jupiter, id);
        // 1. f64 : la lecture que reçoit le plan, contre la solution convergée (TOL-71).
        let read = scene.light.body(jupiter, at, id.0).expect("lecture");
        let f64_error_m = UniversePos::delta_m(reference, read).length();
        assert!(f64_error_m <= TOL71_M, "{name} : lecture à {f64_error_m} m");
        let sun_ref = scene.converged(jupiter, SUN);
        let sun_read = scene.light.light(jupiter, at, SUN.0).expect("Soleil");
        let sun_error_m = UniversePos::delta_m(sun_ref, sun_read).length();
        assert!(sun_error_m <= TOL71_M, "Soleil : {sun_error_m} m");
        // Contrôle négatif du Soleil, en f64 : sans retard, il est lu à `|v_soleil| tau` de la solution convergée.
        let sun_shift_m = UniversePos::delta_m(sun_ref, scene.sun).length();
        assert!(
            sun_shift_m > 1.0e3,
            "{name} : Soleil sans retard décalé de seulement {sun_shift_m} m"
        );
        println!("CA122 {name} : Soleil sans retard, décalage {sun_shift_m:.0} m");
        // Contrôle négatif : `|v| tau` >> 1 m, et l'ombre sans retard est ailleurs.
        let speed = scene
            .view
            .state_at(id, at)
            .expect("état")
            .local
            .velocity_m_per_s;
        let speed = (speed[0] * speed[0] + speed[1] * speed[1] + speed[2] * speed[2]).sqrt();
        let tau = UniversePos::delta_m(jupiter, reference).length() / 299_792_458.0;
        let shift_m = UniversePos::delta_m(reference, moon).length();
        assert!(speed * tau > 1.0e3, "{name} : |v| tau = {} m", speed * tau);
        // 2. ShadowSet : l'occultant est l'arrondi f32 de la solution convergée ; sans retard il en est à `shift_m`.
        let want = UniversePos::delta_m(jupiter, reference);
        let (timed, stats) = scene.set(JUPITER, 1.0, true);
        let (plain, _) = scene.set(JUPITER, 1.0, false);
        assert_eq!(stats.light_time_fallbacks, 0);
        let find = |set: &ShadowSet, near: DVec3| -> Option<usize> {
            (0..set.count()).find(|&i| {
                (DVec3::new(
                    f64::from(set.occ[i][0]),
                    f64::from(set.occ[i][1]),
                    f64::from(set.occ[i][2]),
                ) - near)
                    .length()
                    < 1.0e6
            })
        };
        let i = find(&timed, want).unwrap_or_else(|| panic!("{name} absente de l'ensemble"));
        let i_plain = find(&plain, want).expect("sans retard, l'occultant est aussi retenu");
        let step = [0, 1, 2].map(|k| f32_step(timed.occ[i][k]));
        let delta_timed = [0, 1, 2].map(|k| (f64::from(timed.occ[i][k]) - want[k]).abs());
        let delta_plain = [0, 1, 2].map(|k| (f64::from(plain.occ[i_plain][k]) - want[k]).abs());
        for k in 0..3 {
            assert!(
                delta_timed[k] <= step[k],
                "{name} axe {k} : {} m, pas f32 {}",
                delta_timed[k],
                step[k]
            );
        }
        let worst_plain = delta_plain.iter().copied().fold(0.0, f64::max);
        let max_step = step.iter().copied().fold(0.0, f64::max);
        assert!(
            worst_plain > 10.0 * max_step.max(1.0) && worst_plain > 100.0 * TOL71_M,
            "{name} : sans retard, écart de seulement {worst_plain} m (pas f32 {max_step} m)"
        );
        println!(
            "CA122 {name} : tau {tau:.4} s, |v| tau = {:.0} m, lecture f64 {f64_error_m:.2e} m (Soleil {sun_error_m:.2e} m) ; ShadowSet \
             {:.1} m (pas f32 {max_step:.1} m) ; SANS retard {worst_plain:.0} m (décalage géométrique {shift_m:.0} m)",
            speed * tau,
            delta_timed.iter().copied().fold(0.0, f64::max),
        );
        // Le Soleil du ShadowSet est l'arrondi f32 de la solution convergée (pas de 65 km : décalage non résolu).
        let sun_want = UniversePos::delta_m(jupiter, sun_ref);
        for k in 0..3 {
            assert!(
                (f64::from(timed.sun[k]) - sun_want[k]).abs() <= f32_step(timed.sun[k]),
                "Soleil axe {k}"
            );
        }
        checked += 1;
    }
    assert!(checked >= 1, "au moins Io doit transiter sur la fenêtre");
}

#[test]
fn an_unreadable_retarded_instant_falls_back_to_the_geometric_position_and_is_counted() {
    let fx = Fixture::load();
    let mut world = fx.world(false);
    let io = GALILEANS[0].1;
    let gm = world.objects().get(io).expect("Io").properties[&PropertyKey::new("gm")].value_si;
    let payload = json!({ "object": io.0, "properties": [{ "key": "gm", "value_si": 1.5 * gm, "unit": "M3PerS2" }] });
    world
        .submit(EventKind("modify-body".to_owned()), t(5.0), payload)
        .expect("événement");
    world.advance_to(t(6.0)).expect("avance");
    let view = world.publication_view().expect("vue");
    let at = view.earliest_readable_tdb_s().expect("fenêtre") + 10.0;
    let shapes = ShapeTable::from_data(&fx.data);
    let scene = Scene::at(&world, &shapes, at);
    let jupiter = scene.position_of(JUPITER);
    // Le Soleil (2 600 s de lumière) est lu avant la fenêtre : illisible, repli ; Io (1,4 s) reste lisible.
    assert!(scene.light.light(jupiter, at, SUN.0).is_none());
    assert!(scene.light.body(jupiter, at, io.0).is_some());
    let before = scene.light.fallbacks();
    let (set, stats) = scene.set(JUPITER, 1.0, true);
    let (plain, _) = scene.set(JUPITER, 1.0, false);
    assert!(stats.light_time_fallbacks >= 1, "repli compté : {stats:?}");
    assert!(
        scene.light.fallbacks() > before,
        "repli compté aussi par la source"
    );
    assert_eq!(
        set.sun, plain.sun,
        "Soleil géométrique à t pour la paire illisible"
    );
    assert_eq!(set.sun_dir, plain.sun_dir);
    // Mode agrandi (D116) : ni ombre ni lecture, donc aucun repli, même sur la vue qui en provoque à l'échelle réelle.
    let counted = scene.light.fallbacks();
    let (set, stats) = scene.set(JUPITER, 20.0, true);
    assert_eq!(set, ShadowSet::EMPTY);
    assert_eq!(stats, ShadowStats::default());
    assert_eq!(
        scene.light.fallbacks(),
        counted,
        "aucun retard calculé en mode agrandi"
    );
}

/// Coût CPU par frame des ombres sur la scène réelle à 26 corps, TOUS récepteurs (pire cas : 26 `set_for`, comme la passe `planets`
/// avec les 26 corps visibles), sans puis avec temps de lumière : mesure, `#[ignore]`.
/// `cargo test -p pandora-app --locked --test e12_2e_light_time -- --ignored --nocapture ca122_shadow_cpu_cost`
#[test]
#[ignore = "mesure : voir l'en-tête"]
fn ca122_shadow_cpu_cost() {
    let fx = Fixture::load();
    let world = world_at(&fx, 60.0);
    let shapes = ShapeTable::from_data(&fx.data);
    let transit = transit_instants(&world, &shapes)[0]
        .2
        .expect("transit d'Io");
    for (what, at) in [
        ("t0 + 40 j (aucune éclipse)", t(40.0)),
        ("transit de l'ombre d'Io", transit),
    ] {
        let scene = Scene::at(&world, &shapes, at);
        measure(&scene, what);
    }
}

fn measure(scene: &Scene, what: &str) {
    // Coût par image de la borne de vitesse (`ViewLight::set_frame` : une lecture d'état par objet).
    let mut light = ViewLight::default();
    let mut times: Vec<f64> = (0..520)
        .map(|_| {
            let started = std::time::Instant::now();
            light.set_frame(Some(Arc::clone(&scene.view)), &scene.state);
            started.elapsed().as_secs_f64() * 1e3
        })
        .skip(20)
        .collect();
    times.sort_by(f64::total_cmp);
    println!(
        "CA122 (NON OFFICIELLE) set_frame (borne de vitesse, 26 objets) : médiane {:.4} ms, p99 {:.4} ms",
        times[times.len() / 2],
        times[times.len() * 99 / 100]
    );
    use pandora_render::shadows::ShadowPlan;
    let mut plan = ShadowPlan::default();
    let mut run = |timed: bool| -> (f64, f64, u32, u32) {
        let frame = scene.frame(1.0, timed);
        let sources = ShadowSources { frame: &frame };
        let (mut samples, mut kept, mut fallbacks) = (Vec::new(), 0, 0);
        for round in 0..2_020 {
            let started = std::time::Instant::now();
            plan.build(&sources);
            let (mut k, mut f) = (0, 0);
            for r in 0..scene.bodies.len() {
                let (set, stats) = plan.set_for(&sources, r, DQuat::IDENTITY, None);
                k += set.count() as u32;
                f += stats.light_time_fallbacks;
            }
            if round >= 20 {
                samples.push(started.elapsed().as_secs_f64() * 1e3);
            }
            (kept, fallbacks) = (k, f);
        }
        samples.sort_by(f64::total_cmp);
        (
            samples[samples.len() / 2],
            samples[samples.len() * 99 / 100],
            kept,
            fallbacks,
        )
    };
    for (label, timed) in [
        ("sans retard", false),
        ("avec retard", true),
        ("sans retard", false),
        ("avec retard", true),
    ] {
        let (median, p99, kept, fallbacks) = run(timed);
        println!(
            "CA122 (NON OFFICIELLE) ombres CPU, 26 récepteurs, {what}, {label} : médiane {median:.4} ms, p99 {p99:.4} ms ; occultants retenus {kept}, replis {fallbacks}"
        );
    }
}

/// M1 : le chemin de l'hôte réel. Sensible à `HostHandle::frame_view` et à `set_frame` : sans l'un d'eux, la source n'est pas
/// prête, ou ses lectures ne sont pas celles de la vue de l'image.
#[test]
fn the_host_frame_carries_the_light_source_of_its_own_view() {
    let fx = Fixture::load();
    let host = fx.host(false);
    // Le monde doit exister avant `t - 2 600 s` : on avance de 30 jours, puis on fige.
    host.send(HostCommand::SetWarp(128.0 * DAY_S))
        .expect("warp");
    let begun = std::time::Instant::now();
    while host.time_tdb_s() < t(30.0) {
        assert!(begun.elapsed().as_secs() < 60, "monde en retard");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    host.send(HostCommand::Pause(true)).expect("pause");
    while !host.clock().is_paused() {
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let mut frame = FrameState {
        t_tdb_s: 0.0,
        objects: Vec::new(),
        test_mass_positions: Vec::new(),
        fidelity_by_region: Vec::new(),
    };
    let mut light = ViewLight::default();
    assert!(light.source().is_none(), "rien avant la première image");
    let (wanted, clamped) = host.present_tdb_s();
    host.request_frame(wanted, clamped);
    read_host_frame_with_light(&host, &mut frame, &mut light);
    let shapes = ShapeTable::from_data(&fx.data);
    let bridged = bridge(&frame, &shapes);
    let position_of = |id: ObjectId| {
        bridged
            .bodies
            .iter()
            .find(|b| b.key == id.0)
            .expect("corps")
            .position
    };
    let (jupiter, io) = (position_of(JUPITER), position_of(GALILEANS[0].1));
    let source = light
        .source()
        .expect("source prête après une image de l'hôte");
    let view = host.frame_view().expect("vue de l'image");
    // La vue est celle de l'image : mêmes bits.
    let sample = frame
        .objects
        .iter()
        .find(|o| o.id == GALILEANS[0].1)
        .expect("Io");
    assert_eq!(
        view.state_at(sample.id, frame.t_tdb_s)
            .expect("état")
            .position,
        sample.position
    );
    // Lecture retardée de la source = solution convergée de CETTE vue (TOL-71), et nettement différente de la géométrique.
    let read = source
        .body(jupiter, frame.t_tdb_s, GALILEANS[0].1.0)
        .expect("lecture");
    let mut out = Vec::new();
    view.retarded_with(
        jupiter,
        frame.t_tdb_s,
        &[GALILEANS[0].1],
        CONVERGED,
        &mut out,
    )
    .expect("référence");
    let error = UniversePos::delta_m(out[0].position, read).length();
    let shift = UniversePos::delta_m(out[0].position, io).length();
    println!(
        "CA122 hôte réel : Io lu à {error:.2e} m de la référence, décalage géométrique {shift:.0} m"
    );
    assert!(error <= TOL71_M, "{error} m");
    assert!(shift > 1.0e3, "sans retard, Io serait à {shift} m");
    assert!(source.max_speed_over_c() >= 3.0e-4);
    host.stop().expect("arrêt");
}
