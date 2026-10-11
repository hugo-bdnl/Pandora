/**
 * Solar surface: self-luminous HDR sphere with limb darkening I(mu) / I(1) = 1 - a (1 - mu) - b (1 - mu)^2,
 * mu = cos(angle between normal and view). Per-channel coefficients make the limb redder, as observed.
 * The coefficients are a visual approximation of the solar continuum (limb at ~30 % of the centre in
 * green); R1 should take tabulated per-wavelength coefficients (Claret 2000 / Neckel & Labs 1994).
 */
import { ShaderMaterial, type Texture } from "three";
import { SUN_SURFACE_RADIANCE } from "../constants.ts";

const VERTEX = /* glsl */ `
varying vec2 vUv;
varying vec3 vNormalView;
varying vec3 vViewDir;
#include <common>
#include <logdepthbuf_pars_vertex>
void main() {
  vUv = uv;
  vec4 mv = modelViewMatrix * vec4(position, 1.0);
  vNormalView = normalize(normalMatrix * normal);
  vViewDir = -mv.xyz;
  gl_Position = projectionMatrix * mv;
  #include <logdepthbuf_vertex>
}`;

const FRAGMENT = /* glsl */ `
uniform sampler2D map;
uniform float radiance;
varying vec2 vUv;
varying vec3 vNormalView;
varying vec3 vViewDir;
#include <common>
#include <logdepthbuf_pars_fragment>
void main() {
  #include <logdepthbuf_fragment>
  float mu = clamp(dot(normalize(vNormalView), normalize(vViewDir)), 0.0, 1.0);
  float x = 1.0 - mu;
  vec3 limb = max(vec3(0.0), 1.0 - vec3(0.35, 0.50, 0.65) * x - 0.15 * x * x);
  vec3 albedo = texture2D(map, vUv).rgb;
  // Normalise the texture so its mean is about 1: the texture carries granulation contrast only.
  gl_FragColor = vec4(albedo * 1.35 * limb * radiance, 1.0);
}`;

export function createSunMaterial(map: Texture): ShaderMaterial {
  return new ShaderMaterial({
    name: "SunSurface",
    uniforms: { map: { value: map }, radiance: { value: SUN_SURFACE_RADIANCE } },
    vertexShader: VERTEX,
    fragmentShader: FRAGMENT,
  });
}
