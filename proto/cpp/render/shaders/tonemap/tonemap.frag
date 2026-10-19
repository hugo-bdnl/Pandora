#version 460
// Tonemapping : exposition fixe, ACES (approximation de Narkowicz 2015), encodage sRGB, dither
// triangulaire de 1 LSB (la swapchain est UNORM 8 bits).
layout(set = 0, binding = 0) uniform sampler2D hdr_tex;
layout(push_constant) uniform Push {
    float exposure;
    uint frame;
} pc;

layout(location = 0) in vec2 v_uv;
layout(location = 0) out vec4 out_color;

vec3 acesNarkowicz(vec3 x) {
    const float a = 2.51;
    const float b = 0.03;
    const float c = 2.43;
    const float d = 0.59;
    const float e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), 0.0, 1.0);
}

vec3 srgbEncode(vec3 c) {
    const vec3 lo = c * 12.92;
    const vec3 hi = 1.055 * pow(c, vec3(1.0 / 2.4)) - 0.055;
    return mix(lo, hi, greaterThan(c, vec3(0.0031308)));
}

float hash(vec2 p) {
    return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453);
}

void main() {
    const vec3 hdr = texelFetch(hdr_tex, ivec2(gl_FragCoord.xy), 0).rgb;
    vec3 c = srgbEncode(acesNarkowicz(hdr * pc.exposure));
    const float n1 = hash(gl_FragCoord.xy + float(pc.frame % 61u));
    const float n2 = hash(gl_FragCoord.xy * 1.37 + 17.0 + float(pc.frame % 61u));
    c += (n1 + n2 - 1.0) / 255.0;
    out_color = vec4(c, 1.0);
}
