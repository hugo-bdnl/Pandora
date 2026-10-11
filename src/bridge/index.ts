/** Public surface of `bridge`: main-thread transport of Worker state (I1, ADR-0007). */
export { SimClient, DEFAULT_CLOCKS } from "./sim-client.ts";
export type { BridgeClocks, BridgeCounters, SimClientConfig, SimClientHooks } from "./sim-client.ts";
export { createInterpolatedState, interpolateFrames, hermiteValue, hermiteDerivative } from "./interpolator.ts";
export type { InterpolatedState } from "./interpolator.ts";
export { PresentationClock } from "./presentation-clock.ts";
export { StateBuffer } from "./state-buffer.ts";
export type { BufferedFrame, FrameBracket } from "./state-buffer.ts";
export type { WorkerPort } from "./worker-port.ts";
