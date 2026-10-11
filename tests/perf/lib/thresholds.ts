/**
 * Performance thresholds. Each value cites its CA (spec 001 5.4) and the line of
 * docs/architecture/budget-performance.md it comes from. Decimal units (strictest reading) are used where the
 * document says "Go" / "Mo".
 */

/** GPU margin factor RX 6700 -> GTX 1660 / RTX 3050 (budget 1.1). */
export const GPU_MARGIN_FACTOR_F = 1.65;
/** 60 fps frame time, ms (budget 2.4, CA-32). */
export const FRAME_BUDGET_MS = 1000 / 60;
/** CA-32 / P1: median frame time <= 16.67 ms. */
export const FRAME_MEDIAN_MAX_MS = FRAME_BUDGET_MS;
/** CA-32 / P1: median GPU time <= 16.67 / F = 10.1 ms (budget 6.3). */
export const GPU_MEDIAN_MAX_MS = FRAME_BUDGET_MS / GPU_MARGIN_FACTOR_F;
/** CA-34 / P1+: p99 frame time <= 25 ms (budget 2.4). */
export const FRAME_P99_MAX_MS = 25;
/** CA-33 / P2: >= 1.0 simulated year per real second (budget 2.3). */
export const SIM_YEARS_PER_S_MIN = 1.0;
/**
 * CA-33 / P2 relative float tolerance on the presented rate (orchestrator decision 2026-10-12): the presentation clock
 * advances by exactly warp x dt, so the presented rate is warp up to float noise, never above.
 */
export const P2_RELATIVE_TOLERANCE = 1e-9;
/** CA-23 / CA-24: Worker busy ratio <= 80 % (budget 2.3). */
export const WORKER_BUSY_MAX = 0.8;
/** CA-35: a missed frame is a rAF delta > 1.5 x 16.67 ms; allowed share <= 1 % (spec 5.4). */
export const MISSED_FRAME_DELTA_MS = 1.5 * FRAME_BUDGET_MS;
export const MISSED_FRAME_MAX_SHARE = 0.01;
/** CA-36 / P3: no long task above 50 ms; frame onmessage handler max <= 2 ms (budget 2.3). */
export const LONG_TASK_MAX_MS = 50;
export const ONMESSAGE_MAX_MS = 2;
/** CA-37 / P4: VRAM peak minus about:blank baseline < 1.5 GB (budget 4). */
export const VRAM_DELTA_MAX_BYTES = 1.5e9;
/** CA-39 / M1: Worker -> main latency p99 <= 2 ms (budget 2.3). */
export const LATENCY_P99_MAX_MS = 2;
/** CA-41: median CPU budget per section, ms (budget 2.1); "total" is the sum of sections. */
export const SECTION_MEDIAN_BUDGET_MS: Readonly<Record<string, number>> = {
  bridge: 0.5,
  renderUpdate: 1.0, // "render.update" of the budget
  renderRender: 4.0, // "render.render" of the budget
};
export const CPU_TOTAL_BUDGET_MS = 10;
/** CA-42: JS heaps (budget 4). */
export const MAIN_HEAP_MAX_BYTES = 300e6;
export const SIM_WORKER_HEAP_MAX_BYTES = 300e6;
export const PARTICLE_WORKER_HEAP_MAX_BYTES = 50e6;
/** CA-38 / P5: informative iGPU target. */
export const IGPU_FRAME_MEDIAN_TARGET_MS = 33.3;

/** Protocol (spec 6, budget 6.2): warm-up excluded, then measurement, per run. */
export const WARMUP_S = 10;
export const MEASURE_S = 60;
/** VRAM sampling period, s (spec CA-37: sample <= 1 s). */
export const VRAM_SAMPLE_PERIOD_S = 1;

/** Reference machine survey of 2026-10-11 (budget 1, spec CA-30). */
export const REFERENCE_MACHINE = {
  cpu: "AMD Ryzen 5 5500",
  logicalCores: 12,
  gpu: "AMD Radeon RX 6700",
  driver: "32.0.21045.5002",
  ramGiB: 16,
  screen: "1920x1080",
} as const;
