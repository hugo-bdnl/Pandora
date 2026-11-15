//! Générateur pseudo-aléatoire et mutations (octets et JSON), plan-p8.md § 2.5.

use serde_json::{Value, json};

use super::corpus::{corpus, nested_arrays};

// ------------------------------------------------------------------------------------------------ Générateur

/// SplitMix64 (Steele, Lea, Flood 2014) : déterministe, sans dépendance.
pub struct Rng(pub u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next() % n as u64) as usize
        }
    }
    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
}

// ------------------------------------------------------------------------------------------------ Mutations

const SENSITIVE: [u8; 14] = *b"{}[]\",:-.e0\0\xFF ";
const DICTIONARY: [&str; 12] = [
    "NaN",
    "Infinity",
    "-Infinity",
    "1e400",
    "-1e400",
    "1e-400",
    "null",
    "true",
    "\"User\"",
    "18446744073709551616",
    "9007199254740993",
    "{\"a\":",
];
const EXTREMES: [f64; 8] = [
    0.0,
    -0.0,
    1.0e308,
    -1.0e308,
    5e-324,
    9007199254740993.0,
    1.0e19,
    -1.0,
];

fn mutate_bytes(rng: &mut Rng, data: &mut Vec<u8>, other: &[u8]) {
    let len = data.len();
    match rng.below(9) {
        0 if len > 0 => data[rng.below(len)] ^= 1 << rng.below(8),
        1 if len > 0 => data[rng.below(len)] = *rng.pick(&SENSITIVE),
        2 => data.insert(rng.below(len + 1), *rng.pick(&SENSITIVE)),
        3 if len > 0 => {
            let a = rng.below(len);
            data.drain(a..(a + 1 + rng.below(16)).min(len));
        }
        4 if len > 0 => {
            let a = rng.below(len);
            let chunk = data[a..(a + 1 + rng.below(32)).min(len)].to_vec();
            let at = rng.below(len + 1);
            data.splice(at..at, chunk);
        }
        5 => data.truncate(rng.below(len + 1)),
        6 if !other.is_empty() => {
            data.truncate(rng.below(len + 1));
            data.extend_from_slice(&other[rng.below(other.len())..]);
        }
        _ => {
            let word = rng.pick(&DICTIONARY).as_bytes();
            let at = rng.below(len + 1);
            let end = (at + rng.below(8)).min(len);
            data.splice(at..end, word.iter().copied());
        }
    }
}

fn pick_mut<'a>(rng: &mut Rng, v: &'a mut Value) -> &'a mut Value {
    let descend = rng.below(5) != 0;
    let len = match v {
        Value::Array(a) => a.len(),
        Value::Object(m) => m.len(),
        _ => 0,
    };
    if !descend || len == 0 {
        return v;
    }
    let i = rng.below(len);
    match v {
        Value::Array(a) => pick_mut(rng, &mut a[i]),
        Value::Object(m) => pick_mut(rng, m.values_mut().nth(i).expect("indice valide")),
        _ => unreachable!("longueur non nulle"),
    }
}

fn replacement(rng: &mut Rng, old: &Value) -> Value {
    match rng.below(9) {
        0 => serde_json::Number::from_f64(*rng.pick(&EXTREMES)).map_or(Value::Null, Value::Number),
        1 => json!(u64::MAX),
        2 => json!(String::new()),
        3 => json!("x".repeat(1 + rng.below(600))),
        4 => json!("\u{1F680}\u{0}\u{7FF}é".repeat(1 + rng.below(90))),
        5 => nested_arrays(1 + rng.below(140)),
        6 => Value::Array(vec![old.clone(), old.clone()]),
        7 => Value::Object(serde_json::Map::new()),
        _ => rng
            .pick(&[Value::Null, Value::Bool(true), json!(-1), json!(2.5)])
            .clone(),
    }
}

fn mutate_json(rng: &mut Rng, root: &mut Value) {
    let node = pick_mut(rng, root);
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

pub struct Seed {
    pub bytes: Vec<u8>,
    value: Option<Value>,
}

/// Graines des mutations : le corpus d'au plus 64 Ko (les gros cas sont rejoués tels quels, pas copiés à chaque tour).
pub fn seeds() -> Vec<Seed> {
    corpus()
        .into_iter()
        .filter(|c| c.input.len() <= 65_536)
        .map(|c| Seed {
            value: serde_json::from_slice(&c.input).ok(),
            bytes: c.input,
        })
        .collect()
}

pub fn mutated_entry(rng: &mut Rng, seeds: &[Seed]) -> Vec<u8> {
    let seed = rng.pick(seeds);
    let mut data = match &seed.value {
        Some(v) if rng.below(5) < 3 => {
            let mut v = v.clone();
            (0..1 + rng.below(3)).for_each(|_| mutate_json(rng, &mut v));
            serde_json::to_vec(&v).expect("octets")
        }
        _ => seed.bytes.clone(),
    };
    let byte_rounds = if seed.value.is_some() && rng.below(4) != 0 {
        rng.below(2)
    } else {
        1 + rng.below(4)
    };
    for _ in 0..byte_rounds {
        let other = &rng.pick(seeds).bytes.clone();
        mutate_bytes(rng, &mut data, other);
    }
    data
}
