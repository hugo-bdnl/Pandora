// Atmosphere terrestre, methode de Hillaire 2020 ("A Scalable and Production Ready Sky and
// Atmosphere Rendering Technique", EGSR 2020 ; code de reference sebh/UnrealEngineSkyAtmosphere,
// licence MIT). Unites : km. Luminance en unites de l'eclairement solaire (E_soleil = 1) : le
// resultat est multiplie par SUN_ILLUMINANCE * sun_scale a l'utilisation.
//
// PARAMETRES, recopies depuis les sources (MIT, branche master, consultees le 2026-10-18) :
//  - sebh/UnrealEngineSkyAtmosphere, Application/SkyAtmosphereCommon.cpp, SetupEarthAtmosphere() :
//    l.17 rayon du sol 6360 km (ECART ASSUME ci-dessous), l.18 rayon du sommet 6460 km (epaisseur
//    100 km), l.19 echelle de hauteur Rayleigh 8 km, l.20 echelle Mie 1.2 km, l.35 diffusion
//    Rayleigh (0.005802, 0.013558, 0.033100) km^-1, l.40 diffusion Mie 0.003996 km^-1, l.41
//    extinction Mie 0.004440 km^-1, l.42 g de la phase de Mie 0.8, l.45-46 couche d'ozone en
//    tente {largeur 25, 0, 0, 1/15, -2/3} puis {0, 0, 0, -1/15, 8/3}, l.47 extinction ozone
//    (0.000650, 0.001881, 0.000085) km^-1. La phase de Mie est celle de Cornette-Shanks
//    (SkyAtmosphereCommon.hlsl / publication).
//  - ebruneton/precomputed_atmospheric_scattering, atmosphere/demo/demo.cc, l.235 :
//    kGroundAlbedo = 0.1 (le depot de Hillaire fixe 0.0, sac.cpp l.30 ; on suit Bruneton, decision de
//    l'orchestrateur, identique a l'autre variante).
// ECART ASSUME : le rayon du sol est le rayon moyen de la Terre de la scene (6371.0084 km,
// constantes.md) au lieu de 6360 km, pour que le sol de l'atmosphere coincide avec la sphere
// rendue ; l'epaisseur de 100 km est conservee.
//
// Convention de liaison (set 0) commune a tous les shaders d'atmosphere et au shader des planetes :
//   0 : UBO Frame            1 : trans_lut (2D)       2 : ms_lut (2D)        3 : sky_lut (2D)
//   4 : ap_scatter (3D)      5 : ap_trans (3D)        6 : irr_lut (2D)       7 : depth (2D)
#ifndef ATMOSPHERE_COMMON_GLSL
#define ATMOSPHERE_COMMON_GLSL

const float PI = 3.14159265358979;
const float BOTTOM_RADIUS = 6371.0084;  // km
const float ATMOSPHERE_THICKNESS = 100.0;
const float TOP_RADIUS = BOTTOM_RADIUS + ATMOSPHERE_THICKNESS;
const vec3 RAYLEIGH_SCATTERING = vec3(0.005802, 0.013558, 0.033100);
const float RAYLEIGH_SCALE_H = 8.0;
const float MIE_SCATTERING = 0.003996;
const float MIE_EXTINCTION = 0.004440;
const float MIE_SCALE_H = 1.2;
const float MIE_G = 0.8;
const vec3 OZONE_ABSORPTION = vec3(0.000650, 0.001881, 0.000085);
const vec3 GROUND_ALBEDO = vec3(0.1);
const float SUN_ILLUMINANCE = 3.14159265358979;  // E tel qu'un diffuseur blanc normal rende 1.0
const float SUN_ANGULAR_RADIUS = 0.004650;       // rad, 695700 km / 1 UA

const uint TRANS_W = 256;
const uint TRANS_H = 64;
const uint MS_SIZE = 32;
const uint SKY_W = 192;
const uint SKY_H = 108;
const uint AP_SIZE = 32;
const uint IRR_W = 64;
const float IRR_MU_MIN = -0.4;  // domaine de l'eclairement du sol : cos zenith solaire
const float IRR_MU_MAX = 1.0;

struct Medium {
    vec3 scattering;
    vec3 scatteringRayleigh;
    float scatteringMie;
    vec3 extinction;
};

Medium sampleMedium(float h) {
    const float densityR = exp(-h / RAYLEIGH_SCALE_H);
    const float densityM = exp(-h / MIE_SCALE_H);
    const float densityO = clamp(h < 25.0 ? h / 15.0 - 2.0 / 3.0 : -h / 15.0 + 8.0 / 3.0, 0.0, 1.0);
    Medium m;
    m.scatteringRayleigh = RAYLEIGH_SCATTERING * densityR;
    m.scatteringMie = MIE_SCATTERING * densityM;
    m.scattering = m.scatteringRayleigh + vec3(m.scatteringMie);
    m.extinction = m.scatteringRayleigh + vec3(MIE_EXTINCTION * densityM) + OZONE_ABSORPTION * densityO;
    return m;
}

float rayleighPhase(float c) {
    return 3.0 / (16.0 * PI) * (1.0 + c * c);
}

float miePhase(float c) {  // Cornette-Shanks
    const float g = MIE_G;
    const float k = 3.0 / (8.0 * PI) * (1.0 - g * g) / (2.0 + g * g);
    return k * (1.0 + c * c) / pow(1.0 + g * g - 2.0 * g * c, 1.5);
}

// Plus petit t >= 0 de l'intersection rayon / sphere centree a l'origine ; -1 si aucune.
// Forme stable (point d'approche maximal) : pas d'annulation catastrophique a grande distance.
float raySphereNearest(vec3 o, vec3 d, float radius) {
    const float tca = -dot(o, d);
    const vec3 perp = o + d * tca;
    const float disc = radius * radius - dot(perp, perp);
    if (disc < 0.0) {
        return -1.0;
    }
    const float thc = sqrt(disc);
    const float t0 = tca - thc;
    const float t1 = tca + thc;
    return t0 >= 0.0 ? t0 : (t1 >= 0.0 ? t1 : -1.0);
}

// Distance de sortie (t > 0) d'un rayon issu d'un point interieur a la sphere.
float rayExitDistance(vec3 o, vec3 d, float radius) {
    const float tca = -dot(o, d);
    const vec3 perp = o + d * tca;
    const float disc = max(radius * radius - dot(perp, perp), 0.0);
    return tca + sqrt(disc);
}

float unitToSub(float x, float res) {
    return (x * (res - 1.0) + 0.5) / res;
}
float subToUnit(float uv, float res) {
    return (uv * res - 0.5) / (res - 1.0);
}

// LUT de transmittance : parametrisation (r, mu) de Bruneton 2017.
vec2 transmittanceUv(float r, float mu) {
    const float H = sqrt(TOP_RADIUS * TOP_RADIUS - BOTTOM_RADIUS * BOTTOM_RADIUS);
    const float rho = sqrt(max(r * r - BOTTOM_RADIUS * BOTTOM_RADIUS, 0.0));
    const float disc = r * r * (mu * mu - 1.0) + TOP_RADIUS * TOP_RADIUS;
    const float d = max(-r * mu + sqrt(max(disc, 0.0)), 0.0);
    const float dMin = TOP_RADIUS - r;
    const float dMax = rho + H;
    const float xMu = (d - dMin) / (dMax - dMin);
    const float xR = rho / H;
    return vec2(unitToSub(xMu, float(TRANS_W)), unitToSub(xR, float(TRANS_H)));
}

void transmittanceParams(vec2 uv, out float r, out float mu) {
    const float xMu = subToUnit(uv.x, float(TRANS_W));
    const float xR = subToUnit(uv.y, float(TRANS_H));
    const float H = sqrt(TOP_RADIUS * TOP_RADIUS - BOTTOM_RADIUS * BOTTOM_RADIUS);
    const float rho = H * xR;
    r = sqrt(rho * rho + BOTTOM_RADIUS * BOTTOM_RADIUS);
    const float dMin = TOP_RADIUS - r;
    const float dMax = rho + H;
    const float d = dMin + xMu * (dMax - dMin);
    mu = d == 0.0 ? 1.0 : (H * H - rho * rho - d * d) / (2.0 * r * d);
    mu = clamp(mu, -1.0, 1.0);
}

// Parametrisation de la LUT de diffusion multiple : (cos zenith solaire, hauteur).
vec2 multiScatterUv(float sunCos, float r) {
    return vec2(unitToSub(clamp(sunCos * 0.5 + 0.5, 0.0, 1.0), float(MS_SIZE)),
                unitToSub(clamp((r - BOTTOM_RADIUS) / ATMOSPHERE_THICKNESS, 0.0, 1.0), float(MS_SIZE)));
}

// LUT sky-view. Parametrisation propre a cette implementation, de meme intention que la
// publication (resolution non lineaire autour de l'horizon et du Soleil) : angle zenithal a, horizon
// a_h = pi - beta ; v < 0.5 : a = a_h (1 - (1 - 2v)^2), v >= 0.5 : a = a_h + beta (2v - 1)^2 ;
// azimut relatif au Soleil phi dans [0, pi] : u = sqrt(phi / pi).
float horizonBeta(float r) {
    return acos(clamp(sqrt(max(r * r - BOTTOM_RADIUS * BOTTOM_RADIUS, 0.0)) / r, 0.0, 1.0));
}

vec2 skyViewUv(float a, float phi, float r) {
    const float beta = horizonBeta(r);
    const float ah = PI - beta;
    float v;
    if (a < ah) {
        v = 0.5 * (1.0 - sqrt(max(1.0 - a / ah, 0.0)));
    } else {
        v = 0.5 + 0.5 * sqrt(clamp((a - ah) / max(beta, 1e-6), 0.0, 1.0));
    }
    const float u = sqrt(clamp(phi / PI, 0.0, 1.0));
    return vec2(unitToSub(u, float(SKY_W)), unitToSub(v, float(SKY_H)));
}

void skyViewParams(vec2 uv, float r, out float a, out float phi) {
    const float u = clamp(subToUnit(uv.x, float(SKY_W)), 0.0, 1.0);
    const float v = clamp(subToUnit(uv.y, float(SKY_H)), 0.0, 1.0);
    const float beta = horizonBeta(r);
    const float ah = PI - beta;
    if (v < 0.5) {
        const float c = 1.0 - 2.0 * v;
        a = ah * (1.0 - c * c);
    } else {
        const float c = 2.0 * v - 1.0;
        a = ah + beta * c * c;
    }
    phi = PI * u * u;
}

#ifdef ATMOS_USE_LUTS
layout(set = 0, binding = 1) uniform sampler2D trans_lut;
layout(set = 0, binding = 2) uniform sampler2D ms_lut;

vec3 sampleTransmittance(float r, float mu) {
    return texture(trans_lut, transmittanceUv(r, mu)).rgb;
}

// Transmittance du Soleil depuis P (km, centre = origine) : 0 si la Terre l'occulte.
vec3 sunTransmittance(vec3 P, vec3 sun) {
    const float r = length(P);
    const float mu = dot(P, sun) / r;
    if (raySphereNearest(P, sun, BOTTOM_RADIUS) > 0.0) {
        return vec3(0.0);
    }
    return sampleTransmittance(r, mu);
}

// Integration de la diffusion le long d'un rayon (Hillaire 2020, sec. 5) : diffusion simple avec
// ombre de la planete + terme de diffusion multiple isotrope tire de ms_lut ; integration analytique
// par pas. `t0..t1` en km depuis P ; renvoie la luminance (E_soleil = 1) et la transmittance.
vec3 integrateSky(vec3 P, vec3 dir, vec3 sun, float t0, float t1, int steps, out vec3 throughputOut) {
    const float cosTheta = dot(dir, sun);
    const float phaseR = rayleighPhase(cosTheta);
    const float phaseM = miePhase(cosTheta);
    vec3 L = vec3(0.0);
    vec3 throughput = vec3(1.0);
    // Segments egaux de longueur dt, echantillon au milieu : la tranche [t0, t1] est integree en
    // entier (une integration par tranche de froxel reste coherente avec une marche unique).
    const float dt = (t1 - t0) / float(steps);
    for (int i = 0; i < steps; ++i) {
        const float t = t0 + dt * (float(i) + 0.5);
        const vec3 pos = P + dir * t;
        const float r = length(pos);
        const Medium m = sampleMedium(r - BOTTOM_RADIUS);
        const vec3 stepT = exp(-m.extinction * dt);
        const vec3 up = pos / r;
        const float sunCos = dot(up, sun);
        const vec3 sunT = sunTransmittance(pos, sun);
        const vec3 ms = texture(ms_lut, multiScatterUv(sunCos, r)).rgb;
        const vec3 S = sunT * (m.scatteringRayleigh * phaseR + vec3(m.scatteringMie * phaseM)) + m.scattering * ms;
        const vec3 Sint = (S - S * stepT) / max(m.extinction, vec3(1e-9));
        L += throughput * Sint;
        throughput *= stepT;
    }
    throughputOut = throughput;
    return L;
}
#endif

#ifdef ATMOS_USE_SKY
layout(set = 0, binding = 3) uniform sampler2D sky_lut;

// Luminance du ciel (E_soleil = 1) dans la direction `dir` vue d'un point de verticale `up` et de
// rayon `r` (km) ; `sun` : direction du Soleil. Valide seulement si la LUT sky-view a ete calculee
// pour cette camera (camera dans l'atmosphere).
vec3 skyRadiance(vec3 up, vec3 dir, vec3 sun, float r) {
    const float vc = clamp(dot(dir, up), -1.0, 1.0);
    const float a = acos(vc);
    const vec3 dh = dir - up * vc;
    const float sc = dot(sun, up);
    const vec3 sh = sun - up * sc;
    const float ld = length(dh);
    const float ls = length(sh);
    float phi = 0.0;
    if (ld > 1e-6 && ls > 1e-6) {
        phi = acos(clamp(dot(dh, sh) / (ld * ls), -1.0, 1.0));
    }
    return textureLod(sky_lut, skyViewUv(a, phi, r), 0.0).rgb;
}
#endif

#endif
