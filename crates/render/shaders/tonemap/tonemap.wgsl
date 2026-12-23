// Tonemapping final (lot R2) : image HDR (luminance x pré-exposition) -> exposition (facteur de `exposure.wgsl`, le même
// pour tous les pixels : aucun gain par classe d'objets) + bloom -> courbe de Reinhard étendue appliquée à la LUMINANCE
// (Reinhard et al. 2002, « Photographic Tone Reproduction for Digital Images », éq. 4), les canaux étant mis à l'échelle du
// même facteur : la chromaticité est conservée (canal par canal, le canal le plus fort serait plus compressé et une surface
// ocre éclairée tirerait vers le blanc) -> OETF sRGB -> couche de glyphes (marqueurs
// et points d'affichage, déjà en valeurs d'affichage) -> bruit de tramage triangulaire d'un niveau (supprime les
// bandes dans les dégradés sombres de l'atmosphère).

struct State {
    display_scale: f32,
    avg_lum: f32,
    ev100: f32,
    pad: f32,
};

struct Params {
    // Part de l'énergie de chaque niveau de bloom ajoutée à l'image (somme sur tous les niveaux).
    bloom_factor: f32,
    // Valeur d'affichage linéaire reproduite en blanc (Reinhard étendu).
    white_point: f32,
    frame: u32,
    pad: u32,
};

@group(0) @binding(0) var hdr: texture_2d<f32>;
@group(0) @binding(1) var bloom: texture_2d<f32>;
@group(0) @binding(2) var bloom_sampler: sampler;
@group(0) @binding(3) var glyphs: texture_2d<f32>;
@group(0) @binding(4) var<storage, read> state: State;
@group(0) @binding(5) var<uniform> p: Params;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let x = f32((index << 1u) & 2u);
    let y = f32(index & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

fn srgb_oetf(c: vec3<f32>) -> vec3<f32> {
    let low = c * 12.92;
    let high = 1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(high, low, c <= vec3<f32>(0.0031308));
}

const LUMA: vec3<f32> = vec3<f32>(0.2126, 0.7152, 0.0722);

// y = x (1 + x / w^2) / (1 + x) : 1 pour x = w, pente 1 près de 0.
fn reinhard_extended_scalar(x: f32, w: f32) -> f32 {
    return min(x * (1.0 + x / (w * w)) / (1.0 + x), 1.0);
}

// Courbe appliquée à la luminance, canaux mis à l'échelle du même facteur (chromaticité conservée). Si un canal sort de
// [0, 1] (couleur très saturée et claire), la couleur est ramenée vers le gris de MÊME luminance juste assez pour y
// rentrer : la luminance est conservée, la teinte aussi, seule la saturation baisse.
fn tonemap_luminance(c: vec3<f32>, w: f32) -> vec3<f32> {
    let l = dot(c, LUMA);
    if (l <= 1.0e-9) {
        return c;
    }
    let lm = reinhard_extended_scalar(l, w);
    var out = c * (lm / l);
    let m = max(out.r, max(out.g, out.b));
    if (m > 1.0) {
        let k = (1.0 - lm) / (m - lm);
        out = vec3<f32>(lm) + (out - vec3<f32>(lm)) * k;
    }
    return max(out, vec3<f32>(0.0));
}

fn hash(v: vec2<f32>) -> f32 {
    // Bruit de gradient entrelacé (Jimenez 2014).
    return fract(52.9829189 * fract(dot(v, vec2<f32>(0.06711056, 0.00583715))));
}

@fragment
fn fs_main(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(hdr));
    let texel = textureLoad(hdr, vec2<i32>(frag.xy), 0);
    let scene = texel.rgb * state.display_scale;
    let glow = textureSampleLevel(bloom, bloom_sampler, frag.xy / size, 0.0).rgb * p.bloom_factor;
    let total = max(scene + glow, vec3<f32>(0.0));
    var mapped = tonemap_luminance(total, p.white_point);
    // Étoile (alpha > 1) : sa chromaticité est gardée même saturée, au lieu de virer au blanc (la luminance cède). Sans
    // effet sur une source blanche (le Soleil non modifié).
    let peak = max(scene.r, max(scene.g, scene.b));
    if (texel.a > 1.001 && peak > 0.0) {
        let chroma = scene / peak;
        let level = reinhard_extended_scalar(dot(total, LUMA), p.white_point) / dot(chroma, LUMA);
        mapped = chroma * min(level, 1.0);
    }
    var out = srgb_oetf(mapped);
    let noise = hash(frag.xy + vec2<f32>(f32(p.frame & 63u) * 5.588238)) + hash(frag.yx + vec2<f32>(f32(p.frame & 63u) * 3.17)) - 1.0;
    out += vec3<f32>(noise / 255.0);
    // Glyphes prémultipliés par-dessus l'image tonemappée.
    let g = textureLoad(glyphs, vec2<i32>(frag.xy), 0);
    out = out * (1.0 - g.a) + g.rgb;
    return vec4<f32>(clamp(out, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
