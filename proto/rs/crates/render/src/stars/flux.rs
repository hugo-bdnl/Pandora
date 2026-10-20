//! Échelle de flux des étoiles et des points de la galaxie, et lois de visibilité de la frame.
//!
//! # Pourquoi un gain
//!
//! Unités de la scène : une surface lambertienne d'albédo 1 éclairée à 1 UA au zénith a une luminance de 1, donc
//! l'éclairement solaire à 1 UA vaut pi (`atmosphere::frame::SOLAR_IRRADIANCE_AT_1_AU`). Une étoile de magnitude `m`
//! apporte l'éclairement physique `E(m) = pi 10^(-0,4 (m - m_soleil))`, avec `m_soleil` = -26,832 (magnitude
//! bolométrique apparente nominale du Soleil, IAU 2015 B2). La luminance moyenne d'un pixel qui contient cette étoile
//! est `E / omega_pixel` ; à 1080p et 60° de champ vertical, `omega_pixel` = (2 tan 30° / 1080)^2 = 1,14e-6 sr.
//! Pour Véga (m = 0), cela donne 5e-5 : après ACES et l'OETF sRGB, le niveau 8 bits est 0. Or le tonemapping est à
//! exposition fixe (1,0, propriété G3) : à l'échelle physique, aucune étoile n'est visible tant que le Soleil (luminance
//! de l'ordre de 10^2 à 10^3 par pixel à 10^13 m) fixe l'exposition. On applique donc aux étoiles un gain constant
//! `STAR_GAIN` (≈ +14,3 magnitudes), qui joue le rôle de l'adaptation à l'obscurité d'un œil ou du temps de pose d'un
//! appareil photo. La loi reste ∝ 10^(-0,4 m) : seul le zéro de l'échelle bouge.
//!
//! Choix du gain : 5e5 donne `F(0)` ≈ 26 (flux intégré du sprite, somme des pixels). Le pic du profil de Moffat vaut
//! alors 8,6 pour m = 0 (blanc saturé), 0,034 pour m = 6 (limite de l'œil nu : sRGB ≈ 40/255, nettement visible sur
//! fond noir) et 0,0014 pour m = 9,5 (limite du sous-ensemble : sous le niveau 1/255, absent, comme dans le ciel). Le
//! Soleil, lui, reste physique (luminance de l'ordre de 10^2 à 10^3 par pixel à 10^13 m) : il sature son disque sans masquer les étoiles
//! (pas de bloom, F6).
//!
//! La galaxie factice n'a pas de magnitude : son flux par point est un réglage visuel (`GALAXY_POINT_FLUX`), non
//! physique, avec un fondu d'entrée près du système solaire.
// shortcut: le flux par point est constant, donc le flux total de la galaxie ne décroît pas avec la distance (ni en
// 1/d^2 ni en brillance de surface). Réglage d'affichage, identique à la variante cpp, pour que la galaxie reste
// visible en capture 6 (10^26 m) ; à remplacer par un flux physique si la galaxie cesse d'être factice.

use crate::atmosphere::frame::SOLAR_IRRADIANCE_AT_1_AU;

/// Magnitude bolométrique apparente nominale du Soleil (IAU 2015 B2, E = 1361 W/m^2).
pub const SUN_APPARENT_MAG: f64 = -26.832;
/// Gain d'exposition appliqué aux étoiles (voir l'en-tête).
pub const STAR_GAIN: f64 = 5.0e5;
/// Champ vertical (rad) et hauteur (px) de référence du flux en « somme de pixels ».
const REFERENCE_FOV_Y_RAD: f64 = std::f64::consts::FRAC_PI_3;
const REFERENCE_HEIGHT_PX: f64 = 1080.0;

/// Angle solide d'un pixel au centre de l'image de référence (sr).
pub fn reference_pixel_solid_angle() -> f64 {
    let pixel_angle = 2.0 * (REFERENCE_FOV_Y_RAD * 0.5).tan() / REFERENCE_HEIGHT_PX;
    pixel_angle * pixel_angle
}

/// Éclairement physique d'une étoile de magnitude `mag` (unités de la scène).
pub fn physical_irradiance(mag: f64) -> f64 {
    SOLAR_IRRADIANCE_AT_1_AU * 10.0_f64.powf(-0.4 * (mag - SUN_APPARENT_MAG))
}

/// Flux intégré du sprite d'une étoile de magnitude `mag` (somme des luminances des pixels), avec le gain.
pub fn star_flux(mag: f64) -> f64 {
    STAR_GAIN * physical_irradiance(mag) / reference_pixel_solid_angle()
}

/// Flux intégré de base d'un point de la galaxie factice (réglage visuel, non physique).
pub const GALAXY_POINT_FLUX: f64 = 3.0e-3;

fn smoothstep(edge0: f64, edge1: f64, x: f64) -> f64 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Visibilité des étoiles (facteur de flux dans [0 ; 1]) due au ciel de jour : le ciel de la Terre noie les étoiles
/// tant que le Soleil n'est pas assez bas, et seulement dans l'atmosphère. `sun_elevation_rad` : hauteur du Soleil sur
/// l'horizon local ; `altitude_m` : altitude de la caméra. Crépuscule : les étoiles apparaissent quand le Soleil passe
/// de -3° (crépuscule civil, voile encore fort) à -12° (crépuscule nautique, ciel sombre). Le voile décroît avec
/// l'altitude (échelle 20 km : 0,7 % à 100 km, limite de l'atmosphère de la scène).
// shortcut: pas d'extinction atmosphérique des étoiles basses sur l'horizon ni de lumière du ciel nocturne ; à
// ajouter si une capture de nuit au sol entre dans le périmètre.
pub fn sky_visibility(sun_elevation_rad: f64, altitude_m: f64) -> f64 {
    const TWILIGHT_BRIGHT_DEG: f64 = -3.0;
    const TWILIGHT_DARK_DEG: f64 = -12.0;
    const VEIL_SCALE_HEIGHT_M: f64 = 20_000.0;
    let dark = smoothstep(
        TWILIGHT_BRIGHT_DEG,
        TWILIGHT_DARK_DEG,
        sun_elevation_rad.to_degrees(),
    );
    let veil = (-(altitude_m.max(0.0)) / VEIL_SCALE_HEIGHT_M).exp();
    1.0 - veil * (1.0 - dark)
}

/// Fondu de sortie du champ d'étoiles HYG avec la distance de la caméra à l'origine (m) : le sous-ensemble (magnitude
/// <= 9,5, quelques centaines de parsecs) n'est le ciel complet que vu de chez nous ; de loin, sa somme en 1/d^2 ferait un
/// faux bulbe blanc au centre de la galaxie. Pleine jusqu'à 3e17 m (~10 pc), nulle à 1e19 m (~320 pc).
pub fn star_field_visibility(distance_m: f64) -> f64 {
    1.0 - smoothstep(3.0e17, 1.0e19, distance_m)
}

/// Fondu d'entrée de la galaxie factice avec la distance de la caméra à son centre (m) : invisible depuis le système
/// solaire (elle ne doit pas peindre une bande artificielle dans le ciel des étoiles), pleine à partir de 5e20 m.
pub fn galaxy_visibility(distance_m: f64) -> f64 {
    smoothstep(1.0e20, 5.0e20, distance_m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_is_declared() {}

    #[test]
    fn five_magnitudes_are_a_factor_of_one_hundred() {
        let ratio = star_flux(1.0) / star_flux(6.0);
        assert!((ratio - 100.0).abs() < 1.0e-9 * 100.0, "{ratio}");
        // Plus brillant = plus de flux.
        assert!(star_flux(-1.44) > star_flux(0.0));
    }

    #[test]
    fn the_sun_at_one_au_has_the_scene_irradiance() {
        let e = physical_irradiance(SUN_APPARENT_MAG);
        assert!((e - std::f64::consts::PI).abs() < 1.0e-12);
    }

    #[test]
    fn reference_pixel_solid_angle_matches_the_hand_computation() {
        let omega = reference_pixel_solid_angle();
        assert!((omega - 1.1433e-6).abs() < 1.0e-9, "{omega}");
    }

    /// Valeurs citées dans l'en-tête du module (pic du profil de Moffat, alpha = 1,2 px, beta = 2,5).
    #[test]
    fn documented_peak_values_hold() {
        let peak = |mag: f64| star_flux(mag) * 1.5 / (std::f64::consts::PI * 1.44);
        assert!((7.5..9.5).contains(&peak(0.0)), "{}", peak(0.0));
        assert!((0.028..0.042).contains(&peak(6.0)), "{}", peak(6.0));
        assert!(peak(9.5) < 0.002, "{}", peak(9.5));
    }

    #[test]
    fn day_sky_hides_stars_on_the_ground_but_not_in_space() {
        let noon = 70.0_f64.to_radians();
        let night = -30.0_f64.to_radians();
        assert!(sky_visibility(20.0_f64.to_radians(), 2.0) < 0.01, "shot 1");
        assert!(sky_visibility(night, 2.0) > 0.999);
        assert!(sky_visibility(noon, 400_000.0) > 0.999, "shot 2 : espace");
        assert!(sky_visibility(noon, 1.0e8) > 0.999);
        // Monotone : plus le Soleil est bas, plus on voit d'étoiles ; plus on monte, plus on en voit.
        assert!(sky_visibility(-0.1, 10.0) < sky_visibility(-0.2, 10.0));
        assert!(sky_visibility(0.5, 1_000.0) < sky_visibility(0.5, 60_000.0));
        for e in [-1.5_f64, -0.3, 0.0, 0.4, 1.5] {
            for h in [0.0, 1.0e3, 1.0e5, 1.0e8] {
                let v = sky_visibility(e, h);
                assert!((0.0..=1.0).contains(&v), "{e} {h} {v}");
            }
        }
    }

    #[test]
    fn the_star_field_is_full_near_the_sun_and_gone_far_away() {
        assert_eq!(star_field_visibility(1.5e11), 1.0);
        assert_eq!(star_field_visibility(1.0e13), 1.0);
        assert_eq!(star_field_visibility(1.0e21), 0.0);
        let mid = star_field_visibility(2.0e18);
        assert!(mid > 0.0 && mid < 1.0);
    }

    #[test]
    fn galaxy_fades_in_with_distance() {
        assert_eq!(galaxy_visibility(1.5e11), 0.0);
        assert_eq!(galaxy_visibility(1.0e13), 0.0);
        assert_eq!(galaxy_visibility(1.0e21), 1.0);
        assert_eq!(galaxy_visibility(1.0e26), 1.0);
        let mid = galaxy_visibility(3.0e20);
        assert!(mid > 0.0 && mid < 1.0);
    }
}
