//! Types d'entrée du rendu (lots R0, R1).

use pandora_coords::{CameraView, UniversePos};

/// Table d'assets : texture, anneaux, atmosphère.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterialKey(pub String);

#[derive(Debug, Clone, PartialEq)]
pub struct BodyDraw {
    pub key: u64,
    pub position: UniversePos,
    pub radius_m: f64,
    pub orientation: glam::DQuat,
    pub material: MaterialKey,
    /// Forme aplatie (lot 2c d'E1.2) : demi-axe équatorial et rapport `c / a` à l'échelle du rayon courant, issus de la forme de la
    /// simulation (`crate::shape`). `None` : sphère de rayon `radius_m`.
    pub shape: Option<crate::shape::BodyShape>,
    /// Ce que le corps émet (ADR-0031) : il se dessine alors comme un disque lumineux et éclaire. `None` : corps éclairé.
    pub emission: Option<crate::light::Emission>,
    /// Teinte unie d'un corps créé (ADR-0032 point 4) ; `None` : texture ou couleur de la clé de matériau.
    pub tint: Option<crate::light::Tint>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarkerDraw {
    pub position: UniversePos,
    pub label_px: Option<[f32; 2]>,
    pub selected: bool,
}

/// Une étoile du catalogue telle que la passe `stars` la consomme (lot R3, `plan-r3.md` § 2.3, amendement A-4).
///
/// Position, mouvement propre et distance sont ceux du catalogue à l'époque `stars::STAR_EPOCH_TDB_S` (J2016,0), vus du
/// barycentre du système solaire : la passe en déduit à CHAQUE image la direction et l'éclairement vus de la caméra
/// (parallaxe, mouvement propre, loi en 1/d²), sur le GPU. `app` n'appelle donc `set_stars` qu'au chargement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StarDraw {
    /// `û₀` : direction ICRF unitaire à l'époque du catalogue.
    pub direction_epoch_icrf: [f32; 3],
    /// `μ⃗ = μα* ê_α + μδ ê_δ` (ICRF, rad par an julien) : `StarRecord::proper_motion_vector_rad_per_yr`.
    pub proper_motion_rad_per_yr: [f32; 3],
    /// Distance au barycentre (pc), mesurée ou estimée.
    pub distance_pc: f32,
    /// Magnitude V (Johnson) vue de `distance_pc`, c'est-à-dire du barycentre.
    pub v_mag: f32,
    /// Température de couleur (K). Non finie ou négative : couleur inconnue, affichée en blanc D65 (`stars::color`).
    pub color_temperature_k: f32,
}

/// Facteur des rayons affichés en mode « agrandi » (EF-12) : affichage seulement, aucun état de simulation touché.
///
/// Choix de R1, borné par le couple le plus serré du système : à ×20, la somme des rayons affichés de la Terre
/// (127 420 km) et de la Lune (34 740 km), 162 160 km, reste sous la distance Terre-Lune (384 400 km) ; à ×50 elle la
/// dépasserait (405 400 km) et la Lune pénétrerait la Terre agrandie. Le Soleil à ×20 (0,093 au) reste sous l'orbite de
/// Mercure (0,31 au). C'est un paramètre d'affichage : une décision de produit peut le changer sans toucher au rendu.
pub const ENLARGED_RADIUS_SCALE: f64 = 20.0;

/// Rayon affiché d'un corps (EF-12) : `real_m * scale`, borné à 0,99 fois la distance caméra-centre pour que la caméra
/// ne se retrouve jamais DANS la sphère agrandie (tous les fragments seraient rejetés et le corps disparaîtrait), sans
/// jamais descendre sous le rayon réel.
pub fn displayed_radius_m(real_m: f64, scale: f64, camera_distance_m: f64) -> f64 {
    (real_m * scale).min(0.99 * camera_distance_m).max(real_m)
}

#[derive(Debug, Clone, Copy)]
pub struct RenderFrame<'a> {
    pub camera: CameraView,
    /// Sources de lumière (ADR-0031 point 1). Vide : aucune lumière.
    pub lights: &'a [crate::light::LightSource],
    pub bodies: &'a [BodyDraw],
    pub points: &'a [UniversePos],
    pub markers: &'a [MarkerDraw],
    /// EF-12 : 1,0 = échelle réelle ; > 1 = mode agrandi (rayons affichés seulement).
    pub radius_scale: f64,
    /// Instant de la frame (TDB, s depuis J2000) : le mouvement propre des étoiles en dépend (lot R3).
    pub t_tdb_s: f64,
    /// Positions retardées du Soleil et des occultants, lues pour chaque récepteur d'ombre (lot 2e d'E1.2, EF-04b (3)) ; `None` :
    /// les positions de la frame servent telles quelles. Seul l'éclairement est retardé, jamais le dessin.
    pub light_time: Option<&'a dyn crate::shadows::LightTimeSource>,
}

impl RenderFrame<'_> {
    /// Position de la première source (éclairage provisoire des cubes et quadrilatères de test).
    pub fn first_light_position(&self) -> UniversePos {
        self.lights
            .first()
            .map_or(UniversePos::ORIGIN, |l| l.position)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Rayons moyens (JPL) : Terre 6 371,0 km, Lune 1 737,4 km ; distance moyenne 384 400 km (NSSDC).
    const EARTH_PLUS_MOON_KM: f64 = 6_371.0 + 1_737.4;
    const EARTH_MOON_DISTANCE_KM: f64 = 384_400.0;

    #[test]
    fn the_displayed_radius_never_swallows_the_camera() {
        // Terre à 400 km d'altitude, x20 : bornée à 0,99 fois la distance, au-dessus du rayon réel.
        let distance = 6_371_000.0 + 400_000.0;
        let r = displayed_radius_m(6_371_000.0, 20.0, distance);
        assert!((r - 0.99 * distance).abs() < 1e-6);
        assert!(r > 6_371_000.0 && r < distance);
        // Loin : échelle pleine. Dans la sphère réelle : rayon réel. Échelle réelle : inchangé.
        assert_eq!(displayed_radius_m(1.0e6, 20.0, 1.0e9), 2.0e7);
        assert_eq!(displayed_radius_m(1.0e6, 20.0, 5.0e5), 1.0e6);
        assert_eq!(displayed_radius_m(1.0e6, 1.0, 1.0e9), 1.0e6);
    }

    #[test]
    fn the_enlarged_scale_keeps_the_earth_and_the_moon_apart() {
        // Vérifié à la compilation : ×20 sépare les deux corps, ×50 les ferait se recouvrir.
        const { assert!(EARTH_PLUS_MOON_KM * ENLARGED_RADIUS_SCALE < EARTH_MOON_DISTANCE_KM) };
        const { assert!(EARTH_PLUS_MOON_KM * 50.0 > EARTH_MOON_DISTANCE_KM) };
        // EF-12 : « réelle par défaut » ; l'agrandi est strictement supérieur à 1.
        const { assert!(ENLARGED_RADIUS_SCALE > 1.0) };
    }
}
