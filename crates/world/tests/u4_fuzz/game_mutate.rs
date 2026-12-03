//! Mutations d'une partie valide (`.pandora-save`) pour le fuzz de l'hôte (U4f, plan U4 § 6.2).
//!
//! Une partie est décomposée en `Parts` (version du conteneur, en-tête JSON, sections), mutée, puis réassemblée octet
//! par octet : le fuzz ne passe donc pas par `to_bytes`, qui refuserait déjà les incohérences. Quatre familles :
//! - en-tête : JSON (nombres extrêmes, identifiants, compteurs, longueurs, clés retirées ou dupliquées) ;
//! - sections : inversions, troncatures, effectifs écrasés, blocs dupliqués ou mis à zéro ;
//! - structure : version, ordre et nombre des sections, longueur de l'en-tête, signature, octets de reste ;
//! - octets bruts du fichier entier.
//!
//! Dans une mutation de section sur deux, le SHA-256 et la longueur de la section sont **recalculés** dans l'en-tête,
//! pour atteindre les décodeurs au lieu de buter sur l'empreinte. Une entrée sur dix est « bénigne » (métadonnée,
//! réglage du temps) : elle reste valide et exerce le chemin d'acceptation. Générateur SplitMix64 local, déterministe.

use pandora_model::RegionId;
use pandora_scenario::save::{SaveFile, SaveSection, parse_save};
use serde_json::{Value, json};

/// Signature du conteneur (`scenario::save::container`, ADR-0027 point 1).
const SIGNATURE: &[u8; 8] = b"PNDRSAVE";
/// Signature, version du conteneur, longueur de l'en-tête.
const PREFIX_LEN: usize = 16;

// ------------------------------------------------------------------------------------------------ Générateur

/// SplitMix64 (Steele, Lea, Flood 2014) : déterministe, sans dépendance.
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next() % n as u64) as usize
        }
    }

    fn percent(&mut self, p: usize) -> bool {
        self.below(100) < p
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
}

// ------------------------------------------------------------------------------------------------ Graine

/// Partie valide de référence, avec ses morceaux.
pub struct GameSeed {
    pub bytes: Vec<u8>,
    file: SaveFile,
}

impl GameSeed {
    pub fn new(bytes: Vec<u8>) -> Self {
        let file = parse_save(&bytes).expect("la partie de référence est valide");
        Self { bytes, file }
    }

    fn parts(&self) -> Parts {
        Parts {
            version: self.file.header.version,
            header: serde_json::to_value(&self.file.header).expect("en-tête"),
            sections: self.file.sections.clone(),
            sections_touched: false,
        }
    }
}

struct Parts {
    version: u32,
    header: Value,
    sections: Vec<Vec<u8>>,
    sections_touched: bool,
}

/// Fichier complet : signature, version, longueur de l'en-tête (celle de `json`), en-tête, sections.
pub fn assemble(version: u32, json: &[u8], sections: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::with_capacity(PREFIX_LEN + json.len());
    out.extend_from_slice(SIGNATURE);
    out.extend_from_slice(&version.to_le_bytes());
    out.extend_from_slice(&(json.len() as u32).to_le_bytes());
    out.extend_from_slice(json);
    sections.iter().for_each(|s| out.extend_from_slice(s));
    out
}

/// La partie de `seed` dont l'en-tête a été modifié par `edit`, sections inchangées (descriptions comprises).
pub fn with_header_edit(seed: &GameSeed, edit: impl FnOnce(&mut Value)) -> Vec<u8> {
    let mut header = seed.parts().header;
    edit(&mut header);
    let json = serde_json::to_vec(&header).expect("en-tête");
    assemble(seed.file.header.version, &json, &seed.file.sections)
}

// ------------------------------------------------------------------------------------------------ Corpus fixe

/// Un cas du corpus fixe : nom, octets, `true` si la partie doit être acceptée.
pub struct GameCase {
    pub name: &'static str,
    pub bytes: Vec<u8>,
    pub valid: bool,
}

fn case(name: &'static str, bytes: Vec<u8>, valid: bool) -> GameCase {
    GameCase { name, bytes, valid }
}

/// La partie de référence puis les refus de plan U4 j11 : tronquée, version 99, signature, empreinte fausse, reste,
/// longueur d'en-tête hors fichier, plus de 32 Mo.
pub fn corpus(seed: &GameSeed) -> Vec<GameCase> {
    let good = &seed.bytes;
    let mut cases = vec![case("reference", good.clone(), true)];
    for (name, at) in [
        ("truncated-empty", 0),
        ("truncated-signature", 7),
        ("truncated-prefix", 15),
        ("truncated-header", 100),
        ("truncated-half", good.len() / 2),
        ("truncated-last-byte", good.len() - 1),
    ] {
        cases.push(case(name, good[..at].to_vec(), false));
    }
    let mut bad = good.clone();
    bad[..8].copy_from_slice(b"PNDRSAVF");
    cases.push(case("bad-signature", bad, false));
    let mut bad = good.clone();
    bad[8..12].copy_from_slice(&99_u32.to_le_bytes());
    cases.push(case("container-version-99", bad, false));
    cases.push(case(
        "header-version-99",
        with_header_edit(seed, |h| h["version"] = json!(99)),
        false,
    ));
    // Lot 1g : la version 1 est celle d'E1.1, refusée comme antérieure aux lunes (`save-pre-moons`) ; la 3 est future.
    let mut bad = good.clone();
    bad[8..12].copy_from_slice(&1_u32.to_le_bytes());
    cases.push(case("container-version-1-pre-moons", bad, false));
    cases.push(case(
        "header-version-1-pre-moons",
        with_header_edit(seed, |h| h["version"] = json!(1)),
        false,
    ));
    let mut bad = good.clone();
    bad[8..12].copy_from_slice(&3_u32.to_le_bytes());
    cases.push(case("container-version-3", bad, false));
    let mut bad = good.clone();
    let last = bad.len() - 1;
    bad[last] ^= 0xff;
    cases.push(case("wrong-section-sha", bad, false));
    let mut bad = good.clone();
    bad.push(0);
    cases.push(case("trailing-byte", bad, false));
    let mut bad = good.clone();
    bad[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
    cases.push(case("header-length-huge", bad, false));
    let mut big = good.clone();
    big.resize(32_000_001, 0);
    cases.push(case("over-32-mb", big, false));
    cases.push(case(
        "nan-in-header",
        with_header_edit(seed, |h| h["present_tdb_s"] = json!("NaN")),
        false,
    ));
    cases
}

// ------------------------------------------------------------------------------------------------ Mutations

const EXTREME_U64: [u64; 9] = [
    0,
    1,
    2,
    0xFFFF_FFFF,
    0x7FFF_FFFF,
    u64::MAX,
    1 << 40,
    0x7FF8_0000_0000_0000,
    0x7FF0_0000_0000_0000,
];
const EXTREME_F64: [f64; 7] = [
    0.0,
    -0.0,
    1.0e308,
    -1.0e308,
    5e-324,
    9_007_199_254_740_993.0,
    -1.0,
];

/// Entrée mutée : 10 % bénignes (valides), le reste en un à trois tours des quatre familles.
pub fn mutated_game(rng: &mut Rng, seed: &GameSeed) -> Vec<u8> {
    let mut parts = seed.parts();
    if rng.percent(10) {
        benign(rng, &mut parts.header);
        return finish(rng, parts, false);
    }
    let mut raw = false;
    for _ in 0..1 + rng.below(3) {
        match rng.below(90) {
            0..=29 => mutate_json(rng, &mut parts.header),
            30..=59 => mutate_section(rng, &mut parts),
            60..=74 => mutate_structure(rng, &mut parts),
            _ => raw = true,
        }
    }
    finish(rng, parts, raw)
}

fn finish(rng: &mut Rng, mut parts: Parts, raw: bool) -> Vec<u8> {
    if parts.sections_touched && rng.percent(50) {
        redescribe(&mut parts);
    }
    let json = if rng.percent(2) {
        let any = replacement(rng, &Value::Null);
        serde_json::to_vec(&any).expect("valeur")
    } else {
        serde_json::to_vec(&parts.header).expect("en-tête")
    };
    let mut bytes = assemble(parts.version, &json, &parts.sections);
    if raw {
        mutate_bytes(rng, &mut bytes);
    }
    bytes
}

/// Recalcule longueur et SHA-256 des sections dans l'en-tête, à partir des octets mutés.
fn redescribe(parts: &mut Parts) {
    let Some(entries) = parts.header["sections"].as_array().cloned() else {
        return;
    };
    let described: Vec<Value> = entries
        .iter()
        .zip(&parts.sections)
        .map(|(entry, bytes)| {
            let region = entry["region"].as_u64().unwrap_or(0) as u32;
            let codec = entry["codec"].as_str().unwrap_or("");
            let version = entry["codec_version"].as_u64().unwrap_or(0) as u32;
            let section = SaveSection::describe(RegionId(region), codec, version, bytes);
            serde_json::to_value(section).expect("section")
        })
        .collect();
    for (i, value) in described.into_iter().enumerate() {
        parts.header["sections"][i] = value;
    }
}

/// Métadonnées et réglages du temps : la partie reste valide.
fn benign(rng: &mut Rng, header: &mut Value) {
    let n = rng.next() % 1000;
    match rng.below(5) {
        0 => header["app_version"] = json!(format!("fuzz-{n}")),
        1 => header["build_id"] = json!(format!("other-{n}")),
        2 => header["settings"]["paused"] = json!(rng.percent(50)),
        3 => header["settings"]["warp_s_per_s"] = json!(*rng.pick(&[1.0, 60.0, 3_600.0, 86_400.0])),
        _ => header["build_id"] = json!(""),
    }
}

fn pick_node<'a>(rng: &mut Rng, v: &'a mut Value) -> &'a mut Value {
    let len = match v {
        Value::Array(a) => a.len(),
        Value::Object(m) => m.len(),
        _ => 0,
    };
    if len == 0 || rng.below(5) == 0 {
        return v;
    }
    let i = rng.below(len);
    match v {
        Value::Array(a) => pick_node(rng, &mut a[i]),
        Value::Object(m) => pick_node(rng, m.values_mut().nth(i).expect("indice valide")),
        _ => unreachable!("longueur non nulle"),
    }
}

fn replacement(rng: &mut Rng, old: &Value) -> Value {
    match rng.below(10) {
        0 => {
            serde_json::Number::from_f64(*rng.pick(&EXTREME_F64)).map_or(Value::Null, Value::Number)
        }
        1 => json!(*rng.pick(&EXTREME_U64)),
        2 => json!(-1),
        3 => json!("x".repeat(1 + rng.below(600))),
        4 => json!(String::new()),
        5 => Value::Array(vec![old.clone(), old.clone()]),
        6 => Value::Object(serde_json::Map::new()),
        7 => json!(
            old.as_u64()
                .map_or(7, |n| n.wrapping_add(1 + rng.next() % 3))
        ),
        8 => json!(old.as_f64().map_or(0.5, |x| x * 1.000_000_1 + 1.0)),
        _ => rng
            .pick(&[Value::Null, Value::Bool(true), Value::Bool(false)])
            .clone(),
    }
}

/// Mutation JSON de l'en-tête. La racine reste un objet (les autres familles s'y reposent) ; un en-tête qui n'est pas un
/// objet est produit à part, par `finish`.
fn mutate_json(rng: &mut Rng, root: &mut Value) {
    let backup = root.clone();
    mutate_node(rng, root);
    if !root.is_object() {
        *root = backup;
    }
}

fn mutate_node(rng: &mut Rng, root: &mut Value) {
    let node = pick_node(rng, root);
    match (rng.below(3), &mut *node) {
        (0, Value::Array(a)) if !a.is_empty() => {
            let i = rng.below(a.len());
            let copy = a[i].clone();
            a.insert(i, copy);
        }
        (1, Value::Array(a)) if !a.is_empty() => {
            a.remove(rng.below(a.len()));
        }
        (0, Value::Object(m)) if !m.is_empty() => {
            let key = m.keys().nth(rng.below(m.len())).cloned().expect("clé");
            m.remove(&key);
        }
        (1, Value::Object(m)) if !m.is_empty() => {
            let copy = m.values().nth(rng.below(m.len())).cloned().expect("valeur");
            m.insert(format!("k{}", rng.below(4)), copy);
        }
        _ => {
            let new = replacement(rng, node);
            *node = new;
        }
    }
}

fn mutate_section(rng: &mut Rng, parts: &mut Parts) {
    if parts.sections.is_empty() {
        return;
    }
    parts.sections_touched = true;
    let which = rng.below(parts.sections.len());
    if rng.below(8) == 0 && parts.sections.len() > 1 {
        let other = (which + 1) % parts.sections.len();
        parts.sections.swap(which, other);
        return;
    }
    let s = &mut parts.sections[which];
    let len = s.len();
    match rng.below(8) {
        0 if len > 0 => (0..1 + rng.below(8)).for_each(|_| s[rng.below(len)] ^= 1 << rng.below(8)),
        1 => s.truncate(rng.below(len + 1)),
        2 => s.extend((0..1 + rng.below(64)).map(|_| rng.next() as u8)),
        3 if len >= 8 => overwrite(rng, s),
        4 if len > 0 => {
            let at = rng.below(len);
            let end = (at + 1 + rng.below(4096)).min(len);
            s[at..end].reverse();
        }
        5 if len > 0 => {
            let at = rng.below(len);
            let end = (at + 1 + rng.below(256)).min(len);
            s[at..end].fill(0);
        }
        6 if len > 0 => {
            let at = rng.below(len);
            let chunk = s[at..(at + 1 + rng.below(64)).min(len)].to_vec();
            let to = rng.below(len + 1);
            s.splice(to..to, chunk);
        }
        _ if len >= 8 => overwrite(rng, s),
        _ => s.clear(),
    }
}

/// Écrase 4 ou 8 octets (effectifs, compteurs, flottants) par une valeur extrême, de préférence en tête de section.
fn overwrite(rng: &mut Rng, s: &mut [u8]) {
    let width = if rng.percent(50) { 4 } else { 8 };
    let span = if rng.percent(60) {
        64.min(s.len() - width)
    } else {
        s.len() - width
    };
    let at = rng.below(span + 1) / 4 * 4;
    let value = *rng.pick(&EXTREME_U64);
    s[at..at + width].copy_from_slice(&value.to_le_bytes()[..width]);
}

fn mutate_structure(rng: &mut Rng, parts: &mut Parts) {
    let count = parts.sections.len();
    match rng.below(7) {
        0 => parts.version = *rng.pick(&[0, 1, 3, 99, u32::MAX]),
        1 => parts.header["version"] = json!(*rng.pick(&[0_u64, 1, 3, 99, 1 << 33])),
        2 if count > 1 => {
            let i = rng.below(count);
            let j = (i + 1) % count;
            parts.sections.swap(i, j);
            if let Some(entries) = parts.header["sections"].as_array_mut()
                && i < entries.len()
                && j < entries.len()
            {
                entries.swap(i, j);
            }
        }
        3 if count > 1 => {
            // Ordre des sections de l'en-tête seul : les octets ne correspondent plus.
            if let Some(entries) = parts.header["sections"]
                .as_array_mut()
                .filter(|e| e.len() > 1)
            {
                entries.swap(0, 1);
            }
        }
        4 if count > 0 => {
            let i = rng.below(count);
            let copy = parts.sections[i].clone();
            parts.sections.push(copy);
            parts.sections_touched = true;
        }
        5 if count > 0 => {
            parts.sections.remove(rng.below(count));
        }
        _ => {
            if let Some(entries) = parts.header["sections"].as_array_mut() {
                entries.clear();
            }
        }
    }
}

/// Octets bruts du fichier entier : en-tête fixe, en-tête JSON (début du fichier) ou n'importe où.
fn mutate_bytes(rng: &mut Rng, data: &mut Vec<u8>) {
    let len = data.len();
    let window = if rng.percent(60) { len.min(4096) } else { len };
    match rng.below(8) {
        0 if len > 0 => data[rng.below(window)] ^= 1 << rng.below(8),
        1 if len > 0 => data[rng.below(window)] = rng.next() as u8,
        2 => data.insert(rng.below(window + 1), rng.next() as u8),
        3 if len > 0 => {
            let a = rng.below(window);
            data.drain(a..(a + 1 + rng.below(16)).min(len));
        }
        4 => data.truncate(rng.below(len + 1)),
        5 => data.extend((0..1 + rng.below(32)).map(|_| rng.next() as u8)),
        6 if len >= PREFIX_LEN => {
            let value = *rng.pick(&[0_u32, 1, u32::MAX, len as u32, len as u32 + 1]);
            data[12..16].copy_from_slice(&value.to_le_bytes());
        }
        _ if len > 0 => data[rng.below(PREFIX_LEN.min(len))] ^= 0x20,
        _ => {}
    }
}

// ------------------------------------------------------------------------------------------------ Scénario sémantique

/// Scénario « presque valide » : une à trois retouches d'un export réel qui gardent le JSON correct (métadonnées,
/// réglages du temps, nom d'un objet, nombre ou texte voisin d'une feuille). Beaucoup restent valides, donc construisent
/// un monde (rejeu) ; les autres sont refusés par la validation ou par le rejeu. Complète le générateur d'octets de P8e,
/// dont presque toutes les entrées échouent à la syntaxe.
pub fn semantic_scenario(rng: &mut Rng, seed: &Value) -> Vec<u8> {
    let mut doc = seed.clone();
    for _ in 0..1 + rng.below(3) {
        let n = rng.next() % 1000;
        match rng.below(7) {
            0 => doc["app_version"] = json!(format!("fuzz-{n}")),
            1 => doc["build_id"] = json!(format!("other-{n}")),
            2 => doc["settings"]["paused"] = json!(rng.percent(50)),
            3 => {
                doc["settings"]["warp_s_per_s"] = json!(*rng.pick(&[1.0, 60.0, 3_600.0, 86_400.0]))
            }
            4 => {
                if let Some(event) = doc["events"].as_array_mut().and_then(|e| e.first_mut()) {
                    event["payload"]["name"] = json!(format!("meteor-{n}"));
                }
            }
            _ => nudge_leaf(rng, &mut doc),
        }
    }
    serde_json::to_vec(&doc).expect("octets")
}

/// Descend jusqu'à une feuille et la déplace un peu : entier ±3, flottant ×(1 + 1e-4) + 1e-3, texte allongé.
fn nudge_leaf(rng: &mut Rng, doc: &mut Value) {
    let node = pick_node(rng, doc);
    match node {
        Value::Number(n) if n.is_u64() => {
            let v = n.as_u64().unwrap_or(0);
            *node = json!(v.wrapping_add(rng.next() % 7).wrapping_sub(3));
        }
        Value::Number(n) => {
            let x = n.as_f64().unwrap_or(0.0);
            *node = json!(x * 1.000_1 + 1.0e-3);
        }
        Value::String(s) => s.push('x'),
        _ => {}
    }
}
