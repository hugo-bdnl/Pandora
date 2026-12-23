// Planètes à surface générée (ADR-0032 point 5), assemblé après `sphere.wgsl` (mêmes entrées, même `vs_main`, même
// éclairage lambertien, mêmes ombres et mêmes sources multiples). Toujours une sphère. Deux cubes dans le repère du
// corps (+Y = pôle de rotation) : motif d'albédo relatif (racine carrée de la valeur linéaire) et écart de la normale
// à celle de la sphère. `color_shade.rgb` = facteur du texel au carré, `shape.y` = terme constant : la moyenne de la
// réflectance est l'albédo de Bond (`planet::surface::albedo_terms`). Aucune lumière nocturne, aucune atmosphère.

@group(1) @binding(3) var surface_albedo: texture_cube<f32>;
@group(1) @binding(4) var surface_relief: texture_cube<f32>;
@group(1) @binding(5) var surface_sampler: sampler;

// Part de la normale du relief prise en compte près du terminateur : le relief n'éclaire pas la face de nuit.
fn horizon(geometric: vec3<f32>, to_light: vec3<f32>) -> f32 {
    return smoothstep(-0.02, 0.06, dot(geometric, to_light));
}

@fragment
fn fs_generated(in: VsOut) -> FsOut {
    let ray = normalize(vec3<f32>(in.ndc * view.tan_half, -1.0));
    let c = in.center_radius.xyz;
    let radius = in.center_radius.w;
    let along = dot(c, ray);
    let perp = c - along * ray;
    let h2 = radius * radius - dot(perp, perp);
    let t = along - sqrt(max(h2, 0.0));
    let hit_ok = h2 >= 0.0 && along > 0.0 && t > 0.0;
    let hit = ray * t;
    let normal = normalize(ray * t - c);

    let q_inv = vec4<f32>(-in.orientation.xyz, in.orientation.w);
    let n = rotate(q_inv, normal);
    let dx = dpdx(n);
    let dy = dpdy(n);
    let texel = textureSampleGrad(surface_albedo, surface_sampler, n, dx, dy).rgb;
    let delta = textureSampleGrad(surface_relief, surface_sampler, n, dx, dy).xyz - vec3<f32>(128.0 / 255.0);

    if (!hit_ok) {
        discard;
    }
    let bumped = rotate(in.orientation, normalize(n + delta));
    let surface = texel * texel * in.color_shade.rgb + vec3<f32>(in.shape.y);
    let cos_incidence = max(dot(bumped, in.light.xyz), 0.0) * horizon(normal, in.light.xyz);
    var illumination = vec3<f32>(cos_incidence);
    let x = normal * radius;
    if (shadow_sets[in.instance].info.x > 0u) {
        let set_ = shadow_sets[in.instance];
        illumination = illumination * shadow_sun_fraction(set_, x) + vec3<f32>(cos_incidence) * umbra_light(set_, x);
    }
    var radiance = surface * (in.photo.x * illumination) * body_lights[in.instance].dominant_rgb.rgb;
    let count = body_lights[in.instance].info.x;
    for (var i = 0u; i < count; i++) {
        let to_light = body_lights[in.instance].direction[i].xyz;
        let lit = max(dot(bumped, to_light), 0.0) * horizon(normal, to_light);
        radiance += surface * body_lights[in.instance].radiance[i].rgb * lit;
    }
    var mark = 1.0;
    if (dot(radiance, vec3<f32>(0.2126, 0.7152, 0.0722)) >= BRIGHT_SURFACE_STORED) {
        mark = -1.0;
    }
    var out: FsOut;
    out.color = vec4<f32>(radiance, mark);
    out.depth = view.near / max(-hit.z, view.near);
    return out;
}
