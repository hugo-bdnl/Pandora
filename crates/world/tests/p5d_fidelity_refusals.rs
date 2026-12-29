//! Lot P5d, étape S3 (suite de `p5d_fidelity.rs`) : refus de `set-fidelity` (critère 8), région N-corps reconstruite
//! (`t_g = t_e`, règle D61), avertissement « non modélisé » et mesure indicative (critère 9).
//!
//! | Test | Critère (plan § S3) |
//! |---|---|
//! | `c8_every_refusal_is_skipped_with_a_named_reason_and_leaves_the_hash_unchanged` | 8 |
//! | `c8_an_overlap_on_the_way_to_nbody_is_applied_and_becomes_an_impact_at_te` | 8, C10 (lot P6c2) : recouvrement = impact à `t_e` |
//! | `c8_a_set_fidelity_with_other_changes_is_refused_as_a_whole` | 8 (`SetFidelity` accompagné d'autres changements) |
//! | `a_rebuilt_nbody_region_is_the_standalone_one_with_te_as_grid_origin_and_the_d61_dt_max` | décision S3 (`t_g = t_e`, D61) |
//! | `the_report_warns_when_the_level_is_not_modelled` | `event-warning-fidelity-not-modelled` |
//! | `c9_wall_time_of_each_transition_on_the_full_set` (ignoré) | 9 (indicatif) |

mod p5a_common;
mod p5d_fidelity_common;
mod support;

use p5a_common::{Fixture, config, default_policy, t, tm_ids};
use p5d_fidelity_common::*;
use pandora_data::testmasses::{TestMassSet, load_index_of};
use pandora_events::EventOrigin;
use pandora_model::galactic::solar_system_origin;
use pandora_model::{DynamicsRole, EventId, Fidelity, ObjectId, ObjectStore, RegionId};
use pandora_sim::constants::{DAY_S, DEFAULT_EPS};
use pandora_sim::{ForceKernel, ForceModel, Ias15, Ias15Config, test_mass_dt_max_s};
use pandora_world::region::nbody::default_step_params;
use pandora_world::region::{NBodyRegion, RegionPropagator};
use pandora_world::world::RegionBody;
use pandora_world::{EventStatus, SolarBuild, World};
use serde_json::json;
use std::sync::Arc;
use std::time::Instant;
use support::{object, state};

// ---------------------------------------------------------------------------------------------------- critère 8

/// Monde avec l'événement refusé et monde témoin sans lui : `Skipped` avec `key`, hachage et niveaux inchangés.
fn assert_refused(label: &str, make: &dyn Fn() -> World, region: u32, level: Fidelity, key: &str) {
    let mut with = make();
    let e = submit_level(&mut with, region, level, 2.0e6);
    let mut plain = make();
    with.advance_to(5.0e6).unwrap();
    plain.advance_to(5.0e6).unwrap();
    let EventStatus::Skipped(reason) = status(&with, e) else {
        panic!("{label} : ignoré attendu, {:?}", status(&with, e));
    };
    assert_eq!(reason.key, key, "{label} : motif {:?}", reason.args);
    assert!(
        !reason.args.is_empty() || key == "world-fidelity-not-alone",
        "{label} : le motif nomme sa cible"
    );
    assert_eq!(with.state_hash(), plain.state_hash(), "{label} : hachage");
    assert_eq!(with.regions(), plain.regions(), "{label} : régions");
    assert_eq!(
        with.event_log().len(),
        1,
        "{label} : l'événement reste au journal"
    );
}

fn frozen_fictitious(edit: impl Fn(&mut Sys)) -> impl Fn() -> World {
    move || {
        let mut fict = fictitious();
        edit(&mut fict);
        world_of(
            &[(&solar_like(), Fidelity::NBody), (&fict, Fidelity::Frozen)],
            2,
        )
    }
}

#[test]
fn c8_every_refusal_is_skipped_with_a_named_reason_and_leaves_the_hash_unchanged() {
    let (solar, fict) = (solar_like(), fictitious());
    let nbody = || world_of(&[(&solar, Fidelity::NBody), (&fict, Fidelity::NBody)], 2);
    // Région inconnue ; niveau déjà en vigueur.
    assert_refused(
        "région inconnue",
        &nbody,
        9,
        Fidelity::Frozen,
        "world-fidelity-unknown-region",
    );
    assert_refused(
        "niveau inchangé",
        &nbody,
        1,
        Fidelity::NBody,
        "world-fidelity-unchanged",
    );
    // Orbite non représentable vers l'analytique : tout l'événement est refusé, depuis un N-corps comme depuis un figé.
    let escaping = |s: &mut Sys| {
        // Rectiligne et non liée par rapport au primaire : ni ellipse ni hyperbole.
        let primary = s.bodies[0].state;
        let last = s.bodies.last_mut().expect("masse-test");
        last.state = primary;
        last.state.position_m[0] += 3.0e11;
        last.state.velocity_m_per_s[0] += 3.0e5;
    };
    assert_refused(
        "non lié depuis figé",
        &frozen_fictitious(escaping),
        1,
        Fidelity::Analytic,
        "world-fidelity-unbound-orbit",
    );
    // Depuis N-corps, une fuite hyperbolique est portée par la région analytique.
    let mut escapee = fictitious();
    let last = escapee.bodies.last_mut().expect("masse-test");
    last.state.velocity_m_per_s = [0.0, 3.0e5, 0.0];
    last.state.position_m = [3.0e11, 0.0, 0.0];
    let mut w = world_of(&[(&solar, Fidelity::NBody), (&escapee, Fidelity::NBody)], 2);
    let e = submit_level(&mut w, 1, Fidelity::Analytic, 2.0e6);
    w.advance_to(5.0e6).unwrap();
    assert_eq!(status(&w, e), EventStatus::Applied, "hyperbole acceptée");

    // Vers l'analytique sans primaire.
    assert_refused(
        "sans primaire",
        &frozen_fictitious(|s| s.primary = None),
        1,
        Fidelity::Analytic,
        "world-fidelity-no-primary",
    );
    // Vers N-corps : primaire hors de l'indice 0, sans corps massif, objet statique (le recouvrement n'est plus refusé :
    // `c8_an_overlap_on_the_way_to_nbody_is_applied_and_becomes_an_impact_at_te`).
    assert_refused(
        "primaire hors de l'indice 0",
        &frozen_fictitious(|s| s.bodies.swap(0, 1)),
        1,
        Fidelity::NBody,
        "world-fidelity-primary-not-first",
    );
    let only_specks = |s: &mut Sys| {
        s.bodies.retain(|b| b.role == DynamicsRole::TestMass);
        s.objects.retain(|o| o.category.0 == "speck");
        s.primary = None;
    };
    assert_refused(
        "sans corps massif",
        &frozen_fictitious(only_specks),
        1,
        Fidelity::NBody,
        "world-fidelity-no-massive-body",
    );
    let with_static = |s: &mut Sys| {
        s.bodies.push(RegionBody {
            id: ObjectId(150),
            role: DynamicsRole::Static,
            state: state([5.0e11, 0.0, 0.0], [0.0; 3]),
            gm_m3_per_s2: 0.0,
            radius_m: 0.0,
        });
        s.objects.push(object(150, "monolith", "m", 1, 0.0, 0.0));
    };
    assert_refused(
        "objet statique",
        &frozen_fictitious(with_static),
        1,
        Fidelity::NBody,
        "world-fidelity-static-object",
    );
}

/// C10, lot P6c2 : un recouvrement au retour en N-corps n'est plus refusé (`world-event-overlap` levé, décision O-2) : le
/// changement de niveau est appliqué, et le contact à `t_e` devient un impact de simulation, appliqué après lui.
#[test]
fn c8_an_overlap_on_the_way_to_nbody_is_applied_and_becomes_an_impact_at_te() {
    let planet_in_star = |s: &mut Sys| s.bodies[1].state.position_m = [1.0e8, 0.0, 0.0];
    let speck_in_planet = |s: &mut Sys| {
        let p = s.bodies[1].state.position_m;
        s.bodies[2].state.position_m = [p[0] + 1.0e6, p[1], p[2]];
    };
    // (étiquette, édition, survivant, absorbé) : étoile = 100, planète = 101, première masse-test = 110.
    type Edit<'a> = (&'a str, &'a dyn Fn(&mut Sys), u64, u64);
    let cases: [Edit; 2] = [
        ("planète dans l'étoile", &planet_in_star, 100, 101),
        ("masse-test dans la planète", &speck_in_planet, 101, 110),
    ];
    for (label, edit, survivor, absorbed) in cases {
        let mut w = frozen_fictitious(edit)();
        let e = submit_level(&mut w, 1, Fidelity::NBody, 2.0e6);
        w.advance_to(5.0e6).unwrap();
        assert_eq!(status(&w, e), EventStatus::Applied, "{label}");
        assert_eq!(w.regions()[1].fidelity, Fidelity::NBody, "{label}");
        let impacts: Vec<_> = w
            .event_log()
            .iter()
            .filter(|x| x.origin == EventOrigin::Simulation)
            .collect();
        assert_eq!(impacts.len(), 1, "{label} : un impact, {impacts:?}");
        let impact = impacts[0];
        assert_eq!(impact.kind.0, "impact", "{label}");
        assert_eq!(impact.epoch_tdb_s, 2.0e6, "{label} : époque = t_e");
        assert_eq!(impact.payload["target"], survivor, "{label} : survivant");
        assert_eq!(impact.payload["projectile"], absorbed, "{label} : absorbé");
        assert_eq!(status(&w, impact.id), EventStatus::Applied, "{label}");
        assert!(w.objects().get(ObjectId(absorbed)).is_none(), "{label}");
    }
}

#[test]
fn c8_a_set_fidelity_with_other_changes_is_refused_as_a_whole() {
    let fx = Fixture::load();
    for list in [
        &["set_fidelity", "tm_set_state"][..],
        &["tm_set_state", "set_fidelity"],
        &["set_fidelity", "set_fidelity"],
    ] {
        let mut w = p5a_common::new_world(&fx, 2, default_policy());
        let tm = tm_ids(&w);
        let e = w
            .submit(
                kind("fake-changes"),
                t(10.0),
                json!({ "tm": tm[0].0, "state": p5a_common::state_json(0.0), "list": list }),
            )
            .unwrap();
        let mut plain = p5a_common::new_world(&fx, 2, default_policy());
        w.advance_to(t(30.0)).unwrap();
        plain.advance_to(t(30.0)).unwrap();
        let EventStatus::Skipped(reason) = status(&w, e) else {
            panic!("{list:?} : ignoré attendu");
        };
        assert_eq!(reason.key, "world-fidelity-not-alone", "{list:?}");
        assert_eq!(
            w.state_hash(),
            plain.state_hash(),
            "{list:?} : monde intact"
        );
        assert_eq!(w.regions()[0].fidelity, Fidelity::NBody);
    }
}

// ------------------------------------------------------------------------- région reconstruite, rapport

#[test]
fn a_rebuilt_nbody_region_is_the_standalone_one_with_te_as_grid_origin_and_the_d61_dt_max() {
    // Une planète à 20 % de l'étoile : la règle D61 donne un `dt_max` sous 32 j (sinon le test ne discrimine rien).
    let fict = fictitious_with(2.4e19);
    let (t_frozen, t_nbody, horizon) = (2.0e6, 4.0e6, 1.0e7);
    let mut w = world_of(&[(&fict, Fidelity::NBody)], 2);
    submit_level(&mut w, 1, Fidelity::Frozen, t_frozen);
    submit_level(&mut w, 1, Fidelity::NBody, t_nbody);
    w.advance_to(t_nbody).unwrap();
    // Région autonome : coupe exacte à `t_frozen`, puis N-corps neuf à `t_nbody` (t0 = t_g = t_nbody) avec la règle D61.
    let mut first = standalone_nbody(&build_of(&fict));
    first.advance_to(t_frozen).unwrap();
    let frozen_states = first.exact_states_at(t_frozen).unwrap();
    let mut build = build_of(&fict);
    build.t0_tdb_s = t_nbody;
    build.grid_epoch_tdb_s = t_nbody;
    for (b, s) in build.bodies.iter_mut().zip(&frozen_states) {
        b.state = *s;
    }
    let massive: Vec<pandora_sim::BodyState> = build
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
    let rule = test_mass_dt_max_s(&massive, Some(0));
    assert!(rule < 32.0 * DAY_S, "règle D61 : {} j", rule / DAY_S);
    let mut params = default_step_params(t_nbody, DEFAULT_EPS);
    params.dt_max_test_mass_s = rule;
    let make = |params| {
        NBodyRegion::new(
            &build,
            Ias15::new(Ias15Config::default()).unwrap(),
            ForceModel {
                kernel: ForceKernel::Pairwise,
                solar_1pn: true,
            },
            params,
            1,
        )
        .unwrap()
    };
    // Le hachage de région (paramètres de pas compris : `dt_max`) est celui de la région autonome, et pas celui d'une
    // région au `dt_max` par défaut : la règle D61 est bien appliquée.
    let hash_in_a_world = |region: NBodyRegion<Ias15>| {
        let mut s = slot(&fict, Fidelity::NBody);
        s.propagator = Box::new(region);
        let categories = test_registry();
        let store = fict
            .objects
            .iter()
            .cloned()
            .fold(ObjectStore::empty(), |st, o| {
                st.with_object(o, &categories).expect("objet")
            });
        World::from_parts(
            categories,
            store,
            vec![s],
            t_nbody,
            config(2, default_policy()),
        )
        .expect("monde")
        .region_hash(RegionId(1))
        .expect("région")
    };
    assert_eq!(
        w.region_hash(RegionId(1)).unwrap(),
        hash_in_a_world(make(params.clone()))
    );
    assert_ne!(
        w.region_hash(RegionId(1)).unwrap(),
        hash_in_a_world(make(default_step_params(t_nbody, DEFAULT_EPS))),
        "le `dt_max` par défaut de 32 j n'est pas celui de la règle"
    );
    // Et la suite est la même, bit à bit.
    let mut expected = make(params);
    expected.advance_to(t_nbody + horizon).unwrap();
    w.advance_to(t_nbody + horizon).unwrap();
    for (local, body) in fict.bodies.iter().enumerate() {
        let got = w.local_state_of(body.id, t_nbody + horizon).unwrap();
        let want = expected.state(local, t_nbody + horizon).unwrap();
        assert_eq!(bits(&got), bits(&want), "objet {}", body.id.0);
    }
}

#[test]
fn the_report_warns_when_the_level_is_not_modelled() {
    let (solar, fict) = (solar_like(), fictitious());
    for (from, to, warns) in [
        (Fidelity::NBody, Fidelity::Analytic, true),
        (Fidelity::NBody, Fidelity::Frozen, true),
        (Fidelity::Analytic, Fidelity::Frozen, true),
        (Fidelity::Analytic, Fidelity::NBody, false),
        (Fidelity::Frozen, Fidelity::NBody, false),
    ] {
        let mut w = world_of(&[(&solar, Fidelity::NBody), (&fict, from)], 2);
        let e = submit_level(&mut w, 1, to, 3.0e6);
        let report = w.advance_to(4.0e6).unwrap();
        assert_eq!(report.applied, [e], "{from:?} -> {to:?}");
        let warnings: Vec<&str> = report
            .reports
            .iter()
            .flat_map(|(_, r)| r.warnings.iter().map(|k| k.0.as_ref()))
            .collect();
        assert_eq!(
            warnings.contains(&NOT_MODELLED),
            warns,
            "{from:?} -> {to:?} : {warnings:?}"
        );
    }
}

// ---------------------------------------------------------------------------------------------------- critère 9

/// Indicatif : durée murale de chaque transition sur le jeu complet (10 000 masses-tests) et orbites non liées.
/// `cargo test -p pandora-world --locked --release --test p5d_fidelity -- --ignored --nocapture`
#[test]
#[ignore = "mesure indicative sur le jeu complet data/testmasses/full/, voir l'en-tête du fichier"]
fn c9_wall_time_of_each_transition_on_the_full_set() {
    let fx = Fixture::load();
    let index = Arc::new(
        load_index_of(&fx.root, &fx.ds.sources, TestMassSet::Full).expect("index du jeu complet"),
    );
    assert_eq!(index.entries.len(), 10_000);
    let at = pandora_data::calendar::jan_1_tdb_s(2000);
    let build = SolarBuild {
        root: &fx.root,
        ds: &fx.ds,
        test_masses: Some(Arc::clone(&index)),
        origin: solar_system_origin(),
        cfg: config(6, default_policy()),
    };
    let make = || {
        World::new_solar(
            Arc::new(pandora_content::builtin().expect("registres")),
            &build,
            at,
            &mut |_| {},
        )
        .expect("monde")
    };
    let day = |d: f64| at + d * DAY_S;
    let mut w = make();
    w.advance_to(day(10.0)).unwrap();
    for (label, level, at_day) in [
        ("N-corps -> analytique", Fidelity::Analytic, 20.0),
        ("analytique -> figé", Fidelity::Frozen, 30.0),
        ("figé -> N-corps", Fidelity::NBody, 40.0),
        ("N-corps -> figé", Fidelity::Frozen, 50.0),
        ("figé -> analytique", Fidelity::Analytic, 60.0),
        ("analytique -> N-corps", Fidelity::NBody, 70.0),
    ] {
        let e = submit_level(&mut w, 0, level, day(at_day));
        w.advance_to(day(at_day - 0.5)).unwrap();
        let begun = Instant::now();
        let report = w.advance_to(day(at_day)).unwrap();
        let wall = begun.elapsed().as_secs_f64();
        let outcome = match status(&w, e) {
            EventStatus::Applied => "appliqué".to_owned(),
            EventStatus::Skipped(r) => format!("ignoré : {} {:?}", r.key, r.args),
            EventStatus::Pending => "en attente".to_owned(),
        };
        println!(
            "{label} : {wall:.3} s ({outcome}) ; rapport : {} avertissement(s)",
            report.reports.len()
        );
    }
    // Rejeu d'un `Cancel` à travers un changement de type : coût d'un retour au snapshot « événement ».
    let begun = Instant::now();
    let applied: Vec<EventId> = w.event_log().iter().map(|e| e.id).collect();
    w.cancel(applied[0]).unwrap();
    println!(
        "Cancel de la première transition (+ rejeu jusqu'à +70 j) : {:.3} s",
        begun.elapsed().as_secs_f64()
    );
    // Orbites non liées du jeu complet à la date de départ (elles font refuser le passage en analytique).
    let mut w = make();
    let report = {
        let e = submit_level(&mut w, 0, Fidelity::Analytic, at + DAY_S);
        w.advance_to(at + 2.0 * DAY_S).unwrap();
        (e, status(&w, e))
    };
    println!(
        "jeu complet, N-corps -> analytique à T0 + 1 j : {:?}",
        report.1
    );
}
