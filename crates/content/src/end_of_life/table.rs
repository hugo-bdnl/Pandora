//! Table d'EVA § 1.2 ([H00], Z = 0,02), embarquée telle quelle : `(M0, M_f, M_CO, R_max)` en M☉ et R☉, interpolation
//! linéaire en `M0`.

/// Borne haute des ajustements de [H00], M☉ : au-delà, « extrapolé ».
pub const DOMAIN_MAX_SOLAR: f64 = 50.0;
/// Dernière ligne de la table, M☉ : au-delà, ses valeurs (convention).
pub const TABLE_MAX_SOLAR: f64 = 100.0;

/// Une ligne de la table, ou son interpolation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Row {
    pub final_solar: f64,
    pub core_co_solar: f64,
    pub max_radius_solar: f64,
}

#[rustfmt::skip]
#[allow(clippy::approx_constant)] // 6,280 : une masse de la table, pas 2π.
const TABLE: [(f64, f64, f64, f64); 45] = [
    (8.2033, 7.611, 1.440, 676.0),
    (8.3, 7.917, 1.440, 528.0),
    (8.5, 8.095, 1.456, 513.0),
    (9.0, 8.502, 1.590, 597.0),
    (10.0, 9.301, 1.867, 766.0),
    (11.0, 10.069, 2.153, 925.0),
    (12.0, 10.806, 2.445, 1064.0),
    (13.2, 11.654, 2.802, 1195.0),
    (13.3, 9.684, 2.832, 1316.0),
    (14.0, 9.835, 3.043, 1391.0),
    (15.0, 9.780, 3.348, 1489.0),
    (16.0, 9.577, 3.657, 1566.0),
    (17.0, 9.500, 3.968, 1604.0),
    (18.0, 9.554, 4.282, 1603.0),
    (19.0, 9.742, 4.598, 1568.0),
    (19.4, 9.811, 4.728, 1551.0),
    (20.0, 8.443, 5.008, 1746.0),
    (20.5, 7.198, 5.251, 1939.0),
    (21.0, 7.283, 5.502, 2005.0),
    (21.9, 7.599, 5.978, 2106.0),
    (22.0, 7.639, 5.555, 1413.0),
    (23.0, 8.054, 5.875, 1442.0),
    (24.0, 8.469, 6.196, 1493.0),
    (24.1, 8.197, 6.215, 1498.0),
    (25.0, 8.279, 6.280, 1542.0),
    (26.0, 8.379, 6.360, 1589.0),
    (28.0, 8.598, 6.535, 1678.0),
    (30.0, 8.827, 6.718, 1762.0),
    (32.0, 9.055, 6.900, 1841.0),
    (34.0, 9.269, 7.071, 1915.0),
    (36.0, 9.467, 7.230, 1984.0),
    (40.0, 9.823, 7.517, 2114.0),
    (45.0, 10.202, 7.822, 2258.0),
    (48.0, 10.409, 7.983, 2337.0),
    (50.0, 9.468, 7.231, 2362.0),
    (51.0, 9.054, 6.899, 2369.0),
    (52.0, 8.604, 6.539, 719.0),
    (54.0, 8.760, 6.664, 445.0),
    (57.0, 8.989, 6.847, 366.0),
    (60.0, 9.200, 7.017, 328.0),
    (65.0, 9.514, 7.268, 290.0),
    (70.0, 9.786, 7.487, 266.0),
    (80.0, 10.228, 7.843, 235.0),
    (90.0, 10.587, 8.120, 215.0),
    (100.0, 10.877, 8.341, 202.0),
];

/// Valeurs à `mass_solar`, bornées à la première et à la dernière ligne.
pub fn table_at(mass_solar: f64) -> Row {
    let row = |(_, final_solar, core_co_solar, max_radius_solar): (f64, f64, f64, f64)| Row {
        final_solar,
        core_co_solar,
        max_radius_solar,
    };
    let above = TABLE.partition_point(|r| r.0 <= mass_solar);
    if above == 0 {
        return row(TABLE[0]);
    }
    if above == TABLE.len() {
        return row(TABLE[above - 1]);
    }
    let (lo, hi) = (TABLE[above - 1], TABLE[above]);
    let w = (mass_solar - lo.0) / (hi.0 - lo.0);
    let mix = |a: f64, b: f64| a + w * (b - a);
    Row {
        final_solar: mix(lo.1, hi.1),
        core_co_solar: mix(lo.2, hi.2),
        max_radius_solar: mix(lo.3, hi.3),
    }
}
