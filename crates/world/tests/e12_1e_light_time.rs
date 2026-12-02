//! Lot 1e d'E1.2 : temps de lumière dans la vue de publication (EF-04b (3), CA-122 volet CPU, QO-2 d'ADR-0029, `TOL-71` ;
//! `docs/physics/ombres-eclipses.md` § 2).
//!
//! `TOL-71` : instant retardé de la source et de l'occultant contre la solution itérée à convergence, `|dtau| <= 1e-6 s` ; position
//! lue `<= 1 m`. Contrôle négatif (CA-122) : le même test SANS retard échoue (le décalage de l'ombre d'Io, environ 20 km, dépasse
//! 1 m).
//!
//! | Test | Contrôle |
//! |---|---|
//! | `the_fixed_point_matches_the_analytic_solution_of_a_uniform_motion` | le solveur contre la forme fermée d'un mouvement uniforme ; 0 itération échoue |
//! | `io_and_the_sun_seen_from_jupiter_match_the_converged_solution_tol71` | `TOL-71` sur la vue du monde du produit (Soleil, Io, Europe, Ganymède, Callisto) ; contrôle négatif |
//! | `the_retarded_read_without_delay_is_the_published_position` | 0 itération : bit à bit la position publiée |
//! | `every_pair_of_the_scene_is_measured_against_tol71` | toutes les paires de la scène à 26 corps : pire écart consigné ; seuil asserté pour la source solaire et les systèmes |
//! | `a_retarded_instant_before_the_readable_window_is_an_error` | juste après un événement massif, l'instant retardé n'est pas lisible : erreur, jamais une valeur approchée |

mod e12_1d_common;

use e12_1d_common::{IO, JUPITER, SUN, T0_TDB_S, product_world};
use pandora_coords::UniversePos;
use pandora_coords::glam::DVec3;
use pandora_events::EventKind;
use pandora_model::{ObjectId, PropertyKey};
use pandora_sim::constants::{DAY_S, SPEED_OF_LIGHT_M_PER_S};
use pandora_world::light_time::{LIGHT_TIME_ITERATIONS, Retarded, solve_light_time};
use pandora_world::{PublishView, World};
use serde_json::json;

const EUROPA: ObjectId = ObjectId(15);
const GANYMEDE: ObjectId = ObjectId(16);
const CALLISTO: ObjectId = ObjectId(17);

/// `TOL-71`.
const TOL71_TAU_S: f64 = 1.0e-6;
const TOL71_POSITION_M: f64 = 1.0;
/// Itérations de la solution « à convergence » : la contraction `v/c <= 3e-4` donne `(v/c)^40`, sous l'arrondi dès la 5e.
const CONVERGED: usize = 40;

fn t(days: f64) -> f64 {
    T0_TDB_S + days * DAY_S
}

fn norm(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

fn view_at(days_world: f64) -> (World, std::sync::Arc<PublishView>) {
    let mut world = product_world(true, false, 1);
    world.advance_to(t(days_world)).expect("avance");
    let view = world.publication_view().expect("vue de publication");
    (world, view)
}

fn position_of(view: &PublishView, id: ObjectId, at: f64) -> UniversePos {
    view.state_at(id, at).expect("état").position
}

fn read(view: &PublishView, receiver: UniversePos, at: f64, id: ObjectId, k: usize) -> Retarded {
    let mut out = Vec::new();
    view.retarded_with(receiver, at, &[id], k, &mut out)
        .expect("lecture retardée");
    out[0]
}

#[test]
fn the_fixed_point_matches_the_analytic_solution_of_a_uniform_motion() {
    // Corps en mouvement rectiligne uniforme `r(u) = r0 + v u` (30 km/s, l'ordre de Io dans le repère barycentrique), récepteur à
    // l'origine. `|D - v tau| = c tau` avec `D = r(t) - x` : `(c^2 - v^2) tau^2 + 2 (D.v) tau - D^2 = 0`.
    let c = SPEED_OF_LIGHT_M_PER_S;
    let velocity = [2.0e4, -1.8e4, 1.2e4];
    let t0 = 1.0e8;
    let r0 = [4.2e8, 1.0e8, -3.0e7];
    let at = |u: f64| -> Result<[f64; 3], ()> {
        Ok(std::array::from_fn(|k| r0[k] + velocity[k] * (u - t0)))
    };
    let d = at(t0).expect("position");
    let (dv, d2, v2) = (
        (0..3).map(|k| d[k] * velocity[k]).sum::<f64>(),
        (0..3).map(|k| d[k] * d[k]).sum::<f64>(),
        (0..3).map(|k| velocity[k] * velocity[k]).sum::<f64>(),
    );
    let exact = (-dv + (dv * dv + (c * c - v2) * d2).sqrt()) / (c * c - v2);
    let solved = solve_light_time([0.0; 3], t0, LIGHT_TIME_ITERATIONS, at).expect("point fixe");
    let ratio = norm(velocity) / c;
    let error_tau = (solved.light_time_s - exact).abs();
    assert!(
        error_tau <= 2.0 * ratio * ratio * ratio * exact + 1.0e-10,
        "|dtau| = {error_tau} s, borne (v/c)^3 tau = {}",
        ratio * ratio * ratio * exact
    );
    assert!(error_tau <= TOL71_TAU_S);
    let truth = at(t0 - exact).expect("position");
    let error_m = norm(std::array::from_fn(|k| solved.position_m[k] - truth[k]));
    assert!(error_m <= TOL71_POSITION_M, "position à {error_m} m");
    // Contrôle négatif : sans retard (0 itération), la position est celle de `t` : à des dizaines de km de la bonne.
    let geometric = solve_light_time([0.0; 3], t0, 0, at).expect("sans retard");
    assert_eq!(geometric.light_time_s, 0.0);
    let shift_m = norm(std::array::from_fn(|k| geometric.position_m[k] - truth[k]));
    assert!(shift_m > 1.0e3, "sans retard : {shift_m} m d'écart");
    println!(
        "TOL71 mouvement uniforme : tau = {exact:.9} s, |dtau| = {error_tau:.3e} s, position {error_m:.3e} m ; sans retard {shift_m:.1} m"
    );
}

#[test]
fn io_and_the_sun_seen_from_jupiter_match_the_converged_solution_tol71() {
    let (_world, view) = view_at(40.0);
    let at = t(30.0);
    // Récepteur : le point de la surface de Jupiter (rayon équatorial) tourné vers Io, où tombe l'ombre d'Io.
    let jupiter = position_of(&view, JUPITER, at);
    let io = position_of(&view, IO, at);
    let toward_io = UniversePos::delta_m(jupiter, io).normalize();
    let radius_m = view.objects().get(JUPITER).expect("Jupiter").properties
        [&PropertyKey::new("radius")]
        .value_si;
    let receiver = jupiter.try_add(toward_io * radius_m).expect("récepteur");
    let mut worst_tau_s: f64 = 0.0;
    let mut worst_m: f64 = 0.0;
    for id in [SUN, IO, EUROPA, GANYMEDE, CALLISTO] {
        let production = read(&view, receiver, at, id, LIGHT_TIME_ITERATIONS);
        let converged = read(&view, receiver, at, id, CONVERGED);
        let d_tau = (production.light_time_s - converged.light_time_s).abs();
        let d_pos = UniversePos::delta_m(converged.position, production.position).length();
        println!(
            "TOL71 {:?} : tau = {:.9} s, |dtau| = {d_tau:.3e} s, position {d_pos:.3e} m",
            id, converged.light_time_s
        );
        assert!(d_tau <= TOL71_TAU_S, "{id:?} : |dtau| = {d_tau}");
        assert!(d_pos <= TOL71_POSITION_M, "{id:?} : position à {d_pos} m");
        assert_eq!(production.retarded_tdb_s, at - production.light_time_s);
        worst_tau_s = worst_tau_s.max(d_tau);
        worst_m = worst_m.max(d_pos);
        // Contrôle négatif : SANS retard, l'occultant est lu à la mauvaise place.
        if id != SUN {
            let geometric = read(&view, receiver, at, id, 0);
            let shift_m = UniversePos::delta_m(converged.position, geometric.position).length();
            println!(
                "CONTROLE-NEGATIF {id:?} : sans retard, décalage de {shift_m:.1} m (TOL-71 : {TOL71_POSITION_M} m)"
            );
            assert!(
                shift_m > 100.0 * TOL71_POSITION_M,
                "{id:?} : le même test sans retard doit échouer, décalage {shift_m} m"
            );
            if id == IO {
                // Borne de phase (ombres-eclipses.md § 2, « environ 20 km » à l'ordre de grandeur) : le décalage est `|v| tau`, `v` la
                // vitesse barycentrique d'Io LUE sur l'état à `t` ; la courbure sur `tau` ~ 1,3 s est d'ordre `(omega tau)^2` ~ 10^-9.
                // Marge 1 %.
                let speed_m_per_s = norm(view.state_at(IO, at).expect("Io").local.velocity_m_per_s);
                let phase_m = speed_m_per_s * converged.light_time_s;
                println!(
                    "Io : décalage {shift_m:.1} m, |v| tau = {phase_m:.1} m (|v| = {speed_m_per_s:.1} m/s, tau = {:.4} s)",
                    converged.light_time_s
                );
                assert!(
                    (shift_m - phase_m).abs() <= 0.01 * phase_m,
                    "Io : décalage {shift_m} m contre |v| tau = {phase_m} m"
                );
            }
        }
    }
    // Le Soleil, à 5,2 au : environ 2 600 s.
    let sun = read(&view, receiver, at, SUN, LIGHT_TIME_ITERATIONS);
    assert!(
        (2.0e3..3.2e3).contains(&sun.light_time_s),
        "{}",
        sun.light_time_s
    );
    println!("TOL71 pire cas : |dtau| = {worst_tau_s:.3e} s, position {worst_m:.3e} m");
}

#[test]
fn the_retarded_read_without_delay_is_the_published_position() {
    let (_world, view) = view_at(12.0);
    let at = t(10.0);
    let receiver = position_of(&view, JUPITER, at);
    for id in [SUN, JUPITER, IO] {
        let geometric = read(&view, receiver, at, id, 0);
        assert_eq!(geometric.light_time_s, 0.0);
        assert_eq!(geometric.position, position_of(&view, id, at));
    }
    // Un récepteur au centre du corps lu : temps de lumière nul ; la vue lit le même instant.
    let own = read(&view, receiver, at, JUPITER, LIGHT_TIME_ITERATIONS);
    assert!(own.light_time_s < 1.0e-6, "{}", own.light_time_s);
    // Même résultat par la voie de production à plusieurs corps (ordre de `ids` conservé, `out` réutilisé).
    let mut out = Vec::new();
    let ids = [IO, SUN, EUROPA];
    view.retarded_positions_into(receiver, at, &ids, &mut out)
        .expect("lecture");
    assert_eq!(out.iter().map(|r| r.id).collect::<Vec<_>>(), ids);
    let again = out.clone();
    view.retarded_positions_into(receiver, at, &ids, &mut out)
        .expect("lecture");
    assert_eq!(out, again, "déterministe");
    assert_eq!(
        out[0],
        view.retarded_position(receiver, at, IO).expect("lecture")
    );
}

#[test]
fn every_pair_of_the_scene_is_measured_against_tol71() {
    let (world, view) = view_at(40.0);
    let at = t(30.0);
    let ids: Vec<ObjectId> = world.objects().iter().map(|o| o.id).collect();
    assert_eq!(ids.len(), 26, "scène de référence : 26 corps massifs");
    // Source solaire : le Soleil est le corps lu (`b`), jamais le récepteur.
    let sun_pairs = |_receiver: ObjectId, source: ObjectId| source == SUN;
    let (mut worst_all, mut worst_sun, mut worst_pair) = ((0.0_f64, 0.0_f64), 0.0_f64, (SUN, SUN));
    let mut fail_count = 0_usize;
    for receiver_id in &ids {
        let receiver = position_of(&view, *receiver_id, at);
        for id in &ids {
            if id == receiver_id {
                continue;
            }
            let production = read(&view, receiver, at, *id, LIGHT_TIME_ITERATIONS);
            let converged = read(&view, receiver, at, *id, CONVERGED);
            let d_tau = (production.light_time_s - converged.light_time_s).abs();
            let d_pos = UniversePos::delta_m(converged.position, production.position).length();
            if d_tau > worst_all.0 {
                worst_all = (d_tau, d_pos);
                worst_pair = (*receiver_id, *id);
            }
            if sun_pairs(*receiver_id, *id) {
                worst_sun = worst_sun.max(d_tau);
            }
            if d_tau > TOL71_TAU_S || d_pos > TOL71_POSITION_M {
                fail_count += 1;
            }
        }
    }
    println!(
        "TOL71 26 corps, {} paires : pire |dtau| = {:.3e} s (position {:.3e} m), récepteur/corps {:?} ; pire avec le Soleil {worst_sun:.3e} s ; paires hors TOL-71 : {fail_count}",
        ids.len() * (ids.len() - 1),
        worst_all.0,
        worst_all.1,
        worst_pair
    );
    assert!(worst_sun <= TOL71_TAU_S, "source solaire : {worst_sun} s");
    assert_eq!(
        fail_count, 0,
        "paires hors TOL-71 : pire |dtau| = {:.3e} s",
        worst_all.0
    );
}

#[test]
fn a_retarded_instant_before_the_readable_window_is_an_error() {
    let mut world = product_world(true, false, 1);
    let gm = world.objects().get(IO).expect("Io").properties[&PropertyKey::new("gm")].value_si;
    let payload = json!({ "object": IO.0, "properties": [{ "key": "gm", "value_si": 1.5 * gm, "unit": "M3PerS2" }] });
    world
        .submit(EventKind("modify-body".to_owned()), t(5.0), payload)
        .expect("événement");
    world.advance_to(t(6.0)).expect("avance");
    let view = world.publication_view().expect("vue");
    let window = view
        .earliest_readable_tdb_s()
        .expect("fenêtre après l'événement");
    assert!((window - t(5.0)).abs() < 1.0, "fenêtre : {window}");
    let receiver = position_of(&view, JUPITER, window + 10.0);
    // 10 s après `t_e`, le Soleil (2 600 s de lumière) est lu avant `t_e` : illisible.
    let err = view.retarded_position(receiver, window + 10.0, SUN);
    assert!(err.is_err(), "lecture avant la fenêtre : {err:?}");
    // Io (1,4 s) n'est pas touché une fois la fenêtre passée.
    let io = view.retarded_position(receiver, window + 10.0, IO);
    assert!(io.is_ok(), "{io:?}");
    // Un instant non fini est refusé.
    assert!(view.retarded_position(receiver, f64::NAN, IO).is_err());
    let _ = DVec3::ZERO;
}

/// Coût de la lecture retardée de toute la scène (source solaire et 25 occultants) pour un récepteur : mesure `#[ignore]`, release.
/// `cargo nextest run -p pandora-world --release --locked --run-ignored ignored-only -E 'test(ca122_retarded_read_cost)' --no-capture`
#[test]
#[ignore = "mesure : profil release, voir l'en-tête"]
fn ca122_retarded_read_cost() {
    let (world, view) = view_at(40.0);
    let at = t(30.0);
    let ids: Vec<ObjectId> = world.objects().iter().map(|o| o.id).collect();
    let receiver = position_of(&view, JUPITER, at);
    let mut out = Vec::new();
    let mut samples = Vec::new();
    for round in 0..2_020 {
        let started = std::time::Instant::now();
        view.retarded_positions_into(receiver, at, &ids, &mut out)
            .expect("lecture retardée");
        if round >= 20 {
            samples.push(started.elapsed().as_secs_f64() * 1e6);
        }
    }
    samples.sort_by(f64::total_cmp);
    println!(
        "CA122 (NON OFFICIELLE) lecture retardée de {} corps pour un récepteur : médiane {:.1} us, p99 {:.1} us",
        ids.len(),
        samples[samples.len() / 2],
        samples[samples.len() * 99 / 100]
    );
}
