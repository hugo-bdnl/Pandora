/**
 * Saturn's rings: radial colour / alpha strip (Solar System Scope, CC BY 4.0) on a flat annulus.
 * Lit by the Sun with the same irradiance as the planets (radiance = albedo / pi x E), two-sided
 * (the face turned away from the Sun receives a dim transmitted share), and shadowed by the planet:
 * analytic ray / sphere test toward the Sun in the ring's local frame (penumbra from the Sun's angular
 * radius, 0.0047 rad at Saturn).
 */
import { DoubleSide, ShaderMaterial, Vector3, type Texture } from "three";

const VERTEX = /* glsl */ `
varying vec3 vLocal;
varying vec3 vViewPos;
#include <common>
#include <logdepthbuf_pars_vertex>
void main() {
  vLocal = position;
  vec4 mv = modelViewMatrix * vec4(position, 1.0);
  vViewPos = mv.xyz;
  gl_Position = projectionMatrix * mv;
  #include <logdepthbuf_vertex>
}`;

const FRAGMENT = /* glsl */ `
uniform sampler2D uMap;
uniform float uInner;       // km
uniform float uOuter;       // km
uniform float uPlanetR;     // km
uniform vec3 uSunDirLocal;  // unit, toward the Sun, ring-local frame (ring normal = +Y)
uniform vec3 uCameraLocal;  // camera position in the ring-local frame, km
uniform float uIrradiance;  // E at Saturn, same unit as the surface lighting
uniform float uSunAngularRadius;
varying vec3 vLocal;
varying vec3 vViewPos;
#include <common>
#include <logdepthbuf_pars_fragment>

void main() {
  #include <logdepthbuf_fragment>
  float r = length(vLocal.xz);
  float u = (r - uInner) / (uOuter - uInner);
  vec4 tex = texture2D(uMap, vec2(clamp(u, 0.0, 1.0), 0.5));
  if (tex.a < 0.003) discard;

  float sunSide = sign(uSunDirLocal.y);
  float camSide = sign(uCameraLocal.y);
  float facing = abs(uSunDirLocal.y);
  float lit = facing * (sunSide == camSide ? 1.0 : 0.25 * (1.0 - tex.a));

  // Planet shadow: closest approach of the ray (vLocal, sun) to the planet centre.
  float t = -dot(vLocal, uSunDirLocal);
  float shadow = 1.0;
  if (t > 0.0) {
    float miss = length(vLocal + uSunDirLocal * t);
    float penumbra = uSunAngularRadius * t;
    shadow = smoothstep(uPlanetR - penumbra, uPlanetR + penumbra, miss);
  }
  vec3 radiance = tex.rgb * (uIrradiance / PI) * lit * shadow;
  gl_FragColor = vec4(radiance, tex.a);
}`;

export interface RingUniforms {
  readonly sunDirLocal: Vector3;
  readonly cameraLocal: Vector3;
}

export function createRingMaterial(
  map: Texture,
  innerKm: number,
  outerKm: number,
  planetRadiusKm: number,
): { material: ShaderMaterial; uniforms: RingUniforms } {
  const sunDirLocal = new Vector3(0, 1, 0);
  const cameraLocal = new Vector3(0, 1, 0);
  const material = new ShaderMaterial({
    name: "SaturnRings",
    uniforms: {
      uMap: { value: map },
      uInner: { value: innerKm },
      uOuter: { value: outerKm },
      uPlanetR: { value: planetRadiusKm },
      uSunDirLocal: { value: sunDirLocal },
      uCameraLocal: { value: cameraLocal },
      uIrradiance: { value: 1 },
      uSunAngularRadius: { value: 0.0047 },
    },
    vertexShader: VERTEX,
    fragmentShader: FRAGMENT,
    transparent: true,
    depthWrite: false,
    side: DoubleSide,
  });
  return { material, uniforms: { sunDirLocal, cameraLocal } };
}
