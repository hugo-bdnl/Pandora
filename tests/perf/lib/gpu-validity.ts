/**
 * Validity of a perf run with respect to hardware acceleration: Chromium may silently fall back to software
 * rendering (SwiftShader, llvmpipe, Microsoft Basic Render). A run is VALID only if the UNMASKED WebGL renderer
 * names the reference GPU. Invalid runs are reported and never counted.
 */
export const REFERENCE_GPU_RENDERER_FRAGMENT = "RX 6700";
const SOFTWARE_MARKERS = [/swiftshader/i, /llvmpipe/i, /basic render/i, /software/i, /softpipe/i];

export interface GpuValidity {
  readonly valid: boolean;
  readonly reason: string;
}

export function checkRenderer(unmaskedRenderer: string | null | undefined): GpuValidity {
  if (unmaskedRenderer === null || unmaskedRenderer === undefined || unmaskedRenderer.trim() === "") {
    return { valid: false, reason: "no unmasked WebGL renderer (WEBGL_debug_renderer_info unavailable or WebGL2 failed)" };
  }
  if (SOFTWARE_MARKERS.some((m) => m.test(unmaskedRenderer))) {
    return { valid: false, reason: `software rendering detected: "${unmaskedRenderer}"` };
  }
  if (!unmaskedRenderer.includes(REFERENCE_GPU_RENDERER_FRAGMENT)) {
    return { valid: false, reason: `renderer "${unmaskedRenderer}" does not contain "${REFERENCE_GPU_RENDERER_FRAGMENT}"` };
  }
  return { valid: true, reason: "reference GPU in use" };
}

/** Evaluated in the page: unmasked renderer/vendor of a fresh WebGL2 context. */
export function rendererProbe(): { renderer: string | null; vendor: string | null; webgl2: boolean } {
  const gl = document.createElement("canvas").getContext("webgl2");
  const dbg = gl?.getExtension("WEBGL_debug_renderer_info") ?? null;
  return {
    webgl2: gl !== null,
    renderer: gl !== null && dbg !== null ? String(gl.getParameter(dbg.UNMASKED_RENDERER_WEBGL)) : null,
    vendor: gl !== null && dbg !== null ? String(gl.getParameter(dbg.UNMASKED_VENDOR_WEBGL)) : null,
  };
}
