//! Ordres de visite : `forward`, `reverse`, `shuffle:<graine>` (Fisher-Yates sur SplitMix64). Lot P1, porté.

use crate::generator::{GOLDEN_GAMMA, mix};

/// Ordre de visite des objets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisitOrder {
    Forward,
    Reverse,
    Shuffle(u64),
}

impl VisitOrder {
    /// Permutation des `n` emplacements (numérotés région-majeur : `region × per_region + index`) dans l'ordre
    /// de visite.
    ///
    /// `Shuffle(s)` : Fisher-Yates descendant. Flux SplitMix64 d'état initial `s` (`état += GOLDEN_GAMMA`,
    /// sortie `mix(état)`) ; pour `i` de `n-1` à `1` : `j = sortie % (i+1)`, échange des éléments `i` et `j` de
    /// la liste `[0, 1, …, n-1]`. Un tirage par `i`, dans cet ordre exact (à reproduire à l'identique en C++).
    pub fn indices(self, n: u64) -> Vec<u64> {
        match self {
            Self::Forward => (0..n).collect(),
            Self::Reverse => (0..n).rev().collect(),
            Self::Shuffle(seed) => {
                let mut perm: Vec<u64> = (0..n).collect();
                let mut state = seed;
                for i in (1..n).rev() {
                    state = state.wrapping_add(GOLDEN_GAMMA);
                    let j = mix(state) % (i + 1);
                    perm.swap(i as usize, j as usize);
                }
                perm
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shuffle_is_a_permutation() {
        let mut p = VisitOrder::Shuffle(7).indices(1000);
        p.sort_unstable();
        assert!(p.iter().copied().eq(0..1000));
    }
}
