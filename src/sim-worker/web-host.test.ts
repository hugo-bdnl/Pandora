import { describe, expect, it } from "vitest";
import { createWebWorkerHost } from "./web-host.ts";

describe("createWebWorkerHost: yieldToEventLoop", () => {
  it("resolves every concurrent call (the production loop and the loopback shard of mode B yield at the same time)", async () => {
    const host = createWebWorkerHost({ postMessage: () => undefined });
    const order: number[] = [];
    const a = host.yieldToEventLoop().then(() => order.push(1));
    const b = host.yieldToEventLoop().then(() => order.push(2));
    const c = host.yieldToEventLoop().then(() => order.push(3));
    await Promise.race([Promise.all([a, b, c]), new Promise((_, reject) => setTimeout(() => reject(new Error("a yield never resolved")), 2000))]);
    expect(order).toEqual([1, 2, 3]);
  });
});
