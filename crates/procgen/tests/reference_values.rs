//! Valeurs de référence du générateur (spec 002 § 2.3) et tests CA-52 (reprise de CA-16 de la spec 002 : 10⁴ objets,
//! 3 ordres de visite, hachage identique, version + 1 différente).
//!
//! Les valeurs figées viennent de `tests/reference/ref_procgen.py` (implémentation Python indépendante,
//! stdlib seule, aucun code partagé avec le Rust). Elles sont les valeurs de la branche `feat/proto-departage` (octets inchangés).

use pandora_procgen::generator::{generate_table, mix};
use pandora_procgen::{GalaxyObject, VisitOrder, generate, params_hash};

fn hex(bytes: [u8; 32]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn assert_object(
    got: GalaxyObject,
    cell: [i64; 3],
    offset_bits: [u64; 3],
    lum_bits: u64,
    col_bits: u64,
) {
    assert_eq!(got.cell, cell);
    assert_eq!(got.offset_m.map(f64::to_bits), offset_bits);
    assert_eq!(got.luminosity_rel.to_bits(), lum_bits);
    assert_eq!(got.color_u.to_bits(), col_bits);
}

#[test]
fn mix_matches_reference() {
    assert_eq!(mix(0), 0);
    // Première sortie publiée de SplitMix64 de graine 0 (état = 0x9E3779B97F4A7C15).
    assert_eq!(mix(0x9E37_79B9_7F4A_7C15), 0xe220_a839_7b1d_cdaf);
    assert_eq!(mix(42), 0xa759_ea27_d472_7622);
    assert_eq!(mix(u64::MAX), 0xb4d0_55fc_f2cb_bd7b);
}

#[test]
fn generate_matches_reference_objects() {
    assert_object(
        generate(0, 0, 0, 0),
        [349_316_387, -62_399_474, -22_396_711],
        [0x4260084ac0000000, 0x424fbf7c70000000, 0x4250f404cc000000],
        0x3fef1177150e4990,
        0x3fbb39896a51a870,
    );
    assert_object(
        generate(42, 3, 7, 0),
        [-415_643_106, 326_215_740, 14_537_417],
        [0x426dbeef00000000, 0x422986ea00000000, 0x4244ee4b18000000],
        0x3fc90f9f4aee1d70,
        0x3fe666a704b48154,
    );
    assert_object(
        generate(42, 3, 7, 1),
        [31_231_600, 321_004_251, 12_977_762],
        [0x426b440cee000000, 0x42636b5a80000000, 0x4264dfedbb000000],
        0x3fc386143c0e40d0,
        0x3fe90bc6716169c3,
    );
    assert_object(
        generate(u64::MAX, 999, 999, 4_000_000_000),
        [-337_852_655, 204_997_422, 3_114_898],
        [0x426ba18560000000, 0x4234023d80000000, 0x42426f4037000000],
        0x3fe23ec4b80a072f,
        0x3fe144a84748378d,
    );
}

#[test]
fn offsets_are_normalised() {
    for index in 0..200 {
        let o = generate(7, 2, index, 0);
        for off in o.offset_m {
            assert!((0.0..1_099_511_627_776.0).contains(&off), "{off}");
        }
        assert!((0.0..1.0).contains(&o.luminosity_rel));
        assert!((0.0..1.0).contains(&o.color_u));
    }
}

#[test]
fn params_hash_matches_reference() {
    let h = |seed, regions, per, version| {
        hex(params_hash(&generate_table(
            seed,
            regions,
            per,
            version,
            VisitOrder::Forward,
        )))
    };
    assert_eq!(
        h(42, 3, 4, 0),
        "ee2b8609570491b5b68a8e2821c408109e05478ea21b19afa5b7e4f2baf30f68"
    );
    assert_eq!(
        h(42, 3, 4, 1),
        "46ff7a1baa91a6819a7ef54f51e41341f6eb8392c903b4dbf72c618f6abec655"
    );
    assert_eq!(
        h(7, 1, 1, 0),
        "7901a610ed615b5f1a3cf21a7d30213ed3b9bb26bd9b69b205c2de2bf472827e"
    );
    assert_eq!(
        h(42, 10, 1000, 0),
        "36d696bd49ad979ab4d97b2c0abd91c2f70306e3dcfc4f8ca5a075ae16780542"
    );
    assert_eq!(
        h(42, 10, 1000, 1),
        "85c7d43e749d197c3f1b24feb68bcbe95e60525537758d1f8f80b9ac3935fa27"
    );
}

#[test]
fn shuffle_permutation_matches_reference() {
    assert_eq!(
        VisitOrder::Shuffle(42).indices(10),
        [0, 9, 5, 8, 6, 4, 7, 2, 1, 3]
    );
    assert_eq!(
        VisitOrder::Shuffle(0).indices(10),
        [6, 3, 2, 9, 8, 1, 4, 7, 0, 5]
    );
    assert_eq!(VisitOrder::Forward.indices(4), [0, 1, 2, 3]);
    assert_eq!(VisitOrder::Reverse.indices(4), [3, 2, 1, 0]);
    assert!(VisitOrder::Shuffle(1).indices(0).is_empty());
}

#[test]
fn ca52_hash_is_independent_of_visit_order() {
    let hash = |order| hex(params_hash(&generate_table(42, 10, 1000, 0, order)));
    let forward = hash(VisitOrder::Forward);
    assert_eq!(forward, hash(VisitOrder::Reverse));
    assert_eq!(forward, hash(VisitOrder::Shuffle(42)));
    assert_eq!(forward, hash(VisitOrder::Shuffle(43)));
    // Deux lancements identiques.
    assert_eq!(forward, hash(VisitOrder::Forward));
}

#[test]
fn ca52_version_change_changes_hash() {
    let hash = |version| {
        hex(params_hash(&generate_table(
            42,
            10,
            1000,
            version,
            VisitOrder::Forward,
        )))
    };
    assert_ne!(hash(0), hash(1));
}

#[test]
fn table_is_in_canonical_order_whatever_the_visit_order() {
    let a = generate_table(5, 3, 5, 2, VisitOrder::Forward);
    let b = generate_table(5, 3, 5, 2, VisitOrder::Shuffle(9));
    assert_eq!(a, b);
    assert_eq!(a[7], generate(5, 1, 2, 2));
}

#[test]
fn generator_version_is_pinned_by_its_reference_hash() {
    // Hachage de référence (ref_procgen.py, version 1) : la version courante du générateur produit ces octets.
    assert_eq!(
        hex(params_hash(&generate_table(
            42,
            10,
            1000,
            pandora_procgen::GENERATOR_VERSION,
            VisitOrder::Forward,
        ))),
        "85c7d43e749d197c3f1b24feb68bcbe95e60525537758d1f8f80b9ac3935fa27"
    );
}

#[test]
#[should_panic(expected = "capacité")]
fn a_table_larger_than_the_address_space_is_refused_loudly() {
    let _ = generate_table(0, u64::MAX, 2, 0, VisitOrder::Forward);
}
