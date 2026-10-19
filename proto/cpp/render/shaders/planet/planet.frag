#version 460
// Spheres en impostors lances de rayons : la sphere est intersectee analytiquement par pixel, ce qui
// evite la perte de precision f32 des maillages (Terre : 6.4e6 m de rayon, camera a 2 m du sol).
// Les distances sont normalisees par le rayon ; h_n = (|c| - R) / R est calcule en double cote CPU
// et ajoute separement (c_n = 1 + h_n ne serait pas representable en f32).
//
// Materiaux : 0 Terre (jour, nuit, relief, speculaire ocean), 1 Lune (albedo texture, Lommel-
// Seeliger), 2 Soleil (emission texture + assombrissement centre-bord), 3 corps a albedo uni
// (Lambert, albedo de Bond).
#define ATMOS_USE_LUTS
#define ATMOS_USE_SKY
#include "atmosphere/atmosphere_common.glsl"

struct Body {
    mat4 body_from_world;  // rotation monde -> repere du corps
    vec4 dir_h;            // xyz : direction camera -> centre (unitaire), w : h_n
    vec4 geom;             // x : R (m), y : K_n = h_n (2 + h_n), z : materiau, w : echelle de flux
    vec4 sun;              // xyz : direction corps -> Soleil, w : eclairement relatif a 1 UA
    vec4 shade;            // x : albedo (ou echelle d'albedo de la Lune, du Soleil)
    vec4 extra;            // corps en disque (rayon apparent < seuil) : x : luminance moyenne du disque
                           // si >= 0 (disque uniforme), -1 : eclairement par pixel (geom.w : gain
                           // du flux de phase) ; yz : centre (px), w : rayon (px) ; w = 0 : resolu
};

layout(std140, set = 0, binding = 0) uniform Frame {
    mat4 view;
    vec4 proj;  // P00, P11, near (m), -
    vec4 up_r;  // xyz : verticale de la Terre sous la camera, w : rayon camera (km)
    vec4 flags;  // x : 1 si la camera est dans l'atmosphere (LUT sky-view valide)
    Body bodies[16];
} frame;

layout(set = 0, binding = 6) uniform sampler2D irr_lut;
layout(set = 0, binding = 8) uniform sampler2D tex_day;
layout(set = 0, binding = 9) uniform sampler2D tex_night;
layout(set = 0, binding = 10) uniform sampler2D tex_normal;
layout(set = 0, binding = 11) uniform sampler2D tex_spec;
layout(set = 0, binding = 12) uniform sampler2D tex_moon;
layout(set = 0, binding = 13) uniform sampler2D tex_sun;

layout(push_constant) uniform Push {
    uint body;
} pc;

layout(location = 0) in vec2 v_uv;
layout(location = 0) out vec4 out_color;

// Parametres documentes (voir le rapport de G3).
// Soleil : loi quadratique d'assombrissement centre-bord a 550 nm, I(mu) / I(1) = 1 - A1 (1 - mu) -
// A2 (1 - mu)^2, A1 = 0.47, A2 = 0.23 (Cox 2000, Allen's Astrophysical Quantities, 4e ed., cite par
// https://en.wikipedia.org/wiki/Limb_darkening, consulte 2026-10-18). Moyenne sur le disque :
// 1 - A1 / 3 - A2 / 6. La luminance du disque est E / (omega_soleil * moyenne) : l'eclairement
// produit a 1 UA vaut bien SUN_ILLUMINANCE (valeur physique, pas de reglage d'affichage).
const float SUN_LIMB_A1 = 0.47;
const float SUN_LIMB_A2 = 0.23;
const float SUN_LIMB_MEAN = 1.0 - SUN_LIMB_A1 / 3.0 - SUN_LIMB_A2 / 6.0;
const float SUN_DISK_RADIANCE = SUN_ILLUMINANCE / (PI * SUN_ANGULAR_RADIUS * SUN_ANGULAR_RADIUS) / SUN_LIMB_MEAN;
// Lumieres de ville : REGLAGE D'AFFICHAGE NON PHYSIQUE (decision de l'orchestrateur : 0.2 dans les
// deux variantes), sans cela elles seraient invisibles a l'exposition fixe de la scene.
const float NIGHT_LIGHTS_RADIANCE = 0.2;
const float OCEAN_ALPHA = 0.05;            // rugosite GGX de l'ocean
const float OCEAN_F0 = 0.02;               // reflectance de l'eau a incidence normale

// La texture du Soleil est orange (rouge / luminance = 2,2) : sa luminance physique (46 000 x) depasserait
// les 65 504 de la demi-precision sur le canal rouge et ecreterait le flux. On ne garde que sa
// luminance (granulation, taches) et on la recolore en blanc legerement chaud (photosphere a 5772 K,
// sRGB lineaire approche (1,00 ; 0,96 ; 0,90), normalise en luminance). A valider par l'owner.
const vec3 SUN_TINT = vec3(1.0, 0.96, 0.90) / 0.966;
vec3 sunColor(vec3 tex) {
    return SUN_TINT * dot(tex, vec3(0.2126, 0.7152, 0.0722));
}

float ggx(float nh, float alpha) {
    const float a2 = alpha * alpha;
    const float d = nh * nh * (a2 - 1.0) + 1.0;
    return a2 / (PI * d * d);
}

void main() {
    const Body b = frame.bodies[pc.body];
    const vec2 ndc = v_uv * 2.0 - 1.0;
    const vec3 dv = normalize(vec3(ndc.x / frame.proj.x, ndc.y / frame.proj.y, -1.0));
    const vec3 d = dv * mat3(frame.view);  // transpose(mat3(view)) * dv

    const vec3 u = b.dir_h.xyz;
    const float hn = b.dir_h.w;
    const float K = b.geom.y;
    const float du = dot(d, u);
    const float bb = du + du * hn;  // c_n (d . u)
    const float disc = bb * bb - K;
    const float rpx = b.extra.w;  // > 0 : corps sub-pixel elargi a un disque de rayon rpx (px)
    bool hit = bb > 0.0 && disc >= 0.0;
    const float tn = K / (bb + sqrt(max(disc, 0.0)));
    vec3 n = normalize(d * tn - u * (1.0 + hn));
    float zView = tn * b.geom.x * (-dv.z);
    float cover = 1.0;
    vec3 nDisc = vec3(0.0, 0.0, 1.0);  // normale du disque vu de face (repere de vue)
    if (rpx > 0.0) {
        // Disque elargi : couverture analytique du pixel (rampe lineaire d'un pixel de large) pour
        // que le flux integre ne depende pas de la position sous le pixel ; normale d'une sphere
        // vue de face (corps de taille angulaire negligeable).
        const vec2 p = gl_FragCoord.xy - b.extra.yz;
        const float dist = length(p);
        cover = clamp(rpx + 0.5 - dist, 0.0, 1.0);
        hit = cover > 0.0;
        vec2 o = vec2(p.x, -p.y) / rpx;
        const float l = length(o);
        o = l > 1.0 ? o / l : o;
        const vec3 nv = vec3(o, sqrt(max(1.0 - dot(o, o), 0.0)));
        nDisc = nv;
        n = normalize(nv * mat3(frame.view));
        zView = (1.0 + hn) * b.geom.x * (-(mat3(frame.view) * u).z);
    }

    // Profondeur reverse-Z : near / profondeur de vue, bornee au plus petit flottant normal pour ne
    // jamais ecrire 0 (valeur d'effacement : un fragment a 0 serait rejete par le test GREATER).
    gl_FragDepth = hit ? clamp(frame.proj.z / max(zView, 1e-30), 1.17549435e-38, 1.0) : 0.0;

    const vec3 nb = normalize((b.body_from_world * vec4(n, 0.0)).xyz);
    const float lon = atan(nb.y, nb.x);
    const float lat = asin(clamp(nb.z, -1.0, 1.0));
    const vec2 uv = vec2(0.5 + lon / (2.0 * PI), 0.5 - lat / PI);
    // Derivees analytiques (pas de couture) pour le mip et l'anisotropie.
    const vec3 dnx = dFdx(nb);
    const vec3 dny = dFdy(nb);
    const float rxy = max(nb.x * nb.x + nb.y * nb.y, 1e-6);
    const float rz = sqrt(max(1.0 - nb.z * nb.z, 1e-6));
    const vec2 gx = vec2((nb.x * dnx.y - nb.y * dnx.x) / (2.0 * PI * rxy), -dnx.z / (PI * rz));
    const vec2 gy = vec2((nb.x * dny.y - nb.y * dny.x) / (2.0 * PI * rxy), -dny.z / (PI * rz));

    const vec3 s = normalize(b.sun.xyz);
    const float sunScale = b.sun.w * b.geom.w;  // 1/r^2 solaire x conservation du flux (corps sous-pixel)
    const float E = SUN_ILLUMINANCE;
    const float material = b.geom.z;
    const vec3 vdir = -d;
    vec3 rad = vec3(0.0);

    if (material < 0.5) {
        // --- Terre ---
        const vec3 east = vec3(-nb.y, nb.x, 0.0) / max(length(nb.xy), 1e-6);
        const vec3 north = cross(nb, east);
        const vec3 ts = textureGrad(tex_normal, uv, gx, gy).rgb * 2.0 - 1.0;
        const vec3 ndBody = normalize(east * ts.x + north * ts.y + nb * max(ts.z, 0.05));
        const vec3 nd = normalize(ndBody * mat3(b.body_from_world));  // repere du corps -> monde
        const vec3 albedo = (textureGrad(tex_day, uv, gx, gy).rgb);
        const float mu = dot(n, s);  // cosinus zenithal geometrique du Soleil
        // Penombre du disque solaire : +/- son rayon angulaire autour de l'horizon.
        const float lit = smoothstep(-SUN_ANGULAR_RADIUS, SUN_ANGULAR_RADIUS, asin(clamp(mu, -1.0, 1.0)));
        const vec3 sunT = texture(trans_lut, transmittanceUv(BOTTOM_RADIUS, max(mu, 0.0))).rgb * lit;
        const float nl = max(dot(nd, s), 0.0);
        const float irrU = (clamp(mu, IRR_MU_MIN, IRR_MU_MAX) - IRR_MU_MIN) / (IRR_MU_MAX - IRR_MU_MIN);
        const vec3 sky = texture(irr_lut, vec2(irrU, 0.5)).rgb;
        const float ambientCos = 0.5 + 0.5 * dot(nd, n);
        const vec3 diffuse = albedo / PI * E * (sunT * nl + sky * ambientCos);
        // Ocean : reflexion speculaire GGX du Soleil (la carte fournit le masque d'eau).
        const float water = textureGrad(tex_spec, uv, gx, gy).r;
        // L'eau est plane : normale geometrique (la carte de relief sert aux terres emergees).
        const vec3 nw = n;
        const vec3 hv = normalize(s + vdir);
        const float nh = max(dot(nw, hv), 0.0);
        const float nv = max(dot(nw, vdir), 1e-3);
        const float nls = max(dot(nw, s), 0.0);
        const float vh = max(dot(vdir, hv), 0.0);
        const float F = OCEAN_F0 + (1.0 - OCEAN_F0) * pow(1.0 - vh, 5.0);
        const float a2 = OCEAN_ALPHA * OCEAN_ALPHA;
        const float vis = 0.5 / (nls * sqrt(nv * nv * (1.0 - a2) + a2) + nv * sqrt(nls * nls * (1.0 - a2) + a2) + 1e-6);
        vec3 specular = water * F * ggx(nh, OCEAN_ALPHA) * vis * nls * E * sunT;
        // Reflexion du ciel sur l'eau (Fresnel, incidence de la vue) quand la LUT sky-view est valide.
        if (frame.flags.x > 0.5) {
            const float Fv = OCEAN_F0 + (1.0 - OCEAN_F0) * pow(1.0 - nv, 5.0);
            const vec3 refl = reflect(-vdir, nw);
            specular += water * Fv * skyRadiance(frame.up_r.xyz, refl, s, frame.up_r.w) * E;
        }
        // Lumieres nocturnes : cote nuit, effacees des que le Soleil se leve.
        const float dark = 1.0 - smoothstep(-0.12, 0.06, mu);
        const vec3 night = (textureGrad(tex_night, uv, gx, gy).rgb) * NIGHT_LIGHTS_RADIANCE * dark;
        rad = (diffuse + specular) * sunScale + night * b.geom.w;
    } else if (material < 1.5) {
        // --- Lune : Lommel-Seeliger normalise (egal a Lambert a incidence et vue normales) ---
        const float mu0 = max(dot(n, s), 0.0);
        const float muv = max(dot(n, vdir), 0.0);
        const vec3 albedo = (textureGrad(tex_moon, uv, gx, gy).rgb) * b.shade.x;
        rad = albedo * (E / PI) * 2.0 * mu0 / max(mu0 + muv, 1e-4) * sunScale;
    } else if (material < 2.5) {
        // --- Soleil ---
        const float mu = clamp(dot(n, vdir), 0.0, 1.0);
        const vec3 tex = sunColor(textureGrad(tex_sun, uv, gx, gy).rgb) * b.shade.x;  // moyenne = 1
        const float s1 = 1.0 - mu;
        rad = SUN_DISK_RADIANCE * tex * (1.0 - SUN_LIMB_A1 * s1 - SUN_LIMB_A2 * s1 * s1) * b.geom.w;
    } else {
        // --- corps a albedo uni (Lambert) ---
        const float mu0 = max(dot(n, s), 0.0);
        rad = vec3(b.shade.x) * mu0 * sunScale;
    }
    if (rpx > 0.0) {
        // Corps en disque : couleur moyenne (dernier niveau de mip) x eclairement. Disque uniforme
        // (extra.x >= 0 : luminance moyenne du disque a la phase courante) ou eclairement par pixel
        // avec la normale du disque vu de face (extra.x < 0) ; le gain geom.w, calcule cote CPU,
        // assure alors le flux de phase (voir PlanetPass).
        const vec3 sv = mat3(frame.view) * s;
        const float mu0 = max(dot(nDisc, sv), 0.0);
        const bool moon = material > 0.5 && material < 1.5;
        float lit = moon ? 2.0 * mu0 / max(mu0 + nDisc.z, 0.05) : mu0;  // plancher : stable au limbe
        lit = b.extra.x >= 0.0 ? b.extra.x : lit;
        if (material < 0.5) {
            rad = textureLod(tex_day, uv, 20.0).rgb * lit * sunScale;
        } else if (moon) {
            rad = textureLod(tex_moon, uv, 20.0).rgb * b.shade.x * lit * sunScale;
        } else if (material < 2.5) {
            rad = SUN_DISK_RADIANCE * SUN_LIMB_MEAN * sunColor(textureLod(tex_sun, uv, 20.0).rgb) *
                  b.shade.x * b.geom.w;
        } else {
            rad = vec3(b.shade.x) * lit * sunScale;
        }
    }
    if (!hit) {
        discard;
    }
    // Corps resolu : opaque. Corps elargi : melange additif (alpha 0), pas d'ecriture de profondeur
    // (voir PlanetPass) : deux disques elargis s'additionnent au lieu de s'occulter.
    out_color = rpx > 0.0 ? vec4(min(rad * cover, vec3(65000.0)), 0.0)
                          : vec4(min(rad, vec3(65000.0)), 1.0);
}
