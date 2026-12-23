// Aperçu d'orbite (EF-49) : trait pointillé et emplacement de l'astre à créer, dans la couche de glyphes (valeurs
// d'affichage prémultipliées). Géométrie en pixels calculée par le CPU. Mélange « maximum » : les jointures et les
// recouvrements du trait ne s'additionnent pas. Profondeur testée contre les corps opaques, jamais écrite.

struct View {
    tan_half: vec2<f32>,
    near: f32,
    pad: f32,
    viewport_px: vec2<f32>,
    pad2: vec2<f32>,
};

@group(0) @binding(0) var<uniform> view: View;

// Bleu pâle : aucun astre, marqueur ni orbite réelle n'a cette couleur.
const COLOR: vec3<f32> = vec3<f32>(0.46, 0.80, 1.0);
const PERIOD: f32 = 15.0;
const DASH: f32 = 9.5;
// Demi-largeur du trait (1,8 px de large) et du liseré sombre qui le détache d'un fond clair.
const HALF: f32 = 0.9;
const HALO: f32 = 2.4;
const HALO_ALPHA: f32 = 0.6;
const LINE_ALPHA: f32 = 0.95;
const GHOST_FILL_ALPHA: f32 = 0.16;
const RETICLE_PX: f32 = 9.0;
const TAU: f32 = 6.28318530717959;

const KIND_LINE: f32 = 0.0;
const KIND_GHOST: f32 = 1.0;
const KIND_RETICLE: f32 = 2.0;

struct VsIn {
    @builtin(vertex_index) vertex: u32,
    // Trait : a.xy, b.xy (px). Astre : direction du centre (repère vue, unitaire), rayon angulaire (rad).
    // Repère : centre (px).
    @location(0) p0: vec4<f32>,
    // Trait : profondeur en a et en b, abscisse du début (px). Astre : distance (m), rayon (px). Repère : profondeur.
    // w : genre.
    @location(1) p1: vec4<f32>,
    // Rectangle en pixels (astre seulement) : coin min, coin max.
    @location(2) rect: vec4<f32>,
};

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) px: vec2<f32>,
    @location(1) @interpolate(flat) p0: vec4<f32>,
    @location(2) @interpolate(flat) p1: vec4<f32>,
};

fn to_ndc(px: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(px.x / view.viewport_px.x * 2.0 - 1.0, 1.0 - px.y / view.viewport_px.y * 2.0);
}

@vertex
fn vs_main(in: VsIn) -> VsOut {
    let corner = vec2<f32>(f32(in.vertex & 1u), f32(in.vertex >> 1u));
    var px: vec2<f32>;
    var depth = 0.0;
    if (in.p1.w == KIND_LINE) {
        let a = in.p0.xy;
        let b = in.p0.zw;
        let len = length(b - a);
        var dir = vec2<f32>(1.0, 0.0);
        if (len > 1.0e-4) {
            dir = (b - a) / len;
        }
        let normal = vec2<f32>(-dir.y, dir.x);
        let reach = HALO + 1.0;
        let along = mix(-reach, len + reach, corner.x);
        px = a + dir * along + normal * (corner.y * 2.0 - 1.0) * reach;
        // La profondeur reverse-Z est affine à l'écran : prolongée avec le trait.
        let u = clamp(along / max(len, 1.0), -1.0, 2.0);
        depth = clamp(mix(in.p1.x, in.p1.y, u), 0.0, 1.0);
    } else if (in.p1.w == KIND_GHOST) {
        px = mix(in.rect.xy, in.rect.zw, corner);
    } else {
        px = in.p0.xy + (corner * 2.0 - 1.0) * (RETICLE_PX + HALO + 1.0);
        depth = in.p1.x;
    }
    var out: VsOut;
    out.clip = vec4<f32>(to_ndc(px), depth, 1.0);
    out.px = px;
    out.p0 = in.p0;
    out.p1 = in.p1;
    return out;
}

struct FsOut {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

// Couverture du pointillé à l'abscisse `s` (px), trait allongé de `grow` de chaque côté.
fn dash(s: f32, grow: f32) -> f32 {
    let q = abs(fract((s - DASH * 0.5) / PERIOD + 0.5) - 0.5) * PERIOD;
    return clamp(DASH * 0.5 + grow - q + 0.5, 0.0, 1.0);
}

// Trait et liseré à la distance `d` (px) de la ligne.
fn stroke(d: f32, core_mask: f32, halo_mask: f32) -> vec4<f32> {
    let core = clamp(HALF + 0.5 - d, 0.0, 1.0) * core_mask * LINE_ALPHA;
    let halo = clamp(HALO + 0.5 - d, 0.0, 1.0) * halo_mask * HALO_ALPHA;
    return vec4<f32>(COLOR * core, core + halo * (1.0 - core));
}

@fragment
fn fs_main(in: VsOut) -> FsOut {
    var out: FsOut;
    out.depth = in.clip.z;
    if (in.p1.w == KIND_LINE) {
        let a = in.p0.xy;
        let ab = in.p0.zw - a;
        let len = length(ab);
        var dir = vec2<f32>(1.0, 0.0);
        if (len > 1.0e-4) {
            dir = ab / len;
        }
        let rel = in.px - a;
        let along = dot(rel, dir);
        let d = length(rel - dir * clamp(along, 0.0, len));
        let s = in.p1.z + along;
        out.color = stroke(d, dash(s, 0.0), dash(s, 1.0));
    } else if (in.p1.w == KIND_GHOST) {
        // Sphère au rayon réel : angle entre le rayon du pixel et la direction du centre.
        let ndc = to_ndc(in.px);
        let ray = normalize(vec3<f32>(ndc * view.tan_half, -1.0));
        let centre = in.p0.xyz;
        let alpha = in.p0.w;
        let cross_ = cross(ray, centre);
        let sin_theta = length(cross_);
        let cos_theta = dot(ray, centre);
        let theta = atan2(sin_theta, cos_theta);
        // Angle d'un pixel dans cette direction.
        let pixel = 2.0 * view.tan_half.y / view.viewport_px.y * (-ray.z);
        let edge = (theta - alpha) / pixel;
        // Profondeur de la face visible, puis du contour au-delà du limbe.
        let sin_alpha = sin(alpha);
        let t = cos_theta - sqrt(max(sin_alpha * sin_alpha - sin_theta * sin_theta, 0.0));
        let z = in.p1.x * max(t, 1.0e-6) * (-ray.z);
        out.depth = clamp(view.near / max(z, view.near), 0.0, 1.0);
        // Azimut autour de la direction du centre : pointillé du contour.
        let side = normalize(cross(centre, vec3<f32>(0.0, 1.0, 0.0001)));
        let up = cross(side, centre);
        let azimuth = atan2(dot(ray, up), dot(ray, side));
        let radius_px = in.p1.y;
        // Un nombre entier de périodes : pas de couture.
        let periods = max(round(TAU * radius_px / PERIOD), 4.0);
        let s = azimuth / TAU * periods * PERIOD;
        var color = stroke(abs(edge), dash(s, 0.0), dash(s, 1.0));
        let fill = clamp(0.5 - edge, 0.0, 1.0) * GHOST_FILL_ALPHA;
        color = vec4<f32>(max(color.rgb, COLOR * fill), max(color.a, fill));
        out.color = color;
    } else {
        // Repère : anneau en quatre arcs et point central, taille fixe.
        let rel = in.px - in.p0.xy;
        let r = length(rel);
        let azimuth = atan2(rel.y, rel.x);
        let arc = abs(fract(azimuth / TAU * 4.0) - 0.5) * TAU / 4.0 * RETICLE_PX;
        let mask = clamp(arc - 1.5, 0.0, 1.0);
        var color = stroke(abs(r - RETICLE_PX), mask, mask);
        let centre_dot = stroke(max(r - 1.0, 0.0), 1.0, 1.0);
        out.color = vec4<f32>(max(color.rgb, centre_dot.rgb), max(color.a, centre_dot.a));
    }
    if (out.color.a <= 0.0) {
        discard;
    }
    return out;
}
