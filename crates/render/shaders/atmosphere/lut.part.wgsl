// Tables de l'atmosphère (calculées une fois, à la création) : transmittance (256 x 64), diffusion multiple (32 x 32)
// (Hillaire 2020 §4 et §5) et éclairement du sol (128 x 1, voir `ground_illumination`).

@group(0) @binding(0) var<uniform> atmo: Atmosphere;
@group(0) @binding(1) var transmittance_out: texture_storage_2d<rgba16float, write>;
@group(0) @binding(2) var multi_out: texture_storage_2d<rgba16float, write>;
@group(0) @binding(3) var transmittance_in: texture_2d<f32>;
@group(0) @binding(4) var lut_sampler: sampler;
@group(0) @binding(5) var ground_out: texture_storage_2d<rgba16float, write>;
@group(0) @binding(6) var multi_in: texture_2d<f32>;

const TRANSMITTANCE_STEPS: i32 = 64;

@compute @workgroup_size(8, 8)
fn transmittance(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= 256u || gid.y >= 64u) {
        return;
    }
    let uv = vec2<f32>(f32(gid.x), f32(gid.y)) / (TRANSMITTANCE_SIZE - vec2<f32>(1.0));
    let rm = transmittance_params(atmo, uv);
    let r = rm.x;
    let mu = rm.y;
    let length_km = distance_to_top(atmo, r, mu);
    let dt = length_km / f32(TRANSMITTANCE_STEPS);
    var optical_depth = vec3<f32>(0.0);
    for (var i = 0; i < TRANSMITTANCE_STEPS; i++) {
        let s = (f32(i) + 0.5) * dt;
        let rs = sqrt(r * r + s * s + 2.0 * r * mu * s);
        optical_depth += extinction(atmo, rs - atmo.ground_radius) * dt;
    }
    textureStore(transmittance_out, vec2<i32>(gid.xy), vec4<f32>(exp(-optical_depth), 1.0));
}

fn sun_transmittance_lut(r: f32, mu: f32) -> vec3<f32> {
    let uv = texel_uv(transmittance_uv(atmo, r, mu), TRANSMITTANCE_SIZE);
    return textureSampleLevel(transmittance_in, lut_sampler, uv, 0.0).rgb;
}

const MS_DIRECTIONS: u32 = 64u;
const MS_STEPS: i32 = 20;

var<workgroup> shared_l2: array<vec3<f32>, 64>;
var<workgroup> shared_fms: array<vec3<f32>, 64>;

// Diffusion multiple (Hillaire §5) : pour un point (altitude, cosinus zénithal du Soleil), 64 directions uniformes sur la
// sphère ; chacune intègre la diffusion d'ordre 2 avec une phase isotrope (L2) et le facteur de transfert f_ms. La
// série géométrique des ordres supérieurs donne Psi_ms = L2 / (1 - f_ms) (éq. 8-9).
@compute @workgroup_size(64)
fn multi_scattering(@builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let uv = vec2<f32>(f32(wg.x), f32(wg.y)) / (vec2<f32>(MULTI_SCATTERING_SIZE) - vec2<f32>(1.0));
    let mu_s = uv.x * 2.0 - 1.0;
    let h = uv.y * (atmo.top_radius - atmo.ground_radius);
    let r = max(atmo.ground_radius + h, atmo.ground_radius + 0.001);
    let sun = vec3<f32>(sqrt(max(0.0, 1.0 - mu_s * mu_s)), mu_s, 0.0);
    let origin = vec3<f32>(0.0, r, 0.0);

    // Direction i d'une spirale de Fibonacci sur la sphère.
    let golden = 2.39996323;
    let z = 1.0 - (2.0 * f32(li) + 1.0) / f32(MS_DIRECTIONS);
    let rho = sqrt(max(0.0, 1.0 - z * z));
    let dir = vec3<f32>(rho * cos(golden * f32(li)), z, rho * sin(golden * f32(li)));

    let mu = dir.y;
    let to_ground = hits_ground(atmo, r, mu);
    var length_km = distance_to_top(atmo, r, mu);
    if (to_ground) {
        let disc = r * r * (mu * mu - 1.0) + atmo.ground_radius * atmo.ground_radius;
        length_km = max(0.0, -r * mu - sqrt(max(disc, 0.0)));
    }
    let dt = length_km / f32(MS_STEPS);
    var l2 = vec3<f32>(0.0);
    var fms = vec3<f32>(0.0);
    var throughput = vec3<f32>(1.0);
    for (var i = 0; i < MS_STEPS; i++) {
        let s = (f32(i) + 0.5) * dt;
        let p = origin + dir * s;
        let rs = length(p);
        let hs = rs - atmo.ground_radius;
        let sigma_s = scattering_total(atmo, hs);
        let sigma_t = extinction(atmo, hs);
        let step_t = exp(-sigma_t * dt);
        let mu_ss = dot(p / rs, sun);
        var sun_t = vec3<f32>(0.0);
        if (!hits_ground(atmo, rs, mu_ss)) {
            sun_t = sun_transmittance_lut(rs, mu_ss);
        }
        // Intégrale analytique sur le pas (éq. 6) de la diffusion isotrope d'un éclairement solaire unitaire.
        let s_l2 = sun_t * sigma_s * (1.0 / (4.0 * PI));
        let s_fms = sigma_s;
        let inv_t = vec3<f32>(1.0) / max(sigma_t, vec3<f32>(1.0e-9));
        l2 += throughput * (s_l2 - s_l2 * step_t) * inv_t;
        fms += throughput * (s_fms - s_fms * step_t) * inv_t;
        throughput *= step_t;
    }
    if (to_ground) {
        // Réflexion lambertienne du sol éclairé par le Soleil.
        let p = origin + dir * length_km;
        let n = p / length(p);
        let mu_g = dot(n, sun);
        if (mu_g > 0.0) {
            let sun_t = sun_transmittance_lut(atmo.ground_radius, mu_g);
            l2 += throughput * sun_t * mu_g * atmo.ground_albedo / PI;
        }
    }
    shared_l2[li] = l2;
    shared_fms[li] = fms;
    workgroupBarrier();
    if (li == 0u) {
        var sum_l2 = vec3<f32>(0.0);
        var sum_fms = vec3<f32>(0.0);
        for (var k = 0u; k < MS_DIRECTIONS; k++) {
            sum_l2 += shared_l2[k];
            sum_fms += shared_fms[k];
        }
        // Chaque direction pèse 4 pi / N, la phase isotrope vaut 1 / (4 pi) : poids 1 / N.
        let l2_mean = sum_l2 / f32(MS_DIRECTIONS);
        let f_mean = sum_fms / f32(MS_DIRECTIONS);
        let psi = l2_mean / (vec3<f32>(1.0) - f_mean);
        textureStore(multi_out, vec2<i32>(wg.xy), vec4<f32>(psi, 1.0));
    }
}

const GROUND_SIZE: f32 = 128.0;
const GROUND_DIRECTIONS: u32 = 256u;
const GROUND_STEPS: i32 = 24;

fn multi_lut_at(r: f32, mu_s: f32) -> vec3<f32> {
    let uv = vec2<f32>(mu_s * 0.5 + 0.5, clamp((r - atmo.ground_radius) / (atmo.top_radius - atmo.ground_radius), 0.0, 1.0));
    return textureSampleLevel(multi_in, lut_sampler, texel_uv(uv, vec2<f32>(MULTI_SCATTERING_SIZE)), 0.0).rgb;
}

var<workgroup> shared_sky: array<vec3<f32>, 64>;

// Éclairement du sol (Hillaire 2020, `hillaire-2020`, appliqué au sol : l'article n'en donne pas de table, c'est la même
// intégrale que la vue du ciel, prise sur l'hémisphère) : pour chaque cosinus zénithal du Soleil (texel i : centre
// -1 + 2 (i + 0,5) / 128), facteur S tel que la luminance d'une surface lambertienne d'albédo rho au niveau du sol vaut
// rho / pi x E_soleil x S. S = max(mu_s, 0) T_soleil(sol, mu_s) (éclairement direct) + pi <L> (éclairement par le ciel : 256
// directions pondérées par le cosinus sur l'hémisphère, chacune intégrée à pas quadratiques comme la passe de rendu,
// diffusion simple + diffusion multiple de la table de Hillaire). Les lumières du ciel et du Soleil sont RVB.
@compute @workgroup_size(64)
fn ground_illumination(@builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let mu_s = -1.0 + 2.0 * (f32(wg.x) + 0.5) / GROUND_SIZE;
    let sun = vec3<f32>(sqrt(max(0.0, 1.0 - mu_s * mu_s)), mu_s, 0.0);
    let r = atmo.ground_radius + 0.001;
    let origin = vec3<f32>(0.0, r, 0.0);
    let golden = 2.39996323;
    var sum = vec3<f32>(0.0);
    for (var j = 0u; j < GROUND_DIRECTIONS / 64u; j++) {
        let idx = li + 64u * j;
        // Hémisphère, pondération par le cosinus : cos(theta) = sqrt(1 - u), azimut en spirale d'or.
        let cos_t = sqrt(1.0 - (f32(idx) + 0.5) / f32(GROUND_DIRECTIONS));
        let sin_t = sqrt(max(0.0, 1.0 - cos_t * cos_t));
        let dir = vec3<f32>(sin_t * cos(golden * f32(idx)), cos_t, sin_t * sin(golden * f32(idx)));
        let length_km = distance_to_top(atmo, r, dir.y);
        let phase_r = rayleigh_phase(dot(dir, sun));
        let phase_m = mie_phase(atmo.mie_g, dot(dir, sun));
        var l = vec3<f32>(0.0);
        var throughput = vec3<f32>(1.0);
        for (var i = 0; i < GROUND_STEPS; i++) {
            let u0 = f32(i) / f32(GROUND_STEPS);
            let u1 = f32(i + 1) / f32(GROUND_STEPS);
            let t0 = length_km * u0 * u0;
            let t1 = length_km * u1 * u1;
            let dt = t1 - t0;
            let p = origin + dir * (0.5 * (t0 + t1));
            let rs = length(p);
            let hs = rs - atmo.ground_radius;
            let mu_ss = dot(p / rs, sun);
            var sun_t = vec3<f32>(0.0);
            if (!hits_ground(atmo, rs, mu_ss)) {
                sun_t = sun_transmittance_lut(rs, mu_ss);
            }
            let sigma_s = scattering_total(atmo, hs);
            let sigma_t = extinction(atmo, hs);
            let rayleigh = atmo.rayleigh_scattering * exp(-hs / atmo.rayleigh_scale_h) * phase_r;
            let mie = atmo.mie_scattering * exp(-hs / atmo.mie_scale_h) * phase_m;
            let source = sun_t * (rayleigh + mie) + multi_lut_at(rs, mu_ss) * sigma_s;
            let step_t = exp(-sigma_t * dt);
            let inv_t = vec3<f32>(1.0) / max(sigma_t, vec3<f32>(1.0e-9));
            l += throughput * (source - source * step_t) * inv_t;
            throughput *= step_t;
        }
        sum += l;
    }
    shared_sky[li] = sum;
    workgroupBarrier();
    if (li == 0u) {
        var total = vec3<f32>(0.0);
        for (var k = 0u; k < 64u; k++) {
            total += shared_sky[k];
        }
        let sky = PI * total / f32(GROUND_DIRECTIONS);
        var direct = vec3<f32>(0.0);
        if (mu_s > 0.0) {
            direct = mu_s * sun_transmittance_lut(atmo.ground_radius, mu_s);
        }
        textureStore(ground_out, vec2<i32>(i32(wg.x), 0), vec4<f32>(direct + sky, 1.0));
    }
}
