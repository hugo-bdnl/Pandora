//! Géométrie du cube : faces dans l'ordre +X, -X, +Y, -Y, +Z, -Z, orientation des textures cube de Vulkan.

pub const FACE_COUNT: usize = 6;

/// Direction (non normalisée) du point `(a, b)` de la face `face`, `a` et `b` dans [-1 ; 1] : `a` suit les colonnes,
/// `b` les lignes de l'image.
pub fn face_direction(face: usize, a: f64, b: f64) -> [f64; 3] {
    match face {
        0 => [1.0, -b, -a],
        1 => [-1.0, -b, a],
        2 => [a, 1.0, b],
        3 => [a, -1.0, -b],
        4 => [a, -b, 1.0],
        _ => [-a, -b, -1.0],
    }
}

/// Poids (angle solide, à un facteur près) du texel `(x, y)` d'une face de côté `size`.
pub fn texel_solid_angle_weight(size: u32, x: u32, y: u32) -> f64 {
    let [a, b] = [x, y].map(|c| (2.0 * f64::from(c) + 1.0) / f64::from(size) - 1.0);
    let q = 1.0 + a * a + b * b;
    1.0 / (q * q.sqrt())
}

pub(crate) fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(crate) fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub(crate) fn normalize(v: [f64; 3]) -> [f64; 3] {
    let length = dot(v, v).sqrt();
    v.map(|c| c / length)
}
