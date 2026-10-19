//! Paramètres de l'atmosphère terrestre pour la méthode de Hillaire 2020.
//!
//! Sources : S. Hillaire, « A Scalable and Production Ready Sky and Atmosphere Rendering Technique », EGSR 2020
//! (Computer Graphics Forum 39(4)), et son code de référence (licence MIT) `sebh/UnrealEngineSkyAtmosphere`, commit
//! 183ead5 (2022-09-11), noté « H » ci-dessous ; implémentation de Bruneton `ebruneton/precomputed_atmospheric_scattering`,
//! commit 34f14e7 (2025-10-05), notée « B ». Fichiers lus le 2026-10-18. Chaque valeur cite fichier:ligne.
//!
//! | Paramètre | Valeur utilisée | Référence |
//! |---|---|---|
//! | Rayleigh, diffusion (/km) | 5,802 ; 13,558 ; 33,1 (·10⁻³) | H `Application/SkyAtmosphereCommon.cpp:35` |
//! | Rayleigh, hauteur d'échelle | 8 km | H `SkyAtmosphereCommon.cpp:19` et `:34` ; B `atmosphere/demo/demo.cc:229` (8000 m) |
//! | Mie, diffusion (/km) | 3,996·10⁻³ | H `SkyAtmosphereCommon.cpp:40` |
//! | Mie, extinction (/km) | 4,44·10⁻³ (absorption 0,444·10⁻³) | H `SkyAtmosphereCommon.cpp:41` |
//! | Mie, hauteur d'échelle | 1,2 km | H `SkyAtmosphereCommon.cpp:20` et `:39` ; B `demo.cc:230` (1200 m) |
//! | Mie, asymétrie g | 0,8 (Cornette-Shanks) | H `SkyAtmosphereCommon.cpp:42` ; B `demo.cc:234` (`kMiePhaseFunctionG`) |
//! | Ozone, absorption (/km) | 0,650 ; 1,881 ; 0,085 (·10⁻³) | H `SkyAtmosphereCommon.cpp:47` |
//! | Ozone, profil en tente | 0 à 10 km, 1 à 25 km, 0 à 40 km : h/15 − 2/3 sous 25 km, 8/3 − h/15 au-dessus | H `SkyAtmosphereCommon.cpp:45-46` |
//! | Épaisseur de l'atmosphère | 100 km | H `SkyAtmosphereCommon.cpp:17-18` (6360 et 6460 km) |
//! | Albédo du sol | 0,1 | B `demo.cc:235` (`kGroundAlbedo = 0.1`) |
//! | Tranches de perspective aérienne | 32 tranches de 4 km | H `Resources/RenderSkyRayMarching.hlsl:270-271` (`AP_SLICE_COUNT`, `AP_KM_PER_SLICE`) ; volume 32 x 32 : `Application/RenderSky.cpp:334` |
//! | LUT sky-view | 192 x 108 | H `Application/Game.cpp:439-440` |
//! | LUT de diffusion multiple | 32 x 32 | H `Application/Game.h:133` |
//! | LUT de transmittance | 256 x 64 | H `Application/SkyAtmosphereCommon.h:27-28` |
//!
//! ÉCARTS ASSUMÉS par rapport au code de référence :
//! - le rayon du sol vaut le rayon de la Terre de la scène (6 371,0084 km, IAU/JPL) et non 6 360 km (H `:17`) ; les
//!   profils de densité sont définis par rapport au sol, donc inchangés ;
//! - albédo du sol : H met 0 par défaut (`SkyAtmosphereCommon.cpp:30`, réglable dans l'interface, `Game.cpp:860`) ; on
//!   reprend 0,1 de B (`demo.cc:235`), valeur terrestre moyenne usuelle de la méthode de Bruneton. L'albédo de Bond
//!   planétaire (0,294) ne convient pas : il inclut les nuages, absents ici ;
//! - les tranches de perspective aérienne sont réparties linéairement en distance (H les répartit en racine carrée de la
//!   distance, `RenderSkyRayMarching.hlsl:363`), et chaque tranche est intégrée sur toute sa longueur depuis la caméra
//!   avec des pas centrés ((i + 0,5) / n) ; H décale l'échantillon à 0,3 / n (`SampleSegmentT`, `:112`).

/// Paramètres physiques (unités : km et km⁻¹).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AtmosphereParams {
    pub bottom_radius_km: f32,
    pub top_radius_km: f32,
    pub rayleigh_scattering: [f32; 3],
    pub rayleigh_scale_height_km: f32,
    pub mie_scattering: f32,
    pub mie_extinction: f32,
    pub mie_scale_height_km: f32,
    pub mie_g: f32,
    pub ozone_absorption: [f32; 3],
    pub ground_albedo: [f32; 3],
}

/// Albédo de la surface sous l'atmosphère (voir l'en-tête du module).
pub const GROUND_ALBEDO: f32 = 0.1;
/// Rayon moyen de la Terre (km) de la scène `r1` (IAU / JPL, `radiusM` = 6 371 008,4 m).
pub const EARTH_RADIUS_KM: f32 = 6371.0084;
/// Épaisseur de l'atmosphère (km).
pub const ATMOSPHERE_THICKNESS_KM: f32 = 100.0;
/// Pas d'une tranche de la perspective aérienne (km) et nombre de tranches (domaine 128 km).
pub const AERIAL_KM_PER_SLICE: f32 = 4.0;
pub const AERIAL_SLICES: u32 = 32;

impl AtmosphereParams {
    /// Atmosphère terrestre au-dessus d'un sol de rayon `bottom_radius_km`.
    pub fn earth(bottom_radius_km: f32) -> Self {
        Self {
            bottom_radius_km,
            top_radius_km: bottom_radius_km + ATMOSPHERE_THICKNESS_KM,
            rayleigh_scattering: [0.005_802, 0.013_558, 0.033_1],
            rayleigh_scale_height_km: 8.0,
            mie_scattering: 0.003_996,
            mie_extinction: 0.004_44,
            mie_scale_height_km: 1.2,
            mie_g: 0.8,
            ozone_absorption: [0.000_650, 0.001_881, 0.000_085],
            ground_albedo: [GROUND_ALBEDO; 3],
        }
    }

    /// Constantes WGSL (préambule des shaders d'atmosphère).
    pub fn wgsl_prelude(&self) -> String {
        let v3 = |v: [f32; 3]| format!("vec3<f32>({:e}, {:e}, {:e})", v[0], v[1], v[2]);
        format!(
            "const BOTTOM_KM: f32 = {:e};\n\
             const TOP_KM: f32 = {:e};\n\
             const RAYLEIGH_SCATTERING: vec3<f32> = {};\n\
             const RAYLEIGH_SCALE_INV: f32 = {:e};\n\
             const MIE_SCATTERING: f32 = {:e};\n\
             const MIE_EXTINCTION: f32 = {:e};\n\
             const MIE_SCALE_INV: f32 = {:e};\n\
             const MIE_G: f32 = {:e};\n\
             const OZONE_ABSORPTION: vec3<f32> = {};\n\
             const GROUND_ALBEDO: vec3<f32> = {};\n\
             const AP_KM_PER_SLICE: f32 = {:e};\n\
             const AP_SLICES: f32 = {:e};\n",
            self.bottom_radius_km,
            self.top_radius_km,
            v3(self.rayleigh_scattering),
            1.0 / self.rayleigh_scale_height_km,
            self.mie_scattering,
            self.mie_extinction,
            1.0 / self.mie_scale_height_km,
            self.mie_g,
            v3(self.ozone_absorption),
            v3(self.ground_albedo),
            AERIAL_KM_PER_SLICE,
            AERIAL_SLICES as f32,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_is_declared() {}

    #[test]
    fn earth_parameters_follow_the_reference() {
        let p = AtmosphereParams::earth(6371.0084);
        assert!((p.top_radius_km - p.bottom_radius_km - 100.0).abs() < 1.0e-3);
        assert!((p.mie_extinction - p.mie_scattering - 0.000_444).abs() < 1.0e-7);
        assert!(p.wgsl_prelude().contains("const BOTTOM_KM: f32 = 6.37100"));
    }
}
