//! Position à l'écran contre un calcul de référence indépendant : l'ellipse ANALYTIQUE, projetée par
//! `markers::project_to_px`, doit se trouver à moins de 0,5 px des segments produits.

use glam::DVec3;
use pandora_coords::{CameraView, UniversePos};

use super::*;
use crate::markers::project_to_px;
use crate::preview::curve::tessellate;

const AU: f64 = 149_597_870_700.0;
const SIZE: [u32; 2] = [1920, 1080];
const FOV: f64 = std::f64::consts::FRAC_PI_3;
const POINTS: usize = 512;

/// Point de l'ellipse de demi-grand axe `a`, excentricité `e`, foyer à l'origine, inclinée, à l'anomalie excentrique
/// `ea`.
fn ellipse(a: f64, e: f64, ea: f64) -> DVec3 {
    let tilt = DQuat::from_rotation_x(0.4) * DQuat::from_rotation_z(0.9);
    tilt * DVec3::new(a * (ea.cos() - e), a * (1.0 - e * e).sqrt() * ea.sin(), 0.0)
}

fn loop_of(a: f64, e: f64, n: usize) -> Vec<[f64; 3]> {
    (0..n)
        .map(|k| ellipse(a, e, std::f64::consts::TAU * k as f64 / n as f64).to_array())
        .collect()
}

fn distance_to(p: [f64; 2], s: &Segment) -> f64 {
    let d = [s.b_px[0] - s.a_px[0], s.b_px[1] - s.a_px[1]];
    let v = [p[0] - s.a_px[0], p[1] - s.a_px[1]];
    let len2 = d[0] * d[0] + d[1] * d[1];
    let t = if len2 > 0.0 {
        ((v[0] * d[0] + v[1] * d[1]) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (v[0] - d[0] * t).hypot(v[1] - d[1] * t)
}

/// Plus grand écart (px) entre les points visibles de l'ellipse analytique et les segments, et nombre de points jugés.
/// `around` resserre l'échantillonnage de référence autour d'une anomalie (caméra près de la ligne).
fn worst_gap(
    camera: &CameraView,
    centre: UniversePos,
    shape: (f64, f64),
    around: Option<(f64, f64)>,
    segments: &[Segment],
) -> (f64, usize) {
    let (a, e) = shape;
    let (from, span) = around.map_or((0.0, std::f64::consts::TAU), |(c, h)| (c - h, 2.0 * h));
    let mut worst = 0.0_f64;
    let mut judged = 0;
    for k in 0..20_000 {
        let ea = from + span * (f64::from(k) + 0.37) / 20_000.0;
        let p = centre.try_add(ellipse(a, e, ea)).expect("finie");
        let Some(px) = project_to_px(camera, p, SIZE) else {
            continue;
        };
        let px = [f64::from(px[0]), f64::from(px[1])];
        if !(0.0..f64::from(SIZE[0])).contains(&px[0])
            || !(0.0..f64::from(SIZE[1])).contains(&px[1])
        {
            continue;
        }
        judged += 1;
        let gap = segments
            .iter()
            .map(|s| distance_to(px, s))
            .fold(f64::INFINITY, f64::min);
        worst = worst.max(gap);
    }
    (worst, judged)
}

fn segments_for(camera: &CameraView, centre: UniversePos, points: &[[f64; 3]]) -> Vec<Segment> {
    segments_of(camera, centre, points, true, points[0])
}

fn segments_of(
    camera: &CameraView,
    centre: UniversePos,
    points: &[[f64; 3]],
    closed: bool,
    anchor: [f64; 3],
) -> Vec<Segment> {
    let lens = Lens::new(camera.orientation, camera.fov_y_rad, SIZE);
    let mut out = Vec::new();
    tessellate(
        &lens,
        UniversePos::delta_m(camera.position, centre),
        points,
        closed,
        DVec3::from_array(anchor),
        &mut out,
    );
    out
}

fn far_origin() -> UniversePos {
    UniversePos::try_from_meters(DVec3::new(7.0e14, -6.0e14, 3.7e14)).expect("finie")
}

fn look(centre: UniversePos, from: DVec3, at: DVec3) -> CameraView {
    CameraView::looking_along(
        centre.try_add(from).expect("finie"),
        at - from,
        DVec3::Z,
        FOV,
    )
}

/// Une ellipse vue en entier, de 0,01 à 6 000 au, excentricité 0 à 0,95, à l'origine et à 10^15 m.
#[test]
fn whole_orbits_match_the_reference_at_every_scale() {
    for (a_au, e) in [(0.01, 0.0), (1.0, 0.5), (30.0, 0.95), (6_000.0, 0.95)] {
        for centre in [UniversePos::ORIGIN, far_origin()] {
            let a = a_au * AU;
            let camera = look(centre, DVec3::new(0.3 * a, -2.6 * a, 1.9 * a), DVec3::ZERO);
            let segments = segments_for(&camera, centre, &loop_of(a, e, POINTS));
            let (gap, judged) = worst_gap(&camera, centre, (a, e), None, &segments);
            println!("a = {a_au} au, e = {e} : écart {gap:.3} px sur {judged} points");
            assert!(judged > 2_000, "{judged}");
            assert!(gap <= 0.5, "a = {a_au} au, e = {e} : {gap} px");
        }
    }
}

/// Caméra à 400 km de la surface d'un astre posé sur l'orbite, entre deux points fournis, au périastre et ailleurs.
#[test]
fn from_400_km_above_a_body_the_line_runs_through_it() {
    let radius = 6.371e6;
    for (a_au, e, ea) in [
        (1.0, 0.0, 1.234_5),
        (1.0, 0.95, 0.003),
        (6_000.0, 0.95, 2.6),
    ] {
        for centre in [UniversePos::ORIGIN, far_origin()] {
            let a = a_au * AU;
            let body = ellipse(a, e, ea);
            let tangent = (ellipse(a, e, ea + 1.0e-6) - body).normalize();
            let up = tangent.cross(DVec3::Z).normalize();
            let eye = body + up * (radius + 4.0e5);
            let camera = look(centre, eye, body + tangent * radius);
            let segments = segments_for(&camera, centre, &loop_of(a, e, POINTS));
            // Portion d'orbite à moins de ~200 rayons de l'astre.
            let speed = (ellipse(a, e, ea + 1.0e-6) - body).length() / 1.0e-6;
            let half = 200.0 * radius / speed;
            let (gap, judged) = worst_gap(&camera, centre, (a, e), Some((ea, half)), &segments);
            println!(
                "400 km, a = {a_au} au, e = {e} : écart {gap:.3} px sur {judged} points, {} segments",
                segments.len()
            );
            assert!(judged > 100, "{judged}");
            assert!(gap <= 0.5, "a = {a_au} au, e = {e} : {gap} px");
            assert!(segments.len() < 4_000, "{}", segments.len());
        }
    }
}

/// Caméra à 10^5 au : l'orbite tient dans quelques pixels et reste juste.
#[test]
fn from_a_hundred_thousand_au_the_orbit_stays_in_place() {
    let centre = far_origin();
    let a = 6_000.0 * AU;
    let camera = look(
        centre,
        DVec3::new(0.0, -1.0e5 * AU, 2.0e4 * AU),
        DVec3::ZERO,
    );
    let segments = segments_for(&camera, centre, &loop_of(a, 0.3, POINTS));
    let (gap, judged) = worst_gap(&camera, centre, (a, 0.3), None, &segments);
    assert!(judged > 2_000 && gap <= 0.5, "{gap} px sur {judged}");
}

/// La caméra est au centre d'une orbite circulaire : la moitié de la ligne est derrière elle, la ligne traverse le plan
/// proche ; tout ce qui sort est fini, dans le champ élargi et sur la référence.
#[test]
fn the_line_behind_the_camera_and_across_the_near_plane_does_not_break() {
    for centre in [UniversePos::ORIGIN, far_origin()] {
        let camera = look(centre, DVec3::new(0.0, 0.0, 2.0), DVec3::new(AU, 0.0, 2.0));
        let segments = segments_for(&camera, centre, &loop_of(AU, 0.0, POINTS));
        assert!(!segments.is_empty());
        for s in &segments {
            for (p, depth) in [(s.a_px, s.depth[0]), (s.b_px, s.depth[1])] {
                assert!((-9.0..=f64::from(SIZE[0]) + 9.0).contains(&p[0]), "{p:?}");
                assert!((-9.0..=f64::from(SIZE[1]) + 9.0).contains(&p[1]), "{p:?}");
                assert!((0.0..=1.0 + 1e-9).contains(&depth), "{depth}");
            }
        }
        let (gap, judged) = worst_gap(&camera, centre, (AU, 0.0), None, &segments);
        assert!(judged > 500 && gap <= 0.5, "{gap} px sur {judged}");
    }
    // Ligne qui passe à 1 cm sous l'œil, donc à travers le plan proche.
    let points = loop_of(AU, 0.0, POINTS);
    let on_line = DVec3::from_array(points[10]);
    let tangent = (DVec3::from_array(points[11]) - on_line).normalize();
    let camera = look(
        UniversePos::ORIGIN,
        on_line + DVec3::new(0.0, 0.0, 0.01),
        on_line + tangent * 100.0,
    );
    let segments = segments_for(&camera, UniversePos::ORIGIN, &points);
    assert!(!segments.is_empty() && segments.len() < MAX_SEGMENTS);
    assert!(
        segments
            .iter()
            .all(|s| s.a_px.iter().chain(&s.b_px).all(|v| v.is_finite()))
    );
}

/// Déplacer d'un même vecteur la caméra et le centre ne déplace rien à l'écran : pas de tremblement loin de l'origine.
#[test]
fn a_far_origin_moves_nothing_on_screen() {
    let points = loop_of(AU, 0.6, POINTS);
    let from = DVec3::new(0.3 * AU, -AU, 0.7 * AU);
    let near = segments_for(
        &look(UniversePos::ORIGIN, from, DVec3::ZERO),
        UniversePos::ORIGIN,
        &points,
    );
    let far = segments_for(
        &look(far_origin(), from, DVec3::ZERO),
        far_origin(),
        &points,
    );
    assert_eq!(near.len(), far.len());
    for (a, b) in near.iter().zip(&far) {
        assert!((a.a_px[0] - b.a_px[0]).abs() < 0.01 && (a.a_px[1] - b.a_px[1]).abs() < 0.01);
    }
}

#[test]
fn nothing_is_drawn_without_a_usable_loop() {
    let camera = look(
        UniversePos::ORIGIN,
        DVec3::new(0.0, -3.0 * AU, 0.0),
        DVec3::ZERO,
    );
    let lens = Lens::new(camera.orientation, FOV, SIZE);
    let mut out = Vec::new();
    for points in [vec![], vec![[0.0; 3]], vec![[0.0; 3], [f64::NAN, 0.0, 0.0]]] {
        tessellate(
            &lens,
            DVec3::new(0.0, 3.0 * AU, 0.0),
            &points,
            true,
            DVec3::ZERO,
            &mut out,
        );
        assert!(out.is_empty(), "{points:?}");
    }
    // Un dernier point répété ne change rien.
    let mut closed = loop_of(AU, 0.2, 64);
    let open = segments_for(&camera, UniversePos::ORIGIN, &closed);
    closed.push(closed[0]);
    assert_eq!(segments_for(&camera, UniversePos::ORIGIN, &closed), open);
}

/// Un visiteur ne revient pas : sa ligne s'arrête à ses deux bouts, où que soit l'astre sur elle (vu dans le produit le
/// 2026-12-29 : une corde refermait la trajectoire).
#[test]
fn an_open_line_stops_at_both_ends() {
    let points: Vec<[f64; 3]> = (-256..=256)
        .map(|k| {
            let h = f64::from(k) / 256.0 * 3.0;
            [AU * (1.2 - h.cosh()), AU * 0.7 * h.sinh(), 0.0]
        })
        .collect();
    let from = DVec3::new(-4.0 * AU, 0.0, 25.0 * AU);
    let camera = look(UniversePos::ORIGIN, from, DVec3::new(-4.0 * AU, 0.0, 0.0));
    let lens = Lens::new(camera.orientation, FOV, SIZE);
    let px = |p: DVec3| lens.to_px(lens.to_view * (p - from));
    let ends = [points[0], points[512]].map(DVec3::from_array);
    let chord = px(0.5 * (ends[0] + ends[1]));
    let nearest = |segments: &[Segment], p: [f64; 2]| {
        segments
            .iter()
            .map(|s| distance_to(p, s))
            .fold(f64::INFINITY, f64::min)
    };
    for anchor in [0, 1, 100, 256, 511, 512] {
        let open = segments_of(&camera, UniversePos::ORIGIN, &points, false, points[anchor]);
        assert!(
            nearest(&open, chord) > 50.0,
            "corde, astre au point {anchor}"
        );
        for p in &points {
            let gap = nearest(&open, px(DVec3::from_array(*p)));
            assert!(gap < 0.5, "trou de {gap} px, astre au point {anchor}");
        }
    }
    let closed = segments_of(&camera, UniversePos::ORIGIN, &points, true, points[0]);
    assert!(nearest(&closed, chord) < 1.0, "le contrôle voit la corde");
}
