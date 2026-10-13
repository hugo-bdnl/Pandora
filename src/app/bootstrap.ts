/**
 * Prototype bootstrap (disposable, spec 001 2.3): wires Worker -> bridge -> navigation -> render and runs the
 * frame loop with PerfProbe sections. Sequence: sequences.md 1 (start) and 2 (frame loop).
 */
import { SimClient } from "../bridge/sim-client.ts";
import type { InterpolatedState } from "../bridge/interpolator.ts";
import type { SimulationOptions } from "../contracts/index.ts";
import { PerfProbe, NOOP_PROBE, PERF_SCHEMA, type FrameProbe } from "../diagnostics/perf-probe.ts";
import { installPerfGlobal, observeLongTasks } from "../diagnostics/browser-hooks.ts";
import { CameraPath } from "../navigation/camera-path.ts";
import type { Vec3 } from "../navigation/vec3.ts";
import { visualForBodyId } from "../render/body-catalog.ts";
import { ROTATION_ELEMENTS, poleDirection } from "../render/orientation.ts";
import { PandoraRenderer } from "../render/scene-renderer.ts";
import { showMessage } from "./overlay.ts";
import { parseAppParams, type AppParams } from "./url-params.ts";

/** Protocol of spec 001 section 5: 10 s warm-up excluded, then 60 s of measurement. */
/** Julian year, s (IAU). */
const SECONDS_PER_JULIAN_YEAR = 365.25 * 86_400;
const WARMUP_S = 10;
const MEASURE_S = 60;

function createWorker(sim: AppParams["sim"]): Worker {
  if (sim === "fake") return new Worker(new URL("../bridge/fake/fake-worker-entry.ts", import.meta.url), { type: "module" });
  return new Worker(new URL("../sim-worker/worker.ts", import.meta.url), { type: "module", name: "pandora-sim" });
}

function sceneUrlOf(p: AppParams): string {
  return p.sim === "fake" ? `fake:${p.scene}` : `/data/perf/scene-${p.scene}.json`;
}

function simulationOptions(p: AppParams): SimulationOptions {
  return { mode: p.mode, eps: p.eps, ...(p.mode === "C" ? { k: p.k } : {}) };
}

function poleOf(bodyId: string): Vec3 | null {
  const key = visualForBodyId(bodyId)?.key;
  const el = key === undefined ? undefined : ROTATION_ELEMENTS[key];
  return el === undefined ? null : poleDirection(el);
}

export async function run(): Promise<void> {
  const parsed = parseAppParams(location.search, navigator.hardwareConcurrency || 4);
  if (!parsed.ok) {
    showMessage("Invalid URL parameters", parsed.errors);
    return;
  }
  const params = parsed.params;

  const probe: PerfProbe | null = params.perf ? new PerfProbe({ warmupS: WARMUP_S, measureS: MEASURE_S }) : null;
  const frameProbe: FrameProbe = probe ?? NOOP_PROBE;
  if (probe !== null) {
    installPerfGlobal(probe, PERF_SCHEMA);
    observeLongTasks(probe);
  }

  const canvas = document.createElement("canvas");
  canvas.style.cssText = "display:block;width:100vw;height:100vh;";
  document.body.append(canvas);

  const worker = createWorker(params.sim);
  const client = new SimClient({
    port: worker,
    sceneUrl: sceneUrlOf(params),
    options: simulationOptions(params),
    warpSimSPerRealS: params.warpYearsPerS * SECONDS_PER_JULIAN_YEAR,
    leadFrames: params.leadFrames,
    hooks: {
      onMessageHandled: (type, handlerMs, latencyMs) => frameProbe.onMessage(type, handlerMs, latencyMs),
      onStats: (stats) => frameProbe.onWorkerStats(stats),
      onError: (e) => showMessage("Worker error", [e.message]),
    },
  });
  const ready = await client.start();

  const renderer = await PandoraRenderer.create(
    { canvas, logDepth: params.logDepth, gpuTimer: params.perf },
    ready.bodies,
    ready.particleCount,
  );
  const path = new CameraPath({ bodies: ready.bodies, poleOf });
  window.addEventListener("resize", () => renderer.resize());

  probe?.setMeta({
    app: "pandora-prototype-r0",
    url: location.href,
    params,
    userAgent: navigator.userAgent,
    hardwareConcurrency: navigator.hardwareConcurrency,
    crossOriginIsolated: self.crossOriginIsolated,
    screen: { width: screen.width, height: screen.height },
    viewport: { width: innerWidth, height: innerHeight },
    renderer: renderer.info(),
    bodies: ready.bodies.length,
    particles: ready.particleCount,
    startedAtIso: new Date().toISOString(),
    worker: params.sim === "fake" ? "fake (Keplerian stand-in, lot L2)" : "sim-worker (IAS15, lot L3)",
  });
  probe?.setCounters(() => ({
    ...client.counters,
    drawCalls: renderer.sceneStats.drawCalls,
    triangles: renderer.sceneStats.triangles,
    programs: renderer.sceneStats.programs,
  }));

  let startTs = Number.NaN;
  let rendered = 0;
  const positionOf = (state: InterpolatedState) => (i: number): Vec3 => [
    state.bodyPositionM[3 * i],
    state.bodyPositionM[3 * i + 1],
    state.bodyPositionM[3 * i + 2],
  ];

  const onGpu = (frame: number, totalMs: number, sections: Float64Array) => frameProbe.onGpuResult(frame, totalMs, sections);

  const tick = (ts: number): void => {
    const frame = frameProbe.beginFrame(ts);
    let t = frameProbe.now();
    const state = client.update(ts);
    frameProbe.endSection("bridge", t);
    let pathTimeS = Number.NaN;
    if (state !== null) {
      if (Number.isNaN(startTs)) startTs = ts;
      const elapsedS = (ts - startTs) / 1000;
      pathTimeS = params.perf ? Math.max(0, elapsedS - WARMUP_S) : elapsedS % path.durationS(params.path);
      t = frameProbe.now();
      const pose = path.poseAt(params.path, pathTimeS, positionOf(state));
      frameProbe.endSection("navigation", t);
      t = frameProbe.now();
      renderer.update(state, pose);
      frameProbe.endSection("renderUpdate", t);
      t = frameProbe.now();
      renderer.render(frame);
      frameProbe.endSection("renderRender", t);
      rendered++;
      if (rendered === 3) document.body.dataset.pandora = "ready";
    }
    renderer.pollGpu(onGpu);
    frameProbe.endFrame(state?.tTdbS ?? Number.NaN, client.counters.clockClamps, pathTimeS, client.counters.clockGapLosses, client.counters.clockClampEvents);
    requestAnimationFrame(tick);
  };
  requestAnimationFrame(tick);
}
