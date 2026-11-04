// Atmosphère (lot R2) : définitions communes aux shaders de tables et de rendu. Modèle de Hillaire 2020, « A Scalable and
// Production Ready Sky and Atmosphere Rendering Technique » (EGSR 2020), équations et paramétrisation de l'article,
// réécrites ici (aucun code recopié du dépôt de référence). Unités : kilomètres, positions relatives au centre de la
// planète ; toutes les luminances sont PAR UNITÉ D'ÉCLAIREMENT SOLAIRE (le rendu multiplie par l'éclairement).

struct Atmosphere {
    // Rayon du sol et du sommet (km), hauteurs d'échelle de Rayleigh et de Mie (km).
    ground_radius: f32,
    top_radius: f32,
    rayleigh_scale_h: f32,
    mie_scale_h: f32,
    // Coefficients (1/km) ; les quatrièmes composantes portent g de Mie, centre et demi-largeur de la couche d'ozone (km).
    rayleigh_scattering: vec3<f32>,
    mie_g: f32,
    mie_scattering: vec3<f32>,
    ozone_center: f32,
    mie_extinction: vec3<f32>,
    ozone_width: f32,
    ozone_absorption: vec3<f32>,
    pad0: f32,
    ground_albedo: vec3<f32>,
    pad1: f32,
};

const PI: f32 = 3.14159265358979;
const TRANSMITTANCE_SIZE: vec2<f32> = vec2<f32>(256.0, 64.0);
const MULTI_SCATTERING_SIZE: f32 = 32.0;

// Densité de l'ozone : tente de demi-largeur `ozone_width` centrée à `ozone_center` (Hillaire, figure 3).
fn ozone_density(a: Atmosphere, h: f32) -> f32 {
    return max(0.0, 1.0 - abs(h - a.ozone_center) / a.ozone_width);
}

// Coefficient d'extinction total (1/km) à l'altitude h (km).
fn extinction(a: Atmosphere, h: f32) -> vec3<f32> {
    return a.rayleigh_scattering * exp(-h / a.rayleigh_scale_h)
        + a.mie_extinction * exp(-h / a.mie_scale_h)
        + a.ozone_absorption * ozone_density(a, h);
}

// Coefficient de diffusion total (1/km) : Rayleigh + Mie.
fn scattering_total(a: Atmosphere, h: f32) -> vec3<f32> {
    return a.rayleigh_scattering * exp(-h / a.rayleigh_scale_h) + a.mie_scattering * exp(-h / a.mie_scale_h);
}

fn rayleigh_phase(cos_theta: f32) -> f32 {
    return 3.0 / (16.0 * PI) * (1.0 + cos_theta * cos_theta);
}

// Cornette-Shanks (Hillaire éq. 3).
fn mie_phase(g: f32, cos_theta: f32) -> f32 {
    let k = 3.0 / (8.0 * PI) * (1.0 - g * g) / (2.0 + g * g);
    return k * (1.0 + cos_theta * cos_theta) / pow(1.0 + g * g - 2.0 * g * cos_theta, 1.5);
}

// Le rayon (r, mu) touche-t-il le sol ?
fn hits_ground(a: Atmosphere, r: f32, mu: f32) -> bool {
    return mu < 0.0 && r * r * (mu * mu - 1.0) + a.ground_radius * a.ground_radius >= 0.0;
}

// Distance de (r, mu) à la sortie de l'atmosphère (km).
fn distance_to_top(a: Atmosphere, r: f32, mu: f32) -> f32 {
    let disc = r * r * (mu * mu - 1.0) + a.top_radius * a.top_radius;
    return max(0.0, -r * mu + sqrt(max(disc, 0.0)));
}

// Paramétrisation de la table de transmittance (Hillaire §4, d'après Bruneton 2008) : (mu, r) -> uv.
fn transmittance_uv(a: Atmosphere, r: f32, mu: f32) -> vec2<f32> {
    let h = sqrt(max(0.0, a.top_radius * a.top_radius - a.ground_radius * a.ground_radius));
    let rho = sqrt(max(0.0, r * r - a.ground_radius * a.ground_radius));
    let d = distance_to_top(a, r, mu);
    let d_min = a.top_radius - r;
    let d_max = rho + h;
    return vec2<f32>((d - d_min) / max(d_max - d_min, 1.0e-6), rho / h);
}

// Inverse : uv -> (r, mu).
fn transmittance_params(a: Atmosphere, uv: vec2<f32>) -> vec2<f32> {
    let h = sqrt(max(0.0, a.top_radius * a.top_radius - a.ground_radius * a.ground_radius));
    let rho = h * uv.y;
    let r = sqrt(rho * rho + a.ground_radius * a.ground_radius);
    let d_min = a.top_radius - r;
    let d_max = rho + h;
    let d = d_min + uv.x * (d_max - d_min);
    var mu = 1.0;
    if (d > 0.0) {
        mu = clamp((h * h - rho * rho - d * d) / (2.0 * r * d), -1.0, 1.0);
    }
    return vec2<f32>(r, mu);
}

// Décalage d'un demi-texel : l'uv 0 est le centre du premier texel, l'uv 1 celui du dernier.
fn texel_uv(uv: vec2<f32>, size: vec2<f32>) -> vec2<f32> {
    return (uv * (size - vec2<f32>(1.0)) + vec2<f32>(0.5)) / size;
}
