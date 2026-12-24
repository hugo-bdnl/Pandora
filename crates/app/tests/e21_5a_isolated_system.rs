//! E2.1 lot 5a, CA-201 (partie testable sans fenêtre) : une étoile d'un système isolé se trouve par la recherche, se rejoint
//! par le vol (EF-10b) et reste centrée à 0,5 px près pendant 60 s (ENF-21), à 5 × 10⁴ et à 9 × 10⁴ au.
#![allow(clippy::disallowed_methods)] // D3 concerne la physique ; ce test mesure des pixels

mod support;

use pandora_app::product_camera::{initial_rig, nav_targets};
use pandora_content::creator::{ISOLATED_MAX_DISTANCE_M, ISOLATED_MIN_DISTANCE_M};
use pandora_events::EventKind;
use pandora_i18n::{Catalog, Lang};
use pandora_model::{ObjectId, RegionId};
use pandora_navigation::search::SearchIndex;
use pandora_navigation::{CameraMode, CameraRig, KeyState, NavInput};
use pandora_sim::constants::{AU_M, DAY_S};
use pandora_ui::names::search_entries;
use pandora_world::{FrameState, World};
use serde_json::json;
use support::{Fixture, T0_TDB_S};

const VIEWPORT_PX: [u32; 2] = [1920, 1080];
const FRAME_S: f64 = 1.0 / 60.0;
/// Vitesse du temps pendant la mesure : 1 jour par seconde.
const SIM_STEP_S: f64 = DAY_S * FRAME_S;

fn frame(w: &World) -> FrameState {
    let mut out = FrameState {
        t_tdb_s: 0.0,
        objects: Vec::new(),
        test_mass_positions: Vec::new(),
        fidelity_by_region: Vec::new(),
    };
    w.publish(w.time_tdb_s(), &mut out).expect("image");
    out
}

fn step(rig: &CameraRig, frame: &FrameState) -> CameraRig {
    let input = NavInput {
        drag_px: [0.0; 2],
        pan_px: [0.0; 2],
        scroll: 0.0,
        keys: KeyState::default(),
        click_px: None,
        viewport_px: VIEWPORT_PX,
        cancel: false,
    };
    rig.update(&input, &nav_targets(frame, 1.0).0, &[], FRAME_S)
        .0
}

/// Écart au centre de l'écran de `id`, par la projection du rendu (position relative caméra en f32).
fn centre_error_px(rig: &CameraRig, frame: &FrameState, id: ObjectId) -> f64 {
    let view = rig.view();
    let target = frame.objects.iter().find(|o| o.id == id).expect("cible");
    let rel = target.position.to_camera_relative_f32(view.position);
    let c = view.orientation.as_quat().inverse() * rel;
    assert!(c.z < 0.0, "cible derrière la caméra");
    let half_h = f64::from(VIEWPORT_PX[1]) * 0.5;
    let scale = half_h / (view.fov_y_rad * 0.5).tan();
    let x = f64::from(c.x) / f64::from(-c.z) * scale;
    let y = f64::from(c.y) / f64::from(-c.z) * scale;
    x.hypot(y)
}

#[test]
fn ca_201_an_isolated_star_is_found_flown_to_and_stays_centred() {
    let fx = Fixture::load();
    let catalog = Catalog::new(Lang::Fr).expect("catalogue");
    for distance_m in [ISOLATED_MIN_DISTANCE_M, ISOLATED_MAX_DISTANCE_M] {
        let mut w = fx.world(false);
        let t = T0_TDB_S + DAY_S;
        w.advance_to(t).expect("avance");
        let payload = json!({ "name": "Lointaine", "mass_solar": 1.0, "distance_m": distance_m });
        w.submit(EventKind("create-system".into()), t, payload)
            .expect("saisie");
        w.advance_to(t).expect("avance");
        assert_eq!(w.regions().len(), 2);
        assert_eq!(w.regions()[1].id, RegionId(1));

        let entries = search_entries(w.objects(), &fx.registries.categories, &catalog);
        let hits = SearchIndex::new(entries).query("lointaine");
        let star = hits.first().expect("trouvée").id;
        assert_eq!(Some(star), w.regions()[1].primary);

        let first = frame(&w);
        let start = initial_rig(&first, 1.0).expect("vue de départ");
        let mut rig = step(&start, &first).fly_to(star);
        let mut landed_after = None;
        for k in 0..1200 {
            w.advance_to(w.time_tdb_s() + SIM_STEP_S).expect("avance");
            rig = step(&rig, &frame(&w));
            if rig.mode() == (CameraMode::Follow { target: star }) {
                landed_after = Some(k);
                break;
            }
        }
        let landed_after =
            landed_after.unwrap_or_else(|| panic!("vol jamais arrivé : {:?}", rig.mode()));
        let mut worst = 0.0_f64;
        let mut distances = (f64::INFINITY, 0.0_f64);
        for _ in 0..3600 {
            w.advance_to(w.time_tdb_s() + SIM_STEP_S).expect("avance");
            let image = frame(&w);
            rig = step(&rig, &image);
            worst = worst.max(centre_error_px(&rig, &image, star));
            let target = image.objects.iter().find(|o| o.id == star).expect("cible");
            let d = pandora_coords::UniversePos::delta_m(target.position, rig.view().position)
                .length()
                / target.radius_m;
            distances = (distances.0.min(d), distances.1.max(d));
        }
        println!(
            "CA-201 à {:.0} au : arrivée après {landed_after} images, tremblement max {worst:e} px (tolérance 0,5), \
             distance caméra {:.3} à {:.3} rayons",
            distance_m / AU_M,
            distances.0,
            distances.1
        );
        assert!(worst <= 0.5, "{worst} px");
        assert!(
            distances.1 / distances.0 < 1.01,
            "suivi à distance constante"
        );
    }
}
