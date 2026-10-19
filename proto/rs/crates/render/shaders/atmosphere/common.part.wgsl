// Atmosphère de Hillaire 2020 : fonctions communes (unités : km). Préfixé par le préambule de constantes généré par
// `AtmosphereParams::wgsl_prelude` (BOTTOM_KM, TOP_KM, RAYLEIGH_*, MIE_*, OZONE_*, GROUND_ALBEDO, AP_*).
// Source : S. Hillaire, EGSR 2020, et https://github.com/sebh/UnrealEngineSkyAtmosphere (MIT). Paramétrisations des
// LUT : Bruneton & Neyret 2008 / Bruneton 2017 pour la transmittance, Hillaire 2020 pour le ciel (sky-view).

const PI: f32 = 3.14159265358979;
const TRANSMITTANCE_SIZE: vec2<f32> = vec2<f32>(256.0, 64.0);
const MULTISCAT_SIZE: f32 = 32.0;
const SKYVIEW_SIZE: vec2<f32> = vec2<f32>(192.0, 108.0);
const IRRADIANCE_SIZE: f32 = 64.0;

struct FrameUniform {
    // Colonnes de la rotation vue -> monde (r, u, -f), en repère ICRF.
    view_to_world0: vec4<f32>,
    view_to_world1: vec4<f32>,
    view_to_world2: vec4<f32>,
    // xyz : position de la caméra relative au centre de la planète (km) ; w : plan proche (m).
    cam_pos_km: vec4<f32>,
    // xyz : direction unitaire vers le Soleil ; w : éclairement solaire au niveau de la planète.
    sun_dir: vec4<f32>,
    // x, y : tangentes du demi-champ horizontal et vertical ; z, w : largeur et hauteur de l'écran (px).
    proj: vec4<f32>,
    // x : 1 si l'atmosphère est active pour cette frame, 0 sinon ; yzw : réservé.
    misc: vec4<f32>,
};

struct Medium {
    scattering: vec3<f32>,
    extinction: vec3<f32>,
    rayleigh: vec3<f32>,
    mie: f32,
};

fn sample_medium(h_km: f32) -> Medium {
    let h = max(h_km, 0.0);
    let density_rayleigh = exp(-h * RAYLEIGH_SCALE_INV);
    let density_mie = exp(-h * MIE_SCALE_INV);
    var density_ozone = 0.0;
    if (h < 25.0) {
        density_ozone = h / 15.0 - 2.0 / 3.0;
    } else {
        density_ozone = 8.0 / 3.0 - h / 15.0;
    }
    density_ozone = clamp(density_ozone, 0.0, 1.0);
    let rayleigh = RAYLEIGH_SCATTERING * density_rayleigh;
    let mie = MIE_SCATTERING * density_mie;
    let extinction = rayleigh + vec3<f32>(MIE_EXTINCTION * density_mie) + OZONE_ABSORPTION * density_ozone;
    return Medium(rayleigh + vec3<f32>(mie), extinction, rayleigh, mie);
}

fn rayleigh_phase(cos_theta: f32) -> f32 {
    return 3.0 / (16.0 * PI) * (1.0 + cos_theta * cos_theta);
}

// Cornette & Shanks 1992 (variante normalisée utilisée par la référence de Hillaire).
fn cornette_shanks_phase(g: f32, cos_theta: f32) -> f32 {
    let k = 3.0 / (8.0 * PI) * (1.0 - g * g) / (2.0 + g * g);
    return k * (1.0 + cos_theta * cos_theta) / pow(1.0 + g * g - 2.0 * g * cos_theta, 1.5);
}

// Plus proche intersection positive d'une sphère centrée à l'origine, -1 si aucune.
fn ray_sphere_nearest(pos: vec3<f32>, dir: vec3<f32>, radius: f32) -> f32 {
    let b = dot(pos, dir);
    let r = length(pos);
    let c = (r - radius) * (r + radius); // stable près de la surface
    let disc = b * b - c;
    if (disc < 0.0) {
        return -1.0;
    }
    let s = sqrt(disc);
    let t0 = -b - s;
    if (t0 >= 0.0) {
        return t0;
    }
    let t1 = -b + s;
    if (t1 > 0.0) {
        return t1;
    }
    return -1.0;
}

// Intersection de sortie (la plus lointaine) ; -1 si aucune.
fn ray_sphere_far(pos: vec3<f32>, dir: vec3<f32>, radius: f32) -> f32 {
    let b = dot(pos, dir);
    let r = length(pos);
    let c = (r - radius) * (r + radius);
    let disc = b * b - c;
    if (disc < 0.0) {
        return -1.0;
    }
    return -b + sqrt(disc);
}

// Direction de même azimut que `dir`, au-dessus de l'horizon vu de `pos` de `above_horizon_rad` (rad) :
// limite des rayons qui ne touchent plus le sol (valable aussi hors de l'atmosphère). Retourne `dir` si le rayon est
// vertical (azimut indéfini). Sert à lire le ciel derrière un pixel de bord de la planète.
fn grazing_direction(pos: vec3<f32>, dir: vec3<f32>, above_horizon_rad: f32) -> vec3<f32> {
    let r = length(pos);
    let up = pos / r;
    let horizontal = dir - up * dot(dir, up);
    let len = length(horizontal);
    if (len < 1.0e-4) {
        return dir;
    }
    let ratio = min(BOTTOM_KM / r, 1.0);
    let mu_horizon = -sqrt(max(1.0 - ratio * ratio, 0.0));
    let sin_horizon = sqrt(max(1.0 - mu_horizon * mu_horizon, 0.0));
    // Cosinus de l'angle zénithal : horizon + `above_horizon_rad`, pour que le rayon ne touche pas le sol.
    let mu = mu_horizon + above_horizon_rad * sin_horizon;
    return normalize(up * mu + horizontal / len * sqrt(max(1.0 - mu * mu, 0.0)));
}

// ---------------------------------------------------------------- LUT de transmittance (256 x 64)

fn transmittance_params_to_uv(r: f32, mu: f32) -> vec2<f32> {
    let h = sqrt(max(TOP_KM * TOP_KM - BOTTOM_KM * BOTTOM_KM, 0.0));
    let rho = sqrt(max(r * r - BOTTOM_KM * BOTTOM_KM, 0.0));
    let disc = r * r * (mu * mu - 1.0) + TOP_KM * TOP_KM;
    let d = max(0.0, -r * mu + sqrt(max(disc, 0.0)));
    let d_min = TOP_KM - r;
    let d_max = rho + h;
    let x_mu = (d - d_min) / max(d_max - d_min, 1.0e-6);
    let x_r = rho / h;
    return clamp(vec2<f32>(x_mu, x_r), vec2<f32>(0.0), vec2<f32>(1.0));
}

// uv au centre des texels (texel i <-> uv (i + 0.5) / taille) ; les lectures utilisent la même convention.
fn transmittance_uv_to_params(uv: vec2<f32>) -> vec2<f32> {
    let h = sqrt(max(TOP_KM * TOP_KM - BOTTOM_KM * BOTTOM_KM, 0.0));
    let rho = h * uv.y;
    let r = sqrt(rho * rho + BOTTOM_KM * BOTTOM_KM);
    let d_min = TOP_KM - r;
    let d_max = rho + h;
    let d = d_min + uv.x * (d_max - d_min);
    var mu = 1.0;
    if (d > 0.0) {
        mu = (h * h - rho * rho - d * d) / (2.0 * r * d);
    }
    return vec2<f32>(r, clamp(mu, -1.0, 1.0));
}

fn lookup_transmittance(lut: texture_2d<f32>, samp: sampler, r: f32, mu: f32) -> vec3<f32> {
    let uv = transmittance_params_to_uv(r, mu);
    // Étirement du domaine [0 ; 1] sur les centres des texels extrêmes.
    let suv = (uv * (TRANSMITTANCE_SIZE - vec2<f32>(1.0)) + vec2<f32>(0.5)) / TRANSMITTANCE_SIZE;
    return textureSampleLevel(lut, samp, suv, 0.0).rgb;
}

// ---------------------------------------------------------------- LUT de diffusion multiple (32 x 32)

fn lookup_multiscat(lut: texture_2d<f32>, samp: sampler, r: f32, sun_cos: f32) -> vec3<f32> {
    let uv = vec2<f32>(
        clamp(sun_cos * 0.5 + 0.5, 0.0, 1.0),
        clamp((r - BOTTOM_KM) / (TOP_KM - BOTTOM_KM), 0.0, 1.0),
    );
    let suv = (uv * (MULTISCAT_SIZE - 1.0) + vec2<f32>(0.5)) / MULTISCAT_SIZE;
    return textureSampleLevel(lut, samp, suv, 0.0).rgb;
}

// ---------------------------------------------------------------- intégration de la luminance diffusée

struct March {
    luminance: vec3<f32>,
    transmittance: vec3<f32>,
};

// Frontière normalisée du segment k / steps : `refine` 0 = segments égaux, 1 = segments plus fins près du début,
// 2 = plus fins près de la fin (profil quadratique). Sert à resserrer l'échantillonnage vers le point de plus
// grande densité (proche du sol) sans changer la méthode d'intégration.
fn segment_boundary(x: f32, refine: i32) -> f32 {
    if (refine == 1) {
        return x * x;
    }
    if (refine == 2) {
        return 1.0 - (1.0 - x) * (1.0 - x);
    }
    return x;
}

// Intègre la diffusion simple (soleil, ombre de la planète, transmittance LUT) et la diffusion multiple (LUT)
// sur [t_start ; t_end] le long du rayon (pos, dir). Échantillons au milieu des segments. Le rebond sur le sol
// n'est PAS ajouté ici (la planète est dessinée et éclairée par sa propre passe).
fn integrate_sky(
    pos: vec3<f32>,
    dir: vec3<f32>,
    t_start: f32,
    t_end: f32,
    sun_dir: vec3<f32>,
    sun_e: f32,
    steps: i32,
    refine: i32,
    transmittance_lut: texture_2d<f32>,
    multiscat_lut: texture_2d<f32>,
    samp: sampler,
) -> March {
    var luminance = vec3<f32>(0.0);
    var throughput = vec3<f32>(1.0);
    let length_km = max(t_end - t_start, 0.0);
    let cos_vs = dot(dir, sun_dir);
    let phase_r = rayleigh_phase(cos_vs);
    let phase_m = cornette_shanks_phase(MIE_G, cos_vs);
    for (var i = 0; i < steps; i = i + 1) {
        let x0 = segment_boundary(f32(i) / f32(steps), refine);
        let x1 = segment_boundary(f32(i + 1) / f32(steps), refine);
        let dt = (x1 - x0) * length_km;
        let t = t_start + (x0 + x1) * 0.5 * length_km;
        let p = pos + dir * t;
        let r = max(length(p), BOTTOM_KM);
        let up = p / r;
        let medium = sample_medium(r - BOTTOM_KM);
        let step_t = exp(-medium.extinction * dt);

        let sun_cos = dot(up, sun_dir);
        var sun_visible = 1.0;
        if (ray_sphere_nearest(p, sun_dir, BOTTOM_KM) > 0.0) {
            sun_visible = 0.0;
        }
        let sun_t = lookup_transmittance(transmittance_lut, samp, r, sun_cos);
        let ms = lookup_multiscat(multiscat_lut, samp, r, sun_cos);
        let scattered = sun_e * (sun_visible * sun_t * (medium.rayleigh * phase_r + vec3<f32>(medium.mie * phase_m))
            + ms * medium.scattering);
        // Intégrale analytique de la source constante sur le segment (Hillaire 2020, éq. 6).
        let s_int = (scattered - scattered * step_t) / medium.extinction;
        luminance = luminance + throughput * s_int;
        throughput = throughput * step_t;
    }
    return March(luminance, throughput);
}

// ---------------------------------------------------------------- LUT du ciel (sky-view, 192 x 108)

struct SkyParams {
    view_zenith_cos: f32,
    light_view_cos: f32,
};

fn skyview_uv_to_params(uv: vec2<f32>, r: f32) -> SkyParams {
    let v_horizon = sqrt(max(r * r - BOTTOM_KM * BOTTOM_KM, 0.0));
    let beta = acos(clamp(v_horizon / r, -1.0, 1.0));
    let zenith_horizon_angle = PI - beta;
    var view_zenith_cos = 0.0;
    if (uv.y < 0.5) {
        var coord = 1.0 - 2.0 * uv.y;
        coord = 1.0 - coord * coord;
        view_zenith_cos = cos(zenith_horizon_angle * coord);
    } else {
        let coord = uv.y * 2.0 - 1.0;
        view_zenith_cos = cos(zenith_horizon_angle + beta * coord * coord);
    }
    let light_view_cos = 1.0 - 2.0 * uv.x * uv.x;
    return SkyParams(view_zenith_cos, light_view_cos);
}

fn skyview_params_to_uv(r: f32, view_zenith_cos: f32, light_view_cos: f32) -> vec2<f32> {
    let v_horizon = sqrt(max(r * r - BOTTOM_KM * BOTTOM_KM, 0.0));
    let beta = acos(clamp(v_horizon / r, -1.0, 1.0));
    let zenith_horizon_angle = PI - beta;
    let view_zenith_angle = acos(clamp(view_zenith_cos, -1.0, 1.0));
    var v = 0.0;
    if (view_zenith_angle < zenith_horizon_angle) {
        let coord = view_zenith_angle / zenith_horizon_angle;
        v = (1.0 - sqrt(max(1.0 - coord, 0.0))) * 0.5;
    } else {
        let coord = (view_zenith_angle - zenith_horizon_angle) / max(beta, 1.0e-6);
        v = 0.5 + 0.5 * sqrt(clamp(coord, 0.0, 1.0));
    }
    let u = sqrt(clamp((1.0 - light_view_cos) * 0.5, 0.0, 1.0));
    return vec2<f32>(u, v);
}

fn lookup_skyview(lut: texture_2d<f32>, samp: sampler, r: f32, view_zenith_cos: f32, light_view_cos: f32) -> vec3<f32> {
    let uv = skyview_params_to_uv(r, view_zenith_cos, light_view_cos);
    let suv = (uv * (SKYVIEW_SIZE - vec2<f32>(1.0)) + vec2<f32>(0.5)) / SKYVIEW_SIZE;
    return textureSampleLevel(lut, samp, suv, 0.0).rgb;
}

// ---------------------------------------------------------------- rayons de la caméra

fn view_ray(uv: vec2<f32>, f: FrameUniform) -> vec3<f32> {
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let d = vec3<f32>(ndc.x * f.proj.x, ndc.y * f.proj.y, -1.0);
    return normalize(f.view_to_world0.xyz * d.x + f.view_to_world1.xyz * d.y + f.view_to_world2.xyz * d.z);
}
