/**
 * Instanced screen-space sprites, one draw call each: the 10^4 test particles and the markers of
 * sub-pixel bodies. Instance positions are camera-relative render units (float32, written each frame by
 * `render.update`); corners are expanded in clip space so sprite size is constant in pixels. Both write the
 * logarithmic depth like the other materials so they sort correctly against planets.
 */
import {
  AdditiveBlending,
  Float32BufferAttribute,
  InstancedBufferAttribute,
  InstancedBufferGeometry,
  DynamicDrawUsage,
  NormalBlending,
  ShaderMaterial,
  Vector2,
} from "three";

const CORNERS = [-1, -1, 1, -1, 1, 1, -1, 1];
const INDICES = [0, 1, 2, 0, 2, 3];

/** Quad geometry with `count` instances; `offset` (vec3) is dynamic, `data` (vec2 or vec4) static. */
export function createSpriteGeometry(count: number, dataSize: 2 | 4): {
  geometry: InstancedBufferGeometry;
  offsets: Float32Array;
  data: Float32Array;
  offsetAttr: InstancedBufferAttribute;
  dataAttr: InstancedBufferAttribute;
} {
  const geometry = new InstancedBufferGeometry();
  geometry.setAttribute("corner", new Float32BufferAttribute(CORNERS, 2));
  geometry.setIndex(INDICES);
  const offsets = new Float32Array(3 * count);
  const data = new Float32Array(dataSize * count);
  const offsetAttr = new InstancedBufferAttribute(offsets, 3);
  offsetAttr.setUsage(DynamicDrawUsage);
  geometry.setAttribute("offset", offsetAttr);
  const dataAttr = new InstancedBufferAttribute(data, dataSize);
  geometry.setAttribute("aData", dataAttr);
  geometry.instanceCount = count;
  return { geometry, offsets, data, offsetAttr, dataAttr };
}

const COMMON_VERTEX_HEAD = /* glsl */ `
attribute vec2 corner;
attribute vec3 offset;
uniform vec2 uViewport;
varying vec2 vCorner;
varying vec3 vColor;
varying float vAlpha;
#include <common>
#include <logdepthbuf_pars_vertex>
`;

const PARTICLE_VERTEX = /* glsl */ `
${COMMON_VERTEX_HEAD}
attribute vec2 aData;   // x: 0 main belt .. 1 Kuiper, y: random 0..1
uniform float uPixelSize;
void main() {
  vec4 clip = projectionMatrix * (viewMatrix * vec4(offset, 1.0));
  float size = uPixelSize * (0.75 + 0.6 * aData.y);
  clip.xy += corner * size * 2.0 / uViewport * clip.w;
  gl_Position = clip;
  vCorner = corner;
  vColor = mix(vec3(0.78, 0.72, 0.62), vec3(0.55, 0.66, 0.85), aData.x) * (0.45 + 0.75 * aData.y);
  vAlpha = 1.0;
  #include <logdepthbuf_vertex>
}`;

const MARKER_VERTEX = /* glsl */ `
${COMMON_VERTEX_HEAD}
attribute vec4 aData;   // rgb: marker colour, a: body radius, render units
uniform float uMarkerPx;
uniform float uPxPerRad;   // viewport height / vertical fov (rad)
uniform vec2 uFadePx;      // fully visible below x, gone above y (apparent diameter, px)
void main() {
  vec4 clip = projectionMatrix * (viewMatrix * vec4(offset, 1.0));
  float dist = length(offset);
  float apparentPx = 2.0 * aData.a / max(dist, 1e-3) * uPxPerRad;
  vAlpha = 1.0 - smoothstep(uFadePx.x, uFadePx.y, apparentPx);
  clip.xy += corner * uMarkerPx * 2.0 / uViewport * clip.w;
  gl_Position = clip;
  vCorner = corner;
  vColor = aData.rgb;
  #include <logdepthbuf_vertex>
}`;

const SPRITE_FRAGMENT = /* glsl */ `
uniform float uBrightness;
varying vec2 vCorner;
varying vec3 vColor;
varying float vAlpha;
#include <common>
#include <logdepthbuf_pars_fragment>
void main() {
  #include <logdepthbuf_fragment>
  float a = smoothstep(1.0, 0.25, length(vCorner)) * vAlpha;
  if (a < 0.004) discard;
  gl_FragColor = vec4(vColor * uBrightness, a);
}`;

export function createParticleMaterial(pixelSize: number, brightness: number): ShaderMaterial {
  return new ShaderMaterial({
    name: "TestParticles",
    uniforms: {
      uViewport: { value: new Vector2(1920, 1080) },
      uPixelSize: { value: pixelSize },
      uBrightness: { value: brightness },
    },
    vertexShader: PARTICLE_VERTEX,
    fragmentShader: SPRITE_FRAGMENT,
    transparent: true,
    depthWrite: false,
    blending: AdditiveBlending,
  });
}

export function createMarkerMaterial(markerPx: number, fadeInPx: number, fadeOutPx: number): ShaderMaterial {
  return new ShaderMaterial({
    name: "BodyMarkers",
    uniforms: {
      uViewport: { value: new Vector2(1920, 1080) },
      uMarkerPx: { value: markerPx },
      uPxPerRad: { value: 1080 / ((45 * Math.PI) / 180) },
      uFadePx: { value: new Vector2(fadeInPx, fadeOutPx) },
      uBrightness: { value: 1.6 },
    },
    vertexShader: MARKER_VERTEX,
    fragmentShader: SPRITE_FRAGMENT,
    transparent: true,
    depthWrite: false,
    blending: NormalBlending,
  });
}
