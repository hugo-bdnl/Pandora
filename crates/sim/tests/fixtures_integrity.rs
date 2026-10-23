//! Les fixtures de référence sont les octets du prototype (`proto/shared/MANIFEST.json`, branche
//! `feat/proto-departage`) : leur SHA-256 est figé ici, pour qu'aucune « normalisation » (fins de ligne) ni
//! régénération depuis le simulateur ne passe inaperçue (skill physics-validation : références jamais régénérées).

mod common;

use sha2::{Digest, Sha256};

/// (chemin sous `tests/fixtures/`, SHA-256 du manifeste du prototype).
const FIXTURES: [(&str, &str); 6] = [
    (
        "horizons/t0-2026-01-01.json",
        "1b844b0e59dd721913f9ab3006fe1b3c7967138b596cd5b88a0aec437a71b4f6",
    ),
    (
        "horizons/t0-plus-365.25d.json",
        "b49c1e6b3b22f17c1e5ccf22a8310d7fc9d04f9955f9aa6504d6baaaeff20c98",
    ),
    (
        "scenes/r1-massive.json",
        "0304688a466df75a00ce5cd63d8a099843677df5ca645a903f011e50e82999c0",
    ),
    (
        "scenes/bench-massive.json",
        "6bb33f2207a28c05db4146ecc18b3ccec9d28dcb50f8a46d9d6175fb5493d577",
    ),
    (
        "reference-ts/r1-100y.json",
        "2e1686cba8307c5cbf4d5f6d90ae78588021a64ade1b8e5ac579c61a9e8e9d97",
    ),
    (
        "reference-ts/bench-10y.json",
        "4455dd8344c3ad65e1647c6d16c1ec841d310c604f28b66e204737d2bc1d9545",
    ),
];

#[test]
fn fixtures_are_byte_identical_to_the_prototype_manifest() {
    for (rel, expected) in FIXTURES {
        let bytes = std::fs::read(common::fixture(rel)).expect("fixture lisible");
        let digest: String = Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(digest, expected, "{rel} : octets modifiés");
    }
}

#[test]
fn horizons_fixtures_carry_their_query_parameters_in_the_header() {
    for rel in [
        "horizons/t0-2026-01-01.json",
        "horizons/t0-plus-365.25d.json",
    ] {
        let f = common::json(rel);
        let header = f.get("header");
        assert!(
            header.has("apiUrl") && header.has("queryParameters"),
            "{rel}"
        );
        assert_eq!(header.get("queryParameters").get("CENTER").str(), "500@0");
        assert_eq!(
            header.get("queryParameters").get("REF_SYSTEM").str(),
            "ICRF"
        );
    }
}
