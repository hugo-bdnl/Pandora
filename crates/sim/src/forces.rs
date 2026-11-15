//! Noyau de force : accélérations newtoniennes N-corps et correction 1PN solaire.
//!
//! Autorité : docs/physics/modele-dynamique.md (équations, ordre des paires, terme 1PN, réaction sur le Soleil).
//! Lot P1, porté du prototype (`feat/proto-departage`), opérations dans le même ordre (parité binaire avec la
//! référence TS conservée, D7).
//!
//! Conventions : SI, f64 ; vecteurs entrelacés `[x0, y0, z0, x1, ...]` ; GM en m^3/s^2. Pas d'adoucissement :
//! deux corps confondus donnent Inf/NaN. Déterminisme : ordre de boucle fixe (indices croissants), seulement
//! `+ - * /` et `sqrt` IEEE ; aucun FMA, aucune réduction d'ordre variable (D1, D3, D4).
//!
//! Mutation sur place (règle 5) : chaque fonction écrit dans le tampon `out` fourni par l'appelant (boucle chaude,
//! évite toute allocation par évaluation de force). Les entrées ne sont jamais modifiées.
// Les indices servent à l'arithmétique de pas (3 i, 3 j) sur des tableaux entrelacés : une itération par
// éléments ne s'applique pas ici, et la forme indicée garde l'ordre de sommation identique au TS.
#![allow(clippy::needless_range_loop)]

use crate::constants::{PN_COEFF_MU_OVER_R, PN_COEFF_RDOTV, PN_COEFF_V2, SPEED_OF_LIGHT_M_PER_S};

/// Indice du corps primaire (porteur du terme 1PN solaire) dans un état : le corps 0, par convention de `sim`.
/// Le prototype transportait cet indice dans l'état ; le contrat de production (`State`, `ForceModel`) ne le porte
/// pas, l'appelant (`world`) place donc l'étoile primaire en tête.
pub const PRIMARY_BODY_INDEX: usize = 0;

/// Noyau de force.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForceKernel {
    /// Paires i < j (séquentiel).
    Pairwise,
    /// Somme par corps cible sur j croissant, parallélisable (D4) : résultat identique bit à bit pour tout nombre
    /// de fils, et identique à `Pairwise`.
    PerTarget,
}

/// Modèle de forces : noyau et terme 1PN solaire (porté par le corps [`PRIMARY_BODY_INDEX`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ForceModel {
    pub kernel: ForceKernel,
    pub solar_1pn: bool,
}

/// 1 / c^2, s^2/m^2.
const INV_C2_S2_PER_M2: f64 = 1.0 / (SPEED_OF_LIGHT_M_PER_S * SPEED_OF_LIGHT_M_PER_S);

/// Tampons de travail du noyau par paires (structure de tableaux, sans allocation par évaluation).
#[derive(Debug, Clone, Default)]
pub struct ForceScratch {
    xs: Vec<f64>,
    ys: Vec<f64>,
    zs: Vec<f64>,
    ox: Vec<f64>,
    oy: Vec<f64>,
    oz: Vec<f64>,
    s: Vec<f64>,
}

impl ForceScratch {
    /// Nombre de `f64` réservés par les tampons (mesure de mémoire d'un snapshot).
    pub fn capacity_f64(&self) -> usize {
        [
            &self.xs, &self.ys, &self.zs, &self.ox, &self.oy, &self.oz, &self.s,
        ]
        .iter()
        .map(|v| v.capacity())
        .sum()
    }

    /// Tampons pour `n` corps.
    pub fn new(n: usize) -> Self {
        let v = || vec![0.0; n];
        Self {
            xs: v(),
            ys: v(),
            zs: v(),
            ox: v(),
            oy: v(),
            oz: v(),
            s: v(),
        }
    }
}

/// Accélérations newtoniennes, somme directe O(n^2) sur les paires i < j :
/// d = r_j - r_i, s = 1/|d|^3, a_i += mu_j s d, a_j -= mu_i s d. `out` est mis à zéro puis rempli.
/// Version commode qui alloue ses tampons ; la boucle chaude utilise [`newton_pairwise_with`].
pub fn newton_pairwise(pos: &[f64], gm: &[f64], out: &mut [f64]) {
    newton_pairwise_with(&mut ForceScratch::new(gm.len()), pos, gm, out);
}

/// [`newton_pairwise`] avec tampons fournis.
///
/// Les mêmes opérations dans le même ordre que le TS, réorganisées pour la vectorisation SSE2 (2 voies, D2 : pas
/// d'AVX) sans changer un seul bit : (1) les positions sont séparées en x, y, z ; (2) pour chaque ligne i, la
/// boucle élémentaire `s_j = 1 / (r2_j sqrt(r2_j))` (sans dépendance entre j) est vectorisable, `sqrt` et `/` IEEE
/// étant exacts voie par voie ; (3) les sommes `a_i += ...` restent séquentielles en j croissant.
pub fn newton_pairwise_with(sc: &mut ForceScratch, pos: &[f64], gm: &[f64], out: &mut [f64]) {
    let n = gm.len();
    for i in 0..n {
        sc.xs[i] = pos[3 * i];
        sc.ys[i] = pos[3 * i + 1];
        sc.zs[i] = pos[3 * i + 2];
    }
    sc.ox[..n].fill(0.0);
    sc.oy[..n].fill(0.0);
    sc.oz[..n].fill(0.0);
    for i in 0..n {
        let (xi, yi, zi) = (sc.xs[i], sc.ys[i], sc.zs[i]);
        let gi = gm[i];
        let rows = i + 1..n;
        // Phase 1 (vectorisable) : s_j.
        for (((s, &x), &y), &z) in sc.s[rows.clone()]
            .iter_mut()
            .zip(&sc.xs[rows.clone()])
            .zip(&sc.ys[rows.clone()])
            .zip(&sc.zs[rows.clone()])
        {
            let (dx, dy, dz) = (x - xi, y - yi, z - zi);
            let r2 = dx * dx + dy * dy + dz * dz;
            *s = 1.0 / (r2 * r2.sqrt());
        }
        // Phase 2 : sommes dans l'ordre j croissant ; les mises à jour des autres corps sont indépendantes.
        let (mut ax, mut ay, mut az) = (sc.ox[i], sc.oy[i], sc.oz[i]);
        for j in rows {
            let (dx, dy, dz) = (sc.xs[j] - xi, sc.ys[j] - yi, sc.zs[j] - zi);
            let s = sc.s[j];
            let fj = gm[j] * s;
            ax += fj * dx;
            ay += fj * dy;
            az += fj * dz;
            let fi = gi * s;
            sc.ox[j] -= fi * dx;
            sc.oy[j] -= fi * dy;
            sc.oz[j] -= fi * dz;
        }
        sc.ox[i] = ax;
        sc.oy[i] = ay;
        sc.oz[i] = az;
    }
    for i in 0..n {
        out[3 * i] = sc.ox[i];
        out[3 * i + 1] = sc.oy[i];
        out[3 * i + 2] = sc.oz[i];
    }
}

/// Accélérations newtoniennes des corps cibles `start .. start + out.len() / 3`, cible par cible :
/// `a_i = sum_{j != i, j croissant} mu_j (r_j - r_i) / |r_j - r_i|^3`, écrites dans `out` (3 composantes par cible).
///
/// L'ordre de sommation par corps (sources 0..i-1 puis i+1..n-1, croissant) et chaque terme (au signe exact près,
/// car `r2` est symétrique) sont ceux de [`newton_pairwise`] : le résultat est identique bit à bit. Chaque cible
/// ne dépend que de ses propres sommes : le calcul se partitionne par cibles sans changer un bit, quel que soit
/// le nombre de fils (D4). Comme pour le noyau par paires, `s_j = 1 / (r2_j sqrt(r2_j))` est calculé dans une
/// boucle élémentaire vectorisable (SSE2), puis les sommes restent séquentielles en j croissant.
fn per_target_chunk(cols: [&[f64]; 3], gm: &[f64], start: usize, out: &mut [f64]) {
    let [xs, ys, zs] = cols;
    let n = gm.len();
    let mut s = vec![0.0; n];
    let (targets, _) = out.as_chunks_mut::<3>();
    for (local, acc) in targets.iter_mut().enumerate() {
        let i = start + local;
        let (xi, yi, zi) = (xs[i], ys[i], zs[i]);
        for (((sj, &x), &y), &z) in s.iter_mut().zip(xs).zip(ys).zip(zs) {
            let (dx, dy, dz) = (x - xi, y - yi, z - zi);
            let r2 = dx * dx + dy * dy + dz * dz;
            *sj = 1.0 / (r2 * r2.sqrt());
        }
        let (mut ax, mut ay, mut az) = (0.0, 0.0, 0.0);
        for j in (0..i).chain(i + 1..n) {
            let f = gm[j] * s[j];
            ax += f * (xs[j] - xi);
            ay += f * (ys[j] - yi);
            az += f * (zs[j] - zi);
        }
        acc[0] = ax;
        acc[1] = ay;
        acc[2] = az;
    }
}

/// Noyau par corps cible (voir [`per_target_chunk`]), séquentiel si `pool` est `None`, sinon réparti par blocs
/// contigus de corps cibles sur les fils du pool. Le résultat est identique bit à bit pour tout nombre de fils.
pub fn newton_per_target_with(
    sc: &mut ForceScratch,
    pool: Option<&rayon::ThreadPool>,
    pos: &[f64],
    gm: &[f64],
    out: &mut [f64],
) {
    let n = gm.len();
    for i in 0..n {
        sc.xs[i] = pos[3 * i];
        sc.ys[i] = pos[3 * i + 1];
        sc.zs[i] = pos[3 * i + 2];
    }
    let cols = [&sc.xs[..n], &sc.ys[..n], &sc.zs[..n]];
    match pool {
        None => per_target_chunk(cols, gm, 0, &mut out[..3 * n]),
        Some(pool) => {
            // Le fil appelant participe au calcul (premier bloc) ; les autres blocs partent sur les fils du pool,
            // qui compte `threads - 1` fils. Évite un aller-retour bloquant du fil appelant à chaque évaluation.
            let blocks = pool.current_num_threads() + 1;
            let bodies_per_block = n.div_ceil(blocks).max(1);
            let mut chunks = out[..3 * n].chunks_mut(3 * bodies_per_block).enumerate();
            let first = chunks.next();
            pool.in_place_scope(|scope| {
                for (c, chunk) in chunks {
                    scope.spawn(move |_| per_target_chunk(cols, gm, c * bodies_per_block, chunk));
                }
                if let Some((c, chunk)) = first {
                    per_target_chunk(cols, gm, c * bodies_per_block, chunk);
                }
            });
        }
    }
}

/// Terme 1PN de Schwarzschild du corps primaire, IERS TN36 éq. 10.12, beta = gamma = 1 :
/// `da = mu / (c^2 r^3) [ (4 mu / r - v^2) r + 4 (r.v) v ]`, r et v héliocentriques.
#[inline(always)]
fn solar_post_newtonian(r: [f64; 3], v: [f64; 3], gm_primary: f64) -> [f64; 3] {
    let r2 = r[0] * r[0] + r[1] * r[1] + r[2] * r[2];
    let rn = r2.sqrt();
    let v2 = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    let rv = r[0] * v[0] + r[1] * v[1] + r[2] * v[2];
    let k = (gm_primary * INV_C2_S2_PER_M2) / (r2 * rn);
    let radial = (PN_COEFF_MU_OVER_R * gm_primary) / rn - PN_COEFF_V2 * v2;
    [
        k * (radial * r[0] + PN_COEFF_RDOTV * rv * v[0]),
        k * (radial * r[1] + PN_COEFF_RDOTV * rv * v[1]),
        k * (radial * r[2] + PN_COEFF_RDOTV * rv * v[2]),
    ]
}

/// Terme 1PN solaire sur une masse-test (sans masse : aucune réaction sur le primaire) : `r` et `v` relatifs au
/// primaire (de GM `gm_primary`). Même formule que pour les corps massifs ([`add_solar_post_newtonian`]).
pub fn solar_post_newtonian_on_test_mass(r: [f64; 3], v: [f64; 3], gm_primary: f64) -> [f64; 3] {
    solar_post_newtonian(r, v, gm_primary)
}

/// Ajoute le terme 1PN solaire à chaque corps sauf le primaire, et la réaction sur le primaire :
/// `a_primary -= sum_i (mu_i / mu_primary) da_i` (conserve `sum mu_i v_i` ; modele-dynamique.md).
/// `acc` est accumulé.
pub fn add_solar_post_newtonian(
    pos: &[f64],
    vel: &[f64],
    gm: &[f64],
    primary: usize,
    acc: &mut [f64],
) {
    let p3 = 3 * primary;
    let gm_primary = gm[primary];
    let (px, py, pz) = (pos[p3], pos[p3 + 1], pos[p3 + 2]);
    let (pvx, pvy, pvz) = (vel[p3], vel[p3 + 1], vel[p3 + 2]);
    let (mut rax, mut ray, mut raz) = (0.0, 0.0, 0.0);
    for i in 0..gm.len() {
        if i == primary {
            continue;
        }
        let i3 = 3 * i;
        let da = solar_post_newtonian(
            [pos[i3] - px, pos[i3 + 1] - py, pos[i3 + 2] - pz],
            [vel[i3] - pvx, vel[i3 + 1] - pvy, vel[i3 + 2] - pvz],
            gm_primary,
        );
        acc[i3] += da[0];
        acc[i3 + 1] += da[1];
        acc[i3 + 2] += da[2];
        let ratio = gm[i] / gm_primary;
        rax += ratio * da[0];
        ray += ratio * da[1];
        raz += ratio * da[2];
    }
    acc[p3] -= rax;
    acc[p3 + 1] -= ray;
    acc[p3 + 2] -= raz;
}

/// Accélération totale (Newton, plus 1PN solaire si `model.solar_1pn`) de tous les corps depuis (pos, vel).
pub fn accelerations(
    scratch: &mut ForceScratch,
    model: ForceModel,
    pool: Option<&rayon::ThreadPool>,
    gm: &[f64],
    pos: &[f64],
    vel: &[f64],
    out: &mut [f64],
) {
    match model.kernel {
        ForceKernel::Pairwise => newton_pairwise_with(scratch, pos, gm, out),
        ForceKernel::PerTarget => newton_per_target_with(scratch, pool, pos, gm, out),
    }
    if model.solar_1pn {
        add_solar_post_newtonian(pos, vel, gm, PRIMARY_BODY_INDEX, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn three_bodies() -> (Vec<f64>, Vec<f64>) {
        (
            vec![1e3, 2e3, 5e3, 1e11, -3e10, 2e9, -5e10, 7e10, 1e8],
            vec![1e14, 4e12, 9e11],
        )
    }

    #[test]
    fn two_bodies_attract_with_opposite_momentum() {
        let pos = [0.0, 0.0, 0.0, 2.0, 0.0, 0.0];
        let gm = [4.0, 1.0];
        let mut a = [0.0; 6];
        newton_pairwise(&pos, &gm, &mut a);
        // a_0 = gm_1 / r^2 vers +x ; a_1 = -gm_0 / r^2.
        assert_eq!(a, [0.25, 0.0, 0.0, -1.0, 0.0, 0.0]);
    }

    #[test]
    fn per_target_is_bit_identical_to_pairwise() {
        let (pos, gm) = three_bodies();
        let (mut a, mut b) = ([0.0; 9], [0.0; 9]);
        newton_pairwise(&pos, &gm, &mut a);
        newton_per_target_with(&mut ForceScratch::new(3), None, &pos, &gm, &mut b);
        for (x, y) in a.iter().zip(&b) {
            assert_eq!(x.to_bits(), y.to_bits());
        }
    }

    #[test]
    fn newton_conserves_momentum() {
        let (pos, gm) = three_bodies();
        let mut a = [0.0; 9];
        newton_pairwise(&pos, &gm, &mut a);
        for c in 0..3 {
            let total: f64 = (0..3).map(|i| gm[i] * a[3 * i + c]).sum();
            let scale: f64 = (0..3).map(|i| (gm[i] * a[3 * i + c]).abs()).sum();
            assert!(total.abs() <= 1e-14 * scale, "{c}: {total}");
        }
    }

    #[test]
    fn post_newtonian_term_matches_closed_form_for_circular_motion() {
        // Corps de GM nul en orbite circulaire autour du primaire : r.v = 0, v^2 = mu/r, donc
        // da = mu/(c^2 r^3) * (4 mu/r - mu/r) r = 3 mu^2 / (c^2 r^3) vers l'extérieur.
        let mu: f64 = 1.0e20;
        let r: f64 = 1.0e11;
        let v = (mu / r).sqrt();
        let pos = [0.0, 0.0, 0.0, r, 0.0, 0.0];
        let vel = [0.0, 0.0, 0.0, 0.0, v, 0.0];
        let gm = [mu, 0.0];
        let mut a = [0.0; 6];
        add_solar_post_newtonian(&pos, &vel, &gm, 0, &mut a);
        let c2 = SPEED_OF_LIGHT_M_PER_S * SPEED_OF_LIGHT_M_PER_S;
        let expected = 3.0 * mu * mu / (c2 * r * r * r);
        assert!((a[3] / expected - 1.0).abs() < 1e-14);
        assert_eq!((a[4], a[5]), (0.0, 0.0));
        // Masse nulle : aucune réaction sur le primaire.
        assert_eq!(&a[..3], &[0.0, 0.0, 0.0]);
    }

    #[test]
    fn accelerations_adds_the_1pn_term_to_body_0_only_when_enabled() {
        let (pos, gm) = three_bodies();
        let vel = [1.0, 2.0, 3.0, 1e4, -2e4, 3e3, 2e4, 1e4, -1e3];
        let run = |kernel, solar_1pn| {
            let mut out = [0.0; 9];
            accelerations(
                &mut ForceScratch::new(3),
                ForceModel { kernel, solar_1pn },
                None,
                &gm,
                &pos,
                &vel,
                &mut out,
            );
            out
        };
        let newton = run(ForceKernel::Pairwise, false);
        let with_pn = run(ForceKernel::Pairwise, true);
        let mut direct = newton;
        add_solar_post_newtonian(&pos, &vel, &gm, PRIMARY_BODY_INDEX, &mut direct);
        assert_eq!(with_pn.map(f64::to_bits), direct.map(f64::to_bits));
        assert_ne!(with_pn, newton);
        // Les deux noyaux donnent le même résultat bit à bit, avec ou sans 1PN.
        for pn in [false, true] {
            assert_eq!(
                run(ForceKernel::PerTarget, pn).map(f64::to_bits),
                run(ForceKernel::Pairwise, pn).map(f64::to_bits)
            );
        }
    }

    #[test]
    fn post_newtonian_reaction_conserves_gm_weighted_momentum_rate() {
        let (pos, gm) = three_bodies();
        let vel = [1.0, 2.0, 3.0, 1e4, -2e4, 3e3, 2e4, 1e4, -1e3];
        let mut a = [0.0; 9];
        add_solar_post_newtonian(&pos, &vel, &gm, 0, &mut a);
        for c in 0..3 {
            let total: f64 = (0..3).map(|i| gm[i] * a[3 * i + c]).sum();
            let scale: f64 = (0..3).map(|i| (gm[i] * a[3 * i + c]).abs()).sum();
            assert!(total.abs() <= 1e-14 * scale, "{c}: {total}");
        }
    }
}
