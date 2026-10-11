/**
 * Minimal Worker surface used by the bridge, so tests and the fake Worker can run in memory and the
 * real `Worker` satisfies it structurally.
 */
export interface WorkerPort {
  postMessage(message: unknown, transfer?: Transferable[]): void;
  addEventListener(type: "message", listener: (event: MessageEvent) => void): void;
  addEventListener(type: "error", listener: (event: ErrorEvent) => void): void;
  terminate(): void;
}
