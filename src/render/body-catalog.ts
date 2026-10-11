/**
 * Visual description of the 14 EF-02 bodies, keyed like `navigation/body-lookup.ts`. Physical sizes
 * come from the Worker (`BodyDescriptor.radiusM`), never from here. Textures: assets/LICENSES.md.
 */
import { resolveBodyIndex } from "../navigation/body-lookup.ts";
import type { TextureId } from "./textures.ts";

export type BodyKind = "star" | "planet";

export interface BodyVisual {
  readonly key: string;
  readonly kind: BodyKind;
  readonly textureId: TextureId | null;
  /** Flat albedo (sRGB hex) when no texture exists (Ceres, Vesta, Pallas, Pluto: none in the library). */
  readonly fallbackColor: number;
  /** Colour of the marker shown while the body is sub-pixel. */
  readonly markerColor: number;
}

const visual = (
  key: string,
  textureId: TextureId | null,
  fallbackColor: number,
  markerColor: number,
  kind: BodyKind = "planet",
): BodyVisual => ({ key, kind, textureId, fallbackColor, markerColor });

export const BODY_VISUALS: readonly BodyVisual[] = [
  visual("sun", "sun", 0xffe9b0, 0xffe9b0, "star"),
  visual("mercury", "mercury", 0x8c8680, 0xb5aea5),
  visual("venus", "venus", 0xd9c9a0, 0xe8d9b0),
  visual("earth", "earthDay", 0x3b6cb0, 0x7fb0ff),
  visual("moon", "moon", 0x9a9a9a, 0xcccccc),
  visual("mars", "mars", 0xb5654a, 0xe08060),
  visual("jupiter", "jupiter", 0xc9a57b, 0xe5c9a0),
  visual("saturn", "saturn", 0xdcc596, 0xf0dcae),
  visual("uranus", "uranus", 0x9fd4dc, 0xb8e8f0),
  visual("neptune", "neptune", 0x4a6fd0, 0x7a9aff),
  visual("pluto", null, 0xb59a85, 0xc8b09c),
  visual("ceres", null, 0x7d7a77, 0xa0a0a0),
  visual("vesta", null, 0xa09d98, 0xb8b5b0),
  visual("pallas", null, 0x6f6c69, 0x909090),
];

const KEYS = BODY_VISUALS.map((v) => v.key);

/** Visual of the body with this Worker id, or null (synthetic bodies are drawn as instanced grey spheres). */
export function visualForBodyId(bodyId: string): BodyVisual | null {
  const i = resolveBodyIndex(KEYS, bodyId.toLowerCase().split(/[^a-z]/)[0] ?? bodyId);
  return i >= 0 ? BODY_VISUALS[i] : null;
}

/** Texture ids needed by a set of bodies, plus the always-needed star field and ring map. */
export function requiredTextures(visuals: readonly BodyVisual[]): TextureId[] {
  const ids = new Set<TextureId>(["stars"]);
  for (const v of visuals) {
    if (v.textureId !== null) ids.add(v.textureId);
    if (v.key === "earth") for (const t of ["earthNight", "earthNormal", "earthSpecular"] as const) ids.add(t);
    if (v.key === "saturn") ids.add("saturnRing");
  }
  return [...ids];
}
