/**
 * Scene content: star sphere, the 14 textured bodies (Sun, planets, Moon, asteroids), Earth atmosphere,
 * Saturn rings, instanced synthetic bodies (bench), test-particle sprites and sub-pixel markers.
 *
 * All positions are written camera-relative (float64 subtraction on the CPU, ADR-0003). Reads
 * simulation state only. Draw order inside the single scene render:
 * stars (renderOrder -100) < opaque bodies < rings 10 < atmosphere 20 < particles 30 < markers 40.
 */
import {
  BackSide,
  Color,
  InstancedMesh,
  Mesh,
  MeshBasicMaterial,
  MeshStandardMaterial,
  Object3D,
  PointLight,
  Quaternion,
  RingGeometry,
  Scene,
  SphereGeometry,
  Vector3,
  type ShaderMaterial,
} from "three";
import type { BodyDescriptor } from "../contracts/index.ts";
import type { InterpolatedState } from "../bridge/interpolator.ts";
import { RENDER_UNIT_M, writeCameraRelative } from "./camera-relative.ts";
import {
  AU_KM,
  MARKER_FADE_IN_PX,
  MARKER_FADE_OUT_PX,
  MARKER_SIZE_PX,
  PARTICLE_PIXEL_SIZE,
  STAR_SPHERE_RADIUS_UNITS,
  SUN_LIGHT_INTENSITY,
} from "./constants.ts";
import { GPU_SECTIONS } from "./gpu-timer.ts";
import { visualForBodyId, type BodyVisual } from "./body-catalog.ts";
import { createAtmosphereMaterial, EARTH_ATMOSPHERE_HEIGHT_KM } from "./materials/atmosphere-material.ts";
import { createEarthMaterial, createSurfaceMaterial } from "./materials/planet-materials.ts";
import { createRingMaterial, type RingUniforms } from "./materials/ring-material.ts";
import { createMarkerMaterial, createParticleMaterial, createSpriteGeometry } from "./materials/sprite-materials.ts";
import { createSunMaterial } from "./materials/sun-material.ts";
import { ROTATION_ELEMENTS, primeMeridianRad, sphereToIcrf } from "./orientation.ts";
import type { TextureSet } from "./textures.ts";

/** Nominal Saturn ring extents, km: D ring inner edge to F ring (extent of the ring map; unverified vs texture). */
const SATURN_RING_INNER_KM = 74_500;
const SATURN_RING_OUTER_KM = 140_220;
const AU_M = AU_KM * 1000;

const SECTION = {
  stars: GPU_SECTIONS.indexOf("stars"),
  bodies: GPU_SECTIONS.indexOf("bodies"),
  rings: GPU_SECTIONS.indexOf("rings"),
  atmosphere: GPU_SECTIONS.indexOf("atmosphere"),
  particles: GPU_SECTIONS.indexOf("particles"),
  markers: GPU_SECTIONS.indexOf("markers"),
} as const;

/** Callback invoked when an object of a GPU section starts drawing (before the draw call). */
export type SectionHook = (section: number) => void;

interface BodyEntry {
  readonly index: number;
  readonly visual: BodyVisual;
  readonly radiusUnits: number;
  readonly group: Object3D;
  readonly mesh: Mesh;
  readonly rotationKey: string | null;
}

interface AtmosphereEntry {
  readonly bodyEntry: BodyEntry;
  readonly material: ShaderMaterial;
}

interface RingEntry {
  readonly bodyEntry: BodyEntry;
  readonly mesh: Mesh;
  readonly uniforms: RingUniforms;
  readonly material: ShaderMaterial;
}

const scratchInv = new Quaternion();
const scratchVec = new Vector3();

export class SceneObjects {
  readonly scene = new Scene();
  private readonly entries: BodyEntry[] = [];
  private readonly sunIndex: number;
  private readonly sunLight: PointLight | null;
  private atmosphere: AtmosphereEntry | null = null;
  private rings: RingEntry | null = null;
  private readonly synthetic: { indices: number[]; mesh: InstancedMesh; radiiUnits: Float32Array } | null;
  private readonly particles: { offsets: Float32Array; offsetAttr: { needsUpdate: boolean }; data: Float32Array; dataAttr: { needsUpdate: boolean }; material: ShaderMaterial };
  private readonly markers: { offsets: Float32Array; offsetAttr: { needsUpdate: boolean }; indices: number[]; material: ShaderMaterial };
  private particleKindsSet = false;
  private readonly particleCount: number;
  private enterSection: SectionHook = () => undefined;

  constructor(bodies: readonly BodyDescriptor[], particleCount: number, textures: TextureSet) {
    this.particleCount = particleCount;
    this.addStars(textures);
    const sphere = new SphereGeometry(1, 96, 64);

    const syntheticIndices: number[] = [];
    let sunIdx = -1;
    bodies.forEach((body, index) => {
      const visual = visualForBodyId(body.id);
      if (visual === null) {
        syntheticIndices.push(index);
        return;
      }
      if (visual.key === "sun") sunIdx = index;
      this.entries.push(this.createBody(index, body, visual, sphere, textures));
    });
    this.sunIndex = sunIdx;
    if (sunIdx >= 0) {
      this.sunLight = new PointLight(0xffffff, SUN_LIGHT_INTENSITY, 0, 2);
      this.scene.add(this.sunLight);
    } else {
      this.sunLight = null;
    }

    this.synthetic = syntheticIndices.length > 0 ? this.createSynthetic(bodies, syntheticIndices) : null;
    this.markers = this.createMarkers(bodies);
    this.particles = this.createParticles();
    this.scene.add(new Object3D()); // keeps the scene non-empty for degenerate inputs
  }

  /** Registers the GPU timing hook; objects call it from `onBeforeRender`. */
  setSectionHook(hook: SectionHook): void {
    this.enterSection = hook;
  }

  get sunBodyIndex(): number {
    return this.sunIndex;
  }

  get visibleBodyCount(): number {
    return this.entries.length;
  }

  get syntheticCount(): number {
    return this.synthetic?.indices.length ?? 0;
  }

  setViewport(widthPx: number, heightPx: number, vfovRad: number): void {
    const v = this.particles.material.uniforms.uViewport.value as { set(x: number, y: number): void };
    v.set(widthPx, heightPx);
    const m = this.markers.material.uniforms;
    (m.uViewport.value as { set(x: number, y: number): void }).set(widthPx, heightPx);
    m.uPxPerRad.value = heightPx / vfovRad;
  }

  /**
   * Writes the camera-relative state of every object. `cam` is the camera position in m (float64).
   * `tTdbS` drives body spin. No allocation.
   */
  update(state: InterpolatedState, camX: number, camY: number, camZ: number): void {
    const p = state.bodyPositionM;
    const unit = RENDER_UNIT_M;
    for (const e of this.entries) {
      const o = 3 * e.index;
      e.group.position.set((p[o] - camX) / unit, (p[o + 1] - camY) / unit, (p[o + 2] - camZ) / unit);
      if (e.rotationKey !== null) {
        const el = ROTATION_ELEMENTS[e.rotationKey];
        sphereToIcrf(e.mesh.quaternion, el, primeMeridianRad(el, state.tTdbS));
      }
    }
    if (this.sunLight !== null) {
      const o = 3 * this.sunIndex;
      this.sunLight.position.set((p[o] - camX) / unit, (p[o + 1] - camY) / unit, (p[o + 2] - camZ) / unit);
    }
    this.updateAtmosphere(p);
    this.updateRings(p, camX, camY, camZ);
    this.updateSynthetic(p, camX, camY, camZ);
    this.updateMarkers(p, camX, camY, camZ);
    this.updateParticles(state, camX, camY, camZ);
  }

  // ------------------------------------------------------------------ construction

  private hook(object: Object3D, section: number): void {
    object.onBeforeRender = () => this.enterSection(section);
  }

  private addStars(textures: TextureSet): void {
    const map = textures.get("stars");
    if (map === undefined) throw new Error('star field needs texture "stars"');
    const material = new MeshBasicMaterial({ map, side: BackSide, depthTest: false, depthWrite: false, toneMapped: true, color: new Color(0.07, 0.07, 0.07) });
    const mesh = new Mesh(new SphereGeometry(STAR_SPHERE_RADIUS_UNITS, 64, 32), material);
    mesh.renderOrder = -100;
    mesh.frustumCulled = false;
    this.hook(mesh, SECTION.stars);
    this.scene.add(mesh);
  }

  private createBody(index: number, body: BodyDescriptor, visual: BodyVisual, sphere: SphereGeometry, textures: TextureSet): BodyEntry {
    const radiusUnits = body.radiusM / RENDER_UNIT_M;
    const texture = visual.textureId === null ? null : (textures.get(visual.textureId) ?? null);
    const material =
      visual.key === "sun"
        ? createSunMaterial(requireTexture(texture, "sun"))
        : visual.key === "earth"
          ? createEarthMaterial(textures)
          : createSurfaceMaterial(texture, visual.fallbackColor);
    const mesh = new Mesh(sphere, material);
    mesh.scale.setScalar(radiusUnits);
    this.hook(mesh, SECTION.bodies);
    const group = new Object3D();
    group.add(mesh);
    this.scene.add(group);
    const entry: BodyEntry = {
      index,
      visual,
      radiusUnits,
      group,
      mesh,
      rotationKey: ROTATION_ELEMENTS[visual.key] !== undefined ? visual.key : null,
    };
    if (visual.key === "earth") this.addAtmosphere(entry);
    if (visual.key === "saturn") this.addRings(entry, textures);
    return entry;
  }

  private addAtmosphere(entry: BodyEntry): void {
    const radiusKm = entry.radiusUnits;
    const material = createAtmosphereMaterial(16);
    material.uniforms.uPlanetR.value = radiusKm;
    material.uniforms.uAtmR.value = radiusKm + EARTH_ATMOSPHERE_HEIGHT_KM;
    const shell = new Mesh(new SphereGeometry(1, 96, 64), material);
    shell.scale.setScalar(radiusKm + EARTH_ATMOSPHERE_HEIGHT_KM);
    shell.renderOrder = 20;
    this.hook(shell, SECTION.atmosphere);
    entry.group.add(shell);
    this.atmosphere = { bodyEntry: entry, material };
  }

  private addRings(entry: BodyEntry, textures: TextureSet): void {
    const map = textures.get("saturnRing");
    if (map === undefined) throw new Error('rings need texture "saturnRing"');
    const { material, uniforms } = createRingMaterial(map, SATURN_RING_INNER_KM, SATURN_RING_OUTER_KM, entry.radiusUnits);
    const geometry = new RingGeometry(SATURN_RING_INNER_KM, SATURN_RING_OUTER_KM, 192, 1);
    geometry.rotateX(-Math.PI / 2); // normal +Y: the local Y axis is the spin axis
    const mesh = new Mesh(geometry, material);
    mesh.renderOrder = 10;
    mesh.frustumCulled = false;
    this.hook(mesh, SECTION.rings);
    entry.group.add(mesh);
    this.rings = { bodyEntry: entry, mesh, uniforms, material };
  }

  private createSynthetic(bodies: readonly BodyDescriptor[], indices: number[]) {
    const material = new MeshStandardMaterial({ color: new Color(0x8a8681), roughness: 0.95, metalness: 0 });
    const mesh = new InstancedMesh(new SphereGeometry(1, 14, 10), material, indices.length);
    mesh.frustumCulled = false;
    this.hook(mesh, SECTION.bodies);
    this.scene.add(mesh);
    const radiiUnits = new Float32Array(indices.length);
    indices.forEach((bodyIndex, k) => {
      radiiUnits[k] = bodies[bodyIndex].radiusM / RENDER_UNIT_M;
    });
    return { indices, mesh, radiiUnits };
  }

  private createMarkers(bodies: readonly BodyDescriptor[]) {
    const indices = this.entries.map((e) => e.index);
    const { geometry, offsets, data, offsetAttr } = createSpriteGeometry(indices.length, 4);
    this.entries.forEach((e, k) => {
      const c = new Color(e.visual.markerColor);
      data[4 * k] = c.r;
      data[4 * k + 1] = c.g;
      data[4 * k + 2] = c.b;
      data[4 * k + 3] = bodies[e.index].radiusM / RENDER_UNIT_M;
    });
    const material = createMarkerMaterial(MARKER_SIZE_PX, MARKER_FADE_IN_PX, MARKER_FADE_OUT_PX);
    const mesh = new Mesh(geometry, material);
    mesh.frustumCulled = false;
    mesh.renderOrder = 40;
    this.hook(mesh, SECTION.markers);
    this.scene.add(mesh);
    return { offsets, offsetAttr, indices, material };
  }

  private createParticles() {
    const { geometry, offsets, data, offsetAttr, dataAttr } = createSpriteGeometry(this.particleCount, 2);
    const material = createParticleMaterial(PARTICLE_PIXEL_SIZE, 0.7);
    const mesh = new Mesh(geometry, material);
    mesh.frustumCulled = false;
    mesh.renderOrder = 30;
    this.hook(mesh, SECTION.particles);
    this.scene.add(mesh);
    // Deterministic per-particle brightness; kind (belt / Kuiper) is set from the first state.
    for (let i = 0; i < this.particleCount; i++) data[2 * i + 1] = hash01(i);
    return { offsets, offsetAttr, data, dataAttr, material };
  }

  // ------------------------------------------------------------------ per frame

  private updateAtmosphere(p: Float64Array): void {
    const a = this.atmosphere;
    if (a === null || this.sunIndex < 0) return;
    const e = a.bodyEntry;
    const o = 3 * e.index;
    const s = 3 * this.sunIndex;
    scratchVec.set(p[s] - p[o], p[s + 1] - p[o + 1], p[s + 2] - p[o + 2]).normalize();
    (a.material.uniforms.uSunDir.value as Vector3).copy(scratchVec);
    (a.material.uniforms.uCenter.value as Vector3).copy(e.group.position);
  }

  private updateRings(p: Float64Array, camX: number, camY: number, camZ: number): void {
    const r = this.rings;
    if (r === null || this.sunIndex < 0) return;
    const e = r.bodyEntry;
    const o = 3 * e.index;
    const s = 3 * this.sunIndex;
    // Ring frame: spin axis without spin angle.
    const el = ROTATION_ELEMENTS.saturn;
    sphereToIcrf(r.mesh.quaternion, el, 0);
    scratchInv.copy(r.mesh.quaternion).invert();
    const dx = (p[s] - p[o]) / RENDER_UNIT_M;
    const dy = (p[s + 1] - p[o + 1]) / RENDER_UNIT_M;
    const dz = (p[s + 2] - p[o + 2]) / RENDER_UNIT_M;
    const sunDistKm = Math.hypot(dx, dy, dz);
    r.uniforms.sunDirLocal.set(dx / sunDistKm, dy / sunDistKm, dz / sunDistKm).applyQuaternion(scratchInv);
    r.uniforms.cameraLocal
      .set((camX - p[o]) / RENDER_UNIT_M, (camY - p[o + 1]) / RENDER_UNIT_M, (camZ - p[o + 2]) / RENDER_UNIT_M)
      .applyQuaternion(scratchInv);
    r.material.uniforms.uIrradiance.value = SUN_LIGHT_INTENSITY / (sunDistKm * sunDistKm);
  }

  private updateSynthetic(p: Float64Array, camX: number, camY: number, camZ: number): void {
    const s = this.synthetic;
    if (s === null) return;
    const array = s.mesh.instanceMatrix.array as Float32Array;
    for (let k = 0; k < s.indices.length; k++) {
      const o = 3 * s.indices[k];
      const r = s.radiiUnits[k];
      const m = 16 * k;
      array[m] = r;
      array[m + 5] = r;
      array[m + 10] = r;
      array[m + 15] = 1;
      array[m + 12] = (p[o] - camX) / RENDER_UNIT_M;
      array[m + 13] = (p[o + 1] - camY) / RENDER_UNIT_M;
      array[m + 14] = (p[o + 2] - camZ) / RENDER_UNIT_M;
    }
    s.mesh.instanceMatrix.needsUpdate = true;
  }

  private updateMarkers(p: Float64Array, camX: number, camY: number, camZ: number): void {
    const m = this.markers;
    for (let k = 0; k < m.indices.length; k++) {
      writeCameraRelative(m.offsets, 3 * k, p, 3 * m.indices[k], 1, camX, camY, camZ);
    }
    m.offsetAttr.needsUpdate = true;
  }

  private updateParticles(state: InterpolatedState, camX: number, camY: number, camZ: number): void {
    const pt = this.particles;
    if (!this.particleKindsSet && this.particleCount > 0) {
      // Main belt versus Kuiper belt by heliocentric distance at the first state (> 12 au).
      const sunO = this.sunIndex >= 0 ? 3 * this.sunIndex : -1;
      const sx = sunO >= 0 ? state.bodyPositionM[sunO] : 0;
      const sy = sunO >= 0 ? state.bodyPositionM[sunO + 1] : 0;
      const sz = sunO >= 0 ? state.bodyPositionM[sunO + 2] : 0;
      const q = state.particlePositionM;
      for (let i = 0; i < this.particleCount; i++) {
        const d = Math.hypot(q[3 * i] - sx, q[3 * i + 1] - sy, q[3 * i + 2] - sz);
        pt.data[2 * i] = d > 12 * AU_M ? 1 : 0;
      }
      pt.dataAttr.needsUpdate = true;
      this.particleKindsSet = true;
    }
    writeCameraRelative(pt.offsets, 0, state.particlePositionM, 0, this.particleCount, camX, camY, camZ);
    pt.offsetAttr.needsUpdate = true;
  }
}

function requireTexture<T>(t: T | null, name: string): T {
  if (t === null) throw new Error(`missing texture for ${name}`);
  return t;
}

/** Deterministic hash of an integer to [0, 1). */
function hash01(i: number): number {
  let x = (i + 0x9e3779b9) | 0;
  x = Math.imul(x ^ (x >>> 16), 0x85ebca6b);
  x = Math.imul(x ^ (x >>> 13), 0xc2b2ae35);
  x ^= x >>> 16;
  return (x >>> 0) / 4_294_967_296;
}

