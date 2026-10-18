// Composition de l'atmosphère (Hillaire 2020) sur la scène HDR : sortie = scène * T + L, où T est la transmittance RGB
// et L la diffusion cumulée sur le segment de rayon traversant l'atmosphère, de la caméra à la géométrie (profondeur)
// ou à la sortie de l'atmosphère. Préfixe : préambule + common.part.wgsl.
//
// - caméra dans l'atmosphère, pixel de ciel : LUT sky-view + transmittance de la LUT ;
// - caméra dans l'atmosphère, géométrie à moins de 128 km : perspective aérienne (froxels) ;
// - sinon (espace, limbe, géométrie lointaine) : intégration par pas le long du rayon, deux segments coupés au point
//   de plus grande proximité du centre (là où la densité est maximale), pas plus fins vers ce point.

@group(0) @binding(0) var<uniform> frame: FrameUniform;
@group(0) @binding(1) var transmittance_lut: texture_2d<f32>;
@group(0) @binding(2) var multiscat_lut: texture_2d<f32>;
@group(0) @binding(3) var skyview_lut: texture_2d<f32>;
@group(0) @binding(4) var aerial_inscatter: texture_3d<f32>;
@group(0) @binding(5) var aerial_transmittance: texture_3d<f32>;
@group(0) @binding(6) var scene_tex: texture_2d<f32>;
@group(0) @binding(7) var depth_tex: texture_depth_2d;
@group(0) @binding(8) var samp: sampler;

// Nombre de pas adaptatif (plage 4 à 32 de Hillaire 2020) : un pas par STEP_KM de rayon, au plus MAX_STEPS. Les pas
// sont resserrés vers le point le plus dense par `segment_boundary` (refine), ce qui compense le plafond.
const MIN_STEPS: i32 = 4;
const MAX_STEPS: i32 = 32;
const STEP_KM: f32 = 16.0;
const AERIAL_RANGE_KM: f32 = 128.0;
const FAR_KM: f32 = 1.0e30;

@vertex
fn vs_main(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u));
    return vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
}

fn steps_for(length_km: f32) -> i32 {
    return clamp(i32(ceil(length_km / STEP_KM)), MIN_STEPS, MAX_STEPS);
}

fn march_path(cam: vec3<f32>, dir: vec3<f32>, t0: f32, t1: f32, sun: vec3<f32>, sun_e: f32) -> March {
    let t_mid = -dot(cam, dir);
    let margin = 1.0e-3;
    if (t_mid > t0 + margin && t_mid < t1 - margin) {
        let a = integrate_sky(cam, dir, t0, t_mid, sun, sun_e, steps_for(t_mid - t0), 2, transmittance_lut, multiscat_lut, samp);
        let b = integrate_sky(cam, dir, t_mid, t1, sun, sun_e, steps_for(t1 - t_mid), 1, transmittance_lut, multiscat_lut, samp);
        return March(a.luminance + a.transmittance * b.luminance, a.transmittance * b.transmittance);
    }
    // Monotone : la fin la plus proche du centre est la plus dense.
    var refine = 2;
    if (t_mid <= t0) {
        refine = 1;
    }
    return integrate_sky(cam, dir, t0, t1, sun, sun_e, steps_for(t1 - t0), refine, transmittance_lut, multiscat_lut, samp);
}

@fragment
fn fs_main(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let px = vec2<i32>(frag.xy);
    let scene = textureLoad(scene_tex, px, 0).rgb;
    if (frame.misc.x < 0.5) {
        return vec4<f32>(scene, 1.0);
    }
    let uv = frag.xy / frame.proj.zw;
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let raw_len = length(vec3<f32>(ndc.x * frame.proj.x, ndc.y * frame.proj.y, -1.0));
    let dir = view_ray(uv, frame);
    let cam = frame.cam_pos_km.xyz;
    let r_cam = length(cam);
    let sun = frame.sun_dir.xyz;
    let sun_e = frame.sun_dir.w;

    // Distance (km) de la géométrie le long du rayon : z / 1000 * |rayon non normalisé|.
    let depth = textureLoad(depth_tex, px, 0);
    var t_scene = FAR_KM;
    if (depth > 0.0) {
        t_scene = frame.cam_pos_km.w / depth * 0.001 * raw_len;
    }

    let inside = r_cam < TOP_KM;
    let t_top_far = ray_sphere_far(cam, dir, TOP_KM);
    var t0 = 0.0;
    if (!inside) {
        let t_top_near = ray_sphere_nearest(cam, dir, TOP_KM);
        if (t_top_near < 0.0) {
            return vec4<f32>(scene, 1.0);
        }
        t0 = t_top_near;
    }
    let t_ground = ray_sphere_nearest(cam, dir, BOTTOM_KM);
    let hits_ground = t_ground > 0.0;
    var t1 = min(t_scene, t_top_far);
    if (hits_ground) {
        t1 = min(t1, t_ground);
    }
    if (t1 <= t0) {
        return vec4<f32>(scene, 1.0);
    }

    var l = vec3<f32>(0.0);
    var t = vec3<f32>(1.0);
    // Le rayon est arrêté dans l'atmosphère (sol ou géométrie) ; sinon il en sort (Soleil, Lune, étoiles : ciel).
    let blocked = hits_ground || t_scene < t_top_far;
    if (inside && !blocked) {
        // Ciel : sky-view + transmittance jusqu'au sommet de l'atmosphère.
        let up = cam / r_cam;
        let mu = clamp(dot(dir, up), -1.0, 1.0);
        let dir_h = dir - up * mu;
        let sun_h = sun - up * dot(sun, up);
        var light_view = 1.0;
        let len_d = length(dir_h);
        let len_s = length(sun_h);
        if (len_d > 1.0e-5 && len_s > 1.0e-5) {
            light_view = dot(dir_h, sun_h) / (len_d * len_s);
        }
        l = lookup_skyview(skyview_lut, samp, r_cam, mu, light_view);
        t = lookup_transmittance(transmittance_lut, samp, r_cam, mu);
    } else if (inside && t1 <= AERIAL_RANGE_KM) {
        // Perspective aérienne. Le froxel k contient la valeur à la distance (k + 1) * 4 km.
        let slices = AP_SLICES;
        let w_first = 0.5 / slices;
        let w = clamp((t1 / AP_KM_PER_SLICE - 0.5) / slices, w_first, 1.0 - w_first);
        let l_ap = textureSampleLevel(aerial_inscatter, samp, vec3<f32>(uv, w), 0.0).rgb;
        let t_ap = textureSampleLevel(aerial_transmittance, samp, vec3<f32>(uv, w), 0.0).rgb;
        let fade = clamp(t1 / AP_KM_PER_SLICE, 0.0, 1.0);
        l = l_ap * fade;
        t = mix(vec3<f32>(1.0), t_ap, fade);
    } else {
        let m = march_path(cam, dir, t0, t1, sun, sun_e);
        l = m.luminance;
        t = m.transmittance;
    }
    return vec4<f32>(scene * t + l, 1.0);
}
