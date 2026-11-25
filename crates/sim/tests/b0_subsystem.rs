//! Banc B0 (lot 0d), prototype des sous-systèmes : preuves du module `subsystem` (ADR-0029 § 1 à 3).
//! TOL-79 (énergie d'un sous-système isolé, barycentre d'un sous-système forcé) à échelle réduite, Kepler, parité
//! bit à bit avec `Ias15` quand tous les termes sont nuls, déterminisme du nombre de fils.

use std::sync::Arc;

use pandora_sim::integrator::{Integrator, step_natural};
use pandora_sim::subsystem::{
    PoleModel, SubsystemInit, SubsystemIntegrator, SubsystemSet, SystemModel, TideField,
};
use pandora_sim::testmass::ring::PolynomialRing;
use pandora_sim::{BodyState, ForceKernel, ForceModel, Ias15, Ias15Config, State, StepPolynomial};

const MU_JUPITER: f64 = 1.266865319003704e17;
const R_REF: f64 = 71_492_000.0;
const J2: f64 = 1.46965063e-2;
const J4: f64 = -5.866085e-4;
const DAY: f64 = 86_400.0;
/// Pôle fixe (taux nuls) : l'énergie du zonal est conservée exactement.
const FIXED_POLE: PoleModel = PoleModel {
    ra0_deg: 268.0,
    ra_rate_deg_per_century: 0.0,
    dec0_deg: 64.5,
    dec_rate_deg_per_century: 0.0,
    periodic: None,
};

/// Les quatre Galiléennes (GM de JUP365, constantes.md) sur des orbites circulaires coplanaires (équateur de la
/// planète, approximé par le plan de l'orbite d'essai), repère barycentrique.
fn galilean_init(model: Arc<SystemModel>, t0: f64) -> SubsystemInit {
    let mu_p = MU_JUPITER + 0.1973514535e9;
    let moons = [
        (5.959915466180539e12, 4.218e8),
        (3.202712099607295e12, 6.711e8),
        (9.887832752719638e12, 1.0704e9),
        (7.179283402579837e12, 1.8827e9),
    ];
    let (mut gm, mut rho, mut drho) = (vec![mu_p], vec![[0.0; 3]], vec![[0.0; 3]]);
    for (k, (mu, a)) in moons.iter().enumerate() {
        let phase = 0.7 * k as f64;
        let v = ((mu_p + mu) / a).sqrt();
        gm.push(*mu);
        let (sin, cos) = (
            pandora_sim::det_math::sin(phase),
            pandora_sim::det_math::cos(phase),
        );
        rho.push([a * cos, a * sin, 0.0]);
        drho.push([-v * sin, v * cos, 0.0]);
    }
    // Planète : recentrage pour que le barycentre soit à l'origine.
    let total: f64 = gm.iter().sum();
    for c in 0..3 {
        let (mut p, mut v) = (0.0, 0.0);
        for i in 1..gm.len() {
            p += gm[i] * rho[i][c];
            v += gm[i] * drho[i][c];
        }
        rho[0][c] = -p / gm[0];
        drho[0][c] = -v / gm[0];
    }
    assert!(total > 0.0);
    SubsystemInit {
        model,
        barycentre: 1,
        gm_m3_per_s2: gm,
        rho_m: rho,
        drho_m_per_s: drho,
        t0_tdb_s: t0,
        eps: 1e-9,
    }
}

fn jovian_model(planet_1pn: bool, j2: f64, j4: f64, figure: bool) -> Arc<SystemModel> {
    let k = |r_km: f64, j2s: f64, c22: f64| (r_km * 1e3) * (r_km * 1e3) * (j2s / 2.0 + 3.0 * c22);
    Arc::new(SystemModel {
        name: "Jupiter".into(),
        mu_planet_alone_m3_per_s2: MU_JUPITER,
        r_ref_m: R_REF,
        j2_members: j2,
        j4_members: j4,
        j2_test_masses: j2,
        j4_test_masses: j4,
        pole: FIXED_POLE,
        figure_k_m2: if figure {
            vec![
                0.0,
                k(1829.4, 1.8236e-3, 5.497e-4),
                k(1562.6, 4.389e-4, 1.324e-4),
                k(2631.2, 1.335e-4, 4.0e-5),
                k(2410.3, 3.66e-5, 1.0e-5),
            ]
        } else {
            vec![0.0; 5]
        },
        planet_1pn,
    })
}

/// Anneau d'une seule entrée : trois corps du global immobiles, GM donnés (Soleil 0, B 1, perturbateur 2).
fn static_global_ring(t0: f64, span_s: f64, positions: [[f64; 3]; 3]) -> PolynomialRing {
    let mut p = StepPolynomial::zeroed(9);
    p.t0_tdb_s = t0;
    p.dt_s = span_s;
    p.t1_tdb_s = t0 + span_s;
    for (j, x) in positions.iter().enumerate() {
        p.position_m[3 * j..3 * j + 3].copy_from_slice(x);
    }
    let mut ring = PolynomialRing::new(3);
    ring.push(&p, vec![[0.0; 3]; 3]).unwrap();
    ring
}

fn tide<'a>(ring: &'a PolynomialRing, gm: &'a [f64], origin: f64) -> TideField<'a> {
    TideField {
        ring,
        ring_origin_tdb_s: origin,
        global_gm_m3_per_s2: gm,
        barycentre: 1,
        primary_1pn: None,
    }
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Énergie du sous-système isolé avec potentiel zonal et de figure (TOL-79).
fn total_energy(it: &SubsystemIntegrator, model: &SystemModel) -> f64 {
    let (pos, vel) = it.current_state();
    let gm = it.gm();
    let pole = model.pole.at(it.time_tdb_s());
    let mut e = 0.0;
    for i in 0..gm.len() {
        e += 0.5 * gm[i] * dot(vel[i], vel[i]);
        for k in i + 1..gm.len() {
            let d = [
                pos[k][0] - pos[i][0],
                pos[k][1] - pos[i][1],
                pos[k][2] - pos[i][2],
            ];
            e -= gm[i] * gm[k] / dot(d, d).sqrt();
        }
    }
    for i in 1..gm.len() {
        let r = [
            pos[i][0] - pos[0][0],
            pos[i][1] - pos[0][1],
            pos[i][2] - pos[0][2],
        ];
        let rn = dot(r, r).sqrt();
        let z = dot(r, pole) / rn;
        let p2 = 0.5 * (3.0 * z * z - 1.0);
        let p4 = (35.0 * z * z * z * z - 30.0 * z * z + 3.0) / 8.0;
        let phi = MU_JUPITER
            * (model.j2_members * R_REF * R_REF * p2 / (rn * rn * rn)
                + model.j4_members * R_REF * R_REF * R_REF * R_REF * p4 / (rn * rn * rn * rn * rn));
        e += gm[i] * phi;
        let k = model.figure_k_m2[i];
        e -= gm[i] * MU_JUPITER * k / (rn * rn * rn);
    }
    e
}

#[test]
fn zero_terms_subsystem_is_bit_identical_to_a_plain_two_body_ias15() {
    let t0 = 8.2e8;
    let model = Arc::new(SystemModel {
        name: "nul".into(),
        mu_planet_alone_m3_per_s2: MU_JUPITER,
        r_ref_m: R_REF,
        j2_members: 0.0,
        j4_members: 0.0,
        j2_test_masses: 0.0,
        j4_test_masses: 0.0,
        pole: FIXED_POLE,
        figure_k_m2: vec![0.0; 2],
        planet_1pn: false,
    });
    let (mu_p, mu_m, a) = (MU_JUPITER, 5.96e12, 4.218e8);
    let v = ((mu_p + mu_m) / a).sqrt();
    let (v_p, v_m) = (-mu_m / (mu_p + mu_m) * v, mu_p / (mu_p + mu_m) * v);
    let (x_p, x_m) = (-mu_m / (mu_p + mu_m) * a, mu_p / (mu_p + mu_m) * a);
    let init = SubsystemInit {
        model,
        barycentre: 1,
        gm_m3_per_s2: vec![mu_p, mu_m],
        rho_m: vec![[x_p, 0.0, 0.0], [x_m, 0.0, 0.0]],
        drho_m_per_s: vec![[0.0, v_p, 0.0], [0.0, v_m, 0.0]],
        t0_tdb_s: t0,
        eps: 1e-9,
    };
    let mut sub = SubsystemIntegrator::new(&init, false).unwrap();
    // Aucun corps du global n'a de masse : marée exactement nulle ; l'anneau doit pourtant couvrir les nœuds.
    let ring = static_global_ring(
        t0,
        40.0 * DAY,
        [[0.0; 3], [7.8e11, 0.0, 0.0], [1.0e12, 0.0, 0.0]],
    );
    let gm_global = [0.0, mu_p + mu_m, 0.0];
    let field = tide(&ring, &gm_global, t0);

    let mut reference = Ias15::new(Ias15Config::default()).unwrap();
    let state = State {
        t_tdb_s: t0,
        bodies: (0..2)
            .map(|i| BodyState {
                position_m: init.rho_m[i],
                velocity_m_per_s: init.drho_m_per_s[i],
                gm_m3_per_s2: init.gm_m3_per_s2[i],
                radius_m: 0.0,
            })
            .collect(),
    };
    reference
        .reset(
            &state,
            ForceModel {
                kernel: ForceKernel::Pairwise,
                solar_1pn: false,
            },
        )
        .unwrap();
    for _ in 0..200 {
        sub.step(&field).unwrap();
        step_natural(&mut reference).unwrap();
        let st = reference.state();
        let (pos, vel) = sub.current_state();
        for i in 0..2 {
            for c in 0..3 {
                assert_eq!(pos[i][c].to_bits(), st.bodies[i].position_m[c].to_bits());
                assert_eq!(
                    vel[i][c].to_bits(),
                    st.bodies[i].velocity_m_per_s[c].to_bits()
                );
            }
        }
        assert_eq!(sub.time_tdb_s().to_bits(), reference.time_tdb_s().to_bits());
    }
}

#[test]
fn isolated_subsystem_with_zonal_and_figure_conserves_energy_tol_79_scaled() {
    let t0 = 8.2e8;
    let model = jovian_model(false, J2, J4, true);
    let mut sub = SubsystemIntegrator::new(&galilean_init(Arc::clone(&model), t0), false).unwrap();
    let span = 120.0 * DAY;
    // Sans forçage : aucun corps du global n'a de masse.
    let ring = static_global_ring(
        t0,
        span * 2.0,
        [[0.0; 3], [7.8e11, 0.0, 0.0], [1.0e12, 0.0, 0.0]],
    );
    let gm_global = [0.0, 1.0, 0.0];
    let field = tide(&ring, &gm_global, t0);
    let e0 = total_energy(&sub, &model);
    let mut worst = 0.0_f64;
    while sub.time_tdb_s() < t0 + span {
        sub.step(&field).unwrap();
        worst = worst.max(((total_energy(&sub, &model) - e0) / e0).abs());
    }
    // TOL-79 : 1e-11 sur 100 ans ; 120 jours (~68 orbites d'Io) à plus forte raison.
    assert!(worst < 1e-11, "|dE/E0| = {worst:e}");
    assert!(sub.accepted_step_count() > 1000);
}

#[test]
fn forced_subsystem_keeps_its_barycentre_at_the_origin() {
    let t0 = 8.2e8;
    let model = jovian_model(true, J2, J4, true);
    let init = galilean_init(Arc::clone(&model), t0);
    let mut sub = SubsystemIntegrator::new(&init, false).unwrap();
    let span = 60.0 * DAY;
    let ring = static_global_ring(
        t0,
        span * 2.0,
        [[0.0; 3], [7.78e11, 0.0, 0.0], [1.3e12, 2.0e11, 0.0]],
    );
    let gm_global = [1.327e20, 1.0, 3.79e16];
    let mut field = tide(&ring, &gm_global, t0);
    field.primary_1pn = Some(0);
    let (mu_sum, mut worst) = (init.gm_m3_per_s2.iter().sum::<f64>(), 0.0_f64);
    while sub.time_tdb_s() < t0 + span {
        sub.step(&field).unwrap();
        let (pos, _) = sub.current_state();
        let gm = sub.gm();
        let mut r = [0.0; 3];
        for i in 0..gm.len() {
            for c in 0..3 {
                r[c] += gm[i] * pos[i][c];
            }
        }
        worst = worst.max(dot(r, r).sqrt() / mu_sum);
    }
    // TOL-79 : 1 m sur 10 ans, forçage actif ; ici 60 jours, marée solaire et perturbateur actifs.
    assert!(worst < 1e-3, "|sum mu rho| / mu_S = {worst:e} m");
}

#[test]
fn circular_two_body_orbit_matches_the_analytic_solution_after_ten_periods() {
    let t0 = 8.2e8;
    let model = Arc::new(SystemModel {
        name: "kepler".into(),
        mu_planet_alone_m3_per_s2: MU_JUPITER,
        r_ref_m: R_REF,
        j2_members: 0.0,
        j4_members: 0.0,
        j2_test_masses: 0.0,
        j4_test_masses: 0.0,
        pole: FIXED_POLE,
        figure_k_m2: vec![0.0; 2],
        planet_1pn: false,
    });
    let (mu_p, mu_m, a) = (MU_JUPITER, 5.96e12, 4.218e8);
    let mu = mu_p + mu_m;
    let n = (mu / (a * a * a)).sqrt();
    let v = n * a;
    let init = SubsystemInit {
        model,
        barycentre: 1,
        gm_m3_per_s2: vec![mu_p, mu_m],
        rho_m: vec![[-mu_m / mu * a, 0.0, 0.0], [mu_p / mu * a, 0.0, 0.0]],
        drho_m_per_s: vec![[0.0, -mu_m / mu * v, 0.0], [0.0, mu_p / mu * v, 0.0]],
        t0_tdb_s: t0,
        eps: 1e-9,
    };
    let mut sub = SubsystemIntegrator::new(&init, false).unwrap();
    let period = std::f64::consts::TAU / n;
    let ring = static_global_ring(
        t0,
        30.0 * period,
        [[0.0; 3], [7.8e11, 0.0, 0.0], [1.0e12, 0.0, 0.0]],
    );
    let gm_global = [0.0, mu, 0.0];
    let field = tide(&ring, &gm_global, t0);
    let t_end = t0 + 10.0 * period;
    sub.advance_past(&field, t_end).unwrap();
    let (pos, _) = sub.state_at(t_end).unwrap();
    // Séparation relative, à la période entière près : le point de départ.
    let rel = [
        pos[1][0] - pos[0][0],
        pos[1][1] - pos[0][1],
        pos[1][2] - pos[0][2],
    ];
    let err = {
        let dx = rel[0] - a;
        (dx * dx + rel[1] * rel[1] + rel[2] * rel[2]).sqrt()
    };
    assert!(err < 1.0, "écart à la solution analytique : {err} m");
}

#[test]
fn a_step_beyond_the_global_ring_fails_instead_of_returning_a_wrong_state() {
    let t0 = 8.2e8;
    let model = jovian_model(false, J2, J4, false);
    let mut sub = SubsystemIntegrator::new(&galilean_init(model, t0), false).unwrap();
    let ring = static_global_ring(
        t0,
        0.5 * DAY,
        [[0.0; 3], [7.78e11, 0.0, 0.0], [1.3e12, 0.0, 0.0]],
    );
    let gm_global = [1.327e20, 1.0, 3.79e16];
    let field = tide(&ring, &gm_global, t0);
    let mut failed = false;
    for _ in 0..200 {
        if sub.step(&field).is_err() {
            failed = true;
            break;
        }
    }
    assert!(failed, "l'anneau ne couvre que 0,5 jour");
}

#[test]
fn advance_within_stops_before_the_limit_and_resumes_with_the_same_steps() {
    let t0 = 8.2e8;
    let model = jovian_model(true, J2, J4, true);
    let ring = static_global_ring(
        t0,
        20.0 * DAY,
        [[0.0; 3], [7.78e11, 0.0, 0.0], [1.3e12, 0.0, 0.0]],
    );
    let gm_global = [1.327e20, 1.0, 3.79e16];
    let field = tide(&ring, &gm_global, t0);
    // Avance en une fois, puis par tranches de 3 jours : mêmes pas, mêmes bits (ADR-0029 § 2).
    let mut once = SubsystemIntegrator::new(&galilean_init(Arc::clone(&model), t0), false).unwrap();
    let mut sliced = SubsystemIntegrator::new(&galilean_init(model, t0), false).unwrap();
    once.advance_within(&field, t0 + 15.0 * DAY).unwrap();
    let mut limit = t0;
    while limit < t0 + 15.0 * DAY {
        limit += 3.0 * DAY;
        sliced
            .advance_within(&field, limit.min(t0 + 15.0 * DAY))
            .unwrap();
    }
    sliced.advance_within(&field, t0 + 15.0 * DAY).unwrap();
    assert_eq!(once.accepted_step_count(), sliced.accepted_step_count());
    assert!(once.time_tdb_s() <= t0 + 15.0 * DAY);
    let (a, _) = once.current_state();
    let (b, _) = sliced.current_state();
    for i in 0..5 {
        for c in 0..3 {
            assert_eq!(a[i][c].to_bits(), b[i][c].to_bits());
        }
    }
}

#[test]
fn the_set_gives_the_same_hash_for_1_2_3_and_6_threads() {
    let t0 = 8.2e8;
    let ring = static_global_ring(
        t0,
        20.0 * DAY,
        [[0.0; 3], [7.78e11, 0.0, 0.0], [1.3e12, 0.0, 0.0]],
    );
    let gm_global = [1.327e20, 1.0, 3.79e16];
    let field = tide(&ring, &gm_global, t0);
    let hash_with = |threads: usize| {
        let systems = [(true, true), (false, true), (true, false)]
            .iter()
            .map(|&(pn, fig)| {
                let model = jovian_model(pn, J2, J4, fig);
                SubsystemIntegrator::new(&galilean_init(model, t0), false).unwrap()
            })
            .collect();
        let mut set = SubsystemSet::new(systems, threads).unwrap();
        set.advance_within(&field, t0 + 10.0 * DAY).unwrap();
        set.hash()
    };
    let reference = hash_with(1);
    for threads in [2, 3, 6] {
        assert_eq!(hash_with(threads), reference, "{threads} fils");
    }
}
