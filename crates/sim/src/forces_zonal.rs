//! Terme d'aplatissement J2 / J4 des corps aplatis, dans un fichier distinct de `forces.rs` (EF-04 (3), lot 1b d'E1.2,
//! ADR-0029 « J2/J4 livrés en 1b »).
//!
//! Autorité : `docs/physics/lunes-et-aplatissement.md` § 3.3 (formule, signe), § 3.7 (pôle), § 5.2 (rayon d'application et raccord
//! C²), D119 (le raccord C² s'applique aussi aux corps massifs) ; tolérance `TOL-67` ; coefficients : `docs/physics/constantes.md`
//! (« Zonaux et rayons de référence »), recopiés avec leur source par `pandora-data`, jamais lus ici de mémoire.
//!
//! # Formule
//!
//! Pour un corps à `r = r_i - r_P` de la planète, `r̂ = r/|r|`, pôle unitaire `k̂`, `z = r̂·k̂` :
//!
//! ```text
//! a_i = sum_{n in {2,4}} mu_P J_n R_ref^n / r^(n+2) [ (n+1) P_n(z) r̂ - P_n'(z) (k̂ - z r̂) ]
//! ```
//!
//! C'est `∇U` de `U = -(mu_P/r) sum J_n (R_ref/r)^n P_n(z)` (harmoniques non normalisés). Contrôles de signe : équateur
//! `a = -(3/2) mu J2 R²/r⁴ r̂`, pôle `a = +3 mu J2 R²/r⁴ r̂`. `mu_P` est le GM de la planète SEULE : dans le bloc, le GM
//! intégré de la planète contient ses lunes repliées (`folded_gm_m3_per_s2`), qu'on retire.
//!
//! # Rayon d'application et raccord C² (§ 5.2, D119)
//!
//! Le zonal n'est ressenti qu'à moins de `R_app = (3 mu_P |J2| R_ref² / a_lim)^(1/4)`, `a_lim = 10^-13 m s^-2`, avec le poids
//! quintique `w(d)` de [`blend_weight`] : 1 sous `R_app`, 0 au-delà de `1,25 R_app`, C² entre les deux. `w` est calculé à CHAQUE
//! évaluation de force, sur la position de l'évaluation et celle de la planète au même instant : la force est une fonction de la
//! seule position (aucun choix par sous-pas), donc la trajectoire converge quand le pas diminue. Erreur de modèle : nulle sous
//! `R_app`, `<= a_lim` dans la couronne, `<= a_lim (R_app/d)^4` au-delà.
//!
//! # Qui ressent le terme
//!
//! - tout corps massif du bloc à moins de `1,25 R_app` d'un corps aplati, avec la réaction `-(gm_i/gm_P) a_i` sur la planète
//!   (conserve `sum gm_k v_k`) ;
//! - les membres d'un système (les lunes) ressentent en plus `Δ J2`, `Δ J4` des lunes repliées (§ 3.5, constantes figées) ;
//! - toute masse-test à moins de `1,25 R_app` (D113 pour la Terre, § 5.2), sans les `Δ J_n` (une masse-test peut passer dans
//!   l'anneau des repliées).
//!
//! # Pôle
//!
//! Évalué UNE fois au début de chaque pas (`ZonalField::poles_at`), fonction pure du temps ([`crate::iau_pole`]) : la force reste
//! une fonction de l'état au sein du pas. Le pôle est cinématique : aucun événement ne le modifie (CA-111).
//!
//! # Déterminisme
//!
//! Boucles dans l'ordre des indices, opérations `+ - * /` et `sqrt` IEEE, transcendantes par `det_math` (D3) ; aucun FMA.
//! Mutation sur place (règle 5) : `add_to_massive` accumule dans le tampon `acc` fourni par la boucle chaude d'IAS15.

use std::collections::BTreeSet;

use crate::det_math;
use crate::iau_pole::IauPole;
use crate::state::SimError;

mod codec;

/// Seuil d'accélération du modèle de force d'E1.2 (ADR-0029, D100, lunes § 5.1), m s^-2.
pub const A_LIM_M_PER_S2: f64 = 1.0e-13;
/// Rapport de la couronne du raccord : `R_out = 1,25 R_app`.
pub const BLEND_RATIO: f64 = 1.25;
/// Nombre maximal de corps aplatis d'un champ (largeur du tableau de pôles : pas d'allocation par pas).
pub const MAX_ZONAL_BODIES: usize = 8;
/// Nombre maximal de membres d'un corps aplati : un système compte au plus 8 membres, la planète comprise (codec de région,
/// `Local::Member`), donc au plus 7 lunes. Borne la boucle de forces contre un fichier hostile (revue du lot 1g, B1).
pub const MAX_ZONAL_MEMBERS: usize = 8;

/// Pôles évalués au début d'un pas, dans l'ordre des corps du champ.
pub type Poles = [[f64; 3]; MAX_ZONAL_BODIES];

/// Poids quintique C² : 1 sous `r_in_m`, 0 au-delà de `1,25 r_in_m`, `1 - s³ (10 - 15 s + 6 s²)` entre les deux,
/// `s = (d - r_in) / (0,25 r_in)`. Les dérivées première et seconde sont nulles en `s` = 0 et `s` = 1.
pub fn blend_weight(d_m: f64, r_in_m: f64) -> f64 {
    let s = (d_m - r_in_m) / ((BLEND_RATIO - 1.0) * r_in_m);
    if s <= 0.0 {
        1.0
    } else if s >= 1.0 {
        0.0
    } else {
        1.0 - s * s * s * (10.0 - 15.0 * s + 6.0 * s * s)
    }
}

/// Rayon d'application du zonal `R_app = (3 mu |J2| R_ref² / a_lim)^(1/4)`, m (lunes § 5.2).
pub fn application_radius_m(mu_m3_per_s2: f64, j2: f64, r_ref_m: f64) -> f64 {
    det_math::pow(
        3.0 * mu_m3_per_s2 * j2.abs() * r_ref_m * r_ref_m / A_LIM_M_PER_S2,
        0.25,
    )
}

/// Accélération zonale (J2 et J4) d'un corps à `r` (vecteur planète vers corps, m), pôle unitaire `pole`, GM de la planète
/// seule `mu_m3_per_s2`, rayon de référence `r_ref_m` : formule du module, `-` contrôles de signe. `j4 = 0` : J2 seul.
pub fn zonal_acceleration(
    r: [f64; 3],
    pole: [f64; 3],
    mu_m3_per_s2: f64,
    r_ref_m: f64,
    j2: f64,
    j4: f64,
) -> [f64; 3] {
    let r2 = r[0] * r[0] + r[1] * r[1] + r[2] * r[2];
    let inv = 1.0 / r2.sqrt();
    let rh = [r[0] * inv, r[1] * inv, r[2] * inv];
    let z = rh[0] * pole[0] + rh[1] * pole[1] + rh[2] * pole[2];
    let z2 = z * z;
    let inv2 = inv * inv;
    let r_ref2 = r_ref_m * r_ref_m;
    // n = 2 : P2 = (3 z² - 1) / 2, P2' = 3 z ; mu J2 R² / r⁴.
    let c2 = mu_m3_per_s2 * j2 * r_ref2 * inv2 * inv2;
    let mut radial = 3.0 * (0.5 * (3.0 * z2 - 1.0)) * c2;
    let mut polar = 3.0 * z * c2;
    if j4 != 0.0 {
        // n = 4 : P4 = (35 z⁴ - 30 z² + 3) / 8, P4' = (140 z³ - 60 z) / 8 ; mu J4 R⁴ / r⁶.
        let c4 = mu_m3_per_s2 * j4 * r_ref2 * r_ref2 * inv2 * inv2 * inv2;
        radial += 5.0 * ((35.0 * z2 * z2 - 30.0 * z2 + 3.0) / 8.0) * c4;
        polar += ((140.0 * z2 * z - 60.0 * z) / 8.0) * c4;
    }
    // - P_n' (k - z r̂) = - P_n' k + P_n' z r̂.
    let along_r = radial + polar * z;
    [
        along_r * rh[0] - polar * pole[0],
        along_r * rh[1] - polar * pole[1],
        along_r * rh[2] - polar * pole[2],
    ]
}

/// Un corps aplati : constantes sourcées (copiées de `pandora-data`, jamais recalculées après un événement, EF-04 (3) / m8),
/// pôle IAU et membres qui ressentent en plus les `Δ J_n` des lunes repliées.
#[derive(Debug, Clone, PartialEq)]
pub struct ZonalBody {
    index: usize,
    /// GM de la planète seule à la construction, m³/s² : fixe `r_app_m`, gardé pour que le codec de fichier reconstruise le
    /// même corps au bit près (lot 1g).
    construction_mu_alone_m3_per_s2: f64,
    folded_gm_m3_per_s2: f64,
    r_ref_m: f64,
    j2: f64,
    j4: f64,
    r_app_m: f64,
    members: Vec<usize>,
    delta_j2: f64,
    delta_j4: f64,
    pole: IauPole,
}

/// Données de construction d'un [`ZonalBody`] (une structure plutôt que dix paramètres : lisibilité des sites d'appel).
#[derive(Debug, Clone, PartialEq)]
pub struct ZonalBodySpec {
    /// Indice du corps dans l'état massif.
    pub index: usize,
    /// GM de la planète seule à la construction, m³/s² : fixe `R_app` (constante ensuite).
    pub mu_alone_m3_per_s2: f64,
    /// GM des lunes repliées contenu dans le GM intégré du corps (0 sans lune repliée) : `mu_P = gm[index] - folded`.
    pub folded_gm_m3_per_s2: f64,
    pub r_ref_m: f64,
    pub j2: f64,
    pub j4: f64,
    /// Indices massifs des lunes membres du système (ressentent `Δ J_n`) ; vide sans système.
    pub members: Vec<usize>,
    pub delta_j2: f64,
    pub delta_j4: f64,
    pub pole: IauPole,
}

impl ZonalBody {
    /// Corps validé : constantes finies, `R_ref > 0`, GM de la planète seule `> 0`, GM replié `>= 0`, J2 non nul.
    ///
    /// # Errors
    /// `SimError::Invalid`.
    pub fn new(spec: ZonalBodySpec) -> Result<Self, SimError> {
        let bad = |m: &str| Err(SimError::Invalid(format!("ZonalBody : {m}")));
        let finite = [
            spec.mu_alone_m3_per_s2,
            spec.folded_gm_m3_per_s2,
            spec.r_ref_m,
            spec.j2,
            spec.j4,
            spec.delta_j2,
            spec.delta_j4,
        ]
        .iter()
        .all(|v| v.is_finite());
        if !finite {
            return bad("valeur non finie");
        }
        if !(spec.mu_alone_m3_per_s2 > 0.0 && spec.folded_gm_m3_per_s2 >= 0.0 && spec.r_ref_m > 0.0)
        {
            return bad("GM de la planète seule > 0, GM replié >= 0 et R_ref > 0 exigés");
        }
        if spec.j2 == 0.0 {
            return bad("J2 nul : un corps sans aplatissement n'entre pas dans le champ");
        }
        let distinct: BTreeSet<usize> = spec.members.iter().copied().collect();
        if spec.members.len() > MAX_ZONAL_MEMBERS || distinct.len() != spec.members.len() {
            return bad("au plus 8 membres, sans doublon");
        }
        if spec.members.contains(&spec.index) {
            return bad("un corps n'est pas membre de son propre système");
        }
        Ok(Self {
            r_app_m: application_radius_m(spec.mu_alone_m3_per_s2, spec.j2, spec.r_ref_m),
            construction_mu_alone_m3_per_s2: spec.mu_alone_m3_per_s2,
            index: spec.index,
            folded_gm_m3_per_s2: spec.folded_gm_m3_per_s2,
            r_ref_m: spec.r_ref_m,
            j2: spec.j2,
            j4: spec.j4,
            members: spec.members,
            delta_j2: spec.delta_j2,
            delta_j4: spec.delta_j4,
            pole: spec.pole,
        })
    }

    pub fn index(&self) -> usize {
        self.index
    }
    pub fn r_ref_m(&self) -> f64 {
        self.r_ref_m
    }
    /// GM de la planète seule à la construction, m³/s² (fixe `R_app`, constant ensuite).
    pub fn construction_mu_alone_m3_per_s2(&self) -> f64 {
        self.construction_mu_alone_m3_per_s2
    }
    /// GM des lunes repliées contenu dans le GM intégré du corps, m³/s².
    pub fn folded_gm_m3_per_s2(&self) -> f64 {
        self.folded_gm_m3_per_s2
    }
    pub fn j2(&self) -> f64 {
        self.j2
    }
    pub fn j4(&self) -> f64 {
        self.j4
    }
    /// Rayon d'application `R_app`, m (constante, fixée à la construction).
    pub fn r_app_m(&self) -> f64 {
        self.r_app_m
    }
    pub fn members(&self) -> &[usize] {
        &self.members
    }
    pub fn delta_j2(&self) -> f64 {
        self.delta_j2
    }
    pub fn delta_j4(&self) -> f64 {
        self.delta_j4
    }
    pub fn pole(&self) -> &IauPole {
        &self.pole
    }
    /// GM de la planète seule pour un GM intégré `gm_m3_per_s2` (suit le GM après un événement : « un nouveau GM entre dans
    /// `mu_P` », lunes § 3.3).
    ///
    /// Coupé à 0 si le GM intégré passe sous le GM replié (événement qui réduit le GM de la planète) : le terme s'éteint, aucun
    /// changement de signe de `mu_P` (décision de l'orchestrateur, lot 1b ; l'événement n'est pas refusé).
    pub fn mu_alone_m3_per_s2(&self, gm_m3_per_s2: f64) -> f64 {
        let alone = gm_m3_per_s2 - self.folded_gm_m3_per_s2;
        if alone > 0.0 { alone } else { 0.0 }
    }
}

/// Les corps aplatis d'une région (au plus [`MAX_ZONAL_BODIES`]), dans l'ordre de leur indice massif.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ZonalField {
    bodies: Vec<ZonalBody>,
}

impl ZonalField {
    /// Champ validé : au plus 8 corps, indices distincts.
    ///
    /// # Errors
    /// `SimError::Invalid`.
    pub fn new(bodies: Vec<ZonalBody>) -> Result<Self, SimError> {
        if bodies.len() > MAX_ZONAL_BODIES {
            return Err(SimError::Invalid(format!(
                "ZonalField : {} corps, au plus {MAX_ZONAL_BODIES}",
                bodies.len()
            )));
        }
        let distinct: BTreeSet<usize> = bodies.iter().map(ZonalBody::index).collect();
        if distinct.len() != bodies.len() {
            return Err(SimError::Invalid("ZonalField : indices en double".into()));
        }
        Ok(Self { bodies })
    }

    pub fn bodies(&self) -> &[ZonalBody] {
        &self.bodies
    }

    pub fn is_empty(&self) -> bool {
        self.bodies.is_empty()
    }

    /// Les indices du champ sont dans un état de `n_bodies` corps massifs.
    ///
    /// # Errors
    /// `SimError::Invalid` : indice de corps ou de membre hors de l'état.
    pub fn validate_for(&self, n_bodies: usize) -> Result<(), SimError> {
        let out = |i: usize| i >= n_bodies;
        if self
            .bodies
            .iter()
            .any(|b| out(b.index) || b.members.iter().any(|m| out(*m)))
        {
            return Err(SimError::Invalid(format!(
                "ZonalField : indice hors de l'état massif ({n_bodies} corps)"
            )));
        }
        Ok(())
    }

    /// Pôles de tous les corps à `t_tdb_s` (début de pas). Fonction pure du temps.
    pub fn poles_at(&self, t_tdb_s: f64) -> Poles {
        let mut poles = [[0.0; 3]; MAX_ZONAL_BODIES];
        for (slot, body) in poles.iter_mut().zip(&self.bodies) {
            *slot = body.pole.direction_at(t_tdb_s);
        }
        poles
    }

    /// Le champ après le retrait des corps massifs `removed` (indices de l'état AVANT retrait) : un corps aplati retiré sort du
    /// champ, un membre retiré sort de sa liste, les indices restants se décalent comme ceux de l'état.
    pub fn after_removal(&self, removed: &BTreeSet<usize>) -> Self {
        let shift = |i: usize| i - removed.range(..i).count();
        let bodies = self
            .bodies
            .iter()
            .filter(|b| !removed.contains(&b.index))
            .map(|b| ZonalBody {
                index: shift(b.index),
                members: b
                    .members
                    .iter()
                    .filter(|m| !removed.contains(m))
                    .map(|m| shift(*m))
                    .collect(),
                ..b.clone()
            })
            .collect();
        Self { bodies }
    }

    /// Le champ quand le corps `index` devient un point massif (amas de débris, `J_n = 0`) : son terme sort du champ, et
    /// s'il est une lune, il sort des listes de membres. Aucun indice ne change. La liste `members` ne porte que les `ΔJ_n` des
    /// lunes repliées : le corps qui en sort subit toujours J2 et J4 de sa planète (EVA § 2.4).
    pub fn without_oblateness(&self, index: usize) -> Self {
        let bodies = self
            .bodies
            .iter()
            .filter(|b| b.index != index)
            .map(|b| ZonalBody {
                members: b.members.iter().copied().filter(|m| *m != index).collect(),
                ..b.clone()
            })
            .collect();
        Self { bodies }
    }

    /// Le champ dans une autre numérotation des corps (lot 1f, bac à sable du tir visé) : `map` rend le nouvel indice d'un
    /// corps, ou `None` s'il n'y figure pas. Un corps aplati sans nouvel indice sort du champ ; un membre sans nouvel indice sort de
    /// sa liste. Les constantes sont gardées telles quelles.
    pub fn remapped(&self, map: &dyn Fn(usize) -> Option<usize>) -> Self {
        let bodies = self
            .bodies
            .iter()
            .filter_map(|b| {
                Some(ZonalBody {
                    index: map(b.index)?,
                    members: b.members.iter().filter_map(|m| map(*m)).collect(),
                    ..b.clone()
                })
            })
            .collect();
        Self { bodies }
    }

    /// Ajoute à `acc` (entrelacé) l'accélération zonale des corps massifs `pos` (entrelacé, GM `gm`), réaction sur la planète
    /// comprise, avec les `poles` du début de pas. Corps hors de `1,25 R_app` : aucun calcul (distance au carré seulement).
    pub fn add_to_massive(&self, poles: &Poles, gm: &[f64], pos: &[f64], acc: &mut [f64]) {
        for (b, pole) in self.bodies.iter().zip(poles) {
            let p3 = 3 * b.index;
            let (px, py, pz) = (pos[p3], pos[p3 + 1], pos[p3 + 2]);
            let mu = b.mu_alone_m3_per_s2(gm[b.index]);
            let out2 = (BLEND_RATIO * b.r_app_m) * (BLEND_RATIO * b.r_app_m);
            let (mut rax, mut ray, mut raz) = (0.0, 0.0, 0.0);
            for i in 0..gm.len() {
                if i == b.index {
                    continue;
                }
                let i3 = 3 * i;
                let r = [pos[i3] - px, pos[i3 + 1] - py, pos[i3 + 2] - pz];
                let d2 = r[0] * r[0] + r[1] * r[1] + r[2] * r[2];
                if d2 >= out2 {
                    continue;
                }
                let w = blend_weight(d2.sqrt(), b.r_app_m);
                if w == 0.0 {
                    continue;
                }
                let (j2, j4) = if b.members.contains(&i) {
                    (b.j2 + b.delta_j2, b.j4 + b.delta_j4)
                } else {
                    (b.j2, b.j4)
                };
                let a = zonal_acceleration(r, *pole, mu, b.r_ref_m, j2, j4);
                let (ax, ay, az) = (w * a[0], w * a[1], w * a[2]);
                acc[i3] += ax;
                acc[i3 + 1] += ay;
                acc[i3 + 2] += az;
                let ratio = gm[i] / gm[b.index];
                rax += ratio * ax;
                ray += ratio * ay;
                raz += ratio * az;
            }
            acc[p3] -= rax;
            acc[p3 + 1] -= ray;
            acc[p3 + 2] -= raz;
        }
    }

    /// Accélération zonale d'une masse-test en `x` (sans masse : aucune réaction, aucun `Δ J_n`), les corps massifs étant en
    /// `body_pos` (entrelacé, au même instant) et de GM `gm`.
    pub fn acceleration_on_test_mass(
        &self,
        poles: &Poles,
        gm: &[f64],
        body_pos: &[f64],
        x: [f64; 3],
    ) -> [f64; 3] {
        let mut total = [0.0; 3];
        for (b, pole) in self.bodies.iter().zip(poles) {
            let p3 = 3 * b.index;
            let r = [
                x[0] - body_pos[p3],
                x[1] - body_pos[p3 + 1],
                x[2] - body_pos[p3 + 2],
            ];
            let d2 = r[0] * r[0] + r[1] * r[1] + r[2] * r[2];
            let out = BLEND_RATIO * b.r_app_m;
            if d2 >= out * out {
                continue;
            }
            let w = blend_weight(d2.sqrt(), b.r_app_m);
            if w == 0.0 {
                continue;
            }
            let mu = b.mu_alone_m3_per_s2(gm[b.index]);
            let a = zonal_acceleration(r, *pole, mu, b.r_ref_m, b.j2, b.j4);
            total[0] += w * a[0];
            total[1] += w * a[1];
            total[2] += w * a[2];
        }
        total
    }
}
