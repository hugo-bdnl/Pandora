// Génère la LUT de transmittance (256 x 64) : exp(-profondeur optique) du point (r, mu) jusqu'au sommet de
// l'atmosphère (Bruneton 2017 ; 40 échantillons comme la référence de Hillaire). Préfixe : préambule + common.

@group(0) @binding(0) var out_lut: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= 256u || id.y >= 64u) {
        return;
    }
    // Le texel i correspond au paramètre i / (taille - 1) : les lectures étirent le domaine sur les centres.
    let uv = vec2<f32>(id.xy) / (TRANSMITTANCE_SIZE - vec2<f32>(1.0));
    let params = transmittance_uv_to_params(uv);
    let r = params.x;
    let mu = params.y;
    let pos = vec3<f32>(0.0, 0.0, r);
    let dir = vec3<f32>(sqrt(max(1.0 - mu * mu, 0.0)), 0.0, mu);
    let t_max = max(ray_sphere_far(pos, dir, TOP_KM), 0.0);
    let steps = 40;
    let dt = t_max / f32(steps);
    var optical_depth = vec3<f32>(0.0);
    for (var i = 0; i < steps; i = i + 1) {
        let p = pos + dir * (dt * (f32(i) + 0.5));
        optical_depth = optical_depth + sample_medium(length(p) - BOTTOM_KM).extinction * dt;
    }
    textureStore(out_lut, vec2<i32>(id.xy), vec4<f32>(exp(-optical_depth), 1.0));
}
