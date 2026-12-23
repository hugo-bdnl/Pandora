//! Exposition automatique et tonemapping du lot R2 (D38) mesurés sur le graphe complet : Saturne (capture 3, la scène
//! que la moyenne géométrique brûlait), réglage manuel en EV, chromaticité conservée par la courbe.

#![allow(clippy::disallowed_methods)] // D3 concerne la physique ; ces tests construisent des poses et des mesures

mod support;

use pandora_coords::CameraView;
use pandora_render::frame::RenderFrame;
use support::scene::{FOV, SIZE, reference};
use support::{Harness, Rendered, pos};

fn assets() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

fn srgb_to_linear(c: u8) -> f64 {
    let c = f64::from(c) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Rend la capture 3 (Saturne) avec la compensation `bias_ev` portée par la caméra, comme le fait le produit.
fn render_saturn(h: &mut Harness, bias_ev: f64) -> (Rendered, f64) {
    let r = reference();
    let shot = &r.shots[2];
    let mut cam =
        CameraView::looking_along(pos(shot.camera), shot.target - shot.camera, shot.up, FOV);
    cam.exposure_bias_ev = bias_ev;
    let frame = RenderFrame {
        camera: cam,
        lights: &[pandora_render::LightSource::sun(pos(r.sun))],
        bodies: &r.bodies,
        points: &[],
        markers: &[],
        radius_scale: 1.0,
        t_tdb_s: 0.0,
        light_time: None,
    };
    let image = h.render(&frame);
    let disc_radius_px = {
        let d = (r.saturn - shot.camera).length();
        (60_268_000.0 / d).asin().tan() * f64::from(SIZE[1]) / (FOV * 0.5).tan() * 0.5
    };
    (image, disc_radius_px)
}

fn harness() -> Option<Harness> {
    if !assets().join("textures/saturn.ktx2").exists() {
        eprintln!("assets/textures/saturn.ktx2 absent : test ignoré");
        return None;
    }
    Some(Harness::new(SIZE, Some(&assets())))
}

/// Pixels du disque de Saturne (0,8 rayon) dont la valeur finale est éclairée (somme > 120).
fn lit_disc_pixels(image: &Rendered, radius_px: f64) -> Vec<(u32, u32)> {
    let (cx, cy) = (f64::from(SIZE[0]) / 2.0, f64::from(SIZE[1]) / 2.0);
    let mut out = Vec::new();
    for y in 0..SIZE[1] {
        for x in 0..SIZE[0] {
            let d = (f64::from(x) + 0.5 - cx).hypot(f64::from(y) + 0.5 - cy);
            if d < 0.8 * radius_px {
                let p = image.rgba_at(x, y);
                if u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]) > 120 {
                    out.push((x, y));
                }
            }
        }
    }
    out
}

#[test]
fn the_sunlit_saturn_disc_is_not_burnt_and_keeps_its_ochre_hue() {
    let Some(mut h) = harness() else { return };
    let (image, radius) = render_saturn(&mut h, 0.0);
    let exposure = h.graph.exposure().read(&h.gpu).expect("exposition");
    let lit = lit_disc_pixels(&image, radius);
    assert!(
        lit.len() > 1000,
        "disque éclairé introuvable : {} pixels",
        lit.len()
    );
    let n = lit.len() as f64;
    let (mut r, mut g, mut b) = (0.0, 0.0, 0.0);
    let mut saturated = 0usize;
    for &(x, y) in &lit {
        let p = image.rgba_at(x, y);
        r += f64::from(p[0]);
        g += f64::from(p[1]);
        b += f64::from(p[2]);
        if p[0] >= 250 && p[1] >= 250 && p[2] >= 250 {
            saturated += 1;
        }
    }
    let (r, g, b) = (r / n, g / n, b / n);
    let frac = saturated as f64 / n;
    eprintln!(
        "Saturne : {} pixels éclairés, moyenne finale RVB ({r:.1}, {g:.1}, {b:.1}), {:.2} % saturés, luminance mesurée {:.3e} cd/m², facteur {:.3e}",
        lit.len(),
        frac * 100.0,
        exposure.avg_luminance_cd_m2,
        exposure.display_scale
    );
    assert!(
        frac < 0.02,
        "disque brûlé : {:.1} % des pixels éclairés sont blancs",
        frac * 100.0
    );
    assert!(r < 235.0, "disque presque blanc (R moyen {r:.0})");
    // Teinte ocre : rouge > vert > bleu, bleu nettement plus bas que le rouge (en linéaire).
    let (lr, lb) = (srgb_to_linear(r as u8), srgb_to_linear(b as u8));
    assert!(r > g && g > b, "teinte non ocre : ({r:.0}, {g:.0}, {b:.0})");
    assert!(
        lb < 0.85 * lr,
        "bleu trop proche du rouge : {lb:.3} contre {lr:.3}"
    );
}

#[test]
fn the_tone_curve_keeps_the_chromaticity_of_unclipped_pixels() {
    // Reinhard sur la luminance : pour un pixel non écrêté, le rapport des canaux linéaires de l'image finale est celui
    // du tampon HDR. Appliqué canal par canal, le rouge (plus grand) serait plus compressé que le bleu.
    let Some(mut h) = harness() else { return };
    h.graph.settings().set_bloom_enabled(false);
    let (image, radius) = render_saturn(&mut h, 0.0);
    let lit = lit_disc_pixels(&image, radius);
    let mut worst = 0.0f64;
    let mut checked = 0;
    for &(x, y) in lit.iter().step_by(37) {
        let hdr = image.hdr_at(x, y);
        let p = image.rgba_at(x, y);
        if p[2] < 90 || p[0] >= 250 {
            continue; // quantification 8 bits ou canal écrêté
        }
        let hdr_ratio = f64::from(hdr[0] / hdr[2]);
        let out_ratio = srgb_to_linear(p[0]) / srgb_to_linear(p[2]);
        worst = worst.max((out_ratio / hdr_ratio - 1.0).abs());
        checked += 1;
    }
    eprintln!(
        "{checked} pixels vérifiés, écart maximal du rapport R/B : {:.1} %",
        worst * 100.0
    );
    assert!(checked > 50, "trop peu de pixels vérifiables : {checked}");
    assert!(
        worst < 0.06,
        "chromaticité altérée de {:.1} %",
        worst * 100.0
    );
}

#[test]
fn plus_one_ev_doubles_the_displayed_luminance_before_clipping() {
    let Some(mut h) = harness() else { return };
    let mut scale_at = |bias: f64| {
        let _ = render_saturn(&mut h, bias);
        h.graph
            .exposure()
            .read(&h.gpu)
            .expect("exposition")
            .display_scale
    };
    let (base, plus, minus) = (scale_at(0.0), scale_at(1.0), scale_at(-1.0));
    eprintln!("facteur d'affichage : 0 EV {base:.5e}, +1 EV {plus:.5e}, -1 EV {minus:.5e}");
    assert!(
        (plus / base - 2.0).abs() < 1e-4,
        "+1 EV : rapport {}",
        plus / base
    );
    assert!(
        (minus / base - 0.5).abs() < 1e-4,
        "-1 EV : rapport {}",
        minus / base
    );
}

#[test]
fn the_displayed_pixel_value_follows_the_camera_bias_in_the_linear_range() {
    // De bout en bout (caméra -> exposition -> image 8 bits) : dans la partie linéaire de la courbe (valeurs d'affichage
    // petites), +1 EV double la valeur linéaire affichée. Pixel sombre de l'espace (anneaux faiblement éclairés).
    let Some(mut h) = harness() else { return };
    h.graph.settings().set_bloom_enabled(false);
    let (a, _) = render_saturn(&mut h, -3.0);
    let (b, _) = render_saturn(&mut h, -2.0);
    let (cx, cy) = (SIZE[0] / 2, SIZE[1] / 2);
    let mut ratios = Vec::new();
    for dy in (0..400).step_by(41) {
        for dx in (0..400).step_by(43) {
            let (x, y) = (cx + dx, cy.saturating_sub(dy));
            let (pa, pb) = (a.rgba_at(x, y), b.rgba_at(x, y));
            let (la, lb) = (srgb_to_linear(pa[1]), srgb_to_linear(pb[1]));
            // Valeurs assez grandes pour la quantification, assez petites pour la partie linéaire de la courbe.
            if la > 0.01 && lb < 0.08 {
                ratios.push(lb / la);
            }
        }
    }
    eprintln!("{} pixels, rapports {ratios:?}", ratios.len());
    assert!(
        ratios.len() >= 3,
        "pas assez de pixels de mesure : {}",
        ratios.len()
    );
    for r in ratios {
        assert!(
            (r - 2.0).abs() < 0.25,
            "+1 EV a multiplié la valeur affichée par {r}"
        );
    }
}
