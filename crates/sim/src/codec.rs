//! Codecs binaires des états de reprise (ADR-0027 point 3, plan U4 A-42, lot U4h).
//!
//! Écrits à la main, sans `serde` : `sim` n'a pas cette dépendance et la disposition ne doit dépendre d'aucune
//! structure interne d'une bibliothèque. Règles d'écriture (ADR-0027 point 3) :
//! - les `f64` sont écrits octet pour octet (`to_le_bytes`, bits LE) : `-0,0`, sous-normaux et toute charge utile sont
//!   conservés ; à la lecture, une valeur non finie est refusée (un état de reprise est toujours fini) ;
//! - les entiers (effectifs, indices, compteurs, étiquettes) sont des `u64` LE, quelle que soit leur largeur en mémoire ;
//! - les booléens sont un octet, 0 ou 1 (toute autre valeur est refusée) ;
//! - un `Option` est un octet 0 ou 1, suivi de la valeur si 1 ;
//! - aucune valeur par défaut : un champ manquant est un refus ; des octets de reste sont un refus.
//!
//! Lecture bornée ([`ByteReader`]) : jamais de panique, jamais d'allocation fondée sur un effectif non vérifié. Un
//! effectif n'est accepté que si `effectif x taille minimale d'un élément` tient dans les octets restants
//! ([`ByteReader::count`]) : la mémoire allouée est donc bornée par la longueur de l'entrée.
//!
//! Chaque type porte un nom de codec et une version ([`StateCodec::CODEC`], [`StateCodec::VERSION`]) que le
//! conteneur de partie (`pandora_scenario::save`) consigne dans l'en-tête. Toute modification de disposition exige
//! d'augmenter `VERSION` ; le test `the_layout_is_pinned` échoue sinon.

use crate::state::SimError;

/// Plus grand nombre de corps massifs d'une région (état de reprise IAS15 décodé, ajouts d'événements) : 512, soit la scène
/// `bench` de 300 corps, la plus grande mesurée au budget de rejeu de 25 M d'unités (R29, ADR-0027, `nbody_replay.rs`, refus en
/// 4,8 s), avec une marge de 1,7, et près de 20 fois les 26 corps d'E1.2 (forces en O(N²), ENF-05).
pub const MAX_MASSIVE_BODIES: usize = 512;

fn invalid(what: impl Into<String>) -> SimError {
    SimError::Invalid(what.into())
}

/// Lecteur borné d'une tranche d'octets : position interne, aucune panique, chaque lecture vérifie les octets restants.
#[derive(Debug, Clone)]
pub struct ByteReader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> ByteReader<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    /// Octets non lus.
    pub fn remaining(&self) -> usize {
        self.bytes.len() - self.pos
    }

    fn take(&mut self, n: usize, what: &str) -> Result<&'a [u8], SimError> {
        if n > self.remaining() {
            return Err(invalid(format!("{what} : données tronquées")));
        }
        let slice = &self.bytes[self.pos..self.pos + n];
        self.pos += n;
        Ok(slice)
    }

    pub fn u8(&mut self, what: &str) -> Result<u8, SimError> {
        Ok(self.take(1, what)?[0])
    }

    /// Un octet, 0 ou 1.
    pub fn bool(&mut self, what: &str) -> Result<bool, SimError> {
        match self.u8(what)? {
            0 => Ok(false),
            1 => Ok(true),
            other => Err(invalid(format!("{what} : booléen {other} (0 ou 1 exigé)"))),
        }
    }

    pub fn u64(&mut self, what: &str) -> Result<u64, SimError> {
        let raw = self.take(8, what)?;
        Ok(u64::from_le_bytes(raw.try_into().map_err(|_| {
            invalid(format!("{what} : données tronquées"))
        })?))
    }

    /// Un `u64` qui doit tenir dans un `usize` (indice).
    pub fn index(&mut self, what: &str) -> Result<usize, SimError> {
        usize::try_from(self.u64(what)?).map_err(|_| invalid(format!("{what} : indice trop grand")))
    }

    /// Un `u64` qui doit tenir dans un `u32`.
    pub fn u32(&mut self, what: &str) -> Result<u32, SimError> {
        u32::try_from(self.u64(what)?).map_err(|_| invalid(format!("{what} : valeur hors de u32")))
    }

    /// Un `f64` fini, lu octet pour octet.
    pub fn f64(&mut self, what: &str) -> Result<f64, SimError> {
        let raw = self.take(8, what)?;
        let value = f64::from_le_bytes(
            raw.try_into()
                .map_err(|_| invalid(format!("{what} : données tronquées")))?,
        );
        if value.is_finite() {
            Ok(value)
        } else {
            Err(invalid(format!("{what} : valeur non finie")))
        }
    }

    /// `N` `f64` finis consécutifs.
    pub fn f64_array<const N: usize>(&mut self, what: &str) -> Result<[f64; N], SimError> {
        let mut out = [0.0; N];
        for slot in &mut out {
            *slot = self.f64(what)?;
        }
        Ok(out)
    }

    /// `n` `f64` finis consécutifs. Les octets nécessaires sont vérifiés avant toute allocation.
    pub fn f64_vec(&mut self, n: usize, what: &str) -> Result<Vec<f64>, SimError> {
        if n.checked_mul(8)
            .is_none_or(|bytes| bytes > self.remaining())
        {
            return Err(invalid(format!("{what} : données tronquées")));
        }
        (0..n).map(|_| self.f64(what)).collect()
    }

    /// Un effectif (`u64`) d'éléments d'au moins `min_item_bytes` octets chacun : refusé si les éléments ne tiennent pas
    /// dans les octets restants. Borne la mémoire allouée par la longueur de l'entrée.
    pub fn count(&mut self, min_item_bytes: usize, what: &str) -> Result<usize, SimError> {
        let n = self.index(what)?;
        let needed = n.checked_mul(min_item_bytes.max(1));
        if needed.is_none_or(|bytes| bytes > self.remaining()) {
            return Err(invalid(format!(
                "{what} : effectif {n} supérieur aux données restantes"
            )));
        }
        Ok(n)
    }

    /// Refuse des octets de reste.
    pub fn finish(&self) -> Result<(), SimError> {
        if self.remaining() == 0 {
            Ok(())
        } else {
            Err(invalid(format!(
                "{} octets de reste après l'état décodé",
                self.remaining()
            )))
        }
    }
}

pub fn put_u8(out: &mut Vec<u8>, value: u8) {
    out.push(value);
}

pub fn put_bool(out: &mut Vec<u8>, value: bool) {
    out.push(u8::from(value));
}

pub fn put_u64(out: &mut Vec<u8>, value: u64) {
    out.extend_from_slice(&value.to_le_bytes());
}

/// Un effectif ou un indice, écrit en `u64`.
pub fn put_usize(out: &mut Vec<u8>, value: usize) {
    put_u64(out, value as u64);
}

/// Un `f64`, bits LE (aucune normalisation : `-0,0` et sous-normaux sont conservés).
pub fn put_f64(out: &mut Vec<u8>, value: f64) {
    out.extend_from_slice(&value.to_le_bytes());
}

/// Les `f64` de `values`, sans effectif.
pub fn put_f64s(out: &mut Vec<u8>, values: &[f64]) {
    out.reserve(values.len() * 8);
    for &value in values {
        put_f64(out, value);
    }
}

/// Codec d'un état de reprise : nom et version consignés dans l'en-tête de la partie, écriture et lecture explicites.
pub trait StateCodec: Sized {
    /// Nom stable du codec.
    const CODEC: &'static str;
    /// Version de la disposition ; à augmenter à toute modification de l'encodage.
    const VERSION: u32;

    /// Ajoute l'encodage de `self` à `out`.
    fn encode(&self, out: &mut Vec<u8>);

    /// Lit un état. Refuse toute valeur non finie, tout indicateur hors de 0 et 1 et tout effectif que les octets
    /// restants ne peuvent porter.
    ///
    /// # Errors
    /// `SimError::Invalid` : données tronquées, valeur refusée.
    fn decode(r: &mut ByteReader<'_>) -> Result<Self, SimError>;

    /// L'encodage de `self` dans un nouveau tampon.
    fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        self.encode(&mut out);
        out
    }

    /// Décode `bytes` en entier : des octets de reste sont refusés.
    ///
    /// # Errors
    /// Celles de [`Self::decode`], plus les octets de reste.
    fn from_bytes(bytes: &[u8]) -> Result<Self, SimError> {
        let mut reader = ByteReader::new(bytes);
        let value = Self::decode(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reader_never_reads_past_the_end() {
        let mut r = ByteReader::new(&[1, 2, 3]);
        assert!(r.u64("x").is_err());
        assert_eq!(r.u8("x"), Ok(1));
        assert_eq!(r.remaining(), 2);
        assert!(r.finish().is_err());
    }

    #[test]
    fn a_count_must_fit_in_the_remaining_bytes() {
        let mut bytes = Vec::new();
        put_u64(&mut bytes, u64::MAX);
        assert!(ByteReader::new(&bytes).count(1, "n").is_err());
        let mut bytes = Vec::new();
        put_u64(&mut bytes, 3);
        bytes.extend_from_slice(&[0; 5]);
        assert!(ByteReader::new(&bytes).count(2, "n").is_err());
        assert_eq!(ByteReader::new(&bytes).count(1, "n"), Ok(3));
    }
}
