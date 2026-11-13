//! Recherche de corps par nom (lot U1d).

use std::collections::BTreeMap;

use pandora_model::ObjectId;

/// Longueur maximale d'une requête, en caractères (entrée utilisateur validée à la frontière).
pub const MAX_QUERY_CHARS: usize = 64;
/// Nombre maximal de résultats.
pub const MAX_HITS: usize = 8;

/// Un objet cherchable et ses noms (ex. `["Saturn", "Saturne"]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchEntry {
    pub id: ObjectId,
    pub names: Vec<String>,
}

/// Qualité de correspondance, dans l'ordre de classement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MatchKind {
    Exact,
    Prefix,
    WordPrefix,
    Substring,
}

/// Un résultat de recherche.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    pub id: ObjectId,
    pub matched_name: String,
    pub kind: MatchKind,
}

/// Un nom indexé : sa place dans le tampon des formes pliées, sa longueur en caractères, son objet, son affichage.
#[derive(Debug, Clone)]
struct IndexedName {
    start: usize,
    end: usize,
    chars: usize,
    id: ObjectId,
    shown: String,
}

/// Séparateur des formes pliées dans le tampon : `fold` n'en produit jamais (caractère de contrôle retiré).
const NAME_SEPARATOR: char = '\n';

/// Index de noms normalisés, précalculés.
///
/// Les formes pliées de tous les noms sont concaténées dans un seul tampon : une requête est un seul balayage de
/// sous-chaîne, sans lecture dispersée en mémoire (10 000 entrées, plan U1 § 2.2 et s6).
#[derive(Debug, Clone)]
pub struct SearchIndex {
    buffer: String,
    /// Triés par `start`, noms d'un même objet consécutifs.
    names: Vec<IndexedName>,
    /// Longueur maximale (caractères) d'une requête : `MAX_QUERY_CHARS`, ou le plus long nom indexé s'il le dépasse
    /// (une requête plus courte que le nom complet ne doit pas être tronquée en deçà de lui).
    query_limit: usize,
}

impl SearchIndex {
    pub fn new(entries: Vec<SearchEntry>) -> Self {
        let mut by_id: BTreeMap<ObjectId, Vec<String>> = BTreeMap::new();
        for entry in entries {
            by_id.entry(entry.id).or_default().extend(entry.names);
        }
        let mut buffer = String::new();
        let mut names = Vec::new();
        let mut query_limit = MAX_QUERY_CHARS;
        for (id, shown_names) in by_id {
            for shown in shown_names {
                // Les noms indexés ne sont jamais tronqués : seule la requête est bornée.
                let folded = fold_up_to(&shown, usize::MAX);
                query_limit = query_limit.max(shown.chars().count());
                if folded.is_empty() {
                    continue;
                }
                let start = buffer.len();
                buffer.push_str(&folded);
                names.push(IndexedName {
                    start,
                    end: buffer.len(),
                    chars: folded.chars().count(),
                    id,
                    shown,
                });
                buffer.push(NAME_SEPARATOR);
            }
        }
        Self {
            buffer,
            names,
            query_limit,
        }
    }

    /// Au plus `MAX_HITS`, un résultat par objet (meilleur nom), ordre total : type, longueur du nom, `ObjectId`.
    pub fn query(&self, text: &str) -> Vec<SearchHit> {
        let needle = fold_up_to(text, self.query_limit);
        if needle.is_empty() {
            return Vec::new();
        }
        let mut ranked = self.candidates(&needle);
        // Seuls les `MAX_HITS` premiers comptent : sélection avant tri.
        if ranked.len() > MAX_HITS {
            ranked.select_nth_unstable_by_key(MAX_HITS - 1, |(key, _)| *key);
            ranked.truncate(MAX_HITS);
        }
        ranked.sort_unstable_by_key(|(key, _)| *key);
        ranked
            .into_iter()
            .map(|((kind, _, id), name)| SearchHit {
                id,
                matched_name: self.names[name].shown.clone(),
                kind,
            })
            .collect()
    }

    /// Meilleur nom de chaque objet qui contient `needle` : (clé de classement, indice du nom).
    fn candidates(&self, needle: &str) -> Vec<(RankKey, usize)> {
        let word_needle = format!(" {needle}");
        let mut found: Vec<(RankKey, usize)> = Vec::new();
        let mut cursor = 0;
        // Les correspondances ne chevauchent pas le séparateur : la première de chaque nom est toujours trouvée.
        for (offset, _) in self.buffer.match_indices(needle) {
            // Les correspondances arrivent par offset croissant : le curseur n'avance que vers l'avant.
            while self.names[cursor].end < offset {
                cursor += 1;
            }
            let index = cursor;
            let name = &self.names[index];
            let kind = self.kind_at(name, offset, needle, &word_needle);
            let key = (kind, name.chars, name.id);
            match found.last_mut() {
                Some((last, _)) if last.2 == name.id => {
                    if key < *last {
                        found.pop();
                        found.push((key, index));
                    }
                }
                _ => found.push((key, index)),
            }
        }
        found
    }

    /// Type de la correspondance de `needle` trouvée à `offset` dans `name` (sa première occurrence).
    fn kind_at(
        &self,
        name: &IndexedName,
        offset: usize,
        needle: &str,
        word_needle: &str,
    ) -> MatchKind {
        if offset == name.start {
            if offset + needle.len() == name.end {
                MatchKind::Exact
            } else {
                MatchKind::Prefix
            }
        } else if self.buffer.as_bytes()[offset - 1] == b' '
            || self.buffer[name.start..name.end].contains(word_needle)
        {
            MatchKind::WordPrefix
        } else {
            MatchKind::Substring
        }
    }
}

/// Clé de classement : type, longueur du nom, identifiant (ordre total).
type RankKey = (MatchKind, usize, ObjectId);

/// Caractères retirés sans laisser d'espace : apostrophes et lettres modificatrices (ʻ ʼ ' ’ ‘).
const DROPPED: [char; 5] = ['\u{2bb}', '\u{2bc}', '\'', '\u{2019}', '\u{2018}'];
/// Ponctuation devenue espace.
const SEPARATORS: [char; 6] = ['-', '_', '.', '/', '(', ')'];
/// Marques combinantes (U+0300 à U+036F) : retirées (ex. le point de `İ` en minuscule).
const COMBINING_MARKS: std::ops::RangeInclusive<char> = '\u{300}'..='\u{36f}';

/// Remplacement d'une minuscule latine accentuée (table écrite à la main, plan U1 § 2.2).
fn latin_base(c: char) -> Option<&'static str> {
    const TABLE: [(&str, &str); 21] = [
        ("àáâãäåāăą", "a"),
        ("çćč", "c"),
        ("ďđ", "d"),
        ("èéêëēėęě", "e"),
        ("ğĝ", "g"),
        ("ĥ", "h"),
        ("ìíîïīįı", "i"),
        ("łĺľ", "l"),
        ("ñńň", "n"),
        ("òóôõöøōő", "o"),
        ("ŕř", "r"),
        ("śšşŝ", "s"),
        ("ß", "ss"),
        ("ťţ", "t"),
        ("ùúûüūůűų", "u"),
        ("ýÿ", "y"),
        ("źżž", "z"),
        ("œ", "oe"),
        ("æ", "ae"),
        ("ŵ", "w"),
        ("ĵ", "j"),
    ];
    TABLE
        .iter()
        .find(|(letters, _)| letters.contains(c))
        .map(|(_, base)| *base)
}

/// Minuscules, lettres latines accentuées ramenées à leur base, ponctuation en espace, espaces réduits.
///
/// Les caractères de contrôle sont retirés et l'entrée est tronquée à `MAX_QUERY_CHARS` caractères après ce retrait. Non couvert : écritures non latines (cyrillique, grec, CJK) et lettres latines hors table (ex. `ð`,
/// `þ`, `ŋ`, lettres vietnamiennes précomposées comme `ạ` ou `ế`) sont seulement mises en minuscules.
pub fn fold(text: &str) -> String {
    fold_up_to(text, MAX_QUERY_CHARS)
}

/// `fold` avec une limite explicite de caractères (les caractères de contrôle, retirés, ne comptent pas).
fn fold_up_to(text: &str, limit: usize) -> String {
    let mut out = String::with_capacity(text.len().min(2 * MAX_QUERY_CHARS));
    let mut pending_space = false;
    let kept = text.chars().filter(|c| !c.is_control()).take(limit);
    for c in kept.flat_map(char::to_lowercase) {
        if DROPPED.contains(&c) || COMBINING_MARKS.contains(&c) {
            continue;
        }
        if c.is_whitespace() || SEPARATORS.contains(&c) {
            pending_space = !out.is_empty();
            continue;
        }
        if pending_space {
            out.push(' ');
            pending_space = false;
        }
        match latin_base(c) {
            Some(base) => out.push_str(base),
            None => out.push(c),
        }
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: u64, names: &[&str]) -> SearchEntry {
        SearchEntry {
            id: ObjectId(id),
            names: names.iter().map(|n| (*n).to_owned()).collect(),
        }
    }

    fn bodies() -> SearchIndex {
        SearchIndex::new(vec![
            entry(3, &["Earth", "Terre"]),
            entry(2, &["Venus", "Vénus"]),
            entry(7, &["Saturn", "Saturne"]),
            entry(11, &["Ceres", "Cérès"]),
        ])
    }

    fn ids(hits: &[SearchHit]) -> Vec<u64> {
        hits.iter().map(|h| h.id.0).collect()
    }

    #[test]
    fn fold_removes_case_and_accents() {
        let cases = [
            ("Cérès", "ceres"),
            ("VÉNUS", "venus"),
            ("Šteins", "steins"),
            ("\u{2bb}Oumuamua", "oumuamua"),
            ("Weiß", "weiss"),
            ("Œdipe", "oedipe"),
            ("433 Eros", "433 eros"),
            ("Ça\tva\u{0}\u{7f}", "cava"),
            ("  Jean-Luc   (P/2) ", "jean luc p 2"),
            ("L’Aigle d'or", "laigle dor"),
            ("Łódź Đ Ø æ", "lodz d o ae"),
            ("İstanbul", "istanbul"),
        ];
        for (input, expected) in cases {
            assert_eq!(fold(input), expected, "{input:?}");
        }
        assert_eq!(fold(&"a".repeat(200)).chars().count(), MAX_QUERY_CHARS);
        assert_eq!(fold("\u{1}\u{2}\u{1b}"), "");
    }

    #[test]
    fn ranking_is_exact_then_prefix_then_word_then_substring() {
        let index = SearchIndex::new(vec![
            entry(1, &["Xeros"]),
            entry(2, &["433 Eros"]),
            entry(3, &["Erosion"]),
            entry(4, &["Eros"]),
            entry(5, &["Erosx"]),
            entry(6, &["Erosa"]),
            entry(0, &["Erosb"]),
        ]);
        let hits = index.query("EROS");
        // Exact (4), préfixes de même longueur par ObjectId (0, 5, 6) puis plus long (3), mot (2), sous-chaîne (1).
        assert_eq!(ids(&hits), vec![4, 0, 5, 6, 3, 2, 1]);
        let kinds: Vec<MatchKind> = hits.iter().map(|h| h.kind).collect();
        assert_eq!(
            kinds,
            vec![
                MatchKind::Exact,
                MatchKind::Prefix,
                MatchKind::Prefix,
                MatchKind::Prefix,
                MatchKind::Prefix,
                MatchKind::WordPrefix,
                MatchKind::Substring
            ]
        );
    }

    #[test]
    fn autocomplete_from_the_first_letters() {
        let index = bodies();
        for q in ["sa", "sat", "SATU"] {
            let hits = index.query(q);
            assert_eq!(ids(&hits), vec![7], "{q}");
        }
        assert_eq!(ids(&index.query("ce")), vec![11]);
        assert_eq!(ids(&index.query("cé")), vec![11]);
        assert_eq!(ids(&index.query("cérès")), vec![11]);
        assert_eq!(index.query("s")[0].id, ObjectId(7), "Saturn(e) avant Venus");
    }

    #[test]
    fn french_and_english_names_give_one_hit_per_object() {
        let index = bodies();
        let hits = index.query("Saturne");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].matched_name, "Saturne");
        assert_eq!(hits[0].kind, MatchKind::Exact);
        let hits = index.query("satur");
        assert_eq!(hits.len(), 1);
        assert_eq!(
            hits[0].matched_name, "Saturn",
            "meilleur nom : le plus court"
        );
        // Un nom de plus : « Terre » et « Earth » contiennent « e » ; une entrée par objet, doublons d'id fusionnés.
        let merged = SearchIndex::new(vec![entry(3, &["Earth"]), entry(3, &["Terre"])]);
        assert_eq!(merged.query("e").len(), 1);
    }

    #[test]
    fn long_indexed_names_are_not_truncated() {
        let (first, second) = (
            format!("{}1", "a".repeat(79)),
            format!("{}2", "a".repeat(79)),
        );
        assert_eq!(first.chars().count(), 80);
        let index = SearchIndex::new(vec![entry(1, &[&first]), entry(2, &[&second])]);
        // Le nom complet du premier : un seul résultat, exact, le bon.
        let hits = index.query(&first);
        assert_eq!(ids(&hits), vec![1], "{hits:?}");
        assert_eq!(hits[0].kind, MatchKind::Exact);
        // La fin du second (sous-chaîne au-delà du 64e caractère du nom) le trouve.
        let hits = index.query(&second[70..]);
        assert_eq!(ids(&hits), vec![2], "{hits:?}");
        // La requête reste bornée : un texte plus long que tout nom ne trouve rien.
        assert!(index.query(&"a".repeat(10_000)).is_empty());
    }

    #[test]
    fn empty_or_blank_queries_return_nothing() {
        let index = bodies();
        for q in ["", " ", "   \t ", "\u{0}\u{1}", "-", "...", "()", "'"] {
            assert!(index.query(q).is_empty(), "{q:?}");
        }
        assert!(SearchIndex::new(Vec::new()).query("a").is_empty());
        // Une entrée sans nom utilisable n'est jamais trouvée.
        let blank = SearchIndex::new(vec![entry(1, &["", "  ", "--"])]);
        assert!(blank.query("a").is_empty());
    }

    #[test]
    fn at_most_eight_hits() {
        let entries: Vec<SearchEntry> = (0..100)
            .map(|i| entry(i, &[&format!("Rock {i}")]))
            .collect();
        let hits = SearchIndex::new(entries).query("rock");
        assert_eq!(hits.len(), MAX_HITS);
        assert_eq!(ids(&hits), (0..8).collect::<Vec<u64>>());
        let long = "a".repeat(10_000);
        assert!(bodies().query(&long).is_empty());
    }

    #[test]
    #[ignore = "mesure en release (plan U1 § 6.1)"]
    fn ten_thousand_entries_answer_quickly() {
        let entries: Vec<SearchEntry> = (0..10_000)
            .map(|i| entry(i, &[&format!("Object {i}"), &format!("Objet numéro {i}")]))
            .collect();
        let index = SearchIndex::new(entries);
        let queries = ["o", "ob", "obj", "numéro 99", "zz", "9"];
        let mut samples_us: Vec<f64> = (0..1_000)
            .map(|n| {
                let q = queries[n % queries.len()];
                let start = std::time::Instant::now();
                let hits = index.query(q);
                let elapsed = start.elapsed().as_secs_f64() * 1.0e6;
                std::hint::black_box(hits);
                elapsed
            })
            .collect();
        samples_us.sort_by(f64::total_cmp);
        let median_us = samples_us[samples_us.len() / 2];
        eprintln!(
            "s6 : médiane = {median_us:.1} us, p99 = {:.1} us, max = {:.1} us",
            samples_us[989], samples_us[999]
        );
        assert!(median_us < 1000.0, "médiane {median_us} us");
    }
}
