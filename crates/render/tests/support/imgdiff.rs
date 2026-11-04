//! Métrique de différence d'image du test CA-60 : écart absolu par pixel en sRGB 8 bits (maximum des canaux R, G, B ;
//! l'alpha est ignoré), résumé par l'erreur absolue moyenne, le centile 99, la fraction de pixels au-delà d'un seuil et
//! le maximum.

pub struct DiffStats {
    /// Erreur absolue moyenne sur les canaux R, G, B (niveaux 8 bits).
    pub mae: f64,
    /// Centile 99 de l'écart par pixel (maximum des trois canaux).
    pub p99: u8,
    /// Fraction de pixels dont l'écart par pixel dépasse `PIXEL_STEP` niveaux.
    pub frac_over: f64,
    pub max: u8,
}

/// Écart par pixel au-delà duquel un pixel compte comme « différent » (niveaux 8 bits sRGB).
pub const PIXEL_STEP: u8 = 8;

pub fn diff(a: &[u8], b: &[u8]) -> DiffStats {
    assert_eq!(a.len(), b.len(), "images de tailles différentes");
    assert_eq!(a.len() % 4, 0);
    let n = a.len() / 4;
    let mut hist = [0u64; 256];
    let mut sum = 0u64;
    for (pa, pb) in a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0) {
        let mut m = 0u8;
        for c in 0..3 {
            let d = pa[c].abs_diff(pb[c]);
            sum += u64::from(d);
            m = m.max(d);
        }
        hist[usize::from(m)] += 1;
    }
    // Rang du centile 99 : ceil(0,99 n).
    let rank = (99 * n as u64).div_ceil(100);
    let mut acc = 0;
    let mut p99 = 0u8;
    for (level, &count) in hist.iter().enumerate() {
        acc += count;
        if acc >= rank {
            p99 = level as u8;
            break;
        }
    }
    let over: u64 = hist[usize::from(PIXEL_STEP) + 1..].iter().sum();
    DiffStats {
        mae: sum as f64 / (3 * n) as f64,
        p99,
        frac_over: over as f64 / n as f64,
        max: hist.iter().rposition(|&c| c > 0).unwrap_or(0) as u8,
    }
}
