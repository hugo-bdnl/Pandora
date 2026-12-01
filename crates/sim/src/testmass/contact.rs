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
use crate::tidal::{contact_predicted, fluid_roche_limit_m, roche_pair_eligible};

use super::encounter::{osculating_shell, shells_overlap, step_limit_s};
use super::particle::{ParticleState, RECORD_STRIDE, StepContext, eval_record};
use super::ring::{PolynomialRing, RingEntry, eval_body_position_q, eval_body_q};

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

/// Contacts avec les MEMBRES d'un système (lot 1d d'E1.2, EF-24, règle P-B). Un indice de corps `j >= ctx.gm_m3_per_s2.len()`
/// est un corps VIRTUEL : le membre `j - n` de la liste plate des membres des systèmes de `ctx.pb` (systèmes dans l'ordre de
/// `PbConfig::systems`, membres dans l'ordre de leurs orbites, la planète en tête). Il n'existe que pour les contacts : sa
/// position est `r_B(t) + rho(t)` (anneau annexe), son rayon celui de son orbite, son GM celui du membre.
fn member_slot(ctx: &StepContext, j: usize) -> Option<(usize, usize)> {
    let mut k = j.checked_sub(ctx.gm_m3_per_s2.len())?;
    for (s, sys) in ctx.pb?.systems.iter().enumerate() {
        let m = sys.member_orbits.len();
        if k < m {
            return Some((s, k));
        }
        k -= m;
    }
    None
}

/// GM du corps `j` (réel ou virtuel).
fn body_gm(ctx: &StepContext, j: usize) -> f64 {
    match member_slot(ctx, j) {
        Some((s, m)) => ctx
            .pb
            .and_then(|pb| pb.systems.get(s))
            .map_or(0.0, |sys| sys.member_gm_m3_per_s2[m]),
        None => ctx.gm_m3_per_s2[j],
    }
}

/// Rayon du corps `j` (réel ou virtuel).
fn body_radius(ctx: &StepContext, j: usize) -> f64 {
    match member_slot(ctx, j) {
        Some((s, m)) => ctx
            .pb
            .and_then(|pb| pb.systems.get(s))
            .map_or(0.0, |sys| sys.member_orbits[m].radius_m),
        None => ctx.radius_m[j],
    }
}

/// Position du membre `m` du système `s` à `t_rel_s` : `r_B + rho`.
fn member_position(
    ctx: &StepContext,
    t_rel_s: f64,
    s: usize,
    m: usize,
) -> Result<[f64; 3], SimError> {
    let sys = ctx
        .pb
        .and_then(|pb| pb.systems.get(s))
        .ok_or_else(|| SimError::Invalid("P-B : système absent".into()))?;
    let index = ctx.ring.index_at_rel(t_rel_s, ctx.grid_origin_tdb_s)?;
    let entry = ctx
        .ring
        .entry(index)
        .ok_or_else(|| SimError::Invalid("anneau : entrée absente".into()))?;
    let h = PolynomialRing::h_in(entry, t_rel_s, ctx.grid_origin_tdb_s);
    let b = eval_body_position_q(entry, h.min(1.0), sys.barycentre);
    let ring = ctx
        .ring
        .attached(s)
        .ok_or_else(|| SimError::Invalid("P-B : anneau annexe absent".into()))?;
    let sub_index = ring.index_at_rel(t_rel_s, ctx.grid_origin_tdb_s)?;
    let sub = ring
        .entry(sub_index)
        .ok_or_else(|| SimError::Invalid("P-B : entrée annexe absente".into()))?;
    let hs = PolynomialRing::h_in(sub, t_rel_s, ctx.grid_origin_tdb_s);
    let rho = eval_body_position_q(sub, hs.min(1.0), m);
    Ok(std::array::from_fn(|c| b[c] + rho[c]))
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
    let (pp, pv) = eval_body_q(entry, h, index);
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
    let retained = super::pb::retention(ctx, entry, h, p);
    let mut scan = EncounterScan {
        limit_s: retained.dt_in_s,
        contact_body: None,
    };
    for j in 0..ctx.gm_m3_per_s2.len() {
        // Le barycentre d'un système retenu est remplacé par ses membres (D118, § 5.1).
        if super::pb::is_skipped(retained.skip, j) {
            continue;
        }
        if !is_candidate(ctx, entry, primary.as_ref(), j) {
            continue;
        }
        let (bp, bv) = match primary {
            Some(view) if view.index == j => (view.position_m, view.velocity_m_per_s),
            _ => eval_body_q(entry, h, j),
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
    // Membres des systèmes retenus : candidats de contact (corps virtuels). Leur limiteur de pas est celui de
    // `member_encounter_limit_s` ci-dessous, pas celui des corps du global.
    if retained.mask != 0
        && let Some(pb) = ctx.pb
    {
        let mut virtual_index = ctx.gm_m3_per_s2.len();
        for (s, sys) in pb.systems.iter().enumerate() {
            let count = sys.member_orbits.len();
            if (retained.mask >> s) & 1 == 1 {
                let (b, bv) = eval_body_q(entry, h, sys.barycentre);
                let ring = ctx
                    .ring
                    .attached(s)
                    .ok_or_else(|| SimError::Invalid("P-B : anneau annexe absent".into()))?;
                let index = ring.index_at_rel(t_rel_s, ctx.grid_origin_tdb_s)?;
                let sub = ring
                    .entry(index)
                    .ok_or_else(|| SimError::Invalid("P-B : entrée annexe absente".into()))?;
                let hs = PolynomialRing::h_in(sub, t_rel_s, ctx.grid_origin_tdb_s);
                for (m, orbit) in sys.member_orbits.iter().enumerate() {
                    let (rho, drho) = eval_body_q(sub, hs, m);
                    let pos: [f64; 3] = std::array::from_fn(|c| b[c] + rho[c]);
                    let vel: [f64; 3] = std::array::from_fn(|c| bv[c] + drho[c]);
                    candidates.push(Candidate {
                        body: virtual_index + m,
                        position_m: pos,
                        velocity_m_per_s: vel,
                    });
                    let touching_m = orbit.radius_m + p.props.radius_m;
                    if scan.contact_body.is_none()
                        && squared_distance(p, pos) <= touching_m * touching_m
                    {
                        scan.contact_body = Some(virtual_index + m);
                    }
                }
            }
            virtual_index += count;
        }
    }
    if retained.mask != 0 {
        scan.limit_s = scan.limit_s.min(super::pb::member_encounter_limit_s(
            ctx,
            retained.mask,
            entry,
            h,
            p,
            t_rel_s,
        )?);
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
    if let Some((s, m)) = member_slot(ctx, body) {
        return member_position(ctx, t_rel_s, s, m);
    }
    let index = ctx.ring.index_at_rel(t_rel_s, ctx.grid_origin_tdb_s)?;
    let entry = ctx
        .ring
        .entry(index)
        .ok_or_else(|| SimError::Invalid("anneau : entrée absente".into()))?;
    let h = PolynomialRing::h_in(entry, t_rel_s, ctx.grid_origin_tdb_s);
    Ok(eval_body_position_q(entry, h.min(1.0), body))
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
    detect_in_substep_from(ctx, rec, x_end_m, own, candidates, f64::NEG_INFINITY)
}

/// Comme [`detect_in_substep`], mais seule la partie du sous-pas postérieure à `from_rel_s` est examinée (propriétés
/// posées à cet instant, lot P6c1 M2) : un contact déjà « dedans » à `from_rel_s` est daté `from_rel_s`.
///
/// # Errors
/// L'anneau ne couvre pas le sous-pas.
pub(super) fn detect_in_substep_from(
    ctx: &StepContext,
    rec: &[f64; RECORD_STRIDE],
    x_end_m: [f64; 3],
    own: &TestMassProps,
    candidates: &[Candidate],
    from_rel_s: f64,
) -> Result<Option<FoundContact>, SimError> {
    let mut best: Option<FoundContact> = None;
    for candidate in candidates {
        let Some(found) = body_contact(ctx, rec, x_end_m, own, candidate, from_rel_s)? else {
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
    from_rel_s: f64,
) -> Result<Option<FoundContact>, SimError> {
    let r_sum = body_radius(ctx, c.body) + own.radius_m;
    if !(r_sum > 0.0) {
        return Ok(None);
    }
    let mu_sum = body_gm(ctx, c.body) + own.gm_m3_per_s2;
    first_crossing(ctx, rec, x_end_m, c, (r_sum, mu_sum), from_rel_s)
}

/// Premier franchissement vers l'intérieur du rayon `radius_m` (> 0) autour du candidat `c` dans le sous-pas `rec` :
/// filtre (approche et `b_lin < 2 R_cap` sous `mu_m3_per_s2`, ou distance minimale aux extrémités `< 2 radius_m`), puis
/// [`first_inward_crossing`] sur la sortie dense. Commun au contact (`R_j + R_p`) et à l'entrée de Roche (`a_fluide`).
fn first_crossing(
    ctx: &StepContext,
    rec: &[f64; RECORD_STRIDE],
    x_end_m: [f64; 3],
    c: &Candidate,
    (radius_m, mu_m3_per_s2): (f64, f64),
    from_rel_s: f64,
) -> Result<Option<FoundContact>, SimError> {
    let (t0, dt, j) = (rec[0], rec[1], c.body);
    let r0 = gap([rec[2], rec[3], rec[4]], c.position_m);
    let w0 = gap([rec[5], rec[6], rec[7]], c.velocity_m_per_s);
    let approaching = is_encounter_candidate(r0, w0, radius_m, mu_m3_per_s2);
    let end_distance = || Ok(length(gap(x_end_m, body_position(ctx, t0 + dt, j)?)));
    let near_ends = || -> Result<bool, SimError> {
        Ok(length(r0).min(end_distance()?) < CONTACT_ENDPOINT_DISTANCE_MULTIPLE * radius_m)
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
    let crossing = first_inward_crossing(&distance, radius_m, t0.max(from_rel_s), t0 + dt);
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

// ---------------------------------------------------------------------------------------------------------
// Entrées sous la limite de Roche (lot P6e1 ; impacts.md § Règle sans état, R-1 à R-4). Lecture seule, sans état par
// paire : une entrée est un franchissement `d > a_fluide` -> `d <= a_fluide` dans un sous-pas avant (réarmement
// implicite à la sortie), ou l'examen « à l'instant » d'un événement (R-2 b).

/// Entrée d'une masse-test sous la limite de Roche d'un corps massif, gardée dans l'état de la particule (donc dans
/// les snapshots) pour le bloc courant.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParticleTidalEntry {
    /// Instant de l'entrée, relatif à l'origine de grille `t_g`, s.
    pub t_rel_s: f64,
    /// Indice du corps massif `P` (indice de l'anneau).
    pub body: usize,
}

/// `a_fluide` de la paire (corps `j`, particule `own`) si elle est éligible (R-1) : rayon et GM de la particule
/// connus (sinon aucune limite), `mu_S <= 0,1 mu_P`, rayon du corps > 0.
fn roche_limit_m(ctx: &StepContext, j: usize, own: &TestMassProps) -> Option<f64> {
    if !(own.radius_m > 0.0 && own.gm_m3_per_s2 > 0.0) {
        return None;
    }
    let mu_p = ctx.gm_m3_per_s2[j];
    if !roche_pair_eligible(mu_p, own.gm_m3_per_s2, ctx.radius_m[j], own.radius_m) {
        return None;
    }
    let limit = fluid_roche_limit_m(own.radius_m, mu_p, own.gm_m3_per_s2);
    (limit > 0.0).then_some(limit)
}

/// État du corps massif `body` à l'instant relatif `t_rel_s` (position, vitesse).
fn body_state(
    ctx: &StepContext,
    t_rel_s: f64,
    body: usize,
) -> Result<([f64; 3], [f64; 3]), SimError> {
    let index = ctx.ring.index_at_rel(t_rel_s, ctx.grid_origin_tdb_s)?;
    let entry = ctx
        .ring
        .entry(index)
        .ok_or_else(|| SimError::Invalid("anneau : entrée absente".into()))?;
    let h = PolynomialRing::h_in(entry, t_rel_s, ctx.grid_origin_tdb_s);
    Ok(eval_body_q(entry, h.min(1.0), body))
}

/// Ajoute l'entrée si `(t_rel_s, body)` n'y est pas déjà (un même examen peut être demandé deux fois).
fn push_entry(out: &mut Vec<ParticleTidalEntry>, entry: ParticleTidalEntry) {
    if !out.contains(&entry) {
        out.push(entry);
    }
}

/// Entrées (a) du sous-pas accepté `rec` (sens avant) : pour chaque candidat éligible, premier franchissement de
/// `a_fluide` depuis l'extérieur, sans contact prévu à cet instant (R-3, `mu_rel = mu_P` : la masse-test ne tire pas
/// sur `P`). Coût nul pour une particule sans rayon ou sans GM connus (aucune limite).
///
/// # Errors
/// L'anneau ne couvre pas le sous-pas.
pub(super) fn detect_tidal_entries(
    ctx: &StepContext,
    rec: &[f64; RECORD_STRIDE],
    x_end_m: [f64; 3],
    own: &TestMassProps,
    candidates: &[Candidate],
    out: &mut Vec<ParticleTidalEntry>,
) -> Result<(), SimError> {
    detect_tidal_entries_from(ctx, rec, x_end_m, own, candidates, f64::NEG_INFINITY, out)
}

/// Comme [`detect_tidal_entries`], restreint à la partie du sous-pas postérieure à `from_rel_s`.
///
/// # Errors
/// L'anneau ne couvre pas le sous-pas.
pub(super) fn detect_tidal_entries_from(
    ctx: &StepContext,
    rec: &[f64; RECORD_STRIDE],
    x_end_m: [f64; 3],
    own: &TestMassProps,
    candidates: &[Candidate],
    from_rel_s: f64,
    out: &mut Vec<ParticleTidalEntry>,
) -> Result<(), SimError> {
    if !(own.radius_m > 0.0 && own.gm_m3_per_s2 > 0.0) {
        return Ok(());
    }
    for c in candidates {
        // Pas d'entrée de Roche sur un membre (virtuel) au lot 1d.
        if c.body >= ctx.gm_m3_per_s2.len() {
            continue;
        }
        let Some(limit) = roche_limit_m(ctx, c.body, own) else {
            continue;
        };
        let start = gap([rec[2], rec[3], rec[4]], c.position_m);
        if length(start) <= limit {
            continue; // déjà dedans : pas de franchissement (R-4 : réarmé à la sortie)
        }
        let mu_p = ctx.gm_m3_per_s2[c.body];
        let Some(found) = first_crossing(ctx, rec, x_end_m, c, (limit, mu_p), from_rel_s)? else {
            continue;
        };
        let (bp, bv) = body_state(ctx, found.t_rel_s, c.body)?;
        let radius_sum = ctx.radius_m[c.body] + own.radius_m;
        if !contact_predicted(mu_p, gap(found.x, bp), gap(found.v, bv), radius_sum) {
            let entry = ParticleTidalEntry {
                t_rel_s: found.t_rel_s,
                body: c.body,
            };
            push_entry(out, entry);
        }
    }
    Ok(())
}

/// Entrées (b) « à l'instant » `t_rel_s` pour la particule d'état `(x, v)` : chaque corps massif (ou ceux de
/// `bodies`) dont elle est sous `a_fluide` recalculée, sans contact prévu (R-3). L'anneau doit couvrir `t_rel_s`.
///
/// # Errors
/// L'anneau ne couvre pas `t_rel_s`.
pub(super) fn tidal_entries_at(
    ctx: &StepContext,
    own: &TestMassProps,
    (x, v): ([f64; 3], [f64; 3]),
    t_rel_s: f64,
    bodies: Option<&[usize]>,
    out: &mut Vec<ParticleTidalEntry>,
) -> Result<(), SimError> {
    if !(own.radius_m > 0.0 && own.gm_m3_per_s2 > 0.0) {
        return Ok(());
    }
    for j in 0..ctx.gm_m3_per_s2.len() {
        if bodies.is_some_and(|list| !list.contains(&j)) {
            continue;
        }
        let Some(limit) = roche_limit_m(ctx, j, own) else {
            continue;
        };
        let (bp, bv) = body_state(ctx, t_rel_s, j)?;
        let (r, w) = (gap(x, bp), gap(v, bv));
        let radius_sum = ctx.radius_m[j] + own.radius_m;
        if length(r) <= limit && !contact_predicted(ctx.gm_m3_per_s2[j], r, w, radius_sum) {
            push_entry(out, ParticleTidalEntry { t_rel_s, body: j });
        }
    }
    Ok(())
}
