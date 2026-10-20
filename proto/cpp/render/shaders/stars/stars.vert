#version 460
// Etoiles du catalogue HYG : un quad par etoile, instancie, lu dans un tampon de stockage.
//  - direction : position de l'etoile (m, repere du catalogue, origine au Soleil) + position du
//    Soleil relative a la camera : parallaxe exacte, aucune direction "a l'infini" ;
//  - flux : flux de reference (magnitude vue du Soleil) x (d_Soleil / d_camera)^2 ;
//  - depuis l'atmosphere : couleur x transmittance de la LUT, flux x exp(-L_ciel / L_MASQUE) (le ciel
//    de jour masque les etoiles).
#define ATMOS_USE_LUTS
#define ATMOS_USE_SKY
#include "atmosphere/atmosphere_common.glsl"
#include "stars/sprite_common.glsl"

struct Star {
    vec4 pos;         // xyz : position (m) par rapport au Soleil
    vec4 color_flux;  // rgb : couleur lineaire de luminance 1, w : flux de reference
};
layout(std430, set = 0, binding = 4) readonly buffer Stars {
    Star stars[];
};

layout(std140, set = 0, binding = 0) uniform Frame {
    mat4 view;     // rotation monde -> vue
    vec4 proj;     // P00, P11, largeur, hauteur (px)
    vec4 sun_rel;  // xyz : position du Soleil - camera (m)
    vec4 up_r;     // xyz : verticale (Terre -> camera), w : rayon de la camera (km)
    vec4 sun;      // xyz : direction Terre -> Soleil, w : eclairement relatif a 1 UA
    vec4 flags;    // x : 1 si la camera est dans l'atmosphere (LUT sky-view valide)
} frame;

// Luminance du ciel (unites de la scene : diffuseur blanc au Soleil = 1) pour laquelle une etoile est
// divisee par e. Reglage d'affichage : un ciel de jour (~0.1 a 0.3) masque tout, le crepuscule
// civil (~1e-3) laisse les etoiles les plus brillantes, la nuit les laisse toutes.
const float SKY_MASK_LUMINANCE = 0.002;

layout(location = 0) out vec2 v_offset_px;
layout(location = 1) out vec3 v_rgb;

void main() {
    const Star s = stars[gl_InstanceIndex];
    const vec2 corner = vec2(float(gl_VertexIndex & 1), float(gl_VertexIndex >> 1)) * 2.0 - 1.0;
    const vec3 d = s.pos.xyz + frame.sun_rel.xyz;  // camera -> etoile
    const float dist = safeLength(d);
    const float ratio = safeLength(s.pos.xyz) / dist;
    float flux = s.color_flux.w * ratio * ratio;
    vec3 color = s.color_flux.rgb;
    if (frame.flags.x > 0.5) {
        const vec3 dir = d / dist;
        color *= sampleTransmittance(frame.up_r.w, dot(frame.up_r.xyz, dir));
        const vec3 sky = skyRadiance(frame.up_r.xyz, dir, frame.sun.xyz, frame.up_r.w) *
                         (SUN_ILLUMINANCE * frame.sun.w);
        flux *= exp(-dot(sky, vec3(0.2126, 0.7152, 0.0722)) / SKY_MASK_LUMINANCE);
    }
    vec4 pos;
    placeSprite(mat3(frame.view) * d, spriteRadiusPx(flux), frame.proj.xy, frame.proj.zw, corner, pos,
                v_offset_px);
    v_rgb = color * (flux * SPRITE_PEAK_PER_FLUX);
    gl_Position = pos;
}
