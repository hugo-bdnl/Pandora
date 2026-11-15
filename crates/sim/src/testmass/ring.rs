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
}

/// File ordonnée des polynômes produits (voir le module).
#[derive(Debug, Clone)]
pub struct PolynomialRing {
    bodies: usize,
    entries: VecDeque<RingEntry>,
}

impl PolynomialRing {
    /// Anneau vide pour `bodies` corps massifs.
    pub fn new(bodies: usize) -> Self {
        Self {
            bodies,
            entries: VecDeque::new(),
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
        self.entries.get(index)
    }

    /// Ajoute une copie de `poly` à la fin. Le pas doit commencer où le précédent finit (à 1 ms près).
    ///
    /// # Errors
    /// Nombre de corps différent, pas non fini ou non positif, trou ou recouvrement avec l'entrée précédente.
    pub fn push(&mut self, poly: &StepPolynomial, shells: Vec<[f64; 3]>) -> Result<(), SimError> {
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
        if shells.len() != self.bodies {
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
        self.entries.push_back(RingEntry {
            poly: poly.clone(),
            shells,
        });
        Ok(())
    }

    /// Indice de l'entrée de plus grand `t0_k - t_g <= t_rel_s` (recherche dichotomique). Le dernier pas inclut sa
    /// borne de fin ; l'instant ne doit pas être antérieur à l'anneau ni postérieur à sa fin.
    ///
    /// # Errors
    /// Anneau vide, instant avant le début ou après la fin.
    pub fn index_at_rel(&self, t_rel_s: f64, t_g_tdb_s: f64) -> Result<usize, SimError> {
        let count = self
            .entries
            .partition_point(|e| e.poly.t0_tdb_s - t_g_tdb_s <= t_rel_s);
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
    }

    /// Vide l'anneau.
    pub fn clear(&mut self) {
        self.entries.clear();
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
}
