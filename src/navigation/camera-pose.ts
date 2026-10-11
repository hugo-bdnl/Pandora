import type { Vec3 } from "./vec3.ts";

/** Vertical field of view of the prototype camera, degrees. */
export const CAMERA_VFOV_DEG = 45;

/** Camera pose in the ICRF barycentric frame, float64, SI units (ADR-0003). */
export interface CameraPose {
  readonly positionM: Vec3;
  /** Point the camera looks at, m. */
  readonly targetM: Vec3;
  /** Approximate up direction (unit). */
  readonly up: Vec3;
}
