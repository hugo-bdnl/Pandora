// Bloom (lot R2, D15) : chaîne de réduction à 13 échantillons puis remontée en tente 3 x 3 (Jimenez, « Next
// Generation Post Processing in Call of Duty: Advanced Warfare », SIGGRAPH 2014, technique publiée). Le premier niveau
// travaille sur des valeurs d'AFFICHAGE (valeur stockée x facteur d'exposition) bornées à `clamp_value`, pondérées par
// l'inverse de (1 + luminance) dans chaque groupe de 4 échantillons (moyenne de Karis) pour que les points les plus
// brillants (Soleil : 1e9 cd/m²) ne produisent ni scintillement ni halo plus large que l'écran.

struct State {
    display_scale: f32,
    avg_lum: f32,
    ev100: f32,
    pad: f32,
};

struct Params {
    // Taille d'un texel de l'image lue (uv).
    texel: vec2<f32>,
    clamp_value: f32,
    pad: f32,
};

@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var src_sampler: sampler;
@group(0) @binding(2) var<storage, read> state: State;
@group(0) @binding(3) var<uniform> p: Params;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let x = f32((index << 1u) & 2u);
    let y = f32(index & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

fn tap(uv: vec2<f32>, dx: f32, dy: f32) -> vec3<f32> {
    return textureSampleLevel(src, src_sampler, uv + vec2<f32>(dx, dy) * p.texel, 0.0).rgb;
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

fn karis(c: vec3<f32>) -> f32 {
    return 1.0 / (1.0 + luma(c));
}

fn prepare(c: vec3<f32>) -> vec3<f32> {
    return min(c * state.display_scale, vec3<f32>(p.clamp_value));
}

@fragment
fn fs_down_first(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = frag.xy * 2.0 * p.texel; // la cible a la moitié de la résolution de la source
    let a = prepare(tap(uv, -2.0, 2.0));
    let b = prepare(tap(uv, 0.0, 2.0));
    let c = prepare(tap(uv, 2.0, 2.0));
    let d = prepare(tap(uv, -2.0, 0.0));
    let e = prepare(tap(uv, 0.0, 0.0));
    let f = prepare(tap(uv, 2.0, 0.0));
    let g = prepare(tap(uv, -2.0, -2.0));
    let h = prepare(tap(uv, 0.0, -2.0));
    let i = prepare(tap(uv, 2.0, -2.0));
    let j = prepare(tap(uv, -1.0, 1.0));
    let k = prepare(tap(uv, 1.0, 1.0));
    let l = prepare(tap(uv, -1.0, -1.0));
    let m = prepare(tap(uv, 1.0, -1.0));
    let g0 = (a + b + d + e) * 0.25;
    let g1 = (b + c + e + f) * 0.25;
    let g2 = (d + e + g + h) * 0.25;
    let g3 = (e + f + h + i) * 0.25;
    let g4 = (j + k + l + m) * 0.25;
    let w0 = 0.125 * karis(g0);
    let w1 = 0.125 * karis(g1);
    let w2 = 0.125 * karis(g2);
    let w3 = 0.125 * karis(g3);
    let w4 = 0.5 * karis(g4);
    let sum = g0 * w0 + g1 * w1 + g2 * w2 + g3 * w3 + g4 * w4;
    return vec4<f32>(sum / (w0 + w1 + w2 + w3 + w4), 1.0);
}

@fragment
fn fs_down(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = frag.xy * 2.0 * p.texel;
    let a = tap(uv, -2.0, 2.0);
    let b = tap(uv, 0.0, 2.0);
    let c = tap(uv, 2.0, 2.0);
    let d = tap(uv, -2.0, 0.0);
    let e = tap(uv, 0.0, 0.0);
    let f = tap(uv, 2.0, 0.0);
    let g = tap(uv, -2.0, -2.0);
    let h = tap(uv, 0.0, -2.0);
    let i = tap(uv, 2.0, -2.0);
    let j = tap(uv, -1.0, 1.0);
    let k = tap(uv, 1.0, 1.0);
    let l = tap(uv, -1.0, -1.0);
    let m = tap(uv, 1.0, -1.0);
    var o = e * 0.125;
    o += (a + c + g + i) * 0.03125;
    o += (b + d + f + h) * 0.0625;
    o += (j + k + l + m) * 0.125;
    return vec4<f32>(o, 1.0);
}

// Remontée : tente 3 x 3 de la source (deux fois plus petite que la cible), AJOUTÉE à la cible (mélange additif).
@fragment
fn fs_up(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = frag.xy * 0.5 * p.texel * 1.0;
    var o = tap(uv, -1.0, 1.0) + tap(uv, 1.0, 1.0) + tap(uv, -1.0, -1.0) + tap(uv, 1.0, -1.0);
    o += (tap(uv, 0.0, 1.0) + tap(uv, 0.0, -1.0) + tap(uv, -1.0, 0.0) + tap(uv, 1.0, 0.0)) * 2.0;
    o += tap(uv, 0.0, 0.0) * 4.0;
    return vec4<f32>(o / 16.0, 0.0);
}
