//! ADR-0019, risque « dérive du format entre Python et Rust » : le fichier de référence
//! `tests/fixtures/testmasses-reference.bin` est celui qu'écrit `tools/data/make_tm_reference.py` (le test Python
//! `test_tmformat.py` le vérifie) ; ici le lecteur Rust relit les mêmes octets et doit trouver les mêmes valeurs, au bit
//! près (motifs binaires `0x…` de `testmasses-reference.expected.json`, sans passer par une analyse décimale).

use std::path::Path;

use pandora_data::DataError;
use pandora_data::testmasses::binary::{HEADER_SIZE, decode_year_file};
use serde::Deserialize;
use sha2::{Digest, Sha256};

#[derive(Deserialize)]
struct Expected {
    year: i32,
    recipe_version: u32,
    file_sha256: String,
    payload_sha256: String,
    total_bytes: usize,
    objects: Vec<ExpectedObject>,
}

#[derive(Deserialize)]
struct ExpectedObject {
    id: u64,
    source: u32,
    states: Vec<Vec<String>>,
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

#[test]
fn the_rust_reader_finds_the_values_the_python_writer_put_in_the_reference_file() {
    let bytes = fixture("testmasses-reference.bin");
    let expected: Expected =
        serde_json::from_slice(&fixture("testmasses-reference.expected.json")).expect("JSON");
    assert_eq!(bytes.len(), expected.total_bytes);
    assert_eq!(hex(&Sha256::digest(&bytes)), expected.file_sha256);
    let file = decode_year_file("testmasses-reference.bin", &bytes).expect("fichier de référence");
    assert_eq!(
        (file.year, file.recipe_version),
        (expected.year, expected.recipe_version)
    );
    assert_eq!(hex(&file.payload_sha256), expected.payload_sha256);
    assert_eq!(
        hex(&Sha256::digest(&bytes[HEADER_SIZE..])),
        expected.payload_sha256
    );
    assert_eq!(file.objects.len(), expected.objects.len());
    let mut compared = 0;
    for (got, want) in file.objects.iter().zip(&expected.objects) {
        assert_eq!((got.id, got.source), (want.id, want.source));
        assert_eq!(got.epochs.len(), want.states.len());
        for (e, w) in got.epochs.iter().zip(&want.states) {
            let values = [
                e.t_tdb_s,
                e.state.position_m[0],
                e.state.position_m[1],
                e.state.position_m[2],
                e.state.velocity_m_per_s[0],
                e.state.velocity_m_per_s[1],
                e.state.velocity_m_per_s[2],
            ];
            for (v, text) in values.iter().zip(w) {
                assert_eq!(v.to_bits(), bits(text), "{text}");
                compared += 1;
            }
        }
    }
    assert_eq!(compared, 4 * 7);
}

#[test]
fn the_reference_file_keeps_its_pitfall_values() {
    // Le zéro négatif, le plus petit dénormalisé et le plus grand fini passent le lecteur sans altération.
    let file = decode_year_file("r", &fixture("testmasses-reference.bin")).unwrap();
    let first = &file.objects[0].epochs[0];
    assert_eq!(first.state.position_m[1].to_bits(), (-0.0f64).to_bits());
    assert_eq!(first.state.position_m[2], 5e-324);
    assert_eq!(first.state.velocity_m_per_s[1], -f64::MAX);
}

#[test]
fn the_reference_file_is_refused_once_a_single_bit_is_flipped() {
    let good = fixture("testmasses-reference.bin");
    for offset in [0, 9, 13, 21, 25, 40, 70, HEADER_SIZE + 3, good.len() - 1] {
        let mut bad = good.clone();
        bad[offset] ^= 0x01;
        assert!(
            matches!(decode_year_file("r", &bad), Err(DataError::Schema { .. })),
            "octet {offset}"
        );
    }
}
