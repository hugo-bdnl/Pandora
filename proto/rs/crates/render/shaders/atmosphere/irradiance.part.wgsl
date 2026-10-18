// LUT d'éclairement du ciel au sol (64 x 1) : pour chaque cos zénith solaire, éclairement E_ciel reçu par une surface
// horizontale au niveau du sol (intégrale de la luminance du ciel, diffusion simple + multiple, sur l'hémisphère
// pondérée par cos), pour un éclairement solaire unitaire. Sert d'ambiant physique à la surface de la Terre.
// Le disque solaire direct est exclu (traité par la transmittance de l'éclairement direct).

@group(0) @binding(0) var transmittance_lut: texture_2d<f32>;
@group(0) @binding(1) var multiscat_lut: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;
@group(0) @binding(3) var out_lut: texture_storage_2d<rgba16float, write>;

const AZIMUTHS: i32 = 48;
const COSINES: i32 = 24;
const STEPS: i32 = 32;

@compute @workgroup_size(64, 1, 1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= 64u) {
        return;
    }
    let mu_s = f32(id.x) / (IRRADIANCE_SIZE - 1.0) * 2.0 - 1.0;
    let pos = vec3<f32>(0.0, 0.0, BOTTOM_KM + 0.0005);
    let sun = vec3<f32>(sqrt(max(1.0 - mu_s * mu_s, 0.0)), 0.0, mu_s);
    var irradiance = vec3<f32>(0.0);
    for (var j = 0; j < COSINES; j = j + 1) {
        let cos_theta = (f32(j) + 0.5) / f32(COSINES);
        let sin_theta = sqrt(1.0 - cos_theta * cos_theta);
        for (var k = 0; k < AZIMUTHS; k = k + 1) {
            let phi = 2.0 * PI * (f32(k) + 0.5) / f32(AZIMUTHS);
            let dir = vec3<f32>(cos(phi) * sin_theta, sin(phi) * sin_theta, cos_theta);
            let t_end = ray_sphere_far(pos, dir, TOP_KM);
            let march = integrate_sky(pos, dir, 0.0, t_end, sun, 1.0, STEPS, 1, transmittance_lut, multiscat_lut, samp);
            // Mesure sur l'hémisphère : cos(theta) d(cos theta) d(phi), échantillonnage uniforme en cos theta.
            irradiance = irradiance + march.luminance * cos_theta * (1.0 / f32(COSINES)) * (2.0 * PI / f32(AZIMUTHS));
        }
    }
    textureStore(out_lut, vec2<i32>(i32(id.x), 0), vec4<f32>(irradiance, 1.0));
}
