//! Scénarios de mesure, définitions de la spec 002 § 4.3 à 4.5 à l'identique (lot R0). Chacun est un `Driver`.

pub mod drawcalls;
pub mod jitter;
pub mod path;
pub mod stars;
pub mod zfight;

use pandora_app::Driver;

use crate::{Options, ScenarioKind};

/// Construit le `Driver` du scénario demandé.
pub fn create(options: &Options) -> Result<Box<dyn Driver>, String> {
    Ok(match options.scenario {
        ScenarioKind::Path => Box::new(path::PathDriver::new(options)?),
        ScenarioKind::Jitter => Box::new(jitter::JitterDriver::new(options)?),
        ScenarioKind::Zfight => Box::new(zfight::ZfightDriver::new(options)?),
        ScenarioKind::Drawcalls => Box::new(drawcalls::DrawcallsDriver::new(options)?),
        ScenarioKind::Stars => return stars::create(options),
    })
}

/// Temps depuis la fin de la chauffe (0 pendant la chauffe).
pub fn measure_t_s(wall_s: f64, warmup_s: f64) -> f64 {
    (wall_s - warmup_s).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measure_time_is_zero_during_the_warmup() {
        assert_eq!(measure_t_s(3.0, 10.0), 0.0);
        assert_eq!(measure_t_s(12.5, 10.0), 2.5);
    }
}
