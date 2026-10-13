/**
 * Entry of a particle-shard Worker (browser), started by the simulation Worker in mode C (ADR-0008).
 * Speaks the internal protocol of `shard-protocol.ts`; all logic is in `shard-runtime.ts`.
 */
import { ShardRuntime } from "./shard-runtime.ts";
import type { ToShardMessage } from "./shard-protocol.ts";

const scope = self as unknown as {
  postMessage(message: unknown, transfer: Transferable[]): void;
  onmessage: ((event: MessageEvent) => void) | null;
};
// MessageChannel yields without the 4 ms clamp of nested setTimeout calls; queued messages are delivered before it fires.
const yieldChannel = new MessageChannel();
const pendingYields: Array<() => void> = []; // FIFO: one resolver per posted message, concurrent callers all resume
yieldChannel.port1.onmessage = () => pendingYields.shift()?.();
function yieldToEventLoop(): Promise<void> {
  return new Promise<void>((resolve) => {
    pendingYields.push(resolve);
    yieldChannel.port2.postMessage(0);
  });
}
const runtime = new ShardRuntime(
  (message, transfer) => scope.postMessage(message, transfer ?? []),
  () => performance.now(),
  yieldToEventLoop,
);
scope.onmessage = (event: MessageEvent<ToShardMessage>) => runtime.handle(event.data);
