// Sources ponctuelles photométriques (lot R2) : étoiles du catalogue et Soleil réduit à moins de 2 px. Chaque source
// transporte un ÉCLAIREMENT (lux x pré-exposition) ; le fragment le convertit en luminance de pixel en le répartissant
// sur une gaussienne (sigma = SIGMA_PX) et en divisant par l'angle solide du pixel : la somme des luminances x angles
// solides des pixels redonne l'éclairement (conservation du flux, CA-62 b). Mélange additif, profondeur testée contre
// les planètes (source à l'infini : profondeur 0, elle ne passe que là où rien n'a été dessiné).

struct Params {
    // Repère de la direction d'instance vers le repère vue (rotation).
    rot: mat4x4<f32>,
    tan_half: vec2<f32>,
    viewport_px: vec2<f32>,
    // x : plus grand facteur d'affichage possible (exposition au plancher + compensation de l'utilisateur) ; y : valeur
    // d'affichage sous laquelle l'aile de la gaussienne est invisible.
    exposure: vec4<f32>,
};

@group(0) @binding(0) var<uniform> params: Params;

// Écart-type de la gaussienne (px). exp(-2 pi^2 sigma^2) < 1e-4 : la somme des échantillons de pixel est constante à
// 1e-4 près quel que soit le décalage sous-pixel.
const SIGMA_PX: f32 = 0.75;
// Demi-côté minimal du quadrilatère (px) : 5,3 sigma, la gaussienne y a perdu moins de 1e-6 de son flux. Une source
// faible tient dedans ; une source brillante (le Soleil ponctuel : 1e7 fois le blanc au plancher d'exposition) a une aile
// encore visible bien au-delà, d'où le rayon calculé ci-dessous.
const MIN_HALF_PX: f32 = 4.0;
const MAX_HALF_PX: f32 = 48.0;

// Demi-côté (px) du quadrilatère d'une source dont la luminance au centre est `centre` (valeur stockée) : la gaussienne
// `centre exp(-r^2 / (2 sigma^2))`, multipliée par le plus grand facteur d'exposition possible, descend sous la valeur
// d'affichage invisible avant le bord. Dépend donc du flux ET de l'exposition (plancher + compensation).
fn half_extent_px(centre: f32) -> f32 {
    let display = centre * params.exposure.x;
    let ratio = max(display / params.exposure.y, 1.0);
    let r = SIGMA_PX * sqrt(2.0 * log(ratio));
    return clamp(ceil(r) + 1.0, MIN_HALF_PX, MAX_HALF_PX);
}

struct VsIn {
    @builtin(vertex_index) vertex: u32,
    // xyz : direction unitaire (repère d'instance) ; w : éclairement x pré-exposition.
    @location(0) dir_flux: vec4<f32>,
};

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    // Position exacte de la source en pixels (origine en haut à gauche) et luminance par unité de flux (1 / sr).
    @location(0) @interpolate(flat) centre_px: vec2<f32>,
    @location(1) @interpolate(flat) flux_per_sr: f32,
};

@vertex
fn vs_main(in: VsIn) -> VsOut {
    var out: VsOut;
    let v = (params.rot * vec4<f32>(in.dir_flux.xyz, 0.0)).xyz;
    out.centre_px = vec2<f32>(0.0);
    out.flux_per_sr = 0.0;
    if (v.z > -1.0e-4) {
        out.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0); // derrière la caméra : hors du volume de clip
        return out;
    }
    let t = vec2<f32>(v.x, v.y) / (-v.z); // coordonnées tangentes
    let ndc = t / params.tan_half;
    let px = vec2<f32>((ndc.x * 0.5 + 0.5) * params.viewport_px.x, (0.5 - ndc.y * 0.5) * params.viewport_px.y);
    let snapped = floor(px) + vec2<f32>(0.5);
    // Angle solide d'un pixel de coordonnées tangentes t : (2 tx / W)(2 ty / H) / (1 + |t|^2)^(3/2).
    let pixel_tan = 2.0 * params.tan_half / params.viewport_px;
    let omega = pixel_tan.x * pixel_tan.y / pow(1.0 + dot(t, t), 1.5);
    let flux_per_sr = in.dir_flux.w / omega;
    let half_px = half_extent_px(flux_per_sr / (6.2831853 * SIGMA_PX * SIGMA_PX));
    let corner = vec2<f32>(f32(in.vertex & 1u), f32(in.vertex >> 1u)) * 2.0 - 1.0;
    let px_quad = snapped + corner * half_px;
    let ndc_quad = vec2<f32>(px_quad.x / params.viewport_px.x * 2.0 - 1.0, 1.0 - px_quad.y / params.viewport_px.y * 2.0);
    out.clip = vec4<f32>(ndc_quad, 0.0, 1.0);
    out.centre_px = px;
    out.flux_per_sr = flux_per_sr;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let d = in.clip.xy - in.centre_px;
    let w = exp(-dot(d, d) / (2.0 * SIGMA_PX * SIGMA_PX)) / (6.2831853 * SIGMA_PX * SIGMA_PX);
    let l = in.flux_per_sr * w;
    return vec4<f32>(l, l, l, 0.0);
}
