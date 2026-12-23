//! Garde-fous de l'atténuation atmosphérique du sol : aucun corps à atmosphère ne perd son atténuation sans trace.

#![allow(clippy::disallowed_methods)]

use std::sync::Arc;

use glam::{DQuat, DVec3};
use pandora_coords::{CameraView, UniversePos};

use super::gpu_tests::{SIZE, context, formats};
use super::{GroundAttenuation, PlanetsPass, ground_attenuation};
use crate::atmosphere::{AtmospherePass, AtmosphereResources, MAX_DRAWS, def_for};
use crate::frame::{BodyDraw, MaterialKey, RenderFrame};
use crate::pass::{CameraInput, FrameInputs, RenderPass};

fn earth(key: u64, x: f64) -> BodyDraw {
    BodyDraw {
        key,
        position: UniversePos::try_from_meters(DVec3::new(x, 0.0, -4.0e7)).expect("finie"),
        radius_m: 6.371e6,
        orientation: DQuat::IDENTITY,
        material: MaterialKey("earth".to_owned()),
        shape: None,
    }
}

#[test]
fn the_ground_attenuation_state_is_explicit_for_every_case() {
    assert_eq!(
        ground_attenuation(true, false),
        GroundAttenuation::NotApplicable
    );
    assert_eq!(
        ground_attenuation(false, false),
        GroundAttenuation::NotApplicable
    );
    assert_eq!(ground_attenuation(true, true), GroundAttenuation::Table);
    assert_eq!(
        ground_attenuation(false, true),
        GroundAttenuation::MissingTable
    );
}

#[test]
fn an_atmosphere_body_drawn_without_a_ground_table_is_counted_and_never_silent() {
    let gpu = context();
    let mut planets = PlanetsPass::new(&gpu, &formats()).expect("passe planètes");
    assert_eq!(planets.unattenuated_atmosphere_bodies(), 0);
    // Sans atmosphère : rien n'est compté.
    let _ = planets.photometry("mars", None, 2.0e11, false);
    assert_eq!(planets.unattenuated_atmosphere_bodies(), 0);
    // Terre sans table : drapeau 0 ET compteur.
    let photo = planets.photometry("earth", None, 1.5e11, false);
    assert_eq!(photo[1], 0.0);
    assert_eq!(planets.unattenuated_atmosphere_bodies(), 1);
    // Avec la table : drapeau 1, compteur inchangé.
    let resources = Arc::new(AtmosphereResources::new(
        &gpu,
        *def_for("earth").expect("atmosphère"),
    ));
    planets.set_ground_illumination(&gpu, resources.ground_illumination_view());
    let photo = planets.photometry("earth", None, 1.5e11, false);
    assert_eq!(photo[1], 1.0);
    assert_eq!(planets.unattenuated_atmosphere_bodies(), 1);
}

#[test]
fn atmospheres_beyond_max_draws_are_counted_and_never_silent() {
    let gpu = context();
    let resources = Arc::new(AtmosphereResources::new(
        &gpu,
        *def_for("earth").expect("atmosphère"),
    ));
    let mut pass = AtmospherePass::new(&gpu, &formats(), resources).expect("passe atmosphère");
    let camera = CameraView::looking_along(
        UniversePos::ORIGIN,
        DVec3::NEG_Z,
        DVec3::Y,
        std::f64::consts::FRAC_PI_2,
    );
    pass.resize(&gpu, SIZE, &formats());
    let all = [earth(1, -2.0e7), earth(2, 0.0), earth(3, 2.0e7)];
    for (count, expected_dropped) in [(MAX_DRAWS, 0), (MAX_DRAWS + 1, 1)] {
        let frame = RenderFrame {
            camera,
            sun: UniversePos::try_from_meters(DVec3::new(1.5e11, 0.0, 0.0)).expect("finie"),
            bodies: &all[..count],
            points: &[],
            markers: &[],
            radius_scale: 1.0,
            t_tdb_s: 0.0,
            light_time: None,
        };
        let inputs = FrameInputs {
            frame_index: 0,
            wall_time_s: 0.0,
            camera: CameraInput::from_view(&frame.camera, SIZE[0] as f32 / SIZE[1] as f32),
            frame: &frame,
        };
        pass.prepare(&gpu, &inputs);
        assert_eq!(pass.visible_count(), MAX_DRAWS.min(count));
        assert_eq!(
            pass.dropped_count(),
            expected_dropped,
            "{count} atmosphères"
        );
    }
}
