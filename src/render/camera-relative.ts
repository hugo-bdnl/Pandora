/**
 * Camera-relative coordinates (ADR-0003): subtract the camera position in float64 on the CPU, only then
 * convert to float32 for the GPU. Positions near 10^12 m keep sub-metre relative precision close to the
 * camera, which a direct float32 upload (resolution ~10^5 m at 10^12 m) cannot.
 */

/** Render unit in metres: 1 scene unit = 1 km. Keeps planet-size meshes and 10^13 m distances in float32 range. */
export const RENDER_UNIT_M = 1000;

/**
 * Writes (p_i - cam) / RENDER_UNIT_M, in float32, for `count` points of a float64 array of xyz triples.
 * `camX/Y/Z` in m. Allocation free. Returns `out`.
 */
export function writeCameraRelative(
  out: Float32Array,
  outOffset: number,
  positionsM: Float64Array,
  positionsOffset: number,
  count: number,
  camX: number,
  camY: number,
  camZ: number,
): Float32Array {
  const inv = 1 / RENDER_UNIT_M;
  let o = outOffset;
  let p = positionsOffset;
  for (let i = 0; i < count; i++) {
    out[o] = (positionsM[p] - camX) * inv;
    out[o + 1] = (positionsM[p + 1] - camY) * inv;
    out[o + 2] = (positionsM[p + 2] - camZ) * inv;
    o += 3;
    p += 3;
  }
  return out;
}

/** Scalar variant: one camera-relative coordinate in render units (float64 result, caller converts). */
export function relativeUnits(positionM: number, cameraM: number): number {
  return (positionM - cameraM) / RENDER_UNIT_M;
}
