// Rendu de l'atmosphère (lot R2) : un triangle plein écran borné par le ciseau de l'empreinte de l'atmosphère. Pour chaque
// pixel, le rayon de vue est intégré pas à pas dans la coquille atmosphérique (Hillaire 2020 §6) avec la table de
// transmittance (Soleil et trajet) et la table de diffusion multiple ; le segment s'arrête à la géométrie opaque la plus
// proche (profondeur : le sol de la planète, la Lune devant le limbe). La table de vue du ciel et le volume de
// perspective aérienne de l'article ne sont pas portés : le rayon est intégré directement pour tous les pixels (coût
// mesuré, rapport R2), ce qui est exact aussi depuis l'espace où ces tables ne valent plus.
//
// Sortie : image de la scène (copie de la cible HDR) x transmittance du trajet + diffusion x éclairement solaire. La
// transmittance du Soleil jusqu'au sol (rougissement du terminateur) et l'éclairement du sol par le ciel sont déjà dans la
// radiance du sol écrite par la passe `planets` (table d'éclairement du sol) : le fond n'est atténué ici que par le trajet.

struct View {
    tan_half: vec2<f32>,
    near: f32,
    pad: f32,
    viewport_px: vec2<f32>,
    pad2: vec2<f32>,
};

struct Draw {
    // Centre de la planète (m, repère vue) ; échelle d'affichage (rayon affiché / rayon réel, EF-12).
    center: vec3<f32>,
    scale: f32,
    // Direction du Soleil (repère vue, unitaire) ; éclairement solaire x pré-exposition.
    sun_dir: vec3<f32>,
    sun_e: f32,
};

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<uniform> atmo: Atmosphere;
@group(0) @binding(2) var<uniform> draw: Draw;
@group(0) @binding(3) var scene: texture_2d<f32>;
@group(0) @binding(4) var depth_tex: texture_depth_2d;
@group(0) @binding(5) var transmittance_lut: texture_2d<f32>;
@group(0) @binding(6) var multi_lut: texture_2d<f32>;
@group(0) @binding(7) var lut_sampler: sampler;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let x = f32((index << 1u) & 2u);
    let y = f32(index & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

fn transmittance_at(r: f32, mu: f32) -> vec3<f32> {
    let uv = texel_uv(transmittance_uv(atmo, r, mu), TRANSMITTANCE_SIZE);
    return textureSampleLevel(transmittance_lut, lut_sampler, uv, 0.0).rgb;
}

fn multi_scattering_at(r: f32, mu_s: f32) -> vec3<f32> {
    let uv = vec2<f32>(mu_s * 0.5 + 0.5, clamp((r - atmo.ground_radius) / (atmo.top_radius - atmo.ground_radius), 0.0, 1.0));
    return textureSampleLevel(multi_lut, lut_sampler, texel_uv(uv, vec2<f32>(MULTI_SCATTERING_SIZE)), 0.0).rgb;
}

// Intégrale du rayon sur [a, b] (m le long du rayon) avec `count` pas, resserrés du côté `dense_at_a` (altitude plus
// basse). Accumule la diffusion `luminance` et le facteur `throughput` (transmittance déjà parcourue).
fn march(
    ray: vec3<f32>, a: f32, b: f32, dense_at_a: bool, count: i32, unit_m: f32,
    luminance: ptr<function, vec3<f32>>, throughput: ptr<function, vec3<f32>>,
) {
    let cos_view_sun = dot(ray, draw.sun_dir);
    let phase_r = rayleigh_phase(cos_view_sun);
    let phase_m = mie_phase(atmo.mie_g, cos_view_sun);
    for (var i = 0; i < count; i++) {
        // Bornes du sous-intervalle : répartition quadratique (dense du côté choisi).
        let u0 = f32(i) / f32(count);
        let u1 = f32(i + 1) / f32(count);
        var t0 = a + (b - a) * u0 * u0;
        var t1 = a + (b - a) * u1 * u1;
        if (!dense_at_a) {
            t0 = b - (b - a) * (1.0 - u0) * (1.0 - u0);
            t1 = b - (b - a) * (1.0 - u1) * (1.0 - u1);
        }
        let dt_km = abs(t1 - t0) / unit_m;
        let tm = 0.5 * (t0 + t1);
        let p = (ray * tm - draw.center) / unit_m; // km, relatif au centre, échelle réelle
        let r = length(p);
        let h = r - atmo.ground_radius;
        let up = p / r;
        let mu_s = dot(up, draw.sun_dir);
        let sigma_s = scattering_total(atmo, h);
        let sigma_t = extinction(atmo, h);
        var sun_t = vec3<f32>(0.0);
        if (!hits_ground(atmo, r, mu_s)) {
            sun_t = transmittance_at(r, mu_s);
        }
        let rayleigh = atmo.rayleigh_scattering * exp(-h / atmo.rayleigh_scale_h) * phase_r;
        let mie = atmo.mie_scattering * exp(-h / atmo.mie_scale_h) * phase_m;
        let source = sun_t * (rayleigh + mie) + multi_scattering_at(r, mu_s) * sigma_s;
        let step_t = exp(-sigma_t * dt_km);
        let inv_t = vec3<f32>(1.0) / max(sigma_t, vec3<f32>(1.0e-9));
        *luminance += *throughput * (source - source * step_t) * inv_t;
        *throughput *= step_t;
    }
}

@fragment
fn fs_main(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let pix = vec2<i32>(frag.xy);
    let background = textureLoad(scene, pix, 0);
    let ndc = vec2<f32>(frag.x / view.viewport_px.x * 2.0 - 1.0, 1.0 - frag.y / view.viewport_px.y * 2.0);
    let ray = normalize(vec3<f32>(ndc * view.tan_half, -1.0));
    let unit_m = 1000.0 * draw.scale;
    let top_m = atmo.top_radius * unit_m;

    // Intersection avec la coquille externe (distance perpendiculaire par soustraction vectorielle : stable en f32).
    let along = dot(draw.center, ray);
    let perp = draw.center - along * ray;
    let h2 = top_m * top_m - dot(perp, perp);
    if (h2 <= 0.0) {
        return background;
    }
    let half_chord = sqrt(h2);
    let t_in = max(along - half_chord, 0.0);
    let t_top = along + half_chord;
    if (t_top <= 0.0) {
        return background;
    }
    // Géométrie opaque : profondeur reverse-Z, 0 = ciel.
    let depth = textureLoad(depth_tex, pix, 0);
    var t_geom = 3.0e38;
    if (depth > 0.0) {
        t_geom = (view.near / depth) / (-ray.z);
    }
    let t_end = min(t_top, t_geom);
    if (t_end <= t_in) {
        return background;
    }

    var luminance = vec3<f32>(0.0);
    var throughput = vec3<f32>(1.0);
    // Point de plus grande approche du centre : sépare un segment descendant d'un segment montant (altitude monotone).
    let t_c = clamp(along, t_in, t_end);
    if (t_c > t_in + 1.0 && t_c < t_end - 1.0) {
        march(ray, t_in, t_c, false, 24, unit_m, &luminance, &throughput);
        march(ray, t_c, t_end, true, 24, unit_m, &luminance, &throughput);
    } else {
        // Une seule branche, dense du côté de plus basse altitude : fin du segment si on descend (along > t_in), début sinon.
        let dense_at_start = along < t_in;
        march(ray, t_in, t_end, dense_at_start, 48, unit_m, &luminance, &throughput);
    }

    let colour = background.rgb * throughput + luminance * draw.sun_e;
    return vec4<f32>(colour, background.a);
}
