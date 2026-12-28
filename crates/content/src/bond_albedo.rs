//! Albédos de Bond des corps réels, pour la température du rapport de système (EF-66).
//!
//! Source : `docs/physics/creation-astres.md` § 3.1 (valeurs lues le 2026-12-28 ; incertitudes et réserves y sont).
//! Choix de source : une valeur bolométrique d'abord, puis la plus récente. Lecture seule : ces valeurs ne sont ni dans
//! `data/` ni dans le magasin, et ne changent ni état, ni hachage, ni rendu. Corps absent : aucune valeur.

/// `(identifiant Horizons, albédo de Bond)`.
const BOND_ALBEDOS: [(&str, f64); 29] = [
    // Mercure : Mallama 2017, arXiv:1703.02670.
    ("199", 0.088),
    // Vénus : Haus et al. 2016, doi:10.1016/j.icarus.2016.02.048.
    ("299", 0.76),
    // Terre : NSSDC, fiche du 2024-11-15.
    ("399", 0.294),
    // Lune : NSSDC, fiche du 2024-01-11 (mal fixé).
    ("301", 0.11),
    // Mars : Creecy et al. 2022, doi:10.1073/pnas.2121084119.
    ("499", 0.241),
    ("4", 0.241),
    // Jupiter : Li et al. 2018, doi:10.1038/s41467-018-06107-2.
    ("599", 0.503),
    ("5", 0.503),
    // Saturne : Wang et al. 2024, doi:10.1038/s41467-024-48969-9.
    ("699", 0.41),
    ("6", 0.41),
    // Uranus : Irwin et al. 2025, arXiv:2502.18971.
    ("799", 0.349),
    ("7", 0.349),
    // Neptune : Pearl, Conrath 1991 (NTRS 19920029279).
    ("899", 0.290),
    ("8", 0.290),
    // Pluton : Verbiscer et al. 2022, doi:10.3847/PSJ/ac63a6, Table 18.
    ("999", 0.41),
    ("9", 0.41),
    // Charon : Buratti et al. 2019, doi:10.3847/2041-8213/ab0bff.
    ("901", 0.29),
    // Cérès : Li et al. 2019, arXiv:1812.08361.
    ("1;", 0.037),
    // Io : Simonelli et al. 2001, doi:10.1029/2000JE001350.
    ("501", 0.52),
    // Europe : Lange et al. 2026, arXiv:2604.14374.
    ("502", 0.64),
    // Ganymède et Callisto : Squyres, Veverka 1982, doi:10.1016/0019-1035(82)90172-5.
    ("503", 0.35),
    ("504", 0.11),
    // Titan : Creecy et al. 2021, doi:10.1029/2021GL095356.
    ("606", 0.26),
    // Lunes d'Uranus : Karkoschka 2001, doi:10.1006/icar.2001.6596, Table VII lue dans arXiv:2006.09795.
    ("705", 0.200),
    ("701", 0.230),
    ("702", 0.100),
    ("703", 0.170),
    ("704", 0.140),
    // Triton : Hillier et al. 1991, doi:10.1029/91JA01736.
    ("801", 0.85),
];

/// Albédo de Bond du corps réel `horizons_id` ; `None` : hors de la table.
pub fn of(horizons_id: &str) -> Option<f64> {
    BOND_ALBEDOS
        .iter()
        .find(|(id, _)| *id == horizons_id)
        .map(|(_, a)| *a)
}
