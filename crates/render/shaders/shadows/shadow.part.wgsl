// Fonction d'ombre M2 (lot 2a, `docs/physics/ombres-eclipses.md` § 1) : fraction du flux solaire reçue en un point, Soleil
// étendu à assombrissement centre-bord, occultants sphériques. Miroir en f32 de `shadows/disc.rs` (modèle CPU en f64) ; le
// test GPU de CA-120 (b) compare les deux. Fichier SANS liaison de ressource : il est concaténé aux shaders des sphères et
// de l'atmosphère, et au noyau de calcul du test.
//
// Tous les vecteurs sont RELATIFS au récepteur (m, repère vue : rotation seule), calculés en f64 par le CPU : les positions
// du Soleil (1,5e11 m) et des occultants (3,8e8 m) tiennent en f32 sans perdre la géométrie (l'erreur angulaire reste sous
// 1e-7 rad, la pénombre de la Terre vue de la Lune fait 4,6e-3 rad).
//
// Réduction à deux disques : le Soleil de rayon apparent `alpha_s` et l'occultant de rayon apparent `alpha_o`, dont les centres
// sont séparés de `theta`, donnent `a = alpha_o / alpha_s`, `d = theta / alpha_s`. La fraction reçue `F(a, d)` somme, anneau par
// anneau du disque solaire (`rho` en rayons solaires, `mu = sqrt(1 - rho²)`), le flux non masqué : au centre (`rho < a - d`) les
// anneaux sont masqués en entier (forme fermée), entre `|d - a|` et `min(1, d + a)` en partie (arc `theta(rho)`, quadrature de
// Gauss-Legendre à 6 nœuds après le changement de variable `rho = lo + (hi - lo) sin²(pi t / 2)` qui supprime les racines
// carrées des bornes), au-delà pas du tout.

const SHADOW_MAX_OCCLUDERS: u32 = 4u;
// Assombrissement centre-bord, Pierce & Slaughter 1977 (5522 A) ; miroir de `photometry::SUN_LIMB_DARKENING` (test d'egalite).
const SH_A0: f32 = 0.29462;
const SH_A1: f32 = 0.98032;
const SH_A2: f32 = -0.27494;
// Flux total du disque (a 2 pi pres) : a0/2 + a1/3 + a2/4 = 0.405348333.
const SH_TOTAL: f32 = 0.405348333;
const SH_PI: f32 = 3.14159265358979;
const SH_HALF_PI: f32 = 1.57079632679490;

// Nœuds et poids de Gauss-Legendre sur [0, 1] (6 points). Un test vérifie ces valeurs contre `disc::gauss_legendre_unit(8)`.
const SH_GL_T = array<f32, 6>(
    0.03376524289842403, 0.16939530676686776, 0.38069040695840156,
    0.6193095930415985, 0.8306046932331322, 0.9662347571015759,
);
const SH_GL_W = array<f32, 6>(
    0.08566224618958514, 0.18038078652406936, 0.23395696728634552,
    0.23395696728634552, 0.18038078652406936, 0.08566224618958514,
);

// Occultants d'un récepteur (miroir de `shadows::ShadowSet`, 160 octets).
struct ShadowSet {
    // xyz : Soleil relatif au récepteur (m) ; w : rayon du Soleil affiché (m).
    sun: vec4<f32>,
    // x : nombre d'occultants (<= SHADOW_MAX_OCCLUDERS).
    info: vec4<u32>,
    // xyz : centre relatif au récepteur (m) ; w : rayon de l'ombre (m, rayon agrandi de Danjon pour la Terre).
    occ: array<vec4<f32>, 4>,
    // x : 1 si l'occultant a une atmosphère réfractante (Lune cuivrée).
    aux: array<vec4<f32>, 4>,
};

// Flux cumulé `integrale de 0 a mu de I(mu') mu' dmu'`.
fn shadow_core(mu: f32) -> f32 {
    return mu * mu * (0.5 * SH_A0 + mu * (SH_A1 / 3.0 + mu * SH_A2 * 0.25));
}

fn shadow_limb(rho: f32) -> f32 {
    let mu = sqrt(max(1.0 - rho * rho, 0.0));
    return SH_A0 + mu * (SH_A1 + mu * SH_A2);
}

// Fraction du flux solaire reçue : occultant de rayon apparent `a`, séparation `d` (rayons apparents du Soleil).
fn shadow_visible_fraction(a: f32, d: f32) -> f32 {
    if (d >= 1.0 + a) {
        return 1.0;
    }
    if (a >= d + 1.0) {
        return 0.0;
    }
    let rc = max(a - d, 0.0);
    let mu_c = sqrt(max(1.0 - rc * rc, 0.0));
    var covered = SH_TOTAL - shadow_core(mu_c);
    let lo = abs(d - a);
    let hi = min(1.0, d + a);
    if (hi > lo) {
        var ring = 0.0;
        for (var k = 0u; k < 6u; k++) {
            let t = SH_GL_T[k];
            let s = sin(SH_HALF_PI * t);
            let rho = lo + (hi - lo) * s * s;
            let drho = (hi - lo) * SH_HALF_PI * sin(SH_PI * t);
            // rho² + d² - a² = rho² + (d - a)(d + a) : évite la soustraction de deux grands carrés quand a et d sont grands.
            let cos_theta = clamp((rho * rho + (d - a) * (d + a)) / max(2.0 * rho * d, 1.0e-12), -1.0, 1.0);
            ring += SH_GL_W[k] * shadow_limb(rho) * acos(cos_theta) / SH_PI * rho * drho;
        }
        covered += ring;
    }
    return 1.0 - clamp(covered / SH_TOTAL, 0.0, 1.0);
}

// Fraction reçue en `x` (relatif au récepteur) du Soleil `sun` (xyz relatif, w rayon) occulté par la sphère `occ`.
fn shadow_occluder_fraction(x: vec3<f32>, sun: vec4<f32>, occ: vec4<f32>) -> f32 {
    let s = sun.xyz - x;
    let o = occ.xyz - x;
    let ds = length(s);
    let dov = length(o);
    if (dov <= occ.w) {
        return 0.0; // le point est dans l'occultant
    }
    if (ds <= sun.w || dov > ds) {
        return 1.0; // dans le Soleil, ou occultant derrière le Soleil
    }
    let sun_dir = s / ds;
    let occ_dir = o / dov;
    // Rejet exact des disques disjoints (theta >= alpha_s + alpha_o => F = 1) sans trigonométrie : tant que la somme des demi-
    // angles reste sous pi/2 et que les deux directions sont du même côté, theta > somme <=> sin(theta) > sin(somme). Marge de
    // 0,1 % : une erreur d'arrondi f32 ne peut que faire retomber dans le calcul complet (qui rend 1), jamais rejeter à tort.
    let sin_s = sun.w / ds;
    let sin_o = occ.w / dov;
    let cos_s = sqrt(max(1.0 - sin_s * sin_s, 0.0));
    let cos_o = sqrt(max(1.0 - sin_o * sin_o, 0.0));
    if (dot(sun_dir, occ_dir) > 0.0 && cos_s * cos_o - sin_s * sin_o > 0.0
        && length(cross(sun_dir, occ_dir)) > (sin_s * cos_o + cos_s * sin_o) * 1.001 + 1.0e-7) {
        return 1.0;
    }
    let alpha_s = asin(sun.w / ds);
    let alpha_o = asin(occ.w / dov);
    let theta = atan2(length(cross(sun_dir, occ_dir)), dot(sun_dir, occ_dir));
    return shadow_visible_fraction(alpha_o / alpha_s, theta / alpha_s);
}

// Plusieurs occultants : F = max(0, 1 - somme (1 - F_i)) (exact si les zones masquées du disque sont disjointes).
fn shadow_sun_fraction(set_: ShadowSet, x: vec3<f32>) -> f32 {
    var hidden = 0.0;
    let count = min(set_.info.x, SHADOW_MAX_OCCLUDERS);
    for (var i = 0u; i < count; i++) {
        hidden += 1.0 - shadow_occluder_fraction(x, set_.sun, set_.occ[i]);
    }
    return max(1.0 - hidden, 0.0);
}
