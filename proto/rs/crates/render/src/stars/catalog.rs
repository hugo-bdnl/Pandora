//! Catalogue HYG (sous-ensemble `hyg-subset.csv`, CC BY-SA 4.0, voir `assets/LICENSES.md`) : lecture, conversion
//! parsec vers mètres, étoiles les plus brillantes.
//!
//! Colonnes : `id, x_pc, y_pc, z_pc, mag, ci, proper`. Repère : équatorial J2000 cartésien du catalogue, c'est-à-dire
//! les axes de l'ICRF de la scène (x vers RA 0 h Dec 0, z vers le pôle nord céleste). Les mouvements propres sont
//! ignorés (positions J2000).

use std::path::Path;

use glam::DVec3;

use super::color::DEFAULT_BV;

/// Unité astronomique (m), IAU 2012 B2 (exacte).
const ASTRONOMICAL_UNIT_M: f64 = 149_597_870_700.0;
/// Parsec (m) : 648 000 / pi UA, IAU 2015 résolution B2.
pub const PARSEC_M: f64 = 648_000.0 / std::f64::consts::PI * ASTRONOMICAL_UNIT_M;
/// Les étoiles plus proches que cette distance (pc) sont le Soleil du catalogue : exclues (F7).
const SUN_EXCLUSION_PC: f64 = 1.0e-3;
const HEADER: &str = "id,x_pc,y_pc,z_pc,mag,ci,proper";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CatalogStar {
    pub id: u32,
    /// Position dans le repère de l'ICRF centré sur l'origine de l'univers (m).
    pub position_m: DVec3,
    /// Magnitude apparente vue du système solaire.
    pub mag: f32,
    /// Indice B-V (absent : `DEFAULT_BV`).
    pub bv: f32,
}

fn field<'a>(parts: &[&'a str], index: usize, line_no: usize) -> Result<&'a str, String> {
    parts
        .get(index)
        .copied()
        .ok_or_else(|| format!("ligne {line_no} : colonne {index} absente"))
}

fn number(text: &str, name: &str, line_no: usize) -> Result<f64, String> {
    text.trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or_else(|| format!("ligne {line_no} : `{name}` invalide ({text:?})"))
}

/// Analyse le CSV du catalogue. Une ligne invalide est une erreur (jamais ignorée en silence).
pub fn parse(text: &str) -> Result<Vec<CatalogStar>, String> {
    let mut lines = text.lines();
    let header = lines.next().ok_or("catalogue vide")?;
    if header.trim() != HEADER {
        return Err(format!("en-tête inattendu : {header:?}"));
    }
    let mut stars = Vec::with_capacity(100_000);
    for (index, line) in lines.enumerate() {
        let line_no = index + 2;
        if line.trim().is_empty() {
            continue;
        }
        // `proper` est le dernier champ (peut contenir des espaces) : au plus 7 morceaux.
        let parts: Vec<&str> = line.splitn(7, ',').collect();
        let id = field(&parts, 0, line_no)?
            .trim()
            .parse::<u32>()
            .map_err(|e| format!("ligne {line_no} : `id` invalide ({e})"))?;
        let [x, y, z] = [(1, "x_pc"), (2, "y_pc"), (3, "z_pc")]
            .map(|(i, name)| field(&parts, i, line_no).and_then(|t| number(t, name, line_no)));
        let (x, y, z) = (x?, y?, z?);
        let mag = number(field(&parts, 4, line_no)?, "mag", line_no)?;
        let ci_text = field(&parts, 5, line_no)?.trim();
        let bv = if ci_text.is_empty() {
            DEFAULT_BV
        } else {
            number(ci_text, "ci", line_no)?
        };
        let position_pc = DVec3::new(x, y, z);
        if position_pc.length() < SUN_EXCLUSION_PC {
            continue;
        }
        stars.push(CatalogStar {
            id,
            position_m: position_pc * PARSEC_M,
            mag: mag as f32,
            bv: bv as f32,
        });
    }
    Ok(stars)
}

/// Lit et analyse le catalogue.
pub fn load(path: &Path) -> Result<Vec<CatalogStar>, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("lecture de {} : {e}", path.display()))?;
    parse(&text).map_err(|e| format!("{} : {e}", path.display()))
}

/// Les `count` étoiles les plus brillantes, par magnitude croissante puis identifiant croissant (départage stable).
pub fn brightest(stars: &[CatalogStar], count: usize) -> Vec<CatalogStar> {
    let mut sorted: Vec<CatalogStar> = stars.to_vec();
    sorted.sort_by(|a, b| a.mag.total_cmp(&b.mag).then(a.id.cmp(&b.id)));
    sorted.truncate(count);
    sorted
}

/// Chemin du catalogue dans les assets partagés.
pub fn default_path() -> Result<std::path::PathBuf, String> {
    Ok(crate::assets::shared_assets_dir()?
        .join("catalog")
        .join("hyg-subset.csv"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "id,x_pc,y_pc,z_pc,mag,ci,proper\n\
        32263,-0.494323,2.476731,-0.758485,-1.44,0.009,Sirius\n\
        118360,1.689045,8.828648,9.308413,0.96,,\n\
        7,0.0,0.0,0.0,-26.7,0.656,Sol\n\
        71456,-0.495203,-0.414084,-1.156625,-0.01,0.71,Rigil Kentaurus\n";

    #[test]
    fn module_is_declared() {}

    #[test]
    fn parsec_is_the_iau_2015_value() {
        // IAU 2015 B2 : 1 pc = 648000/pi au = 3,0856775814913673e16 m.
        assert!(
            (PARSEC_M - 3.085_677_581_491_367e16).abs() < 8.0,
            "{PARSEC_M}"
        );
    }

    #[test]
    fn rows_are_converted_to_metres_and_the_sun_is_excluded() {
        let stars = parse(SAMPLE).expect("catalogue");
        assert_eq!(stars.len(), 3, "Sol exclu");
        let sirius = stars[0];
        assert_eq!(sirius.id, 32263);
        let expected = DVec3::new(-0.494323, 2.476731, -0.758485) * PARSEC_M;
        assert!((sirius.position_m - expected).length() < 1.0);
        assert!((sirius.mag + 1.44).abs() < 1.0e-6);
        // 4,37 pc : Sirius à 8,6 al.
        let d_pc = sirius.position_m.length() / PARSEC_M;
        assert!((d_pc - 2.637).abs() < 0.01, "{d_pc}");
    }

    #[test]
    fn missing_color_index_falls_back_to_the_solar_value() {
        let stars = parse(SAMPLE).expect("catalogue");
        assert_eq!(f64::from(stars[1].bv), f64::from(DEFAULT_BV as f32));
    }

    #[test]
    fn invalid_catalogues_are_explicit_errors() {
        assert!(parse("").is_err());
        assert!(parse("a,b,c\n").is_err());
        let bad_number = format!("{HEADER}\n1,x,2,3,4,5,\n");
        assert!(parse(&bad_number).unwrap_err().contains("ligne 2"));
        let short = format!("{HEADER}\n1,2,3\n");
        assert!(parse(&short).is_err());
        let infinite = format!("{HEADER}\n1,inf,2,3,4,5,\n");
        assert!(parse(&infinite).is_err());
    }

    #[test]
    fn brightest_sorts_by_magnitude_then_id() {
        let text = format!(
            "{HEADER}\n5,1,0,0,2.0,0.1,\n3,0,1,0,1.0,0.1,\n2,0,0,1,1.0,0.1,\n9,1,1,0,-1.0,0.1,\n"
        );
        let stars = parse(&text).expect("catalogue");
        let ids: Vec<u32> = brightest(&stars, 3).iter().map(|s| s.id).collect();
        assert_eq!(ids, vec![9, 2, 3]);
        assert_eq!(brightest(&stars, 99).len(), 4);
    }

    #[test]
    fn the_shared_catalogue_loads_and_starts_with_sirius() {
        let stars = load(&default_path().expect("assets")).expect("hyg");
        assert_eq!(stars.len(), 91_793);
        let top = brightest(&stars, 20);
        assert_eq!(top.len(), 20);
        assert_eq!(top[0].id, 32263);
        // Les 20 plus brillantes sont de magnitude < 1,3 ; la 20e est Mimosa (id HYG 62239, départage de la magnitude 1,25 par id).
        assert!(top.iter().all(|s| s.mag < 1.3));
        assert_eq!(top[19].id, 62239);
        assert!(stars.iter().all(|s| s.position_m.length() > 1.0e16));
    }
}
