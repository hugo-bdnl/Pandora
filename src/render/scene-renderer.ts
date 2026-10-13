/**
 * PandoraRenderer: WebGL 2 renderer of the prototype scene. Reads simulation state, never changes it.
 *
 *  - camera-relative rendering: the camera stays at the origin; every object position is
 *    (p - cam) / 1000 computed in float64 on the CPU (ADR-0003);
 *  - logarithmic depth buffer (`logdepth=1`, ADR-0003);
 *  - HDR half-float target with 4x MSAA, bloom, ACES tone mapping (budget-performance.md 1);
 *  - optional GPU timer queries per section (EXT_disjoint_timer_query_webgl2).
 */
import { type Object3D, PerspectiveCamera, Vector2, WebGLRenderer } from "three";
import type { BodyDescriptor } from "../contracts/index.ts";
import type { InterpolatedState } from "../bridge/interpolator.ts";
import { CAMERA_VFOV_DEG, type CameraPose } from "../navigation/camera-pose.ts";
import { RENDER_UNIT_M } from "./camera-relative.ts";
import { AU_KM, MAX_EXPOSURE_FACTOR, TONE_MAPPING_EXPOSURE, CAMERA_FAR_UNITS, CAMERA_NEAR_LINEAR_UNITS, CAMERA_NEAR_LOG_UNITS } from "./constants.ts";
import { GPU_SECTIONS, GpuTimer, type GpuResultHandler } from "./gpu-timer.ts";
import { HdrPipeline } from "./hdr-pipeline.ts";
import { SceneObjects } from "./scene-objects.ts";
import { BODY_VISUALS, requiredTextures, visualForBodyId } from "./body-catalog.ts";
import { estimateTextureBytes, loadTextures, type TextureSet } from "./textures.ts";

export interface RendererOptions {
  readonly canvas: HTMLCanvasElement;
  readonly logDepth: boolean;
  /** Create GPU timer queries (PerfProbe). */
  readonly gpuTimer: boolean;
}

/** Facts about the GL context and the scene, exported by the PerfProbe. */
export interface RendererInfo {
  readonly glRenderer: string;
  readonly glVendor: string;
  readonly glVersion: string;
  readonly unmaskedRenderer: string | null;
  readonly unmaskedVendor: string | null;
  readonly timerQueryAvailable: boolean;
  readonly logDepth: boolean;
  readonly msaaSamples: number;
  readonly drawingBufferWidth: number;
  readonly drawingBufferHeight: number;
  readonly devicePixelRatio: number;
  readonly texturesVramBytesEstimate: number;
  readonly renderTargetsVramBytesEstimate: number;
  readonly texturedBodies: number;
  readonly syntheticBodies: number;
  readonly particles: number;
  /** Duration of the start-up shader warm-up (A15), ms. */
  readonly warmupMs: number;
  /** Programs alive right after the warm-up; the count must not grow afterwards. */
  readonly programsAfterWarmup: number;
}

export interface SceneFrameStats {
  drawCalls: number;
  triangles: number;
  programs: number;
  geometries: number;
  textures: number;
}

const POST = GPU_SECTIONS.indexOf("post");

export class PandoraRenderer {
  readonly renderer: WebGLRenderer;
  private readonly camera: PerspectiveCamera;
  private readonly objects: SceneObjects;
  private readonly pipeline: HdrPipeline;
  private readonly timer: GpuTimer | null;
  private readonly textures: TextureSet;
  private readonly options: RendererOptions;
  private readonly bodyCount: number;
  private readonly particleCount: number;
  private warmupMs = 0;
  private programsAfterWarmup = 0;
  readonly sceneStats: SceneFrameStats = { drawCalls: 0, triangles: 0, programs: 0, geometries: 0, textures: 0 };

  private constructor(options: RendererOptions, bodies: readonly BodyDescriptor[], particleCount: number, textures: TextureSet) {
    this.options = options;
    this.textures = textures;
    this.bodyCount = bodies.length;
    this.particleCount = particleCount;
    const { canvas } = options;
    this.renderer = new WebGLRenderer({
      canvas,
      antialias: false, // MSAA lives on the HDR target
      alpha: false,
      depth: false,
      stencil: false,
      powerPreference: "high-performance",
      logarithmicDepthBuffer: options.logDepth,
    });
    this.renderer.autoClear = false;
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    this.renderer.setPixelRatio(dpr);
    this.renderer.setSize(canvas.clientWidth || window.innerWidth, canvas.clientHeight || window.innerHeight, false);
    const size = this.drawingBufferSize();

    this.camera = new PerspectiveCamera(
      CAMERA_VFOV_DEG,
      size.width / size.height,
      options.logDepth ? CAMERA_NEAR_LOG_UNITS : CAMERA_NEAR_LINEAR_UNITS,
      CAMERA_FAR_UNITS,
    );
    this.objects = new SceneObjects(bodies, particleCount, textures);
    this.pipeline = new HdrPipeline(this.renderer, size.width, size.height);
    this.timer = options.gpuTimer ? GpuTimer.create(this.renderer.getContext() as WebGL2RenderingContext) : null;
    this.objects.setSectionHook((section) => this.timer?.enter(section));
    this.applyViewport();
  }

  /** Loads textures, builds the scene and compiles every shader before the first frame. */
  static async create(options: RendererOptions, bodies: readonly BodyDescriptor[], particleCount: number): Promise<PandoraRenderer> {
    const probe = document.createElement("canvas").getContext("webgl2");
    if (probe === null) throw new Error("WebGL 2 is not available in this browser");
    const maxAnisotropy = (probe.getExtension("EXT_texture_filter_anisotropic") as { MAX_TEXTURE_MAX_ANISOTROPY_EXT: number } | null)
      ? 8
      : 1;
    const visuals = bodies.map((b) => visualForBodyId(b.id)).filter((v): v is NonNullable<typeof v> => v !== null);
    const textures = await loadTextures(requiredTextures(visuals.length > 0 ? visuals : BODY_VISUALS), maxAnisotropy);
    const r = new PandoraRenderer(options, bodies, particleCount, textures);
    for (const t of textures.values()) r.renderer.initTexture(t);
    await r.warmUp();
    return r;
  }

  /**
   * A15: links every program the frame loop will need before the first counted frame. Programs are
   * compiled against the HDR target (linear output), then the whole scene is drawn once with frustum
   * culling off and the post chain is run once. Frustum flags are restored, the canvas is cleared to
   * black afterwards (the dummy image is erased) and no simulation state is touched.
   */
  private async warmUp(): Promise<void> {
    const t0 = performance.now();
    const { scene } = this.objects;
    this.pipeline.bindTarget();
    await this.renderer.compileAsync(scene, this.camera);
    const culled: { object: Object3D; frustumCulled: boolean }[] = [];
    scene.traverse((o) => {
      culled.push({ object: o, frustumCulled: o.frustumCulled });
      o.frustumCulled = false;
    });
    try {
      this.pipeline.renderScene(scene, this.camera);
      this.pipeline.renderPost();
    } finally {
      for (const { object, frustumCulled } of culled) object.frustumCulled = frustumCulled;
    }
    // renderPost drew the dummy image to the canvas: clear it so no stray frame stays visible.
    this.renderer.setRenderTarget(null);
    this.renderer.setClearColor(0x000000, 1);
    this.renderer.clear(true, true, false);
    this.renderer.getContext().finish();
    this.renderer.info.reset();
    this.warmupMs = performance.now() - t0;
    this.programsAfterWarmup = this.renderer.info.programs?.length ?? 0;
  }

  /** Writes the camera-relative state of the scene. CPU section `render.update`. */
  update(state: InterpolatedState, pose: CameraPose): void {
    const [cx, cy, cz] = pose.positionM;
    this.objects.update(state, cx, cy, cz);
    this.renderer.toneMappingExposure = this.exposureFor(state, pose);
    const cam = this.camera;
    cam.position.set(0, 0, 0);
    cam.up.set(pose.up[0], pose.up[1], pose.up[2]);
    cam.lookAt(
      (pose.targetM[0] - cx) / RENDER_UNIT_M,
      (pose.targetM[1] - cy) / RENDER_UNIT_M,
      (pose.targetM[2] - cz) / RENDER_UNIT_M,
    );
  }

  /** Draws one frame. CPU section `render.render` (submission only; the GPU runs asynchronously). */
  render(frameId: number): void {
    const timer = this.timer;
    timer?.beginFrame(frameId);
    timer?.enter(0);
    this.pipeline.renderScene(this.objects.scene, this.camera);
    const info = this.renderer.info;
    this.sceneStats.drawCalls = info.render.calls;
    this.sceneStats.triangles = info.render.triangles;
    this.sceneStats.programs = info.programs?.length ?? 0;
    this.sceneStats.geometries = info.memory.geometries;
    this.sceneStats.textures = info.memory.textures;
    timer?.enter(POST);
    this.pipeline.renderPost();
    timer?.endFrame();
  }

  /**
   * Scene-referred exposure: compensates the inverse-square dimming of sunlight at the look-at point
   * (eye adaptation), so Saturn is as readable as Earth. 1 within 1 au of the Sun, capped at MAX_EXPOSURE_FACTOR.
   */
  private exposureFor(state: InterpolatedState, pose: CameraPose): number {
    const sun = this.objects.sunBodyIndex;
    if (sun < 0) return TONE_MAPPING_EXPOSURE;
    const p = state.bodyPositionM;
    const d = Math.hypot(pose.targetM[0] - p[3 * sun], pose.targetM[1] - p[3 * sun + 1], pose.targetM[2] - p[3 * sun + 2]) / (AU_KM * 1000);
    return TONE_MAPPING_EXPOSURE * Math.min(MAX_EXPOSURE_FACTOR, Math.max(1, d * d));
  }

  pollGpu(handler: GpuResultHandler): void {
    this.timer?.poll(handler);
  }

  get hasGpuTimer(): boolean {
    return this.timer !== null;
  }

  /** Adapts to a new canvas size. */
  resize(): void {
    const { canvas } = this.options;
    this.renderer.setSize(canvas.clientWidth || window.innerWidth, canvas.clientHeight || window.innerHeight, false);
    const size = this.drawingBufferSize();
    this.camera.aspect = size.width / size.height;
    this.camera.updateProjectionMatrix();
    this.pipeline.setSize(size.width, size.height);
    this.applyViewport();
  }

  info(): RendererInfo {
    const gl = this.renderer.getContext();
    const dbg = gl.getExtension("WEBGL_debug_renderer_info") as { UNMASKED_RENDERER_WEBGL: number; UNMASKED_VENDOR_WEBGL: number } | null;
    const size = this.drawingBufferSize();
    return {
      glRenderer: String(gl.getParameter(gl.RENDERER)),
      glVendor: String(gl.getParameter(gl.VENDOR)),
      glVersion: String(gl.getParameter(gl.VERSION)),
      unmaskedRenderer: dbg === null ? null : String(gl.getParameter(dbg.UNMASKED_RENDERER_WEBGL)),
      unmaskedVendor: dbg === null ? null : String(gl.getParameter(dbg.UNMASKED_VENDOR_WEBGL)),
      timerQueryAvailable: this.timer !== null,
      logDepth: this.options.logDepth,
      msaaSamples: this.pipeline.msaaSamples,
      drawingBufferWidth: size.width,
      drawingBufferHeight: size.height,
      devicePixelRatio: this.renderer.getPixelRatio(),
      texturesVramBytesEstimate: estimateTextureBytes(this.textures),
      renderTargetsVramBytesEstimate: this.pipeline.estimateBytes(size.width, size.height),
      texturedBodies: this.objects.visibleBodyCount,
      syntheticBodies: this.objects.syntheticCount,
      particles: this.particleCount,
      warmupMs: this.warmupMs,
      programsAfterWarmup: this.programsAfterWarmup,
    };
  }

  /** Number of massive bodies the scene was built for. */
  get massiveBodyCount(): number {
    return this.bodyCount;
  }

  dispose(): void {
    this.timer?.dispose();
    this.pipeline.dispose();
    this.renderer.dispose();
  }

  private drawingBufferSize(): { width: number; height: number } {
    const v = this.renderer.getDrawingBufferSize(new Vector2());
    return { width: v.x, height: v.y };
  }

  private applyViewport(): void {
    const size = this.drawingBufferSize();
    this.objects.setViewport(size.width, size.height, (CAMERA_VFOV_DEG * Math.PI) / 180);
  }
}
