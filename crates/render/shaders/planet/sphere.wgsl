// Passe planètes (lots T-E1, R1) : sphères analytiques dessinées dans un quadrilatère ajusté à leur empreinte écran
// (une instance par corps, un appel de dessin et un rectangle de ciseau par corps). Tout est calculé en repère VUE
// (rotation seule, caméra à l'origine) : la position du centre, la direction de la lumière et l'orientation du corps
// y sont envoyées par le CPU (calculées en f64). Reverse-Z à plan lointain infini : profondeur = proche / distance le
// long de l'axe de vue.
//
// Texture (R1) : projection équirectangulaire dans le repère « sphère » des éléments IAU (`app/orientation.rs`) :
// +Y = pôle, +X = longitude 0 (u = 0,5), la longitude croît vers -Z. u = 0,5 + lon / 2π, v = 0,5 - lat / π (v = 0 :
// pôle nord, première ligne de l'image). Les dérivées sont prises sur u ET sur son décalage d'une demi-période : la
// plus petite est utilisée, ce qui supprime la couture de longitude (sinon le mip le plus flou y est choisi).
//
// Photométrie (R2, chaîne unique, voir `photometry.rs`) : la couleur écrite est une luminance multipliée par la
// pré-exposition. Surface lambertienne : albédo x (E x P / pi) x cos(incidence), `photo.x` = E x P / pi calculé par le CPU
// à la distance du corps au Soleil. Soleil (`color_shade.a` >= 1,5) : luminance émise par le disque, `photo.y` = luminance
// du centre x P, assombrissement centre-bord quadratique en mu (Pierce & Slaughter 1977, 5522 Å ; `SH_A0..2` de `shadow.part.wgsl`). Lumières nocturnes : `photo.z` =
// luminance maximale x P, `photo.w` = nombre de tuiles de la texture (0 : aucune). Corps à atmosphère (`photo.y` = 1) :
// l'éclairement du sol n'est plus albédo x cos(incidence) mais albédo x S(mu) (transmittance du Soleil et éclairement par le
// ciel inclus, table de la passe `atmosphere_lut`), la passe `atmosphere` n'atténue plus le sol par la transmittance. Aucun
// gain par classe d'objets.
//
// Ombres et éclipses (lot 2a, `shaders/shadows/shadow.part.wgsl`, concaténé avant ce fichier) : `shadow_sets[instance]` donne le
// Soleil et les occultants du corps (relatifs à son centre, repère vue). L'éclairement direct est multiplié par la fraction
// `F` du flux solaire reçue au point (Soleil étendu, assombrissement centre-bord) ; dans l'ombre agrandie de la Terre, la
// lumière réfractée par son atmosphère (`umbra_profile`, Lune cuivrée) s'y ajoute.

struct View {
    // Demi-ouverture : tan(fov_y / 2) * aspect, tan(fov_y / 2).
    tan_half: vec2<f32>,
    near: f32,
    pad: f32,
    viewport_px: vec2<f32>,
    pad2: vec2<f32>,
};

@group(0) @binding(0) var<uniform> view: View;
@group(1) @binding(0) var albedo: texture_2d_array<f32>;
@group(1) @binding(1) var albedo_sampler: sampler;
@group(1) @binding(2) var night: texture_2d_array<f32>;
// Éclairement du sol d'un corps à atmosphère (R2, `hillaire-2020`) : facteur RVB S(mu_soleil), voir atmosphere/lut.part.wgsl.
@group(2) @binding(0) var ground_lut: texture_2d<f32>;
@group(2) @binding(1) var ground_sampler: sampler;
// Ombres (lot 2a) : un ensemble d'occultants par instance, et le profil `ln e(q)` de la Lune cuivrée (`shadows::umbra`).
@group(3) @binding(0) var<storage, read> shadow_sets: array<ShadowSet>;
@group(3) @binding(1) var<uniform> umbra_profile: array<vec4<f32>, 96>;
// Ombre des anneaux sur la planète (lot 2b, `shaders/shadows/ring_shadow.part.wgsl`) : un anneau par instance, bande radiale.
@group(3) @binding(2) var<storage, read> ring_shadows: array<RingShadow>;
@group(3) @binding(3) var ring_strip: texture_2d_array<f32>;
@group(3) @binding(4) var ring_sampler: sampler;
// Lumière reçue par l'instance (lot 2 d'E2.1, ADR-0031) : couleur de la source dominante, puis les autres sources en
// Lambert simple, sans ombre (miroir de `light::BodyLights`).
struct BodyLights {
    info: vec4<u32>,
    dominant_rgb: vec4<f32>,
    direction: array<vec4<f32>, 4>,
    radiance: array<vec4<f32>, 4>,
};
@group(3) @binding(5) var<storage, read> body_lights: array<BodyLights>;

const UMBRA_COUNT: u32 = 91u;
const UMBRA_Q_MAX: f32 = 1.8;
// Domaine du profil : de 0,25 à 2 distances lunaires derrière la Terre (m), voir `shadows::COPPER_T_MIN_M`.
const COPPER_T_MIN: f32 = 9.61e7;
const COPPER_T_MAX: f32 = 7.688e8;

struct VsIn {
    @builtin(vertex_index) vertex: u32,
    @builtin(instance_index) instance: u32,
    // xyz : centre (m, repère vue) ; w : rayon (m).
    @location(0) center_radius: vec4<f32>,
    // rgb : teinte (blanc si texturé) ; a : 1 = ombrage lambertien, 0 = couleur unie.
    @location(1) color_shade: vec4<f32>,
    // xyz : direction (repère vue, unitaire) vers la lumière ; w : nombre de tuiles de la texture en longitude.
    @location(2) light: vec4<f32>,
    // Rectangle NDC : xy = coin min, zw = coin max (aligné sur les pixels).
    @location(3) rect: vec4<f32>,
    // Quaternion (x, y, z, w) : repère « sphère » du corps -> repère vue.
    @location(4) orientation: vec4<f32>,
    // Photométrie : voir l'en-tête.
    @location(5) photo: vec4<f32>,
    // x : rapport polaire / équatorial c / a (1 : sphère) ; le pôle est +Y du repère « sphère ». w du centre : rayon équatorial.
    @location(6) shape: vec4<f32>,
};

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) ndc: vec2<f32>,
    @location(1) @interpolate(flat) center_radius: vec4<f32>,
    @location(2) @interpolate(flat) color_shade: vec4<f32>,
    @location(3) @interpolate(flat) light: vec4<f32>,
    @location(4) @interpolate(flat) orientation: vec4<f32>,
    @location(5) @interpolate(flat) photo: vec4<f32>,
    @location(6) @interpolate(flat) instance: u32,
    @location(7) @interpolate(flat) shape: vec4<f32>,
};

@vertex
fn vs_main(in: VsIn) -> VsOut {
    // Bande de 4 sommets : (0,0), (1,0), (0,1), (1,1).
    let corner = vec2<f32>(f32(in.vertex & 1u), f32(in.vertex >> 1u));
    let ndc = mix(in.rect.xy, in.rect.zw, corner);
    var out: VsOut;
    // La profondeur est écrite par le fragment (frag_depth) : z du sommet sans effet.
    out.clip = vec4<f32>(ndc, 0.5, 1.0);
    out.ndc = ndc;
    out.center_radius = in.center_radius;
    out.color_shade = in.color_shade;
    out.light = in.light;
    out.orientation = in.orientation;
    out.photo = in.photo;
    out.instance = in.instance;
    out.shape = in.shape;
    return out;
}

struct FsOut {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

const PI: f32 = 3.14159265358979;
// Valeur stockée (`luminance x pré-exposition`) de 2^18 cd/m², le seuil « émetteur » de `exposure.wgsl`.
const BRIGHT_SURFACE_STORED: f32 = 3.93216;

// Rotation de `v` par le quaternion unitaire `q` (x, y, z, w).
fn rotate(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    let t = 2.0 * cross(q.xyz, v);
    return v + q.w * t + cross(q.xyz, t);
}

// Profil de la Lune cuivrée en `q` (distance à l'axe / rayon de l'ombre) : exponentielle de l'interpolation linéaire de `ln e`
// (le profil varie de plusieurs ordres de grandeur). 0 au-delà de la table.
fn umbra_profile_at(q: f32) -> vec3<f32> {
    if (q >= UMBRA_Q_MAX) {
        return vec3<f32>(0.0);
    }
    let f = q / UMBRA_Q_MAX * f32(UMBRA_COUNT - 1u);
    let i = min(u32(f), UMBRA_COUNT - 2u);
    let t = f - f32(i);
    return exp(mix(umbra_profile[i].xyz, umbra_profile[i + 1u].xyz, vec3<f32>(t)));
}

// Lumière réfractée par l'atmosphère des occultants qui en ont une, au point `x` (relatif au récepteur) : `q` = distance à
// l'axe de l'ombre / rayon de l'ombre au niveau de `x` (`shadows::copper_q`, miroir CPU).
fn umbra_light(set_: ShadowSet, x: vec3<f32>) -> vec3<f32> {
    var light = vec3<f32>(0.0);
    let count = min(set_.info.x, SHADOW_MAX_OCCLUDERS);
    for (var i = 0u; i < count; i++) {
        if (set_.aux[i].x < 0.5) {
            continue;
        }
        let occ = set_.occ[i];
        let to_occ = occ.xyz - set_.sun.xyz;
        let dist = length(to_occ);
        let axis = to_occ / dist;
        let rel = x - occ.xyz;
        let t = dot(rel, axis);
        let lateral = length(rel - axis * t);
        let radius = occ.w - t * (set_.sun.w - occ.w) / dist;
        if (t > COPPER_T_MIN && t < COPPER_T_MAX && radius > 0.0) {
            light += umbra_profile_at(lateral / radius);
        }
    }
    return light;
}

// Intersection rayon / sphère ou ellipsoïde de révolution (lot 2b). L'ellipsoïde de demi-axes (a, a, c), d'axe le pôle `k`
// (vecteur unitaire, repère vue), devient la sphère de rayon `a` par la dilatation `A v = v + (a/c - 1) (v . k) k` (identité
// pour une sphère) : le paramètre `t` du rayon est le même, la normale de l'ellipsoïde est `A n'` pour la normale `n'` de la
// sphère dilatée, la position à l'ellipsoïde est `A^-1 (n' a)` avec `A^-1 v = v + (c/a - 1) (v . k) k`. La distance perpendiculaire est
// calculée par soustraction vectorielle (pas par différence de carrés) pour limiter l'annulation en f32. Un dépassement
// (corps lointain, perp² infini) donne h2 = -inf : le fragment est rejeté, ce qui est le résultat attendu. Toute la chaîne
// (normale, texture, dérivées) est calculée AVANT le rejet : les dérivées exigent un flot de contrôle uniforme. Hors du
// corps, h2 est borné à 0 : le point est alors sur le limbe, fini, et les voisins d'un pixel de bord restent cohérents.
@fragment
fn fs_main(in: VsOut) -> FsOut {
    let ray = normalize(vec3<f32>(in.ndc * view.tan_half, -1.0));
    let c = in.center_radius.xyz;
    let radius = in.center_radius.w;
    let ratio = in.shape.x;
    let pole = rotate(in.orientation, vec3<f32>(0.0, 1.0, 0.0));
    let stretch = 1.0 / ratio - 1.0;
    let ray_a = ray + stretch * dot(ray, pole) * pole;
    let c_a = c + stretch * dot(c, pole) * pole;
    let rr = dot(ray_a, ray_a);
    let along_a = dot(c_a, ray_a) / rr;
    let perp = c_a - along_a * ray_a;
    let h2 = (radius * radius - dot(perp, perp)) / rr;
    let t = along_a - sqrt(max(h2, 0.0));
    let hit_ok = h2 >= 0.0 && along_a > 0.0 && t > 0.0;
    let hit = ray * t;
    // Normale de la sphère dilatée (unitaire) : sert à la texture ; normale de l'ellipsoïde : éclairage.
    let normal_a = normalize(ray_a * t - c_a);
    let normal = normalize(normal_a + stretch * dot(normal_a, pole) * pole);

    // Normale dans le repère du corps (quaternion conjugué), puis coordonnées équirectangulaires.
    let q_inv = vec4<f32>(-in.orientation.xyz, in.orientation.w);
    let n = rotate(q_inv, normal_a);
    let lon = atan2(-n.z, n.x);
    // Latitude planétocentrique : angle du vecteur centre -> point de la surface avec l'équateur (et non la latitude réduite
    // asin(n.y) de la sphère dilatée). Les dérivées de mip restent celles de normal_a (même paramétrage lisse).
    let surface_body = vec3<f32>(n.x, n.y * ratio, n.z);
    let lat = asin(clamp(surface_body.y / length(surface_body), -1.0, 1.0));
    let uv = vec2<f32>(0.5 + lon / (2.0 * PI), 0.5 - lat / PI);
    let u_alt = fract(uv.x + 0.5);
    let dx_a = vec2<f32>(dpdx(uv.x), dpdx(uv.y));
    let dy_a = vec2<f32>(dpdy(uv.x), dpdy(uv.y));
    let dx_b = vec2<f32>(dpdx(u_alt), dpdx(uv.y));
    let dy_b = vec2<f32>(dpdy(u_alt), dpdy(uv.y));
    let use_alt = abs(dx_b.x) + abs(dy_b.x) < abs(dx_a.x) + abs(dy_a.x);
    let gx = select(dx_a, dx_b, use_alt);
    let gy = select(dy_a, dy_b, use_alt);
    // Image en tuiles (w > 1) : couche = tuile de longitude, u local dans la tuile, dérivées multipliées d'autant.
    let tiles = max(in.light.w, 1.0);
    let tile_u = uv.x * tiles;
    let layer = min(floor(tile_u), tiles - 1.0);
    let tuv = vec2<f32>(tile_u - layer, uv.y);
    let texel = textureSampleGrad(albedo, albedo_sampler, tuv, i32(layer), vec2<f32>(gx.x * tiles, gx.y), vec2<f32>(gy.x * tiles, gy.y));
    // Lumières nocturnes : mêmes coordonnées ; une image entière (une couche) n'est pas découpée en tuiles.
    let night_tiles = max(in.photo.w, 1.0);
    let night_u = uv.x * night_tiles;
    let night_layer = min(floor(night_u), night_tiles - 1.0);
    let night_uv = vec2<f32>(night_u - night_layer, uv.y);
    let night_texel = textureSampleGrad(night, albedo_sampler, night_uv, i32(night_layer), vec2<f32>(gx.x * night_tiles, gx.y), vec2<f32>(gy.x * night_tiles, gy.y));

    if (!hit_ok) {
        discard;
    }
    let tcam = max(-hit.z, view.near);
    let cos_incidence = max(dot(normal, in.light.xyz), 0.0);
    let surface = in.color_shade.rgb * texel.rgb;
    var radiance: vec3<f32>;
    // Alpha du tampon HDR, lu par l'exposition et le tonemapping : 1 = comme en E1.2 (surface, Soleil de référence) ;
    // 2 = étoile colorée ; -1 = surface éclairée au-delà de 2^18 cd/m², que l'exposition garde dans la mesure (un mélange
    // alpha par-dessus reste <= 1 : jamais confondu avec un émetteur).
    var mark = 1.0;
    if (in.color_shade.a > 1.5) {
        // Étoile : luminance émise et couleur, assombrissement centre-bord du Soleil (mu = cosinus entre la normale et la
        // direction de visée).
        let mu = clamp(dot(normal, -ray), 0.0, 1.0);
        radiance = in.color_shade.rgb * (in.photo.y * (SH_A0 + mu * (SH_A1 + SH_A2 * mu)));
        mark = select(2.0, 1.0, in.color_shade.a > 2.5);
    } else if (in.color_shade.a > 0.5) {
        var illumination = vec3<f32>(cos_incidence);
        if (in.photo.y > 0.5) {
            let mu_sun = clamp(dot(normal, in.light.xyz), -1.0, 1.0);
            illumination = textureSampleLevel(ground_lut, ground_sampler, vec2<f32>(mu_sun * 0.5 + 0.5, 0.5), 0.0).rgb;
        }
        // Ombres : fraction du flux solaire reçue au point (relatif au centre du corps), puis lumière cuivrée ; ombre des anneaux
        // (lot 2b) : transmission du plan des anneaux jusqu'au Soleil, multipliée à l'éclairement direct.
        let x = (normal_a + (ratio - 1.0) * dot(normal_a, pole) * pole) * radius;
        if (shadow_sets[in.instance].info.x > 0u) {
            let set_ = shadow_sets[in.instance];
            illumination = illumination * shadow_sun_fraction(set_, x) + vec3<f32>(cos_incidence) * umbra_light(set_, x);
        }
        if (ring_shadows[in.instance].axis.w > 0.5 && cos_incidence > 0.0) {
            illumination = illumination * ring_shadow_factor(ring_shadows[in.instance], x);
        }
        let dominant_rgb = body_lights[in.instance].dominant_rgb.rgb;
        radiance = surface * (in.photo.x * illumination) * dominant_rgb + night_texel.rgb * in.photo.z;
        let count = body_lights[in.instance].info.x;
        for (var i = 0u; i < count; i++) {
            let mu_i = dot(normal, body_lights[in.instance].direction[i].xyz);
            var lit = vec3<f32>(max(mu_i, 0.0));
            if (in.photo.y > 0.5) {
                lit = textureSampleLevel(ground_lut, ground_sampler, vec2<f32>(clamp(mu_i, -1.0, 1.0) * 0.5 + 0.5, 0.5), 0.0).rgb;
            }
            radiance += surface * body_lights[in.instance].radiance[i].rgb * lit;
        }
        if (dot(radiance, vec3<f32>(0.2126, 0.7152, 0.0722)) >= BRIGHT_SURFACE_STORED) {
            mark = -1.0;
        }
    } else {
        radiance = surface;
    }
    var out: FsOut;
    out.color = vec4<f32>(radiance, mark);
    out.depth = view.near / tcam;
    return out;
}
