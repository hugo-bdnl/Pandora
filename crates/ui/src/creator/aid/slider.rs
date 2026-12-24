//! Curseur logarithmique du § 4 : `valeur = min × (max/min)^s`, `s` de 0 à 1.

/// Position d'une valeur ; hors des bornes : en butée, la valeur n'est pas touchée.
pub fn position(value: f64, (min, max): (f64, f64)) -> f64 {
    if value.is_nan() || value <= min {
        0.0
    } else if value >= max {
        1.0
    } else {
        (value / min).ln() / (max / min).ln()
    }
}

/// Valeur d'une position, à trois chiffres significatifs, toujours dans les bornes.
pub fn value(position: f64, (min, max): (f64, f64)) -> f64 {
    let raw = min * (max / min).powf(position.clamp(0.0, 1.0));
    format!("{raw:.2e}")
        .parse::<f64>()
        .unwrap_or(raw)
        .clamp(min, max)
}
