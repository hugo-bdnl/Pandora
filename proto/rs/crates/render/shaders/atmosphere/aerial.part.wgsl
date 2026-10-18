// Perspective aérienne (froxels 32 x 32 x 32, Hillaire 2020 § 5.4) : pour chaque froxel (pixel écran, tranche de
// profondeur de 4 km), diffusion cumulée et transmittance RGB depuis la caméra jusqu'à la fin de la tranche.
// Deux textures (diffusion, transmittance RGB) : la transmittance n'est pas réduite à un scalaire.
// Utilisée seulement quand la caméra est dans l'atmosphère.

@group(0) @binding(0) var<uniform> frame: FrameUniform;
@group(0) @binding(1) var transmittance_lut: texture_2d<f32>;
@group(0) @binding(2) var multiscat_lut: texture_2d<f32>;
@group(0) @binding(3) var samp: sampler;
@group(0) @binding(4) var out_inscatter: texture_storage_3d<rgba16float, write>;
@group(0) @binding(5) var out_transmittance: texture_storage_3d<rgba16float, write>;

@compute @workgroup_size(4, 4, 4)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= 32u || id.y >= 32u || id.z >= 32u) {
        return;
    }
    let uv = (vec2<f32>(id.xy) + vec2<f32>(0.5)) / 32.0;
    let dir = view_ray(uv, frame);
    let pos = frame.cam_pos_km.xyz;
    var l = vec3<f32>(0.0);
    var t = vec3<f32>(1.0);
    if (length(pos) < TOP_KM) {
        var distance_km = f32(id.z + 1u) * AP_KM_PER_SLICE;
        let t_ground = ray_sphere_nearest(pos, dir, BOTTOM_KM);
        if (t_ground > 0.0) {
            distance_km = min(distance_km, t_ground);
        }
        distance_km = min(distance_km, ray_sphere_far(pos, dir, TOP_KM));
        let steps = 4 + 2 * i32(id.z);
        let march = integrate_sky(pos, dir, 0.0, distance_km, frame.sun_dir.xyz, frame.sun_dir.w, steps, 1, transmittance_lut, multiscat_lut, samp);
        l = march.luminance;
        t = march.transmittance;
    }
    let texel = vec3<i32>(id);
    textureStore(out_inscatter, texel, vec4<f32>(l, 1.0));
    textureStore(out_transmittance, texel, vec4<f32>(t, 1.0));
}
