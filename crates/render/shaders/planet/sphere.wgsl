// Passe planètes (lot T-E1) : sphères analytiques dessinées dans un quadrilatère ajusté à leur empreinte écran
// (une instance par corps, un appel de dessin et un rectangle de ciseau par corps). Tout est calculé en repère VUE
// (rotation seule, caméra à l'origine) : la position du centre et la direction de la lumière y sont envoyées par le
// CPU (calculées en f64). Reverse-Z à plan lointain infini : profondeur = proche / distance le long de l'axe de vue.

struct Camera {
    // Demi-ouverture : tan(fov_y / 2) * aspect, tan(fov_y / 2).
    tan_half: vec2<f32>,
    near: f32,
    pad: f32,
};

@group(0) @binding(0) var<uniform> camera: Camera;

struct VsIn {
    @builtin(vertex_index) vertex: u32,
    // xyz : centre (m, repère vue) ; w : rayon (m).
    @location(0) center_radius: vec4<f32>,
    // rgb : couleur ; a : 1 = ombrage lambertien, 0 = couleur unie.
    @location(1) color_shade: vec4<f32>,
    // xyz : direction (repère vue, unitaire) vers la lumière.
    @location(2) light: vec4<f32>,
    // Rectangle NDC : xy = coin min, zw = coin max (aligné sur les pixels).
    @location(3) rect: vec4<f32>,
};

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) ndc: vec2<f32>,
    @location(1) @interpolate(flat) center_radius: vec4<f32>,
    @location(2) @interpolate(flat) color_shade: vec4<f32>,
    @location(3) @interpolate(flat) light: vec4<f32>,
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
    return out;
}

struct FsOut {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

// Intersection rayon / sphère. La distance perpendiculaire est calculée par soustraction vectorielle (pas par
// différence de carrés) pour limiter l'annulation en f32. Un dépassement (corps lointain, perp² infini) donne
// h2 = -inf : le fragment est rejeté, ce qui est le résultat attendu.
@fragment
fn fs_main(in: VsOut) -> FsOut {
    let ray = normalize(vec3<f32>(in.ndc * camera.tan_half, -1.0));
    let c = in.center_radius.xyz;
    let radius = in.center_radius.w;
    let along = dot(c, ray);
    let perp = c - along * ray;
    let h2 = radius * radius - dot(perp, perp);
    if (h2 < 0.0 || along <= 0.0) {
        discard;
    }
    let t = along - sqrt(h2);
    if (t <= 0.0) {
        discard;
    }
    let hit = ray * t;
    let normal = normalize(hit - c);
    let lambert = 0.03 + 0.97 * max(dot(normal, in.light.xyz), 0.0);
    var out: FsOut;
    out.color = vec4<f32>(in.color_shade.rgb * mix(1.0, lambert, in.color_shade.a), 1.0);
    out.depth = camera.near / max(-hit.z, camera.near);
    return out;
}
