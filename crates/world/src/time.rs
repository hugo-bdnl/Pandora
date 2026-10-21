//! Temps : UTC <-> TDB, horloge de simulation (ENF-11, EF-07), lot P4.
#![expect(unused_variables)]

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UtcDateTime {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TimeError {
    /// Détails à définir par P4.
    Invalid(String),
}

impl fmt::Display for TimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for TimeError {}

impl TimeError {
    /// Clé i18n du message (lot P4).
    pub fn message_key(&self) -> &'static str {
        unimplemented!("lot P4")
    }

    /// Arguments du message (lot P4).
    pub fn message_args(&self) -> Vec<(String, String)> {
        unimplemented!("lot P4")
    }
}

/// TOL-30 ; table des secondes intercalaires sourcée.
pub fn utc_to_tdb_s(utc: &UtcDateTime) -> Result<f64, TimeError> {
    unimplemented!("lot P4")
}

pub fn tdb_s_to_utc(t_tdb_s: f64) -> Result<UtcDateTime, TimeError> {
    unimplemented!("lot P4")
}

/// Facteur d'échelle, pause, sens avant.
#[derive(Debug, Clone, Copy)]
pub struct SimClock {
    _private: (),
}

impl SimClock {
    pub fn target_tdb_s(&self, wall_now_s: f64) -> f64 {
        unimplemented!("lot P4")
    }

    pub fn set_warp(&self, s_per_s: f64) -> Result<Self, TimeError> {
        unimplemented!("lot P4")
    }

    pub fn paused(&self, p: bool) -> Self {
        unimplemented!("lot P4")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
