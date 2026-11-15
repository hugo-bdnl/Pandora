//! Ciel réel (lot R3d) : charge le catalogue d'étoiles et le téléverse UNE fois dans la passe `stars`.
//!
//! La parallaxe, le mouvement propre et l'éclairement par distance sont calculés par image sur le GPU (`render`,
//! ADR-0026 et plan R3 § 2.3) : aucun appel après un saut de date. `app` ne fait que convertir `StarRecord` en `StarDraw`.

use std::path::Path;
use std::time::Instant;

use pandora_data::stars::StarRecord;
use pandora_data::{DataRoot, locate_root, sources, stars};
use pandora_model::galactic::solar_system_origin;
use pandora_render::photometry::PARSEC_M;
use pandora_render::{Renderer, StarDraw};

/// Une étoile du catalogue vue par la passe `stars` : direction et mouvement propre à J2016,0, distance, V et couleur.
/// Température absente : NaN, que la passe affiche en blanc D65.
pub fn star_draw(record: &StarRecord) -> StarDraw {
    let f32s = |v: [f64; 3]| [v[0] as f32, v[1] as f32, v[2] as f32];
    StarDraw {
        direction_epoch_icrf: f32s(record.direction_icrf_at(stars::STAR_EPOCH_TDB_S)),
        proper_motion_rad_per_yr: f32s(record.proper_motion_vector_rad_per_yr()),
        distance_pc: (record.distance.metres() / PARSEC_M) as f32,
        v_mag: record.v_mag,
        color_temperature_k: record.color_temperature_k().unwrap_or(f32::NAN),
    }
}

/// Une instance par étoile, dans l'ordre du catalogue (V croissante).
pub fn star_draws(catalog: &stars::StarCatalog) -> Vec<StarDraw> {
    catalog.iter().map(star_draw).collect()
}

/// Préfixe des étoiles de `v_mag <= v_max` (levier 3 du plan : le fichier est trié par V croissante, couper ne demande
/// aucune régénération). Le produit charge tout (D79) ; la fonction reste disponible pour un repli.
pub fn brightest_prefix(draws: &[StarDraw], v_max: f32) -> &[StarDraw] {
    &draws[..draws.partition_point(|s| s.v_mag <= v_max)]
}

/// Charge `data/stars/` sous `root` ; toute erreur (absent, corrompu) devient un message, jamais une panique.
pub fn load_draws(root: &Path) -> Result<Vec<StarDraw>, String> {
    let data_root: DataRoot = locate_root(Some(root), root)
        .map_err(|e| format!("catalogue d'étoiles : racine des données : {e}"))?;
    let (table, _) = sources::load_sources(&data_root)
        .map_err(|e| format!("catalogue d'étoiles : table des sources : {e}"))?;
    let catalog =
        stars::load(&data_root, &table).map_err(|e| format!("catalogue d'étoiles : {e}"))?;
    Ok(star_draws(&catalog))
}

/// Charge le catalogue et fait l'unique `set_stars`. Retourne le nombre d'étoiles.
pub fn install(renderer: &mut Renderer, root: &Path) -> Result<usize, String> {
    let started = Instant::now();
    let draws = load_draws(root)?;
    renderer.set_stars(solar_system_origin(), &draws);
    log::info!(
        "catalogue d'étoiles : {} étoiles chargées et téléversées en {:.0} ms",
        draws.len(),
        started.elapsed().as_secs_f64() * 1000.0
    );
    Ok(draws.len())
}
