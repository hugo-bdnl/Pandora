//! Lot P5b, niveau région (`NBodyRegion`) : le chemin unique d'un changement de corps massif
//! (evenements-corps-massifs.md § 2, § 6, § 7, § 8 et § 10).
//!
//! | Test | Spec |
//! |---|---|
//! | `t1_a_removal_is_a_fresh_simulation_from_the_state_at_te` | T1 (Jupiter, Terre, Lune, Soleil ; 1 et 4 fragments), E3 |
//! | `t3_states_of_the_remaining_bodies_are_copied_bit_for_bit_at_te` | T3, § 1 règle 2 |
//! | `t10_massive_bits_do_not_depend_on_the_test_masses` | T10, EF-03 |
//! | `t11_the_advance_cadence_changes_nothing_even_with_a_remainder_in_dt_2dt` | T11, écart E1 |
//! | `t12_every_field_of_the_snapshot_is_restored` | T12 / ADR-0021 Préalables : un test par champ |
//! | `e4_the_region_hash_covers_the_radii_and_the_gabarit_follows_each_event` | écart E4, `massive_template` rafraîchi |
//! | (module `region::nbody::tests`) `the_snapshot_fallback_is_reachable_and_replays_the_same_bits` | repli de `NBodyRegion::snapshot` |
//! | `refusals_leave_the_region_untouched` | étape 0, T14 (niveau région) |
//! | `without_a_primary_the_1pn_term_is_really_cut` | T13 (mutation 1PN) |

// Scène d'E1.1 (`Fixture::load_e11`, 14 corps) : le critère est une référence figée à 14 corps (REBOUND, tables T16, `region_build` à 14 corps).
mod p5a_common;
mod support;

use p5a_common::{Fixture, region_build, t0};
use pandora_model::{DynamicsRole, StateVector};
use pandora_sim::constants::{DAY_S, JULIAN_YEAR_S};
use pandora_sim::{
    ForceKernel, ForceModel, Ias15, Ias15Config, Integrator, State, test_mass_dt_max_s,
};
use pandora_world::region::nbody::{NBodyRegion, NBodySnapshot, default_step_params};
use pandora_world::region::{MassiveEdit, RegionPropagator};
use pandora_world::world::{RegionBody, RegionBuild};
use sha2::{Digest, Sha256};

const T_E_DAYS: f64 = 137.3;

fn t_e() -> f64 {
    t0() + T_E_DAYS * DAY_S
}

fn region_with(build: &RegionBuild, shards: usize, solar_1pn: bool) -> NBodyRegion<Ias15> {
    NBodyRegion::new(
        build,
        Ias15::new(Ias15Config::default()).unwrap(),
        ForceModel {
            kernel: ForceKernel::Pairwise,
            solar_1pn,
        },
        default_step_params(build.grid_epoch_tdb_s, pandora_sim::constants::DEFAULT_EPS),
        shards,
    )
    .expect("région")
}

fn digest(r: &NBodyRegion<Ias15>) -> [u8; 32] {
    let mut h = Sha256::new();
    r.hash_into(&mut h);
    h.finalize().into()
}

fn bits(s: &StateVector) -> Vec<u64> {
    s.position_m
        .iter()
        .chain(&s.velocity_m_per_s)
        .map(|v| v.to_bits())
        .collect()
}

fn all_bits(r: &NBodyRegion<Ias15>, locals: usize, at: f64) -> Vec<Vec<u64>> {
    (0..locals)
        .map(|l| bits(&r.state(l, at).unwrap()))
        .collect()
}

/// État exact à `t_e` (massif coupé, masses-tests coupées) lu sur une région à part qui ne fait que `hard_sync`.
fn cut_state(build: &RegionBuild, at: f64) -> (State, Vec<StateVector>) {
    let mut r = region_with(build, 1, true);
    r.advance_to(at).unwrap();
    r.hard_sync(at, false).unwrap();
    let n = build.bodies.len();
    let massive = r.massive().state();
    let mut tms = Vec::new();
    for local in 0..n {
        if build.bodies[local].role == DynamicsRole::TestMass {
            tms.push(r.state(local, at).unwrap());
        }
    }
    (massive, tms)
}

/// `RegionBuild` d'une simulation lancée à `t_e` depuis l'état coupé, sans le corps `removed` (indice local).
fn fresh_build(build: &RegionBuild, removed: usize) -> RegionBuild {
    let (massive, tms) = cut_state(build, t_e());
    let mut bodies = Vec::new();
    let (mut mi, mut ti) = (0, 0);
    for (local, b) in build.bodies.iter().enumerate() {
        match b.role {
            DynamicsRole::Massive => {
                let m = &massive.bodies[mi];
                mi += 1;
                if local == removed {
                    continue;
                }
                bodies.push(RegionBody {
                    state: StateVector {
                        position_m: m.position_m,
                        velocity_m_per_s: m.velocity_m_per_s,
                    },
                    gm_m3_per_s2: m.gm_m3_per_s2,
                    radius_m: m.radius_m,
                    ..b.clone()
                });
            }
            _ => {
                bodies.push(RegionBody {
                    state: tms[ti],
                    ..b.clone()
                });
                ti += 1;
            }
        }
    }
    let primary_removed = build.primary == Some(build.bodies[removed].id);
    RegionBuild {
        non_gravity: Vec::new(),
        flat_planets: Default::default(),
        zonal: None,
        systems: None,
        t0_tdb_s: t_e(),
        grid_epoch_tdb_s: t_e(),
        primary: if primary_removed { None } else { build.primary },
        solar_1pn: build.solar_1pn && !primary_removed,
        bodies,
        ..build.clone()
    }
}

fn fresh_region(build: &RegionBuild, shards: usize) -> NBodyRegion<Ias15> {
    let mut params =
        default_step_params(build.grid_epoch_tdb_s, pandora_sim::constants::DEFAULT_EPS);
    let massive: Vec<_> = build
        .bodies
        .iter()
        .filter(|b| b.role == DynamicsRole::Massive)
        .map(|b| pandora_sim::BodyState {
            position_m: b.state.position_m,
            velocity_m_per_s: b.state.velocity_m_per_s,
            gm_m3_per_s2: b.gm_m3_per_s2,
            radius_m: b.radius_m,
        })
        .collect();
    params.dt_max_test_mass_s = test_mass_dt_max_s(&massive, build.primary.map(|_| 0));
    NBodyRegion::new(
        build,
        Ias15::new(Ias15Config::default()).unwrap(),
        ForceModel {
            kernel: ForceKernel::Pairwise,
            solar_1pn: build.solar_1pn,
        },
        params,
        shards,
    )
    .expect("région neuve")
}

#[test]
fn t1_a_removal_is_a_fresh_simulation_from_the_state_at_te() {
    let fx = Fixture::load_e11();
    let build = region_build(&fx, t0());
    for (removed, name) in [(6, "Jupiter"), (3, "Terre"), (4, "Lune"), (0, "Soleil")] {
        assert_eq!(build.bodies[removed].id.0, removed as u64, "{name}");
        let fresh = fresh_build(&build, removed);
        for shards in [1, 4] {
            let mut event = region_with(&build, shards, true);
            event.advance_to(t_e()).unwrap();
            let applied = event
                .apply_massive(t_e(), &[MassiveEdit::Remove { local: removed }])
                .unwrap();
            assert_eq!(applied.removed_locals, vec![removed], "{name}");
            assert_eq!(applied.primary_removed, removed == 0, "{name}");
            let mut reference = fresh_region(&fresh, shards);
            // T1 suppose la règle `dt_max` à 32 j après un retrait (§ 10.1 (b), table U) : on l'affirme, pour que la
            // région neuve et la région de l'événement partagent bien la même valeur et pas seulement la même fonction.
            assert_eq!(
                event.dt_max_s(),
                32.0 * DAY_S,
                "{name} : dt_max de l'événement"
            );
            assert_eq!(
                reference.dt_max_s(),
                32.0 * DAY_S,
                "{name} : dt_max de la référence"
            );
            let locals = fresh.bodies.len();
            assert_eq!(
                digest(&event),
                digest(&reference),
                "{name} à t_e, {shards} fragments"
            );
            for end in [t_e() + 40.0 * DAY_S, t_e() + JULIAN_YEAR_S] {
                event.advance_to(end).unwrap();
                reference.advance_to(end).unwrap();
                assert_eq!(
                    all_bits(&event, locals, end),
                    all_bits(&reference, locals, end),
                    "{name}, {shards} fragments, +{} j",
                    (end - t_e()) / DAY_S
                );
                assert_eq!(digest(&event), digest(&reference), "{name} hachage");
            }
        }
    }
}

#[test]
fn t3_states_of_the_remaining_bodies_are_copied_bit_for_bit_at_te() {
    let fx = Fixture::load_e11();
    let build = region_build(&fx, t0());
    let (cut, tms) = cut_state(&build, t_e());
    let mut event = region_with(&build, 2, true);
    event.advance_to(t_e()).unwrap();
    event
        .apply_massive(t_e(), &[MassiveEdit::Remove { local: 6 }])
        .unwrap();
    // Corps massifs restants : mêmes bits que l'état coupé.
    let after = event.massive().state();
    let mut kept = cut.bodies.clone();
    kept.remove(6);
    assert_eq!(after.t_tdb_s.to_bits(), t_e().to_bits());
    assert_eq!(after.bodies.len(), kept.len());
    for (a, b) in after.bodies.iter().zip(&kept) {
        assert_eq!(
            (
                a.position_m.map(f64::to_bits),
                a.velocity_m_per_s.map(f64::to_bits)
            ),
            (
                b.position_m.map(f64::to_bits),
                b.velocity_m_per_s.map(f64::to_bits)
            )
        );
    }
    // Masses-tests : état à t_e inchangé bit à bit.
    for (j, expected) in tms.iter().enumerate() {
        let local = 13 + j; // les masses-tests suivent les 13 corps massifs restants
        assert_eq!(
            bits(&event.state(local, t_e()).unwrap()),
            bits(expected),
            "masse-test {j}"
        );
    }
}

#[test]
fn t10_massive_bits_do_not_depend_on_the_test_masses() {
    let fx = Fixture::load_e11();
    let with = region_build(&fx, t0());
    let without = RegionBuild {
        non_gravity: Vec::new(),
        flat_planets: Default::default(),
        zonal: None,
        systems: None,
        bodies: with
            .bodies
            .iter()
            .filter(|b| b.role == DynamicsRole::Massive)
            .cloned()
            .collect(),
        ..with.clone()
    };
    let edits_1 = [MassiveEdit::Remove { local: 6 }];
    let edits_2 = [MassiveEdit::SetGm {
        local: 3,
        gm_m3_per_s2: 2.0 * with.bodies[3].gm_m3_per_s2,
    }];
    let (mut a, mut b) = (region_with(&with, 2, true), region_with(&without, 1, true));
    for (r, days) in [(120.0, edits_1.as_slice()), (400.0, edits_2.as_slice())] {
        let end = t0() + r * DAY_S;
        a.advance_to(end).unwrap();
        b.advance_to(end).unwrap();
        a.apply_massive(end, days).unwrap();
        b.apply_massive(end, days).unwrap();
    }
    let end = t0() + 900.0 * DAY_S;
    a.advance_to(end).unwrap();
    b.advance_to(end).unwrap();
    // 13 corps massifs restants ; mêmes bits avec et sans masses-tests.
    assert_eq!(all_bits(&a, 13, end), all_bits(&b, 13, end));
}

#[test]
fn t11_the_advance_cadence_changes_nothing_even_with_a_remainder_in_dt_2dt() {
    let fx = Fixture::load_e11();
    let build = region_build(&fx, t0());
    // Pas massifs naturels : cherche des t_e dont le reste au pas naturel précédent est dans (dt, 2 dt), dans la région
    // sans événement ; on les trouve en parcourant les pas.
    assert_eq!(
        build.grid_epoch_tdb_s, build.t0_tdb_s,
        "T0 est un nœud de la grille"
    );
    let mut probe = Ias15::new(Ias15Config::default()).unwrap();
    let massive: Vec<_> = build
        .bodies
        .iter()
        .filter(|b| b.role == DynamicsRole::Massive)
        .map(|b| pandora_sim::BodyState {
            position_m: b.state.position_m,
            velocity_m_per_s: b.state.velocity_m_per_s,
            gm_m3_per_s2: b.gm_m3_per_s2,
            radius_m: b.radius_m,
        })
        .collect();
    probe
        .reset(
            &State {
                t_tdb_s: t0(),
                bodies: massive,
            },
            ForceModel {
                kernel: ForceKernel::Pairwise,
                solar_1pn: true,
            },
        )
        .unwrap();
    let mut edges = vec![t0()];
    while probe.time_tdb_s() < t0() + 400.0 * DAY_S {
        pandora_sim::integrator::step_natural(&mut probe).unwrap();
        edges.push(probe.time_tdb_s());
    }
    assert!(edges.len() > 20, "assez de pas massifs");
    let mut candidates: Vec<f64> = Vec::new();
    for w in edges.windows(2) {
        let dt = w[1] - w[0];
        // t_e à (dt, 2 dt) avant la fin du pas qui suit w[0]... et au milieu du pas : couvre le reste dt..2dt.
        candidates.push(w[1] - 1.5 * dt);
        candidates.push(w[1] - 0.5 * dt);
    }
    let picks: Vec<f64> = candidates
        .into_iter()
        .filter(|t| *t > t0() + 5.0 * DAY_S)
        .step_by(7)
        .take(4)
        .collect();
    assert!(!picks.is_empty());
    for te in picks {
        let run = |slices: &[f64], shards: usize, direct: bool| {
            let mut r = region_with(&build, shards, true);
            for s in slices {
                if *s < te {
                    r.advance_to(*s).unwrap();
                }
            }
            // `direct` : la coupe sans `advance_to(t_e)` d'abord (le massif n'a pas dépassé `t_e`, chemin E1).
            if !direct {
                r.advance_to(te).unwrap();
            }
            r.apply_massive(te, &[MassiveEdit::Remove { local: 6 }])
                .unwrap();
            r.advance_to(te + 70.0 * DAY_S).unwrap();
            digest(&r)
        };
        let base = run(&[], 1, false);
        let gap = te - t0();
        for (slices, shards, direct) in [
            (vec![t0() + gap * 0.3, t0() + gap * 0.9], 2, false),
            (vec![te - 1.0], 4, false),
            (
                vec![
                    t0() + 1.0 * DAY_S,
                    t0() + gap * 0.5,
                    te - 100.0,
                    te - 1.0e-3,
                ],
                7,
                false,
            ),
            (vec![t0() + gap * 0.3, t0() + gap * 0.9], 2, true),
            (vec![te - 1.0], 4, true),
            (vec![], 1, true),
        ] {
            assert_eq!(
                run(&slices, shards, direct),
                base,
                "t_e = {te}, {slices:?}, {shards} fils, direct {direct}"
            );
        }
    }
}

#[test]
fn t12_every_field_of_the_snapshot_is_restored() {
    let fx = Fixture::load_e11();
    let build = region_build(&fx, t0());
    let mut r = region_with(&build, 2, true);
    r.advance_to(t_e() - 10.0 * DAY_S).unwrap();
    let pristine = r.snapshot();
    let before_field = r.field();
    let before_forces = r.forces();
    let before_template = r.massive_bodies().to_vec();
    let before_dt = r.dt_max_s();
    let before_hash = digest(&r);
    r.advance_to(t_e()).unwrap();
    // Un changement par champ : GM (table GM, gabarit), rayon, retrait du Soleil (primaire, 1PN, forces, nombre de corps,
    // dt_max).
    let cases: [(&str, Vec<MassiveEdit>); 4] = [
        (
            "gm",
            vec![MassiveEdit::SetGm {
                local: 6,
                gm_m3_per_s2: 2.0e17,
            }],
        ),
        (
            "rayon",
            vec![MassiveEdit::SetRadius {
                local: 3,
                radius_m: 9.0e6,
            }],
        ),
        ("retrait du Soleil", vec![MassiveEdit::Remove { local: 0 }]),
        (
            "Soleil x 1,5 (dt_max)",
            vec![MassiveEdit::SetGm {
                local: 0,
                gm_m3_per_s2: 1.5 * build.bodies[0].gm_m3_per_s2,
            }],
        ),
    ];
    for (name, edits) in cases {
        let mut e = region_with(&build, 2, true);
        e.advance_to(t_e() - 10.0 * DAY_S).unwrap();
        let snap = e.snapshot();
        e.advance_to(t_e()).unwrap();
        e.apply_massive(t_e(), &edits).unwrap();
        // Le champ a bien changé (sinon le test ne prouve rien).
        assert_ne!(
            (
                e.field(),
                e.massive_bodies().to_vec(),
                e.dt_max_s(),
                e.forces()
            ),
            (
                before_field.clone(),
                before_template.clone(),
                before_dt,
                before_forces
            ),
            "{name} : l'événement doit changer le champ"
        );
        e.restore(snap.as_ref()).unwrap();
        let s: &NBodySnapshot<Ias15> = snap.as_any().downcast_ref().unwrap();
        // Un contrôle par champ du snapshot.
        assert_eq!(
            e.field(),
            before_field,
            "{name} : table GM, rayons, primaire, 1PN"
        );
        assert_eq!(*s.field(), before_field, "{name} : champ du snapshot");
        assert_eq!(e.forces(), before_forces, "{name} : forces");
        assert_eq!(s.forces(), before_forces, "{name} : forces du snapshot");
        assert_eq!(
            e.massive_bodies(),
            before_template.as_slice(),
            "{name} : gabarit"
        );
        assert_eq!(
            s.massive_template(),
            before_template.as_slice(),
            "{name} : gabarit du snapshot"
        );
        assert_eq!(e.dt_max_s(), before_dt, "{name} : dt_max");
        assert_eq!(s.dt_max_s(), before_dt, "{name} : dt_max du snapshot");
        assert_eq!(e.time_tdb_s(), t_e() - 10.0 * DAY_S);
        assert_eq!(digest(&e), before_hash, "{name} : hachage");
        // Rejeu : même suite de bits que la région témoin qui n'a jamais eu l'événement.
        let mut witness = region_with(&build, 2, true);
        witness.advance_to(t_e() + 50.0 * DAY_S).unwrap();
        e.advance_to(t_e() + 50.0 * DAY_S).unwrap();
        assert_eq!(digest(&e), digest(&witness), "{name} : rejeu");
        assert_eq!(
            all_bits(&e, 32, t_e() + 50.0 * DAY_S),
            all_bits(&witness, 32, t_e() + 50.0 * DAY_S)
        );
    }
    // Restaurer le snapshot d'une région après événement sur une région d'avant (nombre de corps différent).
    let mut after = region_with(&build, 1, true);
    after.advance_to(t_e()).unwrap();
    after
        .apply_massive(t_e(), &[MassiveEdit::Remove { local: 0 }])
        .unwrap();
    let post = after.snapshot();
    let mut again = region_with(&build, 1, true);
    again.advance_to(t_e() + 5.0 * DAY_S).unwrap();
    again.restore(post.as_ref()).unwrap();
    assert_eq!(digest(&again), digest(&after));
    drop(pristine);
}

#[test]
fn refusals_leave_the_region_untouched() {
    let fx = Fixture::load_e11();
    let build = region_build(&fx, t0());
    let mut r = region_with(&build, 1, true);
    r.advance_to(t_e()).unwrap();
    let before = digest(&r);
    let nan = StateVector {
        position_m: [f64::NAN, 0.0, 0.0],
        velocity_m_per_s: [0.0; 3],
    };
    let all_massive: Vec<MassiveEdit> =
        (0..14).map(|local| MassiveEdit::Remove { local }).collect();
    let refused: Vec<(&str, Vec<MassiveEdit>)> = vec![
        (
            "GM nul",
            vec![MassiveEdit::SetGm {
                local: 3,
                gm_m3_per_s2: 0.0,
            }],
        ),
        (
            "GM NaN",
            vec![MassiveEdit::SetGm {
                local: 3,
                gm_m3_per_s2: f64::NAN,
            }],
        ),
        (
            "rayon nul",
            vec![MassiveEdit::SetRadius {
                local: 3,
                radius_m: 0.0,
            }],
        ),
        (
            "état NaN",
            vec![MassiveEdit::SetState {
                local: 3,
                state: nan,
            }],
        ),
        ("masse-test", vec![MassiveEdit::Remove { local: 20 }]),
        ("indice absent", vec![MassiveEdit::Remove { local: 99 }]),
        ("dernier corps massif", all_massive),
        (
            "corps retiré puis modifié",
            vec![
                MassiveEdit::Remove { local: 3 },
                MassiveEdit::SetGm {
                    local: 3,
                    gm_m3_per_s2: 1.0e14,
                },
            ],
        ),
    ];
    for (name, edits) in refused {
        assert!(r.apply_massive(t_e(), &edits).is_err(), "{name}");
        assert_eq!(digest(&r), before, "{name} : région inchangée");
    }
}

#[test]
fn without_a_primary_the_1pn_term_is_really_cut() {
    let fx = Fixture::load_e11();
    let build = region_build(&fx, t0());
    let mut with_1pn_cut = region_with(&build, 1, true);
    with_1pn_cut.advance_to(t_e()).unwrap();
    with_1pn_cut
        .apply_massive(t_e(), &[MassiveEdit::Remove { local: 0 }])
        .unwrap();
    assert!(!with_1pn_cut.forces().solar_1pn);
    let field = with_1pn_cut.field();
    assert!(field.primary.is_none() && !field.solar_1pn);
    assert_eq!(field.gm_m3_per_s2.len(), 13);
    // La simulation neuve avec 1PN conservé à tort (Mercure à l'indice 0 porterait le terme) diffère : l'égalité de T1
    // échoue si le 1PN reste actif.
    let fresh = fresh_build(&build, 0);
    let wrong = RegionBuild {
        non_gravity: Vec::new(),
        flat_planets: Default::default(),
        zonal: None,
        systems: None,
        solar_1pn: true,
        primary: Some(fresh.bodies[0].id),
        ..fresh.clone()
    };
    let mut right = fresh_region(&fresh, 1);
    let mut mutant = fresh_region(&wrong, 1);
    let end = t_e() + 100.0 * DAY_S;
    with_1pn_cut.advance_to(end).unwrap();
    right.advance_to(end).unwrap();
    mutant.advance_to(end).unwrap();
    assert_eq!(digest(&with_1pn_cut), digest(&right));
    assert_ne!(
        digest(&mutant),
        digest(&right),
        "le 1PN actif change les bits"
    );
}

#[test]
fn e4_the_region_hash_covers_the_radii_and_the_gabarit_follows_each_event() {
    let fx = Fixture::load_e11();
    let build = region_build(&fx, t0());
    // Témoin : la coupe seule (états EXACTS à t_e, ceux qu'un événement lit), sans changement de champ.
    let mut plain = region_with(&build, 1, true);
    plain.advance_to(t_e()).unwrap();
    plain.hard_sync(t_e(), false).unwrap();
    let mut grown = region_with(&build, 1, true);
    grown.advance_to(t_e()).unwrap();
    // Rayon seul : aucun état ne change à t_e (bits égaux), seul le champ change : le hachage doit le voir.
    grown
        .apply_massive(
            t_e(),
            &[MassiveEdit::SetRadius {
                local: 3,
                radius_m: 9.0e6,
            }],
        )
        .unwrap();
    assert_eq!(all_bits(&plain, 32, t_e()), all_bits(&grown, 32, t_e()));
    assert_ne!(
        digest(&plain),
        digest(&grown),
        "le rayon est dans le hachage de la région"
    );
    // Le gabarit suit chaque événement (GM, rayon, retrait) et reste égal à l'état massif.
    assert_eq!(grown.massive_bodies()[3].radius_m, 9.0e6);
    let mut r = region_with(&build, 1, true);
    r.advance_to(t_e()).unwrap();
    r.apply_massive(
        t_e(),
        &[
            MassiveEdit::SetGm {
                local: 6,
                gm_m3_per_s2: 2.5e17,
            },
            MassiveEdit::Remove { local: 4 },
        ],
    )
    .unwrap();
    let template: Vec<(u64, u64)> = r
        .massive_bodies()
        .iter()
        .map(|b| (b.gm_m3_per_s2.to_bits(), b.radius_m.to_bits()))
        .collect();
    let state: Vec<(u64, u64)> = r
        .massive()
        .state()
        .bodies
        .iter()
        .map(|b| (b.gm_m3_per_s2.to_bits(), b.radius_m.to_bits()))
        .collect();
    assert_eq!(template.len(), 13);
    assert_eq!(template, state);
    assert_eq!(r.massive_bodies()[5].gm_m3_per_s2, 2.5e17);
}

/// Revue 1a (round 4) : deux corps massifs posés au même état à `t_e` (centres à quelques ulp) donnent des pas IAS15 plus
/// petits que l'ulp de `t` : `time_tdb_s()` (`t_hi`) ne bouge pas, seul `t_lo` avance. La coupe exacte doit tout de même
/// reprendre de l'état de `t_e` : à la résolution du contact, la vitesse relative des deux corps vaut ~0 (elle valait
/// 1e11 m/s avant le correctif, états d'après le choc).
#[test]
fn t17_a_cut_at_te_resumes_from_the_te_state_when_the_steps_do_not_advance_t_hi() {
    resolve_a_body_set_on_the_sun(false);
}

/// Même cas, avec un snapshot pris entre le balayage (micro-pas faits) et la résolution, puis restauré : `snapshot()`
/// doit aussi garder l'état d'avant le choc, pas celui d'après étiqueté `t_e`.
#[test]
fn t17b_a_snapshot_taken_after_the_sweep_keeps_the_te_state() {
    resolve_a_body_set_on_the_sun(true);
}

fn resolve_a_body_set_on_the_sun(through_snapshot: bool) {
    let fx = Fixture::load_e11();
    let build = region_build(&fx, t0());
    let (sun, moon) = (0, 4);
    assert_eq!(build.bodies[moon].id.0, 4, "la Lune");
    let mut r = region_with(&build, 1, true);
    r.advance_to(t_e()).unwrap();
    let sun_state = r.state(sun, t_e()).unwrap();
    r.apply_massive(
        t_e(),
        &[MassiveEdit::SetState {
            local: moon,
            state: sun_state,
        }],
    )
    .unwrap();
    let scan = r.scan_occurrences(t_e() + DAY_S).unwrap();
    let contact = scan
        .occurrences
        .iter()
        .find_map(|o| match o {
            pandora_world::region::Occurrence::Contact(c) if (c.a, c.b) == (sun, moon) => Some(*c),
            _ => None,
        })
        .expect("contact Soleil-Lune à t_e");
    if through_snapshot {
        let snapshot = r.snapshot();
        r.restore(snapshot.as_ref()).unwrap();
    }
    let resolved = r.resolve_contact(contact.t_tdb_s).unwrap();
    let (a, b) = (
        r.state(sun, resolved.t_tdb_s).unwrap(),
        r.state(moon, resolved.t_tdb_s).unwrap(),
    );
    let relative: f64 = (0..3)
        .map(|k| {
            let d = a.velocity_m_per_s[k] - b.velocity_m_per_s[k];
            d * d
        })
        .sum::<f64>()
        .sqrt();
    let v: f64 = a.velocity_m_per_s.iter().map(|x| x * x).sum::<f64>().sqrt();
    println!(
        "t17 : vitesse relative à la résolution = {relative:.3e} m/s ({:.3e} relatif)",
        relative / v
    );
    assert!(relative <= 1.0e-12 * v, "{relative:e} m/s");
}
