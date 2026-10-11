/**
 * GPU time per render section with `EXT_disjoint_timer_query_webgl2` (budget-performance.md 2.2).
 * Sections are contiguous: `enter(section)` closes the running query and opens the next, so the sum of
 * sections is the GPU time of the frame without gaps. Results arrive 1 to 3 frames later through `poll`.
 * Availability of the extension on Chrome / ANGLE / AMD is not guaranteed: `GpuTimer.create` returns null.
 */

/** Render sections, in draw order. */
export const GPU_SECTIONS = ["stars", "bodies", "rings", "atmosphere", "particles", "markers", "post"] as const;
export type GpuSection = (typeof GPU_SECTIONS)[number];
export const GPU_SECTION_COUNT = GPU_SECTIONS.length;

/** In-flight frames before new frames are skipped (query results are read back asynchronously). */
const SLOTS = 8;

interface TimerExtension {
  readonly TIME_ELAPSED_EXT: number;
  readonly GPU_DISJOINT_EXT: number;
}

interface Slot {
  readonly queries: WebGLQuery[];
  readonly used: boolean[];
  frameId: number;
  pending: boolean;
}

export type GpuResultHandler = (frameId: number, totalMs: number, sectionMs: Float64Array) => void;

export class GpuTimer {
  private readonly gl: WebGL2RenderingContext;
  private readonly ext: TimerExtension;
  private readonly slots: Slot[] = [];
  private current: Slot | null = null;
  private currentSection = -1;
  private nextSlot = 0;
  private readonly scratch = new Float64Array(GPU_SECTION_COUNT);
  skippedFrames = 0;
  disjointFrames = 0;

  private constructor(gl: WebGL2RenderingContext, ext: TimerExtension) {
    this.gl = gl;
    this.ext = ext;
    for (let s = 0; s < SLOTS; s++) {
      const queries: WebGLQuery[] = [];
      for (let k = 0; k < GPU_SECTION_COUNT; k++) {
        const q = gl.createQuery();
        if (q === null) throw new Error("gl.createQuery returned null");
        queries.push(q);
      }
      this.slots.push({ queries, used: new Array<boolean>(GPU_SECTION_COUNT).fill(false), frameId: -1, pending: false });
    }
  }

  /** Returns a timer, or null when the extension is unavailable (gpuMs is then null in the PerfProbe export). */
  static create(gl: WebGL2RenderingContext): GpuTimer | null {
    const ext = gl.getExtension("EXT_disjoint_timer_query_webgl2") as TimerExtension | null;
    return ext === null ? null : new GpuTimer(gl, ext);
  }

  beginFrame(frameId: number): void {
    const slot = this.slots[this.nextSlot];
    if (slot.pending) {
      this.skippedFrames++;
      this.current = null;
      return;
    }
    this.nextSlot = (this.nextSlot + 1) % SLOTS;
    slot.frameId = frameId;
    slot.used.fill(false);
    this.current = slot;
    this.currentSection = -1;
  }

  /** Starts timing `section` (index in GPU_SECTIONS); no-op when already inside it or the frame is skipped. */
  enter(section: number): void {
    const slot = this.current;
    if (slot === null || section === this.currentSection) return;
    if (this.currentSection >= 0) this.gl.endQuery(this.ext.TIME_ELAPSED_EXT);
    this.gl.beginQuery(this.ext.TIME_ELAPSED_EXT, slot.queries[section]);
    slot.used[section] = true;
    this.currentSection = section;
  }

  endFrame(): void {
    const slot = this.current;
    if (slot === null) return;
    if (this.currentSection >= 0) this.gl.endQuery(this.ext.TIME_ELAPSED_EXT);
    slot.pending = true;
    this.current = null;
    this.currentSection = -1;
  }

  /** Collects finished frames, oldest first. */
  poll(onResult: GpuResultHandler): void {
    const gl = this.gl;
    for (let i = 0; i < SLOTS; i++) {
      const slot = this.slots[(this.nextSlot + i) % SLOTS];
      if (!slot.pending) continue;
      let last = -1;
      for (let k = GPU_SECTION_COUNT - 1; k >= 0; k--) {
        if (slot.used[k]) {
          last = k;
          break;
        }
      }
      if (last < 0) {
        slot.pending = false;
        continue;
      }
      if (!gl.getQueryParameter(slot.queries[last], gl.QUERY_RESULT_AVAILABLE)) continue;
      const disjoint = gl.getParameter(this.ext.GPU_DISJOINT_EXT) as boolean;
      if (disjoint) {
        this.disjointFrames++;
      } else {
        let total = 0;
        for (let k = 0; k < GPU_SECTION_COUNT; k++) {
          const ms = slot.used[k] ? (gl.getQueryParameter(slot.queries[k], gl.QUERY_RESULT) as number) / 1e6 : 0;
          this.scratch[k] = ms;
          total += ms;
        }
        onResult(slot.frameId, total, this.scratch);
      }
      slot.pending = false;
    }
  }

  dispose(): void {
    for (const slot of this.slots) for (const q of slot.queries) this.gl.deleteQuery(q);
  }
}
