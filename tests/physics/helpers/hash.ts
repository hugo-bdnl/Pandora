/** Bit-exact hashing of simulation states (CA-15, CA-22): SHA-256 over the raw bytes of the Float64Arrays. */
import { createHash } from "node:crypto";
import type { SimulationFrame } from "../../../src/sim-core/simulation/simulation.ts";

function feed(h: ReturnType<typeof createHash>, a: Float64Array): void {
  h.update(new Uint8Array(a.buffer, a.byteOffset, a.byteLength));
}

/** Hash of t, massive positions and velocities, particle positions and velocities. */
export function hashFrame(frame: SimulationFrame): string {
  const h = createHash("sha256");
  feed(h, new Float64Array([frame.tTdbS]));
  feed(h, frame.massivePositionM);
  feed(h, frame.massiveVelocityMPerS);
  feed(h, frame.particlePositionM);
  feed(h, frame.particleVelocityMPerS);
  return h.digest("hex");
}

/** Hash of the massive part only (D3: massive trajectories must not depend on the particles). */
export function hashMassive(frame: SimulationFrame): string {
  const h = createHash("sha256");
  feed(h, new Float64Array([frame.tTdbS]));
  feed(h, frame.massivePositionM);
  feed(h, frame.massiveVelocityMPerS);
  return h.digest("hex");
}
