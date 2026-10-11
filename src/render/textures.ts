/**
 * Texture loading. Files live in `assets/textures` (licences: `assets/LICENSES.md`, Solar System Scope,
 * CC BY 4.0). Colour maps are sRGB; normal and specular masks are linear. Mipmaps and anisotropic
 * filtering are on. Prototype: plain WebP; KTX2 / Basis streaming is an R1 task (TextureStreamer).
 */
import { LinearMipmapLinearFilter, LinearFilter, NoColorSpace, SRGBColorSpace, TextureLoader, type Texture } from "three";
import earthDay from "../../assets/textures/earth_day_4k.webp";
import earthNight from "../../assets/textures/earth_night_4k.webp";
import earthNormal from "../../assets/textures/earth_normal_2k.webp";
import earthSpecular from "../../assets/textures/earth_specular_2k.webp";
import jupiter from "../../assets/textures/jupiter_4k.webp";
import mars from "../../assets/textures/mars_4k.webp";
import mercury from "../../assets/textures/mercury_2k.webp";
import moon from "../../assets/textures/moon_4k.webp";
import neptune from "../../assets/textures/neptune_2k.webp";
import saturn from "../../assets/textures/saturn_4k.webp";
import saturnRing from "../../assets/textures/saturn_ring_alpha_4k.webp";
import stars from "../../assets/textures/stars_8k.webp";
import sun from "../../assets/textures/sun_2k.webp";
import uranus from "../../assets/textures/uranus_2k.webp";
import venus from "../../assets/textures/venus_surface_2k.webp";

export type TextureId =
  | "sun"
  | "mercury"
  | "venus"
  | "earthDay"
  | "earthNight"
  | "earthNormal"
  | "earthSpecular"
  | "moon"
  | "mars"
  | "jupiter"
  | "saturn"
  | "saturnRing"
  | "uranus"
  | "neptune"
  | "stars";

interface TextureSource {
  readonly url: string;
  readonly srgb: boolean;
}

const SOURCES: Readonly<Record<TextureId, TextureSource>> = {
  sun: { url: sun, srgb: true },
  mercury: { url: mercury, srgb: true },
  venus: { url: venus, srgb: true },
  earthDay: { url: earthDay, srgb: true },
  earthNight: { url: earthNight, srgb: true },
  earthNormal: { url: earthNormal, srgb: false },
  earthSpecular: { url: earthSpecular, srgb: false },
  moon: { url: moon, srgb: true },
  mars: { url: mars, srgb: true },
  jupiter: { url: jupiter, srgb: true },
  saturn: { url: saturn, srgb: true },
  saturnRing: { url: saturnRing, srgb: true },
  uranus: { url: uranus, srgb: true },
  neptune: { url: neptune, srgb: true },
  stars: { url: stars, srgb: true },
};

export type TextureSet = ReadonlyMap<TextureId, Texture>;

/** Loads the textures listed in `ids`; rejects with the failing URL on error (no silent fallback). */
export async function loadTextures(ids: readonly TextureId[], maxAnisotropy: number): Promise<TextureSet> {
  const loader = new TextureLoader();
  const entries = await Promise.all(
    ids.map(async (id): Promise<[TextureId, Texture]> => {
      const source = SOURCES[id];
      const texture = await loader.loadAsync(source.url).catch((e: unknown) => {
        throw new Error(`texture "${id}" failed to load from ${source.url}: ${e instanceof Error ? e.message : String(e)}`);
      });
      texture.colorSpace = source.srgb ? SRGBColorSpace : NoColorSpace;
      texture.anisotropy = maxAnisotropy;
      texture.generateMipmaps = true;
      texture.minFilter = LinearMipmapLinearFilter;
      texture.magFilter = LinearFilter;
      return [id, texture];
    }),
  );
  return new Map(entries);
}

/** Bytes of GPU memory a texture set occupies (RGBA8, full mip chain), for the PerfProbe texture budget. */
export function estimateTextureBytes(textures: TextureSet): number {
  let total = 0;
  for (const t of textures.values()) {
    const img = t.image as { width: number; height: number };
    total += img.width * img.height * 4 * (4 / 3);
  }
  return total;
}
