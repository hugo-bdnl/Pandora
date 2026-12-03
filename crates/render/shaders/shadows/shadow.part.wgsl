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

// Occultants d'un récepteur (miroir de `shadows::ShadowSet`, 240 octets).
struct ShadowSet {
    // xyz : Soleil relatif au récepteur (m) ; w : rayon du Soleil affiché (m).
    sun: vec4<f32>,
    // x : nombre d'occultants (<= SHADOW_MAX_OCCLUDERS).
    info: vec4<u32>,
    // xyz : centre relatif au récepteur (m) ; w : rayon de l'ombre (m, rayon agrandi de Danjon pour la Terre).
    occ: array<vec4<f32>, 4>,
    // x : 1 si l'occultant a une atmosphère réfractante (Lune cuivrée).
    aux: array<vec4<f32>, 4>,
    // xyz : pôle de l'occultant (unitaire) ; w : rapport polaire / équatorial c / a (1 : sphère de rayon occ.w ; < 1 : ellipsoïde
    // de révolution de demi-axe équatorial occ.w, lot 2b).
    pole: array<vec4<f32>, 4>,
    // xyz : direction unitaire vers le Soleil ; w : distance (m) (occultants ellipsoïdaux, lot 2b).
    sun_dir: vec4<f32>,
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

// ---------------------------------------------------------------------------------------------------------------------------
// Occultant ellipsoïdal (lot 2b, miroir de `shadows/ellipsoid.rs`, voir sa documentation). Dilatation A v = v + st (v . k) k qui
// ramène l'ellipsoïde à la sphère de rayon a ; conique q(p) = q0 + g . p + (1/2) p^T H p de la région masquée du disque solaire
// (p en rayons apparents du Soleil, plan tangent à la direction du Soleil).

const SH_ELLIPSE_SECTORS: u32 = 64u;

fn sh_stretch(v: vec3<f32>, k: vec3<f32>, st: f32) -> vec3<f32> {
    return v + st * dot(v, k) * k;
}

// `F` pour un cercle occultant de rayon a, de centre à la distance d du centre du Soleil, avec d² - a² = d2ma donné (pas de
// différence de deux grands rayons) ; miroir de `ellipsoid::covered_fraction_offset`.
fn shadow_visible_fraction_offset(a: f32, d: f32, d2ma: f32) -> f32 {
    let diff = d2ma / (d + a);
    if (diff >= 1.0) {
        return 1.0;
    }
    if (-diff >= 1.0) {
        return 0.0;
    }
    let rc = max(-diff, 0.0);
    let mu_c = sqrt(max(1.0 - rc * rc, 0.0));
    var covered = SH_TOTAL - shadow_core(mu_c);
    let lo = abs(diff);
    let hi = min(1.0, d + a);
    if (hi > lo) {
        var ring = 0.0;
        for (var k = 0u; k < 6u; k++) {
            let t = SH_GL_T[k];
            let s = sin(SH_HALF_PI * t);
            let rho = lo + (hi - lo) * s * s;
            let drho = (hi - lo) * SH_HALF_PI * sin(SH_PI * t);
            let cos_theta = clamp((rho * rho + d2ma) / max(2.0 * rho * d, 1.0e-12), -1.0, 1.0);
            ring += SH_GL_W[k] * shadow_limb(rho) * acos(cos_theta) / SH_PI * rho * drho;
        }
        covered += ring;
    }
    return 1.0 - clamp(covered / SH_TOTAL, 0.0, 1.0);
}

fn sh_conic_value(q0: f32, g: vec2<f32>, h: vec3<f32>, p: vec2<f32>) -> f32 {
    return q0 + dot(g, p) + 0.5 * (h.x * p.x * p.x + 2.0 * h.y * p.x * p.y + h.z * p.y * p.y);
}

fn sh_conic_gradient(g: vec2<f32>, h: vec3<f32>, p: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(g.x + h.x * p.x + h.y * p.y, g.y + h.y * p.x + h.z * p.y);
}

// Flux de I (a 1 pres) le long du rayon `centre + r u`, de r = 0 a min(r_max, sortie du disque unité) ; |centre| < 1.
fn sh_radial_flux(centre: vec2<f32>, u: vec2<f32>, r_max: f32) -> f32 {
    let b = dot(centre, u);
    let c2 = dot(centre, centre);
    let big_r2 = max(1.0 - (c2 - b * b), 1.0e-12);
    let big_r = sqrt(big_r2);
    let rm = min(r_max, -b + big_r);
    let x1 = rm + b;
    let root1 = sqrt(max(big_r2 - x1 * x1, 0.0));
    let root0 = sqrt(max(big_r2 - b * b, 0.0));
    let part1 = -root1 * root1 * root1 / 3.0 - b * (0.5 * x1 * root1 + 0.5 * big_r2 * asin(clamp(x1 / big_r, -1.0, 1.0)));
    let part0 = -root0 * root0 * root0 / 3.0 - b * (0.5 * b * root0 + 0.5 * big_r2 * asin(clamp(b / big_r, -1.0, 1.0)));
    return SH_A0 * rm * rm * 0.5 + SH_A1 * (part1 - part0)
        + SH_A2 * ((1.0 - c2) * rm * rm * 0.5 - 2.0 * b * rm * rm * rm / 3.0 - rm * rm * rm * rm * 0.25);
}

// Fraction reçue en `x` (relatif au récepteur) : Soleil `sun` (xyz relatif, w rayon) occulté par l'ellipsoïde de centre `occ.xyz`,
// de demi-axe équatorial `occ.w`, de pôle `pole.xyz` et de rapport c / a `pole.w`.
fn shadow_ellipsoid_fraction(x: vec3<f32>, sun_dir: vec4<f32>, sun_radius: f32, occ: vec4<f32>, pole: vec4<f32>) -> f32 {
    let a = occ.w;
    let k = pole.xyz;
    let st = 1.0 / pole.w - 1.0;
    // Direction du Soleil vue de `x` : `normalize(dir - x / D)`, sans former `sun - x` (grandes coordonnées).
    let s_unit = sun_dir.xyz - x / sun_dir.w;
    let ds = sun_dir.w * length(s_unit);
    if (ds <= sun_radius) {
        return 1.0;
    }
    let e = occ.xyz - x;
    let inside = sh_stretch(-e, k, st);
    if (dot(inside, inside) < a * a) {
        return 0.0;
    }
    let s_hat = normalize(s_unit);
    if (dot(e, s_hat) - a > ds) {
        return 1.0;
    }
    let t_s = sun_radius / sqrt(max(ds * ds - sun_radius * sun_radius, 1.0));
    var helper = vec3<f32>(1.0, 0.0, 0.0);
    if (abs(s_hat.x) >= 0.9) {
        helper = vec3<f32>(0.0, 1.0, 0.0);
    }
    let e1 = normalize(cross(s_hat, helper));
    let e2 = cross(s_hat, e1);
    let ep = sh_stretch(e, k, st);
    let v0 = sh_stretch(s_hat, k, st);
    let f1 = sh_stretch(e1, k, st);
    let f2 = sh_stretch(e2, k, st);
    if (dot(ep, v0) <= 0.0) {
        return 1.0;
    }
    let c0 = cross(ep, v0);
    let k1 = cross(ep, f1);
    let k2 = cross(ep, f2);
    let a2 = a * a;
    let q0 = a2 * dot(v0, v0) - dot(c0, c0);
    let g = vec2<f32>(2.0 * t_s * (a2 * dot(v0, f1) - dot(c0, k1)), 2.0 * t_s * (a2 * dot(v0, f2) - dot(c0, k2)));
    let t2 = 2.0 * t_s * t_s;
    let h = vec3<f32>(t2 * (a2 * dot(f1, f1) - dot(k1, k1)), t2 * (a2 * dot(f1, f2) - dot(k1, k2)), t2 * (a2 * dot(f2, f2) - dot(k2, k2)));
    // Valeurs propres de H et bornes de q sur le disque unité.
    let mean = 0.5 * (h.x + h.z);
    let spread = sqrt(0.25 * (h.x - h.z) * (h.x - h.z) + h.y * h.y);
    let lmin = mean - spread;
    let lmax = mean + spread;
    let gn = length(g);
    if (q0 + gn + 0.5 * max(lmax, 0.0) < 0.0) {
        return 1.0;
    }
    if (q0 - gn + 0.5 * min(lmin, 0.0) > 0.0) {
        return 0.0;
    }
    if (lmax < 0.0) {
        // Ellipse : centre c_e = - H^-1 g.
        let det = h.x * h.z - h.y * h.y;
        let centre = vec2<f32>(-(h.z * g.x - h.y * g.y) / det, -(-h.y * g.x + h.x * g.y) / det);
        if (length(centre) < 1.0) {
            let qc = sh_conic_value(q0, g, h, centre);
            if (qc <= 0.0) {
                return 1.0;
            }
            let dphi = 2.0 * SH_PI / f32(SH_ELLIPSE_SECTORS);
            var sum = 0.0;
            for (var j = 0u; j < SH_ELLIPSE_SECTORS; j++) {
                let phi = (f32(j) + 0.5) * dphi;
                let u = vec2<f32>(cos(phi), sin(phi));
                let hq = h.x * u.x * u.x + 2.0 * h.y * u.x * u.y + h.z * u.y * u.y;
                sum += sh_radial_flux(centre, u, sqrt(-2.0 * qc / hq));
            }
            return 1.0 - clamp(sum * dphi / (2.0 * SH_PI * SH_TOTAL), 0.0, 1.0);
        }
    }
    // Cercle osculateur de la frontière au point le plus proche du centre du Soleil.
    var p = vec2<f32>(0.0, 0.0);
    for (var i = 0u; i < 2u; i++) {
        let grad = sh_conic_gradient(g, h, p);
        let n2 = dot(grad, grad);
        if (n2 > 1.0e-30) {
            p = p - grad * (sh_conic_value(q0, g, h, p) / n2);
        }
    }
    let grad = sh_conic_gradient(g, h, p);
    let gmag = length(grad);
    if (gmag < 1.0e-30) {
        return select(1.0, 0.0, q0 > 0.0);
    }
    let n = grad / gmag;
    let tang = vec2<f32>(-n.y, n.x);
    let curv = max(-(h.x * tang.x * tang.x + 2.0 * h.y * tang.x * tang.y + h.z * tang.y * tang.y) / gmag, 1.0e-12);
    let radius = 1.0 / curv;
    let d2ma = dot(p, p) + 2.0 * radius * dot(p, n);
    let d = radius + d2ma / (radius + sqrt(max(radius * radius + d2ma, 0.0)));
    return shadow_visible_fraction_offset(radius, d, d2ma);
}

// Plusieurs occultants : F = max(0, 1 - somme (1 - F_i)) (exact si les zones masquées du disque sont disjointes).
fn shadow_sun_fraction(set_: ShadowSet, x: vec3<f32>) -> f32 {
    var hidden = 0.0;
    let count = min(set_.info.x, SHADOW_MAX_OCCLUDERS);
    for (var i = 0u; i < count; i++) {
        if (set_.pole[i].w < 1.0) {
            hidden += 1.0 - shadow_ellipsoid_fraction(x, set_.sun_dir, set_.sun.w, set_.occ[i], set_.pole[i]);
        } else {
            hidden += 1.0 - shadow_occluder_fraction(x, set_.sun, set_.occ[i]);
        }
    }
    return max(1.0 - hidden, 0.0);
}
