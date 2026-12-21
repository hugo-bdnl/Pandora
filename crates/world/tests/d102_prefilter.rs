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

type Scenario<'a> = (&'a str, Box<dyn Fn(&mut World) + 'a>);

#[test]
fn the_prefilter_gives_the_same_events_and_hashes_on_real_contacts_and_roche_entries() {
    // Rayon de contact de Titan sur l'équateur de Saturne : 60 268 km + 2 575 km (le contact sur l'ellipsoïde est plus bas aux
    // latitudes élevées ; les frôlements ci-dessous encadrent le périastre sans prétendre viser l'équateur).
    let graze_above = alpha_for_periapsis(6.2843e7 * 1.0005);
    let graze_below = alpha_for_periapsis(6.2843e7 * 0.9995);
    let roche = alpha_for_periapsis(8.5e7);
    let scenarios: Vec<Scenario> = vec![
        ("Io-Europe", Box::new(io_europa)),
        ("Titan radial", Box::new(|w| titan(w, 0.0))),
        ("Titan Roche", Box::new(move |w| titan(w, roche))),
        (
            "Titan frôle au-dessus",
            Box::new(move |w| titan(w, graze_above)),
        ),
        (
            "Titan frôle au-dessous",
            Box::new(move |w| titan(w, graze_below)),
        ),
        (
            "une année calme",
            Box::new(|w| {
                w.advance_to(t(0.0) + 365.25 * DAY_S).expect("avance");
            }),
        ),
    ];
    let (mut impacts, mut warnings) = (0, 0);
    for (name, run) in &scenarios {
        let mut prints = Vec::new();
        for filter in [true, false] {
            set_member_prefilter_enabled(filter);
            let mut world = product_world(true, false, 2);
            run(&mut world);
            set_member_prefilter_enabled(true);
            if filter {
                impacts += count(&world, "impact");
                warnings += count(&world, "tidal-warning");
            }
            prints.push(fingerprint(&world));
        }
        assert_eq!(
            prints[0], prints[1],
            "{name} : journal ou hachage différent avec et sans filtre"
        );
        println!("{name} : identique ; événements = {}", prints[0].0.len());
    }
    // Le test ne dit quelque chose que si les scénarios produisent de vraies survenues.
    assert!(impacts >= 2, "contacts réels : {impacts}");
    assert!(warnings >= 1, "entrées de Roche réelles : {warnings}");
}
