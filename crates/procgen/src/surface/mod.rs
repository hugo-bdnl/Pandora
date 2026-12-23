//! Surfaces générées des planètes créées (ADR-0032 points 4 et 5, EF-54, lot 4 d'E2.1).
//!
//! Fonction pure de (version, graine, composition, température figée à la création, taille de face) : les mêmes
//! entrées donnent les mêmes octets sur la même machine, quel que soit le nombre de fils. Arithmétique IEEE seule
//! (`+ - * /`, `sqrt`, `floor`, `abs`) : aucune transcendante, aucun FMA (D1, D3).
//!
//! L'albédo de Bond n'est PAS une entrée : la carte est un motif de réflectance RELATIVE, mis à l'échelle à
//! l'affichage (`reflectance_scale`, `reflectance_peak`). Changer l'albédo change la surface sans changer ses motifs
//! et sans rien recalculer.
//!
//! Projection : cube (six faces, ordre et orientation des textures cube de Vulkan), dans le repère du corps
//! (+Y = pôle de rotation). Ni couture de longitude ni pôle pincé : le motif est une fonction de la direction 3D.
//!
//! **Une version livrée ne change plus jamais** (ADR-0032 point 5) : `v1/` est gelé à la livraison, une nouvelle
//! apparence est une version 2 à côté.

mod cube;
mod v1;

pub use cube::{FACE_COUNT, face_direction, texel_solid_angle_weight};

/// Identifiant du générateur, écrit dans la provenance `Generated` de la grandeur `surface`.
pub const SURFACE_GENERATOR_ID: &str = "pandora-surface";
/// Version donnée aux nouvelles planètes.
pub const SURFACE_VERSION_CURRENT: u32 = 1;
/// Valeur linéaire que code l'octet 255 d'un canal d'albédo : `valeur = (octet / 255)² x ENCODING_MAX`.
pub const ENCODING_MAX: f64 = 3.0;
/// Plus petite et plus grande taille de face acceptées, puissances de deux.
pub const MIN_FACE_SIZE: u32 = 16;
pub const MAX_FACE_SIZE: u32 = 4096;
/// Octet du relief qui vaut « normale de la sphère ».
pub const RELIEF_ZERO: u8 = 128;

const LUMA: [f64; 3] = [0.2126, 0.7152, 0.0722];

/// Classe de composition (CRA § 2.2), donnée par l'appelant : la loi n'est pas répétée ici.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceClass {
    Rock,
    Ice,
    Gas,
}

/// Entrées du générateur.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceParams {
    pub version: u32,
    pub seed: u64,
    pub class: SurfaceClass,
    pub ice_fraction: f64,
    pub gas_fraction: f64,
    /// Température d'équilibre figée à la création (K) ; 0 : aucune étoile.
    pub temperature_k: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SurfaceError {
    /// Générateur ou version que ce programme ne connaît pas.
    UnknownVersion(u32),
    /// Taille de face hors bornes ou non puissance de deux.
    FaceSize(u32),
    /// Fraction ou température non finie ou hors bornes.
    Input,
}

impl std::fmt::Display for SurfaceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownVersion(v) => write!(f, "version de surface inconnue : {v}"),
            Self::FaceSize(n) => write!(f, "taille de face refusée : {n}"),
            Self::Input => write!(f, "paramètres de surface hors bornes"),
        }
    }
}

impl std::error::Error for SurfaceError {}

/// Cartes d'une surface. `albedo[niveau]` : six faces RGBA8 à la suite ; `relief[niveau]` : écart de la normale à
/// celle de la sphère (repère du corps), vide pour un corps sans relief.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceMaps {
    pub face_size: u32,
    pub albedo: Vec<Vec<u8>>,
    pub relief: Vec<Vec<u8>>,
    /// Facteur qui ramène la moyenne (luminance, pondérée par l'aire) des valeurs décodées à 1.
    pub reflectance_scale: f64,
    /// Plus grande réflectance relative d'un canal, après `reflectance_scale`.
    pub reflectance_peak: f64,
}

/// Valeur linéaire d'un octet d'albédo.
pub fn decode(byte: u8) -> f64 {
    let t = f64::from(byte) / 255.0;
    t * t * ENCODING_MAX
}

fn encode(value: f64) -> u8 {
    ((value / ENCODING_MAX).clamp(0.0, 1.0).sqrt() * 255.0 + 0.5) as u8
}

/// `true` si ce programme sait produire la surface (`generator`, `version`).
pub fn is_supported(generator: &str, version: u32) -> bool {
    generator == SURFACE_GENERATOR_ID && version == 1
}

fn check(params: &SurfaceParams, face_size: u32) -> Result<(), SurfaceError> {
    if params.version != 1 {
        return Err(SurfaceError::UnknownVersion(params.version));
    }
    if !(MIN_FACE_SIZE..=MAX_FACE_SIZE).contains(&face_size) || !face_size.is_power_of_two() {
        return Err(SurfaceError::FaceSize(face_size));
    }
    let unit = 0.0..=1.0;
    let valid = unit.contains(&params.ice_fraction)
        && unit.contains(&params.gas_fraction)
        && params.temperature_k.is_finite()
        && params.temperature_k >= 0.0;
    valid.then_some(()).ok_or(SurfaceError::Input)
}

/// Couleur et hauteur d'une face, bord d'un texel compris (les normales du bord sont calculées comme à l'intérieur).
fn sample_face(planet: &v1::Planet, face: usize, n: usize, threads: usize) -> Vec<v1::Texel> {
    let side = n + 2;
    let mut texels = vec![v1::Texel::default(); side * side];
    let rows_per_thread = side.div_ceil(threads.max(1));
    std::thread::scope(|scope| {
        for (chunk, part) in texels.chunks_mut(rows_per_thread * side).enumerate() {
            scope.spawn(move || {
                for (i, texel) in part.iter_mut().enumerate() {
                    let index = chunk * rows_per_thread * side + i;
                    let (x, y) = (index % side, index / side);
                    let [a, b] = [x, y].map(|c| (2.0 * c as f64 - 1.0) / n as f64 - 1.0);
                    *texel = planet.sample(cube::normalize(face_direction(face, a, b)));
                }
            });
        }
    });
    texels
}

/// Normale du relief en `(x, y)` (indices avec bord), moins la direction radiale.
fn relief_delta(texels: &[v1::Texel], face: usize, n: usize, x: usize, y: usize) -> [f64; 3] {
    let side = n + 2;
    let point = |x: usize, y: usize| {
        let [a, b] = [x, y].map(|c| (2.0 * c as f64 - 1.0) / n as f64 - 1.0);
        let d = cube::normalize(face_direction(face, a, b));
        let r = 1.0 + texels[y * side + x].height;
        d.map(|c| c * r)
    };
    let da = cube::sub(point(x + 1, y), point(x - 1, y));
    let db = cube::sub(point(x, y + 1), point(x, y - 1));
    let centre = cube::normalize(point(x, y));
    let mut normal = cube::normalize(cube::cross(da, db));
    if cube::dot(normal, centre) < 0.0 {
        normal = normal.map(|c| -c);
    }
    cube::sub(normal, centre)
}

/// Niveau de mip suivant d'une face RGBA8 : moyenne des quatre texels, en linéaire pour l'albédo.
fn halve(face: &[u8], size: usize, linear: bool) -> Vec<u8> {
    let half = size / 2;
    let mut out = vec![255_u8; half * half * 4];
    for y in 0..half {
        for x in 0..half {
            for c in 0..3 {
                let at = |dx: usize, dy: usize| face[((2 * y + dy) * size + 2 * x + dx) * 4 + c];
                let four = [at(0, 0), at(1, 0), at(0, 1), at(1, 1)];
                out[(y * half + x) * 4 + c] = if linear {
                    encode(four.iter().map(|&b| decode(b)).sum::<f64>() * 0.25)
                } else {
                    ((four.iter().map(|&b| u32::from(b)).sum::<u32>() + 2) / 4) as u8
                };
            }
        }
    }
    out
}

/// Ajoute la chaîne de mips d'une face aux niveaux communs.
fn push_mips(levels: &mut [Vec<u8>], base: Vec<u8>, size: usize, linear: bool) {
    let (mut face, mut size) = (base, size);
    for level in levels.iter_mut() {
        level.extend_from_slice(&face);
        if size > 1 {
            face = halve(&face, size, linear);
            size /= 2;
        }
    }
}

/// Produit les cartes de `params` avec des faces de `face_size` texels de côté, sur `threads` fils au plus.
///
/// # Errors
/// [`SurfaceError`] : version inconnue, taille refusée, entrée hors bornes.
pub fn generate_surface(
    params: &SurfaceParams,
    face_size: u32,
    threads: usize,
) -> Result<SurfaceMaps, SurfaceError> {
    check(params, face_size)?;
    let planet = v1::Planet::new(params, face_size);
    let n = face_size as usize;
    let level_count = face_size.trailing_zeros() as usize + 1;
    let mut albedo = vec![Vec::new(); level_count];
    let mut relief = vec![Vec::new(); if planet.has_relief() { level_count } else { 0 }];
    let (mut weighted, mut weights, mut peak) = (0.0_f64, 0.0_f64, 0.0_f64);
    for face in 0..FACE_COUNT {
        let texels = sample_face(&planet, face, n, threads);
        let mut colour = vec![255_u8; n * n * 4];
        let mut normals = vec![RELIEF_ZERO; if relief.is_empty() { 0 } else { n * n * 4 }];
        for y in 0..n {
            for x in 0..n {
                let texel = texels[(y + 1) * (n + 2) + x + 1];
                let bytes = texel.colour.map(encode);
                colour[(y * n + x) * 4..][..3].copy_from_slice(&bytes);
                let linear = bytes.map(decode);
                let weight = texel_solid_angle_weight(face_size, x as u32, y as u32);
                weighted += weight * (0..3).map(|c| LUMA[c] * linear[c]).sum::<f64>();
                weights += weight;
                peak = linear.iter().fold(peak, |m, &v| m.max(v));
                if !normals.is_empty() {
                    let delta = relief_delta(&texels, face, n, x + 1, y + 1);
                    let out = &mut normals[(y * n + x) * 4..][..4];
                    for c in 0..3 {
                        out[c] = (f64::from(RELIEF_ZERO) + 255.0 * delta[c] + 0.5).clamp(0.0, 255.0)
                            as u8;
                    }
                    out[3] = 255;
                }
            }
        }
        push_mips(&mut albedo, colour, n, true);
        if !relief.is_empty() {
            push_mips(&mut relief, normals, n, false);
        }
    }
    let mean = weighted / weights;
    let scale = if mean > 0.0 { 1.0 / mean } else { 1.0 };
    Ok(SurfaceMaps {
        face_size,
        albedo,
        relief,
        reflectance_scale: scale,
        reflectance_peak: peak * scale,
    })
}

#[cfg(test)]
mod tests;
