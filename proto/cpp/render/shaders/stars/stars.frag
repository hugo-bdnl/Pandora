#version 460
// Profil gaussien d'un sprite (etoiles et galaxie). L'entree `v_offset_px` est interpolee : au centre
// d'un pixel elle vaut la distance exacte (px) au centre du sprite.
#include "stars/sprite_common.glsl"

layout(location = 0) in vec2 v_offset_px;
layout(location = 1) in vec3 v_rgb;  // couleur x luminance de pic
layout(location = 0) out vec4 out_color;

void main() {
    const float g = exp(-dot(v_offset_px, v_offset_px) * (0.5 / (SPRITE_SIGMA_PX * SPRITE_SIGMA_PX)));
    out_color = vec4(v_rgb * g, 0.0);  // alpha 0 : le melange additif laisse l'alpha de l'image
}
