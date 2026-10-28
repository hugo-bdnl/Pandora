//! Calendrier grégorien proleptique des nœuds de la grille journalière (00:00 TDB), sans dépendance.

const DAY_S: i64 = 86_400;
/// J2000 (JD 2451545,0) est le 2000-01-01 à 12:00 TDB : minuit est 12 h avant.
const HALF_DAY_S: i64 = 43_200;
/// Jours entre 1970-01-01 et 2000-01-01 (calendrier civil).
const DAYS_1970_TO_2000: i64 = 10_957;

/// Nombre de jours depuis 1970-01-01 du jour civil (algorithme de H. Hinnant, `days_from_civil`).
pub fn days_from_civil(year: i32, month: u32, day: u32) -> i64 {
    let y = i64::from(year) - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (i64::from(month) + 9) % 12;
    let doy = (153 * mp + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Année civile du jour numéroté `z` depuis 1970-01-01 (`civil_from_days`).
pub fn year_from_days(z: i64) -> i32 {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month_is_jan_or_feb = mp >= 10;
    (yoe + era * 400 + i64::from(month_is_jan_or_feb)) as i32
}

/// Secondes TDB depuis J2000 du 1er janvier `year` à 00:00 TDB.
pub fn jan_1_tdb_s(year: i32) -> f64 {
    ((days_from_civil(year, 1, 1) - DAYS_1970_TO_2000) * DAY_S - HALF_DAY_S) as f64
}

/// Nombre de jours de l'année civile `year`.
pub fn days_in_year(year: i32) -> usize {
    (days_from_civil(year + 1, 1, 1) - days_from_civil(year, 1, 1)) as usize
}

/// Année civile contenant l'instant `t_tdb_s` (secondes TDB depuis J2000), jours de 86 400 s à partir de minuit TDB.
pub fn year_of_tdb_s(t_tdb_s: f64) -> i32 {
    let days_since_2000 = ((t_tdb_s + HALF_DAY_S as f64) / DAY_S as f64).floor() as i64;
    year_from_days(days_since_2000 + DAYS_1970_TO_2000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jan_1_matches_the_julian_days_of_validation_md() {
        // JD 2442778,5 (1976-01-01) et JD 2461041,5 (2026-01-01), (JD - 2451545) * 86400.
        assert_eq!(jan_1_tdb_s(1976), -757_425_600.0);
        assert_eq!(jan_1_tdb_s(2026), (2_461_041.5 - 2_451_545.0) * 86_400.0);
        assert_eq!(jan_1_tdb_s(2077) - 86_400.0, 2_429_870_400.0);
    }

    #[test]
    fn years_and_leap_years() {
        assert_eq!(days_in_year(1976), 366);
        assert_eq!(days_in_year(2026), 365);
        assert_eq!(days_in_year(2076), 366);
        assert_eq!(days_in_year(2000), 366);
        assert_eq!((1976..=2076).map(days_in_year).sum::<usize>(), 36_891);
    }

    #[test]
    fn year_of_instant_switches_at_midnight_tdb() {
        assert_eq!(year_of_tdb_s(jan_1_tdb_s(1976)), 1976);
        assert_eq!(year_of_tdb_s(jan_1_tdb_s(2026) - 1.0), 2025);
        assert_eq!(year_of_tdb_s(jan_1_tdb_s(2026)), 2026);
        assert_eq!(year_of_tdb_s(2_429_870_400.0), 2076);
    }
}
