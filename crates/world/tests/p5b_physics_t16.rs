//! Lot P5b, physique d'un événement massif (suite de `p5b_physics.rs`) : T16, `dt_max` des masses-tests (`TOL-53`).

// Scène d'E1.1 (`Fixture::load_e11`, 14 corps) : le critère est une référence figée à 14 corps (REBOUND, tables T16, `region_build` à 14 corps).
mod p5a_common;
mod p5b_physics_common;
mod support;

use p5b_physics_common::*;

// ------------------------------------------------------------------------------------------------------ T16 : dt_max

/// `TOL-53` : écart max des masses-tests à la règle contre la référence, + 20 ans, m.
const TOL_53_M: f64 = 40.0;

/// Les 21 événements de la table (b) du § 10.1 (scène réelle à `t_e` = T0 + 137,3 j) : événement, `dt_max` attendu en
/// jours (puissance de deux, valeur exacte). Indices : 0 Soleil, 1 Mercure, 3 Terre, 4 Lune, 6 Jupiter.
fn dt_max_cases() -> [(&'static str, Option<Event>, f64); 21] {
    [
        ("témoin", None, 32.0),
        ("retrait de Mercure", Some(Event::Remove(1)), 32.0),
        ("retrait de Jupiter", Some(Event::Remove(6)), 32.0),
        ("retrait du Soleil", Some(Event::Remove(0)), 32.0),
        ("retrait de la Terre", Some(Event::Remove(3)), 32.0),
        ("retrait de la Lune", Some(Event::Remove(4)), 32.0),
        ("Jupiter x 10", Some(Event::Gm(6, 10.0)), 32.0),
        ("Soleil x 0,75", Some(Event::Gm(0, 0.75)), 32.0),
        ("Soleil x 1,25", Some(Event::Gm(0, 1.25)), 16.0),
        ("Soleil x 1,5", Some(Event::Gm(0, 1.5)), 8.0),
        ("Soleil x 1,75", Some(Event::Gm(0, 1.75)), 8.0),
        ("Soleil x 2", Some(Event::Gm(0, 2.0)), 4.0),
        ("Soleil x 10", Some(Event::Gm(0, 10.0)), 0.25),
        ("Mercure x 100", Some(Event::Gm(1, 100.0)), 16.0),
        ("Mercure x 1000", Some(Event::Gm(1, 1000.0)), 8.0),
        ("Lune x 10", Some(Event::Gm(4, 10.0)), 16.0),
        ("Lune x 30", Some(Event::Gm(4, 30.0)), 16.0),
        ("Lune x 81", Some(Event::Gm(4, 81.0)), 4.0),
        ("Lune x 300", Some(Event::Gm(4, 300.0)), 1.0),
        ("Lune x 1000", Some(Event::Gm(4, 1000.0)), 0.125),
        ("Terre x 2", Some(Event::Gm(3, 2.0)), 8.0),
    ]
}

fn apply_to_state(s: &State, ev: Option<Event>) -> (State, Option<usize>) {
    let mut s = s.clone();
    match ev {
        None => (s, Some(0)),
        Some(Event::Remove(k)) => {
            s.bodies.remove(k);
            (s, if k == 0 { None } else { Some(0) })
        }
        Some(Event::Gm(k, f)) => {
            s.bodies[k].gm_m3_per_s2 *= f;
            (s, Some(0))
        }
    }
}

/// Simulation neuve à `te_s` depuis `s` (massifs) et les masses-tests de `template`, `dt_max` imposé.
fn fresh_from(
    template: &RegionBuild,
    te_s: f64,
    s: &State,
    tms: &[StateVector],
    primary: Option<usize>,
    dt_max_s: f64,
) -> NBodyRegion<Ias15> {
    let mut bodies = Vec::new();
    for (i, b) in s.bodies.iter().enumerate() {
        bodies.push(RegionBody {
            id: ObjectId(i as u64),
            role: DynamicsRole::Massive,
            state: StateVector {
                position_m: b.position_m,
                velocity_m_per_s: b.velocity_m_per_s,
            },
            gm_m3_per_s2: b.gm_m3_per_s2,
            radius_m: b.radius_m,
        });
    }
    for (j, st) in tms.iter().enumerate() {
        bodies.push(RegionBody {
            id: ObjectId(1000 + j as u64),
            role: DynamicsRole::TestMass,
            state: *st,
            gm_m3_per_s2: 0.0,
            radius_m: 0.0,
        });
    }
    let build = RegionBuild {
        non_gravity: Vec::new(),
        flat_planets: Default::default(),
        zonal: None,
        systems: None,
        t0_tdb_s: te_s,
        grid_epoch_tdb_s: te_s,
        primary: primary.map(|_| ObjectId(0)),
        solar_1pn: primary.is_some(),
        bodies,
        ..template.clone()
    };
    let mut params = default_step_params(te_s, pandora_sim::constants::DEFAULT_EPS);
    params.dt_max_test_mass_s = dt_max_s;
    NBodyRegion::new(
        &build,
        Ias15::new(Ias15Config::default()).unwrap(),
        ForceModel {
            kernel: ForceKernel::Pairwise,
            solar_1pn: primary.is_some(),
        },
        params,
        1,
    )
    .unwrap()
}

/// État massif coupé (exact) et masses-tests de `synthetic` à `te_s`.
fn cut_at(synthetic: &RegionBuild, te_s: f64) -> (State, Vec<StateVector>) {
    let mut probe = region_with(synthetic, true);
    probe.advance_to(te_s).unwrap();
    probe.hard_sync(te_s, false).unwrap();
    let tms = (14..synthetic.bodies.len())
        .map(|l| probe.state(l, te_s).unwrap())
        .collect();
    (probe.massive().state(), tms)
}

#[test]
fn t16_b_the_real_scene_table_is_exact_and_the_event_path_agrees() {
    let fx = Fixture::load_e11();
    let build = region_build(&fx, t0());
    let synthetic = synthetic_build(&build);
    let cut = cut_massive(&build);
    for (name, ev, expected_days) in dt_max_cases() {
        let (s, primary) = apply_to_state(&cut, ev);
        let dt = test_mass_dt_max_s(&s.bodies, primary);
        eprintln!("T16 (b) {name} : dt_max = {} j", dt / DAY_S);
        assert_eq!(dt, expected_days * DAY_S, "{name}");
        // Le chemin d'événement applique la même règle.
        if let Some(ev) = ev {
            let mut r = region_with(&synthetic, true);
            r.advance_to(t_e()).unwrap();
            r.apply_massive(t_e(), &[edit_of(ev, &build)]).unwrap();
            assert_eq!(r.dt_max_s(), dt, "{name} : dt_max de l'événement");
        }
    }
}

/// Un scénario du balayage en phase (§ 10.1 (c)) : `t_e` = T0 + 137,3 j + `k` `step_days`, `k` = 0 à 7.
struct Sweep {
    name: &'static str,
    event: Option<Event>,
    step_days: f64,
    /// `dt_max` de la référence, en jours : `<= min(1, dt_règle / 4)`.
    reference_days: f64,
    /// Pire écart mesuré le 2026-11-10 (§ 6.3), m : seulement affiché.
    measured_m: f64,
    /// Phases avec un contact massif Terre–Lune sur 20 ans (règle du 2026-11-11, § 5.5 et § 10.1 (c)) : `(k, Δ)`, `Δ` =
    /// `t_c − t_e` du document, s. Elles ne sont pas comparées à `TOL-53` : le contact (3, 4) est vérifié à 1 s près.
    contact_phases: &'static [(usize, f64)],
}

/// Contact massif–massif (les deux indices locaux sont des corps massifs, `< massive`) parmi les survenues.
fn massive_contacts(occ: &[Occurrence], massive: usize) -> Vec<pandora_sim::Contact> {
    occ.iter()
        .filter_map(|o| match o {
            Occurrence::Contact(c) if c.a < massive && c.b < massive => Some(*c),
            _ => None,
        })
        .collect()
}

/// Phase avec contact : la première survenue est `Contact { a: 3, b: 4 }` à `t_e + delta_s` à 1 s près (§ 10.1 (c)),
/// sans comparaison des masses-tests. Le 1 s est un contrôle de non-régression, pas une tolérance physique.
fn check_contact_phase(
    sc: &Sweep,
    k: usize,
    te_s: f64,
    delta_s: f64,
    rule: &mut NBodyRegion<Ias15>,
) {
    let end = te_s + 20.0 * JULIAN_YEAR_S;
    let occ = rule.occurrences_until(end).unwrap();
    let Some(Occurrence::Contact(c)) = occ.first() else {
        panic!(
            "{} k={k} : un contact (3, 4) est attendu, survenues : {occ:?}",
            sc.name
        );
    };
    let gap_s = (c.t_tdb_s - te_s) - delta_s;
    eprintln!(
        "T16 (c) {} k={k} : contact ({}, {}) à t_e + {:.2} s (document : {delta_s} s), écart {gap_s:.3e} s",
        sc.name,
        c.a,
        c.b,
        c.t_tdb_s - te_s
    );
    assert_eq!((c.a, c.b), (3, 4), "{} k={k}", sc.name);
    assert!(
        gap_s.abs() <= 1.0,
        "{} k={k} : |t_c - t_e - Δ| = {gap_s} s > 1 s",
        sc.name
    );
}

/// Pire écart des 40 masses-tests, règle contre référence, à + 20 ans, sur les phases `phases` (comparées à `TOL-53`),
/// m. Une phase comparée n'a aucun contact massif sur 20 ans (`occurrences_until`, sinon le test échoue) ; les phases
/// de `sc.contact_phases` sont vérifiées séparément (contact (3, 4) à 1 s près, aucune comparaison).
fn sweep_worst_m(sc: &Sweep, phases: &[usize]) -> f64 {
    let fx = Fixture::load_e11();
    let build = region_build(&fx, t0());
    let synthetic = synthetic_build(&build);
    let mut worst = 0.0_f64;
    let te_of = |k: usize| t0() + (T_E_DAYS + k as f64 * sc.step_days) * DAY_S;
    for &(k, delta_s) in sc.contact_phases {
        let te_s = te_of(k);
        let (cut, tms) = cut_at(&synthetic, te_s);
        let (s, primary) = apply_to_state(&cut, sc.event);
        let dt = test_mass_dt_max_s(&s.bodies, primary);
        let mut rule = fresh_from(&synthetic, te_s, &s, &tms, primary, dt);
        check_contact_phase(sc, k, te_s, delta_s, &mut rule);
    }
    for &k in phases {
        let te_s = te_of(k);
        let (cut, tms) = cut_at(&synthetic, te_s);
        let (s, primary) = apply_to_state(&cut, sc.event);
        let dt = test_mass_dt_max_s(&s.bodies, primary);
        let reference = sc.reference_days * DAY_S;
        assert!(
            reference <= DAY_S.min(dt / 4.0),
            "{} k={k} : référence",
            sc.name
        );
        let end = te_s + 20.0 * JULIAN_YEAR_S;
        let mut rule = fresh_from(&synthetic, te_s, &s, &tms, primary, dt);
        let mut refer = fresh_from(&synthetic, te_s, &s, &tms, primary, reference);
        // Domaine de TOL-53 : aucun contact massif sur [t_e, t_e + 20 ans] (le critère de choix des phases est le
        // contact, jamais l'écart mesuré).
        let contacts = massive_contacts(&rule.occurrences_until(end).unwrap(), s.bodies.len());
        assert!(
            contacts.is_empty(),
            "{} k={k} : phase à comparer avec un contact massif : {contacts:?}",
            sc.name
        );
        rule.advance_to(end).unwrap();
        refer.advance_to(end).unwrap();
        let first_tm = s.bodies.len();
        let gap = (first_tm..first_tm + tms.len())
            .map(|l| {
                norm(sub(
                    rule.state(l, end).unwrap().position_m,
                    refer.state(l, end).unwrap().position_m,
                ))
            })
            .fold(0.0, f64::max);
        eprintln!(
            "T16 (c) {} k={k} : dt_max = {} j, écart {gap:.3e} m",
            sc.name,
            dt / DAY_S
        );
        assert!(
            gap <= TOL_53_M,
            "{} k={k} : TOL-53 : {gap} m > {TOL_53_M} m",
            sc.name
        );
        worst = worst.max(gap);
    }
    eprintln!(
        "T16 (c) {} : pire écart {worst:.3e} m (mesure du § 6.3 : {:.3e} m ; TOL-53 : {TOL_53_M} m)",
        sc.name, sc.measured_m
    );
    worst
}

const ALL_PHASES: [usize; 8] = [0, 1, 2, 3, 4, 5, 6, 7];

const SWEEP_SUN_1_5: Sweep = Sweep {
    name: "Soleil x 1,5",
    event: Some(Event::Gm(0, 1.5)),
    step_days: 11.0,
    reference_days: 1.0,
    measured_m: 0.42,
    contact_phases: &[],
};
const SWEEP_SUN_1_75: Sweep = Sweep {
    name: "Soleil x 1,75",
    event: Some(Event::Gm(0, 1.75)),
    step_days: 11.0,
    reference_days: 1.0,
    measured_m: 0.41,
    contact_phases: &[(6, 7_433_474.63)],
};
const SWEEP_SUN_2: Sweep = Sweep {
    name: "Soleil x 2",
    event: Some(Event::Gm(0, 2.0)),
    step_days: 11.0,
    reference_days: 1.0,
    measured_m: 0.35,
    contact_phases: &[(0, 6_386_351.70), (7, 6_218_456.42)],
};
const SWEEP_WITNESS: Sweep = Sweep {
    name: "témoin",
    event: None,
    step_days: 3.415,
    reference_days: 1.0,
    measured_m: 0.55,
    contact_phases: &[],
};
const SWEEP_MOON_81: Sweep = Sweep {
    name: "Lune x 81",
    event: Some(Event::Gm(4, 81.0)),
    step_days: 3.415,
    reference_days: 1.0,
    measured_m: 0.96,
    contact_phases: &[],
};
const SWEEP_MOON_300: Sweep = Sweep {
    name: "Lune x 300",
    event: Some(Event::Gm(4, 300.0)),
    step_days: 3.415,
    reference_days: 0.125,
    measured_m: 1.5,
    contact_phases: &[],
};

#[test]
fn t16_c_sweep_sun_1_5() {
    sweep_worst_m(&SWEEP_SUN_1_5, &ALL_PHASES);
}
/// Soleil × 1,75 : la phase `k` = 6 a un contact Terre–Lune ; elle est remplacée par `k` = 7 et 8 (8 phases comparées).
#[test]
fn t16_c_sweep_sun_1_75() {
    sweep_worst_m(&SWEEP_SUN_1_75, &[0, 1, 2, 3, 4, 5, 7, 8]);
}
/// Soleil × 2 : les phases `k` = 0 et 7 ont un contact Terre–Lune ; elles sont remplacées par `k` = 8 et 9.
#[test]
fn t16_c_sweep_sun_2() {
    sweep_worst_m(&SWEEP_SUN_2, &[1, 2, 3, 4, 5, 6, 8, 9]);
}
#[test]
fn t16_c_sweep_witness() {
    sweep_worst_m(&SWEEP_WITNESS, &ALL_PHASES);
}
#[test]
fn t16_c_sweep_moon_81() {
    sweep_worst_m(&SWEEP_MOON_81, &ALL_PHASES);
}
/// Sous-ensemble actif : `k` = 0 (règle 1 j) et `k` = 2 (règle 1/2 j), les deux valeurs de la règle sur ce balayage.
#[test]
fn t16_c_sweep_moon_300_representative_phases() {
    sweep_worst_m(&SWEEP_MOON_300, &[0, 2]);
}

#[test]
#[ignore = "8 phases, référence à 1/8 j, 20 ans : ~110 s ; les phases 0 et 2 sont dans la suite ordinaire"]
fn t16_c_sweep_moon_300_all_phases() {
    sweep_worst_m(&SWEEP_MOON_300, &ALL_PHASES);
}
