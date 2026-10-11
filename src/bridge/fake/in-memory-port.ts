/**
 * In-memory WorkerPort wiring a FakeSimCore to a SimClient without a real Worker (tests). Messages are
 * delivered synchronously; buffers are passed by reference (transfer is
 * emulated by the protocol: the sender never touches a buffer after posting it).
 */
import type { WorkerPort } from "../worker-port.ts";
import { FakeSimCore, type FakeSimClocks } from "./fake-sim-core.ts";

export function createInMemoryFakeWorker(clocks: FakeSimClocks): { port: WorkerPort; core: FakeSimCore } {
  const messageListeners: ((e: MessageEvent) => void)[] = [];
  const core = new FakeSimCore(
    (message) => {
      for (const l of messageListeners) l({ data: message } as MessageEvent);
    },
    clocks,
  );
  const port: WorkerPort = {
    postMessage: (message) => core.handle(message),
    addEventListener: (type: string, listener: unknown) => {
      if (type === "message") messageListeners.push(listener as (e: MessageEvent) => void);
    },
    terminate: () => {
      messageListeners.length = 0;
    },
  };
  return { port, core };
}
