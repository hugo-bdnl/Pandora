//! Marée externe d'un sous-système (lunes-et-aplatissement.md § 3.2, crochet de l'équation) : l'accélération des
//! corps du global sauf le barycentre B lui-même, DIFFÉRENTIELLE par rapport à la moyenne pondérée :
//!
//! `a_tide_i = a_ext(r_B + rho_i, v_B + drho_i) - sum_k (mu_k / mu_S) a_ext(r_B + rho_k, v_B + drho_k)`
//!
//! `a_ext(x, v)` : Newton des corps du global autres que B, plus 1PN du Soleil s'il est actif. Les corps du global sont
//! lus sur le polynôme global qui contient l'instant du nœud (ADR-0029 § 1, ADR-0009 § 2.2) : lecture seule, couplage
//! en sens unique. La soustraction de la moyenne pondérée garantit `sum mu_i a_tide_i = 0` à l'arrondi : le barycentre
//! du sous-système reste à l'origine.
//!
//! Pas de zonal des corps aplatis du global (Terre, Mars, Mercure, Vénus) dans `a_ext` : la physique (§ 3.3, § 5.2) ne les
//! applique qu'à moins de leur `R_app` (`a_lim` = 10^-13 m s^-2), ce qu'aucun membre des cinq systèmes n'atteint ; leur
//! ajout serait un terme nul à `a_lim` près (limite consignée au rapport du lot 1c).

use crate::forces::solar_post_newtonian_on_test_mass;
use crate::testmass::ring::{PolynomialRing, eval_body_q, eval_positions_q};

/// Nombre maximal de corps du global lus par évaluation (tampon sur la pile).
pub const MAX_GLOBAL_BODIES: usize = 64;

/// Nombre de nœuds d'un pas (le début et les 7 nœuds de Gauss-Radau) tenus en cache.
const CACHED_NODES: usize = 8;

/// Champ du global vu par un sous-système pendant un pas.
#[derive(Debug, Clone, Copy)]
pub struct TideField<'a> {
    /// Anneau des polynômes du global (lecture seule).
    pub ring: &'a PolynomialRing,
    /// Origine de la grille de l'anneau, s TDB (les recherches se font en temps relatif).
    pub ring_origin_tdb_s: f64,
    /// GM des corps du global, dans l'ordre de l'anneau.
    pub global_gm_m3_per_s2: &'a [f64],
    /// Indice du barycentre B du système dans le global. `SubsystemIntegrator::step` le remplace par celui du système qui
    /// avance : un seul champ sert à tous les systèmes d'un `SubsystemSet`.
    pub barycentre: usize,
    /// Indice du primaire (1PN solaire), s'il est actif.
    pub primary_1pn: Option<usize>,
}

/// Le global lu à un instant : positions des corps autres que B (tableaux par composante, ordre de l'anneau), B et le
/// primaire. Ne dépend que de l'instant et de l'anneau.
#[derive(Debug, Clone)]
struct GlobalAtNode {
    key: u64,
    px: [f64; MAX_GLOBAL_BODIES],
    py: [f64; MAX_GLOBAL_BODIES],
    pz: [f64; MAX_GLOBAL_BODIES],
    r_b: [f64; 3],
    v_b: [f64; 3],
    sun: Option<([f64; 3], [f64; 3])>,
}

/// Cache des lectures du global d'UN pas du sous-système : les itérations du correcteur réévaluent la force aux mêmes
/// instants (nœuds du pas), et l'anneau est en lecture seule pendant le pas, donc la lecture du global à un instant est
/// la même à chaque itération (mêmes bits). À vider (`reset`) au début de chaque pas : un anneau modifié entre deux pas
/// ne doit jamais être lu par un cache ancien.
#[derive(Debug)]
pub struct TideCache {
    nodes: Vec<GlobalAtNode>,
    used: usize,
    next: usize,
    /// GM des corps autres que B, dans l'ordre de l'anneau.
    gm_others: [f64; MAX_GLOBAL_BODIES],
    others: usize,
    /// Positions de tous les corps à l'instant en cours de lecture (tampon).
    all: Vec<f64>,
    /// Tampons par corps du global pour un membre (écarts, `GM / r^3`), réutilisés d'un appel à l'autre.
    scratch: Box<Scratch>,
}

#[derive(Debug)]
struct Scratch {
    dx: [f64; MAX_GLOBAL_BODIES],
    dy: [f64; MAX_GLOBAL_BODIES],
    dz: [f64; MAX_GLOBAL_BODIES],
    f: [f64; MAX_GLOBAL_BODIES],
}

impl Default for TideCache {
    fn default() -> Self {
        Self::new()
    }
}

impl TideCache {
    /// Cache vide.
    pub fn new() -> Self {
        let blank = GlobalAtNode {
            key: 0,
            px: [0.0; MAX_GLOBAL_BODIES],
            py: [0.0; MAX_GLOBAL_BODIES],
            pz: [0.0; MAX_GLOBAL_BODIES],
            r_b: [0.0; 3],
            v_b: [0.0; 3],
            sun: None,
        };
        Self {
            nodes: vec![blank; CACHED_NODES],
            used: 0,
            next: 0,
            gm_others: [0.0; MAX_GLOBAL_BODIES],
            others: 0,
            all: vec![0.0; 3 * MAX_GLOBAL_BODIES],
            scratch: Box::new(Scratch {
                dx: [0.0; MAX_GLOBAL_BODIES],
                dy: [0.0; MAX_GLOBAL_BODIES],
                dz: [0.0; MAX_GLOBAL_BODIES],
                f: [0.0; MAX_GLOBAL_BODIES],
            }),
        }
    }

    /// Vide le cache pour un nouveau pas dans le champ `field`.
    pub fn reset(&mut self, field: &TideField) {
        self.used = 0;
        self.next = 0;
        let n = field.global_gm_m3_per_s2.len().min(MAX_GLOBAL_BODIES);
        let mut k = 0;
        for (j, &gm) in field.global_gm_m3_per_s2.iter().enumerate().take(n) {
            if j != field.barycentre {
                self.gm_others[k] = gm;
                k += 1;
            }
        }
        self.others = k;
    }
}

impl TideField<'_> {
    /// Lit le global à `t_tdb_s` (anneau, polynôme, `h`) : `None` si l'anneau ne couvre pas l'instant.
    fn read_global(&self, t_tdb_s: f64, cache: &mut TideCache) -> Option<usize> {
        let key = t_tdb_s.to_bits();
        if let Some(k) = cache.nodes[..cache.used].iter().position(|n| n.key == key) {
            return Some(k);
        }
        let t_rel = t_tdb_s - self.ring_origin_tdb_s;
        let k = self.ring.index_at_rel(t_rel, self.ring_origin_tdb_s).ok()?;
        let entry = self.ring.entry(k)?;
        let h = PolynomialRing::h_in(entry, t_rel, self.ring_origin_tdb_s);
        let n_global = self.global_gm_m3_per_s2.len();
        // Un anneau d'une autre taille que la liste des GM donnerait une accélération fausse sans bruit : NaN.
        if n_global * 3 != entry.poly.len() || n_global > cache.all.len() / 3 {
            return None;
        }
        // Indice de barycentre ou de primaire hors du global : NaN plutôt qu'une panique d'indexation.
        if self.barycentre >= n_global || self.primary_1pn.is_some_and(|p| p >= n_global) {
            return None;
        }
        eval_positions_q(entry, h, &mut cache.all[..3 * n_global]);
        let (r_b, v_b) = eval_body_q(entry, h, self.barycentre);
        let sun = self.primary_1pn.map(|s| eval_body_q(entry, h, s));
        let slot = cache.next;
        cache.next = (cache.next + 1) % CACHED_NODES;
        cache.used = (cache.used + 1).min(CACHED_NODES);
        let (all, node) = (&cache.all, &mut cache.nodes[slot]);
        node.key = key;
        node.r_b = r_b;
        node.v_b = v_b;
        node.sun = sun;
        for (o, j) in (0..n_global).filter(|&j| j != self.barycentre).enumerate() {
            node.px[o] = all[3 * j];
            node.py[o] = all[3 * j + 1];
            node.pz[o] = all[3 * j + 2];
        }
        Some(slot)
    }

    /// Ajoute la marée à `acc` pour les membres de position `rho` et de vitesse `drho` (barycentriques du système, GM
    /// `mu`) à l'instant `t_tdb_s`. Si l'anneau ne couvre pas l'instant, `acc` reçoit des NaN (le correcteur échoue :
    /// jamais un résultat silencieusement faux). Sans cache partagé entre les appels : voir [`Self::add_cached`].
    pub fn add(&self, t_tdb_s: f64, mu: &[f64], rho: &[f64], drho: &[f64], acc: &mut [f64]) {
        let mut cache = TideCache::new();
        cache.reset(self);
        self.add_cached(&mut cache, t_tdb_s, mu, rho, drho, acc);
    }

    /// [`Self::add`] avec le cache `cache` (déjà `reset` pour ce champ) : mêmes résultats bit à bit.
    pub fn add_cached(
        &self,
        cache: &mut TideCache,
        t_tdb_s: f64,
        mu: &[f64],
        rho: &[f64],
        drho: &[f64],
        acc: &mut [f64],
    ) {
        let n_global = self.global_gm_m3_per_s2.len();
        let located = if n_global <= MAX_GLOBAL_BODIES {
            self.read_global(t_tdb_s, cache)
        } else {
            None
        };
        let Some(slot) = located else {
            for a in acc.iter_mut() {
                *a = f64::NAN;
            }
            return;
        };
        let TideCache {
            nodes,
            gm_others,
            others,
            scratch,
            ..
        } = cache;
        let node = &nodes[slot];
        let others = *others;
        let gm_others = &gm_others[..others];
        let (px, py, pz) = (&node.px[..others], &node.py[..others], &node.pz[..others]);
        let (r_b, v_b, sun) = (node.r_b, node.v_b, node.sun);
        let members = mu.len();
        let mut a_ext = [[0.0_f64; 3]; 8];
        let mut mean = [0.0_f64; 3];
        let mut mu_sum = 0.0;
        // Tampons par corps du global pour un membre : la division et la racine (sans dépendance entre corps) sont
        // calculées d'abord, puis les sommes dans l'ordre des indices (même ordre qu'avant : mêmes bits).
        let Scratch { dx, dy, dz, f } = &mut **scratch;
        let (dx, dy, dz, f) = (
            &mut dx[..others],
            &mut dy[..others],
            &mut dz[..others],
            &mut f[..others],
        );
        for i in 0..members.min(8) {
            let x = [
                r_b[0] + rho[3 * i],
                r_b[1] + rho[3 * i + 1],
                r_b[2] + rho[3 * i + 2],
            ];
            for j in 0..others {
                dx[j] = px[j] - x[0];
                dy[j] = py[j] - x[1];
                dz[j] = pz[j] - x[2];
                let r2 = dx[j] * dx[j] + dy[j] * dy[j] + dz[j] * dz[j];
                f[j] = gm_others[j] / (r2 * r2.sqrt());
            }
            let mut a = [0.0_f64; 3];
            for j in 0..others {
                a[0] += f[j] * dx[j];
                a[1] += f[j] * dy[j];
                a[2] += f[j] * dz[j];
            }
            if let (Some(s), Some((sp, sv))) = (self.primary_1pn, sun) {
                let da = solar_post_newtonian_on_test_mass(
                    [x[0] - sp[0], x[1] - sp[1], x[2] - sp[2]],
                    [
                        v_b[0] + drho[3 * i] - sv[0],
                        v_b[1] + drho[3 * i + 1] - sv[1],
                        v_b[2] + drho[3 * i + 2] - sv[2],
                    ],
                    self.global_gm_m3_per_s2[s],
                );
                a[0] += da[0];
                a[1] += da[1];
                a[2] += da[2];
            }
            a_ext[i] = a;
            mu_sum += mu[i];
            mean[0] += mu[i] * a[0];
            mean[1] += mu[i] * a[1];
            mean[2] += mu[i] * a[2];
        }
        let inv = 1.0 / mu_sum;
        let mean = [mean[0] * inv, mean[1] * inv, mean[2] * inv];
        for (i, a) in a_ext.iter().enumerate().take(members.min(8)) {
            acc[3 * i] += a[0] - mean[0];
            acc[3 * i + 1] += a[1] - mean[1];
            acc[3 * i + 2] += a[2] - mean[2];
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::step_polynomial::StepPolynomial;

    /// Anneau d'un pas : 3 corps immobiles (Soleil en 0, B en 1, un perturbateur en 2), vitesses nulles, b = 0.
    fn ring_of_static_bodies(positions: [[f64; 3]; 3]) -> PolynomialRing {
        let mut p = StepPolynomial::zeroed(9);
        p.t0_tdb_s = 0.0;
        p.dt_s = 1.0e6;
        p.t1_tdb_s = 1.0e6;
        for (j, x) in positions.iter().enumerate() {
            p.position_m[3 * j..3 * j + 3].copy_from_slice(x);
        }
        let mut ring = PolynomialRing::new(3);
        ring.push(&p, vec![[0.0; 3]; 3]).expect("anneau");
        ring
    }

    fn field<'a>(ring: &'a PolynomialRing, gm: &'a [f64]) -> TideField<'a> {
        TideField {
            ring,
            ring_origin_tdb_s: 0.0,
            global_gm_m3_per_s2: gm,
            barycentre: 1,
            primary_1pn: None,
        }
    }

    #[test]
    fn tide_is_zero_without_any_other_body() {
        let ring = ring_of_static_bodies([[0.0; 3], [7.8e11, 0.0, 0.0], [1e12, 1e12, 0.0]]);
        // Seul B a de la masse : rien d'autre ne perturbe.
        let gm = [0.0, 1.267e17, 0.0];
        let (mu, rho) = ([1.0e17, 5.0e12], [0.0, 0.0, 0.0, 4.2e8, 0.0, 0.0]);
        let mut acc = [0.0; 6];
        field(&ring, &gm).add(5.0e5, &mu, &rho, &[0.0; 6], &mut acc);
        assert_eq!(acc, [0.0; 6]);
    }

    #[test]
    fn tide_has_zero_gm_weighted_sum_and_the_expected_differential_scale() {
        let sun = [0.0, 0.0, 0.0];
        let b = [7.78e11, 0.0, 0.0];
        let ring = ring_of_static_bodies([sun, b, [1e12, 1e12, 0.0]]);
        let gm = [1.327e20, 1.267e17, 3.79e16];
        let mu = [1.266865e17, 5.96e12, 3.2e12, 9.89e12];
        let rho = [
            -1.0e5, 2.0e4, 0.0, 4.2e8, 0.0, 1.0e6, 0.0, 6.7e8, -2.0e6, -1.0e9, 3.0e5, 0.0,
        ];
        let mut acc = [0.0; 12];
        field(&ring, &gm).add(5.0e5, &mu, &rho, &[0.0; 12], &mut acc);
        // Échelle de l'arrondi : les accélérations ABSOLUES (~ mu_sun / r^2) dont la marée est la différence.
        let absolute = 1.327e20 / (7.78e11_f64 * 7.78e11) * mu.iter().sum::<f64>();
        for c in 0..3 {
            let total: f64 = (0..4).map(|i| mu[i] * acc[3 * i + c]).sum();
            assert!(total.abs() <= 1e-14 * absolute, "{c}: {total} {absolute}");
        }
        // Marée solaire différentielle de la lune la plus proche : 2 mu_sun d / r^3 = 2e-7 m s^-2 (ordre de grandeur).
        let io = (acc[3] * acc[3] + acc[4] * acc[4] + acc[5] * acc[5]).sqrt();
        let expected = 2.0 * 1.327e20 * 4.2e8 / (7.78e11_f64 * 7.78e11 * 7.78e11);
        assert!((io / expected - 1.0).abs() < 0.6, "{io} {expected}");
    }

    #[test]
    fn a_shared_cache_gives_the_bits_of_a_fresh_evaluation_at_every_call() {
        let ring = ring_of_static_bodies([[0.0; 3], [7.78e11, 0.0, 0.0], [1e12, 1e12, 0.0]]);
        let gm = [1.327e20, 1.267e17, 3.79e16];
        let mu = [1.266865e17, 5.96e12, 3.2e12];
        let rho = [0.0, 0.0, 0.0, 4.2e8, 0.0, 1.0e6, 0.0, 6.7e8, -2.0e6];
        let drho = [0.0, 0.0, 0.0, 0.0, 1.7e4, 0.0, 1.0e4, 0.0, 0.0];
        let mut f = field(&ring, &gm);
        f.primary_1pn = Some(0);
        let mut cache = TideCache::new();
        cache.reset(&f);
        // Les instants reviennent (itérations du correcteur) et dépassent la taille du cache (rejets).
        let times: Vec<f64> = (0..20).map(|k| 1.0e5 + 3.7e4 * f64::from(k % 11)).collect();
        for (k, &t) in times.iter().enumerate() {
            let x: Vec<f64> = rho.iter().map(|v| v + 1.0e3 * k as f64).collect();
            let (mut fresh, mut cached) = ([0.0; 9], [0.0; 9]);
            f.add(t, &mu, &x, &drho, &mut fresh);
            f.add_cached(&mut cache, t, &mu, &x, &drho, &mut cached);
            assert_eq!(
                fresh.map(f64::to_bits),
                cached.map(f64::to_bits),
                "appel {k}"
            );
        }
    }

    #[test]
    fn an_uncovered_instant_poisons_the_acceleration() {
        let ring = ring_of_static_bodies([[0.0; 3], [7.8e11, 0.0, 0.0], [1e12, 0.0, 0.0]]);
        let gm = [1.0e20, 1.0e17, 1.0e16];
        let mut acc = [0.0; 6];
        field(&ring, &gm).add(5.0e9, &[1e17, 1e12], &[0.0; 6], &[0.0; 6], &mut acc);
        assert!(acc.iter().all(|a| a.is_nan()));
    }

    #[test]
    fn a_gm_list_of_another_length_than_the_ring_poisons_the_acceleration() {
        let ring = ring_of_static_bodies([[0.0; 3], [7.8e11, 0.0, 0.0], [1e12, 0.0, 0.0]]);
        // Deux GM pour un anneau de trois corps : sans la vérification, une accélération fausse et finie.
        let gm = [1.0e20, 1.0e17];
        let mut acc = [0.0; 6];
        field(&ring, &gm).add(5.0e5, &[1e17, 1e12], &[0.0; 6], &[0.0; 6], &mut acc);
        assert!(acc.iter().all(|a| a.is_nan()), "{acc:?}");
    }

    #[test]
    fn solar_1pn_term_is_a_tiny_correction_when_enabled() {
        let ring = ring_of_static_bodies([[0.0; 3], [7.78e11, 0.0, 0.0], [1e12, 1e12, 0.0]]);
        let gm = [1.327e20, 1.267e17, 3.79e16];
        let (mu, rho) = ([1.266865e17, 5.96e12], [0.0, 0.0, 0.0, 4.2e8, 0.0, 0.0]);
        let drho = [0.0, 0.0, 0.0, 0.0, 1.7e4, 0.0];
        let (mut newton, mut with_pn) = ([0.0; 6], [0.0; 6]);
        let mut f = field(&ring, &gm);
        f.add(5.0e5, &mu, &rho, &drho, &mut newton);
        f.primary_1pn = Some(0);
        f.add(5.0e5, &mu, &rho, &drho, &mut with_pn);
        let diff = (0..6)
            .map(|c| (with_pn[c] - newton[c]).abs())
            .fold(0.0, f64::max);
        let scale = newton.iter().map(|a| a.abs()).fold(0.0, f64::max);
        assert!(diff > 0.0 && diff < 1e-4 * scale, "{diff} {scale}");
    }
}
