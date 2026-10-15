// Géométrie de test des scénarios (cubes, quads). Positions relatives à la caméra (calculées en f64 côté CPU),
// reverse-Z à plan lointain infini. Sans éclairage physique : couleur unie, ombrage lambertien facultatif.

struct Camera {
    view_proj: mat4x4<f32>,
    light_dir: vec4<f32>,
};

struct Instance {
    // Rotation * échelle dans les 3 premières colonnes, translation relative à la caméra dans la 4e.
    model: mat4x4<f32>,
    color: vec4<f32>,
    // x : 1 = ombrage lambertien, 0 = couleur unie.
    shade: vec4<f32>,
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
};

@vertex
fn vs_main(in: VsIn) -> VsOut {
    var out: VsOut;
    let relative = instance.model * vec4<f32>(in.position, 1.0);
    out.clip = camera.view_proj * vec4<f32>(relative.xyz, 1.0);
    out.normal = normalize((instance.model * vec4<f32>(in.normal, 0.0)).xyz);
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let lambert = 0.35 + 0.65 * max(dot(normalize(in.normal), camera.light_dir.xyz), 0.0);
    let factor = mix(1.0, lambert, instance.shade.x);
    return vec4<f32>(instance.color.rgb * factor, 1.0);
}
