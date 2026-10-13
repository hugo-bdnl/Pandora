/**
 * HDR chain: scene -> multisampled half-float target -> bloom -> tone mapping + sRGB to the canvas.
 * The scene is drawn in ONE `renderer.render` call so CPU cost is that of a single traversal; GPU time
 * per section is attributed by the objects' `onBeforeRender` hooks (see scene-renderer.ts).
 */
import {
  ACESFilmicToneMapping,
  HalfFloatType,
  LinearFilter,
  LinearSRGBColorSpace,
  RGBAFormat,
  Vector2,
  WebGLRenderTarget,
  type Camera,
  type Scene,
  type WebGLRenderer,
} from "three";
import { OutputPass } from "three/examples/jsm/postprocessing/OutputPass.js";
import { UnrealBloomPass } from "three/examples/jsm/postprocessing/UnrealBloomPass.js";
import { BLOOM_RADIUS, BLOOM_STRENGTH, BLOOM_THRESHOLD, MSAA_SAMPLES, TONE_MAPPING_EXPOSURE } from "./constants.ts";

export class HdrPipeline {
  private readonly renderer: WebGLRenderer;
  private readonly target: WebGLRenderTarget;
  private readonly bloom: UnrealBloomPass;
  private readonly output: OutputPass;

  constructor(renderer: WebGLRenderer, widthPx: number, heightPx: number) {
    this.renderer = renderer;
    renderer.toneMapping = ACESFilmicToneMapping;
    renderer.toneMappingExposure = TONE_MAPPING_EXPOSURE;
    this.target = new WebGLRenderTarget(widthPx, heightPx, {
      type: HalfFloatType,
      format: RGBAFormat,
      colorSpace: LinearSRGBColorSpace,
      minFilter: LinearFilter,
      magFilter: LinearFilter,
      depthBuffer: true,
      stencilBuffer: false,
      samples: MSAA_SAMPLES,
    });
    this.bloom = new UnrealBloomPass(new Vector2(widthPx, heightPx), BLOOM_STRENGTH, BLOOM_RADIUS, BLOOM_THRESHOLD);
    this.output = new OutputPass();
    this.output.renderToScreen = true;
  }

  get msaaSamples(): number {
    return this.target.samples;
  }

  /** Draws the scene into the HDR target (one `render` call). */
  renderScene(scene: Scene, camera: Camera): void {
    const r = this.renderer;
    r.setRenderTarget(this.target);
    r.setClearColor(0x000000, 1);
    r.clear(true, true, false);
    r.render(scene, camera);
  }

  /** Binds the HDR target so that `compileAsync` builds the programs of the real (linear) output. */
  bindTarget(): void {
    this.renderer.setRenderTarget(this.target);
  }

  renderPost(): void {
    const r = this.renderer;
    this.bloom.render(r, this.target, this.target, 0, false);
    this.output.render(r, null as never, this.target, 0, false);
    r.setRenderTarget(null);
  }

  setSize(widthPx: number, heightPx: number): void {
    this.target.setSize(widthPx, heightPx);
    this.bloom.setSize(widthPx, heightPx);
    this.output.setSize(widthPx, heightPx);
  }

  /** Bytes held by the HDR chain (budget line "cibles de rendu"): colour + depth, MSAA resolve, bloom mips. */
  estimateBytes(widthPx: number, heightPx: number): number {
    const px = widthPx * heightPx;
    const colorMsaa = px * 8 * MSAA_SAMPLES; // RGBA16F
    const depthMsaa = px * 4 * MSAA_SAMPLES;
    const resolve = px * 8;
    const bloom = px * 8 * (1 + 1 / 4 + 1 / 16 + 1 / 64 + 1 / 256) * 2 + px * 8 * 0.25;
    return colorMsaa + depthMsaa + resolve + bloom;
  }

  dispose(): void {
    this.target.dispose();
    this.bloom.dispose();
    this.output.dispose();
  }
}
