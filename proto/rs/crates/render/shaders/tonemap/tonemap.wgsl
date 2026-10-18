// Tonemapping : HDR RGBA16F (luminance de la scène, exposition fixe) vers la swapchain Bgra8Unorm (non sRGB).
// ACES, approximation de Narkowicz 2015 (https://knarkowicz.wordpress.com/2016/01/06/aces-filmic-tone-mapping-curve/),
// puis OETF sRGB (IEC 61966-2-1) appliquée à la main, et tramage triangulaire de +-1 LSB (Jimenez 2014, bruit de
// gradient entrelacé) pour supprimer les bandes des dégradés de ciel dans le format 8 bits.

struct Params {
    exposure: f32,
    pad0: f32,
    pad1: f32,
    pad2: f32,
};

@group(0) @binding(0) var hdr: texture_2d<f32>;
@group(0) @binding(1) var<uniform> params: Params;

@vertex
fn vs_main(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u));
    return vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
}

fn aces_narkowicz(x: vec3<f32>) -> vec3<f32> {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp((x * (a * x + vec3<f32>(b))) / (x * (c * x + vec3<f32>(d)) + vec3<f32>(e)), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn srgb_oetf(linear: vec3<f32>) -> vec3<f32> {
    let low = linear * 12.92;
    let high = 1.055 * pow(linear, vec3<f32>(1.0 / 2.4)) - vec3<f32>(0.055);
    return select(high, low, linear <= vec3<f32>(0.0031308));
}

fn interleaved_gradient_noise(p: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(p, vec2<f32>(0.06711056, 0.00583715))));
}

@fragment
fn fs_main(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let hdr_rgb = max(textureLoad(hdr, vec2<i32>(frag.xy), 0).rgb, vec3<f32>(0.0));
    let mapped = aces_narkowicz(hdr_rgb * params.exposure);
    let encoded = srgb_oetf(mapped);
    let n0 = interleaved_gradient_noise(frag.xy);
    let n1 = interleaved_gradient_noise(frag.xy + vec2<f32>(5.588238, 5.588238));
    let dither = (n0 + n1 - 1.0) / 255.0;
    return vec4<f32>(clamp(encoded + vec3<f32>(dither), vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
