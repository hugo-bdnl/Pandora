//! Correctifs de la revue du lot 1e d'E1.2 : M1 (corps virtuels hors des entrées de Roche), A1 (contrôle de hiérarchie à `t_e`
//! pour tout événement massif), A2 (champ zonal d'après le GM courant de la planète), m1, m2.
//!
//! | Test | Contrôle |
//! |---|---|
//! | `a1_a_massive_body_created_at_half_the_hill_radius_breaks_the_system_at_the_event` | A1 : intrusion datée de `t_e` (délai dans `[0, 1] s`) |
//! | `a1_a_massive_body_created_at_one_and_a_half_hill_radii_breaks_nothing` | A1 : contrôle négatif |
//! | `a2_the_zonal_term_of_a_system_follows_the_planet_gm_after_an_edit` | A2 : zonal d'Io du sous-système = zonal du `ZonalBody` du global dissous (TOL-67) |
//! | `m1_light_time_a_test_mass_created_after_the_retarded_instant_is_out_of_range` | m1 : masse-test créée entre `t - tau` et `t` : `OutOfRange` |
//! | `m1_a_virtual_member_body_never_enters_the_roche_entries` | M1 : `Add` d'un corps massif près d'Europe plus `SetState` d'Europe, l'avance réussit |

mod e12_1d_common;

use e12_1d_common::region::{concrete_region, product_region_build};
use e12_1d_common::{IO, JUPITER, T0_TDB_S, product_world};
use pandora_events::{EventKind, EventOrigin};
use pandora_model::ObjectId;
use pandora_model::StateVector;
use pandora_sim::constants::DAY_S;
use pandora_sim::{BodyState, Ias15, Integrator};
use pandora_world::region::{MassiveEdit, NBodyRegion, RegionPropagator};
use serde_json::{Value, json};

fn t(days: f64) -> f64 {
    T0_TDB_S + days * DAY_S
}

const EUROPA: pandora_model::ObjectId = pandora_model::ObjectId(15);

fn region_at_event() -> (pandora_world::world::RegionBuild, NBodyRegion<Ias15>) {
    let build = product_region_build();
    let mut region = concrete_region(&build);
    region.advance_to(t(5.0)).expect("avance");
    region.exact_states_at(t(5.0)).expect("coupe exacte");
    (build, region)
}

fn absolute_member(region: &NBodyRegion<Ias15>, member: usize) -> StateVector {
    let sys = region
        .subsystem_integrators()
        .iter()
        .find(|s| s.members() == 5)
        .expect("système de Jupiter");
    let bodies = region.massive().state().bodies;
    let b = &bodies[sys.barycentre()];
    let (rho, drho) = sys.current_state();
    StateVector {
        position_m: std::array::from_fn(|c| b.position_m[c] + rho[member][c]),
        velocity_m_per_s: std::array::from_fn(|c| b.velocity_m_per_s[c] + drho[member][c]),
    }
}

#[test]
fn m1_a_virtual_member_body_never_enters_the_roche_entries() {
    let (build, mut region) = region_at_event();
    let europa = build
        .bodies
        .iter()
        .position(|b| b.id == EUROPA)
        .expect("Europe");
    let _ = IO;
    let before = absolute_member(&region, 2);
    let massive_len = region.massive().state().bodies.len();
    // Un corps massif (GM 1e14, rayon 2e6 m) à 5e6 m d'Europe, en orbite circulaire autour d'elle ; Europe avec 0,1 % de vitesse.
    let gm_added = 1.0e14;
    let v_rel = ((3.2e12_f64 + gm_added) / 5.0e6).sqrt();
    let added = BodyState {
        position_m: [
            before.position_m[0] + 5.0e6,
            before.position_m[1],
            before.position_m[2],
        ],
        velocity_m_per_s: [
            before.velocity_m_per_s[0],
            before.velocity_m_per_s[1] + v_rel,
            before.velocity_m_per_s[2],
        ],
        gm_m3_per_s2: gm_added,
        radius_m: 2.0e6,
    };
    let edited = StateVector {
        position_m: before.position_m,
        velocity_m_per_s: before.velocity_m_per_s.map(|v| 1.001 * v),
    };
    let applied = RegionPropagator::apply_massive(
        &mut region,
        t(5.0),
        &[
            MassiveEdit::Add { body: added },
            MassiveEdit::SetState {
                local: europa,
                state: edited,
            },
        ],
    )
    .expect("événement à plusieurs changements");
    assert_eq!(
        applied.bodies_after.len(),
        massive_len + 1,
        "bodies_after = l'état massif seul"
    );
    assert_eq!(applied.members_after.len(), 1, "un membre édité");
    RegionPropagator::occurrences_until(&mut region, t(5.0) + 60.0)
        .expect("aucune entrée de Roche hors de l'état massif");
    region.advance_to(t(5.0) + DAY_S).expect("avance");
}

/// Rayon de Hill de Jupiter à `t_e` : `d (mu_J / (3 mu_S))^(1/3)`, comme la surveillance de la hiérarchie.
fn jupiter_hill_radius_m(world: &pandora_world::World, t_e: f64) -> f64 {
    let gm = |id: ObjectId| {
        world.objects().get(id).expect("objet").properties[&pandora_model::PropertyKey::new("gm")]
            .value_si
    };
    let sun = world.local_state_of(ObjectId(0), t_e).expect("Soleil");
    let jupiter = world.local_state_of(JUPITER, t_e).expect("Jupiter");
    let d: f64 = (0..3)
        .map(|c| {
            let d = jupiter.position_m[c] - sun.position_m[c];
            d * d
        })
        .sum::<f64>()
        .sqrt();
    d * pandora_sim::det_math::cbrt(gm(JUPITER) / (3.0 * gm(ObjectId(0))))
}

/// Journal des `dissolve-subsystem` de la simulation : `(instant, charge)`.
fn dissolutions(world: &pandora_world::World) -> Vec<(f64, Value)> {
    world
        .event_log()
        .iter()
        .filter(|e| e.kind.0 == "dissolve-subsystem" && e.origin == EventOrigin::Simulation)
        .map(|e| (e.epoch_tdb_s, e.payload.clone()))
        .collect()
}

/// Crée un corps massif (1e22 kg) à `hill_fraction` rayons de Hill de Jupiter à `t(3)`, avance d'un jour.
fn spawn_near_jupiter(hill_fraction: f64) -> Vec<(f64, Value)> {
    let mut world = product_world(true, false, 1);
    let t_e = t(3.0);
    world.advance_to(t_e).expect("avance");
    let jupiter = world.local_state_of(JUPITER, t_e).expect("Jupiter");
    let d = hill_fraction * jupiter_hill_radius_m(&world, t_e);
    let v = (1.266_865_3e17_f64 / d).sqrt();
    let position = [
        jupiter.position_m[0] + d,
        jupiter.position_m[1],
        jupiter.position_m[2],
    ];
    let velocity = [
        jupiter.velocity_m_per_s[0],
        jupiter.velocity_m_per_s[1] + v,
        jupiter.velocity_m_per_s[2],
    ];
    world
        .submit(
            EventKind("spawn-body".to_owned()),
            t_e,
            json!({
                "object": 1_u64 << 32, "kind": "planet", "name": "Intrus", "region": 0,
                "mass_kg": 1.0e22, "radius_m": 1.0e6,
                "trajectory": { "frame": "barycentric", "state": { "position_m": position, "velocity_m_per_s": velocity } },
            }),
        )
        .expect("saisie");
    world.advance_to(t(4.0)).expect("avance");
    dissolutions(&world)
}

#[test]
fn a1_a_massive_body_created_at_half_the_hill_radius_breaks_the_system_at_the_event() {
    let found = spawn_near_jupiter(0.5);
    assert_eq!(found.len(), 1, "une rupture : {found:?}");
    assert_eq!(found[0].1["motif"], json!("intrusion"));
    let delay_s = found[0].0 - t(3.0);
    println!("A1 intrusion à 0,5 R_H : rupture à {delay_s} s de t_e");
    assert!((0.0..=1.0).contains(&delay_s), "délai {delay_s} s");
}

#[test]
fn a1_a_massive_body_created_at_one_and_a_half_hill_radii_breaks_nothing() {
    let found = spawn_near_jupiter(1.5);
    assert!(found.is_empty(), "aucune rupture : {found:?}");
}

/// A2 : script CA-23 (Jupiter +1,02 % de GM, valeur du script) ; le terme zonal d'Io du sous-système reconstruit est celui du
/// `ZonalBody` du global dissous, sur le même état (lunes-et-aplatissement.md § 6.1, TOL-67 : `|Δa| <= 1e-12 |a^Z|`).
#[test]
fn a2_the_zonal_term_of_a_system_follows_the_planet_gm_after_an_edit() {
    use pandora_sim::forces_zonal::{ZonalField, zonal_acceleration};
    const CA23_GM_M3_PER_S2: f64 = 1.279_798_917_410_000_2e17;
    let (build, mut region) = region_at_event();
    let jupiter = build
        .bodies
        .iter()
        .position(|b| b.id == JUPITER)
        .expect("Jupiter");
    let systems = build.systems.as_ref().expect("sous-systèmes");
    let rank = systems.context.system_of_planet(JUPITER).expect("système");
    RegionPropagator::apply_massive(
        &mut region,
        t(5.0),
        &[MassiveEdit::SetGm {
            local: jupiter,
            gm_m3_per_s2: CA23_GM_M3_PER_S2,
        }],
    )
    .expect("GM de Jupiter");
    let sys = region
        .subsystem_integrators()
        .iter()
        .find(|s| s.members() == 5)
        .expect("système de Jupiter");
    let model = sys.model();
    let gm_planet = sys.gm()[0];
    assert_eq!(gm_planet, CA23_GM_M3_PER_S2, "GM intégré de la planète");
    let (planet, io) = (absolute_member(&region, 0), absolute_member(&region, 1));
    let r: [f64; 3] = std::array::from_fn(|c| io.position_m[c] - planet.position_m[c]);
    let pole = model.pole.direction_at(t(5.0));
    let sub = zonal_acceleration(
        r,
        pole,
        model.mu_planet_alone_m3_per_s2,
        model.r_ref_m,
        model.j2_members,
        model.j4_members,
    );
    // Le global dissous : corps aplati de Jupiter (indice 0), Io (indice 1), mêmes états, GM intégré édité.
    let body = systems.context.defs[rank]
        .zonal_body(0, vec![1])
        .expect("corps aplati")
        .expect("Jupiter est aplati");
    let field = ZonalField::new(vec![body]).expect("champ");
    let gm = [gm_planet, sys.gm()[1]];
    let pos: Vec<f64> = planet
        .position_m
        .iter()
        .chain(&io.position_m)
        .copied()
        .collect();
    let mut acc = vec![0.0; 6];
    field.add_to_massive(&field.poles_at(t(5.0)), &gm, &pos, &mut acc);
    let global = [acc[3], acc[4], acc[5]];
    let norm = |a: [f64; 3]| (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    let delta = norm(std::array::from_fn(|c| sub[c] - global[c]));
    println!(
        "A2 |a^Z| = {:.6e} m/s2, |dA| = {:.3e} m/s2 ({:.3e} relatif), mu_P = {:.9e}",
        norm(global),
        delta,
        delta / norm(global),
        model.mu_planet_alone_m3_per_s2
    );
    assert!(
        norm(global) > 1.0e-5,
        "terme zonal non nul : {}",
        norm(global)
    );
    assert!(delta <= 1.0e-12 * norm(global), "écart {delta} m/s2");
}

/// m1 (revue) : une masse-test créée par un événement entre `t - tau` et `t` n'existait pas à l'instant retardé : `OutOfRange`
/// comme `state_at` (ADR-0022, preuve 9), jamais une position lue avant sa création.
#[test]
fn m1_light_time_a_test_mass_created_after_the_retarded_instant_is_out_of_range() {
    use pandora_coords::UniversePos;
    use pandora_sim::constants::{AU_M, GM_SUN_M3_PER_S2};
    use pandora_world::WorldError;
    let mut world = product_world(true, false, 1);
    let (r, v) = (3.0 * AU_M, (GM_SUN_M3_PER_S2 / (3.0 * AU_M)).sqrt());
    let meteor = ObjectId(1_u64 << 32);
    let t_created = t(45.0);
    world
        .submit(
            EventKind("spawn-body".to_owned()),
            t_created,
            json!({
                "object": meteor.0, "kind": "meteor", "name": "Météore", "region": 0,
                "mass_kg": 1.0e7, "radius_m": 9.27,
                "trajectory": { "frame": "barycentric", "state": {
                    "position_m": [r, 0.0, 0.4 * AU_M], "velocity_m_per_s": [0.0, v, 0.0] } },
            }),
        )
        .expect("événement");
    world.advance_to(t(60.0)).expect("avance");
    let view = world.publication_view().expect("vue de publication");
    // Récepteur à Neptune : tau ~ 2,5 h, bien plus que les 600 s qui séparent `t` de la création.
    let neptune = view
        .state_at(ObjectId(8), t(55.0))
        .expect("Neptune")
        .position;
    let read = |receiver: UniversePos, at: f64| {
        let mut out = Vec::new();
        view.retarded_positions_into(receiver, at, &[meteor], &mut out)
            .map(|()| out[0])
    };
    let tau = read(neptune, t(55.0))
        .expect("créée depuis longtemps")
        .light_time_s;
    assert!(tau > 3600.0, "tau = {tau} s");
    // `t` après la création, `t - tau` avant : hors plage.
    let err = read(neptune, t_created + 600.0).expect_err("créée entre t - tau et t");
    println!("M1 (lumière) t = t_e + 600 s, tau = {tau:.0} s : {err:?}");
    assert!(matches!(err, WorldError::OutOfRange(_)), "{err:?}");
    // `t` avant la création : hors plage aussi.
    let err = read(neptune, t_created - 600.0).expect_err("pas encore créée");
    assert!(matches!(err, WorldError::OutOfRange(_)), "{err:?}");
    // `t - tau` après la création : lisible.
    assert!(read(neptune, t_created + 2.0 * tau).is_ok());
}
