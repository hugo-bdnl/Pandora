//! Chaîne photométrique unique (lot R2, OD-2 option A, D38).
//!
//! Tout ce qui est lumineux (Soleil, planètes, étoiles) est exprimé dans la MÊME grandeur : la luminance, en cd/m²,
//! multipliée par `HDR_PRE_EXPOSURE` (le tampon HDR est un `Rgba32Float`, ADR-0026). Aucun gain n'est propre à une
//! classe d'objets (CA-62 d) : seules entrent en jeu des grandeurs physiques sourcées (éclairement du Soleil, albédo
//! d'un matériau, magnitude d'une étoile) puis une exposition globale, la même pour tous les pixels (`tonemap`).
//!
//! Bande : Johnson V (système Vega), voir `docs/physics/catalogue-etoiles.md` § 4 bis et `constantes.md`.
//!
//! Sources de chaque constante dans la documentation de la constante. Ce module ne contient aucun GPU : les
//! formules sont testées sur CPU, les shaders en reçoivent les résultats par uniformes.

use std::f64::consts::PI;

/// Unité astronomique (m), IAU 2012 Résolution B2 (valeur exacte).
pub const AU_M: f64 = 149_597_870_700.0;

/// Parsec (m) = 648 000 / π au, IAU 2015 Résolution B2.
pub const PARSEC_M: f64 = 648_000.0 / PI * AU_M;

/// Rayon solaire nominal (m), IAU 2015 Résolution B3 (`R☉ᴺ`).
pub const SUN_RADIUS_M: f64 = 6.957e8;

/// Magnitude absolue du Soleil en bande V (système Vega) : 4,81. Source : `docs/physics/constantes.md`
/// (« Magnitudes du Soleil »), Willmer 2018 (ApJS 236, 47) Table 3 ; incertitude ~0,02 mag.
pub const SUN_ABSOLUTE_MAGNITUDE_V: f64 = 4.81;

/// Éclairement (lux) d'une source de magnitude visuelle 0 : `E0 = 2,54e-6 lx`, point zéro de la relation
/// `m = -2,5 log10(E / E0)` (Crumey 2014, MNRAS 442, 2600, arXiv:1405.4209).
///
/// Source : [crumey-2014] § 2 (texte d'arXiv:1405.4209 relu le 2026-11-04 : « Taking Z_V = 2.54 × 10⁻⁶ lx (Cox 1999) gives
/// conversion formulae m_V = −2.5 log J − 13.99 », Cox = Allen's Astrophysical Quantities 4ᵉ éd., source primaire non relue).
/// Contrôle : −2,5 log10(2,54e-6) = 13,99. Soleil à 1 au (V = −26,762) : 1,285e5 lx. Domaine : bande V photopique assimilée
/// à Johnson V ([crumey-2014] : sensibilités « effectivement équivalentes ») ; l'écart selon la couleur de la source n'est pas
/// chiffré. Recoupements antérieurs : pleine Lune au maximum (m = −12,60, 0,267 lx) donne 2,43e-6 lx (4,5 %), Soleil à 1 au
/// contre 1361 W/m² x ~93 lm/W (1,3 %).
/// Cette constante fixe le niveau ABSOLU de la luminance (donc l'exposition en EV) ; elle n'intervient dans AUCUN
/// rapport de flux (CA-62 b est un rapport).
pub const ZERO_MAGNITUDE_ILLUMINANCE_LUX: f64 = 2.54e-6;

/// Facteur de pré-exposition du tampon HDR : `valeur stockée = luminance (cd/m²) × HDR_PRE_EXPOSURE`.
///
/// Valeur choisie à R2 pour un `Rgba16Float` (max 65 504) : le centre du disque solaire vaut ~2,35e9 cd/m² (voir
/// `sun_disc_center_luminance`), donc `P <= 65 504 / 2,35e9 = 2,8e-5` ; `P = 1,5e-5` laissait 46 % de marge. Depuis R3 le
/// tampon HDR est un `Rgba32Float` (ADR-0026, plage ~2^254) : la valeur est inchangée (chaîne D38 intacte) et une étoile de
/// V = 10 (~9e-10 stockés) est représentable ; aucune pré-exposition adaptative n'est nécessaire.
pub const HDR_PRE_EXPOSURE: f64 = 1.5e-5;

/// Luminance maximale des lumières nocturnes (cd/m²) d'un pixel de Black Marble valant 1 (blanc).
///
/// ORDRE DE GRANDEUR, pas une mesure : les villes les plus lumineuses de VIIRS/DNB atteignent ~ 100 nW cm⁻² sr⁻¹
/// = 1e-3 W m⁻² sr⁻¹ ; avec une efficacité lumineuse de l'ordre de 100 à 200 lm/W pour l'éclairage urbain, cela fait
/// ~ 0,1 à 0,2 cd/m². L'image Black Marble livrée est un composite d'illustration (courbe tonale inconnue), non
/// étalonnée en radiance : la constante fixe seulement la visibilité des villes face au jour (rapport ~ 1e-5).
pub const NIGHT_LIGHTS_MAX_CD_M2: f64 = 0.1;

/// Coefficients de l'assombrissement centre-bord du Soleil à 5522 Å : `I(mu)/I(1) = a0 + a1 mu + a2 mu²`,
/// `a = (0,29462 ; 0,98032 ; -0,27494)` (Pierce & Slaughter 1977, Solar Physics 51:25, doi:10.1007/BF00240442,
/// table III, 5522 Å ; `docs/physics/ombres-eclipses.md` § 1). `mu` = cosinus de l'angle entre la normale de surface et
/// la direction de visée. Le shader `shadow.part.wgsl` (`SH_A0..2`) en est le miroir f32 : un test vérifie l'égalité.
pub const SUN_LIMB_DARKENING: [f64; 3] = [0.29462, 0.98032, -0.27494];

/// Valeur de l'assombrissement en `mu` (1 au centre du disque).
pub fn limb_darkening(mu: f64) -> f64 {
    let [a0, a1, a2] = SUN_LIMB_DARKENING;
    a0 + mu * (a1 + mu * a2)
}

/// Moyenne de l'assombrissement sur le disque, pondérée par la surface projetée : `2 ∫ I(mu) mu dmu`
/// `= a0 + 2 a1 / 3 + a2 / 2`.
pub fn limb_darkening_disc_mean() -> f64 {
    let [a0, a1, a2] = SUN_LIMB_DARKENING;
    a0 + 2.0 * a1 / 3.0 + a2 / 2.0
}

/// Diamètre apparent (px) à partir duquel le Soleil est dessiné comme un disque résolu (CA-62 a) ; en dessous, comme une
/// source ponctuelle de même flux.
pub const SUN_RESOLVED_DIAMETER_PX: f64 = 2.0;

/// Diamètre apparent (px) d'un disque de rayon `radius_m` vu à `distance_m` (centre de l'image), pour un champ vertical
/// `fov_y_rad` sur `height_px` pixels : `tan(alpha) H / tan(fov / 2)`, `sin(alpha) = R / d`.
pub fn apparent_diameter_px(radius_m: f64, distance_m: f64, fov_y_rad: f64, height_px: u32) -> f64 {
    let sin_alpha = (radius_m / distance_m).min(0.999_999);
    let tan_alpha = sin_alpha / (1.0 - sin_alpha * sin_alpha).sqrt();
    tan_alpha * f64::from(height_px) / (fov_y_rad * 0.5).tan()
}

/// Le Soleil de rayon affiché `radius_m` vu à `distance_m` est-il dessiné comme un disque résolu (passe `planets`) ? Sinon
/// c'est une source ponctuelle de même flux (passe `stars`). FONCTION UNIQUE des deux passes, appelée avec les mêmes
/// arguments en f64 (champ `CameraView::fov_y_rad`) : à 2,0 px exactement l'une des deux dessine, jamais les deux ni aucune
/// (CA-62 a). Une version f32 du champ dans l'une des passes les ferait diverger à la septième décimale.
pub fn sun_is_resolved(radius_m: f64, distance_m: f64, fov_y_rad: f64, height_px: u32) -> bool {
    apparent_diameter_px(radius_m, distance_m, fov_y_rad, height_px) >= SUN_RESOLVED_DIAMETER_PX
}

/// Magnitude apparente depuis la magnitude absolue et la distance (module de distance).
pub fn apparent_magnitude(absolute: f64, distance_m: f64) -> f64 {
    absolute + 5.0 * (distance_m / (10.0 * PARSEC_M)).log10()
}

/// Éclairement (lux) d'une source de magnitude apparente `magnitude` (bande V).
pub fn illuminance_lux(magnitude: f64) -> f64 {
    ZERO_MAGNITUDE_ILLUMINANCE_LUX * 10f64.powf(-0.4 * magnitude)
}

/// Éclairement (lux) produit par le Soleil à `distance_m` de son centre.
pub fn sun_illuminance_lux(distance_m: f64) -> f64 {
    illuminance_lux(apparent_magnitude(SUN_ABSOLUTE_MAGNITUDE_V, distance_m))
}

/// Angle solide (sr) d'un disque de rayon `radius_m` vu à `distance_m` (calotte sphérique exacte).
pub fn disc_solid_angle(radius_m: f64, distance_m: f64) -> f64 {
    let sin_alpha = (radius_m / distance_m).min(1.0);
    2.0 * PI * (1.0 - (1.0 - sin_alpha * sin_alpha).sqrt())
}

/// Luminance moyenne du disque solaire (cd/m²) : éclairement à 1 au divisé par l'angle solide du disque.
/// Indépendante de la distance (luminance conservée).
pub fn sun_disc_mean_luminance() -> f64 {
    sun_illuminance_lux(AU_M) / disc_solid_angle(SUN_RADIUS_M, AU_M)
}

/// Luminance au centre du disque (cd/m²) : la moyenne divisée par la moyenne de l'assombrissement.
pub fn sun_disc_center_luminance() -> f64 {
    sun_disc_mean_luminance() / limb_darkening_disc_mean()
}

/// Éclairement (lux) reçu par une surface perpendiculaire aux rayons à `distance_m` du Soleil.
pub fn irradiance_scale(distance_m: f64) -> f64 {
    sun_illuminance_lux(distance_m)
}

/// Facteur qui, multiplié par l'albédo et le cosinus d'incidence, donne la valeur stockée dans le tampon HDR d'une
/// surface lambertienne : `E · P / π`.
pub fn lambert_hdr_scale(distance_to_sun_m: f64) -> f64 {
    sun_illuminance_lux(distance_to_sun_m) * HDR_PRE_EXPOSURE / PI
}

// --- Exposition (OD-2 A) -------------------------------------------------------------------------------------------

/// Luminance moyenne mesurée reproduite à ce niveau d'affichage linéaire (gris moyen 18 %, convention de la photographie).
pub const MIDDLE_GREY: f64 = 0.18;

/// Valeur d'affichage linéaire maximale du centile des hautes lumières (`HIGHLIGHT_TAIL`) : une surface diffuse éclairée
/// ne dépasse pas ce niveau, qui la reproduit sans l'écrêter (après la courbe de tonemapping, 1,0 donne 0,53, soit
/// 194/255 en sRGB). Choix de réalisation (exposition « à droite » sans brûler), pas une mesure : modifiable par l'owner
/// avec le point blanc de la courbe (`tonemap::WHITE_POINT`).
pub const HIGHLIGHT_DISPLAY: f64 = 1.0;

/// Part des pixels mesurés autorisée au-dessus de `HIGHLIGHT_DISPLAY` (donc le centile 99).
pub const HIGHLIGHT_TAIL: f64 = 0.01;

/// Luminance moyenne mesurée minimale (cd/m²) : sensibilité maximale de l'appareil. `2^-6`, soit `EV100 = -3`
/// (`EV100 = log2(L · 100 / 12,5)`, ISO 2720). Une scène sans surface éclairée notable (< 1 % des pixels au-dessus de
/// ce seuil) est exposée à ce niveau : les étoiles sont visibles, sans que le seuil de mesure monte avec elles.
/// Choix de réalisation (paramètre d'appareil), pas une mesure.
pub const METER_FLOOR_CD_M2: f64 = 1.0 / 64.0;

/// Borne de la compensation d'exposition manuelle (EV, en valeur absolue).
pub const MAX_BIAS_EV: f64 = 8.0;

/// Compensation d'exposition effective (EV) : celle de la caméra du produit (`CameraView::exposure_bias_ev`, réglage de
/// l'utilisateur) plus le réglage direct du moteur (`PostSettings`, tests et outils). Non finie : 0 ; bornée à
/// `MAX_BIAS_EV`. Fonction UNIQUE de l'exposition automatique et du dimensionnement des sources ponctuelles.
pub fn effective_bias_ev(camera_ev: f64, manual_ev: f64) -> f64 {
    let sum = camera_ev + manual_ev;
    if sum.is_finite() {
        sum.clamp(-MAX_BIAS_EV, MAX_BIAS_EV)
    } else {
        0.0
    }
}

/// Plus grand facteur d'affichage que l'exposition automatique puisse appliquer pour la compensation `bias_ev` : celui du
/// plancher de la mesure (sensibilité maximale). Borne supérieure de l'exposition d'une frame, connue sans relecture GPU.
pub fn max_display_scale(bias_ev: f64) -> f64 {
    display_scale(METER_FLOOR_CD_M2, bias_ev)
}

/// Valeur d'affichage linéaire sous laquelle l'aile d'une source ponctuelle est invisible : moins d'une demi-marche de
/// l'OETF sRGB 8 bits (`0,5 / 255 / 12,92`). Le quadrilatère d'une source est dimensionné pour que sa gaussienne y
/// descende avant le bord (`shaders/stars/stars.wgsl`).
pub const POINT_SOURCE_INVISIBLE_DISPLAY: f64 = 0.5 / 255.0 / 12.92;

/// Luminance moyenne mesurée maximale (cd/m²) : `2^16`, `EV100 = 19` ; au-delà l'image est sous-exposée.
pub const METER_CEILING_CD_M2: f64 = 65_536.0;

/// Plafond relevé (ADR-0031 point 8), appliqué seulement quand l'image contient une surface éclairée au-delà de 2^18 cd/m² :
/// une planète à 0,05 au d'une étoile de 1 M☉ vaut ~4e6 cd/m², et ~1e9 à 0,05 au d'une étoile de 5 M☉.
pub const METER_CEILING_BRIGHT_CD_M2: f64 = 1_073_741_824.0;

/// Valeur d'exposition `EV100` (ISO 100) d'une luminance moyenne `l_avg` (cd/m²) : `log2(l_avg · S / K)`, `S = 100`,
/// `K = 12,5` (ISO 2720 ; Lagarde & de Rousiers 2014, « Moving Frostbite to PBR », SIGGRAPH).
pub fn ev100_of_luminance(l_avg_cd_m2: f64) -> f64 {
    (l_avg_cd_m2 * 100.0 / 12.5).log2()
}

/// Luminance mesurée bornée par les limites de l'appareil.
pub fn clamp_meter(l_avg_cd_m2: f64) -> f64 {
    l_avg_cd_m2.clamp(METER_FLOOR_CD_M2, METER_CEILING_CD_M2)
}

/// Facteur appliqué aux valeurs STOCKÉES dans le tampon HDR pour obtenir la valeur d'affichage linéaire :
/// `MIDDLE_GREY / (l_avg · P) · 2^bias`.
pub fn display_scale(l_avg_cd_m2: f64, bias_ev: f64) -> f64 {
    MIDDLE_GREY / (clamp_meter(l_avg_cd_m2) * HDR_PRE_EXPOSURE) * bias_ev.exp2()
}

/// Luminance (cd/m²) rendue au blanc d'affichage (1,0 linéaire) pour une luminance moyenne mesurée.
pub fn white_luminance(l_avg_cd_m2: f64, bias_ev: f64) -> f64 {
    1.0 / (display_scale(l_avg_cd_m2, bias_ev) * HDR_PRE_EXPOSURE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sun_is_resolved_exactly_from_2_px_and_the_choice_does_not_depend_on_the_float_width() {
        let height = 1080;
        let fov = std::f64::consts::FRAC_PI_3;
        let distance_for = |px: f64| {
            let tan_alpha = px * (fov * 0.5).tan() / f64::from(height);
            SUN_RADIUS_M * (1.0 + tan_alpha * tan_alpha).sqrt() / tan_alpha
        };
        assert!(sun_is_resolved(
            SUN_RADIUS_M,
            distance_for(2.0),
            fov,
            height
        ));
        assert!(!sun_is_resolved(
            SUN_RADIUS_M,
            distance_for(1.999_999),
            fov,
            height
        ));
        // Le champ arrondi en f32 (ce que faisait la passe `stars`) donnerait un autre diamètre : la fonction partagée
        // ne reçoit que le f64 de la caméra.
        let fov32 = f64::from(fov as f32);
        assert_ne!(fov, fov32);
        let d = apparent_diameter_px(SUN_RADIUS_M, distance_for(2.0), fov32, height);
        assert!(
            d < 2.0,
            "avec un champ f32 le diamètre à 2,0 px serait {d} : ce serait la divergence du défaut corrigé"
        );
    }

    #[test]
    fn the_effective_bias_adds_camera_and_manual_settings_and_is_bounded() {
        assert_eq!(effective_bias_ev(1.0, 0.5), 1.5);
        assert_eq!(effective_bias_ev(20.0, 0.0), MAX_BIAS_EV);
        assert_eq!(effective_bias_ev(-20.0, 0.0), -MAX_BIAS_EV);
        assert_eq!(effective_bias_ev(f64::NAN, 1.0), 0.0);
        // +1 EV double la valeur affichée.
        assert!((display_scale(1.0, 1.0) / display_scale(1.0, 0.0) - 2.0).abs() < 1e-12);
        // Le facteur maximal est celui du plancher de la mesure, avec la compensation.
        assert_eq!(
            max_display_scale(2.0),
            display_scale(METER_FLOOR_CD_M2, 2.0)
        );
    }

    #[test]
    fn the_parsec_matches_the_iau_value() {
        // IAU 2015 B2 : 3,085 677 581 491 367e16 m.
        assert!((PARSEC_M - 3.085_677_581_491_367e16).abs() / PARSEC_M < 1e-15);
    }

    #[test]
    fn the_sun_at_one_au_is_minus_26_76_and_130_klux() {
        let m = apparent_magnitude(SUN_ABSOLUTE_MAGNITUDE_V, AU_M);
        // constantes.md : -26,762 (4,81 - 31,572).
        assert!((m + 26.762).abs() < 0.002, "{m}");
        let e = sun_illuminance_lux(AU_M);
        assert!((e / 1.285e5 - 1.0).abs() < 0.01, "{e}");
        // Recoupement : 1361 W/m² x 93 lm/W = 1,266e5 lx (efficacité lumineuse non sourcée avec précision).
        assert!((e / (1361.0 * 93.0) - 1.0).abs() < 0.03);
    }

    #[test]
    fn the_sun_disc_luminance_is_a_few_1e9_cd_per_m2_and_fits_in_half_float() {
        let mean = sun_disc_mean_luminance();
        let centre = sun_disc_center_luminance();
        assert!((1.5e9..2.5e9).contains(&mean), "{mean}");
        assert!(centre > mean);
        // Valeur stockée au centre : sous le maximum d'un f16 avec de la marge (rayons agrandis et mélanges compris).
        let stored = centre * HDR_PRE_EXPOSURE;
        assert!(stored < 65_504.0 * 0.6, "{stored}");
        // Le disque rend à 1 au l'éclairement : somme de L sur le disque = E (à l'assombrissement près, par construction).
        let omega = disc_solid_angle(SUN_RADIUS_M, AU_M);
        assert!((mean * omega / sun_illuminance_lux(AU_M) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn the_limb_darkening_is_one_at_the_centre_and_a0_at_the_edge() {
        assert!((limb_darkening(1.0) - 1.0).abs() < 1e-12);
        assert!((limb_darkening(0.0) - SUN_LIMB_DARKENING[0]).abs() < 1e-12);
        // Moyenne par intégration numérique de 2 I(mu) mu dmu.
        let n = 100_000;
        let integral: f64 = (0..n)
            .map(|i| {
                let mu = (f64::from(i) + 0.5) / f64::from(n);
                2.0 * limb_darkening(mu) * mu / f64::from(n)
            })
            .sum();
        assert!((integral - limb_darkening_disc_mean()).abs() < 1e-8);
    }

    #[test]
    fn a_sunlit_white_lambertian_surface_at_one_au_is_about_4e4_cd_per_m2() {
        let l = sun_illuminance_lux(AU_M) / PI;
        assert!((3.5e4..4.5e4).contains(&l), "{l}");
        assert!(
            (lambert_hdr_scale(AU_M) * PI / HDR_PRE_EXPOSURE - sun_illuminance_lux(AU_M)).abs()
                < 1e-6
        );
    }

    #[test]
    fn the_exposure_maps_the_metered_luminance_to_middle_grey_and_obeys_the_bias() {
        for l in [0.05, 1.0, 1.0e4] {
            let stored = l * HDR_PRE_EXPOSURE;
            assert!((stored * display_scale(l, 0.0) - MIDDLE_GREY).abs() < 1e-12);
            assert!((stored * display_scale(l, 1.0) - 2.0 * MIDDLE_GREY).abs() < 1e-12);
        }
        // Limites de l'appareil : sous le plancher, la mise à l'échelle ne monte plus.
        assert_eq!(
            display_scale(1e-9, 0.0),
            display_scale(METER_FLOOR_CD_M2, 0.0)
        );
        assert!((ev100_of_luminance(METER_FLOOR_CD_M2) + 3.0).abs() < 1e-12);
        assert!((ev100_of_luminance(METER_CEILING_CD_M2) - 19.0).abs() < 1e-12);
    }

    #[test]
    fn the_sun_to_sirius_flux_ratio_at_one_au_is_the_value_of_constantes_md() {
        // docs/physics/constantes.md : 1,345e10 à 1 au (V de Sirius : -1,44, Hipparcos).
        let ratio = illuminance_lux(apparent_magnitude(SUN_ABSOLUTE_MAGNITUDE_V, AU_M))
            / illuminance_lux(-1.44);
        assert!((ratio / 1.345e10 - 1.0).abs() < 0.01, "{ratio:e}");
    }
}
