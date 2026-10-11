/**
 * Binary layout of a `StateFrame` (interface I1; ADR-0007 transferable ArrayBuffer).
 *
 * A frame is one `ArrayBuffer` holding contiguous native-endian float64 values, sampled at a single
 * instant `tTdbS` (carried by the `frame` message, not inside the buffer):
 *
 *   [0, 6M)        massive bodies, body i at float index 6*i:
 *                    +0..2 positionM (x, y, z), ICRF barycentric, m
 *                    +3..5 velocityMPerS (vx, vy, vz), m/s   (Hermite interpolation input)
 *   [6M, 6M + 3P)  test particles, particle k at float index 6*M + 3*k:
 *                    +0..2 positionM (x, y, z), m            (linear interpolation)
 *
 * M = massive body count, P = particle count, both fixed by `layoutVersion` (`ready`).
 * Body order = `BodyDescriptor` order in `ready`. Byte length = 8 x (6M + 3P).
 *
 * The only executable code in `contracts` is these pure arithmetic helpers, kept here so that the
 * Worker, the bridge and the tests cannot disagree on offsets.
 */

/** Float64 values per massive body in a StateFrame (position 3 + velocity 3). */
export const FLOATS_PER_MASSIVE_BODY = 6;
/** Float64 values per test particle in a StateFrame (position 3). */
export const FLOATS_PER_PARTICLE = 3;
/** Bytes per float64. */
export const BYTES_PER_FLOAT64 = 8;

/** Float64 index of the x position of massive body `bodyIndex`. Velocity x is at +3. */
export function massiveFloatOffset(bodyIndex: number): number {
  return FLOATS_PER_MASSIVE_BODY * bodyIndex;
}

/** Float64 index of the x position of particle `particleIndex`. */
export function particleFloatOffset(massiveCount: number, particleIndex: number): number {
  return FLOATS_PER_MASSIVE_BODY * massiveCount + FLOATS_PER_PARTICLE * particleIndex;
}

/** Number of float64 values of a frame. */
export function stateFrameFloatCount(massiveCount: number, particleCount: number): number {
  return FLOATS_PER_MASSIVE_BODY * massiveCount + FLOATS_PER_PARTICLE * particleCount;
}

/** Byte length of a frame buffer. */
export function stateFrameByteLength(massiveCount: number, particleCount: number): number {
  return BYTES_PER_FLOAT64 * stateFrameFloatCount(massiveCount, particleCount);
}

/**
 * Minimum number of frame buffers in the Worker pool: the two frames that bracket the presented
 * time plus `leadFrames` of advance (sequences.md 2.1 rule 6).
 */
export function minimumFramePoolSize(leadFrames: number): number {
  return leadFrames + 2;
}

/** Static description of one massive body in the frame layout. */
export interface BodyDescriptor {
  /** Stable id, same as `SceneBody.id`. */
  readonly id: string;
  readonly name: string;
  /** GM, m^3/s^2. */
  readonly gmM3PerS2: number;
  /** Collision/visual radius, m. */
  readonly radiusM: number;
}
