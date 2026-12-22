// Ombre des anneaux sur la planète (lot 2b, `docs/physics/ombres-eclipses.md` § 1.4) : fraction du flux solaire transmise par le
// plan des anneaux jusqu'à un point `x` du globe. Fichier SANS liaison de ressource, comme `shadow.part.wgsl` (à concaténer
// après lui) ; l'inclusion DOIT déclarer, au niveau du module, la bande radiale des anneaux et son échantillonneur :
//   var ring_strip: texture_2d_array<f32>;   var ring_sampler: sampler;
// (`planet/sphere.wgsl` et le noyau de test les déclarent ; l'ordre des déclarations est libre en WGSL).
//
// Un rayon `x -> point du disque solaire` traverse le plan des anneaux (normale `n`, passant par le centre) au rayon `r` ; si
// `inner <= r <= edge` il est atténué de `T = exp(-tau_n(r) / |mu0|)`, `mu0 = n . d` (cosinus depuis la normale ; couche mince,
// `TOL-77` (a)). Le Soleil étendu est échantillonné par 48 rayons en tournesol (rayon `sqrt((i + 1/2) / 48)`, azimut `i` fois l'angle d'or :
// densité uniforme en aire, projections toutes distinctes sur n'importe quel bord) pondérés par l'assombrissement centre-bord
// `I(rho)` (`SH_*` de `shadow.part.wgsl`). `tau_n(r)` suit la bande de texture
// comme `rings.wgsl` : `tau x alpha_tex(u) / <alpha_tex>` par zone (C, B, Cassini, A).

// Un anneau par instance de sphère (miroir de `rings::RingShadowInstance`, 112 octets).
struct RingShadow {
    // xyz : normale du plan (repère vue, unitaire) ; w : 1 si l'ombre des anneaux est active.
    axis: vec4<f32>,
    // x : rayon intérieur (m) ; y : rayon extérieur de la bande, u = 1 (m) ; z : bord de la matière (m).
    extent: vec4<f32>,
    // xyz : Soleil relatif au centre de la planète (m, repère vue) ; w : rayon du Soleil (m).
    sun: vec4<f32>,
    // Zones C, B, Cassini, A : (·, tau / alpha moyen, borne u de la zone, 0).
    layers: array<vec4<f32>, 4>,
};

// Échantillons du disque solaire (miroir de `rings::shadow::SAMPLES` et `GOLDEN_ANGLE_RAD`).
const RING_SAMPLES: u32 = 48u;
const RING_GOLDEN_ANGLE: f32 = 2.399963229728653;

// Transmission d'une traversée du plan sous le cosinus `mu0` depuis la normale (TOL-77 (a)).
fn ring_transmission(tau: f32, mu0: f32) -> f32 {
    return exp(-tau / max(mu0, 1.0e-4));
}

// Profondeur optique normale au rayon `radius` (m) : zone, puis détail radial de la bande (canal alpha).
fn ring_tau(rs: RingShadow, radius: f32) -> f32 {
    let u = clamp((radius - rs.extent.x) / (rs.extent.y - rs.extent.x), 0.0, 1.0);
    var k = rs.layers[3].y;
    if (u < rs.layers[0].z) {
        k = rs.layers[0].y;
    } else if (u < rs.layers[1].z) {
        k = rs.layers[1].y;
    } else if (u < rs.layers[2].z) {
        k = rs.layers[2].y;
    }
    return k * textureSampleLevel(ring_strip, ring_sampler, vec2<f32>(u, 0.5), 0, 0.0).a;
}

// Traversée du plan (normale `n`, par l'origine) par le rayon `x + t d` : `x` = (rayon dans le plan, t) ; `t < 0` : pas de
// traversée devant le point (TOL-77 (b)). Le rayon dans le plan est calculé sur les composantes dans le plan (pas par
// soustraction de grandes coordonnées).
fn ring_plane_hit(x: vec3<f32>, d: vec3<f32>, n: vec3<f32>) -> vec2<f32> {
    let nd = dot(n, d);
    if (abs(nd) < 1.0e-9) {
        return vec2<f32>(0.0, -1.0);
    }
    let t = -dot(n, x) / nd;
    let in_plane = (x - n * dot(n, x)) + t * (d - n * nd);
    return vec2<f32>(length(in_plane), t);
}

// Fraction transmise en `x` (relatif au centre de la planète, repère vue) : moyenne sur le disque solaire.
fn ring_shadow_factor(rs: RingShadow, x: vec3<f32>) -> f32 {
    let s = rs.sun.xyz - x;
    let ds = length(s);
    let s_hat = s / ds;
    let n = rs.axis.xyz;
    // Base du disque solaire LIÉE AU PLAN DES ANNEAUX (e1 horizontal : n x s_hat), jamais à un vecteur d'aide fixe dans le repère
    // de calcul : le motif de 48 rayons, donc les marches de la fraction au pied d'un bord, ne dépend pas du repère (vue, corps,
    // monde). Soleil presque sur l'axe (n x s_hat ~ 0) : base de repli, sans effet visible (disque vu symétrique par rapport au plan).
    let c = cross(n, s_hat);
    var e1 = vec3<f32>(0.0, 0.0, 0.0);
    if (dot(c, c) > 1.0e-6) {
        e1 = normalize(c);
    } else {
        var helper = vec3<f32>(1.0, 0.0, 0.0);
        if (abs(s_hat.x) >= 0.9) {
            helper = vec3<f32>(0.0, 1.0, 0.0);
        }
        e1 = normalize(cross(s_hat, helper));
    }
    let e2 = cross(s_hat, e1);
    var total = 0.0;
    var weights = 0.0;
    for (var i = 0u; i < RING_SAMPLES; i++) {
        let rho = sqrt((f32(i) + 0.5) / f32(RING_SAMPLES));
        let phi = f32(i) * RING_GOLDEN_ANGLE;
        let weight = shadow_limb(rho);
        let point = s + (e1 * cos(phi) + e2 * sin(phi)) * (rho * rs.sun.w);
        let d = normalize(point);
        let hit = ring_plane_hit(x, d, n);
        var transmitted = 1.0;
        if (hit.y > 0.0 && hit.y < ds && hit.x >= rs.extent.x && hit.x <= rs.extent.z) {
            transmitted = ring_transmission(ring_tau(rs, hit.x), abs(dot(n, d)));
        }
        total += weight * transmitted;
        weights += weight;
    }
    return total / weights;
}
