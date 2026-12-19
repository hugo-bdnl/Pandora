//! Lot 1e d'E1.2 : événement massif sur un membre, lu sur la région elle-même (ADR-0029 § 1 et § 4).
//!
//! | Test | Contrôle |
//! |---|---|
//! | `a_state_edit_recomputes_the_barycentre_of_its_system` | GM du barycentre = somme (exacte), position et vitesse = moyennes pondérées, autres membres inchangés |
//! | `a_gm_edit_changes_the_system_gm_and_the_barycentre_exactly` | `SetGm` d'une lune : GM du barycentre = nouvelle somme, tous les états absolus gardés |
//! | `removing_a_moon_keeps_the_system_alive` | retrait d'une lune d'un système qui en garde d'autres : le système reste vivant (EF-20, lot 1f), aucune dissolution |
//! | `removing_the_planet_folds_the_system_and_reports_the_dissolution` | retrait de la planète : repli à `t_e`, dissolution rendue au monde avec le motif `PlanetRemoved` (lot 1f) |

mod e12_1d_common;

use e12_1d_common::region::{concrete_region, product_region_build};
use e12_1d_common::{IO, T0_TDB_S};
use pandora_model::StateVector;
use pandora_sim::constants::DAY_S;
use pandora_sim::{Ias15, Integrator};
use std::sync::Arc;

use pandora_world::region::{MassiveEdit, NBodyRegion, RegionPropagator};

fn t(days: f64) -> f64 {
    T0_TDB_S + days * DAY_S
}

/// Indice local d'un objet dans la région du produit (même ordre que `RegionBuild::bodies`).
fn local_of(build: &pandora_world::world::RegionBuild, id: pandora_model::ObjectId) -> usize {
    build
        .bodies
        .iter()
        .position(|b| b.id == id)
        .expect("objet de la région")
}

/// Le système de Jupiter (5 membres) tel que la région le porte à l'instant courant de ses intégrateurs.
struct Jovian {
    gm: Vec<f64>,
    /// États absolus `r_B + rho`, `v_B + drho` des membres.
    absolute: Vec<StateVector>,
    barycentre: StateVector,
    barycentre_gm: f64,
}

fn jovian(region: &NBodyRegion<Ias15>) -> Jovian {
    let sys = region
        .subsystem_integrators()
        .iter()
        .find(|s| s.members() == 5)
        .expect("système de Jupiter");
    let bodies = region.massive().state().bodies;
    let b = &bodies[sys.barycentre()];
    let (rho, drho) = sys.current_state();
    Jovian {
        gm: sys.gm().to_vec(),
        absolute: (0..sys.members())
            .map(|m| StateVector {
                position_m: std::array::from_fn(|c| b.position_m[c] + rho[m][c]),
                velocity_m_per_s: std::array::from_fn(|c| b.velocity_m_per_s[c] + drho[m][c]),
            })
            .collect(),
        barycentre: StateVector {
            position_m: b.position_m,
            velocity_m_per_s: b.velocity_m_per_s,
        },
        barycentre_gm: b.gm_m3_per_s2,
    }
}

/// Région du produit à `t(5)` avec la coupe exacte déjà faite (états lus à l'instant exact de l'événement).
fn region_at_event() -> (pandora_world::world::RegionBuild, NBodyRegion<Ias15>) {
    let build = product_region_build();
    let mut region = concrete_region(&build);
    region.advance_to(t(5.0)).expect("avance");
    region.exact_states_at(t(5.0)).expect("coupe exacte");
    (build, region)
}

fn assert_close(a: [f64; 3], b: [f64; 3], tol: f64, what: &str) {
    for c in 0..3 {
        assert!(
            (a[c] - b[c]).abs() <= tol,
            "{what} [{c}] : {} contre {} (tolérance {tol})",
            a[c],
            b[c]
        );
    }
}

/// `δ_B` du système de Jupiter (rang 0) : GM du point B dans le global moins `μ_S` (données, constant).
fn residual_of(build: &pandora_world::world::RegionBuild) -> f64 {
    let sb = &build.systems.as_ref().expect("sous-systèmes").systems[0];
    sb.global_gm_m3_per_s2 - sb.gm_m3_per_s2
}

/// Le barycentre est la moyenne pondérée par le GM des états absolus des membres (invariant d'ADR-0029 § 1) et son GM est
/// la somme des GM `μ_S` plus le résidu `δ_B` constant du système (`lunes-et-aplatissement.md` § 4.2, règles 2 et 6, lot 4b).
fn assert_barycentre_invariant(j: &Jovian, residual_gm_m3_per_s2: f64) {
    let sum: f64 = j.gm.iter().sum();
    assert!(
        (j.barycentre_gm - (sum + residual_gm_m3_per_s2)).abs() <= 8.0 * f64::EPSILON * sum,
        "GM du barycentre {} contre μ_S + δ_B = {}",
        j.barycentre_gm,
        sum + residual_gm_m3_per_s2
    );
    let mean = |select: fn(&StateVector) -> [f64; 3]| -> [f64; 3] {
        std::array::from_fn(|c| {
            j.absolute
                .iter()
                .zip(&j.gm)
                .map(|(s, gm)| gm * select(s)[c])
                .sum::<f64>()
                / sum
        })
    };
    assert_close(
        mean(|s| s.position_m),
        j.barycentre.position_m,
        1.0e-3,
        "position du barycentre",
    );
    assert_close(
        mean(|s| s.velocity_m_per_s),
        j.barycentre.velocity_m_per_s,
        1.0e-9,
        "vitesse du barycentre",
    );
}

#[test]
fn a_state_edit_recomputes_the_barycentre_of_its_system() {
    let (build, mut region) = region_at_event();
    let io = local_of(&build, IO);
    let before = jovian(&region);
    assert_barycentre_invariant(&before, residual_of(&build));
    let target = StateVector {
        position_m: before.absolute[1].position_m,
        velocity_m_per_s: before.absolute[1].velocity_m_per_s.map(|v| 1.01 * v),
    };
    let applied = RegionPropagator::apply_massive(
        &mut region,
        t(5.0),
        &[MassiveEdit::SetState {
            local: io,
            state: target,
        }],
    )
    .expect("événement sur un membre");
    assert_eq!(region.live_subsystems(), 5, "le système est conservé");
    // L'état précédent rendu au monde (provenance, ADR-0020) est celui d'Io avant l'événement.
    assert_eq!(applied.previous_states.len(), 1);
    assert_close(
        applied.previous_states[0].1.position_m,
        before.absolute[1].position_m,
        1.0e-3,
        "état précédent",
    );
    let after = jovian(&region);
    assert_barycentre_invariant(&after, residual_of(&build));
    assert_eq!(after.gm, before.gm, "aucun GM ne change");
    assert_close(
        after.absolute[1].position_m,
        target.position_m,
        1.0e-3,
        "Io, position saisie",
    );
    assert_close(
        after.absolute[1].velocity_m_per_s,
        target.velocity_m_per_s,
        1.0e-9,
        "Io, vitesse saisie",
    );
    for m in [0, 2, 3, 4] {
        assert_close(
            after.absolute[m].position_m,
            before.absolute[m].position_m,
            1.0e-3,
            &format!("membre {m}, position"),
        );
        assert_close(
            after.absolute[m].velocity_m_per_s,
            before.absolute[m].velocity_m_per_s,
            1.0e-9,
            &format!("membre {m}, vitesse"),
        );
    }
    // Quantité de mouvement du système : elle change de `gm_Io * dv`, ni plus ni moins.
    let dv: [f64; 3] = std::array::from_fn(|c| {
        target.velocity_m_per_s[c] - before.absolute[1].velocity_m_per_s[c]
    });
    let expected: [f64; 3] = std::array::from_fn(|c| {
        before.barycentre.velocity_m_per_s[c] + before.gm[1] * dv[c] / after.barycentre_gm
    });
    assert_close(
        after.barycentre.velocity_m_per_s,
        expected,
        1.0e-9,
        "vitesse du barycentre",
    );
}

#[test]
fn a_gm_edit_changes_the_system_gm_and_the_barycentre_exactly() {
    let (build, mut region) = region_at_event();
    let io = local_of(&build, IO);
    let before = jovian(&region);
    let applied = RegionPropagator::apply_massive(
        &mut region,
        t(5.0),
        &[MassiveEdit::SetGm {
            local: io,
            gm_m3_per_s2: 2.0 * before.gm[1],
        }],
    )
    .expect("événement sur un membre");
    assert_eq!(region.live_subsystems(), 5, "le système est conservé");
    assert_eq!(applied.previous_states.len(), 0);
    let after = jovian(&region);
    assert_eq!(after.gm[1], 2.0 * before.gm[1]);
    assert_eq!(after.gm[0], before.gm[0]);
    assert_barycentre_invariant(&after, residual_of(&build));
    for m in 0..5 {
        assert_close(
            after.absolute[m].position_m,
            before.absolute[m].position_m,
            1.0e-3,
            &format!("membre {m}, position"),
        );
        assert_close(
            after.absolute[m].velocity_m_per_s,
            before.absolute[m].velocity_m_per_s,
            1.0e-9,
            &format!("membre {m}, vitesse"),
        );
    }
}

#[test]
fn removing_a_moon_keeps_the_system_alive() {
    let (build, mut region) = region_at_event();
    let io = local_of(&build, IO);
    let applied =
        RegionPropagator::apply_massive(&mut region, t(5.0), &[MassiveEdit::Remove { local: io }])
            .expect("retrait d'une lune");
    assert_eq!(applied.removed_locals, vec![io]);
    assert_eq!(region.live_subsystems(), 5, "Jupiter reste un sous-système");
    assert!(applied.dissolved.is_empty(), "aucune dissolution");
}

#[test]
fn removing_the_planet_folds_the_system_and_reports_the_dissolution() {
    let (build, mut region) = region_at_event();
    let jupiter = local_of(&build, e12_1d_common::JUPITER);
    let applied = RegionPropagator::apply_massive(
        &mut region,
        t(5.0),
        &[MassiveEdit::Remove { local: jupiter }],
    )
    .expect("retrait de la planète");
    assert_eq!(region.live_subsystems(), 4, "Jupiter est replié en un bloc");
    assert_eq!(applied.dissolved.len(), 1);
    assert_eq!(
        applied.dissolved[0].motif,
        pandora_sim::subsystem::BreakMotif::PlanetRemoved
    );
    assert_eq!(applied.dissolved[0].member_local, None);
}

/// Lot 4b (§ 4.2 règle 6) : un `δ_B` négatif (Uranus, Neptune) pourrait rendre le GM du point B, `μ_S' + δ_B`, nul ou négatif après
/// un événement. Réel, `|δ_B|` est bien sous `μ_S'` ; ici `δ_B` est forcé à `-(μ_S - GM_Io / 2)` pour que l'événement le fasse
/// passer sous zéro. Il est refusé avant toute mutation : les GM du sous-système et du global restent ceux d'avant.
#[test]
fn an_edit_that_makes_the_barycentre_gm_non_positive_is_refused_before_any_mutation() {
    let mut build = product_region_build();
    let io = local_of(&build, IO);
    let gm_io = build.bodies[io].gm_m3_per_s2;
    {
        let systems = Arc::make_mut(build.systems.as_mut().expect("sous-systèmes"));
        let k = systems
            .systems
            .iter()
            .position(|s| systems.context.defs[s.system].member_count() == 5)
            .expect("Jupiter");
        let delta = -(systems.systems[k].gm_m3_per_s2 - 0.5 * gm_io);
        let rank = systems.systems[k].system;
        systems.systems[k].global_gm_m3_per_s2 = systems.systems[k].gm_m3_per_s2 + delta;
        Arc::make_mut(&mut systems.context).defs[rank].residual_gm_m3_per_s2 = delta;
    }
    let mut region = concrete_region(&build);
    region.advance_to(t(5.0)).expect("avance");
    region.exact_states_at(t(5.0)).expect("coupe exacte");
    let before = jovian(&region);
    assert!(before.barycentre_gm > 0.0);
    let refused = RegionPropagator::apply_massive(
        &mut region,
        t(5.0),
        &[MassiveEdit::SetGm {
            local: io,
            gm_m3_per_s2: 0.1 * gm_io,
        }],
    );
    let message = refused.err().map(|e| e.to_string()).unwrap_or_default();
    assert!(
        message.contains("GM du point B"),
        "refus attendu : {message}"
    );
    let after = jovian(&region);
    assert_eq!(after.gm, before.gm, "GM du sous-système inchangés");
    assert_eq!(
        after.barycentre_gm.to_bits(),
        before.barycentre_gm.to_bits()
    );
}
