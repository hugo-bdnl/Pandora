//! CA-60 (volet R2) : géométrie des cadrages de référence, vérifiée sans GPU. La capture 1 est prise à une élévation
//! solaire de 30 à 40° au point sous la caméra, la capture 2 montre la Terre en quartier (angle de phase 90°).

#![allow(clippy::disallowed_methods)] // D3 concerne la physique ; ces tests construisent des poses et des mesures

mod support;

use support::scene::reference;

#[test]
fn shot_1_is_taken_with_the_sun_between_30_and_40_degrees_above_the_horizon_under_the_camera() {
    let r = reference();
    assert!(
        (30.0..=40.0).contains(&r.shot1_sun_elevation_deg),
        "élévation solaire {:.2}°",
        r.shot1_sun_elevation_deg
    );
    // Recalcul indépendant depuis la caméra : verticale locale = direction centre de la Terre -> caméra.
    let shot = &r.shots[0];
    let up = (shot.camera - r.earth).normalize();
    let s = (r.sun - r.earth).normalize();
    let elevation = up.dot(s).asin().to_degrees();
    assert!((30.0..=40.0).contains(&elevation), "{elevation:.2}°");
    // L'altitude reste de 400 km.
    let altitude = (shot.camera - r.earth).length() - support::scene::EARTH_RADIUS_M;
    assert!((altitude - 400_000.0).abs() < 1.0, "{altitude}");
}

#[test]
fn shot_2_shows_the_earth_at_first_quarter_phase_90_degrees() {
    let r = reference();
    assert!(
        (r.shot2_earth_phase_deg - 90.0).abs() < 0.01,
        "phase de la Terre {:.4}°",
        r.shot2_earth_phase_deg
    );
    let shot = &r.shots[1];
    let d = (shot.camera - r.earth).normalize();
    let s = (r.sun - r.earth).normalize();
    assert!(d.dot(s).abs() < 1e-9, "d . s = {}", d.dot(s));
    assert!(((shot.camera - r.earth).length() - 1.0e8).abs() < 1.0);
}

#[test]
fn shot_2_has_the_earth_and_the_moon_in_the_field() {
    let r = reference();
    let shot = &r.shots[1];
    let cam = pandora_coords::CameraView::looking_along(
        support::pos(shot.camera),
        shot.target - shot.camera,
        shot.up,
        support::scene::FOV,
    );
    for (label, centre) in [("Terre", r.earth), ("Lune", r.moon)] {
        let p = pandora_render::markers::project_to_px(
            &cam,
            support::pos(centre),
            support::scene::SIZE,
        )
        .unwrap_or_else(|| panic!("{label} hors champ"));
        assert!(
            (0.0..1920.0).contains(&p[0]) && (0.0..1080.0).contains(&p[1]),
            "{label} en {p:?}"
        );
    }
}

#[test]
fn shot_1_site_is_reported() {
    let r = reference();
    eprintln!("site capture 1 : {:?}", r.shot1_site_lat_lon_deg);
    assert!(r.shot1_site_lat_lon_deg[0].abs() <= 90.0);
}
