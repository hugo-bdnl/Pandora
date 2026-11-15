//! Lot R3b (ADR-0025, `docs/architecture/plan-r3.md`) : chargeur du catalogue d'étoiles, parité avec le format Python
//! (`tools/data/starformat.py`) et contrôles CA-63 sur le vrai `data/stars/stars.bin`.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use pandora_data::stars::binary::{
    self, CATALOGUE_GAIA, CATALOGUE_HIPPARCOS, HEADER_SIZE, RECORD_SIZE,
};
use pandora_data::stars::{
    CatalogueSources, STAR_EPOCH_TDB_S, StarCatalog, StarColor, StarDistance, StarFlags,
    StarRecord, catalog_from_bytes,
};
use pandora_data::{DataError, DataRoot, locate_root, sources::load_sources};
use pandora_model::{SourceId, SourceTable, StarId};
use serde::Deserialize;
use sha2::{Digest, Sha256};

const JULIAN_YEAR_S: f64 = 31_557_600.0;
const ARCSEC_PER_RAD: f64 = 648_000.0 / std::f64::consts::PI;
/// Parsec en m : 648 000 / pi au (IAU 2015 B2), au = 149 597 870 700 m (IAU 2012 B2).
const PARSEC_M: f64 = 648_000.0 / std::f64::consts::PI * 149_597_870_700.0;
/// Source Gaia DR3 de l'étoile de Barnard (`catalogue-etoiles.md` § 5, identification non vérifiée par ailleurs).
const BARNARD_GAIA_ID: u64 = 4_472_832_130_942_575_872;

// ---------------------------------------------------------------- aides

fn repo_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name),
    )
    .expect("fixture")
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn bits(text: &str) -> u64 {
    u64::from_str_radix(text.strip_prefix("0x").expect("préfixe 0x"), 16).expect("motif binaire")
}

fn f32_of(text: &str) -> f32 {
    f32::from_bits(u32::try_from(bits(text)).unwrap())
}

struct Real {
    sources: SourceTable,
    catalog: StarCatalog,
    gaia: SourceId,
    hipparcos: SourceId,
}

fn real() -> &'static Real {
    static REAL: OnceLock<Real> = OnceLock::new();
    REAL.get_or_init(|| {
        let root = locate_root(Some(&repo_dir()), Path::new("nowhere")).expect("racine");
        let (sources, _) = load_sources(&root).expect("sources");
        let catalog = pandora_data::stars::load(&root, &sources).expect("catalogue réel");
        let text = std::fs::read_to_string(repo_dir().join("data/sources.json")).unwrap();
        let entries: Vec<serde_json::Value> = serde_json::from_str(&text).unwrap();
        let by_key = |key: &str| {
            let e = entries.iter().find(|e| e["key"] == key).expect("clé");
            SourceId(u32::try_from(e["id"].as_u64().unwrap()).unwrap())
        };
        Real {
            gaia: by_key("gaia-dr3"),
            hipparcos: by_key("hipparcos-1997"),
            sources,
            catalog,
        }
    })
}

fn test_sources() -> CatalogueSources {
    CatalogueSources {
        gaia: SourceId(3),
        hipparcos: SourceId(4),
    }
}

/// Recalcule le SHA-256 de l'en-tête après une modification volontaire du contenu.
fn resign(mut bytes: Vec<u8>) -> Vec<u8> {
    let digest = Sha256::digest(&bytes[HEADER_SIZE..]);
    bytes[32..64].copy_from_slice(&digest);
    bytes
}

fn norm(v: [f64; 3]) -> f64 {
    libm::sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2])
}

fn separation_rad(a: [f64; 3], b: [f64; 3]) -> f64 {
    let cross = [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ];
    libm::atan2(norm(cross), a[0] * b[0] + a[1] * b[1] + a[2] * b[2])
}

fn unit(ra: f64, dec: f64) -> [f64; 3] {
    let cd = libm::cos(dec);
    [cd * libm::cos(ra), cd * libm::sin(ra), libm::sin(dec)]
}

// ------------------------------------------------- parité Python / Rust

#[derive(Deserialize)]
struct Expected {
    recipe_version: u32,
    epoch_tdb_s_bits: String,
    g_limit_bits: String,
    file_sha256: String,
    payload_sha256: String,
    total_bytes: usize,
    gaia_count: u32,
    hip_count: u32,
    stars: Vec<ExpectedStar>,
}

#[derive(Deserialize)]
struct ExpectedStar {
    star_id: u32,
    gaia_dr3_id: u64,
    hip_id: u32,
    catalogue: u8,
    flags: u8,
    colour_type: u8,
    ra_rad_bits: String,
    dec_rad_bits: String,
    pm_ra_bits: String,
    pm_dec_bits: String,
    distance_pc_bits: String,
    v_mag_bits: String,
    g_mag_bits: String,
    colour_bits: String,
}

fn expected() -> Expected {
    serde_json::from_slice(&fixture("stars-reference.expected.json")).expect("JSON")
}

#[test]
fn stars_binary_matches_python_reference() {
    let bytes = fixture("stars-reference.bin");
    let exp = expected();
    assert_eq!(bytes.len(), exp.total_bytes);
    assert_eq!(hex(&Sha256::digest(&bytes)), exp.file_sha256);
    let file = binary::decode("stars-reference.bin", &bytes).expect("fichier de référence");
    assert_eq!(file.recipe_version, exp.recipe_version);
    assert_eq!(file.epoch_tdb_s.to_bits(), bits(&exp.epoch_tdb_s_bits));
    assert_eq!(file.epoch_tdb_s, STAR_EPOCH_TDB_S);
    assert_eq!(u64::from(file.g_limit.to_bits()), bits(&exp.g_limit_bits));
    assert_eq!(hex(&file.payload_sha256), exp.payload_sha256);
    assert_eq!(
        (file.gaia_count, file.hip_count),
        (exp.gaia_count, exp.hip_count)
    );
    assert_eq!(file.stars.len(), exp.stars.len());
    for (raw, e) in file.stars.iter().zip(&exp.stars) {
        let at = e.star_id;
        assert_eq!(raw.gaia_dr3_id, e.gaia_dr3_id, "{at}");
        assert_eq!(raw.hip_id, e.hip_id, "{at}");
        assert_eq!(
            (raw.catalogue, raw.flags, raw.colour_type),
            (e.catalogue, e.flags, e.colour_type),
            "{at}"
        );
        assert_eq!(raw.ra_rad.to_bits(), bits(&e.ra_rad_bits), "{at} ra");
        assert_eq!(raw.dec_rad.to_bits(), bits(&e.dec_rad_bits), "{at} dec");
        for (value, text, name) in [
            (raw.pm_ra_cosdec_mas_per_yr, &e.pm_ra_bits, "pm_ra"),
            (raw.pm_dec_mas_per_yr, &e.pm_dec_bits, "pm_dec"),
            (raw.distance_pc, &e.distance_pc_bits, "distance"),
            (raw.v_mag, &e.v_mag_bits, "v"),
            (raw.g_mag, &e.g_mag_bits, "g"),
            (raw.colour, &e.colour_bits, "colour"),
        ] {
            assert_eq!(u64::from(value.to_bits()), bits(text), "{at} {name}");
        }
    }
}

#[test]
fn reference_records_map_every_field_of_the_file() {
    let bytes = fixture("stars-reference.bin");
    let exp = expected();
    let catalog = catalog_from_bytes("stars-reference.bin", &bytes, test_sources()).unwrap();
    assert_eq!(catalog.len(), exp.stars.len());
    assert!(!catalog.is_empty());
    let mas_to_rad_per_s = std::f64::consts::PI / 648_000_000.0 / JULIAN_YEAR_S;
    for e in &exp.stars {
        let r = catalog.get(StarId(e.star_id)).expect("rang + 1");
        assert_eq!(r.id, StarId(e.star_id));
        assert_eq!(r.name, None);
        assert_eq!(r.gaia_dr3_id, (e.gaia_dr3_id != 0).then_some(e.gaia_dr3_id));
        assert_eq!(r.hip_id, (e.hip_id != 0).then_some(e.hip_id));
        let want_source = if e.catalogue == CATALOGUE_GAIA {
            SourceId(3)
        } else {
            SourceId(4)
        };
        assert_eq!(r.source, want_source);
        assert_eq!(r.ra_rad.to_bits(), bits(&e.ra_rad_bits));
        assert_eq!(r.dec_rad.to_bits(), bits(&e.dec_rad_bits));
        assert_eq!(
            r.pm_ra_cosdec_rad_per_s,
            f64::from(f32_of(&e.pm_ra_bits)) * mas_to_rad_per_s
        );
        assert_eq!(
            r.pm_dec_rad_per_s,
            f64::from(f32_of(&e.pm_dec_bits)) * mas_to_rad_per_s
        );
        assert_eq!(r.v_mag.to_bits(), f32_of(&e.v_mag_bits).to_bits());
        let g = f32_of(&e.g_mag_bits);
        assert_eq!(
            r.g_mag.map(f32::to_bits),
            (!g.is_nan()).then(|| g.to_bits())
        );
        let colour = f32_of(&e.colour_bits);
        assert_eq!(
            r.color,
            match e.colour_type {
                binary::COLOUR_BP_RP => Some(StarColor::BpRp(colour)),
                binary::COLOUR_B_V => Some(StarColor::BV(colour)),
                _ => None,
            }
        );
        let metres = f64::from(f32_of(&e.distance_pc_bits)) * PARSEC_M;
        let estimated = e.flags & binary::FLAG_DISTANCE_ESTIMATED != 0;
        match r.distance {
            StarDistance::Parallax { m } => assert!(!estimated && m == metres),
            StarDistance::BinMedian { m } => assert!(estimated && m == metres),
        }
        let f = r.flags;
        assert_eq!(f.colour_absent, e.flags & binary::FLAG_COLOUR_ABSENT != 0);
        assert_eq!(
            f.colour_out_of_domain,
            e.flags & binary::FLAG_COLOUR_OUT_OF_DOMAIN != 0
        );
        assert_eq!(f.distance_estimated, estimated);
        assert_eq!(
            f.proper_motion_absent,
            e.flags & binary::FLAG_PM_ABSENT != 0
        );
        assert_eq!(r.flags(), f);
    }
    assert!(catalog.get(StarId(0)).is_none());
    let past_the_end = StarId(u32::try_from(exp.stars.len()).unwrap() + 1);
    assert!(catalog.get(past_the_end).is_none());
    assert_eq!(catalog.iter().count(), exp.stars.len());
}

// ------------------------------------------------------------- refus

fn schema_message(result: Result<binary::StarsFile, DataError>) -> String {
    match result {
        Err(DataError::Schema { message, .. }) => message,
        other => panic!("une erreur de schéma était attendue : {other:?}"),
    }
}

fn record_offset(index: usize) -> usize {
    HEADER_SIZE + index * RECORD_SIZE
}

#[test]
fn load_rejects_bad_magic_digest_order_unknown_catalogue_and_nonfinite() {
    let good = fixture("stars-reference.bin");
    assert!(binary::decode("ref", &good).is_ok());

    // Magie.
    let mut bad = good.clone();
    bad[0] = b'X';
    assert!(schema_message(binary::decode("ref", &resign(bad))).contains("magie"));

    // Version de format, ordre des octets, époque, zone réservée.
    for (offset, value, word) in [
        (8, 2_u8, "version"),
        (12, 0, "ordre"),
        (28, 1, "époque"),
        (100, 1, "réservée"),
    ] {
        let mut bad = good.clone();
        bad[offset] = value;
        let message = schema_message(binary::decode("ref", &resign(bad)));
        assert!(message.contains(word), "{word} : {message}");
    }
    // Longueur.
    assert!(schema_message(binary::decode("ref", &good[..good.len() - 1])).contains("octets"));
    assert!(schema_message(binary::decode("ref", &good[..HEADER_SIZE - 1])).contains("octets"));

    // Empreinte du contenu : un octet change sans que l'en-tête suive.
    let mut bad = good.clone();
    bad[record_offset(2) + 40] ^= 1;
    match binary::decode("ref", &bad) {
        Err(DataError::DigestMismatch {
            path,
            expected,
            actual,
        }) => {
            assert_eq!(path, "ref");
            assert_ne!(expected, actual);
        }
        other => panic!("{other:?}"),
    }

    // Comptes Gaia / Hipparcos de l'en-tête.
    let mut bad = good.clone();
    bad[68] += 1;
    assert!(schema_message(binary::decode("ref", &resign(bad))).contains("comptes"));

    // Tri : deux enregistrements échangés (V différentes).
    let mut bad = good.clone();
    let (a, b) = (record_offset(0), record_offset(9));
    for i in 0..RECORD_SIZE {
        bad.swap(a + i, b + i);
    }
    assert!(schema_message(binary::decode("ref", &resign(bad))).contains("tri"));

    // Catalogue inconnu.
    let mut bad = good.clone();
    bad[record_offset(3) + 12] = 3;
    assert!(schema_message(binary::decode("ref", &resign(bad))).contains("catalogue"));

    // Valeurs non finies : ra (f64 à 16), mouvement propre (f32 à 32), distance (40), V (44).
    for (offset, patch) in [
        (16, f64::NAN.to_le_bytes().to_vec()),
        (16, f64::INFINITY.to_le_bytes().to_vec()),
        (32, f32::NAN.to_le_bytes().to_vec()),
        (40, f32::INFINITY.to_le_bytes().to_vec()),
        (44, f32::NAN.to_le_bytes().to_vec()),
    ] {
        let mut bad = good.clone();
        let at = record_offset(4) + offset;
        bad[at..at + patch.len()].copy_from_slice(&patch);
        let message = schema_message(binary::decode("ref", &resign(bad)));
        assert!(
            message.contains("non fini"),
            "décalage {offset} : {message}"
        );
    }

    // Domaine : distance nulle, déclinaison hors [-pi/2, pi/2].
    let mut bad = good.clone();
    let at = record_offset(4) + 40;
    bad[at..at + 4].copy_from_slice(&0.0_f32.to_le_bytes());
    assert!(schema_message(binary::decode("ref", &resign(bad))).contains("distance"));
    let mut bad = good.clone();
    let at = record_offset(4) + 24;
    bad[at..at + 8].copy_from_slice(&2.0_f64.to_le_bytes());
    assert!(schema_message(binary::decode("ref", &resign(bad))).contains("hors domaine"));
}

fn temp_root(name: &str, bin: &[u8], manifest: &str, sources_json: &str) -> DataRoot {
    let dir = std::env::temp_dir().join(format!("pandora-stars-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("data/stars")).unwrap();
    std::fs::write(dir.join("data/sources.json"), sources_json).unwrap();
    std::fs::write(dir.join("data/stars/stars.bin"), bin).unwrap();
    std::fs::write(dir.join("data/stars/stars.json"), manifest).unwrap();
    locate_root(Some(&dir), Path::new("nowhere")).unwrap()
}

fn sources_json(with_hipparcos: bool) -> String {
    let entry = |id: u32, key: &str| {
        format!(
            r#"{{"id":{id},"key":"{key}","citation":"c","url":"u","retrieved_utc":"2026-11-15","licence":"l"}}"#
        )
    };
    let mut all = vec![entry(3, "gaia-dr3")];
    if with_hipparcos {
        all.push(entry(4, "hipparcos-1997"));
    }
    format!("[{}]", all.join(","))
}

fn manifest_for(exp: &Expected, file_sha: &str, payload_sha: &str, stars: usize) -> String {
    format!(
        r#"{{"stars_bin":{{"path":"data/stars/stars.bin","stars":{stars},"gaia":{},"hipparcos":{},"file_sha256":"{file_sha}","payload_sha256":"{payload_sha}"}}}}"#,
        exp.gaia_count, exp.hip_count
    )
}

fn load_in(
    name: &str,
    bin: &[u8],
    manifest: &str,
    with_hip: bool,
) -> Result<StarCatalog, DataError> {
    let root = temp_root(name, bin, manifest, &sources_json(with_hip));
    let (sources, _) = load_sources(&root).unwrap();
    pandora_data::stars::load(&root, &sources)
}

#[test]
fn load_checks_manifest_digests_counts_and_source_keys() {
    let bin = fixture("stars-reference.bin");
    let exp = expected();
    let n = exp.stars.len();
    let good = manifest_for(&exp, &exp.file_sha256, &exp.payload_sha256, n);

    let catalog = load_in("ok", &bin, &good, true).expect("chargement de la fixture");
    assert_eq!(catalog.len(), n);
    assert_eq!(catalog.get(StarId(1)).unwrap().hip_id, Some(32349));

    let zeros = "0".repeat(64);
    for (name, manifest) in [
        ("file", manifest_for(&exp, &zeros, &exp.payload_sha256, n)),
        ("payload", manifest_for(&exp, &exp.file_sha256, &zeros, n)),
    ] {
        match load_in(name, &bin, &manifest, true) {
            Err(DataError::DigestMismatch { path, expected, .. }) => {
                assert_eq!(expected, zeros, "{name}");
                assert_eq!(path, "data/stars/stars.bin");
            }
            other => panic!("{name} : {other:?}"),
        }
    }
    let wrong_count = manifest_for(&exp, &exp.file_sha256, &exp.payload_sha256, n + 1);
    assert!(matches!(
        load_in("count", &bin, &wrong_count, true),
        Err(DataError::Schema { .. })
    ));
    assert!(matches!(
        load_in("nosrc", &bin, &good, false),
        Err(DataError::MissingSource { .. })
    ));
    assert!(matches!(
        load_in("badjson", &bin, "{}", true),
        Err(DataError::Schema { .. })
    ));
    // Un fichier corrompu est refusé même si le manifeste le décrit.
    let mut corrupt = bin.clone();
    corrupt[0] = b'X';
    assert!(matches!(
        load_in("corrupt", &corrupt, &good, true),
        Err(DataError::Schema { .. })
    ));
}

#[test]
fn load_reports_a_missing_star_file_as_io() {
    let root = temp_root("io", b"", "{}", &sources_json(true));
    std::fs::remove_file(root.dir().join("data/stars/stars.bin")).unwrap();
    let (sources, _) = load_sources(&root).unwrap();
    assert!(matches!(
        pandora_data::stars::load(&root, &sources),
        Err(DataError::Io { .. })
    ));
}

// ------------------------------------------------- CA-63, vrai fichier

#[derive(Deserialize)]
struct Manifest {
    format: ManifestFormat,
    counts: ManifestCounts,
    stars_bin: ManifestBin,
}
#[derive(Deserialize)]
struct ManifestFormat {
    g_limit: f32,
}
#[derive(Deserialize)]
struct ManifestCounts {
    total: usize,
    gaia: usize,
    hipparcos: usize,
}
#[derive(Deserialize)]
struct ManifestBin {
    stars: usize,
    file_sha256: String,
}

fn manifest() -> Manifest {
    let text = std::fs::read(repo_dir().join("data/stars/stars.json")).unwrap();
    serde_json::from_slice(&text).expect("stars.json")
}

/// Les 20 étoiles les plus brillantes (`catalogue-etoiles.md` § 4, tableau des numéros HIP).
const TWENTY_BRIGHTEST_HIP: [u32; 20] = [
    32349, 30438, 69673, 71683, 91262, 24608, 24436, 37279, 7588, 27989, 68702, 97649, 60718,
    21421, 65474, 80763, 37826, 113_368, 62434, 102_098,
];

#[test]
fn ca63_catalogue_has_the_twenty_brightest_hip_from_hipparcos() {
    let r = real();
    for hip in TWENTY_BRIGHTEST_HIP {
        let star = r
            .catalog
            .iter()
            .find(|s| s.hip_id == Some(hip))
            .unwrap_or_else(|| panic!("HIP {hip} absente"));
        assert_eq!(star.source, r.hipparcos, "HIP {hip} : provenance");
        assert_eq!(star.gaia_dr3_id, None, "HIP {hip}");
        assert!(star.v_mag < 1.3, "HIP {hip} : V = {}", star.v_mag);
    }
}

#[test]
fn ca63_no_gaia_hipparcos_pair_within_3_arcsec() {
    let r = real();
    let limit = 3.0 / ARCSEC_PER_RAD;
    let mut gaia: Vec<(f64, f64)> = Vec::new();
    let mut hip: Vec<(f64, f64)> = Vec::new();
    for s in r.catalog.iter() {
        let target = if s.source == r.hipparcos {
            &mut hip
        } else {
            &mut gaia
        };
        target.push((s.dec_rad, s.ra_rad));
    }
    assert!(!hip.is_empty() && !gaia.is_empty());
    gaia.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut tested = 0_usize;
    for &(dec, ra) in &hip {
        let start = gaia.partition_point(|g| g.0 < dec - limit);
        let end = gaia.partition_point(|g| g.0 <= dec + limit);
        for &(gdec, gra) in &gaia[start..end] {
            tested += 1;
            let sep = separation_rad(unit(ra, dec), unit(gra, gdec));
            assert!(
                sep >= limit,
                "paire à {:.3}\" (ra {ra}, dec {dec})",
                sep * ARCSEC_PER_RAD
            );
        }
    }
    println!(
        "ca63 paires : {tested} candidats par la grille en déclinaison, {} Hipparcos",
        hip.len()
    );
}

#[test]
fn ca63_count_matches_stars_json() {
    let r = real();
    let m = manifest();
    assert_eq!(r.catalog.len(), m.counts.total);
    assert_eq!(r.catalog.len(), m.stars_bin.stars);
    let from = |id: SourceId| r.catalog.iter().filter(|s| s.source == id).count();
    assert_eq!(from(r.gaia), m.counts.gaia);
    assert_eq!(from(r.hipparcos), m.counts.hipparcos);
    assert_eq!(m.counts.total, m.counts.gaia + m.counts.hipparcos);
    let bytes = std::fs::read(repo_dir().join("data/stars/stars.bin")).unwrap();
    assert_eq!(hex(&Sha256::digest(&bytes)), m.stars_bin.file_sha256);
    println!("ca63 nombre d'étoiles : {}", r.catalog.len());
}

#[test]
fn ca63_every_star_has_gaia_or_hipparcos_source() {
    let r = real();
    for (rank, s) in r.catalog.iter().enumerate() {
        assert_eq!(s.id, StarId(u32::try_from(rank).unwrap() + 1));
        let known = if s.source == r.gaia {
            s.gaia_dr3_id.is_some() && s.hip_id.is_none()
        } else {
            s.source == r.hipparcos && s.hip_id.is_some() && s.gaia_dr3_id.is_none()
        };
        assert!(known, "étoile {:?} : source {:?}", s.id, s.source);
        assert!(
            r.sources.get(s.source).is_some(),
            "source absente de la table"
        );
    }
    for id in [r.gaia, r.hipparcos] {
        let licence = &r.sources.get(id).unwrap().licence;
        assert!(licence.contains("CC BY-NC 3.0 IGO"), "{licence}");
    }
}

#[test]
fn ca63_gaia_records_respect_the_g_limit() {
    let r = real();
    let limit = manifest().format.g_limit;
    let mut gaia = 0_usize;
    for s in r.catalog.iter().filter(|s| s.source == r.gaia) {
        gaia += 1;
        let g = s.g_mag.unwrap_or_else(|| panic!("{:?} sans G", s.id));
        assert!(g <= limit, "{:?} : G = {g}", s.id);
    }
    assert!(gaia > 400_000);
}

// ------------------------------------------- mouvement propre (A-1)

fn barnard() -> &'static StarRecord {
    real()
        .catalog
        .iter()
        .find(|s| s.gaia_dr3_id == Some(BARNARD_GAIA_ID))
        .expect("source Gaia de l'étoile de Barnard")
}

#[test]
fn barnard_moves_623_arcsec_by_2076() {
    // `catalogue-etoiles.md` § 5 : 623″ entre 2016 et 2076 (± 1″).
    let barnard = barnard();
    let t_2076 = STAR_EPOCH_TDB_S + 60.0 * JULIAN_YEAR_S;
    let moved = separation_rad(
        barnard.direction_icrf_at(STAR_EPOCH_TDB_S),
        barnard.direction_icrf_at(t_2076),
    );
    let arcsec = moved * ARCSEC_PER_RAD;
    println!("Barnard : {arcsec:.3}\" en 60 ans");
    assert!((arcsec - 623.0).abs() <= 1.0, "{arcsec}");
    // Le vecteur de mouvement propre (rad/an) a pour norme le déplacement annuel.
    let per_year = norm(barnard.proper_motion_vector_rad_per_yr()) * ARCSEC_PER_RAD;
    assert!((per_year * 60.0 - arcsec).abs() < 0.5, "{per_year}");
}

/// Écart, en secondes d'arc, entre la propagation 3D et la propagation linéaire en (α, δ) après `years` ans.
fn linear_alpha_delta_gap_arcsec(s: &StarRecord, years: f64) -> f64 {
    let dt = years * JULIAN_YEAR_S;
    let ra = s.ra_rad + s.pm_ra_cosdec_rad_per_s / libm::cos(s.dec_rad) * dt;
    let dec = s.dec_rad + s.pm_dec_rad_per_s * dt;
    let direction = s.direction_icrf_at(STAR_EPOCH_TDB_S + dt);
    separation_rad(direction, unit(ra, dec)) * ARCSEC_PER_RAD
}

/// Amendement A-1 (`catalogue-etoiles.md` § 5 et § 9). Écart avec la propagation linéaire en α, δ : au plus 0,75″ mesuré
/// sur le catalogue (Gaia DR3 4810594479418041856, δ = -45°, 2076), seuil de test 1″ (0,009 px) ; Barnard 0,012″ à +60
/// ans, borné ici à 0,2″. L'écart est du second ordre en μΔt (rapport 4 entre 60 et 30 ans), terme `(μα* Δt)² tan δ / 2`
/// propre à la formule linéaire, pas à la formule vectorielle, exacte à v_r = 0. Pas de singularité aux pôles.
#[test]
fn space_motion_matches_linear_alpha_delta_within_1_arcsec() {
    let r = real();
    for years in [-40.0, 24.75, 60.0] {
        let gap = linear_alpha_delta_gap_arcsec(barnard(), years);
        println!("A-1 Barnard {years:+} ans : {gap:.4}\"");
        assert!(gap <= 0.2, "Barnard {years:+} ans : {gap}");
    }
    let mut worst = (0.0_f64, StarId(0), 0.0_f64);
    let mut over_0_2 = 0_usize;
    for s in r.catalog.iter() {
        for years in [-40.0_f64, 60.0] {
            let gap = linear_alpha_delta_gap_arcsec(s, years);
            if gap > worst.0 {
                worst = (gap, s.id, years);
            }
            if gap > 0.2 {
                over_0_2 += 1;
                // Second ordre : l'écart est divisé par 4 quand la durée est divisée par 2.
                let ratio = gap / linear_alpha_delta_gap_arcsec(s, years / 2.0);
                assert!((3.0..5.0).contains(&ratio), "{:?} : rapport {ratio}", s.id);
            }
        }
    }
    println!(
        "A-1 : écart maximal {:.4}\" (étoile {:?}, {:+} ans), {over_0_2} cas au-dessus de 0,2\"",
        worst.0, worst.1, worst.2
    );
    assert!(worst.0 <= 1.0, "{worst:?}");
}

#[test]
fn direction_at_epoch_is_the_catalogue_position_and_unit_length() {
    let r = real();
    for s in r.catalog.iter().take(1000) {
        let d = s.direction_icrf_at(STAR_EPOCH_TDB_S);
        let want = unit(s.ra_rad, s.dec_rad);
        for k in 0..3 {
            assert!((d[k] - want[k]).abs() < 1e-15);
        }
        let later = s.direction_icrf_at(STAR_EPOCH_TDB_S + 10.0 * JULIAN_YEAR_S);
        assert!((norm(later) - 1.0).abs() < 1e-15);
    }
}

// ------------------------------------------- constantes, couleur, taille

#[test]
fn sirius_matches_constantes() {
    // `constantes.md` (CA-62) : V = -1,44, parallaxe 379,21 mas, d = 1/ϖ = 2,637 pc.
    let r = real();
    let sirius = r
        .catalog
        .iter()
        .find(|s| s.hip_id == Some(32349))
        .expect("Sirius");
    assert_eq!(sirius.id, StarId(1), "la plus brillante du ciel");
    assert!(
        (f64::from(sirius.v_mag) + 1.44).abs() <= 0.005,
        "{}",
        sirius.v_mag
    );
    let StarDistance::Parallax { m } = sirius.distance else {
        panic!("distance estimée");
    };
    let parallax_mas = 1000.0 / (m / PARSEC_M);
    assert!(
        (parallax_mas - 379.21).abs() <= 0.005 + 1e-3,
        "{parallax_mas}"
    );
    assert!(!sirius.flags.distance_estimated);
    assert_eq!(sirius.distance.metres(), m);
}

fn star_with(color: Option<StarColor>) -> StarRecord {
    StarRecord {
        id: StarId(1),
        name: None,
        gaia_dr3_id: None,
        hip_id: Some(1),
        ra_rad: 0.0,
        dec_rad: 0.0,
        pm_ra_cosdec_rad_per_s: 0.0,
        pm_dec_rad_per_s: 0.0,
        distance: StarDistance::Parallax { m: 1.0e17 },
        v_mag: 5.0,
        g_mag: None,
        color,
        source: SourceId(4),
        flags: StarFlags::default(),
    }
}

#[test]
fn colour_temperature_from_bv_matches_pecaut_mamajek_g2v() {
    // Pecaut & Mamajek 2013 (version 2022.04.16), `catalogue-etoiles.md` § 6.1 : G2V = 5770 K à B - V = 0,650.
    let t = |c: StarColor| star_with(Some(c)).color_temperature_k().expect("T");
    let g2v = t(StarColor::BV(0.65));
    assert!((f64::from(g2v) - 5770.0).abs() < 0.5, "{g2v}");
    // Soleil : 5772 K (IAU 2015 B3), à 1 % près.
    assert!((f64::from(g2v) - 5772.0).abs() < 58.0, "{g2v}");
    // Interpolation linéaire entre deux lignes : G2V (0,650 ; 5770) et G3V (0,660 ; 5720) donnent 5745 K à 0,655.
    assert!((f64::from(t(StarColor::BV(0.655))) - 5745.0).abs() < 0.5);
    // Décroissante, et valeur de bord hors de la table (O3V -0,330 : 44 900 K ; M9V 2,17 : 2 380 K).
    assert!(t(StarColor::BV(-0.25)) > g2v && g2v > t(StarColor::BV(1.9)));
    assert_eq!(t(StarColor::BV(-0.9)), 44_900.0);
    assert_eq!(t(StarColor::BV(5.0)), 2_380.0);
    assert_eq!(star_with(None).color_temperature_k(), None);
}

#[test]
fn colour_temperature_from_bp_rp_matches_pecaut_mamajek() {
    let t = |x: f32| {
        star_with(Some(StarColor::BpRp(x)))
            .color_temperature_k()
            .expect("T")
    };
    // G2V : BP - RP = 0,823 -> 5770 K ; le Soleil à 0,82 ([CV18] de constantes.md) -> 5784 K (§ 6.1, contrôles).
    assert!((f64::from(t(0.823)) - 5770.0).abs() < 0.5, "{}", t(0.823));
    assert!((f64::from(t(0.82)) - 5784.0).abs() < 1.0, "{}", t(0.82));
    // Bords de la table BP - RP : B9V (-0,120 ; 10 700 K) et M8.5V (5,10 ; 2 420 K), sans extrapolation.
    assert_eq!(t(-0.12), 10_700.0);
    assert_eq!(t(-0.5), 10_700.0);
    assert!((f64::from(t(5.0)) - 2_482.5).abs() < 0.5, "{}", t(5.0)); // M8V -> M8.5V
    assert_eq!(t(5.1), 2_420.0);
    assert!(t(0.5) > t(1.5) && t(1.5) > t(3.0));
}

/// Taille mesurée de `StarRecord` (contrat : environ 136 o prévus, 128 o mesurés).
const RECORDED_SIZE_OF_STAR_RECORD: usize = 128;

#[test]
fn size_of_star_record_is_recorded() {
    let size = std::mem::size_of::<StarRecord>();
    println!(
        "size_of::<StarRecord>() = {size} o ; {} Mio pour 482 408 étoiles",
        (size * 482_408) >> 20
    );
    assert_eq!(size, RECORDED_SIZE_OF_STAR_RECORD);
}

#[test]
fn the_catalogue_is_sorted_by_v_and_codes_match_python() {
    assert_eq!((CATALOGUE_GAIA, CATALOGUE_HIPPARCOS), (1, 2));
    let r = real();
    let mut previous = f32::NEG_INFINITY;
    for s in r.catalog.iter() {
        assert!(s.v_mag >= previous);
        previous = s.v_mag;
    }
}

#[test]
fn the_default_catalogue_is_empty() {
    let empty = StarCatalog::default();
    assert!(empty.is_empty() && empty.iter().next().is_none());
    assert_eq!(empty.len(), 0);
    assert!(empty.get(StarId(1)).is_none());
}

/// Mesure ENF-03 (`cargo nextest run -p pandora-data --release --run-ignored only real_catalogue_load_time`) : lecture,
/// deux SHA-256, validation et décodage du vrai catalogue, médiane de 7 chargements.
#[test]
#[ignore = "mesure de temps, à lancer en release"]
fn real_catalogue_load_time() {
    let root = locate_root(Some(&repo_dir()), Path::new("nowhere")).expect("racine");
    let (sources, _) = load_sources(&root).expect("sources");
    let mut ms: Vec<f64> = (0..7)
        .map(|_| {
            let t = std::time::Instant::now();
            let catalog = pandora_data::stars::load(&root, &sources).expect("catalogue");
            assert_eq!(catalog.len(), 482_408);
            t.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    ms.sort_by(f64::total_cmp);
    println!(
        "chargement de stars.bin : médiane {:.1} ms, min {:.1} ms, max {:.1} ms",
        ms[3], ms[0], ms[6]
    );
}
