/**
 * Packs separate position/velocity arrays (integrator layout, massive bodies first) into the
 * StateFrame binary layout of `contracts/state-frame.ts`. Allocation-free: writes into `out`
 * (hot-loop mutation, rule 5). Used by `Simulation.frameInto`.
 */
import { FLOATS_PER_MASSIVE_BODY, stateFrameFloatCount } from "../../contracts/index.ts";

/**
 * @param positionM    m, length >= 3 x (massiveCount + particleCount), massive first
 * @param velocityMPerS m/s, same layout (particle velocities are not packed)
 * @param out          destination, length >= stateFrameFloatCount(massiveCount, particleCount)
 * @throws RangeError  if an array is too short
 */
export function packStateFrame(
  positionM: Float64Array,
  velocityMPerS: Float64Array,
  massiveCount: number,
  particleCount: number,
  out: Float64Array,
): void {
  const m = 3 * massiveCount;
  const total = m + 3 * particleCount;
  if (positionM.length < total || velocityMPerS.length < m) throw new RangeError("source arrays too short");
  if (out.length < stateFrameFloatCount(massiveCount, particleCount)) throw new RangeError("out array too short");
  for (let i = 0; i < massiveCount; i++) {
    const s = 3 * i;
    const d = FLOATS_PER_MASSIVE_BODY * i;
    out[d] = positionM[s]!;
    out[d + 1] = positionM[s + 1]!;
    out[d + 2] = positionM[s + 2]!;
    out[d + 3] = velocityMPerS[s]!;
    out[d + 4] = velocityMPerS[s + 1]!;
    out[d + 5] = velocityMPerS[s + 2]!;
  }
  const base = FLOATS_PER_MASSIVE_BODY * massiveCount;
  for (let q = 0; q < 3 * particleCount; q++) out[base + q] = positionM[m + q]!;
}
