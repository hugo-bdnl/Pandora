// Génère la LUT de diffusion multiple (32 x 32) de Hillaire 2020 (§ 5.2) : pour chaque (cos zénith solaire, altitude),
// luminance isotrope Psi_ms = L2 / (1 - f_ms) où L2 est la luminance moyenne de 2e ordre (64 directions sur la
// sphère, 20 pas par rayon, rebond sur le sol inclus, éclairement solaire unitaire) et f_ms la fraction d'énergie
// rediffusée par rebond. Au rendu : source de diffusion multiple = E * Psi_ms * sigma_s.

@group(0) @binding(0) var transmittance_lut: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var out_lut: texture_storage_2d<rgba16float, write>;

const DIRECTIONS_SQRT: i32 = 8;
const STEPS: i32 = 20;

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= 32u || id.y >= 32u) {
        return;
    }
    let uv = vec2<f32>(id.xy) / (MULTISCAT_SIZE - 1.0);
    let sun_cos = uv.x * 2.0 - 1.0;
    let r = BOTTOM_KM + uv.y * (TOP_KM - BOTTOM_KM);
    let pos = vec3<f32>(0.0, 0.0, r);
    let sun = vec3<f32>(sqrt(max(1.0 - sun_cos * sun_cos, 0.0)), 0.0, sun_cos);

    var second_order = vec3<f32>(0.0);
    var fms = vec3<f32>(0.0);
    let count = f32(DIRECTIONS_SQRT * DIRECTIONS_SQRT);
    for (var a = 0; a < DIRECTIONS_SQRT; a = a + 1) {
        for (var b = 0; b < DIRECTIONS_SQRT; b = b + 1) {
            let u = (f32(a) + 0.5) / f32(DIRECTIONS_SQRT);
            let v = (f32(b) + 0.5) / f32(DIRECTIONS_SQRT);
            let theta = 2.0 * PI * u;
            let cos_phi = 1.0 - 2.0 * v;
            let sin_phi = sqrt(max(1.0 - cos_phi * cos_phi, 0.0));
            let dir = vec3<f32>(cos(theta) * sin_phi, sin(theta) * sin_phi, cos_phi);

            let t_bottom = ray_sphere_nearest(pos, dir, BOTTOM_KM);
            var t_max = ray_sphere_far(pos, dir, TOP_KM);
            var hit_ground = false;
            if (t_bottom > 0.0) {
                t_max = t_bottom;
                hit_ground = true;
            }
            let dt = t_max / f32(STEPS);
            var radiance = vec3<f32>(0.0);
            var transfer = vec3<f32>(0.0);
            var throughput = vec3<f32>(1.0);
            for (var i = 0; i < STEPS; i = i + 1) {
                let p = pos + dir * (dt * (f32(i) + 0.5));
                let rr = max(length(p), BOTTOM_KM);
                let medium = sample_medium(rr - BOTTOM_KM);
                let step_t = exp(-medium.extinction * dt);
                let sun_cos_p = dot(p / rr, sun);
                var visible = 1.0;
                if (ray_sphere_nearest(p, sun, BOTTOM_KM) > 0.0) {
                    visible = 0.0;
                }
                let sun_t = lookup_transmittance(transmittance_lut, samp, rr, sun_cos_p);
                // Phase isotrope (1 / 4 pi), éclairement solaire unitaire.
                let s = visible * sun_t * medium.scattering / (4.0 * PI);
                radiance = radiance + throughput * (s - s * step_t) / medium.extinction;
                transfer = transfer + throughput * (medium.scattering - medium.scattering * step_t) / medium.extinction;
                throughput = throughput * step_t;
            }
            if (hit_ground) {
                let ground = pos + dir * t_bottom;
                let normal = normalize(ground);
                let cos_n = max(dot(normal, sun), 0.0);
                if (cos_n > 0.0) {
                    let sun_t = lookup_transmittance(transmittance_lut, samp, BOTTOM_KM, cos_n);
                    radiance = radiance + throughput * sun_t * cos_n * GROUND_ALBEDO / PI;
                }
            }
            second_order = second_order + radiance;
            fms = fms + transfer;
        }
    }
    second_order = second_order / count;
    fms = fms / count;
    let psi = second_order / (vec3<f32>(1.0) - fms);
    textureStore(out_lut, vec2<i32>(id.xy), vec4<f32>(psi, 1.0));
}
