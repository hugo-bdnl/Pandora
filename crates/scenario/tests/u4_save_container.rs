//! Lot U4i (ADR-0027 points 1, 2, 7 ; plan U4 A-41) : conteneur de partie.
//!
//! | Test | Critère |
//! |---|---|
//! | i1 `size_bounds_are_exact` | `MAX_SAVE_BYTES` accepté, `+ 1` refusé (`save-too-large`), par `read_save`, `parse_save` et `to_bytes` ; en-tête de 16 x 10^6 accepté, + 1 refusé |
//! | i2 `sections_must_match_the_header` | longueur, ordre, octet de reste, SHA-256 faux, codec inconnu : `save-section` avec le bon `what` |
//! | i3 `unknown_fields_signature_and_versions_are_refused` | champ inconnu, signature fausse, version 1 (avant les lunes), version 3, version 0 |
//! | i4 `writing_is_atomic_and_refuses_non_finite` | cible intacte quand l'écriture échoue ; nombre non fini refusé |
//! | i5 `every_prefix_of_a_valid_file_is_refused_without_panic` | tous les préfixes d'un petit fichier valide |
//! | i6 `a_file_round_trips_and_resaves_byte_for_byte` | lire puis réécrire : mêmes octets ; `f64` limites exacts |
//! | i7 `inconsistent_headers_are_refused_on_read_and_on_write` | contrôles de cohérence d'ADR-0027 point 7 |
//!
//! La disposition du conteneur est réécrite ici (`raw_bytes`), indépendamment du code testé. i4 : sous Windows, le
//! drapeau « lecture seule » d'un dossier n'empêche pas d'y créer un fichier ; l'échec est provoqué par une cible qui
//! est un dossier et par un dossier parent absent.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use pandora_coords::UniversePos;
use pandora_coords::glam::DVec3;
use pandora_events::{EventEnvelope, EventKind, EventOrigin};
use pandora_model::{
    CategoryId, EventId, Fidelity, FileDigest, Object, ObjectId, Original, PropertyKey, Provenance,
    Quantity, Region, RegionId, SourceId, Unit,
};
use pandora_scenario::save::{
    MAX_SAVE_BYTES, MAX_SAVE_HEADER_BYTES, SAVE_FORMAT_ID, SAVE_VERSION, SaveCreation, SaveError,
    SaveEventKey, SaveEventStatus, SaveFile, SaveHeader, SaveOrigin, SaveSection, SaveStatus,
    check_known_codecs, parse_save, read_save, to_bytes, write_save,
};
use pandora_scenario::{Settings, TestMassSetName};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const SIM_BASE: u64 = 1 << 63;

fn region(id: u32, primary: Option<u64>) -> Region {
    Region {
        id: RegionId(id),
        name: format!("region-{id}"),
        origin: UniversePos {
            cell: [0; 3],
            offset_m: DVec3::ZERO,
        },
        fidelity: Fidelity::NBody,
        primary: primary.map(ObjectId),
    }
}

fn quantity(value: f64, provenance: Provenance) -> Quantity {
    Quantity {
        value_si: value,
        unit: Unit::M3PerS2,
        provenance,
    }
}

fn real() -> Provenance {
    Provenance::Real {
        source: SourceId(1),
    }
}

fn object(id: u64, region: u32, provenance: Provenance, gm: Quantity) -> Object {
    Object {
        id: ObjectId(id),
        category: CategoryId::new("star"),
        name: format!("objet-{id}"),
        horizons_id: None,
        region: RegionId(region),
        provenance: provenance.clone(),
        state_provenance: provenance,
        properties: [(PropertyKey::new("gm"), gm)].into_iter().collect(),
    }
}

fn event(id: u64, seq: u64, epoch: f64, origin: EventOrigin) -> EventEnvelope {
    EventEnvelope {
        id: EventId(id),
        seq,
        epoch_tdb_s: epoch,
        kind: EventKind("spawn-dummy".into()),
        schema_version: 1,
        origin,
        payload: json!({ "n": id, "x": 0.1 }),
    }
}

/// Deux régions, trois objets (un créé et un modifié), un événement de l'utilisateur et un de simulation, deux statuts.
fn sample_header(sections: &[Vec<u8>]) -> SaveHeader {
    let created = Provenance::Created { event: EventId(0) };
    let modified = Provenance::Modified {
        event: EventId(0),
        original: Arc::new(Original::Quantity(quantity(1.0e20, real()))),
        rule: None,
    };
    SaveHeader {
        format: SAVE_FORMAT_ID.to_owned(),
        version: SAVE_VERSION,
        app_version: "0.0.0".into(),
        build_id: String::new(),
        present_tdb_s: 100.0,
        origin: SaveOrigin {
            t0_tdb_s: 0.0,
            regions: vec![region(0, Some(0))],
        },
        data_digests: vec![FileDigest {
            path: "data/a.json".into(),
            sha256: [7; 32],
        }],
        test_mass_set: Some(TestMassSetName::Sample),
        settings: Settings {
            solar_1pn: true,
            warp_s_per_s: 86_400.0,
            paused: false,
        },
        view: None,
        grid_epoch_tdb_s: 0.0,
        applied: Some(SaveEventKey {
            epoch_tdb_s: 20.0,
            seq: SIM_BASE,
        }),
        next_event_id: 2,
        next_seq: 1,
        next_runtime_object_id: 1001,
        next_simulation_seq: 1,
        next_region_id: None,
        regions: vec![region(0, Some(0)), region(1, None)],
        locals: vec![vec![ObjectId(0), ObjectId(1000)], vec![ObjectId(5)]],
        store: vec![
            object(0, 0, real(), quantity(1.0e20, real())),
            object(5, 1, real(), quantity(3.0, real())),
            object(1000, 0, created, quantity(2.0, modified)),
        ],
        events: vec![
            event(0, 0, 10.0, EventOrigin::User),
            event(1, SIM_BASE, 20.0, EventOrigin::Simulation),
        ],
        statuses: vec![
            SaveEventStatus {
                event: EventId(0),
                status: SaveStatus::Applied,
            },
            SaveEventStatus {
                event: EventId(1),
                status: SaveStatus::Skipped {
                    key: "world-event-x".into(),
                    args: vec![("event".into(), "1".into())],
                },
            },
        ],
        creations: vec![SaveCreation {
            object: ObjectId(1000),
            event: EventId(0),
        }],
        sections: sections
            .iter()
            .zip([0, 1])
            .map(|(bytes, r)| SaveSection::describe(RegionId(r), "nbody", 1, bytes))
            .collect(),
    }
}

fn sample_sections() -> Vec<Vec<u8>> {
    vec![(0..=255).collect(), vec![0xAB; 97]]
}

fn sample() -> SaveFile {
    let sections = sample_sections();
    SaveFile {
        header: sample_header(&sections),
        sections,
    }
}

/// Disposition du conteneur écrite à part : signature, version, longueur, JSON, sections. Aucun contrôle.
fn raw_bytes(header: &Value, container_version: u32, sections: &[Vec<u8>]) -> Vec<u8> {
    let json = serde_json::to_vec(header).expect("json");
    let mut out = b"PNDRSAVE".to_vec();
    out.extend_from_slice(&container_version.to_le_bytes());
    out.extend_from_slice(&(json.len() as u32).to_le_bytes());
    out.extend_from_slice(&json);
    for s in sections {
        out.extend_from_slice(s);
    }
    out
}

fn header_json(file: &SaveFile) -> Value {
    serde_json::to_value(&file.header).expect("valeur")
}

/// Un fichier dont l'en-tête est modifié par `edit` (sur la valeur JSON), sections inchangées.
fn mutated(edit: impl FnOnce(&mut Value)) -> Vec<u8> {
    let file = sample();
    let mut header = header_json(&file);
    edit(&mut header);
    raw_bytes(&header, SAVE_VERSION, &file.sections)
}

fn key_of(r: Result<SaveFile, SaveError>) -> String {
    match r {
        Ok(_) => "ok".into(),
        Err(SaveError::Section { what }) => format!("save-section/{what}"),
        Err(e) => e.message_key().to_owned(),
    }
}

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "pandora-u4i-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&dir).expect("dossier");
        Self(dir)
    }
    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
    fn files(&self) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(&self.0)
            .expect("lecture")
            .map(|e| {
                e.expect("entrée")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        v.sort();
        v
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

// ---------------------------------------------------------------------------------------------------------

#[test]
fn a_valid_file_parses_to_what_was_written() {
    let file = sample();
    let bytes = to_bytes(&file).expect("écriture");
    assert_eq!(&bytes[..8], b"PNDRSAVE");
    assert_eq!(bytes[8..12], SAVE_VERSION.to_le_bytes());
    assert_eq!(parse_save(&bytes).expect("lecture"), file);
}

#[test]
fn size_bounds_are_exact() {
    // Un fichier valide de taille exactement MAX_SAVE_BYTES : la section est ajustée jusqu'à l'égalité.
    let build = |n: usize| {
        let sections = vec![vec![0x5A; n], Vec::new()];
        let mut header = sample_header(&sections);
        header.sections[1].len = 0;
        SaveFile { header, sections }
    };
    let mut n = MAX_SAVE_BYTES as usize - 20_000;
    let exact = loop {
        let total = to_bytes(&build(n)).expect("écriture").len();
        if total == MAX_SAVE_BYTES as usize {
            break to_bytes(&build(n)).expect("écriture");
        }
        n = n + MAX_SAVE_BYTES as usize - total;
    };
    assert_eq!(exact.len() as u64, MAX_SAVE_BYTES);
    assert!(parse_save(&exact).is_ok());
    assert_eq!(to_bytes(&build(n + 1)), Err(SaveError::TooLarge));
    let mut longer = exact.clone();
    longer.push(0);
    assert_eq!(key_of(parse_save(&longer)), "save-too-large");

    let dir = TempDir::new();
    std::fs::write(dir.path("max.pandora-save"), &exact).expect("écriture");
    std::fs::write(dir.path("over.pandora-save"), &longer).expect("écriture");
    assert!(read_save(&dir.path("max.pandora-save")).is_ok());
    assert_eq!(
        read_save(&dir.path("over.pandora-save")).map(|_| ()),
        Err(SaveError::TooLarge)
    );

    // En-tête : 16 x 10^6 octets (JSON suivi d'espaces) accepté, + 1 refusé avant toute lecture du JSON.
    let file = sample();
    let json = serde_json::to_vec(&file.header).expect("json");
    for (padded_len, expected) in [
        (MAX_SAVE_HEADER_BYTES as usize, "ok"),
        (MAX_SAVE_HEADER_BYTES as usize + 1, "save-too-large"),
    ] {
        let mut bytes = b"PNDRSAVE".to_vec();
        bytes.extend_from_slice(&SAVE_VERSION.to_le_bytes());
        bytes.extend_from_slice(&(padded_len as u32).to_le_bytes());
        bytes.extend_from_slice(&json);
        bytes.resize(16 + padded_len, b' ');
        for s in &file.sections {
            bytes.extend_from_slice(s);
        }
        assert_eq!(
            key_of(parse_save(&bytes)),
            expected,
            "en-tête de {padded_len}"
        );
    }
}

#[test]
fn sections_must_match_the_header() {
    let file = sample();
    let ok = to_bytes(&file).expect("écriture");
    let body_start = ok.len() - file.sections.iter().map(Vec::len).sum::<usize>();

    let mut trailing = ok.clone();
    trailing.push(0);
    assert_eq!(key_of(parse_save(&trailing)), "save-section/length");
    assert_eq!(
        key_of(parse_save(&ok[..ok.len() - 1])),
        "save-section/length"
    );

    let mut flipped = ok.clone();
    flipped[body_start + 3] ^= 0x01;
    assert_eq!(key_of(parse_save(&flipped)), "save-section/digest");
    let mut swapped = file.clone();
    swapped.sections.swap(0, 1);
    assert_eq!(
        to_bytes(&swapped).map(|_| ()),
        Err(SaveError::Section { what: "length" })
    );

    for (edit, expected) in [
        (
            Box::new(|h: &mut Value| h["sections"][0]["len"] = json!(257))
                as Box<dyn Fn(&mut Value)>,
            "save-section/length",
        ),
        (
            Box::new(|h: &mut Value| h["sections"][1]["sha256"] = json!("0".repeat(64))),
            "save-section/digest",
        ),
        (
            Box::new(|h: &mut Value| h["sections"][0]["codec"] = json!("Nbody!")),
            "save-section/codec",
        ),
        (
            Box::new(|h: &mut Value| h["sections"][0]["codec"] = json!("")),
            "save-section/codec",
        ),
        (
            Box::new(|h: &mut Value| h["sections"][0]["codec_version"] = json!(0)),
            "save-section/codec",
        ),
        (
            Box::new(|h: &mut Value| h["sections"][0]["len"] = json!(u64::MAX)),
            "save-section/length",
        ),
        (
            Box::new(|h: &mut Value| h["sections"][0]["sha256"] = json!("ABC")),
            "save-syntax",
        ),
    ] {
        assert_eq!(key_of(parse_save(&mutated(|h| edit(h)))), expected);
    }
    // Section dans le mauvais ordre des régions : incohérence d'en-tête.
    let wrong_order = mutated(|h| {
        h["sections"].as_array_mut().expect("liste").swap(0, 1);
    });
    assert_eq!(key_of(parse_save(&wrong_order)), "save-invalid");

    // Codecs : connus ou non (le conteneur ne connaît pas les codecs de `world`).
    assert_eq!(check_known_codecs(&file, &[("nbody", 1)]), Ok(()));
    for known in [&[("nbody", 2)][..], &[("autre", 1)], &[]] {
        assert_eq!(
            check_known_codecs(&file, known),
            Err(SaveError::Section { what: "codec" })
        );
    }
}

#[test]
fn unknown_fields_signature_and_versions_are_refused() {
    let file = sample();
    let header = header_json(&file);
    // Champ inconnu : à la racine, dans une région, dans une section, dans un statut.
    for edit in [
        Box::new(|h: &mut Value| h["extra"] = json!(1)) as Box<dyn Fn(&mut Value)>,
        Box::new(|h: &mut Value| h["regions"][0]["extra"] = json!(1)),
        Box::new(|h: &mut Value| h["sections"][0]["extra"] = json!(1)),
        Box::new(|h: &mut Value| h["origin"]["extra"] = json!(1)),
        Box::new(|h: &mut Value| h["statuses"][0]["extra"] = json!(1)),
        Box::new(|h: &mut Value| h["settings"]["extra"] = json!(1)),
    ] {
        assert_eq!(key_of(parse_save(&mutated(|h| edit(h)))), "save-syntax");
    }
    // Champ manquant : pas de valeur par défaut.
    assert_eq!(
        key_of(parse_save(&mutated(|h| {
            h.as_object_mut().expect("objet").remove("next_seq");
        }))),
        "save-syntax"
    );
    // Signature.
    let ok = to_bytes(&file).expect("écriture");
    let mut bad = ok.clone();
    bad[0] = b'X';
    for bytes in [&bad[..], &[], b"PNDRSAV", b"{\"format\":\"pandora-save\"}"] {
        assert_eq!(parse_save(bytes).map(|_| ()), Err(SaveError::Signature));
    }
    // Versions.
    for (version, expected) in [
        (1, Err(SaveError::PreMoons(1))),
        (3, Err(SaveError::VersionUnsupported(3))),
        (0, Err(SaveError::VersionUnsupported(0))),
        (u32::MAX, Err(SaveError::VersionUnsupported(u32::MAX))),
    ] {
        let bytes = raw_bytes(&header, version, &file.sections);
        assert_eq!(
            parse_save(&bytes).map(|_| ()),
            expected,
            "conteneur v{version}"
        );
    }
    for version in [3, 0] {
        let bytes = mutated(|h| h["version"] = json!(version));
        assert_eq!(
            parse_save(&bytes).map(|_| ()),
            Err(SaveError::VersionUnsupported(version)),
            "en-tête v{version}"
        );
    }
    assert_eq!(
        key_of(parse_save(&mutated(
            |h| h["format"] = json!("pandora-scenario")
        ))),
        "save-invalid"
    );
    // Un `write` d'une autre version est refusé.
    let mut other = file;
    other.header.version = 3;
    assert_eq!(
        to_bytes(&other).map(|_| ()),
        Err(SaveError::VersionUnsupported(3))
    );
}

fn with_header(edit: impl FnOnce(&mut SaveHeader)) -> SaveFile {
    let mut file = sample();
    edit(&mut file.header);
    file
}

#[test]
fn writing_is_atomic_and_refuses_non_finite() {
    let dir = TempDir::new();
    let target = dir.path("game.pandora-save");
    let file = sample();
    write_save(&target, &file).expect("écriture");
    assert_eq!(
        std::fs::read(&target).expect("lecture"),
        to_bytes(&file).expect("octets")
    );
    assert_eq!(
        dir.files(),
        ["game.pandora-save"],
        "aucun fichier temporaire"
    );
    assert_eq!(read_save(&target).expect("lecture"), file);

    // Remplacement d'une cible existante.
    let mut other = sample();
    other.header.present_tdb_s = 200.0;
    write_save(&target, &other).expect("remplacement");
    assert_eq!(read_save(&target).expect("lecture"), other);

    // Nombres non finis : refus, cible intacte, rien d'écrit.
    let before = std::fs::read(&target).expect("lecture");
    let bad: Vec<(&str, SaveFile)> = vec![
        ("present", with_header(|h| h.present_tdb_s = f64::NAN)),
        (
            "warp",
            with_header(|h| h.settings.warp_s_per_s = f64::INFINITY),
        ),
        (
            "grid",
            with_header(|h| h.grid_epoch_tdb_s = f64::NEG_INFINITY),
        ),
        (
            "applied",
            with_header(|h| {
                h.applied = Some(SaveEventKey {
                    epoch_tdb_s: f64::NAN,
                    seq: SIM_BASE,
                })
            }),
        ),
        ("event", with_header(|h| h.events[0].epoch_tdb_s = f64::NAN)),
        (
            "region",
            with_header(|h| h.regions[0].origin.offset_m.x = f64::NAN),
        ),
        (
            "property",
            with_header(|h| {
                h.store[0]
                    .properties
                    .values_mut()
                    .for_each(|q| q.value_si = f64::NAN);
            }),
        ),
        (
            "original",
            with_header(|h| {
                h.store[2].properties.values_mut().for_each(|q| {
                    q.provenance = Provenance::Modified {
                        event: EventId(0),
                        original: Arc::new(Original::Quantity(quantity(f64::INFINITY, real()))),
                        rule: None,
                    };
                });
            }),
        ),
    ];
    for (name, file) in &bad {
        assert!(
            matches!(write_save(&target, file), Err(SaveError::Invalid(_))),
            "{name}"
        );
    }
    assert_eq!(std::fs::read(&target).expect("lecture"), before);
    assert_eq!(dir.files(), ["game.pandora-save"]);

    // Échec d'écriture : cible qui est un dossier, dossier parent absent. Pas de fichier temporaire.
    let as_dir = dir.path("is-a-dir");
    std::fs::create_dir(&as_dir).expect("dossier");
    assert!(matches!(write_save(&as_dir, &file), Err(SaveError::Io(_))));
    assert!(as_dir.is_dir());
    assert!(matches!(
        write_save(&dir.path("absent/x.pandora-save"), &file),
        Err(SaveError::Io(_))
    ));
    assert!(matches!(
        write_save(Path::new(""), &file),
        Err(SaveError::Io(_))
    ));
    assert_eq!(dir.files(), ["game.pandora-save", "is-a-dir"]);
    assert!(matches!(
        read_save(&dir.path("missing")),
        Err(SaveError::Io(_))
    ));
}

#[test]
fn every_prefix_of_a_valid_file_is_refused_without_panic() {
    let bytes = to_bytes(&sample()).expect("écriture");
    for len in 0..bytes.len() {
        assert!(
            parse_save(&bytes[..len]).is_err(),
            "préfixe de {len} octets accepté"
        );
    }
    assert!(parse_save(&bytes).is_ok());
    // Octets inversés (graine fixe) : erreur ou valeur, jamais de panique.
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    for _ in 0..3_000 {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let mut copy = bytes.clone();
        let at = (state >> 20) as usize % copy.len();
        copy[at] ^= 1 << ((state >> 8) % 8);
        let _ = parse_save(&copy);
    }
}

#[test]
fn a_file_round_trips_and_resaves_byte_for_byte() {
    let mut file = sample();
    // Valeurs limites : sous-normal, -0,0, plus grand fini, somme qui n'est pas 0,3.
    file.header.view = None;
    file.header.regions[1].origin.offset_m = DVec3::new(-0.0, 5.0e-324, f64::MAX);
    file.header.store[1]
        .properties
        .values_mut()
        .for_each(|q| q.value_si = 0.1 + 0.2);
    file.header.store[0]
        .properties
        .values_mut()
        .for_each(|q| q.value_si = 1.0e-310);
    file.header.events[0].epoch_tdb_s = 9.999_999_999_999_998;
    let first = to_bytes(&file).expect("écriture");
    let reread = parse_save(&first).expect("lecture");
    assert_eq!(
        reread.header.regions[1].origin.offset_m.x.to_bits(),
        (-0.0_f64).to_bits()
    );
    assert_eq!(reread.header.regions[1].origin.offset_m.y.to_bits(), 1);
    assert_eq!(reread.header.regions[1].origin.offset_m.z, f64::MAX);
    assert_eq!(
        reread.header.store[1]
            .properties
            .values()
            .next()
            .expect("q")
            .value_si
            .to_bits(),
        (0.1_f64 + 0.2).to_bits()
    );
    assert_eq!(
        reread.header.events[0].epoch_tdb_s.to_bits(),
        9.999_999_999_999_998_f64.to_bits()
    );
    assert_eq!(to_bytes(&reread).expect("réécriture"), first);
    // L'en-tête n'a aucune heure murale : deux écritures sont identiques.
    assert_eq!(to_bytes(&file).expect("écriture"), first);
}

#[test]
fn inconsistent_headers_are_refused_on_read_and_on_write() {
    type Edit = Box<dyn Fn(&mut SaveHeader)>;
    let cases: Vec<(&str, Edit)> = vec![
        (
            "origine après le présent",
            Box::new(|h| h.origin.t0_tdb_s = 101.0),
        ),
        (
            "régions d'origine désordonnées",
            Box::new(|h| h.origin.regions = vec![region(2, None), region(1, None)]),
        ),
        ("warp nul", Box::new(|h| h.settings.warp_s_per_s = 0.0)),
        (
            "régions désordonnées",
            Box::new(|h| {
                h.regions.swap(0, 1);
                h.locals.swap(0, 1);
                h.sections.swap(0, 1);
            }),
        ),
        (
            "locals manquant",
            Box::new(|h| {
                h.locals.pop();
            }),
        ),
        (
            "objet en double au magasin",
            Box::new(|h| h.store[1].id = ObjectId(0)),
        ),
        (
            "objet dans deux locals",
            Box::new(|h| h.locals[1].push(ObjectId(0))),
        ),
        ("objet hors locals", Box::new(|h| h.locals[1].clear())),
        (
            "locals vers un objet absent",
            Box::new(|h| h.locals[1].push(ObjectId(77))),
        ),
        (
            "objet dans la mauvaise région",
            Box::new(|h| h.store[1].region = RegionId(0)),
        ),
        (
            "primaire absent",
            Box::new(|h| h.regions[0].primary = Some(ObjectId(9))),
        ),
        ("next_event_id trop bas", Box::new(|h| h.next_event_id = 1)),
        ("next_seq trop bas", Box::new(|h| h.next_seq = 0)),
        (
            "next_simulation_seq trop bas",
            Box::new(|h| h.next_simulation_seq = 0),
        ),
        (
            "next_runtime_object_id trop bas",
            Box::new(|h| h.next_runtime_object_id = 1000),
        ),
        ("événements désordonnés", Box::new(|h| h.events.reverse())),
        (
            "identifiant d'événement en double",
            Box::new(|h| h.events[1].id = EventId(0)),
        ),
        (
            "événement de simulation après applied",
            Box::new(|h| {
                h.applied = Some(SaveEventKey {
                    epoch_tdb_s: 19.0,
                    seq: SIM_BASE,
                });
            }),
        ),
        (
            "événement de simulation sans applied",
            Box::new(|h| h.applied = None),
        ),
        (
            "seq d'utilisateur dans la plage de simulation",
            Box::new(|h| h.events[0].seq = SIM_BASE + 5),
        ),
        (
            "statut d'un événement absent",
            Box::new(|h| h.statuses[0].event = EventId(40)),
        ),
        (
            "statut d'un événement en attente",
            Box::new(|h| {
                h.applied = Some(SaveEventKey {
                    epoch_tdb_s: 15.0,
                    seq: 0,
                });
                // L'événement 1 (clé 30) suit le curseur (15) : en attente, il ne peut pas avoir de statut.
                h.events[1] = event(1, 5, 30.0, EventOrigin::User);
                h.next_seq = 6;
                h.next_simulation_seq = 0;
            }),
        ),
        ("statuts désordonnés", Box::new(|h| h.statuses.reverse())),
        (
            "motif vide",
            Box::new(|h| {
                h.statuses[1].status = SaveStatus::Skipped {
                    key: String::new(),
                    args: Vec::new(),
                };
            }),
        ),
        (
            "création d'un objet absent",
            Box::new(|h| h.creations[0].object = ObjectId(88)),
        ),
        (
            "création par un événement absent",
            Box::new(|h| h.creations[0].event = EventId(99)),
        ),
        (
            "vue non normalisée",
            Box::new(|h| {
                h.view = Some(pandora_scenario::ViewState {
                    target: None,
                    camera: UniversePos {
                        cell: [0; 3],
                        offset_m: DVec3::ZERO,
                    },
                    orientation_xyzw: [0.0, 0.0, 0.0, 2.0],
                });
            }),
        ),
        (
            "texte trop long",
            Box::new(|h| h.app_version = "é".repeat(257)),
        ),
        (
            "trop d'empreintes",
            Box::new(|h| {
                h.data_digests = (0..65)
                    .map(|i| FileDigest {
                        path: format!("p{i}"),
                        sha256: [0; 32],
                    })
                    .collect();
            }),
        ),
    ];
    for (name, edit) in &cases {
        let mut file = sample();
        edit(&mut file.header);
        let written = to_bytes(&file);
        assert!(
            matches!(written, Err(SaveError::Invalid(_))),
            "écriture « {name} » : {written:?}"
        );
        // Lecture : mêmes refus, sur des octets que le code testé n'a pas produits.
        let header = serde_json::to_value(&file.header).expect("valeur");
        let parsed = parse_save(&raw_bytes(&header, SAVE_VERSION, &file.sections));
        assert!(
            matches!(parsed, Err(SaveError::Invalid(_))),
            "lecture « {name} » : {:?}",
            parsed.map(|_| ())
        );
    }
    // Le gabarit lui-même est valide, et un journal vide avec `applied` absent aussi.
    assert!(to_bytes(&sample()).is_ok());
    let mut empty = sample();
    empty.header.events.clear();
    empty.header.statuses.clear();
    empty.header.creations.clear();
    empty.header.applied = None;
    assert!(to_bytes(&empty).is_ok());
}

#[test]
fn every_refusal_has_a_save_key() {
    let ok = to_bytes(&sample()).expect("écriture");
    let mut refusals = vec![
        parse_save(&[]),
        parse_save(&ok[..20]),
        parse_save(&ok[..ok.len() - 1]),
    ];
    refusals.push(parse_save(&mutated(|h| h["extra"] = json!(1))));
    for r in refusals {
        let e = r.expect_err("refus");
        assert!(e.message_key().starts_with("save-"));
    }
}

#[test]
fn the_sample_uses_the_documented_public_types() {
    let _ = Sha256::digest(b"x");
    let _: Option<SaveEventKey> = None;
}
