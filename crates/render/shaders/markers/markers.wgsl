// Marqueurs d'objets trop petits à l'écran (lot R1, EF-11) : glyphe de taille fixe en pixels, centré sur la position
// projetée (calculée par le CPU en f64, NDC). Anneau fin (SDF) plus petit point central ; le marqueur sélectionné est
// plus grand et plus brillant. Dessiné sans test de profondeur, par-dessus la scène. Les étiquettes de texte sont
// peintes par l'UI (egui), pas ici.

struct View {
    tan_half: vec2<f32>,
    near: f32,
    pad: f32,
    viewport_px: vec2<f32>,
    pad2: vec2<f32>,
};

@group(0) @binding(0) var<uniform> view: View;

struct VsIn {
    @builtin(vertex_index) vertex: u32,
    // xy : centre NDC ; z : demi-côté en pixels ; w : 1 = sélectionné.
    @location(0) centre_size_selected: vec4<f32>,
};

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) local_px: vec2<f32>,
    @location(1) @interpolate(flat) half_px: f32,
    @location(2) @interpolate(flat) selected: f32,
};

@vertex
fn vs_main(in: VsIn) -> VsOut {
    let corner = vec2<f32>(f32(in.vertex & 1u), f32(in.vertex >> 1u)) * 2.0 - 1.0;
    let half_px = in.centre_size_selected.z;
    var out: VsOut;
    out.local_px = corner * half_px;
    out.half_px = half_px;
    out.selected = in.centre_size_selected.w;
    out.clip = vec4<f32>(in.centre_size_selected.xy + corner * half_px / (view.viewport_px * 0.5), 0.0, 1.0);
    return out;
}

// Luminance (HDR, avant exposition) du marqueur : assez haute pour rester lisible sur le fond du ciel ; l'exposition
// est fixée par la chaîne photométrique (R2) et ajustera cette valeur.
const RADIANCE: f32 = 1.0;
const SELECTED_RADIANCE: f32 = 2.0;
const SELECTED_TINT: vec3<f32> = vec3<f32>(1.0, 0.78, 0.35);

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let r = length(in.local_px);
    let outer = in.half_px - 1.0;
    // Anneau d'épaisseur ~1,5 px au bord du glyphe, point central de 1,5 px de rayon.
    let ring = 1.0 - smoothstep(0.0, 1.0, abs(r - (outer - 0.75)) - 0.75);
    let dot_ = 1.0 - smoothstep(0.5, 1.5, r);
    let coverage = clamp(max(ring, dot_), 0.0, 1.0);
    if (coverage <= 0.0) {
        discard;
    }
    let sel = in.selected > 0.5;
    let rgb = select(vec3<f32>(RADIANCE), SELECTED_TINT * SELECTED_RADIANCE, sel);
    return vec4<f32>(rgb * coverage, coverage);
}
