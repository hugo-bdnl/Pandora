/**
 * Physically based surface materials lit by the Sun point light (MeshStandardMaterial, GGX + Lambert).
 * Earth adds: ocean specular mask driving roughness (smooth water, rough land), normal map, and city
 * lights that only show on the night side (smooth terminator mask from the light direction).
 */
import { Color, MeshStandardMaterial, type Texture } from "three";
import type { TextureSet } from "../textures.ts";

export function createSurfaceMaterial(map: Texture | null, fallbackColor: number): MeshStandardMaterial {
  return new MeshStandardMaterial({
    map,
    color: map === null ? new Color(fallbackColor) : new Color(0xffffff),
    roughness: 0.92,
    metalness: 0,
  });
}

export function createEarthMaterial(textures: TextureSet): MeshStandardMaterial {
  const get = (id: "earthDay" | "earthNight" | "earthNormal" | "earthSpecular"): Texture => {
    const t = textures.get(id);
    if (t === undefined) throw new Error(`Earth material needs texture "${id}"`);
    return t;
  };
  const material = new MeshStandardMaterial({
    map: get("earthDay"),
    normalMap: get("earthNormal"),
    roughnessMap: get("earthSpecular"),
    roughness: 0.85,
    metalness: 0,
    emissive: new Color(0xffffff),
    emissiveMap: get("earthNight"),
    emissiveIntensity: 1.6,
  });
  material.customProgramCacheKey = () => "pandora-earth-v1";
  material.onBeforeCompile = (shader) => {
    shader.fragmentShader = shader.fragmentShader
      .replace(
        "#include <roughnessmap_fragment>",
        /* glsl */ `
        float roughnessFactor = roughness;
        #ifdef USE_ROUGHNESSMAP
          // The specular mask is 1 over oceans: water is smooth, land is rough.
          roughnessFactor *= mix(1.0, 0.5, texture2D(roughnessMap, vRoughnessMapUv).g);
        #endif`,
      )
      .replace(
        "#include <emissivemap_fragment>",
        /* glsl */ `
        #include <emissivemap_fragment>
        {
          // City lights only on the night side: light direction in view space, smooth terminator.
          vec3 toSun = normalize(pointLights[0].position + vViewPosition);
          float nd = dot(normalize(nonPerturbedNormal), toSun);
          totalEmissiveRadiance *= smoothstep(0.03, -0.12, nd);
        }`,
      );
  };
  return material;
}
