// Géométrie de mesure et corps non texturés : cubes, quadrilatères et sphères (imposteurs). Positions relatives à
// la caméra (calculées en f64 côté CPU), reverse-Z à plan lointain infini. Couleur unie ou ombrage lambertien.

struct Camera {
    view_proj: mat4x4<f32>,
};

struct Instance {
    // Rotation * échelle dans les 3 premières colonnes, translation relative à la caméra dans la 4e.
    model: mat4x4<f32>,
    color: vec4<f32>,
    // x : 1 = ombrage lambertien, 0 = couleur unie ; y : rayon (m) de la sphère.
    params: vec4<f32>,
    // xyz : direction (monde, unitaire) vers la source de lumière.
    light: vec4<f32>,
};

@group(0) @binding(0) var<uniform> camera: Camera;
@group(1) @binding(0) var<uniform> instance: Instance;

struct VsIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
};

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    // Position du fragment relative à la caméra : sa direction est celle du rayon du pixel.
    @location(1) rel: vec3<f32>,
};

@vertex
fn vs_main(in: VsIn) -> VsOut {
    var out: VsOut;
    let relative = instance.model * vec4<f32>(in.position, 1.0);
    out.clip = camera.view_proj * vec4<f32>(relative.xyz, 1.0);
    out.normal = normalize((instance.model * vec4<f32>(in.normal, 0.0)).xyz);
    out.rel = relative.xyz;
    return out;
}

fn shade(normal: vec3<f32>) -> f32 {
    let lambert = 0.03 + 0.97 * max(dot(normalize(normal), instance.light.xyz), 0.0);
    return mix(1.0, lambert, instance.params.x);
}

@fragment
fn fs_mesh(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(instance.color.rgb * shade(in.normal), 1.0);
}

struct SphereOut {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

// Sphère analytique : intersection rayon / sphère dans le repère relatif à la caméra. La distance perpendiculaire
// est calculée par soustraction vectorielle (pas par différence de carrés) pour limiter l'annulation en f32.
@fragment
fn fs_sphere(in: VsOut) -> SphereOut {
    let d = normalize(in.rel);
    let c = instance.model[3].xyz;
    let radius = instance.params.y;
    let along = dot(c, d);
    let perp = c - along * d;
    let h2 = radius * radius - dot(perp, perp);
    if (h2 < 0.0 || along <= 0.0) {
        discard;
    }
    let t = along - sqrt(h2);
    if (t <= 0.0) {
        discard;
    }
    let hit = d * t;
    let clip = camera.view_proj * vec4<f32>(hit, 1.0);
    var out: SphereOut;
    out.color = vec4<f32>(instance.color.rgb * shade(hit - c), 1.0);
    out.depth = clip.z / clip.w;
    return out;
}
