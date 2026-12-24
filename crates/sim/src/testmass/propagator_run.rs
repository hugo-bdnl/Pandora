//! Contexte de pas et fragments de propagation du propagateur (pool rayon). Découpé de `propagator.rs` (lot P6b,
//! étape 0, sans changement de comportement).

use crate::state::SimError;

use super::blocks::Direction;
use super::particle::{ParticleState, ShardScratch, ShardStats, StepContext, propagate_particle};
use super::propagator::TestMassConfig;
use super::ring::PolynomialRing;
use super::work_meter::WorkMeter;

pub(super) fn make_context<'a>(
    config: &'a TestMassConfig,
    ring: &'a PolynomialRing,
    prs_factor: f64,
    epoch: u64,
    work: Option<&'a WorkMeter>,
) -> StepContext<'a> {
    let p = &config.params;
    StepContext {
        ring,
        pair_caps: None,
        gm_m3_per_s2: &config.gm_m3_per_s2,
        radius_m: &config.radius_m,
        primary: config.primary,
        solar_1pn: config.solar_1pn,
        pb: config.pb.as_ref(),
        zonal: config.zonal.as_deref(),
        shapes: &config.shapes,
        residual_points: &config.residual_points,
        grid_origin_tdb_s: p.grid_origin_tdb_s,
        dt_max_s: p.dt_max_test_mass_s,
        level_max: p.level_max,
        limiter_eta: p.limiter_eta,
        prs_factor,
        safety_factor: p.safety_factor,
        corrector_threshold: p.corrector_threshold,
        corrector_max_iterations: p.corrector_max_iterations,
        shared_level_max: config.shared_level_max,
        epoch,
        work,
    }
}

#[allow(clippy::too_many_arguments)]
fn run_chunk(
    ctx: &StepContext,
    scratch: &mut ShardScratch,
    first_index: usize,
    particles: &mut [ParticleState],
    records: &mut [Vec<f64>],
    t_start_rel_s: f64,
    t_end_rel_s: f64,
    dir: Direction,
    record: bool,
) -> Result<ShardStats, SimError> {
    let mut stats = ShardStats::default();
    for (offset, (p, rec)) in particles.iter_mut().zip(records.iter_mut()).enumerate() {
        propagate_particle(
            ctx,
            scratch,
            p,
            first_index + offset,
            t_start_rel_s,
            t_end_rel_s,
            dir,
            record.then_some(rec),
            &mut stats,
        )?;
    }
    Ok(stats)
}

/// Propage `particles` par plages contiguës (une par fragment, sur le pool s'il y en a un). Résultat identique pour
/// tout nombre de fragments : chaque particule ne lit que l'anneau et son propre état.
#[allow(clippy::too_many_arguments)]
pub(super) fn run_shards(
    ctx: &StepContext,
    pool: Option<&rayon::ThreadPool>,
    scratch: &mut [ShardScratch],
    particles: &mut [ParticleState],
    records: &mut [Vec<f64>],
    t_start_rel_s: f64,
    t_end_rel_s: f64,
    dir: Direction,
    record: bool,
) -> Result<ShardStats, SimError> {
    let n = particles.len();
    if n == 0 {
        return Ok(ShardStats::default());
    }
    let shards = scratch.len().min(n);
    let size = n.div_ceil(shards);
    // Moins de plages que de fragments si la division n'est pas exacte (n = 4, k = 3 : deux plages de 2).
    let shards = n.div_ceil(size);
    let work = particles
        .chunks_mut(size)
        .zip(records.chunks_mut(size))
        .zip(scratch.iter_mut())
        .enumerate();
    let mut results: Vec<Option<Result<ShardStats, SimError>>> =
        (0..shards).map(|_| None).collect();
    match pool {
        Some(pool) if shards > 1 => {
            pool.scope(|scope| {
                for ((k, ((parts, recs), sc)), slot) in work.zip(results.iter_mut()) {
                    scope.spawn(move |_| {
                        *slot = Some(run_chunk(
                            ctx,
                            sc,
                            k * size,
                            parts,
                            recs,
                            t_start_rel_s,
                            t_end_rel_s,
                            dir,
                            record,
                        ));
                    });
                }
            });
        }
        _ => {
            for ((k, ((parts, recs), sc)), slot) in work.zip(results.iter_mut()) {
                *slot = Some(run_chunk(
                    ctx,
                    sc,
                    k * size,
                    parts,
                    recs,
                    t_start_rel_s,
                    t_end_rel_s,
                    dir,
                    record,
                ));
            }
        }
    }
    let mut total = ShardStats::default();
    for r in results {
        match r {
            Some(Ok(s)) => total.merge(&s),
            Some(Err(e)) => return Err(e),
            None => {
                return Err(SimError::Integration(
                    "un fragment de masses-tests n'a pas rendu de résultat".into(),
                ));
            }
        }
    }
    Ok(total)
}
