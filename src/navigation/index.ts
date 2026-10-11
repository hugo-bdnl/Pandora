/** Public surface of `navigation` (prototype: scripted camera path only). */
export { CameraPath, ECLIPTIC_NORTH, SEGMENT_DURATION_S, blendPoses, distanceForScreenFraction } from "./camera-path.ts";
export type { BodyPositionSource, CameraPathBody, CameraPathConfig, PathId } from "./camera-path.ts";
export { CAMERA_VFOV_DEG } from "./camera-pose.ts";
export type { CameraPose } from "./camera-pose.ts";
export { resolveBodyIndex } from "./body-lookup.ts";
export type { Vec3 } from "./vec3.ts";
