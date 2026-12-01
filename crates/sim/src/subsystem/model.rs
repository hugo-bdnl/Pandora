//! Modèle de forces internes d'un système planète + lunes (lunes-et-aplatissement.md § 3.2) : zonal de la planète
//! sur les lunes, figure propre des lunes, 1PN de la planète, avec leurs réactions sur la planète. Le Newton par paires
//! et la marée externe ne sont pas ici (noyau d'`ias15_core`, `tide.rs`).
//!
//! Le zonal est celui de production (`forces_zonal::zonal_acceleration`, lot 1b) : une seule formule dans `sim`.
//!
//! Les mêmes termes servent au sous-système (indices 0..n) et à l'intégration d'un bloc (indices dispersés dans l'état
//! global) : la fonction reçoit les indices des membres dans les tableaux entrelacés. `idx[0]` est la planète.
//!
//! Réactions : `a_P -= (mu_i / gm[idx[0]]) a_i`, avec le GM de la PLANÈTE EFFECTIVE de l'état (`mu_P'`), pour que
//! `sum_k gm_k a_k` soit nul à l'arrondi (le barycentre reste à l'origine, TOL-79). Le GM de la planète seule (`mu_P`)
//! sert à l'amplitude des termes zonal et de figure (§ 3.3, § 3.4). Écart d'un facteur 1 + 10^-9 au plus avec la
//! notation du document, consigné au rapport.

use crate::forces_zonal::zonal_acceleration;
use crate::iau_pole::IauPole;

use super::terms::{figure_acceleration, planet_post_newtonian};

/// Paramètres d'un système planète + lunes.
#[derive(Debug, Clone, PartialEq)]
pub struct SystemModel {
    /// Nom (diagnostic).
    pub name: String,
    /// GM de la planète seule, m^3/s^2 (zonal, figure).
    pub mu_planet_alone_m3_per_s2: f64,
    /// Rayon de référence des harmoniques, m.
    pub r_ref_m: f64,
    /// J2 vu par les MEMBRES : J2 de la planète + `Delta J2` des lunes repliées (§ 3.5). Les masses-tests voient le J2 de la
    /// planète seule (règle P-B du monde), pas ce champ.
    pub j2_members: f64,
    /// J4 vu par les membres.
    pub j4_members: f64,
    /// Pôle de la planète (IAU 2015, évalué au début de chaque pas).
    pub pole: IauPole,
    /// Par membre (planète en tête, valeur ignorée) : `K_s = R_s^2 (J2_s / 2 + 3 C22_s)` en m^2, 0 sans figure propre.
    pub figure_k_m2: Vec<f64>,
    /// 1PN de la planète sur ses lunes.
    pub planet_1pn: bool,
}

impl SystemModel {
    /// Le modèle du système réduit aux membres de rang `ranks` (la planète, rang 0, d'abord ; rangs strictement croissants) :
    /// `figure_k_m2[m]` du modèle réduit est la constante du membre de rang `ranks[m]`. Un système dissous dont une lune a
    /// été retirée applique ainsi à chaque lune restante SA constante de figure, quelle que soit sa position dans la liste
    /// (revue du lot 1d, M2).
    ///
    /// # Errors
    /// Rang absent du modèle, rangs non croissants ou sans la planète en tête.
    pub fn restricted_to(&self, ranks: &[usize]) -> Result<Self, crate::SimError> {
        let ordered = ranks.first() == Some(&0) && ranks.windows(2).all(|w| w[0] < w[1]);
        let k = ranks
            .iter()
            .map(|&r| self.figure_k_m2.get(r).copied())
            .collect::<Option<Vec<f64>>>();
        match (ordered, k) {
            (true, Some(figure_k_m2)) => Ok(Self {
                figure_k_m2,
                ..self.clone()
            }),
            _ => Err(crate::SimError::Invalid(format!(
                "modèle de système : rangs de membres {ranks:?} invalides pour {} membres",
                self.figure_k_m2.len()
            ))),
        }
    }

    /// Ajoute à `acc` la figure propre des lunes et le 1PN de la planète (§ 3.4, § 3.6), SANS le zonal : un système dissous
    /// (§ 7) garde ces deux termes sur ses couples planète–lune, tandis que son zonal passe par le champ des corps aplatis du
    /// global (`ZonalField`, rayon d'application `R_app`). Mêmes réactions et même ordre de sommation que
    /// [`Self::add_internal_terms`] pour ces deux termes.
    pub fn add_figure_and_1pn_terms(
        &self,
        idx: &[usize],
        gm: &[f64],
        pos: &[f64],
        vel: &[f64],
        acc: &mut [f64],
    ) {
        let p = 3 * idx[0];
        let mu_eff = gm[idx[0]];
        let planet_pos = [pos[p], pos[p + 1], pos[p + 2]];
        let planet_vel = [vel[p], vel[p + 1], vel[p + 2]];
        let mut reaction = [0.0_f64; 3];
        for (m, &i) in idx.iter().enumerate().skip(1) {
            let q = 3 * i;
            let r = [
                pos[q] - planet_pos[0],
                pos[q + 1] - planet_pos[1],
                pos[q + 2] - planet_pos[2],
            ];
            let mut a = [0.0_f64; 3];
            let k = self.figure_k_m2[m];
            if k != 0.0 {
                a = figure_acceleration(r, self.mu_planet_alone_m3_per_s2, k);
            }
            if self.planet_1pn {
                let v = [
                    vel[q] - planet_vel[0],
                    vel[q + 1] - planet_vel[1],
                    vel[q + 2] - planet_vel[2],
                ];
                let d = planet_post_newtonian(r, v, mu_eff);
                for c in 0..3 {
                    a[c] += d[c];
                }
            }
            let ratio = gm[i] / mu_eff;
            for c in 0..3 {
                acc[q + c] += a[c];
                reaction[c] += ratio * a[c];
            }
        }
        for c in 0..3 {
            acc[p + c] -= reaction[c];
        }
    }

    /// Ajoute à `acc` les termes internes de ce système. `idx` : indices des membres dans les tableaux entrelacés,
    /// la planète en premier ; `pole` : pôle unitaire évalué au début du pas.
    pub fn add_internal_terms(
        &self,
        idx: &[usize],
        gm: &[f64],
        pos: &[f64],
        vel: &[f64],
        pole: [f64; 3],
        acc: &mut [f64],
    ) {
        let p = 3 * idx[0];
        let mu_eff = gm[idx[0]];
        let planet_pos = [pos[p], pos[p + 1], pos[p + 2]];
        let planet_vel = [vel[p], vel[p + 1], vel[p + 2]];
        let mut reaction = [0.0_f64; 3];
        for (m, &i) in idx.iter().enumerate().skip(1) {
            let q = 3 * i;
            let r = [
                pos[q] - planet_pos[0],
                pos[q + 1] - planet_pos[1],
                pos[q + 2] - planet_pos[2],
            ];
            let mut a = zonal_acceleration(
                r,
                pole,
                self.mu_planet_alone_m3_per_s2,
                self.r_ref_m,
                self.j2_members,
                self.j4_members,
            );
            let k = self.figure_k_m2[m];
            if k != 0.0 {
                let f = figure_acceleration(r, self.mu_planet_alone_m3_per_s2, k);
                for c in 0..3 {
                    a[c] += f[c];
                }
            }
            if self.planet_1pn {
                let v = [
                    vel[q] - planet_vel[0],
                    vel[q + 1] - planet_vel[1],
                    vel[q + 2] - planet_vel[2],
                ];
                let d = planet_post_newtonian(r, v, mu_eff);
                for c in 0..3 {
                    a[c] += d[c];
                }
            }
            let ratio = gm[i] / mu_eff;
            for c in 0..3 {
                acc[q + c] += a[c];
                reaction[c] += ratio * a[c];
            }
        }
        for c in 0..3 {
            acc[p + c] -= reaction[c];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::subsystem::PoleModel;

    fn jovian() -> SystemModel {
        SystemModel {
            name: "Jupiter".into(),
            mu_planet_alone_m3_per_s2: 1.266865319003704e17,
            r_ref_m: 71_492_000.0,
            j2_members: 1.46965063e-2,
            j4_members: -5.866085e-4,
            pole: PoleModel::JUPITER.to_iau_pole(),
            figure_k_m2: vec![0.0, 5.0e9, 0.0],
            planet_1pn: true,
        }
    }

    /// Revue du lot 1d, M2 : un modèle réduit aux rangs restants donne à chaque lune SA constante de figure.
    #[test]
    fn a_restricted_model_keeps_the_figure_constant_of_each_remaining_rank() {
        let mut model = jovian();
        model.figure_k_m2 = vec![0.0, 1.0e9, 2.0e9, 3.0e9];
        let reduced = model.restricted_to(&[0, 1, 3]).expect("rangs valides");
        assert_eq!(reduced.figure_k_m2, vec![0.0, 1.0e9, 3.0e9]);
        let full = model.restricted_to(&[0, 1, 2, 3]).expect("tous les rangs");
        assert_eq!(full, model, "tous les rangs : le même modèle, bit pour bit");
        for bad in [&[1_usize, 2][..], &[0, 2, 1], &[0, 4], &[]] {
            assert!(model.restricted_to(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn internal_terms_conserve_the_gm_weighted_momentum_rate() {
        let model = jovian();
        let gm = [1.2672e17, 5.96e12, 3.2e12];
        let pos = [
            1.0e3, -2.0e3, 5.0e2, 4.2e8, 1.0e7, 2.0e6, -3.0e8, 4.0e8, 1.0e8,
        ];
        let vel = [1.0, 2.0, 3.0, 1.0e3, 1.7e4, 2.0e2, -1.0e4, 8.0e3, 5.0e2];
        let mut acc = [0.0; 9];
        model.add_internal_terms(&[0, 1, 2], &gm, &pos, &vel, [0.1, 0.2, 0.97], &mut acc);
        for c in 0..3 {
            let total: f64 = (0..3).map(|i| gm[i] * acc[3 * i + c]).sum();
            let scale: f64 = (0..3).map(|i| (gm[i] * acc[3 * i + c]).abs()).sum();
            assert!(total.abs() <= 1e-14 * scale, "{c}: {total} {scale}");
        }
        assert!(acc[3..].iter().any(|a| *a != 0.0));
    }

    #[test]
    fn indices_may_be_scattered_in_the_state() {
        // Même système dans deux dispositions : les accélérations des membres sont celles de la disposition compacte.
        let model = jovian();
        let gm = [1.2672e17, 5.96e12, 3.2e12];
        let pos = [
            1.0e3, -2.0e3, 5.0e2, 4.2e8, 1.0e7, 2.0e6, -3.0e8, 4.0e8, 1.0e8,
        ];
        let vel = [1.0, 2.0, 3.0, 1.0e3, 1.7e4, 2.0e2, -1.0e4, 8.0e3, 5.0e2];
        let pole = [0.1, 0.2, 0.97];
        let mut compact = [0.0; 9];
        model.add_internal_terms(&[0, 1, 2], &gm, &pos, &vel, pole, &mut compact);
        // Disposition : [lune 2, planète, lune 1, corps inerte].
        let gm_s = [gm[2], gm[0], gm[1], 9.0e20];
        let order = [2usize, 0, 1];
        let mut pos_s = vec![0.0; 12];
        let mut vel_s = vec![0.0; 12];
        for (slot, &k) in order.iter().enumerate() {
            pos_s[3 * slot..3 * slot + 3].copy_from_slice(&pos[3 * k..3 * k + 3]);
            vel_s[3 * slot..3 * slot + 3].copy_from_slice(&vel[3 * k..3 * k + 3]);
        }
        let mut scattered = [0.0; 12];
        model.add_internal_terms(&[1, 2, 0], &gm_s, &pos_s, &vel_s, pole, &mut scattered);
        for (slot, &k) in order.iter().enumerate() {
            for c in 0..3 {
                assert_eq!(scattered[3 * slot + c], compact[3 * k + c], "slot {slot}");
            }
        }
        assert_eq!(&scattered[9..], &[0.0; 3]);
    }

    #[test]
    fn a_model_without_any_term_adds_nothing() {
        let mut model = jovian();
        model.j2_members = 0.0;
        model.j4_members = 0.0;
        model.figure_k_m2 = vec![0.0; 3];
        model.planet_1pn = false;
        let gm = [1.0e17, 1.0e12, 1.0e12];
        let pos = [0.0, 0.0, 0.0, 4.2e8, 0.0, 0.0, 0.0, 6.7e8, 0.0];
        let mut acc = [0.0; 9];
        model.add_internal_terms(&[0, 1, 2], &gm, &pos, &[0.0; 9], [0.0, 0.0, 1.0], &mut acc);
        assert_eq!(acc, [0.0; 9]);
    }
}
