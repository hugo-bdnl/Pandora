// Anneaux (lot R1) : disque plan analytique, dessiné dans un quadrilatère ajusté à l'empreinte écran de la sphère
// englobante des anneaux. Repère VUE, caméra à l'origine (voir planet/sphere.wgsl). Le rayon coupe le plan des anneaux
// (centre `c`, normale `axis`) ; la distance au centre donne la coordonnée radiale u de la bande de texture (u = 0 au
// bord intérieur, 1 au bord extérieur). Mélange à alpha pré-multiplié ; la profondeur du plan est testée contre celle
// des planètes (une planète masque la partie des anneaux qui est derrière elle) mais n'est pas écrite.
//
// Éclairage : couche classique à diffusion simple, [cuzzi-filacchione-marouf-2018] éq. 3.5 et 3.6 (d'après Chandrasekhar
// 1960), paramètres ajustés sur [salo-french-2010] Table 5 (docs/physics/rendu-photometrie.md § 2). Par zone (C, B, division
// de Cassini, A) : ϖP (produit albédo de diffusion simple x fonction de phase, α = 6°) et τ (profondeur optique normale).
// La bande de texture ne donne que le détail radial : ϖP(r) = ϖP x Y_tex(r) / <Y_tex>, τ(r) = τ x alpha_tex(r) / <alpha_tex>
// (les moyennes sont celles de la zone, calculées hors ligne). Face éclairée :
//   I/F = ϖP mu0 / (4 (mu0 + mu)) [1 - exp(-τ (1/mu0 + 1/mu))],
// face non éclairée :
//   I/F = ϖP mu0 / (4 (mu0 - mu)) [exp(-τ/mu0) - exp(-τ/mu)]   (limite mu -> mu0 : ϖP τ exp(-τ/mu0) / (4 mu0)),
// luminance L = (I/F) E / pi (E / pi x pré-exposition est `light.w`), opacité vue de la caméra 1 - exp(-τ/mu) : la couche
// émet L et laisse passer exp(-τ/mu) du fond (mélange à alpha pré-multiplié, sans reproduire L par alpha). Domaine : α <= 6°.
// Ombre (lot 2b, `shaders/shadows/shadow.part.wgsl`, concaténé avant ce fichier) : la planète est l'ellipsoïde de pck00011 (axe
// = normale du plan, `sun` = Soleil relatif au centre, `shape` = demi-axe équatorial et c / a) ; la fraction `F` du flux solaire
// reçue au point des anneaux (Soleil étendu, assombrissement centre-bord, pénombre) multiplie la luminance (toute la lumière des
// anneaux est du Soleil diffusé : la lumière renvoyée par Saturne est différée, D101). L'ombre des anneaux sur la planète est dans
// `planet/sphere.wgsl`.

struct View {
    tan_half: vec2<f32>,
    near: f32,
    pad: f32,
    viewport_px: vec2<f32>,
    pad2: vec2<f32>,
};

@group(0) @binding(0) var<uniform> view: View;
@group(1) @binding(0) var strip: texture_2d_array<f32>;
@group(1) @binding(1) var strip_sampler: sampler;

struct VsIn {
    @builtin(vertex_index) vertex: u32,
    // xyz : centre (m, repère vue) ; w : rayon extérieur (m).
    @location(0) center_outer: vec4<f32>,
    // xyz : normale du plan (repère vue, unitaire) ; w : rayon intérieur (m).
    @location(1) axis_inner: vec4<f32>,
    // xyz : direction vers la lumière (repère vue) ; w : éclairement x pré-exposition / pi.
    @location(2) light: vec4<f32>,
    // Rectangle NDC : xy = coin min, zw = coin max.
    @location(3) rect: vec4<f32>,
    // Zones C, B, Cassini, A : (ϖP / <Y_tex>, τ / <alpha_tex>, borne u de la zone, 0) ; layer3.w : bord de la matière (m).
    @location(4) layer0: vec4<f32>,
    @location(5) layer1: vec4<f32>,
    @location(6) layer2: vec4<f32>,
    @location(7) layer3: vec4<f32>,
    // Direction unitaire vers le Soleil (xyz, repère vue) et distance (w, m).
    @location(8) sun: vec4<f32>,
    // x : demi-axe équatorial (m) ; y : c / a ; z : 1 si l'ombre est active ; w : rayon du Soleil (m).
    @location(9) shape: vec4<f32>,
    // Couleur de la source dominante.
    @location(10) colour: vec4<f32>,
};

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) ndc: vec2<f32>,
    @location(1) @interpolate(flat) center_outer: vec4<f32>,
    @location(2) @interpolate(flat) axis_inner: vec4<f32>,
    @location(3) @interpolate(flat) light: vec4<f32>,
    @location(4) @interpolate(flat) layer0: vec4<f32>,
    @location(5) @interpolate(flat) layer1: vec4<f32>,
    @location(6) @interpolate(flat) layer2: vec4<f32>,
    @location(7) @interpolate(flat) layer3: vec4<f32>,
    @location(8) @interpolate(flat) sun: vec4<f32>,
    @location(9) @interpolate(flat) shape: vec4<f32>,
    @location(10) @interpolate(flat) colour: vec4<f32>,
};

@vertex
fn vs_main(in: VsIn) -> VsOut {
    let corner = vec2<f32>(f32(in.vertex & 1u), f32(in.vertex >> 1u));
    let ndc = mix(in.rect.xy, in.rect.zw, corner);
    var out: VsOut;
    out.clip = vec4<f32>(ndc, 0.5, 1.0);
    out.ndc = ndc;
    out.center_outer = in.center_outer;
    out.axis_inner = in.axis_inner;
    out.light = in.light;
    out.layer0 = in.layer0;
    out.layer1 = in.layer1;
    out.layer2 = in.layer2;
    out.layer3 = in.layer3;
    out.sun = in.sun;
    out.shape = in.shape;
    out.colour = in.colour;
    return out;
}

struct FsOut {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

// Zone de la coordonnée radiale u : (ϖP / <Y>, τ / <alpha>).
fn layer_at(in: VsOut, u: f32) -> vec2<f32> {
    if (u < in.layer0.z) {
        return in.layer0.xy;
    }
    if (u < in.layer1.z) {
        return in.layer1.xy;
    }
    if (u < in.layer2.z) {
        return in.layer2.xy;
    }
    return in.layer3.xy;
}

// I/F de la couche (éq. 3.5 / 3.6), `varpi` par canal.
fn ring_i_over_f(varpi: vec3<f32>, tau: f32, mu0: f32, mu: f32, lit: bool) -> vec3<f32> {
    if (lit) {
        return varpi * (mu0 / (4.0 * (mu0 + mu))) * (1.0 - exp(-tau * (1.0 / mu0 + 1.0 / mu)));
    }
    if (abs(mu0 - mu) < 1.0e-4 * mu0) {
        return varpi * (tau * exp(-tau / mu0) / (4.0 * mu0));
    }
    return varpi * (mu0 / (4.0 * (mu0 - mu))) * (exp(-tau / mu0) - exp(-tau / mu));
}

@fragment
fn fs_main(in: VsOut) -> FsOut {
    let ray = normalize(vec3<f32>(in.ndc * view.tan_half, -1.0));
    let c = in.center_outer.xyz;
    let outer = in.center_outer.w;
    let inner = in.axis_inner.w;
    let n = in.axis_inner.xyz;
    let denom = dot(ray, n);
    // Distance le long du rayon ; un rayon parallèle au plan (denom = 0) est rejeté plus bas.
    let safe_denom = select(denom, 1.0e-12, abs(denom) < 1.0e-12);
    let t = dot(c, n) / safe_denom;
    let hit = ray * t;
    let radial = length(hit - c);
    // Coordonnée radiale bornée avant les dérivées : flot de contrôle uniforme.
    let u = clamp((radial - inner) / (outer - inner), 0.0, 1.0);
    let sample = textureSampleGrad(strip, strip_sampler, vec2<f32>(u, 0.5), 0, vec2<f32>(dpdx(u), 0.0), vec2<f32>(dpdy(u), 0.0));
    let in_ring = abs(denom) >= 1.0e-12 && t > 0.0 && radial >= inner && radial <= in.layer3.w;
    if (!in_ring) {
        discard;
    }
    // Côté de la caméra : le plan est traversé depuis le côté où (caméra - c) . n > 0, soit -c . n > 0.
    let cam_side = sign(-dot(c, n));
    let sun_cos = dot(n, in.light.xyz);
    let same_side = cam_side * sun_cos > 0.0;
    // Cosinus depuis la normale : incidence (Soleil) et émergence (caméra), bornés pour un Soleil ou une vue rasants.
    let mu0 = max(abs(sun_cos), 1.0e-4);
    let mu = max(abs(denom), 1.0e-4);
    let k = layer_at(in, u);
    let varpi = sample.rgb * k.x;
    let tau = k.y * sample.a;
    var radiance = ring_i_over_f(varpi, tau, mu0, mu, same_side) * in.light.w * in.colour.rgb;
    if (in.shape.z > 0.5) {
        // Point des anneaux relatif au centre de la planète ; occultant : l'ellipsoïde de la planète (centre à l'origine).
        let fraction = shadow_ellipsoid_fraction(hit - c, in.sun, in.shape.w, vec4<f32>(0.0, 0.0, 0.0, in.shape.x), vec4<f32>(n, in.shape.y));
        radiance = radiance * fraction;
    }
    let alpha = 1.0 - exp(-tau / mu);
    var out: FsOut;
    out.color = vec4<f32>(radiance, alpha);
    out.depth = view.near / max(-hit.z, view.near);
    return out;
}
