// Sources ponctuelles photométriques (lots R2 et R3) : étoiles du catalogue et Soleil réduit à moins de 2 px.
//
// Chaque source transporte un ÉCLAIREMENT (lux x pré-exposition, vu de la distance du catalogue) ; le fragment le
// convertit en luminance de pixel en le répartissant sur une gaussienne (sigma = SIGMA_PX) et en divisant par l'angle
// solide du pixel : la somme des luminances x angles solides des pixels redonne l'éclairement (conservation du flux,
// CA-62 b). Mélange additif, profondeur testée contre les planètes (source à l'infini : profondeur 0).
//
// R3 : la géométrie 3D est faite ICI, par étoile et par image (plan-r3.md § 2.3), en f32 :
//   u = normalise(u0 + mu dt)            mouvement propre (mouvement d'espace à vitesse radiale nulle, amendement A-1)
//   p = d_cat u - obs                    parallaxe : obs = position de la caméra moins le barycentre, en parsecs
//   d = |p| ; direction = p / d ; lux = lux_cat (d_cat / d)^2
// puis la rotation de vue, la gaussienne et le quadrilatère. Le Soleil réduit passe par le même chemin avec
// d_cat = 1, mu = 0, obs = 0, dt = 0 et une direction déjà dans le repère vue.

struct Params {
    // Repère monde (ICRF) -> repère vue (rotation).
    rot: mat4x4<f32>,
    tan_half: vec2<f32>,
    viewport_px: vec2<f32>,
    // x : plus grand facteur d'affichage possible (exposition au plancher + compensation de l'utilisateur) ; y : valeur
    // d'affichage sous laquelle l'aile de la gaussienne est invisible.
    exposure: vec4<f32>,
    // xyz : position de la caméra relative au barycentre (pc, ICRF) ; w : (t - J2016,0) en années juliennes.
    observer: vec4<f32>,
};

@group(0) @binding(0) var<uniform> params: Params;

// Écart-type de la gaussienne (px). exp(-2 pi^2 sigma^2) < 1e-4 : la somme des échantillons de pixel est constante à
// 1e-4 près quel que soit le décalage sous-pixel.
const SIGMA_PX: f32 = 0.75;
// Demi-côté minimal du quadrilatère (px) d'une source dont la crête dépasse FAINT_RATIO fois le seuil d'invisibilité :
// 5,3 sigma, la gaussienne y a perdu moins de 1e-6 de son flux. Une source brillante (le Soleil ponctuel : 1e7 fois le
// blanc au plancher d'exposition) a une aile encore visible bien au-delà, d'où le rayon calculé ci-dessous.
const MIN_HALF_PX: f32 = 4.0;
// Levier 1 (plan-r3.md § 2.4) : sous FAINT_RATIO fois le seuil, le quadrilatère se réduit à ce que demande l'aile. Son
// demi-côté est un DEMI-ENTIER (`ceil(r) + 1,5`, soit 3,5 px à FAINT_RATIO) : ses bords tombent entre deux centres de
// pixel, la couverture est symétrique quel que soit le décalage sous-pixel et le premier pixel non couvert est à au moins
// 3,5 px de la source (4,7 sigma). Mesuré (`small_quad_keeps_flux_within_2e_3`) : un demi-côté de 2,5 px perd 4,2e-3 du
// flux au pire décalage, un demi-côté entier de 3 px 2,07e-3 ; 3,5 px passe sous 2e-3 (7 x 7 pixels au lieu de 8 x 8).
const FAINT_HALF_PX: f32 = 2.5;
const FAINT_RATIO: f32 = 16.0;
const MAX_HALF_PX: f32 = 48.0;
const GAUSS_PEAK: f32 = 0.2829421; // 1 / (2 pi sigma^2)
const LUMA: vec3<f32> = vec3<f32>(0.2126, 0.7152, 0.0722); // même vecteur que stars::color::LUMA_WEIGHTS

// Rapport de la valeur d'affichage maximale de la crête au seuil d'invisibilité, `centre` étant la valeur stockée.
fn visibility_ratio(centre: f32) -> f32 {
    return centre * params.exposure.x / params.exposure.y;
}

// Demi-côté (px) du quadrilatère pour un `ratio >= 1` : la gaussienne `centre exp(-r^2 / (2 sigma^2))`, multipliée par
// le plus grand facteur d'exposition possible, descend sous la valeur d'affichage invisible avant le bord.
fn half_extent_px(ratio: f32) -> f32 {
    let r = SIGMA_PX * sqrt(2.0 * log(ratio));
    if (ratio < FAINT_RATIO) {
        return max(ceil(r) + 1.5, FAINT_HALF_PX);
    }
    return clamp(ceil(r) + 1.0, MIN_HALF_PX, MAX_HALF_PX);
}

struct VsIn {
    @builtin(vertex_index) vertex: u32,
    // xyz : direction unitaire à l'époque (repère monde ; repère vue pour le Soleil).
    @location(0) dir_epoch: vec3<f32>,
    // Mouvement propre (rad par an julien).
    @location(1) pm: vec3<f32>,
    // Distance du catalogue (pc).
    @location(2) distance_pc: f32,
    // Éclairement x pré-exposition à la distance du catalogue.
    @location(3) lux_cat: f32,
    // Couleur rgb / max, unorm8 ; renormalisée à Y = 1 ci-dessous.
    @location(4) rgb: vec4<f32>,
};

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    // Position exacte de la source en pixels (origine en haut à gauche) et luminance par unité de flux (1 / sr).
    @location(0) @interpolate(flat) centre_px: vec2<f32>,
    @location(1) @interpolate(flat) flux_per_sr: f32,
    @location(2) @interpolate(flat) colour: vec3<f32>,
};

// Quadrilatère dégénéré : hors du volume de clip, aucun fragment.
fn rejected() -> VsOut {
    var out: VsOut;
    out.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    out.centre_px = vec2<f32>(0.0);
    out.flux_per_sr = 0.0;
    out.colour = vec3<f32>(0.0);
    return out;
}

@vertex
fn vs_main(in: VsIn) -> VsOut {
    // Géométrie d'abord, rejet hors champ AVANT tout calcul de flux : 88 % des étoiles du ciel sont hors champ et ce
    // sommet tourne 4 fois par étoile (le coût de la passe est surtout celui des sommets, mesuré en R3c).
    let u = normalize(in.dir_epoch + in.pm * params.observer.w);
    let p = in.distance_pc * u - params.observer.xyz;
    let d = length(p);
    let v = (params.rot * vec4<f32>(p / d, 0.0)).xyz;
    if (v.z > -1.0e-4) {
        return rejected(); // derrière la caméra
    }
    let t = vec2<f32>(v.x, v.y) / (-v.z); // coordonnées tangentes
    let ndc = t / params.tan_half;
    let px = vec2<f32>((ndc.x * 0.5 + 0.5) * params.viewport_px.x, (0.5 - ndc.y * 0.5) * params.viewport_px.y);
    // Levier 2, première partie : hors de l'image de plus que le plus grand demi-côté possible (MAX_HALF_PX + 1).
    let margin = vec2<f32>(MAX_HALF_PX + 1.0);
    if (any(px < -margin) || any(px > params.viewport_px + margin)) {
        return rejected();
    }
    let ratio_d = in.distance_pc / d;
    let lux = in.lux_cat * ratio_d * ratio_d;
    // Angle solide d'un pixel de coordonnées tangentes t : (2 tx / W)(2 ty / H) / (1 + |t|^2)^(3/2).
    let pixel_tan = 2.0 * params.tan_half / params.viewport_px;
    let omega = pixel_tan.x * pixel_tan.y / pow(1.0 + dot(t, t), 1.5);
    let flux_per_sr = lux / omega;
    let ratio = visibility_ratio(flux_per_sr * GAUSS_PEAK);
    if (!(ratio >= 1.0)) {
        return rejected(); // invisible même à l'exposition maximale (levier 2)
    }
    let half_px = half_extent_px(ratio);
    // Seconde partie : le quadrilatère entier est hors de l'image (la tolérance d'un pixel couvre le décalage de `snapped`).
    if (any(px < vec2<f32>(-half_px - 1.0)) || any(px > params.viewport_px + vec2<f32>(half_px + 1.0))) {
        return rejected();
    }
    let snapped = floor(px) + vec2<f32>(0.5);
    let corner = vec2<f32>(f32(in.vertex & 1u), f32(in.vertex >> 1u)) * 2.0 - 1.0;
    let px_quad = snapped + corner * half_px;
    let ndc_quad = vec2<f32>(px_quad.x / params.viewport_px.x * 2.0 - 1.0, 1.0 - px_quad.y / params.viewport_px.y * 2.0);
    var out: VsOut;
    out.clip = vec4<f32>(ndc_quad, 0.0, 1.0);
    out.centre_px = px;
    out.flux_per_sr = flux_per_sr;
    // Y = 1 : la couleur ne change pas le flux (CA-62 d).
    out.colour = in.rgb.rgb / max(dot(in.rgb.rgb, LUMA), 1.0e-6);
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let d = in.clip.xy - in.centre_px;
    let w = exp(-dot(d, d) / (2.0 * SIGMA_PX * SIGMA_PX)) / (6.2831853 * SIGMA_PX * SIGMA_PX);
    let l = in.flux_per_sr * w;
    return vec4<f32>(l * in.colour, 0.0);
}

// Étoile créée réduite à un point (lot 2 d'E2.1) : même lumière, et la marque d'émetteur (alpha 2) sur tout le
// quadrilatère, dimensionné par la portée visible de l'aile. L'exposition écarte ces pixels et le tonemapping garde leur
// teinte.
@fragment
fn fs_emitter(in: VsOut) -> @location(0) vec4<f32> {
    let d = in.clip.xy - in.centre_px;
    let w = exp(-dot(d, d) / (2.0 * SIGMA_PX * SIGMA_PX)) / (6.2831853 * SIGMA_PX * SIGMA_PX);
    let l = in.flux_per_sr * w;
    return vec4<f32>(l * in.colour, 2.0);
}
