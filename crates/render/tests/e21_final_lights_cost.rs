//! CA-192 (spec 005, lot 6) : surcoût GPU des sources secondaires, CONSIGNÉ contre 0,3 ms (ADR-0031, non bloquant).
//! Même image 1080p (Terre et Lune vues à 400 km, côté jour) avec le Soleil seul, puis avec en plus les deux étoiles de la
//! scène de référence E2.1 à 1 000 au (1 et 0,3 M☉) ; blocs alternés pour annuler la dérive de fréquence du GPU.
//! `#[ignore]` : mesure, GPU exclusif, joué par `tools/e21f/run_final.py`.
//!
//! `cargo nextest run -p pandora-render --release --locked --run-ignored ignored-only --no-capture -E 'binary(e21_final_lights_cost)'`

#![allow(clippy::disallowed_methods)]

mod support;

use glam::{DQuat, DVec3};
use pandora_render::frame::{BodyDraw, MaterialKey, RenderFrame};
use pandora_render::photometry as ph;
use pandora_render::{Emission, LightSource};
use support::{Harness, camera, pos};

const EARTH_R: f64 = 6.371e6;
const PASSES: usize = 3;
const BLOCKS: usize = 4;
const BLOCK_FRAMES: usize = 40;
const SKIP_FRAMES: usize = 6;

fn body(key: u64, center: DVec3, radius_m: f64, material: &str) -> BodyDraw {
    BodyDraw {
        key,
        position: pos(center),
        radius_m,
        orientation: DQuat::IDENTITY,
        material: MaterialKey(material.to_owned()),
        shape: None,
        emission: None,
        tint: None,
    }
}

fn median(values: &mut [f64]) -> f64 {
    values.sort_by(f64::total_cmp);
    values.get(values.len() / 2).copied().unwrap_or(f64::NAN)
}

/// Temps GPU (somme des passes), ms, des images d'un bloc, chauffe écartée.
fn block(h: &mut Harness, frame: &RenderFrame<'_>, out: &mut Vec<f64>) {
    for k in 0..BLOCK_FRAMES {
        let report = h.submit_only(frame, 0.0);
        if k >= SKIP_FRAMES {
            out.extend(
                report
                    .gpu_samples
                    .iter()
                    .map(|s| s.pass_ms.iter().sum::<f64>()),
            );
        }
        std::thread::sleep(std::time::Duration::from_millis(4));
    }
}

#[test]
#[ignore = "mesure de performance (GPU exclusif)"]
fn e21_secondary_lights_cost() {
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    assert!(
        assets.join("textures/earth.ktx2").is_file(),
        "textures requises"
    );
    let mut h = Harness::new([1920, 1080], Some(&assets));
    let sun_at = DVec3::new(0.6, 0.2, 0.77).normalize() * ph::AU_M;
    let sun = LightSource::sun(pos(sun_at));
    let star = |key: u64, at: DVec3, temperature_k: f64, radius_sun: f64| {
        LightSource::new(
            key,
            pos(at),
            radius_sun * ph::SUN_RADIUS_M,
            &Emission::star(temperature_k),
        )
    };
    let one = [sun];
    // `(T, R)` des étoiles de 1 et 0,3 M☉ : lois de `creation-astres.md` § 3 (mêmes valeurs que `e21_2_light.rs`).
    let three = [
        sun,
        star(
            11,
            DVec3::new(-700.0, 300.0, 650.0) * ph::AU_M,
            5771.92,
            0.992,
        ),
        star(
            12,
            DVec3::new(-720.0, 320.0, 650.0) * ph::AU_M,
            3518.16,
            0.258_12,
        ),
    ];
    let bodies = [
        body(1, DVec3::ZERO, EARTH_R, "earth"),
        body(2, DVec3::new(2.0e8, 0.5e8, -3.0e8), 1.737e6, "moon"),
    ];
    let view = camera(
        DVec3::new(0.2, 0.3, 1.0).normalize() * (EARTH_R + 4.0e5),
        DVec3::new(EARTH_R * 0.6, 0.0, 0.0),
        std::f64::consts::FRAC_PI_3,
    );
    let frame = |lights| RenderFrame {
        camera: view,
        lights,
        bodies: &bodies,
        points: &[],
        markers: &[],
        radius_scale: 1.0,
        t_tdb_s: 0.0,
        light_time: None,
    };
    let (f1, f3) = (frame(&one[..]), frame(&three[..]));
    let mut warm = Vec::new();
    block(&mut h, &f1, &mut warm);
    let mut deltas = Vec::new();
    for pass in 1..=PASSES {
        let (mut base, mut with) = (Vec::new(), Vec::new());
        for _ in 0..BLOCKS {
            block(&mut h, &f1, &mut base);
            block(&mut h, &f3, &mut with);
        }
        assert!(!base.is_empty() && !with.is_empty(), "aucun relevé GPU");
        let (b, w) = (median(&mut base), median(&mut with));
        println!("E21F-LIGHTS-PASS pass={pass} base_ms={b:.4} with_ms={w:.4}");
        deltas.push((w - b, b, w));
    }
    deltas.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (delta, base, with) = deltas[PASSES / 2];
    println!("E21F-LIGHTS base_ms={base:.4} with_ms={with:.4} delta_ms={delta:.4} passes={PASSES}");
}
