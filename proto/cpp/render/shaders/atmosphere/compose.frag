#version 460
// Composition de l'atmosphere sur l'image HDR : sortie a double source, dst' = L + T * dst.
//  - camera dans l'atmosphere : ciel par la LUT sky-view, objets proches par les froxels de
//    perspective aerienne, objets lointains (Lune, Soleil, autres corps) par la transmittance de la
//    LUT et la luminance sky-view ;
//  - camera dans l'espace : integration par rayon et par pixel.
#define ATMOS_USE_LUTS
#define ATMOS_USE_SKY
#include "atmosphere/atmosphere_common.glsl"
#include "atmosphere/atmosphere_frame.glsl"

layout(set = 0, binding = 4) uniform sampler3D ap_scatter;
layout(set = 0, binding = 5) uniform sampler3D ap_trans;
layout(set = 0, binding = 7) uniform sampler2D depth_tex;

layout(location = 0) in vec2 v_uv;
layout(location = 0, index = 0) out vec4 out_add;
layout(location = 0, index = 1) out vec4 out_mul;

void main() {
    const vec2 ndc = v_uv * 2.0 - 1.0;
    vec3 dv;
    const vec3 dir = pixelRay(ndc, dv);
    const vec3 up = frame.up_r.xyz;
    const float r = frame.up_r.w;
    const vec3 sun = frame.sun.xyz;
    const float E = SUN_ILLUMINANCE * frame.sun.w;
    const float depth = texelFetch(depth_tex, ivec2(gl_FragCoord.xy), 0).r;
    const bool hasGeometry = depth > 0.0;
    // distance (km) le long du rayon jusqu'a la geometrie
    const float distKm = hasGeometry ? (frame.proj.z / depth) / (-dv.z) * 0.001 : 1.0e30;

    vec3 L = vec3(0.0);
    vec3 T = vec3(1.0);
    if (frame.info.z < 0.5) {
        const float dmax = frame.proj.w;
        if (!hasGeometry) {
            L = skyRadiance(up, dir, sun, r);
        } else if (distKm <= dmax) {
            const vec2 suv = gl_FragCoord.xy / frame.info.xy;
            // Les tranches d'une colonne s'arretent au sol (aerial.comp) : la derniere, d'indice kg,
            // est a la distance du sol tg et non a d_kg. Pour une geometrie au sol, on interpole
            // donc entre la tranche kg - 1 (distance d_{kg-1}) et la tranche kg (distance tg), sans
            // quoi la perspective aerienne saute chaque fois que d_kg depasse l'altitude.
            const float tg = raySphereNearest(up * r, dir, BOTTOM_RADIUS);
            const float dEff = tg > 0.0 ? min(distKm, tg) : distKm;
            float f = sqrt(dEff / dmax) * float(AP_SIZE) - 1.0;  // indice de tranche
            float d0 = dmax / float(AP_SIZE * AP_SIZE);          // distance de la tranche 0
            if (tg > 0.0 && tg < dmax) {
                const float kg = ceil(sqrt(tg / dmax) * float(AP_SIZE)) - 1.0;
                const float dPrev = dmax * (kg * kg) / float(AP_SIZE * AP_SIZE);  // tranche kg - 1
                if (kg < 0.5) {
                    d0 = tg;
                } else if (f > kg - 1.0) {
                    f = kg - 1.0 + clamp((dEff - dPrev) / max(tg - dPrev, 1.0e-6), 0.0, 1.0);
                }
            }
            if (f < 0.0) {
                const float w = dEff / d0;
                L = texture(ap_scatter, vec3(suv, 0.5 / float(AP_SIZE))).rgb * w;
                T = mix(vec3(1.0), texture(ap_trans, vec3(suv, 0.5 / float(AP_SIZE))).rgb, w);
            } else {
                const vec3 uvw = vec3(suv, (f + 0.5) / float(AP_SIZE));
                L = texture(ap_scatter, uvw).rgb;
                T = texture(ap_trans, uvw).rgb;
            }
        } else {
            // Objet au-dela de l'horizon du sol : traverse toute l'atmosphere.
            L = skyRadiance(up, dir, sun, r);
            T = sampleTransmittance(r, dot(up, dir));
        }
    } else {
        const vec3 P = up * r;
        const float tTop = raySphereNearest(P, dir, TOP_RADIUS);
        if (tTop < 0.0) {
            out_add = vec4(0.0);
            out_mul = vec4(1.0);
            return;
        }
        // Rayon issu de l'espace : entree puis sortie de la sphere d'atmosphere.
        const float tca = -dot(P, dir);
        const vec3 perp = P + dir * tca;
        const float thc = sqrt(max(TOP_RADIUS * TOP_RADIUS - dot(perp, perp), 0.0));
        float t0 = max(tca - thc, 0.0);
        float t1 = tca + thc;
        const float tGround = raySphereNearest(P, dir, BOTTOM_RADIUS);
        if (tGround > 0.0) {
            t1 = min(t1, tGround);
        }
        t1 = min(t1, distKm);
        if (t1 > t0) {
            L = integrateSky(P, dir, sun, t0, t1, 40, T);
        }
    }
    out_add = vec4(L * E, 0.0);
    out_mul = vec4(T, 1.0);
}
