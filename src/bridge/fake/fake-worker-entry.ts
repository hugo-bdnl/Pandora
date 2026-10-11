/** Entry of the FAKE simulation Worker (module Worker). Replaced by `sim-worker` at L3. */
import type { FromWorkerMessage } from "../../contracts/index.ts";
import { FakeSimCore } from "./fake-sim-core.ts";

const scope = self as unknown as DedicatedWorkerGlobalScope;

const core = new FakeSimCore(
  (message: FromWorkerMessage, transfer: Transferable[]) => scope.postMessage(message, transfer),
  { nowMs: () => performance.now(), wallMs: () => performance.timeOrigin + performance.now() },
);

scope.addEventListener("message", (event: MessageEvent) => core.handle(event.data));
setInterval(() => core.emitStats(), 1000);
