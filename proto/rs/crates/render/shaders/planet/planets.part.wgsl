// Corps célestes : sphères tracées par rayon, une par instance (un triangle plein écran par corps, du plus lointain
// au plus proche). Préfixe : préambule de l'atmosphère + common.part.wgsl (FrameUniform, lecture des LUT).
//
// Conventions radiométriques : l'éclairement solaire à 1 UA vaut pi, donc une surface lambertienne d'albédo 1 au
// zénith a une luminance de 1 ; l'exposition du tonemapping est fixe (1,0). Éclairement au corps : E = pi (UA / d)^2.
//
// Numérique : le centre est fourni comme (direction unitaire, distance) en f64 -> f32, ce qui évite tout carré de
// grandeur métrique (10^26 m) et conserve la précision à 2 m d'altitude : h = 1 - (R / D)^2 = (D - R)(D + R) / D^2
// est calculé en f64 sur le CPU.

struct BodyData {
    // xyz : direction unitaire caméra -> centre (monde) ; w : distance D (m).
    center_dist: vec4<f32>,
    // x : h = 1 - (R/D)^2 ; y : demi-angle du cône tangent alpha (rad) ; z : type ; w : facteur de flux (rapport des aires d'un disque gonflé, biais de couverture de bord).
    sphere: vec4<f32>,
    // xyz : direction unitaire corps -> Soleil (monde) ; w : éclairement solaire E (unités de la scène).
    sun_dir_e: vec4<f32>,
    // Lignes de la rotation monde -> repère sphère (colonnes de l'orientation sphère -> ICRF).
    rot0: vec4<f32>,
    rot1: vec4<f32>,
    rot2: vec4<f32>,
    // x : albédo (ou luminance moyenne du Soleil) ; y : normalisation de texture ; z : angle d'un pixel (rad) ;
    // w : fraction nocturne du disque vu (poids moyen des lumières de villes en éclairement moyen).
    albedo_misc: vec4<f32>,
    // x : 1 si le disque est gonflé (rayon réel sous 0,75 px) ; y : cosinus d'incidence moyen sur le disque (loi de phase
    // de Lambert, calculé sur le CPU) ; z : 1 si cet éclairement moyen remplace l'éclairement par pixel (rayon réel sous
    // 1,5 px). Au-delà, chaque pixel est éclairé localement (terminateur visible) et le flux est renormalisé par le CPU
    // (`reserved.w`, appliqué au seul éclairement direct de Lambert).
    reserved: vec4<f32>,
};

@group(0) @binding(0) var<uniform> frame: FrameUniform;
@group(0) @binding(1) var<uniform> bodies: array<BodyData, 32>;
@group(0) @binding(2) var transmittance_lut: texture_2d<f32>;
@group(0) @binding(3) var irradiance_lut: texture_2d<f32>;
@group(0) @binding(4) var lut_samp: sampler;
@group(0) @binding(5) var tex_samp: sampler;
@group(0) @binding(6) var earth_day: texture_2d<f32>;
@group(0) @binding(7) var earth_night: texture_2d<f32>;
@group(0) @binding(8) var earth_normal: texture_2d<f32>;
@group(0) @binding(9) var earth_specular: texture_2d<f32>;
@group(0) @binding(10) var moon_tex: texture_2d<f32>;
@group(0) @binding(11) var sun_tex: texture_2d<f32>;

const KIND_GENERIC: u32 = 0u;
const KIND_EARTH: u32 = 1u;
const KIND_MOON: u32 = 2u;
const KIND_SUN: u32 = 3u;

// Océan : F0 de l'eau (n = 1,33), rugosité GGX tirée de Cox & Munk (1954), vent de 6 m/s (non géré par la scène).
const OCEAN_F0: f32 = 0.02;
const OCEAN_ALPHA: f32 = 0.18;
// Réglage d'AFFICHAGE, NON PHYSIQUE (décision de l'orchestrateur, identique dans les deux variantes) : gain 0,2 sur la
// texture des lumières nocturnes, pour qu'elles restent visibles ; la luminance réelle des villes est ~10^-4 de celle
// du jour. Aucune autre grandeur de la scène n'en dépend.
const NIGHT_LIGHT_GAIN: f32 = 0.2;
// Assombrissement centre-bord linéaire du Soleil (Allen, Astrophysical Quantities ; u = 0,6 autour de 550 nm). La texture
// sun_2k.png n'en contient PAS déjà (test `sun_texture_has_no_baked_limb_darkening`), il n'est donc appliqué qu'une fois.
const SUN_LIMB_U: f32 = 0.6;
// Luminance maximale écrite (le format RGBA16F sature à 65 504).
const MAX_RADIANCE: f32 = 6.0e4;
// Demi-angle apparent du disque solaire vu de la Terre (rad), pour l'adoucissement du terminateur.
const SUN_ANGULAR_RADIUS: f32 = 0.00465;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) @interpolate(flat) index: u32,
};

@vertex
fn vs_main(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> VsOut {
    let uv = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u));
    var out: VsOut;
    out.pos = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    out.index = ii;
    return out;
}

struct FsOut {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

fn ggx_specular(n: vec3<f32>, l: vec3<f32>, v: vec3<f32>) -> f32 {
    let h = normalize(l + v);
    let n_l = max(dot(n, l), 0.0);
    let n_v = max(dot(n, v), 1.0e-4);
    let n_h = max(dot(n, h), 0.0);
    let v_h = max(dot(v, h), 0.0);
    let a2 = OCEAN_ALPHA * OCEAN_ALPHA;
    let denom = n_h * n_h * (a2 - 1.0) + 1.0;
    let d = a2 / (PI * denom * denom);
    let vis = 0.5 / (n_l * sqrt(n_v * n_v * (1.0 - a2) + a2) + n_v * sqrt(n_l * n_l * (1.0 - a2) + a2) + 1.0e-6);
    let fresnel = OCEAN_F0 + (1.0 - OCEAN_F0) * pow(1.0 - v_h, 5.0);
    return d * vis * fresnel * n_l;
}

fn lookup_irradiance(mu_s: f32) -> vec3<f32> {
    let x = clamp(mu_s * 0.5 + 0.5, 0.0, 1.0);
    let u = (x * (IRRADIANCE_SIZE - 1.0) + 0.5) / IRRADIANCE_SIZE;
    return textureSampleLevel(irradiance_lut, lut_samp, vec2<f32>(u, 0.5), 0.0).rgb;
}

@fragment
fn fs_main(in: VsOut) -> FsOut {
    let b = bodies[in.index];
    let kind = u32(b.sphere.z + 0.5);
    let pixel_angle = b.albedo_misc.z;

    // Rayon du pixel, repère monde.
    let uv = in.pos.xy / frame.proj.zw;
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let raw = vec3<f32>(ndc.x * frame.proj.x, ndc.y * frame.proj.y, -1.0);
    let raw_len = length(raw);
    let d = normalize(frame.view_to_world0.xyz * raw.x + frame.view_to_world1.xyz * raw.y + frame.view_to_world2.xyz * raw.z);

    // Test angulaire (couverture analytique du bord, sans MSAA) et intersection stable.
    let c_hat = b.center_dist.xyz;
    let dist = b.center_dist.w;
    let cos_t = dot(c_hat, d);
    let sin_t = length(cross(c_hat, d));
    let theta = atan2(sin_t, cos_t);
    let delta = theta - b.sphere.y;
    var coverage = clamp(0.5 - delta / pixel_angle, 0.0, 1.0);
    if (cos_t <= 0.0) {
        coverage = 0.0;
    }
    let tc = max(cos_t, 1.0e-4);
    let discr = max(tc * tc - b.sphere.x, 0.0);
    let tau = b.sphere.x / (tc + sqrt(discr)); // distance / D
    let n = normalize(tau * d - c_hat);
    let t_hit = tau * dist;

    // Repère sphère : +Y = pôle, longitude 0 au centre de la texture, longitude croissante vers -Z.
    let nl = vec3<f32>(dot(b.rot0.xyz, n), dot(b.rot1.xyz, n), dot(b.rot2.xyz, n));
    let lon = atan2(-nl.z, nl.x);
    let lat = asin(clamp(nl.y, -1.0, 1.0));
    let u = 0.5 + lon / (2.0 * PI);
    let v = 0.5 - lat / PI;
    // Dérivées sans couture : on retient la paramétrisation de u qui ne saute pas sur le pixel.
    let u_alt = fract(u + 0.5);
    let use_alt = fwidth(u_alt) < fwidth(u);
    let ddx_u = select(dpdx(u), dpdx(u_alt), use_alt);
    let ddy_u = select(dpdy(u), dpdy(u_alt), use_alt);
    let grad_x = vec2<f32>(ddx_u, dpdx(v));
    let grad_y = vec2<f32>(ddy_u, dpdy(v));
    let tex_uv = vec2<f32>(u, v);

    let sun_w = b.sun_dir_e.xyz;
    let sun_l = vec3<f32>(dot(b.rot0.xyz, sun_w), dot(b.rot1.xyz, sun_w), dot(b.rot2.xyz, sun_w));
    let e_sun = b.sun_dir_e.w;
    let albedo = b.albedo_misc.x;
    // Disque de moins de 1,5 px : l'éclairement par pixel est remplacé par sa moyenne sur le disque (loi de phase, flux
    // indépendant de l'échantillonnage). Sinon, éclairement local.
    let avg = b.reserved.z;
    let mu_s = mix(dot(n, sun_w), b.reserved.y, avg);
    // Terme de Lambert : on mélange les cosinus DÉJÀ bornés à 0 (mélanger avant de borner annulerait la face éclairée).
    let mu_lit = mix(max(dot(n, sun_w), 0.0), max(b.reserved.y, 0.0), avg);
    var radiance = vec3<f32>(0.0);

    if (kind == KIND_EARTH) {
        let day = textureSampleGrad(earth_day, tex_samp, tex_uv, grad_x, grad_y).rgb;
        let night = textureSampleGrad(earth_night, tex_samp, tex_uv, grad_x, grad_y).rgb;
        let nm = textureSampleGrad(earth_normal, tex_samp, tex_uv, grad_x, grad_y).xyz * 2.0 - vec3<f32>(1.0);
        let ocean = textureSampleGrad(earth_specular, tex_samp, tex_uv, grad_x, grad_y).r;
        // Base locale : est = pôle x n, nord = n x est.
        var east = vec3<f32>(nl.z, 0.0, -nl.x);
        let east_len = length(east);
        if (east_len > 1.0e-5) {
            east = east / east_len;
        } else {
            east = vec3<f32>(0.0, 0.0, -1.0);
        }
        let north = cross(nl, east);
        let n_s = normalize(east * nm.x + north * nm.y + nl * nm.z);
        let view_l = vec3<f32>(dot(b.rot0.xyz, -d), dot(b.rot1.xyz, -d), dot(b.rot2.xyz, -d));

        let sun_t = lookup_transmittance(transmittance_lut, lut_samp, BOTTOM_KM, mu_s);
        let sun_visible = smoothstep(-SUN_ANGULAR_RADIUS, SUN_ANGULAR_RADIUS, mu_s);
        let cos_s = mix(max(dot(n_s, sun_l), 0.0), max(b.reserved.y, 0.0), avg);
        let direct = e_sun * sun_t * sun_visible;
        let diffuse = day * (direct * cos_s * b.reserved.w + e_sun * lookup_irradiance(mu_s)) / PI;
        // Le reflet spéculaire dépend de la phase pixel par pixel : absent des disques gonflés (sub-pixel).
        let specular = (1.0 - avg) * direct * ocean * ggx_specular(n_s, sun_l, view_l);
        // Réflexion du ciel sur l'océan : Fresnel (Schlick) fois la luminance moyenne du ciel (E_ciel / pi), non
        // directionnelle (approximation signalée).
        let n_v = max(dot(n_s, view_l), 0.0);
        let fresnel_sky = OCEAN_F0 + (1.0 - OCEAN_F0) * pow(1.0 - n_v, 5.0);
        let sky_reflection = ocean * fresnel_sky * e_sun * lookup_irradiance(mu_s) / PI;
        let night_weight = mix(1.0 - smoothstep(-0.10, 0.05, mu_s), b.albedo_misc.w, avg);
        radiance = diffuse + specular + sky_reflection + night * NIGHT_LIGHT_GAIN * night_weight;
    } else if (kind == KIND_MOON) {
        let tex = textureSampleGrad(moon_tex, tex_samp, tex_uv, grad_x, grad_y).rgb * b.albedo_misc.y;
        radiance = tex * e_sun * mu_lit * b.reserved.w / PI;
    } else if (kind == KIND_SUN) {
        let tex = textureSampleGrad(sun_tex, tex_samp, tex_uv, grad_x, grad_y).rgb * b.albedo_misc.y;
        // Disque gonflé : moyenne du cosinus sur le disque (2/3), donc facteur d'assombrissement moyen égal à 1.
        let mu = mix(max(dot(n, -d), 0.0), b.reserved.y, avg);
        let limb = (1.0 - SUN_LIMB_U + SUN_LIMB_U * mu) / (1.0 - SUN_LIMB_U / 3.0);
        radiance = tex * (albedo * limb);
    } else {
        radiance = vec3<f32>(albedo * e_sun * mu_lit * b.reserved.w / PI);
    }
    radiance = min(radiance * b.sphere.w, vec3<f32>(MAX_RADIANCE));

    var out: FsOut;
    out.color = vec4<f32>(radiance * coverage, coverage);
    let z_forward = max(t_hit / raw_len, frame.cam_pos_km.w);
    // Vraie profondeur dès que le pixel est couvert, même partiellement : un fragment de bord rejeté par le test de
    // profondeur ferait varier le flux des disques sub-pixel avec leur position sous le pixel.
    out.depth = min(frame.cam_pos_km.w / z_forward, 1.0);
    if (coverage <= 0.0) {
        discard;
    }
    return out;
}
