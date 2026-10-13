/**
 * Simulation options (interface I1/I2, URL parameters of I4). No executable code besides constants.
 */

/** Test-particle strategy of ADR-0008. */
export type ParticleMode = "A" | "B" | "C";

/** Default IAS15 tolerance epsilon (modele-dynamique.md, Pham et al. 2024). Dimensionless. */
export const DEFAULT_EPS = 1e-9;

/**
 * Default number of frames of simulated time the Worker stays ahead of the demand (budget-performance.md; 4 since
 * arbitration A13 of spec 001, after the diagnostic of campaign 1). The frame-buffer pool follows: `minimumFramePoolSize`.
 */
export const DEFAULT_LEAD_FRAMES = 4;

/** Default frame cadence used to size `lead`, Hz. */
export const DEFAULT_FRAME_RATE_HZ = 60;

/** Options of `Simulation.create` and of the `init` message. */
export interface SimulationOptions {
  /**
   * Test-particle strategy: A = particles in the global IAS15, B = separate propagation on the dense
   * output (1 thread), C = B split over `k` Workers. Mode A is a test reference only (spec 001 2.3).
   */
  readonly mode: ParticleMode;
  /** Number of particle shards, integer >= 1. Only meaningful for mode "C"; ignored otherwise. */
  readonly k?: number;
  /** IAS15 epsilon, dimensionless, finite and > 0. Default `DEFAULT_EPS`. */
  readonly eps?: number;
  /** Enable the solar 1PN term. Default true. */
  readonly pn?: boolean;
}
