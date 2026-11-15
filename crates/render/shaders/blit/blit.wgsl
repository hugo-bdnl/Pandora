// Copie de secours HDR -> swapchain (tant que le tonemapping de G3 n'existe pas) : saturation + OETF sRGB.

@group(0) @binding(0) var hdr: texture_2d<f32>;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    // Triangle plein écran.
    let x = f32((index << 1u) & 2u);
    let y = f32(index & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

fn srgb_oetf(c: vec3<f32>) -> vec3<f32> {
    let low = c * 12.92;
    let high = 1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(high, low, c <= vec3<f32>(0.0031308));
}

@fragment
fn fs_main(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let color = textureLoad(hdr, vec2<i32>(frag.xy), 0).rgb;
    return vec4<f32>(srgb_oetf(clamp(color, vec3<f32>(0.0), vec3<f32>(1.0))), 1.0);
}
