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

struct VsIn {
    @builtin(vertex_index) vertex: u32,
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
};

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) ndc: vec2<f32>,
    @location(1) @interpolate(flat) center_radius: vec4<f32>,
    @location(2) @interpolate(flat) color_shade: vec4<f32>,
    @location(3) @interpolate(flat) light: vec4<f32>,
    @location(4) @interpolate(flat) orientation: vec4<f32>,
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
    return out;
}

struct FsOut {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

const PI: f32 = 3.14159265358979;

// Rotation de `v` par le quaternion unitaire `q` (x, y, z, w).
fn rotate(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    let t = 2.0 * cross(q.xyz, v);
    return v + q.w * t + cross(q.xyz, t);
}

// Intersection rayon / sphère. La distance perpendiculaire est calculée par soustraction vectorielle (pas par
// différence de carrés) pour limiter l'annulation en f32. Un dépassement (corps lointain, perp² infini) donne
// h2 = -inf : le fragment est rejeté, ce qui est le résultat attendu. Toute la chaîne (normale, texture, dérivées)
// est calculée AVANT le rejet : les dérivées exigent un flot de contrôle uniforme. Hors de la sphère, h2 est borné à
// 0 : le point est alors sur le limbe, fini, et les voisins d'un pixel de bord restent cohérents.
@fragment
fn fs_main(in: VsOut) -> FsOut {
    let ray = normalize(vec3<f32>(in.ndc * view.tan_half, -1.0));
    let c = in.center_radius.xyz;
    let radius = in.center_radius.w;
    let along = dot(c, ray);
    let perp = c - along * ray;
    let h2 = radius * radius - dot(perp, perp);
    let t = along - sqrt(max(h2, 0.0));
    let hit_ok = h2 >= 0.0 && along > 0.0 && t > 0.0;
    let hit = ray * t;
    let normal = normalize(hit - c);

    // Normale dans le repère du corps (quaternion conjugué), puis coordonnées équirectangulaires.
    let q_inv = vec4<f32>(-in.orientation.xyz, in.orientation.w);
    let n = rotate(q_inv, normal);
    let lon = atan2(-n.z, n.x);
    let lat = asin(clamp(n.y, -1.0, 1.0));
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

    if (!hit_ok) {
        discard;
    }
    let tcam = max(-hit.z, view.near);
    let lambert = 0.03 + 0.97 * max(dot(normal, in.light.xyz), 0.0);
    var out: FsOut;
    out.color = vec4<f32>(in.color_shade.rgb * texel.rgb * mix(1.0, lambert, in.color_shade.a), 1.0);
    out.depth = view.near / tcam;
    return out;
}
