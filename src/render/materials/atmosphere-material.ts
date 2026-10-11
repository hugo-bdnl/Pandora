/**
 * Earth atmosphere: single scattering by ray marching, Rayleigh (wavelength dependent, scale height
 * 8 km) and Mie (Henyey-Greenstein, g = 0.76, scale height 1.2 km), analytic ray / sphere intersections
 * with the atmosphere shell and the planet (ground occlusion, planet shadow on the light path).
 *
 * Constants (Nishita et al. 1993 as used by Scratchapixel "Simulating the Colors of the Sky"): sea level
 * Rayleigh coefficients (5.5, 13.0, 22.4) 1e-6 /m, Mie 21e-6 /m (extinction = 1.1 x scattering).
 * Cost: 16 view samples x 6 light samples per fragment; the shell is drawn only over the planet disc and
 * its rim. The camera must be outside the shell (the prototype path never enters it).
 *
 * Output is premultiplied: rgb = in-scattered radiance, a = 1 - view transmittance (green).
 */
import { CustomBlending, FrontSide, OneFactor, OneMinusSrcAlphaFactor, ShaderMaterial, Vector3 } from "three";

const VERTEX = /* glsl */ `
varying vec3 vWorld;
#include <common>
#include <logdepthbuf_pars_vertex>
void main() {
  vec4 w = modelMatrix * vec4(position, 1.0);
  vWorld = w.xyz;
  gl_Position = projectionMatrix * viewMatrix * w;
  #include <logdepthbuf_vertex>
}`;

const FRAGMENT = /* glsl */ `
precision highp float;
uniform vec3 uCenter;       // planet centre relative to the camera, km
uniform float uPlanetR;     // km
uniform float uAtmR;        // km
uniform vec3 uSunDir;       // unit vector toward the Sun
uniform float uSunIntensity;
uniform vec3 uBetaR;        // Rayleigh scattering at sea level, 1/km
uniform float uBetaM;       // Mie scattering at sea level, 1/km
uniform float uHr;          // km
uniform float uHm;          // km
uniform float uG;
varying vec3 vWorld;
#include <common>
#include <logdepthbuf_pars_fragment>

#define NV 16
#define NL 6

vec2 raySphere(vec3 ro, vec3 rd, float r) {
  float b = dot(ro, rd);
  float c = dot(ro, ro) - r * r;
  float d = b * b - c;
  if (d < 0.0) return vec2(1e30, -1e30);
  float s = sqrt(d);
  return vec2(-b - s, -b + s);
}

void main() {
  #include <logdepthbuf_fragment>
  vec3 rd = normalize(vWorld);
  vec3 ro = -uCenter;
  vec2 ta = raySphere(ro, rd, uAtmR);
  if (ta.y < 0.0) discard;
  vec2 tp = raySphere(ro, rd, uPlanetR);
  float t0 = max(ta.x, 0.0);
  float t1 = ta.y;
  if (tp.y > 0.0 && tp.x > 0.0) t1 = min(t1, tp.x);
  if (t1 <= t0) discard;

  // View samples are concentrated around the closest approach to the planet centre (where the air is
  // densest): uniform steps would be much longer than the 8 km scale height along a limb chord.
  float tc = clamp(-dot(ro, rd), t0, t1);
  float len1 = tc - t0;
  float len2 = t1 - tc;
  float n1f = floor(float(NV) * len1 / max(len1 + len2, 1e-3) + 0.5);
  if (len1 > 0.0) n1f = max(n1f, 1.0);
  if (len2 > 0.0) n1f = min(n1f, float(NV) - 1.0);
  int n1 = int(clamp(n1f, 0.0, float(NV)));

  float mu = dot(rd, uSunDir);
  float phaseR = 3.0 / (16.0 * PI) * (1.0 + mu * mu);
  float g2 = uG * uG;
  float phaseM = 3.0 / (8.0 * PI) * ((1.0 - g2) * (1.0 + mu * mu)) / ((2.0 + g2) * pow(1.0 + g2 - 2.0 * uG * mu, 1.5));
  vec3 betaMExt = vec3(1.1 * uBetaM);

  vec3 sumR = vec3(0.0);
  vec3 sumM = vec3(0.0);
  float odR = 0.0;
  float odM = 0.0;
  for (int i = 0; i < NV; i++) {
    bool first = i < n1;
    float cnt = float(first ? n1 : NV - n1);
    float idx = float(first ? i : i - n1);
    float x0 = idx / cnt;
    float x1 = (idx + 1.0) / cnt;
    float sa;
    float sb;
    if (first) {
      sa = t0 + len1 * (1.0 - (1.0 - x0) * (1.0 - x0));
      sb = t0 + len1 * (1.0 - (1.0 - x1) * (1.0 - x1));
    } else {
      sa = tc + len2 * x0 * x0;
      sb = tc + len2 * x1 * x1;
    }
    float ds = sb - sa;
    vec3 p = ro + rd * (0.5 * (sa + sb));
    float h = max(length(p) - uPlanetR, 0.0);
    float hr = exp(-h / uHr) * ds;
    float hm = exp(-h / uHm) * ds;
    odR += hr;
    odM += hm;
    vec2 tg = raySphere(p, uSunDir, uPlanetR);
    if (tg.y > 0.0 && tg.x > 0.0) continue;       // sample is in the planet's shadow
    float dl = raySphere(p, uSunDir, uAtmR).y / float(NL);
    float lodR = 0.0;
    float lodM = 0.0;
    for (int j = 0; j < NL; j++) {
      vec3 q = p + uSunDir * ((float(j) + 0.5) * dl);
      float hq = max(length(q) - uPlanetR, 0.0);
      lodR += exp(-hq / uHr) * dl;
      lodM += exp(-hq / uHm) * dl;
    }
    vec3 att = exp(-(uBetaR * (odR + lodR) + betaMExt * (odM + lodM)));
    sumR += att * hr;
    sumM += att * hm;
  }
  vec3 color = uSunIntensity * (sumR * uBetaR * phaseR + sumM * uBetaM * phaseM);
  float transmittance = exp(-(uBetaR.g * odR + betaMExt.g * odM));
  gl_FragColor = vec4(color, 1.0 - transmittance);
}`;

/** Atmosphere top above the surface, km (the density is e^-10 of sea level at 80 km for H = 8 km). */
export const EARTH_ATMOSPHERE_HEIGHT_KM = 80;

export function createAtmosphereMaterial(sunIntensity: number): ShaderMaterial {
  return new ShaderMaterial({
    name: "Atmosphere",
    uniforms: {
      uCenter: { value: new Vector3() },
      uPlanetR: { value: 6371 },
      uAtmR: { value: 6371 + EARTH_ATMOSPHERE_HEIGHT_KM },
      uSunDir: { value: new Vector3(1, 0, 0) },
      uSunIntensity: { value: sunIntensity },
      uBetaR: { value: new Vector3(5.5e-3, 13.0e-3, 22.4e-3) },
      uBetaM: { value: 21e-3 },
      uHr: { value: 8 },
      uHm: { value: 1.2 },
      uG: { value: 0.76 },
    },
    vertexShader: VERTEX,
    fragmentShader: FRAGMENT,
    transparent: true,
    depthWrite: false,
    side: FrontSide,
    blending: CustomBlending,
    blendSrc: OneFactor,
    blendDst: OneMinusSrcAlphaFactor,
    blendSrcAlpha: OneFactor,
    blendDstAlpha: OneMinusSrcAlphaFactor,
  });
}
