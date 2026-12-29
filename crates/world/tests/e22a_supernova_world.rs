//! Lot A4a d'E2.2a sur le monde du produit : CA-240, CA-244 (données), CA-245 et les pièges des changements de niveau, du
//! retour arrière, du Soleil primaire, des systèmes isolés et des événements ignorés.

mod e21_common;
mod p8b_common;

use e21_common::{AU, MEARTH_KG, elements, orbital, with};
use p8b_common::{Env, import, kind, registries, t0, through_file};
use pandora_content::events::supernova::{Record, forecast};
use pandora_coords::UniversePos;
use pandora_events::{EventContext, Motion, Report, StateLookup, Temperature, Verdict};
use pandora_model::emission::EmissionModel;
use pandora_model::{EventId, Object, ObjectId, Region, RegionId, StateVector};
use pandora_scenario::Settings;
use pandora_scenario::save::SaveFile;
use pandora_sim::constants::{DAY_S, GM_SUN_NOMINAL_M3_PER_S2 as GM_SUN};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{AdvanceReport, EventStatus, GameMeta, World};
use serde_json::{Value, json};

const SUN: u64 = 0;
const EARTH: u64 = 3;

fn te() -> f64 {
    t0() + DAY_S
}

fn later(days: f64) -> f64 {
    t0() + days * DAY_S
}

fn submit(w: &mut World, k: &str, t: f64, payload: Value) -> EventId {
    w.submit(kind(k), t, payload)
        .unwrap_or_else(|e| panic!("saisie {k} : {e:?}"))
}

fn run(w: &mut World, k: &str, t: f64, payload: Value) -> (EventId, AdvanceReport) {
    let id = submit(w, k, t, payload);
    let out = w.advance_to(t.max(w.time_tdb_s())).expect("avance");
    assert_eq!(
        w.event_status(id),
        Some(EventStatus::Applied),
        "{k} : {:?}",
        out.skipped
    );
    (id, out)
}

/// L'explosion suit d'une heure : les événements de simulation que la masse ajoutée provoque à `te()` sont passés.
fn te_sn() -> f64 {
    te() + 3600.0
}

/// Le Soleil porté à `solar` M☉ à `te()`, puis explosé à `te_sn()`.
fn explode_sun(w: &mut World, solar: f64, payload: Value) -> (EventId, AdvanceReport) {
    if solar != 1.0 {
        run(
            w,
            "modify-body",
            te(),
            json!({ "object": SUN,
                    "properties": [ { "key": "gm", "value_si": solar * GM_SUN, "unit": "M3PerS2" } ] }),
        );
    }
    run(
        w,
        "supernova",
        te_sn(),
        with(json!({ "object": SUN, "seed": 5 }), payload),
    )
}

fn payload_of(w: &World, id: EventId) -> Value {
    w.event_log().get(id).expect("événement").payload.clone()
}

fn record_of(w: &World, id: EventId) -> Record {
    serde_json::from_value(payload_of(w, id)["record"].clone()).expect("record")
}

fn report_of(out: &AdvanceReport, id: EventId) -> &Report {
    &out.reports
        .iter()
        .find(|(e, _)| *e == id)
        .expect("rapport")
        .1
}

fn state(w: &World, id: u64) -> StateVector {
    w.local_state_of(ObjectId(id), w.time_tdb_s())
        .expect("état")
}

fn object(w: &World, id: u64) -> &Object {
    w.objects().get(ObjectId(id)).expect("objet")
}

fn category(w: &World, id: u64) -> String {
    object(w, id).category.0.clone()
}

fn emitters(w: &World) -> usize {
    w.objects()
        .iter()
        .filter(|o| EmissionModel::of(o).is_some())
        .count()
}

fn game_meta() -> GameMeta {
    GameMeta {
        app_version: "0.0.0-test".to_owned(),
        build_id: "test-build".to_owned(),
        settings: Settings {
            solar_1pn: true,
            warp_s_per_s: 86_400.0,
            paused: true,
        },
        view: None,
    }
}

fn reload(env: &Env, w: &World, threads: usize) -> World {
    let file: SaveFile = w.to_game(&game_meta()).expect("partie");
    let build = env.build(threads, SnapshotPolicy::default());
    let known = ["provenance-reason-star-mass-out-of-range"];
    World::from_game(registries(), &build, &file, &known)
        .expect("rechargement")
        .0
}

/// Enregistre, relit, avance les deux mondes de 10 jours : mêmes bits, journal de même.
fn save_then_continue(env: &Env, w: &mut World, label: &str) {
    let mut loaded = reload(env, w, 6);
    let next = w.time_tdb_s() + 10.0 * DAY_S;
    w.advance_to(next).expect("suite");
    loaded.advance_to(next).expect("suite du relu");
    assert_eq!(loaded.state_hash(), w.state_hash(), "{label}");
    let payloads =
        |w: &World| -> Vec<Value> { w.event_log().iter().map(|e| e.payload.clone()).collect() };
    assert_eq!(payloads(&loaded), payloads(w), "{label}");
}

#[test]
fn ca245_the_record_is_the_state_just_before_and_replay_cancel_export_keep_the_bits() {
    let env = Env::load();
    let mut witness = env.world(2);
    run(
        &mut witness,
        "modify-body",
        te(),
        json!({ "object": SUN,
                "properties": [ { "key": "gm", "value_si": 15.0 * GM_SUN, "unit": "M3PerS2" } ] }),
    );
    witness.advance_to(te_sn()).expect("avance");
    let mut w = env.world(2);
    let (id, out) = explode_sun(&mut w, 15.0, json!({}));
    let record = record_of(&w, id);
    let sun = state(&witness, SUN);
    assert_eq!(record.position_before_m, sun.position_m);
    assert_eq!(record.velocity_before_m_per_s, sun.velocity_m_per_s);
    assert_eq!(
        record.radius_before_m,
        object(&witness, SUN).properties[&pandora_model::PropertyKey::new("radius")].value_si
    );
    assert_eq!(record.mu_before_m3_per_s2, 15.0 * GM_SUN);
    assert!((record.ejected_mu_m3_per_s2 / GM_SUN - 13.556_472).abs() < 1.0e-6);
    assert_eq!(record.hydrogen_envelope_mu_m3_per_s2, None);
    // Le témoin coupe au même instant sans rien déplacer (rayon seul) : seule la vitesse de l'étoile diffère, de
    // l'impulsion écrite, ajoutée à l'état exact, bit pour bit.
    run(
        &mut witness,
        "modify-body",
        te_sn(),
        json!({ "object": SUN,
                "properties": [ { "key": "radius", "value_si": 7.0e8, "unit": "M" } ] }),
    );
    let cut = state(&witness, SUN);
    let kick = &payload_of(&w, id)["kick"];
    let speed = kick["speed_m_per_s"].as_f64().expect("vitesse");
    let now = state(&w, SUN);
    assert_eq!(now.position_m, cut.position_m);
    for k in 0..3 {
        let dv = speed * kick["direction"][k].as_f64().expect("direction");
        assert_eq!(
            now.velocity_m_per_s[k].to_bits(),
            (cut.velocity_m_per_s[k] + dv).to_bits()
        );
    }
    for body in w.objects().iter().filter(|o| o.id.0 != SUN) {
        let (a, b) = (state(&w, body.id.0), state(&witness, body.id.0));
        assert_eq!(a, b, "{} inchangé au bit près", body.name);
    }
    witness
        .cancel(
            witness
                .event_log()
                .iter()
                .filter(|e| e.kind.0 == "modify-body")
                .last()
                .expect("coupe")
                .id,
        )
        .expect("retrait de la coupe");
    assert_eq!(category(&w, SUN), "neutron_star");
    assert_eq!(
        object(&w, SUN).horizons_id.as_deref(),
        Some("10"),
        "même identité"
    );
    assert!(
        report_of(&out, id)
            .warnings
            .iter()
            .any(|m| m.0 == "event-warning-supernova-estimates")
    );
    save_then_continue(
        &env,
        &mut w,
        "Soleil devenu étoile à neutrons, lunes vivantes",
    );

    let after = later(60.0);
    w.advance_to(after).expect("suite");
    let hash = w.state_hash();
    let payload = payload_of(&w, id);
    // Retour avant puis rejeu : mêmes bits, mêmes données, aucun nouveau tirage.
    w.rewind_to(t0() + 3600.0).expect("retour");
    assert_eq!(category(&w, SUN), "star");
    w.advance_to(after).expect("rejeu");
    assert_eq!(w.state_hash(), hash);
    assert_eq!(payload_of(&w, id), payload);
    // Export en scénario puis import : mêmes bits.
    let (scenario, _) = through_file(&w, after, "supernova");
    let (mut imported, _) = import(&env, &scenario, 6);
    imported.advance_to(after).expect("import");
    assert_eq!(imported.state_hash(), hash);
    assert_eq!(payload_of(&imported, id)["kick"], payload["kick"]);
    // Annulation : bit-identique au monde sans l'événement.
    w.cancel(id).expect("annulation");
    witness.advance_to(after).expect("témoin");
    assert_eq!(w.state_hash(), witness.state_hash());
    // Puis une autre suite, comme un monde neuf.
    w.rewind_to(t0() + 3600.0).expect("retour");
    let other = json!({ "object": SUN, "seed": 99 });
    // La réduction de l'impulsion est celle de la masse connue à la saisie : les deux saisissent après l'ajout de masse.
    w.advance_to(te()).expect("avance");
    run(&mut w, "supernova", later(30.0), other.clone());
    w.advance_to(after).expect("suite");
    let mut fresh = env.world(2);
    run(
        &mut fresh,
        "modify-body",
        te(),
        json!({ "object": SUN,
                "properties": [ { "key": "gm", "value_si": 15.0 * GM_SUN, "unit": "M3PerS2" } ] }),
    );
    run(&mut fresh, "supernova", later(30.0), other);
    fresh.advance_to(after).expect("neuf");
    assert_eq!(w.state_hash(), fresh.state_hash());
}

#[test]
fn a_destroyed_sun_leaves_no_light_and_no_temperature() {
    let env = Env::load();
    let mut w = env.world(2);
    let (id, out) = explode_sun(&mut w, 1.0, json!({}));
    assert!(w.objects().get(ObjectId(SUN)).is_none());
    assert_eq!(emitters(&w), 0);
    assert_eq!(w.regions()[0].primary, None);
    let table = report_of(&out, id).system.clone().expect("tableau");
    let earth = table
        .bodies
        .iter()
        .find(|b| b.body.id.0 == EARTH)
        .expect("Terre");
    assert_eq!(earth.verdict, Verdict::Released);
    let values = earth.after.as_ref().expect("après");
    assert_eq!(values.temperature, Temperature::NoLuminousStar);
    assert!(matches!(values.motion, Motion::VanishedStar { .. }));
    save_then_continue(&env, &mut w, "Soleil détruit");
    // « Détruire » sur une planète touchée (EF-56 (7)) : sans étoile, la commande s'applique.
    let now = w.time_tdb_s();
    let mut touched = reload(&env, &w, 2);
    run(
        &mut touched,
        "disruption",
        now,
        json!({ "object": EARTH, "cause": "destroy" }),
    );
    assert_eq!(category(&touched, EARTH), "debris_cluster");
    let hash = w.state_hash();
    let end = w.time_tdb_s();
    w.rewind_to(t0() + 3600.0).expect("retour");
    assert_eq!(emitters(&w), 1);
    w.advance_to(end).expect("rejeu");
    assert_eq!(w.state_hash(), hash);
    w.cancel(id).expect("annulation");
    let mut never = env.world(2);
    never.advance_to(end).expect("témoin");
    assert_eq!(w.state_hash(), never.state_hash());
}

#[test]
fn a_black_hole_sun_emits_nothing_and_survives_a_reload() {
    let env = Env::load();
    let mut w = env.world(2);
    let (id, out) = explode_sun(&mut w, 40.0, json!({}));
    assert_eq!(category(&w, SUN), "black_hole");
    assert_eq!(
        emitters(&w),
        0,
        "pas même la température nominale du Soleil"
    );
    let table = report_of(&out, id).system.clone().expect("tableau");
    let row = |id: u64| {
        table
            .bodies
            .iter()
            .find(|b| b.body.id.0 == id)
            .expect("ligne")
    };
    assert_eq!(
        row(SUN).after.as_ref().expect("après").temperature,
        Temperature::NoEmission
    );
    assert_eq!(
        row(EARTH).after.as_ref().expect("après").temperature,
        Temperature::NoLuminousStar
    );
    save_then_continue(&env, &mut w, "trou noir");
}

/// Niveau analytique puis figé, et retour, avec un reste primaire ; enregistrement et relecture à chaque palier.
#[test]
fn fidelity_changes_keep_the_remnant_through_reloads() {
    let env = Env::load_e11();
    let mut w = env.world(2);
    let (sn, _) = explode_sun(&mut w, 15.0, json!({ "chosen_speed_m_per_s": 0.0 }));
    save_then_continue(&env, &mut w, "après l'explosion");
    let radius =
        |w: &World| object(w, SUN).properties[&pandora_model::PropertyKey::new("radius")].value_si;
    for level in ["Analytic", "NBody", "Frozen", "NBody"] {
        let t = w.time_tdb_s() + 3600.0;
        run(
            &mut w,
            "set-fidelity",
            t,
            json!({ "region": 0, "level": level }),
        );
        assert_eq!(category(&w, SUN), "neutron_star", "{level}");
        assert_eq!(radius(&w), 12_450.0);
        save_then_continue(&env, &mut w, level);
    }
    assert!(payload_of(&w, sn)["record"].is_object());

    // Hors N-corps : la même erreur que la rupture, avant toute écriture.
    for level in ["Analytic", "Frozen"] {
        let mut w = env.world(2);
        run(
            &mut w,
            "set-fidelity",
            te(),
            json!({ "region": 0, "level": level }),
        );
        let refused = w.submit(
            kind("supernova"),
            later(2.0),
            json!({ "object": SUN, "seed": 1 }),
        );
        let text = format!("{refused:?}");
        assert!(
            refused.is_err() && text.contains("RequiresNBody"),
            "{level} : {text}"
        );
    }
}

/// Planifiée dans une région passée entre-temps à l'analytique, ou visant une étoile retirée : ignorée, sans `record`.
#[test]
fn an_ignored_supernova_keeps_no_record() {
    let env = Env::load_e11();
    let mut w = env.world(2);
    let applied = submit(
        &mut w,
        "supernova",
        later(5.0),
        json!({ "object": SUN, "seed": 2 }),
    );
    w.advance_to(later(5.0)).expect("avance");
    assert!(payload_of(&w, applied).get("record").is_some());
    // Le passé change : le Soleil est retiré avant l'explosion, qui n'a plus d'objet.
    run(&mut w, "remove-body", later(2.0), json!({ "object": SUN }));
    w.advance_to(later(6.0)).expect("rejeu");
    assert!(matches!(
        w.event_status(applied),
        Some(EventStatus::Skipped(_))
    ));
    assert!(payload_of(&w, applied).get("record").is_none());
    assert!(payload_of(&w, applied).get("kick").is_some());

    let mut w = env.world(2);
    let planned = submit(
        &mut w,
        "supernova",
        later(5.0),
        json!({ "object": SUN, "seed": 2 }),
    );
    run(
        &mut w,
        "set-fidelity",
        later(2.0),
        json!({ "region": 0, "level": "Frozen" }),
    );
    w.advance_to(later(5.0)).expect("avance");
    assert!(matches!(
        w.event_status(planned),
        Some(EventStatus::Skipped(_))
    ));
    assert!(payload_of(&w, planned).get("record").is_none());
    assert_eq!(category(&w, SUN), "star");
}

struct Shown<'a>(&'a World);

impl StateLookup for Shown<'_> {
    fn state(&self, id: ObjectId) -> Option<StateVector> {
        self.0.local_state_of(id, self.0.time_tdb_s())
    }

    fn regions(&self) -> Vec<Region> {
        self.0.regions().to_vec()
    }

    fn region_offset_m(&self, region: RegionId) -> Option<[f64; 3]> {
        let origin = |id| {
            self.0
                .regions()
                .iter()
                .find(|r| r.id == id)
                .map(|r| r.origin)
        };
        Some(UniversePos::delta_m(origin(RegionId(0))?, origin(region)?).to_array())
    }
}

fn id_of(w: &World, name: &str) -> u64 {
    w.objects()
        .iter()
        .find(|o| o.name == name)
        .expect("astre")
        .id
        .0
}

/// Système isolé de 15 M☉ avec une planète, et compagne de 20 M☉ du Soleil.
#[test]
fn ca240_isolated_systems_companions_and_received_energy() {
    let env = Env::load_e11();
    let mut w = env.world(2);
    let alpha =
        json!({ "name": "Alpha", "mass_solar": 15.0, "longitude_rad": 0.0, "latitude_rad": 0.0 });
    run(&mut w, "create-system", te(), alpha);
    let star = id_of(&w, "Alpha");
    let planet = e21_common::planet(
        "Beta",
        MEARTH_KG,
        0.0,
        0.0,
        orbital(
            ObjectId(star),
            "ecliptic_j2000",
            elements(5.0 * AU, 0.0, 0.0, 0.0),
        ),
    );
    run(
        &mut w,
        "create-body",
        te(),
        with(planet, json!({ "region": 1 })),
    );
    let beta = id_of(&w, "Beta");

    // Prévision : le même calcul que l'application, sans rien changer.
    let registries = registries();
    let shown = Shown(&w);
    let ctx = EventContext {
        t_tdb_s: w.time_tdb_s(),
        event: EventId(0),
        objects: w.objects(),
        states: &shown,
        categories: &registries.categories,
        first_runtime_object_id: pandora_data::FIRST_RUNTIME_OBJECT_ID,
        known_message_keys: &[],
    };
    let predicted = forecast(&ctx, ObjectId(star), 8, None, None).expect("prévision");
    let (id, out) = run(
        &mut w,
        "supernova",
        te(),
        json!({ "object": star, "seed": 8 }),
    );
    let record = record_of(&w, id);
    assert_eq!(record.received, predicted.received);
    assert_eq!(
        payload_of(&w, id)["kick"]["speed_m_per_s"].as_f64(),
        Some(predicted.kick.speed_m_per_s)
    );
    let of = |object: u64| {
        record
            .received
            .iter()
            .find(|r| r.object == object)
            .expect("astre")
    };
    assert!((of(beta).distance_m / (5.0 * AU) - 1.0).abs() < 1.0e-6);
    assert!(of(beta).destruction_possible && of(beta).inside_max_radius);
    // La Terre, à des années de lumière : F = E / (4 π d²), sans retard.
    let earth = of(EARTH);
    let fluence = 2.03e44 / (4.0 * std::f64::consts::PI * earth.distance_m * earth.distance_m);
    assert!((earth.fluence_j_per_m2 / fluence - 1.0).abs() < 1.0e-12);
    assert!(earth.distance_m > 6_000.0 * AU && !earth.destruction_possible);
    assert!(!earth.inside_max_radius);
    assert!(
        w.objects().get(ObjectId(beta)).is_some(),
        "aucune planète retirée"
    );
    let table = report_of(&out, id).system.clone().expect("tableau");
    let row = table
        .bodies
        .iter()
        .find(|b| b.body.id.0 == beta)
        .expect("Beta");
    assert_eq!(row.verdict, Verdict::Released);
    assert_eq!(category(&w, star), "neutron_star");
    save_then_continue(&env, &mut w, "système isolé");

    // Compagne : elle explose à l'instant de sa création, les planètes du Soleil ne sont pas parties.
    let t = w.time_tdb_s() + 3600.0;
    let companion = e21_common::star(
        "Gamma",
        20.0,
        orbital(
            ObjectId(SUN),
            "ecliptic_j2000",
            elements(2_000.0 * AU, 0.0, 0.0, 0.0),
        ),
    );
    run(&mut w, "create-body", t, companion);
    let gamma = id_of(&w, "Gamma");
    let (id, out) = run(
        &mut w,
        "supernova",
        t,
        json!({ "object": gamma, "seed": 3 }),
    );
    assert_eq!(category(&w, gamma), "neutron_star");
    let table = report_of(&out, id).system.clone().expect("tableau");
    let row = |x: u64| {
        table
            .bodies
            .iter()
            .find(|b| b.body.id.0 == x)
            .expect("ligne")
    };
    assert_eq!(row(EARTH).verdict, Verdict::Present);
    assert_eq!(row(gamma).verdict, Verdict::Released);
    assert_eq!(row(SUN).verdict, Verdict::Released, "la paire se défait");
    save_then_continue(&env, &mut w, "compagne");
}

/// Étoile isolée seule, détruite : le moteur refuse de vider une région (rien ne change).
#[test]
fn destroying_the_only_body_of_an_isolated_region_is_refused() {
    let env = Env::load_e11();
    let mut w = env.world(2);
    let alpha =
        json!({ "name": "Alpha", "mass_solar": 1.0, "longitude_rad": 0.0, "latitude_rad": 0.0 });
    run(&mut w, "create-system", te(), alpha);
    let star = id_of(&w, "Alpha");
    let payload = json!({ "object": star, "seed": 1 });
    // Datée de maintenant : refusée à la saisie. Planifiée : acceptée, puis ignorée.
    let refused = w
        .submit(kind("supernova"), te(), payload.clone())
        .expect_err("dernier corps");
    assert!(
        format!("{refused:?}").contains("RemovesLastMassive"),
        "{refused:?}"
    );
    let id = submit(&mut w, "supernova", later(2.0), payload);
    w.advance_to(later(2.0)).expect("avance");
    assert!(matches!(w.event_status(id), Some(EventStatus::Skipped(_))));
    assert_eq!(category(&w, star), "star");
    assert!(payload_of(&w, id).get("record").is_none());
}
