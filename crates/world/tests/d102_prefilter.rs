//! D102 (diagnostic du débit 4c) : conformité du pré-filtre des recherches de contact et de Roche des membres
//! (`pandora_sim::collision::step_cannot_reach`). Sur des scénarios qui produisent de VRAIS contacts et de vraies entrées de Roche
//! entre membres, le journal d'événements (instants à l'ulp près, charges) et le hachage D7 doivent être identiques bit à bit avec
//! et sans filtre. L'interrupteur n'existe que pour ce test (`set_member_prefilter_enabled`, caché).
//!
//! | Scénario | Ce qu'il produit |
//! |---|---|
//! | Io et Europe | contact lune-lune (sphères), fusion |
//! | Titan en chute radiale | contact lune-planète sur l'ellipsoïde de Saturne |
//! | Titan sous `a_fluide`, sans contact | entrée de Roche d'un membre |
//! | Titan frôlant la surface de Saturne | périastre à 0,05 % au-dessus (puis au-dessous) du rayon de contact équatorial |
//! | une année sans événement | aucune survenue : le filtre saute toutes les recherches |

mod e12_1d_common;

use e12_1d_common::{IO, T0_TDB_S, product_world};
use pandora_events::EventKind;
use pandora_model::ObjectId;
use pandora_sim::collision::set_member_prefilter_enabled;
use pandora_sim::constants::DAY_S;
use pandora_sim::tidal::osculating_periapsis_m;
use pandora_world::World;
use serde_json::json;

const SATURN: ObjectId = ObjectId(7);
const TITAN: ObjectId = ObjectId(18);
const JUPITER: ObjectId = ObjectId(6);
const EUROPA: ObjectId = ObjectId(15);

fn t(days: f64) -> f64 {
    T0_TDB_S + days * DAY_S
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn norm(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

fn unit(a: [f64; 3]) -> [f64; 3] {
    let n = norm(a);
    a.map(|x| x / n)
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn gm(world: &World, id: ObjectId) -> f64 {
    world.objects().get(id).expect("objet").properties[&pandora_model::PropertyKey::new("gm")]
        .value_si
}

/// Journal complet et hachage : ce qui doit être identique avec et sans filtre.
fn fingerprint(world: &World) -> (Vec<(u64, String, String)>, String) {
    let log = world
        .event_log()
        .iter()
        .map(|e| {
            (
                e.epoch_tdb_s.to_bits(),
                e.kind.0.clone(),
                e.payload.to_string(),
            )
        })
        .collect();
    let hash = world
        .state_hash()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    (log, hash)
}

fn count(world: &World, kind: &str) -> usize {
    world
        .event_log()
        .iter()
        .filter(|e| e.kind.0 == kind)
        .count()
}

fn io_europa(world: &mut World) {
    let t_e = t(5.0);
    world.advance_to(t_e).expect("avance");
    let (europa, jupiter) = (
        world.local_state_of(EUROPA, t_e).expect("Europe"),
        world.local_state_of(JUPITER, t_e).expect("Jupiter"),
    );
    let outward = unit(sub(europa.position_m, jupiter.position_m));
    let position: Vec<f64> = (0..3)
        .map(|k| europa.position_m[k] + 1.0e7 * outward[k])
        .collect();
    let velocity: Vec<f64> = (0..3)
        .map(|k| europa.velocity_m_per_s[k] - 2.0e3 * outward[k])
        .collect();
    world
        .submit(
            EventKind("modify-body".to_owned()),
            t_e,
            json!({ "object": IO.0, "state": { "position_m": position, "velocity_m_per_s": velocity } }),
        )
        .expect("événement");
    world.advance_to(t(7.0)).expect("avance");
}

/// Titan reçoit à `t(5)` 3 km/s vers Saturne tournés de `alpha` rad vers l'orbite.
fn titan(world: &mut World, alpha: f64) {
    let t_e = t(5.0);
    world.advance_to(t_e).expect("avance");
    let (saturn, titan) = (
        world.local_state_of(SATURN, t_e).expect("Saturne"),
        world.local_state_of(TITAN, t_e).expect("Titan"),
    );
    let toward = unit(sub(saturn.position_m, titan.position_m));
    let side = unit(cross([0.0, 0.0, 1.0], toward));
    let velocity: Vec<f64> = (0..3)
        .map(|k| {
            saturn.velocity_m_per_s[k]
                + 3.0e3
                    * (pandora_sim::det_math::cos(alpha) * toward[k]
                        + pandora_sim::det_math::sin(alpha) * side[k])
        })
        .collect();
    world
        .submit(
            EventKind("modify-body".to_owned()),
            t_e,
            json!({ "object": TITAN.0, "state": {
                "position_m": titan.position_m, "velocity_m_per_s": velocity } }),
        )
        .expect("événement");
    world.advance_to(t(11.0)).expect("avance");
}

/// Angle de Titan pour lequel le périastre à deux corps vaut `q_m` (bissection).
fn alpha_for_periapsis(q_m: f64) -> f64 {
    let t_e = t(5.0);
    let mut world = product_world(true, false, 1);
    world.advance_to(t_e).expect("avance");
    let (saturn, titan) = (
        world.local_state_of(SATURN, t_e).expect("Saturne"),
        world.local_state_of(TITAN, t_e).expect("Titan"),
    );
    let rel = sub(titan.position_m, saturn.position_m);
    let toward = unit(rel.map(|x| -x));
    let side = unit(cross([0.0, 0.0, 1.0], toward));
    let mu = gm(&world, SATURN) + gm(&world, TITAN);
    let periapsis = |alpha: f64| {
        let v: [f64; 3] = std::array::from_fn(|k| {
            3.0e3
                * (pandora_sim::det_math::cos(alpha) * toward[k]
                    + pandora_sim::det_math::sin(alpha) * side[k])
        });
        osculating_periapsis_m(mu, rel, v)
    };
    let (mut lo, mut hi) = (0.0, 1.5);
    assert!(periapsis(lo) < q_m && periapsis(hi) > q_m, "encadrement");
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if periapsis(mid) < q_m {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// Ellipsoïde, pôle et rayon de Titan pour mesurer l'écart à la surface de Saturne.
fn saturn_shape() -> (pandora_sim::ellipsoid::Ellipsoid, pandora_sim::IauPole, f64) {
    let (_, ds) = e12_1d_common::real();
    let context = pandora_world::solar_systems::systems_context(&ds)
        .expect("contexte")
        .expect("systèmes");
    let def = context
        .defs
        .iter()
        .find(|d| d.planet == SATURN)
        .expect("système de Saturne");
    let (a, c) = def.equatorial_polar_m.expect("ellipsoïde");
    let index = def.members.iter().position(|m| *m == TITAN).expect("Titan");
    (
        pandora_sim::ellipsoid::Ellipsoid::new(a, c).expect("ellipsoïde"),
        def.pole.clone(),
        def.member_radius_m[index],
    )
}

/// Écart du centre de Titan à la surface de Saturne moins le rayon de Titan (m) à l'instant `at`, `None` si Titan n'existe plus.
fn titan_gap_m(world: &World, at: f64) -> Option<f64> {
    let (ellipsoid, pole, radius) = saturn_shape();
    let (saturn, titan) = (
        world.local_state_of(SATURN, at)?,
        world.local_state_of(TITAN, at)?,
    );
    let rel = sub(titan.position_m, saturn.position_m);
    Some(ellipsoid.signed_distance_icrf(rel, pole.direction_at(at)) - radius)
}

/// Plus petit écart de Titan à la surface de Saturne sur `[t(5), t(11)]` (balayage de 1 800 s, puis de 5 s autour du minimum) ;
/// `None` si Titan disparaît (impact). Le monde est rejoué pour le balayage fin.
fn min_titan_gap_m(world: &mut World) -> Option<f64> {
    let mut best = (f64::INFINITY, t(5.0) + 2.0);
    let mut at = t(5.0) + 2.0;
    world.rewind_to(t(5.0) + 1.0).expect("retour");
    while at <= t(11.0) {
        world.advance_to(at).expect("avance");
        let gap = titan_gap_m(world, at)?;
        if gap < best.0 {
            best = (gap, at);
        }
        at += 1_800.0;
    }
    let mut fine = f64::INFINITY;
    let start = (best.1 - 3_600.0).max(t(5.0) + 2.0);
    world.rewind_to(t(5.0) + 1.0).expect("retour");
    world.advance_to(start).expect("avance");
    let mut at = start;
    while at <= best.1 + 3_600.0 {
        world.advance_to(at).expect("avance");
        fine = fine.min(titan_gap_m(world, at)?);
        at += 5.0;
    }
    Some(fine)
}

/// Angle de Titan qui sépare l'impact du survol : bissection sur l'issue réelle (impact ou non) du monde du produit, jusqu'à 1e-8 rad
/// (environ 1 m de périastre). Rend `(angle avec impact, angle sans impact)`.
fn impact_edge_alphas() -> (f64, f64) {
    let (mut hit, mut miss) = (alpha_for_periapsis(6.30e7), alpha_for_periapsis(6.40e7));
    for _ in 0..20 {
        let mid = 0.5 * (hit + miss);
        let mut world = product_world(true, false, 2);
        titan(&mut world, mid);
        if count(&world, "impact") == 1 {
            hit = mid;
        } else {
            miss = mid;
        }
    }
    (hit, miss)
}

/// Recalcule les deux angles de frôlement ci-dessous (`cargo nextest run ... --run-ignored ignored-only -E 'test(recompute)'`) : à
/// refaire si les données de la scène changent.
#[test]
#[ignore = "recalcul des angles de frôlement (environ une minute)"]
fn recompute_the_grazing_angles() {
    let (hit, miss) = impact_edge_alphas();
    println!(
        "const GRAZE_BELOW_ALPHA: f64 = {:.10};\nconst GRAZE_ABOVE_ALPHA: f64 = {:.10};",
        hit - 1.0e-7,
        miss + 1.0e-7
    );
}

/// Angles de Titan (`titan`) qui encadrent l'impact sur Saturne à 30 m près : issus de `recompute_the_grazing_angles`
/// (le bord est à `0,619000504` depuis que Titan, rompu, dissout le système de Saturne ; ± 1e-7 rad vaut environ ± 30 m). Le test vérifie leur effet (impact ou écart mesuré).
const GRAZE_BELOW_ALPHA: f64 = 0.6190004012;
const GRAZE_ABOVE_ALPHA: f64 = 0.6190006063;

/// Un scénario : son nom, son déroulement, et les types d'événements attendus au journal, dans l'ordre.
type Scenario<'a> = (&'a str, Box<dyn Fn(&mut World) + 'a>, Vec<&'a str>);

fn kinds(world: &World) -> Vec<String> {
    world.event_log().iter().map(|e| e.kind.0.clone()).collect()
}

#[test]
fn the_prefilter_gives_the_same_events_and_hashes_on_real_contacts_and_roche_entries() {
    let roche = alpha_for_periapsis(8.5e7);
    let scenarios: Vec<Scenario> = vec![
        (
            "Io-Europe",
            Box::new(io_europa),
            vec!["modify-body", "impact"],
        ),
        (
            "Titan radial",
            Box::new(|w| titan(w, 0.0)),
            vec!["modify-body", "impact", "dissolve-subsystem"],
        ),
        (
            "Titan Roche",
            Box::new(move |w| titan(w, roche)),
            vec!["modify-body", "disruption", "dissolve-subsystem"],
        ),
        (
            "Titan frôle au-dessus (écart minimal d'environ 30 m, voir le test suivant)",
            Box::new(|w| titan(w, GRAZE_ABOVE_ALPHA)),
            vec!["modify-body", "disruption", "dissolve-subsystem"],
        ),
        (
            "Titan frôle au-dessous (touche, voir le test suivant)",
            Box::new(|w| titan(w, GRAZE_BELOW_ALPHA)),
            vec!["modify-body", "disruption", "dissolve-subsystem", "impact"],
        ),
        (
            "une année calme",
            Box::new(|w| {
                w.advance_to(t(0.0) + 365.25 * DAY_S).expect("avance");
            }),
            vec![],
        ),
    ];
    for (name, run, expected) in &scenarios {
        let mut prints = Vec::new();
        for filter in [true, false] {
            set_member_prefilter_enabled(filter);
            let mut world = product_world(true, false, 2);
            run(&mut world);
            set_member_prefilter_enabled(true);
            assert_eq!(&kinds(&world), expected, "{name} : événements attendus");
            prints.push(fingerprint(&world));
        }
        assert_eq!(
            prints[0], prints[1],
            "{name} : journal ou hachage différent avec et sans filtre"
        );
        println!("{name} : identique ; événements = {:?}", expected);
    }
}

/// La distance minimale réellement atteinte par Titan : le frôlement « au-dessus » passe à moins de 100 m au-dessus de la surface de
/// Saturne (rayon de Titan compris) sans contact ; le frôlement « au-dessous » touche, et l'écart un ulp avant l'impact est nul
/// (au mètre près).
#[test]
fn the_two_grazing_scenarios_really_graze_the_surface_of_saturn() {
    let mut above = product_world(true, false, 2);
    titan(&mut above, GRAZE_ABOVE_ALPHA);
    assert_eq!(count(&above, "impact"), 0);
    let gap = min_titan_gap_m(&mut above).expect("Titan survit");
    println!("frôlement au-dessus : écart minimal = {gap:.2} m");
    assert!(gap > 0.0 && gap < 100.0, "écart minimal : {gap} m");

    let mut below = product_world(true, false, 2);
    titan(&mut below, GRAZE_BELOW_ALPHA);
    let t_c = below
        .event_log()
        .iter()
        .find(|e| e.kind.0 == "impact")
        .expect("impact")
        .epoch_tdb_s;
    below.rewind_to(t(5.0) + 1.0).expect("retour");
    below.advance_to(t_c.next_down()).expect("avance");
    let before = titan_gap_m(&below, t_c.next_down()).expect("Titan avant l'impact");
    println!("frôlement au-dessous : écart un ulp avant l'impact = {before:.4} m");
    assert!(before.abs() <= 1.0, "écart avant l'impact : {before} m");
}
