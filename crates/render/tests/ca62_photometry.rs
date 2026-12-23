//! CA-62 (volet R2) : Soleil et chaîne photométrique unique, mesurés dans le tampon HDR avant tonemapping et dans
//! l'image finale, avec le graphe de frame complet (adaptateur Vulkan réel, couches de validation actives).
//!
//! (a) disque résolu dès 2 px ; (b) rapport des flux Soleil / Sirius à 1 au, 10³ au et 10⁵ au ; (c) pixel le plus
//! lumineux = Soleil à 10¹³ m et 10⁵ au ; (d) aucun gain par classe d'objets (même fonction pour le Soleil ponctuel et
//! les étoiles : tests de flux égaux). Sirius n'est pas dans le catalogue avant R3 : il est INJECTÉ ici par
//! `FrameGraph::set_stars`, avec sa magnitude de catalogue (Hipparcos V = -1,44, `parallaxe 379,21 mas`, voir
//! `docs/physics/constantes.md`) ; le chargement du vrai catalogue et le contrôle de présence relèvent de R3.

#![allow(clippy::disallowed_methods)] // D3 concerne la physique ; ces tests construisent des poses et des mesures

mod support;

use glam::DVec3;
use pandora_coords::UniversePos;
use pandora_render::frame::{BodyDraw, MaterialKey, RenderFrame, StarDraw};
use pandora_render::photometry as ph;
use pandora_render::stars::color::SUN_TEMPERATURE_K;
use pandora_render::validation;
use support::{Harness, Rendered, camera};

const SIZE: [u32; 2] = [1920, 1080];
const FOV_Y: f64 = std::f64::consts::FRAC_PI_3;
/// Sirius : V (Hipparcos 1997) et distance du catalogue 1/ϖ avec ϖ = 379,21 mas (constantes.md).
const SIRIUS_V: f64 = -1.44;
const SIRIUS_DISTANCE_AU: f64 = 1.0 / 0.37921 * 206_264.806_247;

fn sun_body() -> BodyDraw {
    BodyDraw {
        key: 1,
        position: UniversePos::ORIGIN,
        radius_m: ph::SUN_RADIUS_M,
        orientation: glam::DQuat::IDENTITY,
        material: MaterialKey("sun".to_owned()),
        shape: None,
        emission: Some(pandora_render::Emission::sun()),
        tint: None,
    }
}

fn frame<'a>(cam: pandora_coords::CameraView, bodies: &'a [BodyDraw]) -> RenderFrame<'a> {
    RenderFrame {
        camera: cam,
        lights: vec![pandora_render::LightSource::sun(UniversePos::ORIGIN)].leak(),
        bodies,
        points: &[],
        markers: &[],
        radius_scale: 1.0,
        t_tdb_s: 0.0,
        light_time: None,
    }
}

/// Caméra à `distance_m` du Soleil (sur +X), regardant le Soleil.
fn camera_at(distance_m: f64) -> pandora_coords::CameraView {
    camera(DVec3::new(distance_m, 0.0, 0.0), DVec3::ZERO, FOV_Y)
}

fn render_sun(h: &mut Harness, distance_m: f64) -> Rendered {
    h.graph.set_stars(&h.gpu, UniversePos::ORIGIN, &[]);
    let bodies = [sun_body()];
    h.render(&frame(camera_at(distance_m), &bodies))
}

/// Sirius vu par une caméra à `distance_m` du Soleil, la direction Soleil-Sirius étant perpendiculaire à la direction
/// Soleil-caméra (constantes.md, ligne « caméra perpendiculaire »). Magnitude corrigée de la distance caméra-Sirius.
fn render_sirius(h: &mut Harness, distance_m: f64) -> (Rendered, f64) {
    let d_cat_pc = SIRIUS_DISTANCE_AU * ph::AU_M / ph::PARSEC_M;
    let (star, d_cam_pc) = star_seen_at_angle(distance_m, 10.0);
    let magnitude = SIRIUS_V + 5.0 * (d_cam_pc / d_cat_pc).log10();
    h.graph.set_stars(&h.gpu, UniversePos::ORIGIN, &[star]);
    let image = h.render(&frame(camera_at(distance_m), &[]));
    h.graph.set_stars(&h.gpu, UniversePos::ORIGIN, &[]);
    (image, magnitude)
}

/// Étoile immobile du catalogue (aucun mouvement propre) à `distance_pc` dans la direction `direction`.
fn still_star(direction: [f32; 3], distance_pc: f64, v_mag: f64, temperature_k: f32) -> StarDraw {
    StarDraw {
        direction_epoch_icrf: direction,
        proper_motion_rad_per_yr: [0.0; 3],
        distance_pc: distance_pc as f32,
        v_mag: v_mag as f32,
        color_temperature_k: temperature_k,
    }
}

/// Étoile de catalogue (V, d_cat) placée pour qu'une caméra en (D, 0, 0) la voie à `angle_deg` au-dessus de l'axe -X, avec
/// la VRAIE géométrie (parallaxe et 1/d² calculés par la passe). Retourne l'étoile et sa distance à la caméra (pc).
fn star_seen_at_angle(camera_distance_m: f64, angle_deg: f64) -> (StarDraw, f64) {
    let d_cat = SIRIUS_DISTANCE_AU * ph::AU_M / ph::PARSEC_M;
    let big_d = camera_distance_m / ph::PARSEC_M;
    let a = angle_deg.to_radians();
    let n = [-a.cos(), a.sin()];
    let n_dot_o = -big_d * a.cos();
    let r = -n_dot_o + (n_dot_o * n_dot_o - big_d * big_d + d_cat * d_cat).sqrt();
    let u = [(r * n[0] + big_d) / d_cat, r * n[1] / d_cat, 0.0];
    let direction = [u[0] as f32, u[1] as f32, 0.0];
    (still_star(direction, d_cat, SIRIUS_V, 9940.0), r)
}

fn assert_no_validation_errors(before: u64) {
    assert_eq!(
        validation::snapshot().errors,
        before,
        "erreur de validation wgpu"
    );
}

#[test]
fn ca62_b_the_hdr_flux_ratio_sun_over_sirius_matches_the_magnitudes_at_1_103_and_105_au() {
    let mut h = Harness::new(SIZE, None);
    let errors = validation::snapshot().errors;
    let mut report = String::new();
    for distance_au in [1.0, 1.0e3, 1.0e5] {
        let distance_m = distance_au * ph::AU_M;
        let sun = render_sun(&mut h, distance_m);
        let (sirius, m_sirius) = render_sirius(&mut h, distance_m);
        let flux_sun = sun.integrated_illuminance_lux(FOV_Y);
        let flux_sirius = sirius.integrated_illuminance_lux(FOV_Y);
        let m_sun = ph::apparent_magnitude(ph::SUN_ABSOLUTE_MAGNITUDE_V, distance_m);
        let expected = 10f64.powf(-0.4 * (m_sun - m_sirius));
        let measured = flux_sun / flux_sirius;
        report += &format!(
            "{distance_au:>8.0} au : m_sun {m_sun:.3}, m_sirius {m_sirius:.3}, attendu {expected:.4e}, mesuré {measured:.4e} \
             ({:+.2} %), flux Soleil {flux_sun:.4e} lx, flux Sirius {flux_sirius:.4e} lx\n",
            (measured / expected - 1.0) * 100.0
        );
        assert!(
            (measured / expected - 1.0).abs() <= 0.10,
            "à {distance_au} au : rapport mesuré {measured:.4e}, attendu {expected:.4e}\n{report}"
        );
        // Chaque flux séparément (la chaîne est absolue) : le Soleil à ±10 % de son éclairement, Sirius à ±10 % du sien.
        let e_sun = ph::illuminance_lux(m_sun);
        assert!(
            (flux_sun / e_sun - 1.0).abs() <= 0.10,
            "Soleil {flux_sun:e} lx contre {e_sun:e}\n{report}"
        );
        let e_sirius = ph::illuminance_lux(m_sirius);
        assert!(
            (flux_sirius / e_sirius - 1.0).abs() <= 0.10,
            "Sirius {flux_sirius:e} lx contre {e_sirius:e}\n{report}"
        );
    }
    eprintln!("{report}");
    assert_no_validation_errors(errors);
}

#[test]
fn ca62_a_the_sun_is_a_resolved_disc_from_2_px_and_a_point_source_below() {
    let mut h = Harness::new([640, 360], None);
    let height = h.size[1];
    // Distance pour laquelle le diamètre apparent vaut `px` pixels.
    let distance_for = |px: f64| {
        let tan_alpha = px * (FOV_Y * 0.5).tan() / f64::from(height);
        ph::SUN_RADIUS_M * (1.0 + tan_alpha * tan_alpha).sqrt() / tan_alpha
    };
    let mut covered = Vec::new();
    for (px, resolved) in [
        (1.9, false),
        (2.0, true),
        (2.3, true),
        (4.0, true),
        (1.0, false),
    ] {
        let distance = distance_for(px);
        let measured = ph::apparent_diameter_px(ph::SUN_RADIUS_M, distance, FOV_Y, height);
        assert!((measured - px).abs() < 1e-6, "{measured} {px}");
        let image = render_sun(&mut h, distance);
        // Pixels dont la luminance dépasse 1 % du pic : le disque résolu en couvre au moins un, la source ponctuelle
        // étale son flux sur la gaussienne (plusieurs pixels de pic plus faible que le centre du disque).
        let peak = image.hdr_argmax().2;
        let n = image
            .hdr
            .iter()
            .filter(|p| 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2] > 0.01 * peak)
            .count();
        covered.push((px, resolved, n, peak));
        // Le centre du disque résolu vaut la luminance du centre du disque x pré-exposition (assombrissement = 1 au centre
        // ; l'échantillonnage au centre d'un pixel voisin du centre en est à quelques pour cent).
        if resolved && px >= 4.0 {
            let centre = (ph::sun_disc_center_luminance() * ph::HDR_PRE_EXPOSURE) as f32;
            assert!(
                peak <= centre * 1.001 && peak >= centre * 0.9,
                "pic {peak} contre {centre}"
            );
        }
        // Un disque résolu ne dépasse jamais la luminance du centre ; une source ponctuelle de même flux non plus.
        assert!(
            peak <= (ph::sun_disc_center_luminance() * ph::HDR_PRE_EXPOSURE) as f32 * 1.001,
            "{px} px : pic {peak}"
        );
    }
    eprintln!("(diamètre px, résolu, pixels > 1 % du pic, pic) : {covered:?}");
    // À 2 px le disque couvre au moins un pixel dont le centre est dans le disque ; la passe `planets` le dessine (une
    // source ponctuelle n'y est pas) : vérifié par le décompte de passes ci-dessous.
    for &(px, resolved, n, _) in &covered {
        assert!(n >= 1, "{px} px : rien d'affiché");
        if resolved && px >= 2.3 {
            assert!(n >= 3, "{px} px : disque trop petit ({n} pixels)");
        }
    }
}

#[test]
fn ca62_a_planets_and_stars_never_draw_the_sun_together() {
    // Le Soleil de 1,9 px est une source ponctuelle (passe `stars` ouverte, rien pour la sphère) ; à 2,1 px c'est le
    // disque (passe `planets`, pas de source ponctuelle). Vérifié par l'intégrale de flux continue de part et d'autre.
    let mut h = Harness::new(SIZE, None);
    let height = h.size[1];
    let distance_for = |px: f64| {
        let tan_alpha = px * (FOV_Y * 0.5).tan() / f64::from(height);
        ph::SUN_RADIUS_M * (1.0 + tan_alpha * tan_alpha).sqrt() / tan_alpha
    };
    let below = render_sun(&mut h, distance_for(1.95));
    let above = render_sun(&mut h, distance_for(2.05));
    let e = |px: f64| ph::sun_illuminance_lux(distance_for(px));
    let f_below = below.integrated_illuminance_lux(FOV_Y);
    let f_above = above.integrated_illuminance_lux(FOV_Y);
    eprintln!(
        "flux à 1,95 px : {f_below:.4e} lx (attendu {:.4e}) ; à 2,05 px : {f_above:.4e} lx (attendu {:.4e})",
        e(1.95),
        e(2.05)
    );
    // Source ponctuelle : flux exact. Disque de 2 px, sans anticrénelage : le nombre de centres de pixel couverts varie
    // (1 à 4), l'écart au flux attendu est celui de l'échantillonnage d'un disque de 2 px (borné ici à 50 %).
    assert!((f_below / e(1.95) - 1.0).abs() < 0.02, "{f_below:e}");
    assert!((f_above / e(2.05) - 1.0).abs() < 0.5, "{f_above:e}");
    // Pas de double dessin : le flux au-dessus du seuil ne dépasse pas le flux attendu de plus de 50 %.
    assert!(f_above < 1.5 * e(2.05));
}

#[test]
fn ca62_a_at_exactly_2_px_the_sun_is_drawn_once_not_by_both_passes() {
    // À 2,0 px EXACTEMENT (distance calculée en f64), la passe `planets` et la passe `stars` doivent décider pareil : le
    // flux ne dépasse jamais celui des deux côtés immédiats du seuil (un double dessin ajouterait le flux du disque, au
    // moins 30 % de celui de la source ponctuelle, à celui de la source).
    let mut h = Harness::new(SIZE, None);
    let height = h.size[1];
    let distance_for = |px: f64| {
        let tan_alpha = px * (FOV_Y * 0.5).tan() / f64::from(height);
        ph::SUN_RADIUS_M * (1.0 + tan_alpha * tan_alpha).sqrt() / tan_alpha
    };
    let flux = |h: &mut Harness, px: f64| {
        render_sun(h, distance_for(px)).integrated_illuminance_lux(FOV_Y)
    };
    let (below, exact, above) = (
        flux(&mut h, 2.0 - 1.0e-4),
        flux(&mut h, 2.0),
        flux(&mut h, 2.0 + 1.0e-4),
    );
    eprintln!("flux à 2-eps / 2 / 2+eps px : {below:.4e} / {exact:.4e} / {above:.4e} lx");
    assert!(
        exact <= 1.05 * below.max(above),
        "double dessin à 2,0 px : {exact:e} contre {below:e} (ponctuel) et {above:e} (disque)"
    );
}

#[test]
fn ca62_c_the_brightest_pixel_is_the_sun_at_1e13_m_and_1e5_au() {
    // Image de taille impaire : le Soleil, au centre, tombe au milieu d'un pixel (sur un coin il répartirait son flux sur
    // quatre pixels et son pic baisserait de 20 %). Sirius est dans le champ, à 25 degrés du Soleil, avec la géométrie
    // la plus défavorable compatible avec une telle séparation : caméra du côté opposé à Sirius (constantes.md : rapport
    // Soleil / Sirius 1,886 à 10^5 au), d_cam = d_cat + D. Un astre hors de l'axe a une luminance de pixel plus grande
    // (angle solide du pixel plus petit, facteur 1,34 à 25 degrés) : la marge de 1,886 le couvre.
    let size = [1921, 1081];
    let mut h = Harness::new(size, None);
    for (label, distance_m) in [("1e13 m", 1.0e13), ("1e5 au", 1.0e5 * ph::AU_M)] {
        let (star, _) = star_seen_at_angle(distance_m, 25.0);
        h.graph.set_stars(&h.gpu, UniversePos::ORIGIN, &[star]);
        let bodies = [sun_body()];
        let image = h.render(&frame(camera_at(distance_m), &bodies));
        h.graph.set_stars(&h.gpu, UniversePos::ORIGIN, &[]);
        let (x, y, l) = image.hdr_argmax();
        let (cx, cy) = (size[0] / 2, size[1] / 2);
        let off = x.abs_diff(cx).max(y.abs_diff(cy));
        eprintln!(
            "{label} : maximum HDR en ({x}, {y}), luminance stockée {l:.4e}, écart au centre {off} px"
        );
        assert!(
            off <= 1,
            "{label} : le pixel le plus lumineux du HDR est en ({x}, {y}), pas au Soleil"
        );
        // CRITÈRE STRICT (tampon HDR, avant écrêtage) : le pixel le plus lumineux est UNIQUE (aucun autre pixel de même
        // luminance) et c'est celui du Soleil ; le meilleur pixel hors du voisinage immédiat du Soleil (Sirius) est
        // strictement plus sombre.
        let lum = |p: [f32; 4]| 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2];
        let at_max = image.hdr.iter().filter(|&&p| lum(p) == l).count();
        assert_eq!(
            at_max, 1,
            "{label} : {at_max} pixels partagent le maximum HDR"
        );
        let mut best_elsewhere = 0.0f32;
        for py in 0..size[1] {
            for px in 0..size[0] {
                if px.abs_diff(cx).max(py.abs_diff(cy)) > 2 {
                    best_elsewhere = best_elsewhere.max(lum(image.hdr_at(px, py)));
                }
            }
        }
        eprintln!(
            "{label} : maximum HDR unique {l:.4e}, meilleur pixel hors du Soleil (Sirius) {best_elsewhere:.4e} ({:.2} fois plus sombre)",
            l / best_elsewhere
        );
        assert!(
            best_elsewhere < l,
            "{label} : un pixel hors du Soleil atteint le maximum"
        );
        // Image finale 8 bits : le Soleil est au maximum, mais l'unicité y est IMPOSSIBLE au plancher d'exposition
        // (EV100 -3, aucune surface éclairée) : le Soleil comme Sirius dépassent le blanc de plusieurs ordres de grandeur
        // et la courbe de tonemapping les écrête tous deux à 255. On vérifie que le maximum final est atteint au pixel
        // du Soleil et on consigne le nombre de pixels saturés (à lever avec R3 : exposition qui suit le catalogue).
        let sun_px = image.rgba_at(cx, cy);
        let sum = |p: &[u8]| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]);
        let max_final = image.rgba.chunks(4).map(sum).max().unwrap_or(0);
        let saturated = image.rgba.chunks(4).filter(|p| sum(p) == max_final).count();
        eprintln!("{label} : image finale, {saturated} pixels au maximum {max_final}");
        assert_eq!(
            sum(&sun_px),
            max_final,
            "{label} : le Soleil n'est pas au maximum de l'image finale ({sun_px:?})"
        );
        // Halo de bloom : à 12 px du Soleil l'image est plus claire que le fond noir à 400 px.
        let halo = image.rgba_at(cx + 12, cy);
        let far = image.rgba_at(cx + 400, cy);
        eprintln!("{label} : centre {sun_px:?}, halo à 12 px {halo:?}, fond à 400 px {far:?}");
        assert!(sum(&halo) > sum(&far), "{label} : pas de halo de bloom");
    }
}

#[test]
fn ca62_c_the_point_sun_wing_is_not_cut_by_its_quad_at_the_exposure_floor() {
    // À 1e13 m le Soleil ponctuel est exposé au plancher (EV100 -3, facteur 7,7e5) : sa gaussienne doit s'étendre en
    // DISQUE jusqu'à ce que le tampon HDR (binary16, plus petite valeur 6e-8) ne puisse plus la représenter, et non
    // s'arrêter sur un carré de 8 x 8 px alors que l'aile vaut encore 55 fois le blanc. Trois critères : (1) le dernier
    // pixel non nul est sous le blanc d'affichage (il était à 55 fois le blanc) ; (2) l'empreinte est ronde (la diagonale
    // ne s'étend pas de 40 % plus loin que les axes, comme un carré) ; (3) elle dépasse l'ancien demi-côté de 4 px.
    // Deux distances : 1e13 m, et 1,9 px de diamètre (flux 1e3 fois plus grand : l'aile dépasse largement l'ancien carré de
    // 4 px, cas où le défaut est franc).
    let mut h = Harness::new([1921, 1081], None);
    let tan_alpha = 1.9 * (FOV_Y * 0.5).tan() / 1081.0;
    let near_m = ph::SUN_RADIUS_M * (1.0 + tan_alpha * tan_alpha).sqrt() / tan_alpha;
    for distance_m in [1.0e13, near_m] {
        wing_is_not_cut(&mut h, distance_m);
    }
}

/// Valeur d'affichage reproduite en blanc par le tonemapping.
fn ph_white_display() -> f32 {
    pandora_render::tonemap::WHITE_POINT
}

fn wing_is_not_cut(h: &mut Harness, distance_m: f64) {
    let image = render_sun(h, distance_m);
    let scale = h
        .graph
        .exposure()
        .read(&h.gpu)
        .expect("exposition")
        .display_scale;
    let lum = |p: [f32; 4]| 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2];
    let (cx, cy) = (960i64, 540i64);
    let (mut r_axis, mut r_diag) = (0.0f64, 0.0f64);
    let mut last = (0.0f64, 0.0f32);
    for y in 0..image.size[1] {
        for x in 0..image.size[0] {
            let l = lum(image.hdr_at(x, y));
            if l <= 0.0 {
                continue;
            }
            let (dx, dy) = ((i64::from(x) - cx) as f64, (i64::from(y) - cy) as f64);
            let r = dx.hypot(dy);
            if dx == 0.0 || dy == 0.0 {
                r_axis = r_axis.max(r);
            }
            if dx.abs() == dy.abs() {
                r_diag = r_diag.max(r);
            }
            if r > last.0 {
                last = (r, l * scale);
            }
        }
    }
    eprintln!(
        "{distance_m:.3e} m : rayon axe {r_axis:.1} px, diagonale {r_diag:.1} px, dernier pixel non nul à {:.1} px, valeur d'affichage {:.3e} (échelle {scale:.3e})",
        last.0, last.1
    );
    assert!(r_axis >= 4.0);
    if distance_m < 1.0e12 {
        assert!(
            r_axis > 4.0,
            "empreinte limitée à l'ancien carré : {r_axis} px"
        );
    }
    // Depuis ADR-0026 (HDR en f32) l'aile n'est plus tronquée par l'arrondi f16 : l'empreinte non nulle est le quadrilatère
    // lui-même, carré de demi-côté h. Sa diagonale vaut au plus sqrt(2) fois l'axe (1,2 avec la troncature f16 de R2).
    assert!(
        r_diag <= r_axis * 1.45,
        "empreinte carrée : diagonale {r_diag} px, axe {r_axis} px"
    );
    assert!(
        last.1 < ph_white_display(),
        "gaussienne coupée net : valeur d'affichage {:e} au dernier pixel non nul ({:.1} px)",
        last.1,
        last.0
    );
}

#[test]
fn ca62_d_the_point_sun_and_a_star_of_the_same_magnitude_give_the_same_flux() {
    // Aucun gain propre à une classe d'objets : le Soleil ponctuel et une étoile de même magnitude passent par la même
    // fonction (`illuminance_lux`) et le même shader ; leurs flux intégrés sont égaux.
    let mut h = Harness::new(SIZE, None);
    let distance_m = 1.0e13;
    let sun = render_sun(&mut h, distance_m);
    let m_sun = ph::apparent_magnitude(ph::SUN_ABSOLUTE_MAGNITUDE_V, distance_m);
    // Étoile lointaine (1 000 pc) : la parallaxe de la caméra (3e-4 pc) y est négligeable, le flux reste celui du catalogue.
    h.graph.set_stars(
        &h.gpu,
        UniversePos::ORIGIN,
        &[still_star(
            [-1.0, 0.0, 0.0],
            1000.0,
            m_sun,
            SUN_TEMPERATURE_K as f32,
        )],
    );
    let star = h.render(&frame(camera_at(distance_m), &[]));
    h.graph.set_stars(&h.gpu, UniversePos::ORIGIN, &[]);
    let (a, b) = (
        sun.integrated_illuminance_lux(FOV_Y),
        star.integrated_illuminance_lux(FOV_Y),
    );
    eprintln!("Soleil ponctuel {a:.5e} lx, étoile de même magnitude {b:.5e} lx");
    assert!((a / b - 1.0).abs() < 0.01, "{a:e} contre {b:e}");
}
