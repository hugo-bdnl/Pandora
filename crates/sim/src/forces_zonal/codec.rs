//! Codec binaire du champ zonal ([`ZonalField`], lot 1g d'E1.2, ADR-0027 point 3, ADR-0029 amendement 6 point E) : le J2 et le J4
//! COURANTS des corps aplatis d'une région sont écrits dans la partie, et non recomposés au chargement depuis `data/`.
//!
//! Disposition ("zonal-field", VERSION 1), règles de [`crate::codec`] :
//! 1. effectif de corps (`u64`, au plus [`MAX_ZONAL_BODIES`]) ;
//! 2. pour chaque corps : `index` (`u64`), GM de la planète seule à la construction, GM replié, `R_ref`, `J2`, `J4`, `Δ J2`,
//!    `Δ J4` (7 `f64`), effectif de membres puis leurs indices (`u64`), puis le pôle IAU : `alpha0` (3 `f64`), `delta0`
//!    (3 `f64`), effectif d'angles puis `phase`, `rate`, `accel` de chacun (3 `f64`), effectif de termes en sinus de `alpha0`
//!    puis `(indice d'angle, amplitude)`, même chose pour les termes en cosinus de `delta0`.
//!
//! Le rayon d'application `R_app` n'est pas écrit : il se déduit du GM de la planète seule, de `J2` et de `R_ref` par la
//! même fonction que la construction, donc au même bit. Le décodage passe par [`ZonalBody::new`] et [`IauPole::new`] : toute
//! valeur que la construction refuse (non finie, `R_ref <= 0`, `J2` nul, indice d'angle hors table) est refusée ici aussi.

use crate::codec::{ByteReader, StateCodec, put_f64, put_f64s, put_u64, put_usize};
use crate::iau_pole::{IauPole, PoleAngle};
use crate::state::SimError;

use super::{MAX_ZONAL_BODIES, MAX_ZONAL_MEMBERS, ZonalBody, ZonalBodySpec, ZonalField};

/// Plus grand nombre d'angles ou de termes d'un pôle : le fichier `pck00011` en porte au plus quelques dizaines.
const MAX_POLE_ENTRIES: usize = 256;

fn invalid(what: impl Into<String>) -> SimError {
    SimError::Invalid(what.into())
}

fn put_pole(out: &mut Vec<u8>, pole: &IauPole) {
    put_f64s(out, &pole.alpha0_deg);
    put_f64s(out, &pole.delta0_deg);
    put_usize(out, pole.angles.len());
    for a in &pole.angles {
        put_f64s(out, &[a.phase_deg, a.rate_deg_per_cy, a.accel_deg_per_cy2]);
    }
    for terms in [&pole.alpha_sin_terms_deg, &pole.delta_cos_terms_deg] {
        put_usize(out, terms.len());
        for (i, amplitude) in terms {
            put_usize(out, *i);
            put_f64(out, *amplitude);
        }
    }
}

fn get_count(r: &mut ByteReader<'_>, min_item_bytes: usize, what: &str) -> Result<usize, SimError> {
    let n = r.count(min_item_bytes, what)?;
    if n > MAX_POLE_ENTRIES {
        return Err(invalid(format!("{what} : {n}, au plus {MAX_POLE_ENTRIES}")));
    }
    Ok(n)
}

fn get_terms(r: &mut ByteReader<'_>, what: &str) -> Result<Vec<(usize, f64)>, SimError> {
    let n = get_count(r, 16, what)?;
    (0..n).map(|_| Ok((r.index(what)?, r.f64(what)?))).collect()
}

fn get_pole(r: &mut ByteReader<'_>) -> Result<IauPole, SimError> {
    let alpha0 = r.f64_array::<3>("pôle.alpha0")?;
    let delta0 = r.f64_array::<3>("pôle.delta0")?;
    let n = get_count(r, 24, "pôle.angles")?;
    let angles = (0..n)
        .map(|_| {
            let [phase_deg, rate_deg_per_cy, accel_deg_per_cy2] = r.f64_array::<3>("pôle.angle")?;
            Ok(PoleAngle {
                phase_deg,
                rate_deg_per_cy,
                accel_deg_per_cy2,
            })
        })
        .collect::<Result<Vec<_>, SimError>>()?;
    let alpha_terms = get_terms(r, "pôle.termes alpha")?;
    let delta_terms = get_terms(r, "pôle.termes delta")?;
    IauPole::new(alpha0, delta0, angles, alpha_terms, delta_terms)
}

impl StateCodec for ZonalField {
    const CODEC: &'static str = "zonal-field";
    const VERSION: u32 = 1;

    fn encode(&self, out: &mut Vec<u8>) {
        put_usize(out, self.bodies.len());
        for b in &self.bodies {
            put_usize(out, b.index);
            put_f64s(
                out,
                &[
                    b.construction_mu_alone_m3_per_s2,
                    b.folded_gm_m3_per_s2,
                    b.r_ref_m,
                    b.j2,
                    b.j4,
                    b.delta_j2,
                    b.delta_j4,
                ],
            );
            put_usize(out, b.members.len());
            for m in &b.members {
                put_u64(out, *m as u64);
            }
            put_pole(out, &b.pole);
        }
    }

    fn decode(r: &mut ByteReader<'_>) -> Result<Self, SimError> {
        // Un corps pèse au moins 8 (indice) + 56 (sept `f64`) + 8 (membres) + 48 (alpha0, delta0) + 24 (3 effectifs) octets.
        let n = r.count(144, "corps aplatis")?;
        if n > MAX_ZONAL_BODIES {
            return Err(invalid(format!(
                "{n} corps aplatis : au plus {MAX_ZONAL_BODIES}"
            )));
        }
        let bodies = (0..n)
            .map(|_| {
                let index = r.index("corps aplati.indice")?;
                let [
                    mu_alone_m3_per_s2,
                    folded_gm_m3_per_s2,
                    r_ref_m,
                    j2,
                    j4,
                    delta_j2,
                    delta_j4,
                ] = r.f64_array::<7>("corps aplati")?;
                let n_members = r.count(8, "corps aplati.membres")?;
                if n_members > MAX_ZONAL_MEMBERS {
                    return Err(invalid(format!(
                        "corps aplati : {n_members} membres, au plus {MAX_ZONAL_MEMBERS}"
                    )));
                }
                let members = (0..n_members)
                    .map(|_| r.index("corps aplati.membre"))
                    .collect::<Result<Vec<_>, _>>()?;
                let pole = get_pole(r)?;
                ZonalBody::new(ZonalBodySpec {
                    index,
                    mu_alone_m3_per_s2,
                    folded_gm_m3_per_s2,
                    r_ref_m,
                    j2,
                    j4,
                    members,
                    delta_j2,
                    delta_j4,
                    pole,
                })
            })
            .collect::<Result<Vec<_>, SimError>>()?;
        ZonalField::new(bodies)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pole(angles: usize) -> IauPole {
        IauPole::new(
            [40.589, -0.036, 0.0],
            [83.537, -0.004, 0.0],
            (0..angles)
                .map(|k| PoleAngle {
                    phase_deg: 10.0 + k as f64,
                    rate_deg_per_cy: 1.5e3,
                    accel_deg_per_cy2: -0.25,
                })
                .collect(),
            vec![(0, 0.0)].into_iter().take(angles.min(1)).collect(),
            vec![(angles.saturating_sub(1), 0.5e-3)]
                .into_iter()
                .take(angles.min(1))
                .collect(),
        )
        .expect("pôle")
    }

    fn body(index: usize, j2: f64) -> ZonalBody {
        ZonalBody::new(ZonalBodySpec {
            index,
            mu_alone_m3_per_s2: 3.793_120_749e16,
            folded_gm_m3_per_s2: 1.0e13,
            r_ref_m: 6.0268e7,
            j2,
            j4: -9.14e-4,
            members: vec![index + 1, index + 2],
            delta_j2: 3.0e-6,
            delta_j4: -1.0e-9,
            pole: pole(2),
        })
        .expect("corps")
    }

    fn field() -> ZonalField {
        ZonalField::new(vec![body(3, 0.016_29), body(7, 0.016_3)]).expect("champ")
    }

    #[test]
    fn a_field_round_trips_bit_for_bit_and_keeps_its_application_radius() {
        let f = field();
        let bytes = f.to_bytes();
        let back = ZonalField::from_bytes(&bytes).expect("lecture");
        assert_eq!(back, f);
        for (a, b) in back.bodies().iter().zip(f.bodies()) {
            assert_eq!(a.r_app_m().to_bits(), b.r_app_m().to_bits());
            assert_eq!(a.j2().to_bits(), b.j2().to_bits());
            assert_eq!(a.j4().to_bits(), b.j4().to_bits());
        }
        assert_eq!(back.to_bytes(), bytes, "enregistrer, charger, enregistrer");
        assert_eq!(ZonalField::default().to_bytes(), 0_u64.to_le_bytes());
    }

    #[test]
    fn a_current_j2_that_differs_from_the_source_is_kept() {
        // Le cas du format : un J2 « courant » (ici 1 % de plus que la source) survit tel quel.
        let edited = ZonalField::new(vec![body(3, 0.016_29 * 1.01)]).expect("champ");
        let back = ZonalField::from_bytes(&edited.to_bytes()).expect("lecture");
        assert_eq!(
            back.bodies()[0].j2().to_bits(),
            (0.016_29_f64 * 1.01).to_bits()
        );
    }

    #[test]
    fn truncated_and_trailing_bytes_are_refused() {
        let bytes = field().to_bytes();
        for cut in [0, 1, 8, 64, bytes.len() - 1] {
            assert!(
                ZonalField::from_bytes(&bytes[..cut]).is_err(),
                "coupé à {cut}"
            );
        }
        let mut longer = bytes;
        longer.push(0);
        assert!(ZonalField::from_bytes(&longer).is_err());
    }

    #[test]
    fn values_the_constructor_refuses_are_refused_at_decoding() {
        let bytes = field().to_bytes();
        // Le premier `f64` du premier corps suit l'effectif (8 octets) et l'indice (8 octets) : GM de la planète seule.
        let patch = |at: usize, value: f64| {
            let mut b = bytes.clone();
            b[at..at + 8].copy_from_slice(&value.to_le_bytes());
            b
        };
        for (what, at, value) in [
            ("gm non fini", 16, f64::NAN),
            ("gm négatif", 16, -1.0),
            ("R_ref nul", 32, 0.0),
            ("J2 nul", 40, 0.0),
            ("J4 infini", 48, f64::INFINITY),
        ] {
            assert!(ZonalField::from_bytes(&patch(at, value)).is_err(), "{what}");
        }
        // Plus de 8 corps, effectif aberrant.
        let mut many = Vec::new();
        put_u64(&mut many, 9);
        assert!(ZonalField::from_bytes(&many).is_err());
        let mut huge = Vec::new();
        put_u64(&mut huge, u64::MAX);
        assert!(ZonalField::from_bytes(&huge).is_err());
    }

    #[test]
    fn duplicate_indices_and_pole_angle_indices_out_of_range_are_refused() {
        let dup = ZonalField {
            bodies: vec![body(3, 0.016), body(3, 0.017)],
        };
        assert!(ZonalField::from_bytes(&dup.to_bytes()).is_err());
        let mut broken = pole(2);
        broken.alpha_sin_terms_deg = vec![(5, 1.0)];
        let mut b = body(3, 0.016);
        b.pole = broken;
        let f = ZonalField { bodies: vec![b] };
        assert!(ZonalField::from_bytes(&f.to_bytes()).is_err());
    }

    /// Revue du lot 1g (B1) : la liste des membres n'est bornée ni par le codec ni par la construction ; un fichier hostile
    /// (SHA-256 recalculé) en portant des millions, tous valides et en double, gèlerait la boucle de forces.
    #[test]
    fn a_huge_or_duplicated_member_list_is_refused() {
        let mut huge = body(3, 0.016);
        huge.members = vec![5; 100_000];
        let f = ZonalField { bodies: vec![huge] };
        assert!(
            ZonalField::from_bytes(&f.to_bytes()).is_err(),
            "100 000 doublons"
        );
        let mut many = body(3, 0.016);
        many.members = (10..10 + 4 * crate::forces_zonal::MAX_ZONAL_MEMBERS).collect();
        let f = ZonalField { bodies: vec![many] };
        assert!(
            ZonalField::from_bytes(&f.to_bytes()).is_err(),
            "trop de membres distincts"
        );
        let mut dup = body(3, 0.016);
        dup.members = vec![5, 6, 5];
        let f = ZonalField { bodies: vec![dup] };
        assert!(ZonalField::from_bytes(&f.to_bytes()).is_err(), "doublon");
        let spec = |members| ZonalBodySpec {
            index: 3,
            mu_alone_m3_per_s2: 1.0e16,
            folded_gm_m3_per_s2: 0.0,
            r_ref_m: 6.0e7,
            j2: 0.016,
            j4: 0.0,
            members,
            delta_j2: 0.0,
            delta_j4: 0.0,
            pole: pole(1),
        };
        assert!(ZonalBody::new(spec(vec![4, 4])).is_err());
        assert!(ZonalBody::new(spec(vec![4, 5])).is_ok());
    }
}
