// Sprites ponctuels (étoiles HYG, points de la galaxie factice) : un quad par instance, profil de Moffat
// (Moffat 1969) I(r) = F (b - 1) / (pi a^2) (1 + (r / a)^2)^(-b), de flux intégré F (somme des pixels, unités de la
// scène). Position = cellule entière + décalage (F3) : (cellule - cellule caméra) en entiers exacts, puis f32.
// Écrit en additif dans la cible HDR, à une profondeur quasi infinie (reverse-Z) : le test de profondeur laisse passer
// les seuls pixels où rien n'a été dessiné. Les sommets sont émis en NDC (w = 1) : avec w de l'ordre de 10^17 (étoiles à
// quelques parsecs) le rasteriseur AMD abandonne un des deux triangles du quad (constaté), alors qu'il n'y a aucune
// interpolation en perspective à faire pour un sprite.

struct Frame {
    view_proj: mat4x4<f32>,
    cam_cell_near: vec4<i32>,  // cellule caméra bornée à +-2^30 (soustraction entière exacte)
    cam_cell_far: vec4<f32>,   // reste (cellule caméra - cam_cell_near), en f32
    cam_offset: vec4<f32>,     // décalage caméra dans sa cellule (m)
    viewport: vec4<f32>,       // x: 2/largeur, y: 2/hauteur, z: visibilité globale, w: 1 = loi en 1/d^2
    psf: vec4<f32>,            // x: a (px), y: b, z: rayon minimal du quad (px), w: rayon maximal (px)
    limits: vec4<f32>,         // x: seuil de coupe du profil (luminance HDR), y: facteur 1/d^2 maximal
};

@group(0) @binding(0) var<uniform> frame: Frame;

const CELL_M: f32 = 1099511627776.0; // 2^40
const PI: f32 = 3.14159265358979;
// Profondeur des sprites : plus loin que tout corps rendu (reverse-Z : near / distance > 1e-35 jusqu'à 1e33 m), mais
// strictement positive pour rester dans le volume de clipping.
const SPRITE_DEPTH: f32 = 1.0e-35;

struct VsIn {
    @builtin(vertex_index) vi: u32,
    @location(0) cell: vec3<i32>,
    @location(1) offset: vec3<f32>,
    @location(2) flux: f32,
    @location(3) color: vec4<f32>,
};

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) local_px: vec2<f32>,
    @location(1) rgb: vec3<f32>,
    @location(2) flux: f32,
};

fn culled() -> VsOut {
    var out: VsOut;
    out.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    out.local_px = vec2<f32>(0.0);
    out.rgb = vec3<f32>(0.0);
    out.flux = 0.0;
    return out;
}

// Dessin : `draw(0..4, instances)` en `TriangleStrip` (4 sommets par sprite).
@vertex
fn vs_main(in: VsIn) -> VsOut {
    let delta_cells = vec3<f32>(in.cell - frame.cam_cell_near.xyz) - frame.cam_cell_far.xyz;
    let rel = delta_cells * CELL_M + (in.offset - frame.cam_offset.xyz);
    let clip = frame.view_proj * vec4<f32>(rel, 1.0);
    if (clip.w <= 0.0) {
        return culled();
    }
    var flux = in.flux * frame.viewport.z;
    if (frame.viewport.w > 0.5) {
        // Magnitude apparente depuis le système solaire : flux en (d_soleil / d_caméra)^2.
        let abs_pos = vec3<f32>(in.cell) * CELL_M + in.offset;
        let ratio = length(abs_pos) / max(length(rel), 1.0);
        flux = flux * min(ratio * ratio, frame.limits.y);
    }
    let a = frame.psf.x;
    let b = frame.psf.y;
    let peak = flux * (b - 1.0) / (PI * a * a);
    if (peak < frame.limits.x) {
        return culled();
    }
    // Rayon où le profil tombe au seuil de coupe, borné.
    let radius = clamp(a * sqrt(pow(peak / frame.limits.x, 1.0 / b) - 1.0), frame.psf.z, frame.psf.w);
    // Bande de 4 sommets par instance : coins (-1,-1) (1,-1) (-1,1) (1,1) (y image vers le bas).
    let corner = vec2<f32>(f32(in.vi & 1u) * 2.0 - 1.0, f32((in.vi >> 1u) & 1u) * 2.0 - 1.0);
    let local_px = corner * radius;
    // y image vers le bas, y NDC vers le haut.
    let ndc_offset = vec2<f32>(local_px.x * frame.viewport.x, -local_px.y * frame.viewport.y);
    let ndc_centre = clip.xy / clip.w;
    // Hors champ (quad compris) : rien à dessiner.
    let reach = vec2<f32>(radius * frame.viewport.x, radius * frame.viewport.y);
    if (any(abs(ndc_centre) > vec2<f32>(1.0) + reach)) {
        return culled();
    }
    var out: VsOut;
    out.pos = vec4<f32>(ndc_centre + ndc_offset, SPRITE_DEPTH, 1.0);
    out.local_px = local_px;
    out.rgb = in.color.rgb;
    out.flux = flux;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let a = frame.psf.x;
    let b = frame.psf.y;
    let d2 = dot(in.local_px, in.local_px) / (a * a);
    let intensity = in.flux * (b - 1.0) / (PI * a * a) * pow(1.0 + d2, -b);
    return vec4<f32>(in.rgb * intensity, 0.0);
}
