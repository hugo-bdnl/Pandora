/**
 * Minimal browser-level Chrome DevTools Protocol client over the native WebSocket of Node (>= 22). Needed because
 * Playwright's CDPSession cannot address worker targets (CA-42 Worker heaps) nor ask `SystemInfo.getProcessInfo`
 * (GPU process pid for the VRAM counter). Chrome must be started with `--remote-debugging-port=<port>`; the
 * endpoint is local (127.0.0.1) and only used for read-only queries.
 */
interface Pending {
  resolve(value: unknown): void;
  reject(reason: Error): void;
}

export class BrowserCdp {
  private ws: WebSocket | null = null;
  private nextId = 1;
  private readonly pending = new Map<number, Pending>();

  private readonly port: number;

  constructor(port: number) {
    this.port = port;
  }

  async connect(timeoutMs = 10_000): Promise<void> {
    const deadline = Date.now() + timeoutMs;
    let url: string | undefined;
    while (url === undefined) {
      try {
        const res = await fetch(`http://127.0.0.1:${this.port}/json/version`);
        url = ((await res.json()) as { webSocketDebuggerUrl?: string }).webSocketDebuggerUrl;
      } catch {
        if (Date.now() > deadline) throw new Error(`no DevTools endpoint on port ${this.port}`);
        await new Promise((r) => setTimeout(r, 200));
      }
    }
    await new Promise<void>((resolve, reject) => {
      const ws = new WebSocket(url);
      this.ws = ws;
      ws.onopen = () => resolve();
      ws.onerror = () => reject(new Error("DevTools WebSocket error"));
      ws.onmessage = (ev) => {
        const msg = JSON.parse(String(ev.data)) as { id?: number; result?: unknown; error?: { message: string } };
        if (msg.id === undefined) return;
        const p = this.pending.get(msg.id);
        if (p === undefined) return;
        this.pending.delete(msg.id);
        if (msg.error !== undefined) p.reject(new Error(msg.error.message));
        else p.resolve(msg.result);
      };
    });
  }

  send<T = unknown>(method: string, params: Record<string, unknown> = {}, sessionId?: string): Promise<T> {
    const ws = this.ws;
    if (ws === null) return Promise.reject(new Error("not connected"));
    const id = this.nextId++;
    return new Promise<T>((resolve, reject) => {
      this.pending.set(id, { resolve: resolve as (v: unknown) => void, reject });
      ws.send(JSON.stringify({ id, method, params, ...(sessionId !== undefined ? { sessionId } : {}) }));
    });
  }

  close(): void {
    this.ws?.close();
    this.ws = null;
  }

  /** Process id of Chrome's GPU process (`SystemInfo.getProcessInfo`), or null if not listed (yet). */
  async gpuProcessPid(): Promise<number | null> {
    const r = await this.send<{ processInfo: { type: string; id: number }[] }>("SystemInfo.getProcessInfo");
    return r.processInfo.find((p) => p.type === "GPU")?.id ?? null;
  }

  /** Hardware acceleration status as seen by Chrome (SystemInfo.getInfo): feature statuses and GPU devices. */
  async gpuInfo(): Promise<{ featureStatus: unknown; devices: unknown }> {
    const r = await this.send<{ gpu: { devices: unknown; featureStatus: unknown } }>("SystemInfo.getInfo");
    return { featureStatus: r.gpu.featureStatus, devices: r.gpu.devices };
  }

  /** JS heap of every dedicated worker target (`Runtime.getHeapUsage`), with its script URL. */
  async workerHeaps(): Promise<{ url: string; usedBytes: number; totalBytes: number }[]> {
    const { targetInfos } = await this.send<{ targetInfos: { targetId: string; type: string; url: string }[] }>("Target.getTargets");
    const out: { url: string; usedBytes: number; totalBytes: number }[] = [];
    for (const t of targetInfos.filter((x) => x.type === "worker")) {
      try {
        const { sessionId } = await this.send<{ sessionId: string }>("Target.attachToTarget", { targetId: t.targetId, flatten: true });
        const heap = await this.send<{ usedSize: number; totalSize: number }>("Runtime.getHeapUsage", {}, sessionId);
        out.push({ url: t.url, usedBytes: heap.usedSize, totalBytes: heap.totalSize });
        await this.send("Target.detachFromTarget", { sessionId });
      } catch {
        // Worker gone or Runtime domain unavailable on this target: skipped, reported by absence.
      }
    }
    return out;
  }
}
