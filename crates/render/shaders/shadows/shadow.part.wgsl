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

// Intégrale par cordes de la conique (miroir de `ellipsoid::chord_covered`, voir sa documentation) : utilisée quand le rayon de
// courbure de la frontière est inférieur à SH_CHORD_RADIUS_MAX rayons solaires (la Lune dans la pénombre de la Terre, R_o de 3 à 4) ;
// au-delà, le cercle osculateur est exact à 1,2e-5. L'intégrale en theta (x = sin theta) est découpée aux croisements frontière-limbe
// (changements de signe de q sur le limbe, échantillonné en 8 pas de pi / 8 puis raffiné par fausse position d'Illinois) et aux cordes tangentes
// (discriminant nul) : chaque morceau est analytique, intégré par 8 nœuds de Gauss-Legendre (nœuds et poids sur [0, 1]).
const SH_CHORD_RADIUS_MAX: f32 = 20.0;
const SH_CHORD_NODES: u32 = 8u;
const SH_CHORD_SCAN: u32 = 8u;
const SH_CHORD_REFINE: u32 = 10u;
const SH_CHORD_NONE: f32 = 10.0;
const SH_CHORD_U = array<f32, 8>(
    0.0198550718, 0.101666761, 0.237233795, 0.408282679, 0.591717321, 0.762766205, 0.898333239, 0.980144928,
);
const SH_CHORD_W = array<f32, 8>(
    0.0506142681, 0.111190517, 0.156853323, 0.181341892, 0.181341892, 0.156853323, 0.111190517, 0.0506142681,
);
// sin et cos de theta_i = -pi/2 + pi i / 8, i = 0..8.
const SH_SCAN_S = array<f32, 9>(-1.0, -0.923879533, -0.707106781, -0.382683432, 0.0, 0.382683432, 0.707106781, 0.923879533, 1.0);
const SH_SCAN_C = array<f32, 9>(0.0, 0.382683432, 0.707106781, 0.923879533, 1.0, 0.923879533, 0.707106781, 0.382683432, 0.0);

// Flux de I (a 1 pres) de la corde de demi-longueur l, de 0 a s (impair en s).
fn sh_chord_flux(l: f32, s_in: f32) -> f32 {
    let s = clamp(s_in, -l, l);
    let root = sqrt(max(l * l - s * s, 0.0));
    var asn = 0.0;
    if (l > 0.0) {
        asn = asin(clamp(s / l, -1.0, 1.0));
    }
    return SH_A0 * s + SH_A1 * (0.5 * s * root + 0.5 * l * l * asn) + SH_A2 * (l * l * s - s * s * s / 3.0);
}

// `sh_chord_flux(l, l)` : demi-corde entière, sans racine ni arc sinus.
fn sh_chord_flux_half(l: f32) -> f32 {
    return SH_A0 * l + SH_A1 * 0.25 * SH_PI * l * l + SH_A2 * (2.0 / 3.0) * l * l * l;
}

struct ShChordFrame {
    qa: f32,
    gn: f32,
    h_nn: f32,
    h_tn: f32,
    h_tt: f32,
    q0: f32,
}

// Racines (triées) de q sur la corde : qa s^2 + qb s + qc ; sans racine : toutes deux en l.
fn sh_chord_roots(qa: f32, qb: f32, qc: f32, l: f32) -> vec2<f32> {
    var r1 = l;
    var r2 = l;
    if (abs(qa) > 1.0e-6 * max(abs(qb) + abs(qc), 1.0e-30)) {
        let disc = qb * qb - 4.0 * qa * qc;
        if (disc > 0.0) {
            var sgn = 1.0;
            if (qb < 0.0) {
                sgn = -1.0;
            }
            let big = -0.5 * (qb + sgn * sqrt(disc));
            let u1 = big / qa;
            var u2 = u1;
            if (big != 0.0) {
                u2 = qc / big;
            }
            r1 = min(u1, u2);
            r2 = max(u1, u2);
        }
    } else if (qb != 0.0) {
        r1 = -qc / qb;
        r2 = r1;
    }
    return vec2<f32>(r1, r2);
}

// Nature d'un intervalle entre deux bornes (corde du milieu) : 0 = cordes toutes éclairées, 1 = toutes masquées, 2 = coupées.
fn sh_chord_interval_kind(f: ShChordFrame, theta_mid: f32) -> u32 {
    let x = sin(theta_mid);
    let l = cos(theta_mid);
    let qb = f.gn + f.h_tn * x;
    let qc = f.q0 + 0.5 * f.h_tt * x * x;
    let r = sh_chord_roots(f.qa, qb, qc, l);
    if ((r.x > -l && r.x < l) || (r.y > -l && r.y < l)) {
        return 2u;
    }
    if (qc > 0.0) {
        return 1u;
    }
    return 0u;
}

// Flux du disque solaire entier dans la bande theta de a à b (cordes entières, forme fermée).
fn sh_full_strip_flux(a: f32, b: f32) -> f32 {
    let sa = sin(a);
    let sb = sin(b);
    let s2a = sin(2.0 * a);
    let s2b = sin(2.0 * b);
    let c2 = 0.5 * (b - a) + 0.25 * (s2b - s2a);
    let c3 = (sb - sa) - (sb * sb * sb - sa * sa * sa) / 3.0;
    let c4 = 0.375 * (b - a) + 0.25 * (s2b - s2a) + (sin(4.0 * b) - sin(4.0 * a)) / 32.0;
    return 2.0 * (SH_A0 * c2 + SH_A1 * 0.25 * SH_PI * c3 + SH_A2 * (2.0 / 3.0) * c4);
}

// Flux masqué par la corde x = sin theta (demi-longueur l = cos theta), multiplié par l (dx = l d theta).
fn sh_chord_slice(f: ShChordFrame, theta: f32) -> f32 {
    let x = sin(theta);
    let l = cos(theta);
    let qa = f.qa;
    let qb = f.gn + f.h_tn * x;
    let qc = f.q0 + 0.5 * f.h_tt * x * x;
    let r = sh_chord_roots(qa, qb, qc, l);
    let r1 = r.x;
    let r2 = r.y;
    let c1 = clamp(r1, -l, l);
    let c2 = clamp(r2, -l, l);
    let half = sh_chord_flux_half(l);
    var psi1 = half;
    if (c1 <= -l) {
        psi1 = -half;
    } else if (c1 < l) {
        psi1 = sh_chord_flux(l, c1);
    }
    var psi2 = half;
    if (c2 <= -l) {
        psi2 = -half;
    } else if (c2 < l) {
        psi2 = sh_chord_flux(l, c2);
    }
    var covered = 0.0;
    if (qa * (0.5 * (-l + c1)) * (0.5 * (-l + c1)) + qb * 0.5 * (-l + c1) + qc > 0.0) {
        covered += psi1 + half;
    }
    if (qa * (0.5 * (c1 + c2)) * (0.5 * (c1 + c2)) + qb * 0.5 * (c1 + c2) + qc > 0.0) {
        covered += psi2 - psi1;
    }
    if (qa * (0.5 * (c2 + l)) * (0.5 * (c2 + l)) + qb * 0.5 * (c2 + l) + qc > 0.0) {
        covered += half - psi2;
    }
    return covered * l;
}

// Flux masqué par les cordes de theta dans [lo, hi] (borne sans point anguleux) : forme fermée si toutes les cordes sont
// entières, sinon 8 nœuds de Gauss-Legendre.
fn sh_chord_piece(f: ShChordFrame, lo: f32, hi: f32) -> f32 {
    let width = hi - lo;
    if (width < 1.0e-6) {
        return 0.0;
    }
    let kind = sh_chord_interval_kind(f, lo + 0.5 * width);
    if (kind == 1u) {
        return sh_full_strip_flux(lo, hi);
    }
    var piece = 0.0;
    if (kind == 2u) {
        for (var j = 0u; j < SH_CHORD_NODES; j++) {
            piece += SH_CHORD_W[j] * sh_chord_slice(f, lo + width * SH_CHORD_U[j]);
        }
    }
    return piece * width;
}

fn sh_chord_covered(q0: f32, g: vec2<f32>, h: vec3<f32>) -> f32 {
    let gn = length(g);
    var n = vec2<f32>(1.0, 0.0);
    if (gn > 1.0e-30) {
        n = g / gn;
    }
    let t = vec2<f32>(-n.y, n.x);
    let hn = vec2<f32>(h.x * n.x + h.y * n.y, h.y * n.x + h.z * n.y);
    let h_nn = dot(n, hn);
    var f: ShChordFrame;
    f.qa = 0.5 * h_nn;
    f.gn = gn;
    f.h_nn = h_nn;
    f.h_tn = dot(t, hn);
    f.h_tt = h.x * t.x * t.x + 2.0 * h.y * t.x * t.y + h.z * t.y * t.y;
    f.q0 = q0;

    // Cordes tangentes à la frontière : discriminant (gn + h_tn x)^2 - 2 h_nn (q0 + h_tt x^2 / 2) = A x^2 + B x + C ; theta de
    // chaque racine (SH_CHORD_NONE si hors du limbe).
    var tangent = vec2<f32>(SH_CHORD_NONE, SH_CHORD_NONE);
    let da = f.h_tn * f.h_tn - f.h_nn * f.h_tt;
    let db = 2.0 * gn * f.h_tn;
    let dc = gn * gn - 2.0 * f.h_nn * q0;
    if (abs(da) > 1.0e-6 * max(abs(db) + abs(dc), 1.0e-30)) {
        let dd = db * db - 4.0 * da * dc;
        if (dd > 0.0) {
            var sgn = 1.0;
            if (db < 0.0) {
                sgn = -1.0;
            }
            let big = -0.5 * (db + sgn * sqrt(dd));
            let x1 = big / da;
            var x2 = 0.0;
            if (big != 0.0) {
                x2 = dc / big;
            }
            if (abs(x1) < 1.0) {
                tangent.x = asin(x1);
            }
            if (abs(x2) < 1.0) {
                tangent.y = asin(x2);
            }
        }
    }

    // Balayage de theta par cellules de pi / 8 : chaque cellule fournit au plus un croisement frontière-limbe par signe de s
    // (changement de signe de q sur le limbe, raffiné par fausse position d'Illinois) et les tangences qu'elle contient. Les bornes sont
    // consommées dans l'ordre croissant par UNE boucle à un seul appel de `sh_chord_piece` (pas de tableau, pas de déroulage :
    // tout reste en registres et le code reste court).
    let step = SH_PI / f32(SH_CHORD_SCAN);
    var total = 0.0;
    var lo = -SH_HALF_PI;
    var base_prev = f.q0 + 0.5 * f.h_tt * SH_SCAN_S[0] * SH_SCAN_S[0] + 0.5 * f.h_nn * SH_SCAN_C[0] * SH_SCAN_C[0];
    var side_prev = SH_SCAN_C[0] * (gn + f.h_tn * SH_SCAN_S[0]);
    var cell = 0u;
    var sorted = vec4<f32>(SH_CHORD_NONE, SH_CHORD_NONE, SH_CHORD_NONE, SH_CHORD_NONE);
    var kpos = 4u;
    loop {
        var hi = SH_CHORD_NONE;
        if (kpos < 4u && sorted[kpos] < SH_CHORD_NONE) {
            hi = sorted[kpos];
            kpos += 1u;
        } else {
            kpos = 4u;
            loop {
                if (cell >= SH_CHORD_SCAN) {
                    hi = SH_HALF_PI;
                    break;
                }
                let sn = SH_SCAN_S[cell + 1u];
                let cn = SH_SCAN_C[cell + 1u];
                let base_next = f.q0 + 0.5 * f.h_tt * sn * sn + 0.5 * f.h_nn * cn * cn;
                let side_next = cn * (gn + f.h_tn * sn);
                let cell_a = -SH_HALF_PI + step * f32(cell);
                let cell_b = cell_a + step;
                var v = vec4<f32>(SH_CHORD_NONE, SH_CHORD_NONE, SH_CHORD_NONE, SH_CHORD_NONE);
                for (var k = 0u; k < 2u; k++) {
                    var sigma = 1.0;
                    if (k == 1u) {
                        sigma = -1.0;
                    }
                    let fa0 = base_prev + sigma * side_prev;
                    let fb0 = base_next + sigma * side_next;
                    if ((fa0 < 0.0) != (fb0 < 0.0)) {
                        var a = cell_a;
                        var b = cell_b;
                        var fa = fa0;
                        var fb = fb0;
                        var c = a;
                        var side = 0;
                        for (var r = 0u; r < SH_CHORD_REFINE; r++) {
                            c = (a * fb - b * fa) / (fb - fa);
                            let xs = sin(c);
                            let ls = cos(c);
                            let fc = f.q0 + 0.5 * f.h_tt * xs * xs + 0.5 * f.h_nn * ls * ls + sigma * ls * (gn + f.h_tn * xs);
                            if (fc == 0.0) {
                                break;
                            }
                            // Illinois : la valeur de la borne conservée deux fois de suite est divisée par deux.
                            if ((fc < 0.0) == (fb < 0.0)) {
                                b = c;
                                fb = fc;
                                if (side == -1) {
                                    fa *= 0.5;
                                }
                                side = -1;
                            } else {
                                a = c;
                                fa = fc;
                                if (side == 1) {
                                    fb *= 0.5;
                                }
                                side = 1;
                            }
                        }
                        if (k == 0u) {
                            v.x = c;
                        } else {
                            v.y = c;
                        }
                    }
                }
                if (tangent.x > cell_a && tangent.x <= cell_b) {
                    v.z = tangent.x;
                }
                if (tangent.y > cell_a && tangent.y <= cell_b) {
                    v.w = tangent.y;
                }
                base_prev = base_next;
                side_prev = side_next;
                cell += 1u;
                if (v.x < SH_CHORD_NONE || v.y < SH_CHORD_NONE || v.z < SH_CHORD_NONE || v.w < SH_CHORD_NONE) {
                    // Réseau de tri de 4 valeurs.
                    let t0 = min(v.x, v.y);
                    let t1 = max(v.x, v.y);
                    let t2 = min(v.z, v.w);
                    let t3 = max(v.z, v.w);
                    let u0 = min(t0, t2);
                    let u2 = max(t0, t2);
                    let u1 = min(t1, t3);
                    let u3 = max(t1, t3);
                    sorted = vec4<f32>(u0, min(u1, u2), max(u1, u2), u3);
                    hi = sorted[0];
                    kpos = 1u;
                    break;
                }
            }
        }
        total += sh_chord_piece(f, lo, hi);
        lo = hi;
        if (hi >= SH_HALF_PI) {
            break;
        }
    }
    return total;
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
    if (radius < SH_CHORD_RADIUS_MAX) {
        return 1.0 - clamp(sh_chord_covered(q0, g, h) / (2.0 * SH_PI * SH_TOTAL), 0.0, 1.0);
    }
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
