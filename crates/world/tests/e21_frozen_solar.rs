//! CA-212 (spec 006, lot A0 ; ENF-29 (4), ENF-08) : système solaire non modifié, depuis T0, positions et vitesses de tous les
//! corps d'E2.1 égales au bit près à des valeurs figées, à 1 et 6 fils. Rejoué à chaque lot d'E2.2a.
//!
//! `tests/fixtures/e21/e21-solar-10y.txt` est FIGÉ : une ligne par groupe de corps (catégorie) et par date (`T0 + n` années
//! juliennes, n de 0 à 10), avec l'effectif et le SHA-256 des (identifiant, position, vitesse) en bits. Un échec nomme le
//! groupe et la date. Produit au commit 19909be (code identique à E2.1, `410166e`) par `generate_the_e21_solar_reference`,
//! qui n'écrit rien sans `PANDORA_E21_OUT` et n'écrase jamais un fichier.
//!
//! Scène : le monde du produit (26 corps massifs, sous-systèmes) et le jeu COMPLET de 10 000 masses-tests
//! (`data/testmasses/full/`, hors git, exigé : jamais de repli). Les bits sont propres à la cible de compilation
//! (ADR-0005) : valeurs produites sous Windows x86-64.

mod e12_1d_common;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use e12_1d_common::{T0_TDB_S, product_world};
use pandora_sim::constants::JULIAN_YEAR_S;
use pandora_sim::to_hex;
use pandora_world::World;
use sha2::{Digest, Sha256};

const REFERENCE: &str = "e21-solar-10y.txt";
const YEARS: u32 = 10;

fn reference_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/e21")
        .join(REFERENCE)
}

/// Une ligne `année groupe effectif hachage` par groupe, groupes dans l'ordre alphabétique.
fn lines_at(world: &World, year: u32) -> String {
    let t = world.time_tdb_s();
    let mut groups: BTreeMap<String, (usize, Sha256)> = BTreeMap::new();
    for o in world.objects().iter() {
        let state = world
            .local_state_of(o.id, t)
            .unwrap_or_else(|| panic!("état de {}", o.name));
        let (count, h) = groups.entry(o.category.0.to_string()).or_default();
        *count += 1;
        h.update(o.id.0.to_le_bytes());
        for v in state.position_m.iter().chain(&state.velocity_m_per_s) {
            h.update(v.to_bits().to_le_bytes());
        }
    }
    let mut out = String::new();
    for (group, (count, h)) in groups {
        writeln!(
            out,
            "{year} {group} {count} {}",
            to_hex(h.finalize().into())
        )
        .expect("texte");
    }
    out
}

/// Joue `years` années et rend les lignes de chaque date ; `check` voit chaque date dès qu'elle est atteinte.
fn run(threads: usize, years: u32, check: &mut dyn FnMut(u32, &str)) -> String {
    let mut world = product_world(true, true, threads);
    let mut all = String::new();
    for year in 0..=years {
        if year > 0 {
            world
                .advance_to(T0_TDB_S + f64::from(year) * JULIAN_YEAR_S)
                .expect("avance");
        }
        let lines = lines_at(&world, year);
        check(year, &lines);
        all.push_str(&lines);
    }
    all
}

/// Lignes figées d'une date.
fn frozen_at(reference: &str, year: u32) -> Vec<&str> {
    let prefix = format!("{year} ");
    reference
        .lines()
        .filter(|l| l.starts_with(&prefix))
        .collect()
}

fn assert_frozen(threads: usize, years: u32) {
    let reference = std::fs::read_to_string(reference_path()).expect("référence figée");
    assert_eq!(
        reference.lines().count(),
        (YEARS as usize + 1) * frozen_at(&reference, 0).len(),
        "référence complète"
    );
    let mut groups = 0;
    run(threads, years, &mut |year, lines| {
        let expected = frozen_at(&reference, year);
        let measured: Vec<&str> = lines.lines().collect();
        let differing: Vec<String> = expected
            .iter()
            .filter(|l| !measured.contains(l))
            .map(|l| {
                let group = l.split(' ').nth(1).unwrap_or("?");
                format!("groupe {group}")
            })
            .collect();
        assert!(
            differing.is_empty() && measured.len() == expected.len(),
            "CA-212, {threads} fils : écart à T0 + {year} an(s) : {differing:?}\nfigé :\n{}\nmesuré :\n{lines}",
            expected.join("\n")
        );
        groups = measured.len();
    });
    println!(
        "CA-212 : {threads} fils, T0 à T0 + {years} an(s), {groups} groupes par date : bits égaux à E2.1"
    );
}

#[test]
fn ten_years_of_the_solar_system_keep_the_e21_bits_with_1_thread() {
    assert_frozen(1, YEARS);
}

#[test]
fn ten_years_of_the_solar_system_keep_the_e21_bits_with_6_threads() {
    assert_frozen(6, YEARS);
}

/// Recette de la référence. Sans `PANDORA_E21_OUT`, ne fait rien.
#[test]
fn generate_the_e21_solar_reference() {
    let Some(out) = std::env::var_os("PANDORA_E21_OUT").map(PathBuf::from) else {
        return;
    };
    std::fs::create_dir_all(&out).expect("dossier de sortie");
    let path = out.join(REFERENCE);
    assert!(!path.exists(), "{REFERENCE} existe : jamais réécrit");
    let one = run(1, YEARS, &mut |_, _| {});
    let six = run(6, YEARS, &mut |_, _| {});
    assert_eq!(one, six, "1 et 6 fils");
    std::fs::write(&path, &one).expect("écriture");
    print!("{one}");
}
