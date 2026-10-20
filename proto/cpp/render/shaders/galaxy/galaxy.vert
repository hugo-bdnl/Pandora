#version 460
// Galaxie factice (F8) : 10^6 points procedurels, un quad gaussien par point (fragment partage avec
// les etoiles : stars/stars.frag). Le tampon est range par indice puis par region : les N premiers
// points forment un sous-echantillon uniforme des 1000 regions (niveau de detail, voir
// GalaxyPass::prepare), dont le flux est multiplie par 10^6 / N pour que le flux total soit conserve.
#include "stars/sprite_common.glsl"

struct Point {
    float x;  // position (m, origine = barycentre)
    float y;
    float z;
    uint bits;  // packUnorm2x16(luminosite, couleur)
};
layout(std430, set = 0, binding = 4) readonly buffer Points {
    Point points[];
};

layout(std140, set = 0, binding = 0) uniform Frame {
    mat4 view;    // rotation monde -> vue
    vec4 proj;    // P00, P11, largeur, hauteur (px)
    vec4 camera;  // xyz : position de la camera (m, origine = barycentre)
    vec4 params;  // x : poids du sous-echantillon, y : flux par unite de luminosite, z : demi-cote (px)
} frame;

// Couleur d'un point selon `color_u` : de l'orange (0) au bleu (1). Factice, non physique.
const vec3 GALAXY_WARM = vec3(1.0, 0.62, 0.30);
const vec3 GALAXY_COOL = vec3(0.45, 0.65, 1.0);

layout(location = 0) out vec2 v_offset_px;
layout(location = 1) out vec3 v_rgb;

void main() {
    const Point p = points[gl_InstanceIndex];
    const vec2 corner = vec2(float(gl_VertexIndex & 1), float(gl_VertexIndex >> 1)) * 2.0 - 1.0;
    const vec2 lum_color = unpackUnorm2x16(p.bits);
    const float flux = frame.params.y * lum_color.x * frame.params.x;
    const vec3 color = mix(GALAXY_WARM, GALAXY_COOL, lum_color.y);
    vec4 pos;
    placeSprite(mat3(frame.view) * (vec3(p.x, p.y, p.z) - frame.camera.xyz), frame.params.z, frame.proj.xy,
                frame.proj.zw, corner, pos, v_offset_px);
    v_rgb = color * (flux * SPRITE_PEAK_PER_FLUX);
    gl_Position = pos;
}
