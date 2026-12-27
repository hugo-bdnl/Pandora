//! Survenues et résolution des contacts de la région N-corps (lot P6c1 ; ADR-0009 règle 5, ADR-0023 points 1 à 3 ;
//! modele-dynamique.md § Détection de collision continue et § Confirmation d'un contact après la coupe, `TOL-54`).
//!
//! Sous-module de `nbody` (accès aux champs privés de la région). Trois choses :
//! - la COUPE exacte à `t_e` ([`NBodyRegion::hard_sync`], événements massifs, impact, résolution) : le massif est repris
//!   du pas naturel qui contient `t_e` puis coupé en `t_e` (EF-14), les masses-tests repartent d'un état commun donné
//!   et sont propagées jusqu'à `t_e` avec une coupe exacte ;
//! - les SURVENUES ([`NBodyRegion::occurrences`]) : valider sans changer l'instant de la région et rendre les contacts
//!   (massif–massif connu par la production, masse-test–massif gelés par le propagateur) d'instant dans
//!   `[instant de la région, t]` ;
//! - la RÉSOLUTION ([`NBodyRegion::resolve`], règle 5) : coupe à `t_c`, reprise à un contact antérieur de plus de
//!   `CONTACT_TIME_TOLERANCE_S`, sinon confirmation des paires dont la distance exacte est dans le critère.
//!
//! Une particule gelée en contact ne recule pas (`propagate_back_to` refuse) : la résolution la reprend d'un état
//! commun antérieur au contact (début du bloc, `span_start_snapshot`), qui ne la porte pas gelée, ou restaure le
//! snapshot pris au début de la résolution. Aucune particule n'est dégelée à la main. Mutation sur place : la coupe
//! remplace l'état du massif et des masses-tests (hors boucle chaude).

use std::cmp::Ordering;

use pandora_sim::constants::{
    CONTACT_CONFIRM_SLACK_M, CONTACT_DISTANCE_RELATIVE_TOLERANCE, CONTACT_TIME_TOLERANCE_S,
    MAX_CONTACT_ITERATIONS,
};
use pandora_sim::ellipsoid::ShapeBody;
use pandora_sim::testmass::TestMassProps;
use pandora_sim::{Contact, Integrator, TestMassSnapshot, earliest_contact_with_shapes};

use super::{Local, NBodyRegion, RebuildableIntegrator, sim};
use crate::error::WorldError;
use crate::region::{
    ContactResolution, Occurrence, OccurrenceScan, RegionPropagator, check_advance, invalid,
};

fn distance_m(a: [f64; 3], b: [f64; 3]) -> f64 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

/// Critère de confirmation d'un contact après la coupe (A1, modele-dynamique.md § Confirmation) : distance exacte
/// `<= (R_i + R_j)(1 + 1e-9) + 1 m`.
fn confirmation_limit_m(r_sum_m: f64) -> f64 {
    r_sum_m * (1.0 + CONTACT_DISTANCE_RELATIVE_TOLERANCE) + CONTACT_CONFIRM_SLACK_M
}

/// Ordre des survenues (ADR-0023 point 1) : instant, puis les contacts avant les entrées de Roche, puis les indices.
fn occurrence_order(a: &Occurrence, b: &Occurrence) -> Ordering {
    let key = |o: &Occurrence| match o {
        Occurrence::Contact(c) => (0, c.a, c.b),
        Occurrence::TidalEntry {
            primary, secondary, ..
        } => (1, *primary, *secondary),
        Occurrence::HierarchyBreak { system, .. } => (2, *system, 0),
        Occurrence::Wake { system, .. } => (2, *system, 1),
        Occurrence::Refreeze { system, .. } => (2, *system, 2),
        Occurrence::MoonUnbound { planet, moon, .. } => (3, *planet, *moon),
    };
    a.t_tdb_s()
        .total_cmp(&b.t_tdb_s())
        .then_with(|| key(a).cmp(&key(b)))
}

impl<I: Integrator> NBodyRegion<I> {
    /// Synchronisation dure à `t_e` exact (ADR-0009 règle 6 ; événement massif, impact) : le massif est repris du pas
    /// qui contient `t_e` puis coupé à `t_e` (EF-14), les masses-tests repartent de l'état commun qui précède et sont
    /// propagées jusqu'à `t_e` avec une coupe exacte. Avec `reset_predictors` (le champ de force devient
    /// discontinu), le prédicteur du massif et celui de toutes les masses-tests sont réinitialisés. La grille est
    /// ré-ancrée en `t_e`. Aucun événement n'est appliqué ici : l'appelant modifie ensuite l'état ou les
    /// paramètres du massif s'il y a lieu. Le contact massif en attente est effacé (la production le redétecte).
    ///
    /// # Errors
    /// `t_e` antérieur à l'instant courant ou à ce que la fenêtre retenue permet de reprendre, contact massif
    /// antérieur à `t_e` (le résoudre d'abord), échec numérique.
    pub fn hard_sync(&mut self, t_e_tdb_s: f64, reset_predictors: bool) -> Result<(), WorldError> {
        check_advance(self.time_tdb_s, t_e_tdb_s)?;
        self.cut_to(t_e_tdb_s, None, false)?;
        self.finish_cut(t_e_tdb_s, reset_predictors)
    }

    /// Première moitié de la coupe : massif coupé en `t_e`, masses-tests propagées de `tm_start` (ou de l'état commun
    /// qui commence le bloc de `t_e`) jusqu'à `t_e` avec détection. Avec `scan`, rend l'instant du contact massif le
    /// plus précoce vu sur les polynômes COUPÉS (la résolution compare à `t_e`).
    fn cut_to(
        &mut self,
        t_e_tdb_s: f64,
        tm_start: Option<TestMassSnapshot>,
        scan: bool,
    ) -> Result<Option<f64>, WorldError> {
        // Écart E1 (evenements-corps-massifs.md § 8) : le massif doit d'abord avoir atteint `t_e` par PAS NATURELS (ce
        // que fait `advance_to`), sinon `step_toward` couperait en deux un reste dans `(dt, 2 dt)` et la suite des pas
        // dépendrait de la cadence de production. Il est ensuite repris du pas naturel qui contient `t_e`.
        self.produce_until(t_e_tdb_s)?;
        // Un contact massif en attente avant `t_e` : son pas peut finir après `t_e` (le test sur le temps de
        // l'intégrateur seul ne le voit pas).
        if self.massive_contact.is_some_and(|c| c.t_tdb_s < t_e_tdb_s)
            || self.massive.time_tdb_s() < t_e_tdb_s
        {
            return Err(invalid(format!(
                "région N-corps : un contact massif précède l'instant {t_e_tdb_s} s TDB : le résoudre d'abord"
            )));
        }
        // Masses-tests : retour à l'état commun qui commence le bloc de t_e, l'anneau est conservé.
        let tm_snapshot = match tm_start {
            Some(s) => s,
            None => self.propagator.snapshot_at(t_e_tdb_s).map_err(sim)?,
        };
        self.rewind_massive_to(t_e_tdb_s)?;
        // Sous-systèmes : repris du pas qui contient `t_e` (ADR-0029 § 2) ; le global les a gardés lisibles (`prune`).
        self.rewind_subsystems_to(t_e_tdb_s)?;
        self.massive_contact = None;
        self.propagator.rewind_to(&tm_snapshot);
        let earliest = self.cut_massive_to(t_e_tdb_s, scan)?;
        self.cut_subsystems_to(t_e_tdb_s)?;
        let propagated = self.propagator.validated_time_tdb_s() < t_e_tdb_s;
        self.propagator.propagate_exact_to(t_e_tdb_s).map_err(sim)?;
        self.cut_tidal(t_e_tdb_s, propagated);
        Ok(earliest)
    }

    /// Massif : reprise du pas naturel qui contient `t_e` si l'intégrateur est déjà au-delà.
    fn rewind_massive_to(&mut self, t_e_tdb_s: f64) -> Result<(), WorldError> {
        // `time_tdb_s()` est `t_hi` : un pas IAS15 plus petit que l'ulp de `t` (deux centres presque confondus,
        // r ~ 1e-7 m, pas ~ 1e-20 s) n'avance que la compensation `t_lo`, donc `t_hi` reste égal à `t_e` alors que
        // l'état est celui d'après le choc. Une entrée de reprise d'instant >= `t_e` n'est pas une preuve qu'un pas a été
        // pris (`finish_cut`, `apply_massive` et le constructeur posent une entrée à `t_e` sans pas) ; mais restaurer
        // depuis la première entrée d'instant `t_e` est toujours juste : sans pas elle EST l'état courant (même résultat),
        // avec des micro-pas elle est l'état d'avant le choc.
        let stepped_from_te = self.resume.iter().any(|(t, _)| *t >= t_e_tdb_s);
        if self.massive.time_tdb_s() <= t_e_tdb_s && !stepped_from_te {
            return Ok(());
        }
        // L'état à `t_e` est celui d'AVANT le premier pas parti de `t_e` (les micro-pas suivants portent tous le même
        // `t_hi` et sont déjà après le choc) ; sinon le pas naturel qui contient `t_e`.
        let first_from_te = self.resume.iter().position(|(t, _)| *t >= t_e_tdb_s);
        let index = match first_from_te {
            Some(i) if self.resume[i].0 == t_e_tdb_s => i,
            _ => self
                .resume
                .iter()
                .rposition(|(t, _)| *t <= t_e_tdb_s)
                .ok_or(WorldError::OutOfRange(t_e_tdb_s))?,
        };
        let (t_start, snapshot) = {
            let entry = &self.resume[index];
            (entry.0, entry.1.clone())
        };
        self.resume.truncate(index);
        self.massive.restore(&snapshot);
        self.propagator.truncate_global_ring_from(t_start);
        Ok(())
    }

    /// Massif : pas coupés jusqu'à `t_e` (EF-14), polynômes copiés dans l'anneau. Avec `scan`, rend l'instant du
    /// contact le plus précoce vu sur ces polynômes.
    fn cut_massive_to(&mut self, t_e_tdb_s: f64, scan: bool) -> Result<Option<f64>, WorldError> {
        let mut earliest: Option<f64> = None;
        while self.massive.time_tdb_s() < t_e_tdb_s {
            let before = (self.massive.time_tdb_s(), self.massive.snapshot());
            self.massive.step_toward(t_e_tdb_s).map_err(sim)?;
            let step = self.massive.step_polynomial();
            self.propagator.push_polynomial(step).map_err(sim)?;
            self.resume.push_back(before);
            if scan {
                let cfg = self.propagator.config();
                let found = earliest_contact_with_shapes(
                    step,
                    &cfg.gm_m3_per_s2,
                    &cfg.radius_m,
                    self.propagator.body_shapes(),
                );
                earliest = match (earliest, found) {
                    (Some(a), Some(c)) => Some(a.min(c.t_tdb_s)),
                    (a, c) => a.or(c.map(|c| c.t_tdb_s)),
                };
            }
        }
        Ok(earliest)
    }

    /// Seconde moitié de la coupe : prédicteurs (option), grille ré-ancrée en `t_e`, anneau vidé, état de reprise
    /// unique, instant de la région.
    fn finish_cut(&mut self, t_e_tdb_s: f64, reset_predictors: bool) -> Result<(), WorldError> {
        // Avant que l'anneau ne soit vidé : le franchissement d'une lune dans le pas coupé (D137).
        self.note_cut_crossings(t_e_tdb_s);
        if reset_predictors {
            let state = self.massive.state();
            self.massive.reset(&state, self.forces).map_err(sim)?;
            self.propagator.reset_predictors();
        }
        self.propagator.reanchor(t_e_tdb_s).map_err(sim)?;
        self.propagator.truncate_ring_from(f64::NEG_INFINITY);
        self.finish_subsystems_cut();
        self.resume.clear();
        self.resume
            .push_back((self.massive.time_tdb_s(), self.massive.snapshot()));
        self.time_tdb_s = t_e_tdb_s;
        self.massive_contact = None;
        Ok(())
    }

    /// Les masses-tests sont synchronisées à l'instant du contact massif en attente (ADR-0023 point 3) : un instant
    /// déjà validé (région sans masse-test dont le bloc a été validé en avance) n'est pas rejoué.
    pub(super) fn sync_to_massive_contact(
        &mut self,
        t_cm_tdb_s: f64,
        tidal_from_tdb_s: f64,
    ) -> Result<(), WorldError> {
        let validated = self.propagator.validated_time_tdb_s();
        if t_cm_tdb_s >= validated {
            // Les masses-tests lisent les membres jusqu'à `t_cm` : les sous-systèmes sont coupés là (coupe dure, ADR-0029 § 2).
            // La résolution du contact les reprendra du début de leur pas (`rewind_subsystems_to`) : le résultat ne dépend pas de
            // cette coupe, qui n'a lieu que si des masses-tests la demandent.
            self.cut_subsystems_to(t_cm_tdb_s)?;
            self.with_test_mass_work(|p| p.propagate_exact_to(t_cm_tdb_s))?;
            if t_cm_tdb_s > validated {
                self.harvest_tidal(tidal_from_tdb_s, None);
                self.watch_frozen_neighbourhoods(validated)?;
            }
        }
        self.prune();
        Ok(())
    }

    /// Une masse-test est gelée en contact d'instant dans `[instant de la région, t]`.
    pub(super) fn has_test_contact_until(&self, t_tdb_s: f64) -> bool {
        self.propagator
            .contacts()
            .iter()
            .any(|c| c.t_tdb_s >= self.time_tdb_s && c.t_tdb_s <= t_tdb_s)
    }

    pub(super) fn local_of_massive(&self, index: usize) -> Result<usize, WorldError> {
        // Le barycentre d'un système vivant ou figé : la planète (membre 0), seul objet du système que le global voit.
        let planet = self.subs.as_ref().and_then(|s| {
            s.live
                .iter()
                .chain(s.frozen.iter().map(|f| &f.live))
                .find(|l| l.barycentre == index)
                .map(|l| Local::Member {
                    system: l.system,
                    member: 0,
                })
        });
        self.locals
            .iter()
            .position(|l| *l == planet.unwrap_or(Local::Massive(index)))
            .ok_or_else(|| {
                invalid(format!(
                    "région N-corps : corps massif {index} sans indice local"
                ))
            })
    }

    pub(super) fn local_of_test_mass(&self, index: usize) -> Result<usize, WorldError> {
        self.locals
            .iter()
            .position(|l| *l == Local::TestMass(index))
            .ok_or_else(|| {
                invalid(format!(
                    "région N-corps : masse-test {index} sans indice local"
                ))
            })
    }

    /// Survenues d'instant dans `[instant de la région, t]` (ADR-0023 point 1) : voir
    /// [`RegionPropagator::scan_occurrences`]. L'instant examiné est `min(t, temps validé)` : blocs validés avec
    /// détection, pas massifs produits au moins jusque-là. Un contact massif en attente le ramène à son instant (la
    /// production s'y est arrêtée).
    pub(super) fn occurrences(&mut self, t_tdb_s: f64) -> Result<OccurrenceScan, WorldError> {
        check_advance(self.time_tdb_s, t_tdb_s)?;
        // Le balayage valide en avance sans déplacer l'instant de la région : le bloc de cet instant (état lisible,
        // snapshot de la règle 5) reste gardé au-delà de la fenêtre glissante (M1 de la revue de P6c1).
        self.propagator.retain_from(Some(self.time_tdb_s));
        self.sweep_to(t_tdb_s, true, self.time_tdb_s)?;
        // Tout ce qui est connu jusqu'à `limit` est complet : blocs validés, ou arrêt au contact massif.
        let limit = t_tdb_s.min(self.propagator.validated_time_tdb_s());
        let mut out = Vec::new();
        if let Some(c) = self.massive_contact.filter(|c| c.t_tdb_s <= limit) {
            let (a, b) = (self.local_of_massive(c.a)?, self.local_of_massive(c.b)?);
            out.push(Occurrence::Contact(Contact {
                t_tdb_s: c.t_tdb_s,
                a: a.min(b),
                b: a.max(b),
            }));
        }
        for c in self.propagator.contacts() {
            if c.t_tdb_s >= self.time_tdb_s && c.t_tdb_s <= limit {
                out.push(Occurrence::Contact(Contact {
                    t_tdb_s: c.t_tdb_s,
                    a: self.local_of_contact_body(c.body)?,
                    b: self.local_of_test_mass(c.particle)?,
                }));
            }
        }
        for c in self.member_contacts() {
            if c.t_tdb_s >= self.time_tdb_s && c.t_tdb_s <= limit {
                out.push(Occurrence::Contact(c));
            }
        }
        self.tidal_occurrences(limit, &mut out)?;
        self.moon_occurrences(limit, &mut out);
        for b in self.hierarchy_breaks() {
            if b.t_tdb_s >= self.time_tdb_s && b.t_tdb_s <= limit {
                out.push(Occurrence::HierarchyBreak {
                    t_tdb_s: b.t_tdb_s,
                    system: b.system,
                    motif: b.motif,
                    member_rank: b.member_rank,
                    others_unbound_ranks: b.others_unbound_ranks,
                    others_hill_exit_ranks: b.others_hill_exit_ranks,
                });
            }
        }
        for (system, t_tdb_s, keep_awake) in self.frozen_wakes() {
            if t_tdb_s >= self.time_tdb_s && t_tdb_s <= limit {
                out.push(Occurrence::Wake {
                    t_tdb_s,
                    system,
                    keep_awake,
                });
            }
        }
        for (system, t_tdb_s) in self.frozen_refreezes() {
            if t_tdb_s >= self.time_tdb_s && t_tdb_s <= limit {
                out.push(Occurrence::Refreeze { t_tdb_s, system });
            }
        }
        out.sort_by(occurrence_order);
        // La production s'arrête au premier contact en attente, massif ou interne à un système (m-B).
        let examined_until_tdb_s = match self.pending_contact_time() {
            Some(t_c) => limit.min(t_c.max(self.time_tdb_s)),
            None => limit,
        };
        Ok(OccurrenceScan {
            examined_until_tdb_s,
            occurrences: out,
        })
    }

    /// Propriétés de contact d'une masse-test (voir [`RegionPropagator::set_contact_props`]).
    pub(super) fn set_props(
        &mut self,
        local: usize,
        props: TestMassProps,
    ) -> Result<(), WorldError> {
        match self.locals.get(local) {
            // Relues du magasin à la remise au calcul.
            Some(Local::Parked) => Ok(()),
            // À l'instant de la région (= celui de l'événement) : les contacts du bloc validé d'après lui en dépendent.
            Some(Local::TestMass(j)) => {
                let j = *j;
                self.propagator
                    .set_particle_props_at(j, self.time_tdb_s, props)
                    .map_err(sim)?;
                // R-2 b : des propriétés posées sous `a_fluide` sont une entrée à cet instant (lot P6e2).
                self.tidal_after_particle_event(j, true);
                Ok(())
            }
            Some(Local::Massive(_) | Local::Member { .. }) => Err(invalid(format!(
                "région N-corps : l'indice local {local} est un corps massif : ses propriétés passent par apply_massive"
            ))),
            None => Err(invalid(format!(
                "région N-corps : indice local {local} absent"
            ))),
        }
    }

    /// État commun d'où repartent les masses-tests pour couper à `t` : début du bloc gardé qui contient `t`
    /// (`span_start_snapshot`) ; l'état courant si `t` suit l'état commun, ou si aucun bloc n'est gardé (grille
    /// ré-ancrée à `t` : le seul contact possible est un départ en recouvrement, déjà gelé).
    fn start_snapshot(&self, t_tdb_s: f64) -> Result<TestMassSnapshot, WorldError> {
        let validated = self.propagator.validated_time_tdb_s();
        if t_tdb_s > validated {
            return Ok(self.propagator.snapshot());
        }
        match self.propagator.span_start_snapshot(t_tdb_s) {
            Ok(s) => Ok(s),
            Err(_) if self.propagator.oldest_retained_tdb_s() == validated => {
                Ok(self.propagator.snapshot())
            }
            Err(e) => Err(sim(e)),
        }
    }

    /// Contact le plus précoce, antérieur de plus de `CONTACT_TIME_TOLERANCE_S` à `t` et non antérieur à l'instant de
    /// la région : masse-test gelée ou contact massif vu sur les polynômes coupés.
    fn earlier_contact(&self, t_tdb_s: f64, cut_massive_s: Option<f64>) -> Option<f64> {
        let threshold = t_tdb_s - CONTACT_TIME_TOLERANCE_S;
        let eligible = |t: f64| t < threshold && t >= self.time_tdb_s;
        let tests = self.propagator.contacts().into_iter().map(|c| c.t_tdb_s);
        tests
            .chain(cut_massive_s)
            .filter(|t| eligible(*t))
            .min_by(f64::total_cmp)
    }

    /// Recouvrement au départ (massif dont le rayon grossit à `t_e` sur une masse-test déjà dedans) : la coupe à
    /// l'instant même de la région ne rejoue aucun pas, la masse-test n'est donc pas gelée ; la géométrie exacte fait
    /// foi, avec le même critère de confirmation. Les paires déjà confirmées ne sont pas répétées.
    fn confirm_start_overlaps(
        &self,
        state: &pandora_sim::State,
        out: &mut Vec<Contact>,
    ) -> Result<(), WorldError> {
        for (local, kind) in self.locals.iter().enumerate() {
            let Local::TestMass(j) = kind else { continue };
            let own = self.propagator.particle_props(*j).radius_m;
            let (x_m, _) = self.propagator.validated_state(*j);
            for (i, body) in state.bodies.iter().enumerate() {
                let r_sum = body.radius_m + own;
                let a = self.local_of_massive(i)?;
                // Même critère que la détection : l'ellipsoïde d'une planète aplatie, la sphère sinon (m2, passe 2 du lot 1f).
                let gap_m =
                    self.contact_distance_m(i, x_m, body.position_m, state.t_tdb_s, body.radius_m);
                if r_sum > 0.0
                    && gap_m <= confirmation_limit_m(r_sum)
                    && !out.iter().any(|c| c.a == a && c.b == local)
                {
                    out.push(Contact {
                        t_tdb_s: state.t_tdb_s,
                        a,
                        b: local,
                    });
                }
            }
        }
        Ok(())
    }

    /// Contacts internes des systèmes vivants à `t` (lot 1f, passe 2, CA-113), même critère de confirmation : planète contre lune
    /// sur l'ellipsoïde de la planète (distance signée du centre de la lune à la surface `<= R_lune`), lune contre lune et planète
    /// sans ellipsoïde en sphères. Les sous-systèmes sont coupés à `t` : leur état courant est exact.
    fn confirm_member_contacts(
        &self,
        t_tdb_s: f64,
        out: &mut Vec<Contact>,
    ) -> Result<(), WorldError> {
        let Some(subs) = self.subs.as_ref() else {
            return Ok(());
        };
        for (slot, (live, sys)) in subs.live.iter().zip(subs.set.systems()).enumerate() {
            let (rho, _) = if t_tdb_s == sys.time_tdb_s() {
                sys.current_state()
            } else {
                sys.rho_at(t_tdb_s)
                    .map_err(|_| WorldError::OutOfRange(t_tdb_s))?
            };
            let shape = self.propagator.body_shapes().iter().find(|s| {
                s.body
                    == ShapeBody::Member {
                        system: slot,
                        member: 0,
                    }
            });
            let local_of = |member: usize| {
                self.locals
                    .iter()
                    .position(|l| {
                        *l == Local::Member {
                            system: live.system,
                            member,
                        }
                    })
                    .ok_or_else(|| invalid("région N-corps : membre sans indice local"))
            };
            for a in 0..rho.len() {
                for b in (a + 1)..rho.len() {
                    let (radius_a, radius_b) = (live.orbits[a].radius_m, live.orbits[b].radius_m);
                    if !(radius_b > 0.0 && radius_a + radius_b > 0.0) {
                        continue;
                    }
                    let rel: [f64; 3] = std::array::from_fn(|c| rho[b][c] - rho[a][c]);
                    let (gap_m, r_m) = match (a, shape) {
                        (0, Some(shape)) => (shape.contact_distance_m(rel, t_tdb_s, 0.0), radius_b),
                        _ => (
                            (rel[0] * rel[0] + rel[1] * rel[1] + rel[2] * rel[2]).sqrt(),
                            radius_a + radius_b,
                        ),
                    };
                    if gap_m <= confirmation_limit_m(r_m) {
                        let (la, lb) = (local_of(a)?, local_of(b)?);
                        out.push(Contact {
                            t_tdb_s,
                            a: la.min(lb),
                            b: la.max(lb),
                        });
                    }
                }
            }
        }
        Ok(())
    }

    /// Distance « de contact » de la paire massive `(i, a)`, `(j, b)` à `t` : celle de l'ellipsoïde si l'un des corps est une planète
    /// aplatie du global (la distance signée du centre de l'autre à la surface, plus le rayon de la planète, comparable à
    /// `R_i + R_j` ; `BodyShape::contact_distance_m`), la distance des centres sinon. Même critère que la détection
    /// (`earliest_contact_with_shapes`) ; si les deux corps ont une forme, celle du plus petit indice.
    fn massive_pair_gap_m(
        &self,
        (i, a): (usize, &pandora_sim::BodyState),
        (j, b): (usize, &pandora_sim::BodyState),
        t_tdb_s: f64,
    ) -> f64 {
        let shape_of = |k: usize| {
            self.propagator
                .body_shapes()
                .iter()
                .find(|s| s.body == ShapeBody::Global(k))
        };
        if let Some(shape) = shape_of(i) {
            let rel = std::array::from_fn(|c| b.position_m[c] - a.position_m[c]);
            return shape.contact_distance_m(rel, t_tdb_s, a.radius_m);
        }
        if let Some(shape) = shape_of(j) {
            let rel = std::array::from_fn(|c| a.position_m[c] - b.position_m[c]);
            return shape.contact_distance_m(rel, t_tdb_s, b.radius_m);
        }
        distance_m(a.position_m, b.position_m)
    }

    /// Paires en contact à `t` (état massif coupé à `t`) selon le critère de confirmation, triées `(a, b)`.
    fn confirmed_contacts(&self, t_tdb_s: f64) -> Result<Vec<Contact>, WorldError> {
        let state = self.massive.state();
        if state.t_tdb_s != t_tdb_s {
            return Err(invalid(
                "région N-corps : l'état massif coupé n'est pas à l'instant du contact (EF-14)",
            ));
        }
        let mut out = Vec::new();
        for (i, a) in state.bodies.iter().enumerate() {
            for (j, b) in state.bodies.iter().enumerate().skip(i + 1) {
                let r_sum = a.radius_m + b.radius_m;
                if r_sum > 0.0
                    && self.massive_pair_gap_m((i, a), (j, b), t_tdb_s)
                        <= confirmation_limit_m(r_sum)
                {
                    out.push(Contact {
                        t_tdb_s,
                        a: self.local_of_massive(i)?,
                        b: self.local_of_massive(j)?,
                    });
                }
            }
        }
        for c in self.propagator.contacts() {
            if c.t_tdb_s < self.time_tdb_s {
                continue;
            }
            let (body_position_m, body_radius_m) = self.contact_body_geometry(&state, c.body)?;
            let r_sum = body_radius_m + self.propagator.particle_props(c.particle).radius_m;
            let (x_m, _) = self.propagator.validated_state(c.particle);
            let gap_m =
                self.contact_distance_m(c.body, x_m, body_position_m, t_tdb_s, body_radius_m);
            if gap_m <= confirmation_limit_m(r_sum) {
                out.push(Contact {
                    t_tdb_s,
                    a: self.local_of_contact_body(c.body)?,
                    b: self.local_of_test_mass(c.particle)?,
                });
            }
        }
        self.confirm_member_contacts(t_tdb_s, &mut out)?;
        if t_tdb_s == self.time_tdb_s {
            self.confirm_start_overlaps(&state, &mut out)?;
        }
        out.sort_by_key(|c| (c.a, c.b));
        Ok(out)
    }
}

impl<I: RebuildableIntegrator + 'static> NBodyRegion<I>
where
    I::Snapshot: Sync,
{
    /// Règle 5 (voir [`RegionPropagator::resolve_contact`]) : `saved` est le snapshot pris au début ; chaque coupe
    /// qui trouve un contact antérieur restaure `saved` puis recommence à ce contact (huit coupes au plus ; à la
    /// dernière, ce qui est en contact à `t` est confirmé avec le même critère).
    pub(super) fn resolve(&mut self, t_c_tdb_s: f64) -> Result<ContactResolution, WorldError> {
        check_advance(self.time_tdb_s, t_c_tdb_s)?;
        let saved = RegionPropagator::snapshot(self);
        let mut t = t_c_tdb_s;
        for iteration in 1..=MAX_CONTACT_ITERATIONS {
            let start = self.start_snapshot(t)?;
            let cut_massive = self.cut_to(t, Some(start), true)?;
            let earlier = if iteration < MAX_CONTACT_ITERATIONS {
                self.earlier_contact(t, cut_massive)
            } else {
                None
            };
            if let Some(t_earlier) = earlier {
                RegionPropagator::restore(self, &*saved)?;
                t = t_earlier;
                continue;
            }
            let contacts = self.confirmed_contacts(t)?;
            self.finish_cut(t, false)?;
            return Ok(ContactResolution {
                t_tdb_s: t,
                contacts,
                iterations: iteration,
            });
        }
        Err(invalid(
            "région N-corps : MAX_CONTACT_ITERATIONS épuisé sans confirmation",
        ))
    }
}
