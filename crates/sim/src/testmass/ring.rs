//! Anneau de polynômes des pas massifs acceptés (lot P3 ; ADR-0009 règle 1 ; masses-tests-pas-decouples.md § 2.2).
//!
//! Structure de données pure : entrées ordonnées et contiguës, chacune une COPIE privée de la sortie dense d'un pas
//! massif. Elle sert au côté massif (images, retour arrière) et aux masses-tests (positions massives aux nœuds de
//! leurs sous-pas).
//!
//! La capacité n'est le paramètre d'aucun résultat : l'anneau ne garde que ce qu'on lui demande (`drop_before`) et un
//! résultat ne dépend jamais du nombre d'entrées retenues (ADR-0009 règle 9, testé). Les temps des entrées sont en TDB
//! absolu, mais toutes les recherches du schéma des masses-tests se font en temps RELATIFS à l'origine de grille `t_g`
//! (l'ulp d'un TDB proche de J2000 + 100 ans vaut 4,8 x 10^-7 s, § 2.2) : la différence `t0 - t_g` de deux doubles
//! voisins est exacte.
// `!(x > y)` : volontairement sensible au NaN ; indices = arithmétique de composantes entrelacées.
#![allow(clippy::needless_range_loop, clippy::neg_cmp_op_on_partial_ord)]

use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

use crate::state::SimError;
use crate::step_polynomial::StepPolynomial;

/// Tolérance sur la fin de la dernière entrée, s : un nœud d'un sous-pas qui finit sur la fin d'un pas coupé peut la
/// dépasser d'un arrondi.
const END_TOLERANCE_S: f64 = 1.0e-3;

/// Une entrée de l'anneau : le polynôme du pas et les coquilles de rencontre des corps massifs à son début
/// (calculées une fois par l'appelant, lues par toutes les masses-tests).
#[derive(Debug, Clone)]
pub struct RingEntry {
    pub poly: StepPolynomial,
    /// Par corps : `[q, Q, m]` (périhélie, aphélie osculateurs et marge, m), voir `encounter::body_shells`.
    pub shells: Vec<[f64; 3]>,
    /// Plafond local des paires au début du pas, s (§ 6.4 d'evenements-corps-massifs.md, `pair_cap.rs`) ; infini sans
    /// étoile compagne et hors de l'anneau global des masses-tests.
    pub pair_cap_s: f64,
    /// Quotients des séries de la sortie dense (`b_k / (k + 2)`, `b_k / ((k + 2)(k + 3))`), calculés à la première
    /// lecture par [`eval_body_q`] ou [`eval_positions_q`] : les mêmes divisions qu'[`eval_body`], faites une fois par
    /// entrée au lieu d'une fois par évaluation (mêmes bits). Pur calcul de l'entrée, identique quel que soit le fil.
    quotients: OnceLock<Quotients>,
}

/// Quotients de la sortie dense d'une entrée (voir [`RingEntry`]).
#[derive(Debug, Clone)]
struct Quotients {
    /// `x_series` : 8 jeux de `len` : `a0 / 2`, `b0 / 6`, `b1 / 12`, ..., `b6 / 72`.
    x: Vec<f64>,
    /// `v_series` : 7 jeux de `len` : `b0 / 2`, `b1 / 3`, ..., `b6 / 8` (le terme `a0` se lit dans le polynôme).
    v: Vec<f64>,
}

impl Quotients {
    fn of(p: &StepPolynomial) -> Self {
        let m = p.len();
        let b = &p.b;
        let mut x = vec![0.0; 8 * m];
        let mut v = vec![0.0; 7 * m];
        for i in 0..m {
            x[i] = p.acceleration_m_per_s2[i] / 2.0;
            x[m + i] = b[i] / 6.0;
            x[2 * m + i] = b[m + i] / 12.0;
            x[3 * m + i] = b[2 * m + i] / 20.0;
            x[4 * m + i] = b[3 * m + i] / 30.0;
            x[5 * m + i] = b[4 * m + i] / 42.0;
            x[6 * m + i] = b[5 * m + i] / 56.0;
            x[7 * m + i] = b[6 * m + i] / 72.0;
            v[i] = b[i] / 2.0;
            v[m + i] = b[m + i] / 3.0;
            v[2 * m + i] = b[2 * m + i] / 4.0;
            v[3 * m + i] = b[3 * m + i] / 5.0;
            v[4 * m + i] = b[4 * m + i] / 6.0;
            v[5 * m + i] = b[5 * m + i] / 7.0;
            v[6 * m + i] = b[6 * m + i] / 8.0;
        }
        Self { x, v }
    }
}

impl RingEntry {
    fn quotients(&self) -> &Quotients {
        self.quotients.get_or_init(|| Quotients::of(&self.poly))
    }
}

/// File ordonnée des polynômes produits (voir le module).
#[derive(Debug, Clone)]
pub struct PolynomialRing {
    bodies: usize,
    /// Entrées partagées (`Arc`) : un anneau annexe des masses-tests tient la MÊME entrée que l'anneau du sous-système
    /// (pas de copie du polynôme ; les entrées sont immuables, seul le cache des quotients, pur, s'y remplit).
    entries: VecDeque<Arc<RingEntry>>,
    /// Anneaux annexes : un par sous-système (membres, règle P-B, prototype B0, ADR-0029 § 5). Vide hors sous-systèmes :
    /// aucun comportement ne change.
    attached: Vec<PolynomialRing>,
    /// Indice de la dernière recherche réussie : les nœuds successifs d'une même lecture tombent presque toujours dans
    /// la même entrée ou la suivante. Pur accélérateur : il n'est jamais cru sans vérification (voir
    /// [`Self::index_at_rel`]), donc aucun résultat n'en dépend (les fils peuvent se le disputer).
    search_hint: SearchHint,
}

/// Indice de recherche partagé entre fils ; un clone repart du même indice.
#[derive(Debug, Default)]
struct SearchHint(AtomicUsize);

impl Clone for SearchHint {
    fn clone(&self) -> Self {
        Self(AtomicUsize::new(self.0.load(Ordering::Relaxed)))
    }
}

impl PolynomialRing {
    /// Anneau vide pour `bodies` corps massifs.
    pub fn new(bodies: usize) -> Self {
        Self {
            bodies,
            entries: VecDeque::new(),
            attached: Vec::new(),
            search_hint: SearchHint::default(),
        }
    }

    /// Anneau vide pour `bodies` corps massifs, avec un anneau annexe vide par élément de `member_counts` (nombre de
    /// membres du sous-système).
    pub fn with_attached(bodies: usize, member_counts: &[usize]) -> Self {
        Self {
            bodies,
            entries: VecDeque::new(),
            attached: member_counts.iter().map(|&n| Self::new(n)).collect(),
            search_hint: SearchHint::default(),
        }
    }

    /// Remplace les anneaux annexes (vides), sans toucher au global (suspension de systèmes, ADR-0033 § 3).
    pub(super) fn reattach(&mut self, member_counts: &[usize]) {
        self.attached = member_counts.iter().map(|&n| Self::new(n)).collect();
    }

    /// Anneau annexe du sous-système `k`.
    pub fn attached(&self, k: usize) -> Option<&PolynomialRing> {
        self.attached.get(k)
    }

    /// Ajoute le polynôme `poly` du sous-système `k` à son anneau annexe (sans coquilles : jamais candidat).
    ///
    /// # Errors
    /// Sous-système inexistant, ou refus de [`Self::push`].
    pub fn push_attached(&mut self, k: usize, poly: &StepPolynomial) -> Result<(), SimError> {
        let ring = self
            .attached
            .get_mut(k)
            .ok_or_else(|| SimError::Invalid(format!("anneau annexe {k} inexistant")))?;
        let shells = vec![[f64::INFINITY, f64::NEG_INFINITY, 0.0]; ring.bodies];
        ring.push(poly, shells)
    }

    /// Ajoute l'entrée `entry` d'un anneau de sous-système à l'anneau annexe `k`, sans copie (ses coquilles, jamais lues
    /// côté annexe, sont celles du sous-système).
    ///
    /// # Errors
    /// Sous-système inexistant, ou refus de [`Self::push_shared`].
    pub fn push_attached_shared(
        &mut self,
        k: usize,
        entry: &Arc<RingEntry>,
    ) -> Result<(), SimError> {
        self.attached
            .get_mut(k)
            .ok_or_else(|| SimError::Invalid(format!("anneau annexe {k} inexistant")))?
            .push_shared(entry)
    }

    /// Retire des anneaux annexes ce qui finit avant `t_tdb_s` (ne change aucun résultat).
    pub fn drop_attached_before(&mut self, t_tdb_s: f64) {
        for ring in &mut self.attached {
            ring.drop_before(t_tdb_s);
        }
    }

    /// Nombre de corps massifs.
    pub fn bodies(&self) -> usize {
        self.bodies
    }

    /// Nombre d'entrées retenues.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Vrai si l'anneau est vide.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Début de la plus ancienne entrée, s TDB.
    pub fn start_tdb_s(&self) -> Option<f64> {
        self.entries.front().map(|e| e.poly.t0_tdb_s)
    }

    /// Fin de la dernière entrée, s TDB (`t0 + dt`).
    pub fn end_tdb_s(&self) -> Option<f64> {
        self.entries.back().map(|e| e.poly.t0_tdb_s + e.poly.dt_s)
    }

    /// Entrée d'indice `index`.
    pub fn entry(&self, index: usize) -> Option<&RingEntry> {
        self.entries.get(index).map(|e| &**e)
    }

    /// Entrée partagée d'indice `index` (pour [`Self::push_attached_shared`]).
    pub fn shared_entry(&self, index: usize) -> Option<&Arc<RingEntry>> {
        self.entries.get(index)
    }

    /// Ajoute une copie de `poly` à la fin. Le pas doit commencer où le précédent finit (à 1 ms près).
    ///
    /// # Errors
    /// Nombre de corps différent, pas non fini ou non positif, trou ou recouvrement avec l'entrée précédente.
    pub fn push(&mut self, poly: &StepPolynomial, shells: Vec<[f64; 3]>) -> Result<(), SimError> {
        self.push_capped(poly, shells, f64::INFINITY)
    }

    /// Comme [`Self::push`], avec le plafond local des paires du pas (s).
    ///
    /// # Errors
    /// Celles de [`Self::push`].
    pub(super) fn push_capped(
        &mut self,
        poly: &StepPolynomial,
        shells: Vec<[f64; 3]>,
        pair_cap_s: f64,
    ) -> Result<(), SimError> {
        self.check_next(poly, shells.len())?;
        self.entries.push_back(Arc::new(RingEntry {
            poly: poly.clone(),
            shells,
            pair_cap_s,
            quotients: OnceLock::new(),
        }));
        Ok(())
    }

    /// Ajoute l'entrée `entry` d'un autre anneau SANS la copier (mêmes contrôles que [`Self::push`]).
    ///
    /// # Errors
    /// Celles de [`Self::push`].
    pub fn push_shared(&mut self, entry: &Arc<RingEntry>) -> Result<(), SimError> {
        self.check_next(&entry.poly, entry.shells.len())?;
        self.entries.push_back(Arc::clone(entry));
        Ok(())
    }

    /// Contrôles d'une entrée candidate (composantes, pas, coquilles, contiguïté).
    fn check_next(&self, poly: &StepPolynomial, shells: usize) -> Result<(), SimError> {
        if poly.len() != 3 * self.bodies {
            return Err(SimError::Invalid(format!(
                "anneau : polynôme de {} composantes, {} attendues",
                poly.len(),
                3 * self.bodies
            )));
        }
        if !(poly.dt_s.is_finite() && poly.dt_s > 0.0 && poly.t0_tdb_s.is_finite()) {
            return Err(SimError::Invalid(
                "anneau : début ou durée de pas invalide".into(),
            ));
        }
        if shells != self.bodies {
            return Err(SimError::Invalid(
                "anneau : une coquille par corps massif est exigée".into(),
            ));
        }
        if let Some(end) = self.end_tdb_s()
            && !((poly.t0_tdb_s - end).abs() <= END_TOLERANCE_S)
        {
            return Err(SimError::Invalid(format!(
                "anneau : le pas commence à {} et ne suit pas la fin {end} de l'anneau",
                poly.t0_tdb_s
            )));
        }
        Ok(())
    }

    /// Indice de l'entrée de plus grand `t0_k - t_g <= t_rel_s` (recherche dichotomique). Le dernier pas inclut sa
    /// borne de fin ; l'instant ne doit pas être antérieur à l'anneau ni postérieur à sa fin.
    ///
    /// # Errors
    /// Anneau vide, instant avant le début ou après la fin.
    pub fn index_at_rel(&self, t_rel_s: f64, t_g_tdb_s: f64) -> Result<usize, SimError> {
        let starts_by = |e: &Arc<RingEntry>| e.poly.t0_tdb_s - t_g_tdb_s <= t_rel_s;
        // Entrée de la dernière recherche, ou la suivante : `count` est le nombre d'entrées qui commencent au plus tard à
        // `t_rel_s` ; il vaut `k + 1` si l'entrée `k` commence avant et la suivante après (les débuts croissent).
        let hint = self.search_hint.0.load(Ordering::Relaxed);
        let near = [hint, hint + 1].into_iter().find(|&k| {
            self.entries.get(k).is_some_and(starts_by)
                && self.entries.get(k + 1).is_none_or(|e| !starts_by(e))
        });
        let count = match near {
            Some(k) => k + 1,
            None => self.entries.partition_point(starts_by),
        };
        if count > 0 {
            self.search_hint.0.store(count - 1, Ordering::Relaxed);
        }
        if count == 0 {
            return Err(SimError::Invalid(if self.entries.is_empty() {
                "l'anneau de polynômes est vide".to_owned()
            } else {
                format!(
                    "t_rel={t_rel_s} s précède l'anneau (début {} s)",
                    self.entries[0].poly.t0_tdb_s - t_g_tdb_s
                )
            }));
        }
        let index = count - 1;
        if index == self.entries.len() - 1 {
            let e = &self.entries[index];
            let end = e.poly.t0_tdb_s - t_g_tdb_s + e.poly.dt_s;
            if !(t_rel_s <= end + END_TOLERANCE_S) {
                return Err(SimError::Invalid(format!(
                    "t_rel={t_rel_s} s suit la fin de l'anneau ({end} s)"
                )));
            }
        }
        Ok(index)
    }

    /// Temps adimensionnel `h = (t_rel - (t0 - t_g)) / dt` dans l'entrée `entry`.
    pub fn h_in(entry: &RingEntry, t_rel_s: f64, t_g_tdb_s: f64) -> f64 {
        (t_rel_s - (entry.poly.t0_tdb_s - t_g_tdb_s)) / entry.poly.dt_s
    }

    /// Position et vitesse du corps `body` à l'instant TDB absolu `t_tdb_s`.
    ///
    /// # Errors
    /// Instant non couvert, corps inexistant.
    pub fn body_state_at(
        &self,
        t_tdb_s: f64,
        body: usize,
    ) -> Result<([f64; 3], [f64; 3]), SimError> {
        if body >= self.bodies {
            return Err(SimError::Invalid(format!(
                "anneau : corps {body} inexistant"
            )));
        }
        let start = self
            .start_tdb_s()
            .ok_or_else(|| SimError::Invalid("l'anneau de polynômes est vide".into()))?;
        let index = self.index_at_rel(t_tdb_s - start, start)?;
        let entry = &self.entries[index];
        let h = (t_tdb_s - entry.poly.t0_tdb_s) / entry.poly.dt_s;
        Ok(eval_body(&entry.poly, h.min(1.0), body))
    }

    /// Retire les entrées qui finissent avant ou à `t_tdb_s` (celle qui le contient reste). Renvoie leur nombre.
    pub fn drop_before(&mut self, t_tdb_s: f64) -> usize {
        let mut n = 0;
        while n + 1 < self.entries.len() && self.entries[n + 1].poly.t0_tdb_s <= t_tdb_s {
            n += 1;
        }
        self.entries.drain(..n);
        n
    }

    /// Retire les entrées qui commencent à `t0_tdb_s` ou après (le côté massif a reproduit sa fin).
    pub fn truncate_from(&mut self, t0_tdb_s: f64) {
        while self
            .entries
            .back()
            .is_some_and(|e| e.poly.t0_tdb_s >= t0_tdb_s)
        {
            self.entries.pop_back();
        }
        for ring in &mut self.attached {
            ring.truncate_from(t0_tdb_s);
        }
    }

    /// Comme [`Self::truncate_from`] pour l'anneau du global SEULEMENT : les anneaux annexes des sous-systèmes ont leur
    /// propre reprise ([`Self::truncate_attached_from`]).
    pub fn truncate_global_from(&mut self, t0_tdb_s: f64) {
        while self
            .entries
            .back()
            .is_some_and(|e| e.poly.t0_tdb_s >= t0_tdb_s)
        {
            self.entries.pop_back();
        }
    }

    /// Retire de l'anneau annexe `k` les entrées qui commencent à `t0_tdb_s` ou après.
    pub fn truncate_attached_from(&mut self, k: usize, t0_tdb_s: f64) {
        if let Some(ring) = self.attached.get_mut(k) {
            ring.truncate_from(t0_tdb_s);
        }
    }

    /// Vide l'anneau et les anneaux annexes (qui restent en place, vides).
    pub fn clear(&mut self) {
        self.entries.clear();
        for ring in &mut self.attached {
            ring.clear();
        }
    }
}

/// Position et vitesse du corps `body` au temps adimensionnel `h` du polynôme `p` (Rein & Spiegel 2015, éq. 6-7).
pub fn eval_body(p: &StepPolynomial, h: f64, body: usize) -> ([f64; 3], [f64; 3]) {
    let m = p.len();
    let dth = p.dt_s * h;
    let b = &p.b;
    let (mut pos, mut vel) = ([0.0; 3], [0.0; 3]);
    for c in 0..3 {
        let i = 3 * body + c;
        let a0 = p.acceleration_m_per_s2[i];
        let (b0, b1, b2, b3) = (b[i], b[m + i], b[2 * m + i], b[3 * m + i]);
        let (b4, b5, b6) = (b[4 * m + i], b[5 * m + i], b[6 * m + i]);
        let vs = a0
            + h * (b0 / 2.0
                + h * (b1 / 3.0
                    + h * (b2 / 4.0
                        + h * (b3 / 5.0 + h * (b4 / 6.0 + h * (b5 / 7.0 + h * (b6 / 8.0)))))));
        let xs = a0 / 2.0
            + h * (b0 / 6.0
                + h * (b1 / 12.0
                    + h * (b2 / 20.0
                        + h * (b3 / 30.0 + h * (b4 / 42.0 + h * (b5 / 56.0 + h * (b6 / 72.0)))))));
        vel[c] = p.velocity_m_per_s[i] + dth * vs;
        pos[c] = p.position_m[i] + dth * (p.velocity_m_per_s[i] + dth * xs);
    }
    (pos, vel)
}

/// Position seule du corps `body` (nœuds des tables : la vitesse n'est lue que pour le primaire).
pub fn eval_body_position(p: &StepPolynomial, h: f64, body: usize) -> [f64; 3] {
    let m = p.len();
    let dth = p.dt_s * h;
    let b = &p.b;
    let mut pos = [0.0; 3];
    for c in 0..3 {
        let i = 3 * body + c;
        let a0 = p.acceleration_m_per_s2[i];
        let (b0, b1, b2, b3) = (b[i], b[m + i], b[2 * m + i], b[3 * m + i]);
        let (b4, b5, b6) = (b[4 * m + i], b[5 * m + i], b[6 * m + i]);
        let xs = a0 / 2.0
            + h * (b0 / 6.0
                + h * (b1 / 12.0
                    + h * (b2 / 20.0
                        + h * (b3 / 30.0 + h * (b4 / 42.0 + h * (b5 / 56.0 + h * (b6 / 72.0)))))));
        pos[c] = p.position_m[i] + dth * (p.velocity_m_per_s[i] + dth * xs);
    }
    pos
}

/// Positions de TOUS les corps de `entry` à `h`, dans `out` (`3 n` composantes entrelacées) : pour chaque composante, les
/// mêmes opérations que [`eval_body_position`] (mêmes bits), sur les quotients de l'entrée ; boucle sans dépendance
/// entre composantes (vectorisable).
pub fn eval_positions_q(entry: &RingEntry, h: f64, out: &mut [f64]) {
    let p = &entry.poly;
    let m = p.len();
    let q = &entry.quotients().x;
    let dth = p.dt_s * h;
    let (x0, v0) = (&p.position_m[..m], &p.velocity_m_per_s[..m]);
    let (c0, c1, c2, c3) = (&q[..m], &q[m..2 * m], &q[2 * m..3 * m], &q[3 * m..4 * m]);
    let (c4, c5, c6, c7) = (
        &q[4 * m..5 * m],
        &q[5 * m..6 * m],
        &q[6 * m..7 * m],
        &q[7 * m..8 * m],
    );
    for i in 0..m.min(out.len()) {
        let xs = c0[i]
            + h * (c1[i]
                + h * (c2[i] + h * (c3[i] + h * (c4[i] + h * (c5[i] + h * (c6[i] + h * c7[i]))))));
        out[i] = x0[i] + dth * (v0[i] + dth * xs);
    }
}

/// Position du corps `body` de `entry` à `h` : comme [`eval_body_position`] (mêmes bits), sur les quotients de l'entrée.
pub fn eval_body_position_q(entry: &RingEntry, h: f64, body: usize) -> [f64; 3] {
    let p = &entry.poly;
    let m = p.len();
    let qx = &entry.quotients().x;
    let dth = p.dt_s * h;
    let mut pos = [0.0; 3];
    for c in 0..3 {
        let i = 3 * body + c;
        let xs = qx[i]
            + h * (qx[m + i]
                + h * (qx[2 * m + i]
                    + h * (qx[3 * m + i]
                        + h * (qx[4 * m + i]
                            + h * (qx[5 * m + i] + h * (qx[6 * m + i] + h * qx[7 * m + i]))))));
        pos[c] = p.position_m[i] + dth * (p.velocity_m_per_s[i] + dth * xs);
    }
    pos
}

/// Position et vitesse du corps `body` de `entry` à `h` : comme [`eval_body`] (mêmes bits), sur les quotients de
/// l'entrée.
pub fn eval_body_q(entry: &RingEntry, h: f64, body: usize) -> ([f64; 3], [f64; 3]) {
    let p = &entry.poly;
    let m = p.len();
    let Quotients { x: qx, v: qv } = entry.quotients();
    let dth = p.dt_s * h;
    let (mut pos, mut vel) = ([0.0; 3], [0.0; 3]);
    for c in 0..3 {
        let i = 3 * body + c;
        let vs = p.acceleration_m_per_s2[i]
            + h * (qv[i]
                + h * (qv[m + i]
                    + h * (qv[2 * m + i]
                        + h * (qv[3 * m + i]
                            + h * (qv[4 * m + i] + h * (qv[5 * m + i] + h * qv[6 * m + i]))))));
        let xs = qx[i]
            + h * (qx[m + i]
                + h * (qx[2 * m + i]
                    + h * (qx[3 * m + i]
                        + h * (qx[4 * m + i]
                            + h * (qx[5 * m + i] + h * (qx[6 * m + i] + h * qx[7 * m + i]))))));
        vel[c] = p.velocity_m_per_s[i] + dth * vs;
        pos[c] = p.position_m[i] + dth * (p.velocity_m_per_s[i] + dth * xs);
    }
    (pos, vel)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Polynôme de 2 corps : le corps 0 immobile, le corps 1 en mouvement uniforme `vx` (b = 0, a0 = 0).
    fn poly(t0: f64, dt: f64, x1_at_t0: f64, vx: f64) -> StepPolynomial {
        let mut p = StepPolynomial::zeroed(6);
        p.t0_tdb_s = t0;
        p.dt_s = dt;
        p.t1_tdb_s = t0 + dt;
        p.position_m[3] = x1_at_t0;
        p.velocity_m_per_s[3] = vx;
        p
    }

    fn shells(n: usize) -> Vec<[f64; 3]> {
        vec![[0.0; 3]; n]
    }

    fn ring_of_three() -> PolynomialRing {
        let mut r = PolynomialRing::new(2);
        r.push(&poly(100.0, 10.0, 0.0, 2.0), shells(2)).unwrap();
        r.push(&poly(110.0, 20.0, 20.0, 2.0), shells(2)).unwrap();
        r.push(&poly(130.0, 5.0, 60.0, 2.0), shells(2)).unwrap();
        r
    }

    #[test]
    fn push_requires_contiguity_and_the_right_body_count() {
        let mut r = PolynomialRing::new(2);
        r.push(&poly(100.0, 10.0, 0.0, 1.0), shells(2)).unwrap();
        assert!(r.push(&poly(111.0, 10.0, 0.0, 1.0), shells(2)).is_err());
        assert!(r.push(&poly(109.0, 10.0, 0.0, 1.0), shells(2)).is_err());
        assert!(r.push(&StepPolynomial::zeroed(9), shells(3)).is_err());
        assert!(r.push(&poly(110.0, 0.0, 0.0, 1.0), shells(2)).is_err());
        assert!(r.push(&poly(110.0, 10.0, 0.0, 1.0), shells(1)).is_err());
        r.push(&poly(110.0, 10.0, 10.0, 1.0), shells(2)).unwrap();
        assert_eq!((r.start_tdb_s(), r.end_tdb_s()), (Some(100.0), Some(120.0)));
    }

    #[test]
    fn index_at_rel_picks_the_entry_containing_the_instant_the_next_one_at_a_boundary() {
        let r = ring_of_three();
        let tg = 90.0;
        assert_eq!(r.index_at_rel(10.0, tg).unwrap(), 0); // t = 100 : début de l'entrée 0
        assert_eq!(r.index_at_rel(19.999, tg).unwrap(), 0);
        assert_eq!(r.index_at_rel(20.0, tg).unwrap(), 1); // t = 110 : appartient à l'entrée suivante
        assert_eq!(r.index_at_rel(40.0, tg).unwrap(), 2);
        assert_eq!(r.index_at_rel(45.0, tg).unwrap(), 2); // le dernier pas inclut sa borne de fin
        assert!(r.index_at_rel(9.999, tg).is_err());
        assert!(r.index_at_rel(45.5, tg).is_err());
        assert!(PolynomialRing::new(2).index_at_rel(0.0, 0.0).is_err());
    }

    #[test]
    fn body_state_is_read_from_the_polynomial_that_contains_the_instant() {
        let r = ring_of_three();
        let (x, v) = r.body_state_at(115.0, 1).unwrap();
        assert_eq!((x[0], v[0]), (30.0, 2.0));
        let (x, _) = r.body_state_at(110.0, 1).unwrap();
        assert_eq!(x[0], 20.0);
        let (x, _) = r.body_state_at(135.0, 1).unwrap();
        assert_eq!(x[0], 70.0);
        assert!(r.body_state_at(135.1, 1).is_err());
        assert!(r.body_state_at(115.0, 2).is_err());
    }

    #[test]
    fn eval_body_matches_the_dense_output_of_the_step_polynomial() {
        let mut p = StepPolynomial::zeroed(6);
        p.dt_s = 10.0;
        p.t1_tdb_s = 10.0;
        for (i, v) in p.position_m.iter_mut().enumerate() {
            *v = 1.0 + i as f64;
        }
        for (i, v) in p.velocity_m_per_s.iter_mut().enumerate() {
            *v = 0.5 - 0.1 * i as f64;
        }
        for (i, v) in p.acceleration_m_per_s2.iter_mut().enumerate() {
            *v = 1e-3 * (1 + i) as f64;
        }
        for (i, v) in p.b.iter_mut().enumerate() {
            *v = 1e-5 * ((i % 7) as f64 - 3.0);
        }
        let (mut x, mut v) = ([0.0; 6], [0.0; 6]);
        p.evaluate_into(3.7, &mut x, &mut v).unwrap();
        for body in 0..2 {
            let (xb, vb) = eval_body(&p, 0.37, body);
            for c in 0..3 {
                assert_eq!(xb[c].to_bits(), x[3 * body + c].to_bits());
                assert_eq!(vb[c].to_bits(), v[3 * body + c].to_bits());
            }
            assert_eq!(eval_body_position(&p, 0.37, body), xb);
        }
    }

    #[test]
    fn drop_before_keeps_the_entry_containing_the_instant_and_never_changes_what_remains() {
        let mut r = ring_of_three();
        assert_eq!(r.drop_before(115.0), 1);
        assert_eq!((r.len(), r.start_tdb_s()), (2, Some(110.0)));
        let kept = r.body_state_at(125.0, 1).unwrap();
        assert_eq!(r.drop_before(112.0), 0);
        assert_eq!(r.body_state_at(125.0, 1).unwrap(), kept);
        assert_eq!(r.drop_before(1.0e9), 1);
        assert_eq!(r.len(), 1);
    }

    #[test]
    fn truncate_from_removes_the_tail_that_the_massive_side_reproduces() {
        let mut r = ring_of_three();
        r.truncate_from(110.0);
        assert_eq!((r.len(), r.end_tdb_s()), (1, Some(110.0)));
        r.push(&poly(110.0, 7.0, 20.0, 5.0), shells(2)).unwrap();
        assert_eq!(r.end_tdb_s(), Some(117.0));
        r.clear();
        assert!(r.is_empty());
    }

    #[test]
    fn the_search_hint_never_changes_the_result() {
        let shared = ring_of_three();
        let tg = 90.0;
        // Suite non monotone, bornes comprises : l'indice mémorisé ne doit jamais être cru sans vérification ; la
        // référence est un anneau neuf (indice de départ) à chaque requête.
        for t in [
            10.0, 10.0, 19.999, 20.0, 40.0, 5.0, 25.0, 0.0, 44.0, 20.0, 19.0, 30.0, 30.0, 12.0,
            45.0, 45.5, -1.0, 29.999,
        ] {
            let fresh = ring_of_three().index_at_rel(t, tg).ok();
            assert_eq!(shared.index_at_rel(t, tg).ok(), fresh, "t = {t}");
        }
    }

    #[test]
    fn quotient_evaluations_are_bit_identical_to_the_direct_ones() {
        let mut p = StepPolynomial::zeroed(9);
        p.t0_tdb_s = 0.0;
        p.dt_s = 3.7e5;
        p.t1_tdb_s = p.dt_s;
        let mut s = 0x9e37_79b9_7f4a_7c15_u64;
        let mut next = || {
            s = s
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((s >> 11) as f64 / (1u64 << 53) as f64 - 0.5) * 2.0
        };
        for v in p.position_m.iter_mut() {
            *v = next() * 1e11;
        }
        for v in p.velocity_m_per_s.iter_mut() {
            *v = next() * 3e4;
        }
        for v in p.acceleration_m_per_s2.iter_mut() {
            *v = next() * 1e-3;
        }
        for v in p.b.iter_mut() {
            *v = next() * 1e-6;
        }
        let mut ring = PolynomialRing::new(3);
        ring.push(&p, shells(3)).unwrap();
        let entry = ring.entry(0).unwrap();
        for h in [0.0, 0.0562625605369221, 0.31, 0.5, 0.9, 0.9775, 1.0] {
            let mut all = [0.0; 9];
            eval_positions_q(entry, h, &mut all);
            for body in 0..3 {
                let (x, v) = eval_body(&entry.poly, h, body);
                let (xq, vq) = eval_body_q(entry, h, body);
                let xp = eval_body_position(&entry.poly, h, body);
                for c in 0..3 {
                    assert_eq!(x[c].to_bits(), xq[c].to_bits());
                    assert_eq!(v[c].to_bits(), vq[c].to_bits());
                    assert_eq!(xp[c].to_bits(), all[3 * body + c].to_bits());
                }
            }
        }
    }
}
