//! Codecs de l'intégrateur IAS15 : `ForceModel`, `Ias15Config`, `Ias15Snapshot` (ADR-0027 point 3, lot U4h).
//! Infrastructure et règles d'écriture : voir [`crate::codec`].
//!
//! # Dispositions (VERSION 1)
//!
//! `ForceModel` ("force-model") : noyau (`u64` : 0 `Pairwise`, 1 `PerTarget`), 1PN (`u8`).
//!
//! `Ias15Config` ("ias15-config") : `eps` (`f64`), `threads` (`u64`, de 1 à [`MAX_THREADS`]), limiteur de rencontre (`u8`).
//!
//! `Ias15Snapshot` ("ias15-snapshot"), dans cet ordre, avec `n` le nombre de corps :
//! 1. `n` (`u64`) ;
//! 2. `eps` (`f64`), modèle de forces (comme `ForceModel`) ;
//! 3. `t_hi`, `t_lo` (`f64`) ; pas acceptés, itérations, évaluations de force, rejets (4 `u64`) ;
//! 4. `dt_next`, `dt_prev` (`f64`) ; `first_step`, `has_poly`, `a0_valid` (3 `u8`) ; `last_iterations` (`u64`) ;
//!    `proposed_dt` (`f64`) ; `predicted` (`u8`) ;
//! 5. `gm` (`n` f64), `pos`, `vel`, `cs_pos`, `cs_vel` (`3 n` f64 chacun) ;
//! 6. polynôme du dernier pas : `t0`, `dt`, `t1` (`f64`), `position`, `velocity`, `acceleration` (`3 n` f64 chacun), `b`
//!    (`21 n` f64) ;
//! 7. `b_prev`, `be_prev` (`21 n` f64 chacun) ;
//! 8. rayons (`n` f64).
//!
//! Ce qui n'est pas écrit : le facteur PRS23 (recalculé de `eps` par `det_math::pow`, comme à la construction), les
//! tampons de travail (`e_work`, `g`, `xn`, `vn`, `acc_n` et le tampon des forces : tous réécrits en entier avant d'être
//! lus, voir `Core::predict_coefficients` et `Core::iterate`) et le pool de fils (propre à l'instance qui restaure ;
//! le résultat n'en dépend pas, D4).

use crate::codec::{
    ByteReader, MAX_MASSIVE_BODIES, StateCodec, put_bool, put_f64, put_f64s, put_u64, put_usize,
};
use crate::forces::{ForceKernel, ForceModel};
use crate::ias15::{Ias15Config, Ias15Snapshot};
use crate::ias15_core::Core;
use crate::state::SimError;
use crate::step_polynomial::StepPolynomial;

/// Plus grand nombre de fils qu'une configuration décodée peut demander (borne de santé : un pool de fils est créé à la
/// restauration).
pub const MAX_THREADS: usize = 1024;

/// Octets minimaux par corps d'un `Ias15Snapshot` : 86 `f64` (gm 1, pos, vel, cs 12, polynôme 9 + 21, `b_prev` et
/// `be_prev` 42, rayon 1).
const BODY_MIN_BYTES: usize = 86 * 8;

fn encode_model(model: ForceModel, out: &mut Vec<u8>) {
    put_u64(
        out,
        match model.kernel {
            ForceKernel::Pairwise => 0,
            ForceKernel::PerTarget => 1,
        },
    );
    put_bool(out, model.solar_1pn);
}

fn decode_model(r: &mut ByteReader<'_>) -> Result<ForceModel, SimError> {
    let kernel = match r.u64("noyau de forces")? {
        0 => ForceKernel::Pairwise,
        1 => ForceKernel::PerTarget,
        other => {
            return Err(SimError::Invalid(format!(
                "noyau de forces {other} inconnu (0 ou 1)"
            )));
        }
    };
    Ok(ForceModel {
        kernel,
        solar_1pn: r.bool("1PN solaire")?,
    })
}

impl StateCodec for ForceModel {
    const CODEC: &'static str = "force-model";
    const VERSION: u32 = 1;

    fn encode(&self, out: &mut Vec<u8>) {
        encode_model(*self, out);
    }

    fn decode(r: &mut ByteReader<'_>) -> Result<Self, SimError> {
        decode_model(r)
    }
}

impl StateCodec for Ias15Config {
    const CODEC: &'static str = "ias15-config";
    const VERSION: u32 = 1;

    fn encode(&self, out: &mut Vec<u8>) {
        put_f64(out, self.eps);
        put_usize(out, self.threads);
        put_bool(out, self.encounter_limiter);
    }

    fn decode(r: &mut ByteReader<'_>) -> Result<Self, SimError> {
        let eps = r.f64("eps")?;
        if eps <= 0.0 {
            return Err(SimError::Invalid(format!("eps {eps} : > 0 exigé")));
        }
        let threads = r.index("fils")?;
        if !(1..=MAX_THREADS).contains(&threads) {
            return Err(SimError::Invalid(format!(
                "{threads} fils : de 1 à {MAX_THREADS} exigés"
            )));
        }
        Ok(Self {
            eps,
            threads,
            encounter_limiter: r.bool("limiteur de rencontre")?,
        })
    }
}

impl StateCodec for Ias15Snapshot {
    const CODEC: &'static str = "ias15-snapshot";
    const VERSION: u32 = 1;

    fn encode(&self, out: &mut Vec<u8>) {
        let c = &self.core;
        debug_assert_eq!(c.len, 3 * self.radii_m.len(), "un rayon par corps");
        put_usize(out, self.radii_m.len());
        put_f64(out, c.eps);
        encode_model(c.model, out);
        put_f64(out, c.t_hi);
        put_f64(out, c.t_lo);
        for counter in [
            c.step_count,
            c.iteration_count,
            c.force_eval_count,
            c.rejection_count,
        ] {
            put_u64(out, counter);
        }
        put_f64(out, c.dt_next);
        put_f64(out, c.dt_prev);
        put_bool(out, c.first_step);
        put_bool(out, c.has_poly);
        put_bool(out, c.a0_valid);
        put_usize(out, c.last_iterations);
        put_f64(out, c.proposed_dt);
        put_bool(out, c.predicted);
        for values in [&c.gm, &c.pos, &c.vel, &c.cs_pos, &c.cs_vel] {
            put_f64s(out, values);
        }
        put_f64(out, c.poly.t0_tdb_s);
        put_f64(out, c.poly.dt_s);
        put_f64(out, c.poly.t1_tdb_s);
        for values in [
            &c.poly.position_m,
            &c.poly.velocity_m_per_s,
            &c.poly.acceleration_m_per_s2,
            &c.poly.b,
            &c.b_prev,
            &c.be_prev,
            &self.radii_m,
        ] {
            put_f64s(out, values);
        }
    }

    fn decode(r: &mut ByteReader<'_>) -> Result<Self, SimError> {
        let n = r.count(BODY_MIN_BYTES, "corps massifs")?;
        if n > MAX_MASSIVE_BODIES {
            return Err(SimError::Invalid(format!(
                "{n} corps massifs : au plus {MAX_MASSIVE_BODIES}"
            )));
        }
        let eps = r.f64("eps")?;
        if eps <= 0.0 {
            return Err(SimError::Invalid(format!("eps {eps} : > 0 exigé")));
        }
        let model = decode_model(r)?;
        let mut core = Core::new(eps, model, 3 * n, None);
        core.t_hi = r.f64("t_hi")?;
        core.t_lo = r.f64("t_lo")?;
        core.step_count = r.u64("pas acceptés")?;
        core.iteration_count = r.u64("itérations")?;
        core.force_eval_count = r.u64("évaluations de force")?;
        core.rejection_count = r.u64("rejets")?;
        core.dt_next = r.f64("dt_next")?;
        if core.dt_next <= 0.0 {
            return Err(SimError::Invalid(format!(
                "dt_next {} : > 0 exigé",
                core.dt_next
            )));
        }
        core.dt_prev = r.f64("dt_prev")?;
        core.first_step = r.bool("first_step")?;
        core.has_poly = r.bool("has_poly")?;
        core.a0_valid = r.bool("a0_valid")?;
        core.last_iterations = r.index("last_iterations")?;
        core.proposed_dt = r.f64("proposed_dt")?;
        core.predicted = r.bool("predicted")?;
        let len = 3 * n;
        core.gm = r.f64_vec(n, "gm")?;
        // Mêmes contrôles qu'à la construction (`check_initial_state`) : un GM non fini ou négatif ne rend jamais la main.
        if let Some((i, gm)) = core
            .gm
            .iter()
            .enumerate()
            .find(|(_, g)| !g.is_finite() || **g < 0.0)
        {
            return Err(SimError::Invalid(format!(
                "corps {i} : gm {gm} : fini et >= 0 exigé"
            )));
        }
        core.pos = r.f64_vec(len, "pos")?;
        core.vel = r.f64_vec(len, "vel")?;
        core.cs_pos = r.f64_vec(len, "cs_pos")?;
        core.cs_vel = r.f64_vec(len, "cs_vel")?;
        if let Some(i) = core
            .pos
            .iter()
            .chain(&core.vel)
            .position(|v| !v.is_finite())
        {
            return Err(SimError::Invalid(format!(
                "position ou vitesse non finie (valeur {i})"
            )));
        }
        core.poly = StepPolynomial {
            t0_tdb_s: r.f64("poly.t0")?,
            dt_s: r.f64("poly.dt")?,
            t1_tdb_s: r.f64("poly.t1")?,
            position_m: r.f64_vec(len, "poly.position")?,
            velocity_m_per_s: r.f64_vec(len, "poly.velocity")?,
            acceleration_m_per_s2: r.f64_vec(len, "poly.acceleration")?,
            b: r.f64_vec(7 * len, "poly.b")?,
        };
        core.b_prev = r.f64_vec(7 * len, "b_prev")?;
        core.be_prev = r.f64_vec(7 * len, "be_prev")?;
        let radii_m = r.f64_vec(n, "rayons")?;
        Ok(Self { core, radii_m })
    }
}
