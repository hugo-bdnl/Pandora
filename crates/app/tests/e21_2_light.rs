//! Lot 2 d'E2.1, côté application : CA-181 (a) (`TOL-88`, température par la loi de masse de `pandora-content`) et le pont
//! vers le rendu (CA-183 : Soleil de référence ; CA-186 : le nom d'un astre ne choisit rien).

#![allow(clippy::disallowed_methods)]

use pandora_app::bridge::{ShapeTable, bridge};
use pandora_content::stellar::star_values;
use pandora_coords::UniversePos;
use pandora_coords::glam::{DQuat, DVec3};
use pandora_model::{CategoryId, Composition, Emission, ObjectId, RenderHint, UniformTint};
use pandora_render::light::{PM13_NODES, rho_v};
use pandora_render::{LightSource, TintClass};
use pandora_sim::constants::GM_SUN_NOMINAL_M3_PER_S2;
use pandora_world::{FrameState, ObjectSample};

/// Table de `docs/physics/creation-astres.md` § 7, transcrite une seconde fois (contrôle de la table du rendu).
const DOC_T: [f64; 22] = [
    2800.0, 3060.0, 3210.0, 3430.0, 3560.0, 3850.0, 4100.0, 4440.0, 4830.0, 5270.0, 5772.0, 6550.0,
    7220.0, 8100.0, 9700.0, 12_300.0, 15_700.0, 20_600.0, 26_000.0, 31_400.0, 37_100.0, 44_900.0,
];
const DOC_BC: [f64; 22] = [
    -4.199, -3.110, -2.510, -1.930, -1.620, -1.150, -0.930, -0.630, -0.375, -0.195, -0.085, -0.020,
    0.010, 0.000, -0.210, -0.730, -1.340, -2.030, -2.580, -2.990, -3.410, -4.010,
];
/// `(M en M☉, T (K), rho_V, E/E☉)` du tableau du § 7.
const DOC_MASSES: [(f64, f64, f64, f64); 7] = [
    (0.179, 3290.66, 1.382562e-2, 4.223213e-4),
    (0.3, 3518.16, 3.065870e-2, 2.042665e-3),
    (0.5, 3785.00, 6.310796e-2, 1.134530e-2),
    (1.0, 5771.92, 0.999_931_3, 0.983_996_4),
    (2.0, 8373.55, 4.622_269, 21.462_57),
    (5.0, 16_167.03, 18.089_68, 215.788_8),
    (31.0, 41_421.14, 90.159_99, 8_113.014),
];

fn doc_formula(t: f64) -> f64 {
    let i = DOC_T.partition_point(|&n| n < t).clamp(1, 21);
    let w = (t.ln() - DOC_T[i - 1].ln()) / (DOC_T[i].ln() - DOC_T[i - 1].ln());
    let bc = DOC_BC[i - 1] * (1.0 - w) + DOC_BC[i] * w;
    (t / 5772.0).powi(4) * 10f64.powf(0.4 * (bc + 0.085))
}

#[test]
fn ca181_a_rho_v_and_the_illuminance_ratio_match_the_formula_and_the_table() {
    for (i, (t, bc)) in PM13_NODES.iter().enumerate() {
        assert_eq!((*t, *bc), (DOC_T[i], DOC_BC[i]), "nœud {i}");
    }
    for (mass, t_doc, rho_doc, e_doc) in DOC_MASSES {
        let star = star_values(mass * GM_SUN_NOMINAL_M3_PER_S2, None);
        let t = star.effective_temperature_k;
        let rho = rho_v(t);
        let radius = star.radius_m / 6.957e8;
        let e = rho * radius * radius;
        let formula = (rho / doc_formula(t) - 1.0).abs();
        println!(
            "TOL-88 (a) M = {mass} : T = {t:.2} K, R = {radius:.5} R☉, rho_V = {rho:.7e} (tableau {rho_doc:.7e}, écart \
             {:.1e}, tolérance 2e-6 ; formule {formula:.1e}, tolérance 1e-12), E/E☉ = {e:.7e} (écart {:.1e})",
            (rho / rho_doc - 1.0).abs(),
            (e / e_doc - 1.0).abs()
        );
        assert!((t - t_doc).abs() < 0.01, "{mass} : T = {t}");
        assert!(formula <= 1e-12, "{mass}");
        assert!((rho / rho_doc - 1.0).abs() <= 2e-6, "{mass}");
        assert!((e / e_doc - 1.0).abs() <= 2e-6, "{mass}");
    }
}

fn sample(id: u64, name_category: &str, horizons_id: Option<&str>, x: f64) -> ObjectSample {
    ObjectSample {
        id: ObjectId(id),
        position: UniversePos::try_from_meters(DVec3::new(x, 0.0, 0.0)).expect("finie"),
        radius_m: 6.957e8,
        orientation: DQuat::IDENTITY,
        category: CategoryId(name_category.to_owned()),
        horizons_id: horizons_id.map(str::to_owned),
        hint: RenderHint::Sphere { texture: None },
        emission: None,
        tint: None,
    }
}

fn state(objects: Vec<ObjectSample>) -> FrameState {
    FrameState {
        t_tdb_s: 0.0,
        objects,
        test_mass_positions: Vec::new(),
        fidelity_by_region: Vec::new(),
    }
}

fn emission(t: f64) -> Option<Emission> {
    Some(Emission {
        radius_m: 6.957e8,
        effective_temperature_k: t,
        luminosity_w: 3.828e26,
    })
}

#[test]
fn ca183_the_unmodified_sun_is_the_reference_white_and_a_modified_one_follows_its_values() {
    let mut sun = sample(1, "star", Some("10"), 0.0);
    sun.emission = emission(5772.0);
    let b = bridge(&state(vec![sun.clone()]), &ShapeTable::default());
    let expected = LightSource {
        key: 1,
        ..LightSource::sun(sun.position)
    };
    println!(
        "CA-183 Soleil non modifié : {:?} (attendu : blanc, luminance mesurée)",
        b.lights
    );
    assert_eq!(b.lights, vec![expected]);
    sun.emission = emission(6000.0);
    let modified = bridge(&state(vec![sun]), &ShapeTable::default());
    assert_ne!(modified.lights[0].rgb, [1.0; 3]);
    assert!(modified.lights[0].luminance_cd_m2 > expected.luminance_cd_m2);
}

#[test]
fn ca186_the_bridge_gives_a_tinted_body_neither_texture_nor_emission_nor_test_mesh() {
    let composition = Composition::new(0.0, 0.0).expect("composition");
    // La catégorie « planet » est celle des astres créés. `ObjectSample` ne porte pas de nom : le pont ne peut pas en tenir
    // compte. Le choix des clés de texture par numéro Horizons est prouvé par les tests de `pandora-content` (lot 1a).
    let planet = |id: u64| {
        let mut o = sample(id, "planet", None, f64::from(id as u32) * 1.0e11);
        o.tint = Some(UniformTint {
            composition,
            bond_albedo: 0.25,
        });
        o
    };
    let b = bridge(
        &state((1..=4).map(planet).collect()),
        &ShapeTable::default(),
    );
    for body in &b.bodies {
        assert_eq!(body.material.0, "planet", "ni texture, ni cube");
        assert!(body.emission.is_none(), "ni émission");
        assert!(pandora_render::atmosphere::def_for(&body.material.0).is_none());
        assert!(pandora_render::rings::spec_for(&body.material.0).is_none());
        let tint = body.tint.expect("teinte unie");
        assert_eq!((tint.class, tint.bond_albedo), (TintClass::Rock, 0.25));
    }
}

#[test]
fn ca184_a_created_star_under_2_px_has_an_ef11_marker() {
    let mut star = sample(9, "star", None, 1.0e13);
    star.emission = emission(3500.0);
    let b = bridge(&state(vec![star]), &ShapeTable::default());
    let camera = pandora_coords::CameraView::looking_along(
        UniversePos::ORIGIN,
        DVec3::X,
        DVec3::Z,
        std::f64::consts::FRAC_PI_3,
    );
    let markers = pandora_app::bridge::markers(&camera, [1920, 1080], 1.0, &b.marker_sources, None);
    println!(
        "CA-184 étoile créée à 1e13 m : {} marqueur EF-11 (attendu 1)",
        markers.len()
    );
    assert_eq!(markers.len(), 1);
    assert_eq!(markers[0].position, b.bodies[0].position);
}
