//! Contacts des masses-tests (lot P6b ; EF-24 ; masses-tests-pas-decouples.md § 8 règle 5 et § 8.1 ; ADR-0009 règle 5).
//!
//! Remplace la « surface = erreur » du lot P3 : un contact est un résultat, pas une panne.
//! - [`scan_encounters`] (début de chaque sous-pas) : limite de pas du limiteur de rencontre généralisé (inchangée), liste
//!   des corps candidats au contact (le primaire TOUJOURS, les corps dont la coquille recouvre celle de la particule,
//!   sans primaire tout corps de GM > 0) et départ en recouvrement `d <= R_j + R_p` (contact à cet instant) ;
//! - [`detect_in_substep`] (après chaque sous-pas accepté, sens avant) : premier franchissement de `R_j + R_p` par la
//!   distance sur la sortie dense du sous-pas et sur le polynôme massif qui contient chaque instant.
//!
//! Lecture seule : rien ici n'écrit dans la particule ni dans l'anneau ; la trajectoire d'une particule sans contact ne
//! change pas d'un bit. La particule en contact est gelée par l'appelant ([`freeze`]), dans son état au contact.
// `!(x > y)` : volontairement sensible au NaN ; indices = arithmétique de composantes entrelacées.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use std::cell::Cell;

use crate::collision::{first_inward_crossing, is_encounter_candidate};
use crate::constants::CONTACT_ENDPOINT_DISTANCE_MULTIPLE;
use crate::state::SimError;

use super::encounter::{osculating_shell, shells_overlap, step_limit_s};
use super::particle::{ParticleState, RECORD_STRIDE, StepContext, eval_record};
use super::ring::{PolynomialRing, RingEntry, eval_body, eval_body_position};

/// Propriétés d'une masse-test lues par la détection de contact : rayon et GM (0 = inconnu). Elles ne changent
/// aucune trajectoire (la masse-test n'a pas de gravité propre) ; le GM ne sert qu'au rayon de capture du filtre.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TestMassProps {
    /// Rayon, m (0 = inconnu : la masse-test est un point).
    pub radius_m: f64,
    /// GM, m^3/s^2 (0 = inconnu).
    pub gm_m3_per_s2: f64,
}

impl TestMassProps {
    /// # Errors
    /// Rayon ou GM non fini ou négatif.
    pub fn validate(&self, index: usize) -> Result<(), SimError> {
        if self.radius_m.is_finite()
            && self.radius_m >= 0.0
            && self.gm_m3_per_s2.is_finite()
            && self.gm_m3_per_s2 >= 0.0
        {
            Ok(())
        } else {
            Err(SimError::Invalid(format!(
                "masse-test {index} : rayon et GM finis et >= 0 exigés"
            )))
        }
    }
}

/// Contact d'une particule, dans son état gelé (`ParticleState::contact`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParticleContact {
    /// Instant du contact, relatif à l'origine de grille `t_g`, s.
    pub t_rel_s: f64,
    /// Indice du corps massif touché (indice de l'anneau).
    pub body: usize,
}

/// Contact vu de l'extérieur du propagateur.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TestMassContact {
    /// Instant du contact, s TDB.
    pub t_tdb_s: f64,
    /// Indice du corps massif touché.
    pub body: usize,
    /// Indice de la masse-test.
    pub particle: usize,
}

/// Résultat de l'inspection du début d'un sous-pas.
pub(super) struct EncounterScan {
    /// Limite de pas du limiteur de rencontre, s (infinie sans candidat en approche ; 0 sur une surface).
    pub limit_s: f64,
    /// Plus petit indice de corps dont la sphère recouvre déjà celle de la particule (`d <= R_j + R_p`).
    pub contact_body: Option<usize>,
}

/// Corps candidat au contact pour le sous-pas qui commence : son état à cet instant (déjà lu par l'inspection, relu
/// par la détection sans second accès à l'anneau).
#[derive(Debug, Clone, Copy)]
pub(super) struct Candidate {
    pub body: usize,
    pub position_m: [f64; 3],
    pub velocity_m_per_s: [f64; 3],
}

/// Primaire vu depuis la particule : indice, coquille osculatrice de la particule autour de lui (`q`, `Q`) et état du
/// primaire à l'instant courant.
#[derive(Clone, Copy)]
struct PrimaryView {
    index: usize,
    shell: (f64, f64),
    position_m: [f64; 3],
    velocity_m_per_s: [f64; 3],
}

fn squared_distance(p: &ParticleState, body_position: [f64; 3]) -> f64 {
    let (dx, dy, dz) = (
        p.x[0] - body_position[0],
        p.x[1] - body_position[1],
        p.x[2] - body_position[2],
    );
    dx * dx + dy * dy + dz * dz
}

fn distance_and_speed(
    p: &ParticleState,
    body_position: [f64; 3],
    body_velocity: [f64; 3],
) -> (f64, f64) {
    let (dx, dy, dz) = (
        p.x[0] - body_position[0],
        p.x[1] - body_position[1],
        p.x[2] - body_position[2],
    );
    let (wx, wy, wz) = (
        p.v[0] - body_velocity[0],
        p.v[1] - body_velocity[1],
        p.v[2] - body_velocity[2],
    );
    (
        (dx * dx + dy * dy + dz * dz).sqrt(),
        (wx * wx + wy * wy + wz * wz).sqrt(),
    )
}

/// Le corps `j` est candidat : le primaire toujours ; avec un primaire, les corps dont la coquille recouvre celle de la
/// particule (§ 2.5, règle 1) ; sans primaire, tout corps de GM > 0.
fn is_candidate(
    ctx: &StepContext,
    entry: &RingEntry,
    primary: Option<&PrimaryView>,
    j: usize,
) -> bool {
    match primary {
        Some(view) if view.index == j => true,
        Some(view) => {
            let s = entry.shells[j];
            shells_overlap(view.shell.0, view.shell.1, s[0], s[1], s[2])
        }
        None => ctx.gm_m3_per_s2[j] > 0.0,
    }
}

fn primary_view(
    ctx: &StepContext,
    entry: &RingEntry,
    h: f64,
    p: &ParticleState,
) -> Option<PrimaryView> {
    let index = ctx.primary?;
    let (pp, pv) = eval_body(&entry.poly, h, index);
    let rel = [p.x[0] - pp[0], p.x[1] - pp[1], p.x[2] - pp[2]];
    let shell = osculating_shell(
        ctx.gm_m3_per_s2[index],
        rel,
        [p.v[0] - pv[0], p.v[1] - pv[1], p.v[2] - pv[2]],
    );
    Some(PrimaryView {
        index,
        shell,
        position_m: pp,
        velocity_m_per_s: pv,
    })
}

/// Inspection de l'instant `t_rel_s` (début d'un sous-pas) : limite de pas, candidats (écrits dans `candidates`, par
/// indice croissant) et départ en recouvrement. La limite est celle du limiteur du lot P3 (§ 2.5, règle 2) : le primaire
/// n'y contribue jamais (sa coquille est vide), son contact relève du test de recouvrement et de la détection
/// intra-sous-pas.
///
/// # Errors
/// Anneau ne couvrant pas `t_rel_s`.
pub(super) fn scan_encounters(
    ctx: &StepContext,
    p: &ParticleState,
    t_rel_s: f64,
    candidates: &mut Vec<Candidate>,
) -> Result<EncounterScan, SimError> {
    candidates.clear();
    let ring_index = ctx.ring.index_at_rel(t_rel_s, ctx.grid_origin_tdb_s)?;
    let entry = ctx
        .ring
        .entry(ring_index)
        .ok_or_else(|| SimError::Invalid("anneau : entrée absente".into()))?;
    let h = PolynomialRing::h_in(entry, t_rel_s, ctx.grid_origin_tdb_s);
    let primary = primary_view(ctx, entry, h, p);
    let mut scan = EncounterScan {
        limit_s: f64::INFINITY,
        contact_body: None,
    };
    for j in 0..ctx.gm_m3_per_s2.len() {
        if !is_candidate(ctx, entry, primary.as_ref(), j) {
            continue;
        }
        let (bp, bv) = match primary {
            Some(view) if view.index == j => (view.position_m, view.velocity_m_per_s),
            _ => eval_body(&entry.poly, h, j),
        };
        candidates.push(Candidate {
            body: j,
            position_m: bp,
            velocity_m_per_s: bv,
        });
        let touching_m = ctx.radius_m[j] + p.props.radius_m;
        let touching = if primary.is_some_and(|view| view.index == j) {
            // Le primaire ne limite jamais le pas : seul le recouvrement compte (comparaison des carrés).
            squared_distance(p, bp) <= touching_m * touching_m
        } else {
            let (d, w) = distance_and_speed(p, bp, bv);
            scan.limit_s = scan
                .limit_s
                .min(step_limit_s(d, ctx.radius_m[j], w, ctx.limiter_eta));
            d <= touching_m
        };
        if touching && scan.contact_body.is_none() {
            scan.contact_body = Some(j);
        }
    }
    Ok(scan)
}

/// Contact trouvé dans un sous-pas.
pub(super) struct FoundContact {
    pub t_rel_s: f64,
    pub body: usize,
    pub x: [f64; 3],
    pub v: [f64; 3],
}

/// Position du corps massif `body` à l'instant relatif `t_rel_s` (polynôme qui le contient).
fn body_position(ctx: &StepContext, t_rel_s: f64, body: usize) -> Result<[f64; 3], SimError> {
    let index = ctx.ring.index_at_rel(t_rel_s, ctx.grid_origin_tdb_s)?;
    let entry = ctx
        .ring
        .entry(index)
        .ok_or_else(|| SimError::Invalid("anneau : entrée absente".into()))?;
    let h = PolynomialRing::h_in(entry, t_rel_s, ctx.grid_origin_tdb_s);
    Ok(eval_body_position(&entry.poly, h.min(1.0), body))
}

fn gap(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn length(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

/// Contact au plus tôt d'un sous-pas accepté contre les `candidates` (ordre croissant : à instant égal, le plus petit
/// indice gagne). `rec` est l'enregistrement du sous-pas (`t0, dt, x0, v0, a0, b`), évalué par `eval_record` même
/// quand la sortie dense n'est pas gardée ; `x_end_m` est la position de la particule en fin de sous-pas. Filtre :
/// approche et `b_lin < 2 R_cap` au début, ou distance minimale aux extrémités `< 2 (R_j + R_p)` ; un candidat sans
/// rayon n'est pas testé.
///
/// # Errors
/// L'anneau ne couvre pas le sous-pas.
pub(super) fn detect_in_substep(
    ctx: &StepContext,
    rec: &[f64; RECORD_STRIDE],
    x_end_m: [f64; 3],
    own: &TestMassProps,
    candidates: &[Candidate],
) -> Result<Option<FoundContact>, SimError> {
    let mut best: Option<FoundContact> = None;
    for candidate in candidates {
        let Some(found) = body_contact(ctx, rec, x_end_m, own, candidate)? else {
            continue;
        };
        if best.as_ref().is_none_or(|b| found.t_rel_s < b.t_rel_s) {
            best = Some(found);
        }
    }
    Ok(best)
}

/// Premier contact du sous-pas `rec` avec le candidat `c` (voir [`detect_in_substep`]).
fn body_contact(
    ctx: &StepContext,
    rec: &[f64; RECORD_STRIDE],
    x_end_m: [f64; 3],
    own: &TestMassProps,
    c: &Candidate,
) -> Result<Option<FoundContact>, SimError> {
    let (t0, dt, j) = (rec[0], rec[1], c.body);
    let r_sum = ctx.radius_m[j] + own.radius_m;
    if !(r_sum > 0.0) {
        return Ok(None);
    }
    let r0 = gap([rec[2], rec[3], rec[4]], c.position_m);
    let w0 = gap([rec[5], rec[6], rec[7]], c.velocity_m_per_s);
    let mu_sum = ctx.gm_m3_per_s2[j] + own.gm_m3_per_s2;
    let approaching = is_encounter_candidate(r0, w0, r_sum, mu_sum);
    let end_distance = || Ok(length(gap(x_end_m, body_position(ctx, t0 + dt, j)?)));
    let near_ends = || -> Result<bool, SimError> {
        Ok(length(r0).min(end_distance()?) < CONTACT_ENDPOINT_DISTANCE_MULTIPLE * r_sum)
    };
    if !(approaching || near_ends()?) {
        return Ok(None);
    }
    let failure: Cell<Option<SimError>> = Cell::new(None);
    let distance = |t: f64| match body_position(ctx, t, j) {
        Ok(bp) => length(gap(eval_record(rec, ((t - t0) / dt).min(1.0)).0, bp)),
        Err(e) => {
            failure.set(Some(e));
            f64::NAN
        }
    };
    let crossing = first_inward_crossing(&distance, r_sum, t0, t0 + dt);
    if let Some(e) = failure.take() {
        return Err(e);
    }
    Ok(crossing.map(|t_c| {
        let (x, v) = eval_record(rec, ((t_c - t0) / dt).min(1.0));
        FoundContact {
            t_rel_s: t_c,
            body: j,
            x,
            v,
        }
    }))
}
/// Gèle la particule dans son état au contact : elle ne fait plus de pas (`propagate_particle` rend la main
/// immédiatement).
pub(super) fn freeze(p: &mut ParticleState, c: &FoundContact) {
    p.x = c.x;
    p.v = c.v;
    p.contact = Some(ParticleContact {
        t_rel_s: c.t_rel_s,
        body: c.body,
    });
}

/// Gèle la particule à l'instant `t_rel_s` dans son état courant (départ en recouvrement).
pub(super) fn freeze_in_place(p: &mut ParticleState, t_rel_s: f64, body: usize) {
    p.contact = Some(ParticleContact { t_rel_s, body });
}
