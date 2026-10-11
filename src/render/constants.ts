/** Rendering constants of the prototype. Units: render units are km (see camera-relative.ts). */

/** Vertical field of view is shared with navigation (CAMERA_VFOV_DEG). */

/** Far plane, render units (km): 10^11 km = 670 au, covers the Kuiper belt and the star sphere. */
export const CAMERA_FAR_UNITS = 1e11;
/** Near plane with the logarithmic depth buffer, km (10 m). */
export const CAMERA_NEAR_LOG_UNITS = 0.01;
/** Near plane without it (`logdepth=0`, M2 comparison only): 24-bit depth cannot span 10^13 : 10^-2. */
export const CAMERA_NEAR_LINEAR_UNITS = 1000;

/** Radius of the star sphere, km. Camera is at the origin, depth test is off for it. */
export const STAR_SPHERE_RADIUS_UNITS = 5e10;

/** 1 au in km (IAU 2012 B2). */
export const AU_KM = 149_597_870.7;

/**
 * Surface radiance factor of a white Lambert surface at 1 au, before exposure. A point light of
 * intensity I at distance d gives irradiance I / d^2 and radiance albedo / pi x irradiance, so
 * I = pi x k x au^2 (render units^2). Values > 1 keep HDR headroom; tone mapping compresses.
 */
export const SUN_RADIANCE_AT_1AU = 3;
export const SUN_LIGHT_INTENSITY = Math.PI * SUN_RADIANCE_AT_1AU * AU_KM * AU_KM;

/** Emitted radiance of the solar surface in HDR units (drives bloom). */
export const SUN_SURFACE_RADIANCE = 12;

/** MSAA samples of the HDR target. */
export const MSAA_SAMPLES = 4;

/** Bloom: only HDR values above the threshold glow (Sun, specular glints, thick atmosphere limb). */
export const BLOOM_STRENGTH = 0.45;
export const BLOOM_RADIUS = 0.6;
export const BLOOM_THRESHOLD = 1.0;

export const TONE_MAPPING_EXPOSURE = 1.0;

/** Particle sprite size, px. */
export const PARTICLE_PIXEL_SIZE = 2.8;
/** Body markers: fully visible below MARKER_FADE_IN_PX of apparent diameter, gone above MARKER_FADE_OUT_PX. */
export const MARKER_FADE_IN_PX = 2;
export const MARKER_FADE_OUT_PX = 7;
export const MARKER_SIZE_PX = 7;

/** Cap of the distance-based exposure factor: beyond it the Sun glare would swamp the frame. */
export const MAX_EXPOSURE_FACTOR = 20;
