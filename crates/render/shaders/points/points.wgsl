// Masses-tests affichées comme des points (lot R1) : une instance par point, un quadrilatère de côté fixe en pixels,
// disque adouci dans le fragment. Positions en repère VUE (rotation seule, caméra à l'origine), calculées par le CPU
// relativement à la caméra. Profondeur testée contre les planètes (un point derrière une planète est masqué), non écrite.

struct View {
    tan_half: vec2<f32>,
    near: f32,
    pad: f32,
    viewport_px: vec2<f32>,
    pad2: vec2<f32>,
};

@group(0) @binding(0) var<uniform> view: View;

// Côté du quadrilatère (pixels) : 3 px couvre un disque de diamètre 2 px, avec le bord adouci.
const SIZE_PX: f32 = 3.0;
// Luminance d'un point (HDR, avant exposition) : un point a une luminance, pas une photométrie propre ; la chaîne
// photométrique commune (spec 003 § 5.3) la remplacera.
const RADIANCE: f32 = 0.9;

struct VsIn {
    @builtin(vertex_index) vertex: u32,
    // xyz : position (m, repère vue) ; w : inutilisé.
    @location(0) position: vec4<f32>,
};

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) local: vec2<f32>,
};

@vertex
fn vs_main(in: VsIn) -> VsOut {
    let corner = vec2<f32>(f32(in.vertex & 1u), f32(in.vertex >> 1u)) * 2.0 - 1.0;
    let dist = -in.position.z;
    var out: VsOut;
    out.local = corner;
    if (dist <= view.near) {
        // Derrière la caméra ou dans le plan proche : sommet hors du volume de clip, rien n'est rasterisé.
        out.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        return out;
    }
    let centre = vec2<f32>(in.position.x, in.position.y) / (dist * view.tan_half);
    let half_ndc = vec2<f32>(SIZE_PX) / view.viewport_px;
    out.clip = vec4<f32>(centre + corner * half_ndc, view.near / dist, 1.0);
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let r = length(in.local);
    // Disque plein jusqu'à 2/3 du demi-côté, adouci jusqu'au bord.
    let coverage = 1.0 - smoothstep(0.6, 1.0, r);
    if (coverage <= 0.0) {
        discard;
    }
    return vec4<f32>(vec3<f32>(RADIANCE) * coverage, coverage);
}
