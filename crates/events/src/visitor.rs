//! Grandeurs d'un visiteur interstellaire RÉEL (lot A5a d'E2.2a, EF-38), portées par son objet : le monde en tire la
//! force non gravitationnelle, la fiche les affiche (TX-55, TX-57, TX-64). Leur présence fait d'un astre un visiteur
//! réel ; une partie enregistrée avant E2.2a n'en a aucun.

use pandora_model::{Object, PropertyKey, Unit};

pub const NONGRAV_A1: &str = "nongrav_a1_au_per_d2";
pub const NONGRAV_A2: &str = "nongrav_a2_au_per_d2";
pub const NONGRAV_A3: &str = "nongrav_a3_au_per_d2";
pub const NONGRAV_SIGMA_A1: &str = "nongrav_sigma_a1_au_per_d2";
pub const NONGRAV_SIGMA_A2: &str = "nongrav_sigma_a2_au_per_d2";
pub const NONGRAV_SIGMA_A3: &str = "nongrav_sigma_a3_au_per_d2";
pub const NONGRAV_DT: &str = "nongrav_dt_d";
pub const NONGRAV_ALN: &str = "nongrav_aln";
pub const NONGRAV_NM: &str = "nongrav_nm";
pub const NONGRAV_NN: &str = "nongrav_nn";
pub const NONGRAV_NK: &str = "nongrav_nk";
pub const NONGRAV_R0: &str = "nongrav_r0_au";
/// Numéro et date de la solution d'orbite du JPL.
pub const SOLUTION_NUMBER: &str = "solution_number";
pub const SOLUTION_DATE: &str = "solution_date_tdb_s";
/// Arc observé.
pub const OBSERVED_FIRST: &str = "observed_first_tdb_s";
pub const OBSERVED_LAST: &str = "observed_last_tdb_s";
/// Passage au plus près du Soleil.
pub const PASSAGE_TIME: &str = "passage_tdb_s";
pub const PASSAGE_DISTANCE: &str = "passage_distance_m";
/// Taux `s` de l'incertitude affichée, m par année julienne depuis le passage.
pub const UNCERTAINTY_RATE: &str = "uncertainty_rate_m_per_year";

/// Toutes les grandeurs, avec leur unité (les unités du JPL sont dans le nom de la clé).
pub const VISITOR_PROPERTIES: [(&str, Unit); 19] = [
    (NONGRAV_A1, Unit::Dimensionless),
    (NONGRAV_A2, Unit::Dimensionless),
    (NONGRAV_A3, Unit::Dimensionless),
    (NONGRAV_SIGMA_A1, Unit::Dimensionless),
    (NONGRAV_SIGMA_A2, Unit::Dimensionless),
    (NONGRAV_SIGMA_A3, Unit::Dimensionless),
    (NONGRAV_DT, Unit::Dimensionless),
    (NONGRAV_ALN, Unit::Dimensionless),
    (NONGRAV_NM, Unit::Dimensionless),
    (NONGRAV_NN, Unit::Dimensionless),
    (NONGRAV_NK, Unit::Dimensionless),
    (NONGRAV_R0, Unit::Dimensionless),
    (SOLUTION_NUMBER, Unit::Dimensionless),
    (SOLUTION_DATE, Unit::S),
    (OBSERVED_FIRST, Unit::S),
    (OBSERVED_LAST, Unit::S),
    (PASSAGE_TIME, Unit::S),
    (PASSAGE_DISTANCE, Unit::M),
    (UNCERTAINTY_RATE, Unit::Dimensionless),
];

/// Vrai pour un visiteur interstellaire réel.
pub fn is_real_visitor(object: &Object) -> bool {
    object
        .properties
        .contains_key(&PropertyKey::new(NONGRAV_A1))
}
