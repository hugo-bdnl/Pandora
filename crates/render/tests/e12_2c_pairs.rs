//! Lot 2c d'E1.2, CA-121 : un test par type de paire impliquant des lunes, chacun avec une ombre non nulle lue sur la sortie du GPU
//! et comparée au modèle CPU selon `TOL-70` ; `TOL-70` (b) selon D122 aux grandes distances du Soleil.
//!
//! | Paire | Test | Géométrie construite |
//! |---|---|---|
//! | lune sur planète | `ca121_moon_on_planet_io_on_jupiter` | Io du côté du Soleil, ombre sur Jupiter (ellipsoïde, pôle +Y) |
//! | planète sur lune | `ca121_planet_on_moon_jupiter_on_io` | Io au bord de l'ombre de Jupiter (ellipsoïde occultant) |
//! | lune sur lune | `ca121_moon_on_moon_europa_on_io` | Europe projette son ombre sur Io, Jupiter dans la scène |
//! | Lune sur Terre | `ca121_moon_on_earth` | Lune du côté du Soleil, ombre sur la Terre (ellipsoïde) |
//! | Terre sur Lune | `ca121_earth_on_moon` | Lune au bord de l'ombre de la Terre (ellipsoïde, règle de Danjon) |
//!
//! Deux lectures du GPU : (1) le noyau de calcul évalue `shadow_sun_fraction` du shader sur l'adaptateur réel, sur des points de la
//! surface du récepteur dont une transversale à travers le bord de l'ombre, contre le modèle CPU sur les mêmes données f32
//! (`TOL-70` (b)) et contre le modèle exact en f64 de la géométrie ; (2) le graphe complet (tampon HDR, f16) : rapport de luminance
//! ombres actives / coupées de chaque pixel du récepteur contre la fraction exacte au point vu par le pixel. Le `ShadowSet` vient du
//! `ShadowPlan` de la production : le choix des occultants est celui du rendu, sans liste de corps.

#![allow(clippy::disallowed_methods)]

mod support;

use glam::{DQuat, DVec3};
use pandora_render::shadows::{ShadowPlan, ShadowSources};
use support::pairs::{
    ARIEL, CHARON, EARTH, EARTH_GROUND, EUROPA, IO, JUPITER, KernelReport, MIRANDA, MOON, NEPTUNE,
    PLUTO, Scenario, TRITON, URANUS, au, image_report, kernel_report, moon_on_moon, moon_on_planet,
    planet_on_moon, tol_70_b,
};
use support::{Harness, context};

const SIZE: [u32; 2] = [1024, 1024];
/// Image de bout en bout : tampon HDR en demi-précision (ulp relatif 4,9e-4) : le rapport de deux luminances est connu à ~1e-3.
const IMAGE_TOL: f64 = 3.0e-3;

fn print_kernel(s: &Scenario, k: &KernelReport) {
    println!(
        "{} : Soleil à {:.2} au, {} points ({} dans l'ombre, {} en pénombre), {} occultant(s) ; GPU contre CPU {:.2e}, CPU contre exact {:.2e} (seuil TOL-70 (b) {:.2e})",
        s.name,
        s.sun_distance_m() / au(1.0),
        k.points,
        k.in_umbra,
        k.in_penumbra,
        k.kept_occluders,
        k.worst_gpu_cpu,
        k.worst_cpu_exact,
        k.tol
    );
}

fn assert_kernel(s: &Scenario, k: &KernelReport) {
    print_kernel(s, k);
    assert!(k.kept_occluders >= 1, "{} : aucun occultant retenu", s.name);
    assert!(
        k.in_umbra > 20 && k.in_penumbra > 200,
        "{} : ombre et pénombre doivent être représentées",
        s.name
    );
    assert!(
        k.worst_gpu_cpu <= k.tol,
        "{} : TOL-70 (b) GPU contre CPU {:.2e} > {:.2e}",
        s.name,
        k.worst_gpu_cpu,
        k.tol
    );
    assert!(
        k.worst_cpu_exact <= k.tol,
        "{} : CPU contre exact {:.2e} > {:.2e}",
        s.name,
        k.worst_cpu_exact,
        k.tol
    );
}

fn assert_image(s: &Scenario) {
    let mut h = Harness::new(SIZE, None);
    let r = image_report(&mut h, s);
    println!(
        "{} (image) : {} pixels, {} dans l'ombre, {} en pénombre, F rendu de {:.4} à {:.4}, pire écart au modèle exact {:.2e}",
        s.name, r.compared, r.in_shadow, r.in_penumbra, r.min_fraction, r.max_fraction, r.worst
    );
    assert!(
        r.compared > 5_000,
        "{} : le récepteur doit être dans l'image",
        s.name
    );
    assert!(
        r.in_shadow > 30 || r.in_penumbra > 30,
        "{} : une ombre non nulle doit être résolue",
        s.name
    );
    assert!(
        r.min_fraction < 0.9,
        "{} : une ombre doit assombrir l'image : {}",
        s.name,
        r.min_fraction
    );
    assert!(
        r.worst < IMAGE_TOL,
        "{} : écart au modèle exact {:.2e}",
        s.name,
        r.worst
    );
}

fn io_on_jupiter() -> Scenario {
    moon_on_planet(JUPITER, IO, au(5.2), 421_700.0e3, 0.35)
}

fn jupiter_on_io() -> Scenario {
    planet_on_moon(JUPITER, IO, au(5.2), 421_700.0e3)
}

fn europa_on_io() -> Scenario {
    moon_on_moon(JUPITER, IO, EUROPA, au(5.2), 421_700.0e3, 671_100.0e3)
}

fn moon_on_earth_scene() -> Scenario {
    moon_on_planet(EARTH_GROUND, MOON, au(1.0), 384_400.0e3, 0.35)
}

fn earth_on_moon_scene(earth: support::pairs::Spec) -> Scenario {
    planet_on_moon(earth, MOON, au(1.0), 384_400.0e3)
}

#[test]
fn ca121_moon_on_planet_io_on_jupiter() {
    let s = io_on_jupiter();
    assert_kernel(&s, &kernel_report(&context(), &s));
    assert_image(&s);
}

#[test]
fn ca121_planet_on_moon_jupiter_on_io() {
    let s = jupiter_on_io();
    assert_kernel(&s, &kernel_report(&context(), &s));
    assert_image(&s);
}

#[test]
fn ca121_moon_on_moon_europa_on_io() {
    let s = europa_on_io();
    let k = kernel_report(&context(), &s);
    assert_kernel(&s, &k);
    // Jupiter est dans la scène mais derrière Io : seul Europe est retenue.
    assert_eq!(k.kept_occluders, 1);
    assert_image(&s);
}

#[test]
fn ca121_moon_on_earth() {
    let s = moon_on_earth_scene();
    assert_kernel(&s, &kernel_report(&context(), &s));
    assert_image(&s);
}

#[test]
fn ca121_earth_on_moon() {
    // Noyau : la Terre avec atmosphère (règle de Danjon, ombre agrandie) ; image : la Terre sans atmosphère, pour que le rapport de
    // luminance de la Lune soit la fraction `F` seule (la lumière réfractée de la Lune cuivrée est vérifiée par CA-124).
    let s = earth_on_moon_scene(EARTH);
    assert_kernel(&s, &kernel_report(&context(), &s));
    assert_image(&earth_on_moon_scene(EARTH_GROUND));
}

/// D122 : `TOL-70` (b) au-delà de 9,5 au vaut `1e-4 x (theta_sun(9,5 au) / theta_sun(local))`. Une paire par système, dans les deux
/// sens (lune sur planète, planète sur lune).
#[test]
fn tol_70_b_d122_far_systems_uranus_neptune_pluto() {
    // Distances moyennes au Soleil (JPL SSD, demi-grand axe) : Uranus 19,19 au, Neptune 30,07 au, Pluton 39,48 au ; distances
    // orbitales de la lune au centre de la planète (JPL SSD, satellites).
    let cases: Vec<(&str, Scenario, Scenario)> = vec![
        (
            "Uranus-Miranda",
            moon_on_planet(URANUS, MIRANDA, au(19.19), 129_900.0e3, 0.35),
            planet_on_moon(URANUS, MIRANDA, au(19.19), 129_900.0e3),
        ),
        (
            "Uranus-Ariel",
            moon_on_planet(URANUS, ARIEL, au(19.19), 190_900.0e3, 0.35),
            planet_on_moon(URANUS, ARIEL, au(19.19), 190_900.0e3),
        ),
        (
            "Neptune-Triton",
            moon_on_planet(NEPTUNE, TRITON, au(30.07), 354_759.0e3, 0.35),
            planet_on_moon(NEPTUNE, TRITON, au(30.07), 354_759.0e3),
        ),
        (
            "Pluton-Charon",
            moon_on_planet(PLUTO, CHARON, au(39.48), 19_591.0e3, 0.35),
            planet_on_moon(PLUTO, CHARON, au(39.48), 19_591.0e3),
        ),
    ];
    let gpu = context();
    for (name, moon_on, on_moon) in &cases {
        for s in [moon_on, on_moon] {
            let k = kernel_report(&gpu, s);
            println!(
                "{name} / {} : seuil D122 {:.2e} (1e-4 x {:.2})",
                s.name,
                k.tol,
                k.tol / 1.0e-4
            );
            assert_kernel(s, &k);
        }
    }
    // Le seuil croît avec la distance : 2,0 (Uranus), 3,2 (Neptune), 4,2 (Pluton) fois 1e-4.
    assert!((tol_70_b(au(19.19)) / 1.0e-4 - 19.19 / 9.5).abs() < 1e-9);
    assert_eq!(tol_70_b(au(5.2)), 1.0e-4, "au-dessous de 9,5 au : inchangé");
}

/// Aucune liste d'exclusion de corps (CA-121) : le choix des occultants ne dépend que de la géométrie (position, taille apparente).
/// Renommer tous les corps d'une scène avec des clés neutres ne change pas le `ShadowSet` (la clé n'intervient que pour l'agrandissement
/// de l'ombre des atmosphères, absente ici).
#[test]
fn the_choice_of_occluders_does_not_depend_on_body_names() {
    let sets = |s: &Scenario| {
        let frame = s.frame(s.camera());
        let sources = ShadowSources { frame: &frame };
        let mut plan = ShadowPlan::default();
        plan.build(&sources);
        (0..s.bodies.len())
            .map(|i| plan.set_for(&sources, i, DQuat::IDENTITY, None).0)
            .collect::<Vec<_>>()
    };
    let named = europa_on_io();
    let mut anonymous = europa_on_io();
    for (i, body) in anonymous.bodies.iter_mut().enumerate() {
        body.material = pandora_render::frame::MaterialKey(format!("corps-{i}"));
    }
    let (a, b) = (sets(&named), sets(&anonymous));
    assert_eq!(a, b);
    assert!(
        a.iter().any(|set| set.count() > 0),
        "la scène doit contenir une ombre"
    );
    let _ = DVec3::ZERO;
}
