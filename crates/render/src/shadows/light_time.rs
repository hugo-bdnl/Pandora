//! Temps de lumière des ombres (lot 2e d'E1.2, EF-04b (3), CA-122 volet rendu ; `docs/physics/ombres-eclipses.md` § 2).
//!
//! Le rendu ne calcule AUCUN temps de lumière (QO-2 d'ADR-0029) et ne dépend pas de `pandora-world` : il LIT les positions
//! retardées par une [`LightTimeSource`] que l'application branche sur la vue de publication (`RenderFrame::light_time`). Seul
//! l'éclairement est retardé : le récepteur, la caméra et les corps dessinés restent à leur position géométrique à `t`.
//!
//! # Contrat
//!
//! Pour un récepteur placé en `receiver` (son CENTRE, position géométrique à `t`) : la position du Soleil, ou d'un corps
//! identifié par `BodyDraw::key`, à l'instant retardé `t - tau`, `tau = |receiver - r(t - tau)| / c`. `None` : lecture
//! impossible (instant retardé antérieur à la fenêtre lisible, objet pas encore créé, clé inconnue) ; le plan prend alors la
//! position géométrique à `t` pour CETTE paire, la compte dans `ShadowStats::light_time_fallbacks`, jamais en silence (la source
//! journalise).
//!
//! # Pourquoi une lecture à la demande
//!
//! Le retard dépend du récepteur : une position retardée par occultant, commune à tous, serait fausse (ombre d'Io sur Jupiter :
//! `tau` = 1,4 s ; vue de la Terre : 2 100 s). Pour 26 corps, 650 paires ; le plan pré-filtre sur les positions géométriques avec
//! une marge qui couvre le décalage du retard (`prefilter_margin_m`) et ne lit que les paires survivantes (quelques-unes par
//! récepteur).
//!
//! # Récepteur pris à son centre
//!
//! Sur la sphère du récepteur, `tau` varie de `+-R/c`. L'erreur transverse de l'ombre est bornée par `(v/c) R` (`v` : vitesse
//! barycentrique de l'occultant). Majorant hors transit : ~6 km pour Europe sur le limbe de Jupiter (R/c = 0,24 s, 26 km/s).
//! En transit, calculé : 0,26 à 1,04 km pour les Galiléennes sur Jupiter, 0,27 à 0,56 km pour la Lune sur la Terre, au plus
//! 1,5 km pour Mimas sur Saturne, soit moins de 0,1 pixel sur un disque de 1 000 px, étirement au limbe compris. Le décalage
//! total que le retard corrige n'est pas toujours « de 10 à 90 km » : 2 à 6 km pour Europe en transit, jusqu'à 87 km pour Callisto
//! (`docs/physics/ombres-eclipses.md` § 2, « Rendu »). `TOL-71` se vérifie contre la solution convergée AU CENTRE du récepteur,
//! non en chaque point éclairé.
//!
//! # Exclusions
//!
//! L'ombre de Saturne sur ses anneaux et celle des anneaux sur Saturne (`rings/shadow.rs`) restent géométriques : le retard
//! (tau = 0,25 à 0,46 s) y déplace l'ombre de 2 à 4,5 km, contre une pénombre de ~120 km. La caméra, la direction d'ombrage
//! diffus et le dessin restent à `t`. Hors modèle : Shapiro ; effet du mouvement de la
//! surface sur l'ombrage propre (`v_récepteur/c`, 1e-4 rad pour la Terre, moins de 0,1 px ; `ombres-eclipses.md` § 2, « Rendu »).
//!
//! # Borne de vitesse du pré-filtre
//!
//! Les événements acceptent des vitesses jusqu'à 0,1 c (`VELOCITY_MAX_OVER_C`) : la source fournit la borne `v/c` de l'image
//! (`LightTimeSource::max_speed_over_c`, vitesses des objets de l'image, plancher [`V_OVER_C_MAX`]). La vitesse à `t` ne borne pas
//! exactement celle sur `[t - tau, t]` : la source applique une réserve (documentée côté app) et la marge prend `eps / (1 - eps)`
//! (`tau <= rel / (c - v)`). Une accélération extrême sur `tau` peut donc encore dépasser la réserve : la paire serait alors
//! perdue par le pré-filtre ; c'est une limite connue, pas une garantie.

use pandora_coords::UniversePos;

/// Rapport `|v| / c` maximal d'un corps de la scène (`crates/world/src/light_time.rs` : `v/c <= 3e-4`, Mercure 59 km/s au
/// périhélie ~ 2e-4). Sert à borner, pour le pré-filtre, le décalage `|r(t) - r(t - tau)| <= (v/c) |receiver - r(t)|`.
pub const V_OVER_C_MAX: f64 = 3.0e-4;

/// Source des positions retardées d'une frame (voir le module).
pub trait LightTimeSource: std::fmt::Debug {
    /// Source de lumière `key` (`LightSource::key`) retardée, vue de `receiver` (centre du récepteur à `t_tdb_s`).
    fn light(&self, receiver: UniversePos, t_tdb_s: f64, key: u64) -> Option<UniversePos>;
    /// Corps `key` (`BodyDraw::key`) retardé, vu de `receiver` à `t_tdb_s`.
    fn body(&self, receiver: UniversePos, t_tdb_s: f64, key: u64) -> Option<UniversePos>;
    /// Borne de `|v| / c` des corps de l'image (réserve comprise) pour la marge du pré-filtre ; le plan prend au moins
    /// [`V_OVER_C_MAX`].
    fn max_speed_over_c(&self) -> f64 {
        V_OVER_C_MAX
    }
}

/// Marge (m) à ajouter à la portée du cône de pénombre calculé sur les positions GÉOMÉTRIQUES pour ne perdre aucune paire que les
/// positions retardées toucheraient. `rel_m` : distance récepteur-occultant ; `sun_m` : distance récepteur-Soleil ;
/// `behind_m` : profondeur du récepteur derrière l'occultant sur l'axe Soleil-occultant (rayon du récepteur compris) ;
/// `occluder_sun_m` : distance Soleil-occultant.
///
/// Le décalage de l'occultant est au plus `delta_o = eps rel`, celui du Soleil `delta_s = eps sun` (`eps` = `speed_over_c`, au moins [`V_OVER_C_MAX`], et `eps / (1 - eps)`).
/// L'écart latéral au récepteur change d'au plus `delta_o` (récepteur contre occultant) plus la rotation de l'axe,
/// `(delta_o + delta_s) / D` radians, fois la profondeur : `delta_o + (delta_o + delta_s) behind / D`. Facteur 2 de réserve (portée
/// et pente du cône varient au second ordre).
pub fn prefilter_margin_m(
    rel_m: f64,
    sun_m: f64,
    behind_m: f64,
    occluder_sun_m: f64,
    speed_over_c: f64,
) -> f64 {
    // `tau <= d / (c - v)` : le décalage `v tau` est au plus `eps / (1 - eps) d`.
    let eps = speed_over_c.clamp(V_OVER_C_MAX, 0.5);
    let eps = eps / (1.0 - eps);
    let delta_o = eps * rel_m;
    let delta_s = eps * sun_m;
    2.0 * (delta_o + (delta_o + delta_s) * behind_m.max(0.0) / occluder_sun_m.max(1.0))
}
