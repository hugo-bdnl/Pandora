//! Temps : UTC <-> TDB, horloge de simulation (ENF-11, EF-05 à EF-07), lot P4.
//!
//! Le noyau ne connaît que le TDB (secondes depuis J2000 TDB, ADR-0003). La conversion depuis l'UTC saisi par
//! l'utilisateur se fait ici, à la frontière, par la chaîne documentée dans `docs/physics/README.md` § Échelles de temps :
//!
//! 1. UTC -> TAI : `TAI = UTC + ΔAT`, ΔAT lu dans [`LEAP_SECONDS`] (NAIF `naif0012.tls`, IERS `Leap_Second.dat`) ;
//! 2. TAI -> TT : `TT = TAI + 32,184 s` (exact, IERS Conventions 2010, TN 36 § 10.1) ;
//! 3. TT -> TDB : série de Kaplan 2005 (USNO Circular 179, éq. 2.6), erreur <= 10 µs de 1600 à 2200 (`TOL-30` = 20 µs).
//!
//! Les fonctions transcendantes passent par `pandora_sim::det_math` (D3). Aucune horloge n'est lue ici : [`SimClock`]
//! reçoit l'heure murale en paramètre (horloge injectée, testable) ; seul l'hôte (`host.rs`) lit `Instant`.

use std::fmt;

use pandora_data::calendar::days_from_civil;
use pandora_sim::constants::JULIAN_YEAR_S;
use pandora_sim::det_math;

use crate::error::WorldError;

/// Date et heure UTC du calendrier grégorien proleptique. `second` est dans [0 ; 61[ : 60 désigne la seconde
/// intercalaire (23:59:60 du dernier jour d'un saut).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UtcDateTime {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: f64,
}

/// Erreur de temps. Clés i18n : `time-invalid-date`, `time-before-leap-table`, `time-invalid-warp`.
#[derive(Debug, Clone, PartialEq)]
pub enum TimeError {
    /// Date inexistante. `reason` : `year`, `month`, `day`, `hour`, `minute`, `second` (hors [0 ; 61[ ou non finie),
    /// `leap-second` (seconde 60 un jour sans seconde intercalaire), `not-finite` (instant TDB non fini).
    InvalidDate { reason: &'static str },
    /// Avant 1972-01-01 : l'UTC « élastique » n'a pas de table de secondes intercalaires.
    BeforeLeapTable { year: i32 },
    /// Facteur de temps hors de [`WARP_MIN_S_PER_S`] ; [`WARP_MAX_S_PER_S`] (EF-06 : de 1 s/s, sens avant).
    InvalidWarp { s_per_s: f64 },
}

impl fmt::Display for TimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for TimeError {}

impl TimeError {
    /// Clé i18n du message.
    pub fn message_key(&self) -> &'static str {
        match self {
            Self::InvalidDate { .. } => "time-invalid-date",
            Self::BeforeLeapTable { .. } => "time-before-leap-table",
            Self::InvalidWarp { .. } => "time-invalid-warp",
        }
    }

    /// Arguments du message : `reason` ; `year` ; `s_per_s`, `min_s_per_s`, `max_s_per_s`.
    pub fn message_args(&self) -> Vec<(String, String)> {
        match self {
            Self::InvalidDate { reason } => vec![("reason".to_owned(), (*reason).to_owned())],
            Self::BeforeLeapTable { year } => vec![("year".to_owned(), year.to_string())],
            Self::InvalidWarp { s_per_s } => vec![
                ("s_per_s".to_owned(), format!("{s_per_s:e}")),
                ("min_s_per_s".to_owned(), format!("{WARP_MIN_S_PER_S:e}")),
                ("max_s_per_s".to_owned(), format!("{WARP_MAX_S_PER_S:e}")),
            ],
        }
    }
}

// ------------------------------------------------------------------------------------------------ Plage et facteur

/// Plage des dates de DÉPART (D42, EF-01, EF-07 ; ADR-0033 § 2) : date de départ, « Aller à une date », origine d'une partie
/// ou d'un scénario. 1976-01-01 00:00 TDB à 2076-12-31 00:00 TDB, bornes incluses (`data/`, grilles Horizons).
pub use pandora_data::{T0_MAX_TDB_S, T0_MIN_TDB_S};
/// Fin de la SIMULATION (ADR-0033 § 2, D178) : `T0_MAX_TDB_S` + 10 000 années juliennes, soit 318 005 870 400 s
/// (12077-03-16), borne incluse. Horloge, avance, événements, retour arrière, date présentée d'une partie ou d'un scénario.
pub const SIM_MAX_TDB_S: f64 = T0_MAX_TDB_S + 10_000.0 * JULIAN_YEAR_S;
/// Facteur de temps minimal (EF-06) : 1 s simulée par seconde réelle.
pub const WARP_MIN_S_PER_S: f64 = 1.0;
/// Facteur de temps maximal : la plage de départ entière en une seconde réelle, soit ≈ 101 ans/s, au-dessus du 1 an/s exigé
/// par EF-06. Reste liée à la plage de départ : les vitesses admises dans un fichier ne changent pas (ADR-0033 § 6).
pub const WARP_MAX_S_PER_S: f64 = T0_MAX_TDB_S - T0_MIN_TDB_S;

/// Refuse une date de départ ou de saut non finie ou hors de la plage de départ (EF-07). Rend l'instant s'il est valide.
///
/// # Errors
/// `WorldError::OutOfRange(t)` (clé `world-out-of-range`).
pub fn check_start_range_tdb_s(t_tdb_s: f64) -> Result<f64, WorldError> {
    check_between(t_tdb_s, T0_MAX_TDB_S)
}

/// Refuse un instant simulé non fini, avant `T0_MIN_TDB_S` ou après [`SIM_MAX_TDB_S`]. Rend l'instant s'il est valide.
///
/// # Errors
/// `WorldError::OutOfRange(t)` (clé `world-out-of-range`).
pub fn check_sim_range_tdb_s(t_tdb_s: f64) -> Result<f64, WorldError> {
    check_between(t_tdb_s, SIM_MAX_TDB_S)
}

fn check_between(t_tdb_s: f64, max_tdb_s: f64) -> Result<f64, WorldError> {
    if t_tdb_s.is_finite() && (T0_MIN_TDB_S..=max_tdb_s).contains(&t_tdb_s) {
        Ok(t_tdb_s)
    } else {
        Err(WorldError::OutOfRange(t_tdb_s))
    }
}

// ------------------------------------------------------------------------------------------------ Secondes intercalaires

/// Une ligne de la table TAI - UTC : `tai_minus_utc_s` est en vigueur à partir de 00:00:00 UTC de la date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeapSecond {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    /// ΔAT = TAI - UTC, secondes SI entières.
    pub tai_minus_utc_s: i32,
    /// Source de l'entrée (ENF-12).
    pub source: &'static str,
}

/// Source de la table : NAIF LSK `naif0012.tls` (DELTET/DELTA_AT, consulté le 2026-11-03) recoupé avec IERS
/// `Leap_Second.dat` (Bulletin C 72, consulté le 2026-11-03).
const SOURCE: &str = "NAIF naif0012.tls DELTET/DELTA_AT (https://naif.jpl.nasa.gov/pub/naif/generic_kernels/lsk/naif0012.tls) ; \
IERS Leap_Second.dat, Bulletin C 72 (https://hpiers.obspm.fr/iers/bul/bulc/Leap_Second.dat)";

const fn leap(year: i32, month: u8, day: u8, tai_minus_utc_s: i32) -> LeapSecond {
    LeapSecond {
        year,
        month,
        day,
        tai_minus_utc_s,
        source: SOURCE,
    }
}

/// Secondes intercalaires depuis 1972 (28 entrées, de 10 s à 37 s). Après la dernière entrée (2017-01-01, 37 s), ΔAT
/// est extrapolé à 37 s « jusqu'à nouvel ordre » (IERS Bulletin C 72 : pas de seconde intercalaire fin 2026) ; une
/// seconde intercalaire future est imprévisible, l'UTC futur est donc « extrapolé ».
pub const LEAP_SECONDS: &[LeapSecond] = &[
    leap(1972, 1, 1, 10),
    leap(1972, 7, 1, 11),
    leap(1973, 1, 1, 12),
    leap(1974, 1, 1, 13),
    leap(1975, 1, 1, 14),
    leap(1976, 1, 1, 15),
    leap(1977, 1, 1, 16),
    leap(1978, 1, 1, 17),
    leap(1979, 1, 1, 18),
    leap(1980, 1, 1, 19),
    leap(1981, 7, 1, 20),
    leap(1982, 7, 1, 21),
    leap(1983, 7, 1, 22),
    leap(1985, 7, 1, 23),
    leap(1988, 1, 1, 24),
    leap(1990, 1, 1, 25),
    leap(1991, 1, 1, 26),
    leap(1992, 7, 1, 27),
    leap(1993, 7, 1, 28),
    leap(1994, 7, 1, 29),
    leap(1996, 1, 1, 30),
    leap(1997, 7, 1, 31),
    leap(1999, 1, 1, 32),
    leap(2006, 1, 1, 33),
    leap(2009, 1, 1, 34),
    leap(2012, 7, 1, 35),
    leap(2015, 7, 1, 36),
    leap(2017, 1, 1, 37),
];

/// TT - TAI, secondes (exact ; IERS Conventions 2010, TN 36 § 10.1).
const TT_MINUS_TAI_S: f64 = 32.184;
const DAY_S: i64 = 86_400;
/// Jours entre 1970-01-01 et 2000-01-01.
const DAYS_1970_TO_2000: i64 = 10_957;
/// Secondes entre minuit et midi (J2000 est à 12:00).
const HALF_DAY_S: i64 = 43_200;
/// Dernière année acceptée en saisie : celle de [`SIM_MAX_TDB_S`] (ADR-0033 § 6).
const MAX_YEAR: i32 = 12_077;

/// Secondes depuis J2000 (midi) de 00:00:00 du jour civil, sur l'échelle de l'étiquette calendaire.
fn day_label_s(year: i32, month: u32, day: u32) -> i64 {
    (days_from_civil(year, month, day) - DAYS_1970_TO_2000) * DAY_S - HALF_DAY_S
}

fn entry_label_s(e: &LeapSecond) -> i64 {
    day_label_s(e.year, u32::from(e.month), u32::from(e.day))
}

fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        2 if is_leap_year(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Jour civil du `z`-ième jour depuis 1970-01-01 (algorithme de H. Hinnant, `civil_from_days`).
fn civil_from_days(z: i64) -> (i32, u8, u8) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
    let year = (yoe + era * 400 + i64::from(month <= 2)) as i32;
    (year, month, day)
}

fn invalid(reason: &'static str) -> TimeError {
    TimeError::InvalidDate { reason }
}

/// ΔAT en vigueur le jour civil de l'étiquette `day_label_s`, `None` avant 1972-01-01.
fn delta_at_on_day(day_label: i64) -> Option<i32> {
    LEAP_SECONDS
        .iter()
        .rev()
        .find(|e| entry_label_s(e) <= day_label)
        .map(|e| e.tai_minus_utc_s)
}

/// Vrai si une seconde intercalaire clôt le jour d'étiquette `day_label` (une entrée de la table commence le lendemain).
fn ends_with_leap_second(day_label: i64) -> bool {
    LEAP_SECONDS
        .iter()
        .any(|e| entry_label_s(e) == day_label + DAY_S)
}

fn validate(d: &UtcDateTime) -> Result<(), TimeError> {
    if !(1..=MAX_YEAR).contains(&d.year) {
        return Err(invalid("year"));
    }
    if !(1..=12).contains(&d.month) {
        return Err(invalid("month"));
    }
    if d.day < 1 || d.day > days_in_month(d.year, d.month) {
        return Err(invalid("day"));
    }
    if d.hour > 23 {
        return Err(invalid("hour"));
    }
    if d.minute > 59 {
        return Err(invalid("minute"));
    }
    if !(d.second.is_finite() && (0.0..61.0).contains(&d.second)) {
        return Err(invalid("second"));
    }
    Ok(())
}

// ------------------------------------------------------------------------------------------------ TT <-> TDB

/// `TDB - TT` en secondes pour un TT de `tt_s` secondes depuis J2000 TT (Kaplan 2005, USNO Circular 179, éq. 2.6).
fn tdb_minus_tt_s(tt_s: f64) -> f64 {
    // T : siècles juliens depuis J2000 (JD_TT - 2451545,0) / 36525.
    let t = tt_s / (86_400.0 * 36_525.0);
    0.001_657 * det_math::sin(628.3076 * t + 6.2401)
        + 0.000_022 * det_math::sin(575.3385 * t + 4.2970)
        + 0.000_014 * det_math::sin(1256.6152 * t + 6.1969)
        + 0.000_005 * det_math::sin(606.9777 * t + 4.0212)
        + 0.000_005 * det_math::sin(52.9691 * t + 0.4444)
        + 0.000_002 * det_math::sin(21.3299 * t + 5.5431)
        + 0.000_010 * t * det_math::sin(628.3076 * t + 4.2490)
}

/// UTC -> TDB (secondes depuis J2000 TDB). `TOL-30` : 20 µs contre Horizons (`TDB-UT`).
///
/// # Errors
/// Date inexistante ([`TimeError::InvalidDate`]) ou antérieure à 1972-01-01 ([`TimeError::BeforeLeapTable`]). La plage de
/// simulation n'est pas vérifiée ici (voir [`check_sim_range_tdb_s`]).
pub fn utc_to_tdb_s(utc: &UtcDateTime) -> Result<f64, TimeError> {
    validate(utc)?;
    let day_label = day_label_s(utc.year, u32::from(utc.month), u32::from(utc.day));
    if utc.second >= 60.0
        && !(utc.hour == 23 && utc.minute == 59 && ends_with_leap_second(day_label))
    {
        return Err(invalid("leap-second"));
    }
    let delta_at_s =
        delta_at_on_day(day_label).ok_or(TimeError::BeforeLeapTable { year: utc.year })?;
    // Étiquette UTC en secondes depuis J2000 midi (la seconde 60 déborde sur 00:00:00 du lendemain), puis TAI et TT.
    let label_s =
        day_label as f64 + f64::from(utc.hour) * 3600.0 + f64::from(utc.minute) * 60.0 + utc.second;
    let tt_s = label_s + f64::from(delta_at_s) + TT_MINUS_TAI_S;
    Ok(tt_s + tdb_minus_tt_s(tt_s))
}

/// TDB -> UTC (affichage). Dans une seconde intercalaire, `second` vaut 60 + fraction. Après 2017-01-01, ΔAT = 37 s
/// est extrapolé (UTC « extrapolé »).
///
/// # Errors
/// Instant non fini ou antérieur à la table de 1972.
pub fn tdb_s_to_utc(t_tdb_s: f64) -> Result<UtcDateTime, TimeError> {
    if !t_tdb_s.is_finite() {
        return Err(invalid("not-finite"));
    }
    // TDB -> TT : deux itérations de point fixe (TDB - TT < 2 ms).
    let mut tt_s = t_tdb_s;
    for _ in 0..2 {
        tt_s = t_tdb_s - tdb_minus_tt_s(tt_s);
    }
    let tai_s = tt_s - TT_MINUS_TAI_S;
    // Dernière entrée dont le début, exprimé en TAI, précède l'instant.
    let index = LEAP_SECONDS
        .iter()
        .rposition(|e| (entry_label_s(e) + i64::from(e.tai_minus_utc_s)) as f64 <= tai_s)
        .ok_or(TimeError::BeforeLeapTable { year: 1971 })?;
    let label_s = tai_s - f64::from(LEAP_SECONDS[index].tai_minus_utc_s);
    // Dans la seconde qui précède l'entrée suivante : 23:59:60 du jour d'avant.
    if let Some(next) = LEAP_SECONDS.get(index + 1)
        && label_s >= entry_label_s(next) as f64
    {
        let (year, month, day) =
            civil_from_days((entry_label_s(next) + HALF_DAY_S) / DAY_S - 1 + DAYS_1970_TO_2000);
        return Ok(UtcDateTime {
            year,
            month,
            day,
            hour: 23,
            minute: 59,
            second: 60.0 + (label_s - entry_label_s(next) as f64),
        });
    }
    let since_midnight_s = label_s + HALF_DAY_S as f64;
    let day_index = (since_midnight_s / 86_400.0).floor();
    let seconds_of_day = since_midnight_s - day_index * 86_400.0;
    let (year, month, day) = civil_from_days(day_index as i64 + DAYS_1970_TO_2000);
    let hour = (seconds_of_day / 3600.0).floor();
    let minute = ((seconds_of_day - hour * 3600.0) / 60.0).floor();
    Ok(UtcDateTime {
        year,
        month,
        day,
        hour: hour as u8,
        minute: minute as u8,
        second: seconds_of_day - hour * 3600.0 - minute * 60.0,
    })
}

// ------------------------------------------------------------------------------------------------ Horloge

/// Horloge de simulation : facteur de temps, pause, sens avant (EF-05, EF-06). Valeur immuable : chaque changement
/// rend une nouvelle horloge, rebasée sur l'instant courant, donc le temps simulé est continu. L'heure murale est
/// toujours passée en paramètre (`wall_now_s`, secondes depuis une origine arbitraire de l'appelant, par exemple
/// `Instant` côté application) : aucune horloge système ici, l'horloge est injectable dans les tests.
///
/// D163 : le facteur demandé (`warp`) n'est pas forcément tenu par le calcul. Le temps présenté avance à `rate`
/// (<= `warp`), sans dépasser `ceiling` (instant produit) ; les deux sont posés par l'hôte ([`Self::paced`]). Une
/// horloge neuve n'a ni ralentissement ni plafond.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SimClock {
    ref_tdb_s: f64,
    ref_wall_s: f64,
    warp_s_per_s: f64,
    paused: bool,
    rate_s_per_s: f64,
    ceiling_tdb_s: f64,
    actual_s_per_s: f64,
}

impl SimClock {
    /// Horloge à `t_tdb_s` à l'heure murale `wall_now_s`, facteur 1 s/s, en marche.
    pub fn new(t_tdb_s: f64, wall_now_s: f64) -> Self {
        Self {
            ref_tdb_s: t_tdb_s,
            ref_wall_s: wall_now_s,
            warp_s_per_s: WARP_MIN_S_PER_S,
            paused: false,
            rate_s_per_s: WARP_MIN_S_PER_S,
            ceiling_tdb_s: f64::INFINITY,
            actual_s_per_s: WARP_MIN_S_PER_S,
        }
    }

    /// Instant simulé voulu à l'heure murale `wall_now_s` : figé en pause, sinon croissant (une heure murale antérieure à la
    /// référence ne fait jamais reculer le temps). Le plafond arrête le temps mais ne le ramène jamais sous la référence.
    pub fn target_tdb_s(&self, wall_now_s: f64) -> f64 {
        if self.paused {
            self.ref_tdb_s
        } else {
            (self.ref_tdb_s + self.rate_s_per_s * (wall_now_s - self.ref_wall_s).max(0.0))
                .min(self.ceiling_tdb_s.max(self.ref_tdb_s))
        }
    }

    /// Comme [`Self::target_tdb_s`], borné à la plage de simulation ; le booléen est vrai si l'instant a été borné.
    pub fn bounded_target_tdb_s(&self, wall_now_s: f64) -> (f64, bool) {
        let t = self.target_tdb_s(wall_now_s);
        let bounded = t.clamp(T0_MIN_TDB_S, SIM_MAX_TDB_S);
        (bounded, bounded != t)
    }

    /// Nouvelle horloge de facteur `s_per_s`, continue à l'heure murale `wall_now_s`.
    ///
    /// # Errors
    /// [`TimeError::InvalidWarp`] hors de [`WARP_MIN_S_PER_S`] ; [`WARP_MAX_S_PER_S`] (donc jamais en arrière), non fini
    /// compris.
    pub fn set_warp(&self, wall_now_s: f64, s_per_s: f64) -> Result<Self, TimeError> {
        if !(s_per_s.is_finite() && (WARP_MIN_S_PER_S..=WARP_MAX_S_PER_S).contains(&s_per_s)) {
            return Err(TimeError::InvalidWarp { s_per_s });
        }
        Ok(Self {
            warp_s_per_s: s_per_s,
            rate_s_per_s: s_per_s,
            actual_s_per_s: s_per_s,
            ..self.rebased(wall_now_s)
        })
    }

    /// Nouvelle horloge en pause (`true`) ou en marche (`false`) à l'heure murale `wall_now_s` ; la reprise repart de
    /// l'instant figé, sans rattraper la durée de la pause.
    pub fn paused(&self, wall_now_s: f64, paused: bool) -> Self {
        Self {
            paused,
            ..self.rebased(wall_now_s)
        }
    }

    /// Nouvelle horloge repartant de `t_tdb_s` à l'heure murale `wall_now_s` (saut de date, retour arrière), facteur et
    /// pause conservés ; ralentissement et plafond oubliés (l'hôte les repose).
    pub fn jumped_to(&self, wall_now_s: f64, t_tdb_s: f64) -> Self {
        Self {
            ref_tdb_s: t_tdb_s,
            ref_wall_s: wall_now_s,
            rate_s_per_s: self.warp_s_per_s,
            ceiling_tdb_s: f64::INFINITY,
            ..*self
        }
    }

    /// Nouvelle horloge, continue à `wall_now_s`, qui avance à `rate_s_per_s` (borné à [0 ; facteur demandé]) sans
    /// dépasser `ceiling_tdb_s` ; `actual_s_per_s` est le débit tenu, à afficher.
    pub(crate) fn paced(
        &self,
        wall_now_s: f64,
        rate_s_per_s: f64,
        ceiling_tdb_s: f64,
        actual_s_per_s: f64,
    ) -> Self {
        Self {
            rate_s_per_s: rate_s_per_s.clamp(0.0, self.warp_s_per_s),
            ceiling_tdb_s,
            actual_s_per_s: actual_s_per_s.min(self.warp_s_per_s),
            ..self.rebased(wall_now_s)
        }
    }

    pub fn warp_s_per_s(&self) -> f64 {
        self.warp_s_per_s
    }

    /// Vitesse que le temps présenté tient, s simulées par seconde réelle (D163, TX-21) : mesurée sur ce qui est
    /// présenté, égale au facteur demandé à partir de 99 %. En pause : celle d'avant la pause. Monde en erreur : 0.
    pub fn actual_warp_s_per_s(&self) -> f64 {
        self.actual_s_per_s
    }

    /// Vitesse à laquelle l'instant voulu avance entre deux réglages (hors plafond), s par s.
    pub(crate) fn rate_s_per_s(&self) -> f64 {
        self.rate_s_per_s
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    fn rebased(&self, wall_now_s: f64) -> Self {
        Self {
            ref_tdb_s: self.target_tdb_s(wall_now_s),
            ref_wall_s: wall_now_s.max(self.ref_wall_s),
            ..*self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utc(year: i32, month: u8, day: u8, hour: u8, minute: u8, second: f64) -> UtcDateTime {
        UtcDateTime {
            year,
            month,
            day,
            hour,
            minute,
            second,
        }
    }

    #[test]
    fn civil_from_days_inverts_days_from_civil() {
        for (y, m, d) in [
            (1970, 1, 1),
            (2000, 2, 29),
            (2016, 12, 31),
            (2076, 12, 31),
            (1976, 1, 1),
        ] {
            assert_eq!(
                civil_from_days(days_from_civil(y, u32::from(m), u32::from(d))),
                (y, m, d)
            );
        }
    }

    #[test]
    fn j2000_epoch_is_noon_tt_so_tdb_is_zero_there() {
        // 2000-01-01 11:58:55.816 UTC = 12:00:00 TT (TT - UTC = 64,184 s) : TDB = TT + ~ -0,1 ms.
        let t = utc_to_tdb_s(&utc(2000, 1, 1, 11, 58, 55.816)).unwrap();
        assert!(t.abs() < 2.0e-3, "{t}");
    }

    #[test]
    fn leap_table_is_sorted_with_unit_steps_and_sources() {
        for pair in LEAP_SECONDS.windows(2) {
            assert!(entry_label_s(&pair[0]) < entry_label_s(&pair[1]));
            assert_eq!(pair[1].tai_minus_utc_s - pair[0].tai_minus_utc_s, 1);
        }
        assert!(LEAP_SECONDS.iter().all(|e| !e.source.is_empty()));
    }

    #[test]
    fn range_bounds_are_the_decision_d42_and_adr_0033_dates() {
        assert_eq!(T0_MIN_TDB_S, -757_425_600.0);
        assert_eq!(T0_MAX_TDB_S, 2_429_870_400.0);
        assert_eq!(SIM_MAX_TDB_S, 318_005_870_400.0);
        assert_eq!(pandora_sim::EARTH_PRECESSION_START_TDB_S, T0_MAX_TDB_S);
        for (check, max) in [
            (check_start_range_tdb_s as fn(f64) -> _, T0_MAX_TDB_S),
            (check_sim_range_tdb_s, SIM_MAX_TDB_S),
        ] {
            assert!(check(T0_MIN_TDB_S).is_ok());
            assert!(check(max).is_ok());
            assert!(check(max.next_up()).is_err());
            assert!(check(T0_MIN_TDB_S.next_down()).is_err());
            assert!(check(f64::NAN).is_err());
        }
    }

    #[test]
    fn bounded_target_flags_the_range_end() {
        let clock = SimClock::new(SIM_MAX_TDB_S - 1.0, 0.0)
            .set_warp(0.0, 10.0)
            .unwrap();
        assert_eq!(
            clock.bounded_target_tdb_s(0.05),
            (SIM_MAX_TDB_S - 0.5, false)
        );
        assert_eq!(clock.bounded_target_tdb_s(1.0), (SIM_MAX_TDB_S, true));
    }

    #[test]
    fn a_paced_clock_is_continuous_stops_at_its_ceiling_and_never_goes_back() {
        let asked = SimClock::new(0.0, 0.0).set_warp(0.0, 100.0).unwrap();
        assert_eq!(asked.actual_warp_s_per_s(), 100.0);
        // Ralentie à 40 s/s à t = 1 s, produit jusqu'à 180.
        let paced = asked.paced(1.0, 40.0, 180.0, 40.0);
        assert_eq!(paced.target_tdb_s(1.0), 100.0);
        assert_eq!(paced.target_tdb_s(2.0), 140.0);
        assert_eq!(paced.target_tdb_s(9.0), 180.0);
        assert_eq!(paced.warp_s_per_s(), 100.0);
        assert_eq!(paced.actual_warp_s_per_s(), 40.0);
        // Un plafond sous la date déjà présentée la fige, sans la ramener.
        assert_eq!(paced.paced(2.0, 40.0, 50.0, 40.0).target_tdb_s(3.0), 140.0);
        // Jamais plus vite que demandé ; un saut oublie ralentissement et plafond.
        assert_eq!(
            paced.paced(2.0, 900.0, 1.0e9, 900.0).target_tdb_s(3.0),
            240.0
        );
        let jumped = paced.jumped_to(2.0, 1000.0);
        assert_eq!(jumped.target_tdb_s(3.0), 1100.0);
    }

    #[test]
    fn jumped_clock_keeps_warp_and_pause() {
        let clock = SimClock::new(0.0, 0.0)
            .set_warp(0.0, 100.0)
            .unwrap()
            .paused(0.0, true)
            .jumped_to(5.0, 1000.0);
        assert!(clock.is_paused());
        assert_eq!(clock.target_tdb_s(9.0), 1000.0);
        assert_eq!(clock.paused(9.0, false).target_tdb_s(10.0), 1100.0);
    }
}
