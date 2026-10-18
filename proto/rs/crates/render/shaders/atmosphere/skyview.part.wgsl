// LUT du ciel (sky-view, 192 x 108, Hillaire 2020 § 5.3) : luminance diffusée le long de chaque direction depuis la
// position de la caméra, paramétrée par (angle zénithal non linéaire autour de l'horizon, azimut relatif au Soleil).
// Recalculée à chaque frame (dépend de l'altitude de la caméra et de l'angle du Soleil).

@group(0) @binding(0) var<uniform> frame: FrameUniform;
@group(0) @binding(1) var transmittance_lut: texture_2d<f32>;
@group(0) @binding(2) var multiscat_lut: texture_2d<f32>;
@group(0) @binding(3) var samp: sampler;
@group(0) @binding(4) var out_lut: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= 192u || id.y >= 108u) {
        return;
    }
    let uv = vec2<f32>(id.xy) / (SKYVIEW_SIZE - vec2<f32>(1.0));
    let r = max(length(frame.cam_pos_km.xyz), BOTTOM_KM + 0.0005);
    let up = frame.cam_pos_km.xyz / max(length(frame.cam_pos_km.xyz), 1.0e-6);
    let sun_cos = dot(up, frame.sun_dir.xyz);
    let sun_sin = sqrt(max(1.0 - sun_cos * sun_cos, 0.0));

    let params = skyview_uv_to_params(uv, r);
    let view_cos = params.view_zenith_cos;
    let view_sin = sqrt(max(1.0 - view_cos * view_cos, 0.0));
    let light_view = params.light_view_cos;
    let dir = vec3<f32>(view_sin * light_view, view_sin * sqrt(max(1.0 - light_view * light_view, 0.0)), view_cos);
    let sun = vec3<f32>(sun_sin, 0.0, sun_cos);
    let pos = vec3<f32>(0.0, 0.0, r);

    let t_bottom = ray_sphere_nearest(pos, dir, BOTTOM_KM);
    var t_max = ray_sphere_far(pos, dir, TOP_KM);
    if (t_bottom > 0.0) {
        t_max = t_bottom;
    }
    let march = integrate_sky(pos, dir, 0.0, t_max, sun, frame.sun_dir.w, 40, 1, transmittance_lut, multiscat_lut, samp);
    textureStore(out_lut, vec2<i32>(id.xy), vec4<f32>(march.luminance, 1.0));
}
