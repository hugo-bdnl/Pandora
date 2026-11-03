// Anneaux (lot R1) : disque plan analytique, dessiné dans un quadrilatère ajusté à l'empreinte écran de la sphère
// englobante des anneaux. Repère VUE, caméra à l'origine (voir planet/sphere.wgsl). Le rayon coupe le plan des anneaux
// (centre `c`, normale `axis`) ; la distance au centre donne la coordonnée radiale u de la bande de texture (u = 0 au
// bord intérieur, 1 au bord extérieur). Mélange à alpha pré-multiplié ; la profondeur du plan est testée contre celle
// des planètes (une planète masque la partie des anneaux qui est derrière elle) mais n'est pas écrite.
//
// Éclairage : face éclairée (caméra et Soleil du même côté du plan) : albédo x cosinus d'incidence ; face non éclairée :
// seule la lumière transmise subsiste, ici une fraction fixe (TRANSMITTED) du cosinus. Pas d'ombre de la planète sur les
// anneaux ni des anneaux sur la planète : ombres et éclipses relèvent d'EF-04b.

struct View {
    tan_half: vec2<f32>,
    near: f32,
    pad: f32,
    viewport_px: vec2<f32>,
    pad2: vec2<f32>,
};

@group(0) @binding(0) var<uniform> view: View;
@group(1) @binding(0) var strip: texture_2d_array<f32>;
@group(1) @binding(1) var strip_sampler: sampler;

struct VsIn {
    @builtin(vertex_index) vertex: u32,
    // xyz : centre (m, repère vue) ; w : rayon extérieur (m).
    @location(0) center_outer: vec4<f32>,
    // xyz : normale du plan (repère vue, unitaire) ; w : rayon intérieur (m).
    @location(1) axis_inner: vec4<f32>,
    // xyz : direction vers la lumière (repère vue) ; w : inutilisé.
    @location(2) light: vec4<f32>,
    // Rectangle NDC : xy = coin min, zw = coin max.
    @location(3) rect: vec4<f32>,
};

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) ndc: vec2<f32>,
    @location(1) @interpolate(flat) center_outer: vec4<f32>,
    @location(2) @interpolate(flat) axis_inner: vec4<f32>,
    @location(3) @interpolate(flat) light: vec4<f32>,
};

@vertex
fn vs_main(in: VsIn) -> VsOut {
    let corner = vec2<f32>(f32(in.vertex & 1u), f32(in.vertex >> 1u));
    let ndc = mix(in.rect.xy, in.rect.zw, corner);
    var out: VsOut;
    out.clip = vec4<f32>(ndc, 0.5, 1.0);
    out.ndc = ndc;
    out.center_outer = in.center_outer;
    out.axis_inner = in.axis_inner;
    out.light = in.light;
    return out;
}

struct FsOut {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

// Fraction de la lumière transmise vers la face non éclairée.
const TRANSMITTED: f32 = 0.15;

@fragment
fn fs_main(in: VsOut) -> FsOut {
    let ray = normalize(vec3<f32>(in.ndc * view.tan_half, -1.0));
    let c = in.center_outer.xyz;
    let outer = in.center_outer.w;
    let inner = in.axis_inner.w;
    let n = in.axis_inner.xyz;
    let denom = dot(ray, n);
    // Distance le long du rayon ; un rayon parallèle au plan (denom = 0) est rejeté plus bas.
    let safe_denom = select(denom, 1.0e-12, abs(denom) < 1.0e-12);
    let t = dot(c, n) / safe_denom;
    let hit = ray * t;
    let radial = length(hit - c);
    // Coordonnée radiale bornée avant les dérivées : flot de contrôle uniforme.
    let u = clamp((radial - inner) / (outer - inner), 0.0, 1.0);
    let sample = textureSampleGrad(strip, strip_sampler, vec2<f32>(u, 0.5), 0, vec2<f32>(dpdx(u), 0.0), vec2<f32>(dpdy(u), 0.0));
    let in_ring = abs(denom) >= 1.0e-12 && t > 0.0 && radial >= inner && radial <= outer;
    if (!in_ring) {
        discard;
    }
    // Côté de la caméra : le plan est traversé depuis le côté où (caméra - c) . n > 0, soit -c . n > 0.
    let cam_side = sign(-dot(c, n));
    let sun_cos = dot(n, in.light.xyz);
    let same_side = cam_side * sun_cos > 0.0;
    let incidence = abs(sun_cos);
    let lit = select(TRANSMITTED * incidence, incidence, same_side);
    let alpha = sample.a;
    var out: FsOut;
    out.color = vec4<f32>(sample.rgb * lit * alpha, alpha);
    out.depth = view.near / max(-hit.z, view.near);
    return out;
}
