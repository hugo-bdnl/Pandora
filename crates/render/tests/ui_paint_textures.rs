//! Régression du gel du profil `dev` après la première frame : une `UiPaint` détruite avec ses textures egui non
//! reprises paniquait (assertion de débogage de `TexturesDelta`) dans la boucle d'événements. Le rendu reprend
//! désormais les textures (`UiPaint::take_textures`) : la `UiPaint` de l'appelant se détruit sans risque.

use pandora_render::UiPaint;

/// Une vraie sortie egui de première frame : elle porte l'atlas de polices à envoyer au GPU.
fn first_frame_paint() -> UiPaint {
    let ctx = egui::Context::default();
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(800.0, 600.0),
        )),
        ..Default::default()
    };
    let output = ctx.run_ui(raw, |ui| {
        ui.label("Pandora");
    });
    UiPaint {
        primitives: ctx.tessellate(output.shapes, output.pixels_per_point),
        textures_delta: output.textures_delta,
        pixels_per_point: output.pixels_per_point,
    }
}

#[test]
fn a_paint_whose_textures_were_taken_drops_without_panicking() {
    let mut paint = first_frame_paint();
    assert!(
        !paint.textures_delta.set.is_empty(),
        "la première frame envoie l'atlas de polices"
    );
    let mut taken = paint.take_textures();
    assert!(!taken.set.is_empty(), "les textures sont reprises");
    assert!(
        paint.textures_delta.is_empty(),
        "rien ne reste dans la UiPaint"
    );
    drop(paint);
    taken.clear();
}

#[cfg(debug_assertions)]
#[test]
fn a_paint_dropped_with_its_textures_panics_in_debug_which_is_why_the_renderer_takes_them() {
    let paint = first_frame_paint();
    let dropped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || drop(paint)));
    assert!(dropped.is_err());
}
