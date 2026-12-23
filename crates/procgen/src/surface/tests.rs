//! Bit-identité, version gelée, coutures, pôles.

use super::*;

fn params(class: SurfaceClass, seed: u64, temperature_k: f64) -> SurfaceParams {
    let (ice_fraction, gas_fraction) = match class {
        SurfaceClass::Rock => (0.02, 0.0),
        SurfaceClass::Ice => (0.5, 0.0),
        SurfaceClass::Gas => (0.2, 0.7),
    };
    SurfaceParams {
        version: 1,
        seed,
        class,
        ice_fraction,
        gas_fraction,
        temperature_k,
    }
}

const CLASSES: [SurfaceClass; 3] = [SurfaceClass::Rock, SurfaceClass::Ice, SurfaceClass::Gas];

#[test]
fn the_same_inputs_give_the_same_bytes_for_one_and_six_threads() {
    for class in CLASSES {
        for temperature in [40.0, 130.0, 260.0] {
            let p = params(class, 7, temperature);
            let one = generate_surface(&p, 64, 1).expect("surface");
            let six = generate_surface(&p, 64, 6).expect("surface");
            assert_eq!(one, six, "{class:?} {temperature}");
            assert_eq!(one, generate_surface(&p, 64, 6).expect("surface"));
        }
    }
}

#[test]
fn another_seed_another_class_or_another_temperature_change_the_surface() {
    for class in CLASSES {
        let base = generate_surface(&params(class, 1, 100.0), 32, 2).expect("surface");
        let seed = generate_surface(&params(class, 2, 100.0), 32, 2).expect("surface");
        let hot = generate_surface(&params(class, 1, 1200.0), 32, 2).expect("surface");
        assert_ne!(base.albedo, seed.albedo, "{class:?} graine");
        assert_ne!(base.albedo, hot.albedo, "{class:?} température");
    }
}

#[test]
fn unknown_versions_sizes_and_inputs_are_refused() {
    let good = params(SurfaceClass::Rock, 1, 200.0);
    let version = SurfaceParams { version: 2, ..good };
    assert_eq!(
        generate_surface(&version, 32, 1),
        Err(SurfaceError::UnknownVersion(2))
    );
    for size in [0, 8, 33, 8192] {
        assert_eq!(
            generate_surface(&good, size, 1),
            Err(SurfaceError::FaceSize(size))
        );
    }
    let hot = SurfaceParams {
        temperature_k: f64::NAN,
        ..good
    };
    assert_eq!(generate_surface(&hot, 32, 1), Err(SurfaceError::Input));
    assert!(is_supported(SURFACE_GENERATOR_ID, 1));
    assert!(!is_supported(SURFACE_GENERATOR_ID, 2));
    assert!(!is_supported("other", 1));
}

#[test]
fn maps_have_a_full_mip_chain_and_a_gas_planet_has_no_relief() {
    for class in CLASSES {
        let maps = generate_surface(&params(class, 3, 100.0), 32, 2).expect("surface");
        let levels: Vec<usize> = (0..6).map(|l| 6 * 4 * (32 >> l) * (32 >> l)).collect();
        assert_eq!(maps.albedo.iter().map(Vec::len).collect::<Vec<_>>(), levels);
        if class == SurfaceClass::Gas {
            assert!(maps.relief.is_empty());
        } else {
            assert_eq!(maps.relief.iter().map(Vec::len).collect::<Vec<_>>(), levels);
        }
    }
}

/// Texel de base `(x, y)` de la face `face`, luminance linéaire.
fn luma(maps: &SurfaceMaps, face: usize, x: usize, y: usize) -> f64 {
    let n = maps.face_size as usize;
    let at = (face * n * n + y * n + x) * 4;
    (0..3)
        .map(|c| LUMA[c] * decode(maps.albedo[0][at + c]))
        .sum()
}

/// Indice `(face, x, y)` du texel vu dans la direction `dir`.
fn texel_of(dir: [f64; 3], n: usize) -> (usize, usize, usize) {
    let mag = dir.map(f64::abs);
    let axis = if mag[0] >= mag[1] && mag[0] >= mag[2] {
        0
    } else if mag[1] >= mag[2] {
        1
    } else {
        2
    };
    let face = 2 * axis + usize::from(dir[axis] < 0.0);
    let d = dir.map(|c| c / mag[axis]);
    let (a, b) = match face {
        0 => (-d[2], -d[1]),
        1 => (d[2], -d[1]),
        2 => (d[0], d[2]),
        3 => (d[0], -d[2]),
        4 => (d[0], -d[1]),
        _ => (-d[0], -d[1]),
    };
    let index = |v: f64| (((v + 1.0) * 0.5 * n as f64) as usize).min(n - 1);
    (face, index(a), index(b))
}

#[test]
fn face_edges_show_no_more_jump_than_the_inside_of_a_face() {
    const N: usize = 128;
    for class in CLASSES {
        for seed in [1_u64, 9, 27] {
            let maps = generate_surface(&params(class, seed, 110.0), N as u32, 4).expect("surface");
            // Comparaison dans la MÊME direction : le saut par-dessus une arête contre le saut du même bord vers
            // l'intérieur (des bandes ne varient que d'une direction à l'autre).
            let (mut inside, mut across) = (0.0, 0.0);
            for face in 0..FACE_COUNT {
                // Voisin au-delà de chaque bord : la direction d'un texel plus loin sur le plan de la face.
                for i in 0..N {
                    let c = (2.0 * i as f64 + 1.0) / N as f64 - 1.0;
                    let edge = 1.0 - 1.0 / N as f64;
                    let back = 1.0 - 3.0 / N as f64;
                    let out = 1.0 + 1.0 / N as f64;
                    for (on, within, beyond) in [
                        ([edge, c], [back, c], [out, c]),
                        ([-edge, c], [-back, c], [-out, c]),
                        ([c, edge], [c, back], [c, out]),
                        ([c, -edge], [c, -back], [c, -out]),
                    ] {
                        let at = |p: [f64; 2]| {
                            let t = texel_of(face_direction(face, p[0], p[1]), N);
                            (t.0, luma(&maps, t.0, t.1, t.2))
                        };
                        let (here, inward, there) = (at(on), at(within), at(beyond));
                        assert_eq!((here.0, inward.0), (face, face));
                        assert_ne!(there.0, face);
                        across += (here.1 - there.1).abs();
                        inside += (here.1 - inward.1).abs();
                    }
                }
            }
            let ratio = across / inside;
            println!(
                "coutures {class:?} graine {seed} : saut au bord / saut intérieur = {ratio:.3}"
            );
            assert!(ratio < 1.35, "{class:?} {seed} : {ratio}");
        }
    }
}

/// Aucun pôle pincé : au pôle (centre de la face +Y), le pas d'un texel à l'autre reste du même ordre qu'à l'équateur
/// (centre de la face +X), dans les deux directions.
#[test]
fn the_pole_is_not_pinched() {
    const N: usize = 256;
    for class in [SurfaceClass::Rock, SurfaceClass::Ice] {
        for seed in [1_u64, 2, 3, 4] {
            // Sans glace : une calotte de givre couvrirait le pôle d'une planète rocheuse.
            let mut p = params(class, seed, 110.0);
            if class == SurfaceClass::Rock {
                p.ice_fraction = 0.0;
            }
            let maps = generate_surface(&p, N as u32, 4).expect("surface");
            let anisotropy = |face: usize| {
                let (mut h, mut v) = (0.0, 0.0);
                for y in N / 2 - 24..N / 2 + 24 {
                    for x in N / 2 - 24..N / 2 + 24 {
                        h += (luma(&maps, face, x, y) - luma(&maps, face, x + 1, y)).abs();
                        v += (luma(&maps, face, x, y) - luma(&maps, face, x, y + 1)).abs();
                    }
                }
                h / v
            };
            let (pole, equator) = (anisotropy(2), anisotropy(0));
            println!(
                "pôle {class:?} graine {seed} : anisotropie pôle {pole:.2}, équateur {equator:.2}"
            );
            assert!((0.6..1.7).contains(&pole), "{class:?} {seed} : {pole}");
        }
    }
}

/// Une version livrée ne change plus (ADR-0032 point 5) : empreinte SHA-256 des cartes de la version 1. Si ce test
/// échoue, l'aspect d'astres enregistrés changerait : créer une version 2, ne pas mettre à jour la valeur.
#[test]
fn version_1_is_pinned_by_its_reference_hashes() {
    use sha2::{Digest, Sha256};
    let hashes: Vec<String> = [
        (SurfaceClass::Rock, 200.0),
        (SurfaceClass::Ice, 40.0),
        (SurfaceClass::Ice, 120.0),
        (SurfaceClass::Ice, 220.0),
        (SurfaceClass::Gas, 100.0),
    ]
    .into_iter()
    .map(|(class, temperature)| {
        let maps = generate_surface(&params(class, 1, temperature), 64, 3).expect("surface");
        let mut hasher = Sha256::new();
        for level in maps.albedo.iter().chain(&maps.relief) {
            hasher.update(level);
        }
        hasher.update(maps.reflectance_scale.to_le_bytes());
        hasher.update(maps.reflectance_peak.to_le_bytes());
        hasher
            .finalize()
            .iter()
            .take(8)
            .map(|b| format!("{b:02x}"))
            .collect()
    })
    .collect();
    assert_eq!(hashes, REFERENCE_V1, "la version 1 a changé");
}

const REFERENCE_V1: [&str; 5] = [
    "085b2b267cea81f2",
    "8992b509522afcdb",
    "8d022c48d73f9881",
    "b74c205d0bf5f340",
    "118c6d7e102d5eca",
];
