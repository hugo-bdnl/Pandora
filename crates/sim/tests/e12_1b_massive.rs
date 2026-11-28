//! Lot 1b d'E1.2 : le terme zonal dans l'intégration du bloc massif (`Ias15` + `ZonalField`).
//!
//! | Test | Critère |
//! |---|---|
//! | `nodal_precession_matches_the_secular_j2_formula` | cas analytique : `dΩ/dt = -(3/2) n J2 (R/a)² cos i`, orbite circulaire inclinée à 60°, 1 % |
//! | `zonal_term_conserves_gm_weighted_momentum` | `sum gm_k a_k = 0` à l'arrondi, dans la couronne du raccord comprise |
//! | `zonal_member_feels_the_folded_moons_delta_j` | un membre ressent `J2 + ΔJ2`, un corps ordinaire `J2` seul |
//! | `restore_brings_the_zonal_field_back` | snapshot / restore : suite bit-identique, champ rendu par le snapshot |
//! | `a_removed_oblate_body_leaves_the_field_and_indices_shift` | `after_removal` : décalage des indices, retrait du corps aplati |
//! | `without_a_field_the_path_is_the_old_one_bit_for_bit` | `None` : accélérations identiques à `forces::accelerations` |
//! | `reset_refuses_an_index_outside_the_state` | validation du champ à `reset` |

use std::collections::BTreeSet;
use std::sync::Arc;

use pandora_sim::det_math;
use pandora_sim::forces_zonal::{BLEND_RATIO, MAX_ZONAL_BODIES};
use pandora_sim::{
    BodyState, ForceKernel, ForceModel, Ias15, Ias15Config, IauPole, Integrator, State, ZonalBody,
    ZonalBodySpec, ZonalField,
};

const MU: f64 = 3.986004355070227e14;
const R_REF: f64 = 6_378_136.6;
const J2: f64 = 1.08262539e-3;

fn pole_z() -> IauPole {
    // Pôle fixe vers +z : delta0 = 90 degrés (alpha0 sans effet).
    IauPole::new([0.0; 3], [90.0, 0.0, 0.0], vec![], vec![], vec![]).unwrap()
}

fn spec(index: usize, members: Vec<usize>, delta_j2: f64) -> ZonalBodySpec {
    ZonalBodySpec {
        index,
        mu_alone_m3_per_s2: MU,
        folded_gm_m3_per_s2: 0.0,
        r_ref_m: R_REF,
        j2: J2,
        j4: 0.0,
        members,
        delta_j2,
        delta_j4: 0.0,
        pole: pole_z(),
    }
}

fn field(bodies: Vec<ZonalBodySpec>) -> Arc<ZonalField> {
    Arc::new(
        ZonalField::new(
            bodies
                .into_iter()
                .map(|s| ZonalBody::new(s).unwrap())
                .collect(),
        )
        .unwrap(),
    )
}

fn body(gm: f64, p: [f64; 3], v: [f64; 3]) -> BodyState {
    BodyState {
        position_m: p,
        velocity_m_per_s: v,
        gm_m3_per_s2: gm,
        radius_m: 0.0,
    }
}

fn model() -> ForceModel {
    ForceModel {
        kernel: ForceKernel::Pairwise,
        solar_1pn: false,
    }
}

/// Ascension du nœud ascendant de l'orbite relative `(r, v)` : `Omega = atan2(h_x, -h_y)`.
fn node(r: [f64; 3], v: [f64; 3]) -> f64 {
    let h = [
        r[1] * v[2] - r[2] * v[1],
        r[2] * v[0] - r[0] * v[2],
        r[0] * v[1] - r[1] * v[0],
    ];
    det_math::atan2(h[0], -h[1])
}

fn relative(state: &State) -> ([f64; 3], [f64; 3]) {
    let (p, s) = (&state.bodies[0], &state.bodies[1]);
    (
        [0, 1, 2].map(|c| s.position_m[c] - p.position_m[c]),
        [0, 1, 2].map(|c| s.velocity_m_per_s[c] - p.velocity_m_per_s[c]),
    )
}

/// Le facteur de raccord est inférieur au facteur 1,5 du corps hors anneau du test ci-dessous.
const _: () = assert!(BLEND_RATIO < 1.5);

#[test]
fn nodal_precession_matches_the_secular_j2_formula() {
    let a = 7.0e6_f64;
    let inc = 60.0_f64.to_radians();
    let n = (MU / (a * a * a)).sqrt();
    let period = 2.0 * std::f64::consts::PI / n;
    // Départ au nœud ascendant (x = a), vitesse circulaire inclinée.
    let v = (MU / a).sqrt();
    let sat = body(
        1.0e3,
        [a, 0.0, 0.0],
        [0.0, v * det_math::cos(inc), v * det_math::sin(inc)],
    );
    let initial = State {
        t_tdb_s: 0.0,
        bodies: vec![body(MU, [0.0; 3], [0.0; 3]), sat],
    };
    let mut ias = Ias15::new(Ias15Config::default()).unwrap();
    ias.set_zonal(Some(field(vec![spec(0, vec![1], 0.0)])))
        .unwrap();
    ias.reset(&initial, model()).unwrap();
    let orbits = 100.0;
    let end = orbits * period;
    ias.step_to(end).unwrap();
    let (r, vv) = relative(&ias.state());
    let drift = node(r, vv)
        - node(
            [a, 0.0, 0.0],
            [0.0, v * det_math::cos(inc), v * det_math::sin(inc)],
        );
    let predicted = -1.5 * n * J2 * (R_REF / a) * (R_REF / a) * det_math::cos(inc) * end;
    let err = (drift / predicted - 1.0).abs();
    eprintln!(
        "précession nodale : mesurée {drift:e} rad, formule {predicted:e} rad, écart relatif {err:e}"
    );
    assert!(err < 1.0e-2, "écart {err}");
    // Sans J2, aucune précession : l'orbite kepleriennne garde son plan (contrôle du banc).
    let mut plain = Ias15::new(Ias15Config::default()).unwrap();
    plain.reset(&initial, model()).unwrap();
    plain.step_to(end).unwrap();
    let (r, vv) = relative(&plain.state());
    let flat = node(r, vv)
        - node(
            [a, 0.0, 0.0],
            [0.0, v * det_math::cos(inc), v * det_math::sin(inc)],
        );
    assert!(flat.abs() < 1.0e-6, "dérive sans J2 : {flat}");
}

fn scatter() -> (Vec<f64>, Vec<f64>) {
    // Corps 0 aplati (GM Terre), puis cinq corps à 0,3 R_app, 0,99 R_app, 1,05 R_app, 1,2 R_app et au-delà (1,5 R_app).
    let r_app = pandora_sim::forces_zonal::application_radius_m(MU, J2, R_REF);
    let dirs = [
        [0.6, 0.0, 0.8],
        [0.0, 0.8, 0.6],
        [-0.48, 0.6, 0.64],
        [0.36, -0.48, 0.8],
        [-0.8, -0.36, 0.48],
    ];
    let factors = [0.3, 0.99, 1.05, 1.2, 1.5];
    let mut pos = vec![1.0e3, -2.0e3, 5.0e2];
    let mut gm = vec![MU];
    for (d, f) in dirs.iter().zip(factors) {
        pos.extend(d.iter().map(|c| c * f * r_app + 1.0e3));
        gm.push(1.0e12 * f);
    }
    (pos, gm)
}

#[test]
fn zonal_term_conserves_gm_weighted_momentum() {
    let (pos, gm) = scatter();
    let f = field(vec![spec(0, vec![1], 1.0e-6)]);
    let poles = f.poles_at(1.0e8);
    let mut acc = vec![0.0; pos.len()];
    f.add_to_massive(&poles, &gm, &pos, &mut acc);
    for c in 0..3 {
        let total: f64 = (0..gm.len()).map(|i| gm[i] * acc[3 * i + c]).sum();
        let scale: f64 = (0..gm.len()).map(|i| (gm[i] * acc[3 * i + c]).abs()).sum();
        assert!(scale > 0.0);
        assert!(
            total.abs() <= 1.0e-13 * scale,
            "composante {c} : {total:e} / {scale:e}"
        );
    }
    // Le corps au-delà de 1,25 R_app (facteur 1,5) ne reçoit rien.
    assert_eq!(&acc[15..18], &[0.0, 0.0, 0.0]);
}

#[test]
fn zonal_member_feels_the_folded_moons_delta_j() {
    let (pos, gm) = scatter();
    let poles = [[0.0; 3]; MAX_ZONAL_BODIES];
    let mut poles = poles;
    poles[0] = [0.0, 0.0, 1.0];
    let acc_of = |members: Vec<usize>, dj2: f64| {
        let f = field(vec![spec(0, members, dj2)]);
        let mut acc = vec![0.0; pos.len()];
        f.add_to_massive(&poles, &gm, &pos, &mut acc);
        acc
    };
    let plain = acc_of(vec![], 0.0);
    let with_dj = acc_of(vec![1], 5.0e-4);
    // Le corps 1 (membre) ressent J2 + ΔJ2 : accélération multipliée par (J2 + ΔJ2) / J2 (même position, même poids).
    let ratio = with_dj[3] / plain[3];
    assert!((ratio - (J2 + 5.0e-4) / J2).abs() < 1e-12, "{ratio}");
    // Le corps 2 (non membre) est inchangé, bit à bit.
    assert_eq!(&with_dj[6..9], &plain[6..9]);
}

#[test]
fn restore_brings_the_zonal_field_back() {
    let a = 7.0e6_f64;
    let v = (MU / a).sqrt();
    let initial = State {
        t_tdb_s: 0.0,
        bodies: vec![
            body(MU, [0.0; 3], [0.0; 3]),
            body(
                1.0e3,
                [a, 0.0, 0.0],
                [0.0, v * 0.5, v * 0.866_025_403_784_438_6],
            ),
        ],
    };
    let mut ias = Ias15::new(Ias15Config::default()).unwrap();
    ias.set_zonal(Some(field(vec![spec(0, vec![1], 0.0)])))
        .unwrap();
    ias.reset(&initial, model()).unwrap();
    ias.step_to(2.0e4).unwrap();
    let snap = ias.snapshot();
    ias.step_to(8.0e4).unwrap();
    let reference = ias.state();
    // Restauration dans une instance NEUVE et sans champ : le snapshot le rend.
    let mut other = Ias15::new(Ias15Config::default()).unwrap();
    other.restore(&snap);
    assert!(other.zonal().is_some());
    other.step_to(8.0e4).unwrap();
    let bits = |s: &State| {
        s.bodies
            .iter()
            .flat_map(|b| b.position_m.into_iter().chain(b.velocity_m_per_s))
            .map(f64::to_bits)
            .collect::<Vec<_>>()
    };
    assert_eq!(bits(&reference), bits(&other.state()));
    // Et la suite est bien celle AVEC J2 : sans champ, le résultat diffère.
    let mut flat = Ias15::new(Ias15Config::default()).unwrap();
    flat.reset(&initial, model()).unwrap();
    flat.step_to(8.0e4).unwrap();
    assert_ne!(bits(&reference), bits(&flat.state()));
}

#[test]
fn a_removed_oblate_body_leaves_the_field_and_indices_shift() {
    let f = ZonalField::new(vec![
        ZonalBody::new(spec(1, vec![3, 4], 0.0)).unwrap(),
        ZonalBody::new(spec(5, vec![6], 0.0)).unwrap(),
    ])
    .unwrap();
    let removed: BTreeSet<usize> = [0, 3, 5].into_iter().collect();
    let g = f.after_removal(&removed);
    assert_eq!(g.bodies().len(), 1);
    let b = &g.bodies()[0];
    // Le corps 1 devient 0 (un retrait avant lui), son membre 3 est retiré, le membre 4 devient 2 (retraits 0 et 3).
    assert_eq!((b.index(), b.members().to_vec()), (0, vec![2]));
    assert!(g.validate_for(3).is_ok());
    assert!(g.validate_for(2).is_err());
}

#[test]
fn without_a_field_the_path_is_the_old_one_bit_for_bit() {
    let a = 7.0e6_f64;
    let v = (MU / a).sqrt();
    let initial = State {
        t_tdb_s: 0.0,
        bodies: vec![
            body(MU, [0.0; 3], [0.0; 3]),
            body(1.0e3, [a, 0.0, 0.0], [0.0, v, 0.0]),
        ],
    };
    let run = |zonal: Option<Arc<ZonalField>>| {
        let mut ias = Ias15::new(Ias15Config::default()).unwrap();
        ias.set_zonal(zonal).unwrap();
        ias.reset(&initial, model()).unwrap();
        ias.step_to(3.0e4).unwrap();
        ias.state().bodies[1].position_m.map(f64::to_bits)
    };
    // Champ vide = pas de champ, bit à bit (aucun corps aplati : aucune accélération ajoutée).
    assert_eq!(run(None), run(Some(Arc::new(ZonalField::default()))));
}

#[test]
fn reset_refuses_an_index_outside_the_state() {
    let initial = State {
        t_tdb_s: 0.0,
        bodies: vec![
            body(MU, [0.0; 3], [0.0; 3]),
            body(1.0, [7.0e6, 0.0, 0.0], [0.0, 7.5e3, 0.0]),
        ],
    };
    let mut ias = Ias15::new(Ias15Config::default()).unwrap();
    ias.set_zonal(Some(field(vec![spec(4, vec![], 0.0)])))
        .unwrap();
    assert!(ias.reset(&initial, model()).is_err());
}

/// Décision de l'orchestrateur (lot 1b) : si le GM intégré d'un corps passe sous le GM replié, `mu_P` est coupé à 0 : aucune
/// accélération zonale, ni sur les autres corps ni en réaction sur le corps, et pas de changement de signe.
#[test]
fn a_gm_below_the_folded_gm_switches_the_term_off_without_a_sign_flip() {
    let mut s = spec(0, vec![], 0.0);
    s.folded_gm_m3_per_s2 = 1.0e14;
    let f = field(vec![s]);
    let body0 = &f.bodies()[0];
    assert_eq!(body0.mu_alone_m3_per_s2(5.0e13), 0.0);
    assert_eq!(body0.mu_alone_m3_per_s2(1.0e14), 0.0);
    assert_eq!(body0.mu_alone_m3_per_s2(3.0e14), 2.0e14);
    let r = 2.0 * R_REF;
    let pos = vec![0.0, 0.0, 0.0, 0.6 * r, 0.0, 0.8 * r];
    let mut acc = vec![0.0; 6];
    let gm = [5.0e13, 1.0e3];
    f.add_to_massive(&f.poles_at(0.0), &gm, &pos, &mut acc);
    assert_eq!(acc, vec![0.0; 6]);
    // Au-dessus du GM replié, le terme agit.
    let gm = [3.0e14, 1.0e3];
    f.add_to_massive(&f.poles_at(0.0), &gm, &pos, &mut acc);
    assert!(acc[3..].iter().any(|a| *a != 0.0));
}
