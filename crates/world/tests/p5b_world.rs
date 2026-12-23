//! Lot P5b, niveau monde : événements massifs par `content::builtin()` (`modify-body`, `remove-body`), annulation, retour
//! arrière, déterminisme, refus (evenements-corps-massifs.md § 5, § 10 ; ADR-0021, ADR-0022 preuve 7).
//!
//! | Test | Spec |
//! |---|---|
//! | `t2_a_removed_body_is_gone_from_every_surface` | T2, T15 |
//! | `t12_undo_and_rewind_of_a_removal_or_a_gm_restore_every_field` | T12 (Soleil compris), T15 |
//! | `t14_the_last_massive_body_is_refused_and_overlaps_are_impacts_at_te` | T14 ; recouvrements : impact à `t_e` (C10, P6c2) |
//! | `a_massive_event_is_deterministic_for_threads_and_cadence` | ENF-08, T11 : 1/2/4/7 fils |
//! | `proof_7_test_mass_and_massive_events_in_the_same_block_in_both_orders` | ADR-0022 preuve 7 |
//! | `e5_without_a_primary_the_panel_has_no_heliocentric_state` | E5 |
//! | `t18_the_report_of_a_massive_event_carries_the_out_of_domain_marks` | T18 au niveau monde |
//! | `the_host_brings_the_clock_to_te_after_a_massive_event` | ADR-0021/0022 (anneau vidé) |

mod p5a_common;
mod support;

use std::sync::Arc;

use p5a_common::{
    Fixture, MASSIVE_BODIES, all_objects, default_policy, kind, new_world, reference, state_bits,
    t, tm_ids,
};
use pandora_events::{EventKey, EventOrigin};
use pandora_model::{EventId, ObjectId, PropertyKey, StateVector};
use pandora_sim::tidal::fluid_roche_limit_m;
use pandora_world::{EventStatus, FrameState, World};
use serde_json::{Value, json};

const SUN: ObjectId = ObjectId(0);
const MERCURY: ObjectId = ObjectId(1);
const EARTH: ObjectId = ObjectId(3);
const MOON: ObjectId = ObjectId(4);
const JUPITER: ObjectId = ObjectId(6);

fn remove(id: ObjectId) -> Value {
    json!({ "object": id.0 })
}

fn set_gm(w: &World, id: ObjectId, factor: f64) -> Value {
    let gm = w.objects().get(id).unwrap().properties[&PropertyKey::new("gm")].value_si;
    json!({ "object": id.0, "properties": [{ "key": "gm", "value_si": factor * gm, "unit": "M3PerS2" }] })
}

/// L'unique événement de simulation du journal : un `impact` appliqué, d'époque `epoch_tdb_s`, après sa cause (ordre
/// des clés), de survivant `roles.0` (`target`) et d'absorbé `roles.1` (`projectile`).
fn assert_one_impact(
    w: &World,
    cause: EventId,
    epoch_tdb_s: f64,
    roles: (ObjectId, ObjectId),
    name: &str,
) {
    let impacts: Vec<_> = w
        .event_log()
        .iter()
        // Hors notifications « lune non liée » sans repli (lot 3h, D137) : la Lune posée dans le Soleil est aussi non liée à la Terre.
        .filter(|e| {
            e.origin == EventOrigin::Simulation && e.payload.get("notice") != Some(&json!(true))
        })
        .cloned()
        .collect();
    assert_eq!(impacts.len(), 1, "{name} : un seul impact, {impacts:?}");
    let impact = &impacts[0];
    assert_eq!(impact.kind.0, "impact", "{name}");
    assert_eq!(
        impact.epoch_tdb_s.to_bits(),
        epoch_tdb_s.to_bits(),
        "{name} : époque = t_e"
    );
    assert_eq!(impact.payload["target"], roles.0.0, "{name} : survivant");
    assert_eq!(impact.payload["projectile"], roles.1.0, "{name} : absorbé");
    assert!(
        EventKey::from(impact) > EventKey::from(w.event_log().get(cause).unwrap()),
        "{name} : l'utilisateur passe d'abord"
    );
    assert_eq!(
        w.event_status(impact.id),
        Some(EventStatus::Applied),
        "{name}"
    );
}

/// Conservation de la fusion de deux corps massifs (`TOL-21`) : quantité de mouvement (`|ΔP| / Σ|m_i v_i|`, en `μ v`
/// : le facteur `G` se simplifie) et barycentre (`TOL-54`, 1 m : sortie dense contre coupe exacte) du survivant, lus
/// à `t_e` exact.
fn assert_merge_conserves(
    w: &World,
    (gm_s, gm_a): (f64, f64),
    before: [StateVector; 2],
    survivor: ObjectId,
    impact_speed_m_per_s: f64,
    name: &str,
) {
    /// `TOL-21` (tolerances.md).
    const TOL_21: f64 = 1.0e-12;
    /// `TOL-54` : l'état lu avant l'impact (sortie dense) et l'état coupé exact diffèrent d'au plus 1 m.
    const TOL_54_M: f64 = 1.0;
    let after = w.local_state_of(survivor, t(30.0)).unwrap();
    let mu = gm_s + gm_a;
    let (mut dp2, mut scale2) = (0.0_f64, 0.0_f64);
    for k in 0..3 {
        let (v_s, v_a) = (before[0].velocity_m_per_s[k], before[1].velocity_m_per_s[k]);
        let dp = mu * after.velocity_m_per_s[k] - (gm_s * v_s + gm_a * v_a);
        dp2 += dp * dp;
        scale2 += (gm_s * v_s) * (gm_s * v_s) + (gm_a * v_a) * (gm_a * v_a);
        let x = (gm_s * before[0].position_m[k] + gm_a * before[1].position_m[k]) / mu;
        println!(
            "{name} : barycentre[{k}] : écart {:.3e} m",
            after.position_m[k] - x
        );
        assert!(
            (after.position_m[k] - x).abs() <= TOL_54_M,
            "{name} : barycentre[{k}]"
        );
    }
    let rel = dp2.sqrt() / scale2.sqrt();
    println!("{name} : |ΔP| / Σ|m v| = {rel:.3e} (TOL-21 : {TOL_21:e})");
    assert!(rel <= TOL_21, "{name} : |ΔP| / Σ|m v| = {rel:e}");
    // Les deux corps posés au même état : la vitesse relative vraie à `t_e` est nulle, et TOL-21 est aveugle à un
    // défaut d'état fusionné (impulsion interne à la paire). `impact-speed` du rapport le contrôle.
    if before[0] == before[1] {
        /// `TOL-21b` (tolerances.md) : états fusionnés à `t_e`.
        const TOL_21B: f64 = 1.0e-12;
        let v = before[0].velocity_m_per_s;
        let norm = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        println!(
            "{name} : impact-speed = {impact_speed_m_per_s:.3e} m/s ({:.3e} relatif, TOL-21b : {TOL_21B:e})",
            impact_speed_m_per_s / norm
        );
        assert!(
            impact_speed_m_per_s <= TOL_21B * norm,
            "{name} : impact-speed = {impact_speed_m_per_s:e}"
        );
    }
}

/// Comme `p5a_common::assert_same` (instant, hachage D7, objets, journal), sauf que les événements de SIMULATION du journal se
/// comparent sans leur identifiant ni leur `seq` (ADR-0021 règle 7, ADR-0023 point 4 : les compteurs ne reculent jamais, un rejeu
/// numérote autrement) ; époque, type, origine et charge utile, dans l'ordre, restent exigés. Les événements de l'utilisateur
/// sont comparés en entier.
fn assert_same_modulo_simulation_ids(a: &World, b: &World, what: &str) {
    assert_eq!(
        a.time_tdb_s().to_bits(),
        b.time_tdb_s().to_bits(),
        "{what} : instant"
    );
    assert_eq!(a.state_hash(), b.state_hash(), "{what} : hachage D7");
    assert_eq!(all_objects(a), all_objects(b), "{what} : objets");
    let journal = |w: &World| -> Vec<(u64, String, Value, Option<u64>)> {
        w.event_log()
            .iter()
            .map(|e| {
                let user = e.origin == EventOrigin::User;
                (
                    e.epoch_tdb_s.to_bits(),
                    format!("{:?}/{}", e.origin, e.kind.0),
                    e.payload.clone(),
                    user.then_some(e.id.0),
                )
            })
            .collect()
    };
    assert_eq!(journal(a), journal(b), "{what} : journal");
}

fn digest_after(w: &mut World, to: f64) -> [u8; 32] {
    w.advance_to(to).unwrap();
    w.state_hash()
}

#[test]
fn t2_a_removed_body_is_gone_from_every_surface() {
    let fx = Fixture::load();
    let mut w = new_world(&fx, 2, default_policy());
    let e = w
        .submit(kind("remove-body"), t(50.0), remove(JUPITER))
        .unwrap();
    w.advance_to(t(120.0)).unwrap();
    assert_eq!(w.event_status(e), Some(EventStatus::Applied));
    assert!(w.objects().get(JUPITER).is_none());
    assert!(w.state_of(JUPITER).is_none());
    assert!(w.state_at(JUPITER, t(100.0)).is_none());
    let mut frame = FrameState {
        t_tdb_s: 0.0,
        objects: Vec::new(),
        test_mass_positions: Vec::new(),
        fidelity_by_region: Vec::new(),
    };
    w.publish(t(120.0), &mut frame).unwrap();
    assert_eq!(frame.objects.len(), MASSIVE_BODIES - 1);
    assert!(frame.objects.iter().all(|o| o.id != JUPITER));
    assert_eq!(frame.test_mass_positions.len(), 18);
    w.check_field_consistency().unwrap();
    // Les autres corps restent sélectionnables et lisibles.
    assert!(w.state_of(EARTH).is_some());
}

#[test]
fn t12_undo_and_rewind_of_a_removal_or_a_gm_restore_every_field() {
    let (fx_26, fx_e11) = (Fixture::load(), Fixture::load_e11());
    // Le dernier champ : vrai = scène d'E1.1. « GM de Jupiter x 2 » y reste : à 26 corps Io passe sous la limite de Roche
    // (118 `tidal-warning` de simulation) et Ganymède fusionne avec Callisto (`impact-perfect-merge`, hachage égal au monde
    // de référence) ; les identifiants des événements de simulation rejoués après les retours arrière (473) ne sont pas
    // ceux d'un monde neuf (25) et figurent dans les provenances : l'égalité objet par objet y est fausse sans que l'état
    // diffère. Réévalué au lot 1d d'E1.2 avec les sous-systèmes (Jupiter, membre de son système, y est dissoute à `t_e` par
    // l'expédient d'un événement sur un membre) : même échec, `assert_same` compare les journaux et l'écart est celui des
    // identifiants d'événements de simulation, qui ne dépend pas de la structure de la région ; le cas reste donc sur la scène
    // d'E1.1. Il relève de l'identité des événements de simulation rejoués (ADR-0023 point 4), pas des sous-systèmes.
    type Case = (
        &'static str,
        &'static str,
        Box<dyn Fn(&World) -> Value>,
        bool,
    );
    let cases: Vec<Case> = vec![
        (
            "retrait du Soleil",
            "remove-body",
            Box::new(|_| remove(SUN)),
            false,
        ),
        // Lot 1f : à 26 corps, Jupiter est la planète d'un sous-système ; son retrait journalise la dissolution (événement de
        // simulation `dissolve-subsystem`, motif `planet-removed`), dont l'identifiant ne se rejoue pas à l'identique (ADR-0021
        // règle 7, même cas que l'impact ci-dessus) : le cas reste donc sur la scène d'E1.1, où Jupiter n'a pas de système.
        (
            "retrait de Jupiter",
            "remove-body",
            Box::new(|_| remove(JUPITER)),
            true,
        ),
        (
            "retrait de la Lune",
            "remove-body",
            Box::new(|_| remove(MOON)),
            false,
        ),
        (
            "GM de Jupiter x 2",
            "modify-body",
            Box::new(|w| set_gm(w, JUPITER, 2.0)),
            true,
        ),
        // Lot 3h (D137, EF-45) : à 26 corps, `R_H` de la Terre rétrécit avec le GM du Soleil et la Lune sort de `0,5 R_H` après
        // l'événement : notification `dissolve-subsystem` de simulation (`hill-exit`, `notice`). Les identifiants de ces événements
        // ne se rejouent pas à l'identique (ADR-0023 point 4) : `assert_same_modulo_simulation_ids` les écarte, le reste est strict.
        (
            "GM du Soleil x 1,5",
            "modify-body",
            Box::new(|w| set_gm(w, SUN, 1.5)),
            false,
        ),
    ];
    for (name, event_kind, payload, e11) in cases {
        let fx = if e11 { &fx_e11 } else { &fx_26 };
        let mut w = new_world(fx, 2, default_policy());
        let p = payload(&w);
        let e = w.submit(kind(event_kind), t(50.0), p).unwrap();
        w.advance_to(t(130.0)).unwrap();
        assert_eq!(w.event_status(e), Some(EventStatus::Applied), "{name}");
        w.check_field_consistency().unwrap();
        let direct = w.state_hash();
        // Retour arrière de part et d'autre de l'événement, puis rejeu : mêmes bits, champ cohérent à chaque fois.
        for back in [10.0, 49.0, 50.0, 90.0] {
            w.rewind_to(t(back)).unwrap();
            w.check_field_consistency().unwrap();
            w.advance_to(t(130.0)).unwrap();
            assert_eq!(
                w.state_hash(),
                direct,
                "{name} : retour à +{back} j puis rejeu"
            );
            w.check_field_consistency().unwrap();
        }
        // Annulation : monde de référence construit avec le même journal privé de E.
        // Journal privé des conséquences : une conséquence ne s'importe pas, elle se redétecte (ADR-0021 règle 8). À 26 corps
        // « GM de Jupiter x 2 » met Io sous la limite de Roche : ~118 `tidal-warning` de simulation par passage.
        let log = pandora_events::EventLog::from_envelopes(
            w.event_log()
                .iter()
                .filter(|e| e.origin == EventOrigin::User)
                .cloned()
                .collect(),
        )
        .unwrap();
        let mut canceled = reference(fx, 2, default_policy(), log);
        canceled.advance_to(t(130.0)).unwrap();
        assert_same_modulo_simulation_ids(&w, &canceled, name);
        w.cancel(e).unwrap();
        w.check_field_consistency().unwrap();
        let mut plain = new_world(fx, 2, default_policy());
        plain.advance_to(t(130.0)).unwrap();
        assert_eq!(
            w.state_hash(),
            plain.state_hash(),
            "{name} : annulé = jamais eu lieu"
        );
        assert_eq!(all_objects(&w), all_objects(&plain), "{name} : objets");
        assert_eq!(
            w.regions(),
            plain.regions(),
            "{name} : primaire de la région"
        );
        // Annulation du seul événement massif, puis ré-avance : toujours le monde sans événement.
        plain.advance_to(t(200.0)).unwrap();
        w.advance_to(t(200.0)).unwrap();
        assert_eq!(
            w.state_hash(),
            plain.state_hash(),
            "{name} : après annulation, +200 j"
        );
    }
}

#[test]
fn t14_the_last_massive_body_is_refused_and_overlaps_are_impacts_at_te() {
    let fx = Fixture::load();
    // Dernier corps massif : on retire tous les autres au même instant, puis le Soleil est refusé.
    let mut w = new_world(&fx, 2, default_policy());
    for id in (1..MASSIVE_BODIES as u64).map(ObjectId) {
        w.submit(kind("remove-body"), t(20.0), remove(id)).unwrap();
    }
    let last = w.submit(kind("remove-body"), t(20.0), remove(SUN)).unwrap();
    w.advance_to(t(60.0)).unwrap();
    let Some(EventStatus::Skipped(reason)) = w.event_status(last) else {
        panic!("ignoré attendu : {:?}", w.event_status(last));
    };
    assert_eq!(reason.key, "world-event-removes-last-massive");
    assert!(w.objects().get(SUN).is_some());
    w.check_field_consistency().unwrap();
    assert_eq!(w.regions()[0].primary, Some(SUN));

    // Recouvrements (C10, lot P6c2 : plus de refus, la décision O-2 est levée) : Terre posée sur la Lune ; rayon de la
    // Terre porté au-delà de la distance Terre-Lune ; Lune posée dans le Soleil. L'événement est appliqué et le contact
    // à `t_e` devient un impact de simulation : survivant = primaire, sinon le plus grand `μ` (Terre) ; fusion
    // parfaite (`μ` somme, quantité de mouvement et barycentre conservés, `TOL-21`).
    // Le monde n'avance que de 5 j après `t_e` : après un événement massif la sortie dense gardée des masses-tests ne
    // remonte qu'à une dizaine de jours (blocs de `dt_max` <= 4 j à 26 corps, 32 j à 14) ; à t(60) le premier instant
    // lisible est à t(50) et l'état à `t_e` n'est plus lisible (mesuré : écart au premier lisible 0 j à t(38), 4 j à
    // t(45), 20 j à t(60)).
    let mut base = new_world(&fx, 2, default_policy());
    base.advance_to(t(35.0)).unwrap();
    let (earth_state, moon_state, sun_state) = {
        let mut probe = new_world(&fx, 2, default_policy());
        probe.advance_to(t(30.0)).unwrap();
        let read = |id| probe.local_state_of(id, t(30.0)).unwrap();
        (read(EARTH), read(MOON), read(SUN))
    };
    let earth_radius = |r: f64| json!({ "object": EARTH.0, "properties": [{ "key": "radius", "value_si": r, "unit": "M" }] });
    // (nom, type, charge, survivant, absorbé, états des deux corps à `t_e` avant l'impact)
    type MergeCase = (
        &'static str,
        &'static str,
        Value,
        ObjectId,
        ObjectId,
        [StateVector; 2],
    );
    let cases: Vec<MergeCase> = vec![
        (
            "Terre sur la Lune",
            "modify-body",
            json!({ "object": EARTH.0, "state": moon_state }),
            EARTH,
            MOON,
            [moon_state, moon_state],
        ),
        (
            "rayon de la Terre > distance Terre-Lune",
            "modify-body",
            earth_radius(5.0e8),
            EARTH,
            MOON,
            [earth_state, moon_state],
        ),
        (
            "Lune dans le Soleil",
            "modify-body",
            json!({ "object": MOON.0, "state": sun_state }),
            SUN,
            MOON,
            [sun_state, sun_state],
        ),
    ];
    for (name, event_kind, payload, survivor, absorbed, before) in cases {
        let mut w = new_world(&fx, 2, default_policy());
        let gm = |w: &World, id: ObjectId| {
            w.objects().get(id).unwrap().properties[&PropertyKey::new("gm")].value_si
        };
        let (gm_s, gm_a) = (gm(&w, survivor), gm(&w, absorbed));
        let e = w.submit(kind(event_kind), t(30.0), payload).unwrap();
        let report = w.advance_to(t(35.0)).unwrap();
        assert_eq!(w.event_status(e), Some(EventStatus::Applied), "{name}");
        assert_one_impact(&w, e, t(30.0), (survivor, absorbed), name);
        assert!(
            w.objects().get(absorbed).is_none(),
            "{name} : absorbé retiré"
        );
        assert_eq!(
            gm(&w, survivor),
            gm_s + gm_a,
            "{name} : μ = somme, au bit près"
        );
        let impact = w
            .event_log()
            .iter()
            .find(|e| e.origin == EventOrigin::Simulation && e.kind.0 == "impact")
            .unwrap()
            .id;
        let impact_speed = report
            .reports
            .iter()
            .find(|(id, _)| *id == impact)
            .and_then(|(_, r)| r.items.iter().find(|(k, _)| k.0 == "impact-speed"))
            .map_or(f64::NAN, |(_, q)| q.value_si);
        assert_merge_conserves(&w, (gm_s, gm_a), before, survivor, impact_speed, name);
        assert_ne!(w.state_hash(), base.state_hash(), "{name}");
        w.check_field_consistency().unwrap();
    }
    // Contrôle positif : un rayon raisonnable passe.
    let mut ok = new_world(&fx, 2, default_policy());
    let e = ok
        .submit(kind("modify-body"), t(30.0), earth_radius(7.0e6))
        .unwrap();
    ok.advance_to(t(60.0)).unwrap();
    assert_eq!(ok.event_status(e), Some(EventStatus::Applied));
    ok.check_field_consistency().unwrap();
    let _ = &mut base;
}

/// O-2 : le recouvrement est sphère contre sphère (`d <= R1 + R2`), pas centre dans la sphère. Distance Terre-Lune
/// lue sur le monde à `t_e` ; écart net de 1 000 km de part et d'autre de la tangence.
#[test]
fn o2_overlap_is_sphere_against_sphere_with_a_clear_margin_either_side() {
    const MARGIN_M: f64 = 1.0e6;
    let fx = Fixture::load();
    let radius_of = |w: &World, id: ObjectId| {
        w.objects().get(id).unwrap().properties[&PropertyKey::new("radius")].value_si
    };
    let mut probe = new_world(&fx, 2, default_policy());
    probe.advance_to(t(30.0)).unwrap();
    let earth = probe.local_state_of(EARTH, t(30.0)).unwrap();
    let moon = probe.local_state_of(MOON, t(30.0)).unwrap();
    let d: f64 = (0..3)
        .map(|k| {
            let dk = earth.position_m[k] - moon.position_m[k];
            dk * dk
        })
        .sum::<f64>()
        .sqrt();
    let (r_earth, r_moon) = (radius_of(&probe, EARTH), radius_of(&probe, MOON));
    let set_radius = |id: ObjectId, r: f64| json!({ "object": id.0, "properties": [{ "key": "radius", "value_si": r, "unit": "M" }] });
    let mut base = new_world(&fx, 2, default_policy());
    base.advance_to(t(60.0)).unwrap();
    // (nom, cible, rayon, refus attendu). Les rayons refusés restent sous `d` : aucun centre dans l'autre sphère.
    let cases = [
        (
            "Terre : recouvre la Lune sans la contenir",
            EARTH,
            d - r_moon + MARGIN_M,
            true,
        ),
        (
            "Terre : séparée de la Lune d'un écart net",
            EARTH,
            d - r_moon - MARGIN_M,
            false,
        ),
        (
            "Lune : recouvre la Terre sans la contenir",
            MOON,
            d - r_earth + MARGIN_M,
            true,
        ),
        (
            "Lune : séparée de la Terre d'un écart net",
            MOON,
            d - r_earth - MARGIN_M,
            false,
        ),
    ];
    for (name, id, radius, refused) in cases {
        assert!(
            radius < d,
            "{name} : le centre de l'autre corps est hors de la sphère"
        );
        let mut w = new_world(&fx, 2, default_policy());
        let e = w
            .submit(kind("modify-body"), t(30.0), set_radius(id, radius))
            .unwrap();
        w.advance_to(t(60.0)).unwrap();
        // C10, lot P6c2 : appliqué dans les deux cas ; le recouvrement devient un impact à `t_e` (Terre survivante).
        assert_eq!(w.event_status(e), Some(EventStatus::Applied), "{name}");
        if refused {
            assert_one_impact(&w, e, t(30.0), (EARTH, MOON), name);
            assert!(w.objects().get(MOON).is_none(), "{name} : Lune absorbée");
        } else {
            // P6e2 : un seul cas passe sous `a_fluide` (R-1 : P = Terre, S = Lune, `a = 2,456 R_S (mu_E / mu_M)^(1/3)`).
            // `a_fluide` ne dépend que du rayon du SECONDAIRE : Terre gonflée, `R_S` reste celui de la Lune (1 737 km),
            // `a` = 2,456 x 1,737e6 x 4,33 = 1,85e7 m << d = 3,8e8 m : hors limite. Lune gonflée à `d - R_T - 1 000 km`
            // (3,8e8 m), `a` = 2,456 x 3,8e8 x 4,33 = 4,0e9 m > d : sous la limite, sans recouvrement ni contact prévu.
            let r_s = if id == MOON { radius } else { r_moon };
            let mu = |o: ObjectId| {
                w.objects().get(o).unwrap().properties[&PropertyKey::new("gm")].value_si
            };
            let under_limit = d <= fluid_roche_limit_m(r_s, mu(EARTH), mu(MOON));
            assert_eq!(under_limit, id == MOON, "{name} : cas sous a_fluide");
            let simulation: Vec<_> = w
                .event_log()
                .iter()
                .filter(|e| e.origin == EventOrigin::Simulation)
                .collect();
            if under_limit {
                // Le Soleil est aussi un primaire de la Lune gonflée : `a` = 2,456 x 3,8e8 x 300 = 2,8e11 m > 1,5e11 m.
                assert!(
                    simulation.iter().all(|e| e.kind.0 == "tidal-warning"),
                    "{name} : {simulation:?}"
                );
                let pairs: Vec<(u64, u64)> = simulation
                    .iter()
                    .map(|e| {
                        (
                            e.payload["primary"].as_u64().unwrap(),
                            e.payload["secondary"].as_u64().unwrap(),
                        )
                    })
                    .collect();
                assert_eq!(
                    pairs,
                    [(SUN.0, MOON.0), (EARTH.0, MOON.0)],
                    "{name} : un avertissement par paire"
                );
            } else {
                assert!(simulation.is_empty(), "{name} : {simulation:?}");
            }
            assert!(w.objects().get(MOON).is_some(), "{name}");
            assert_eq!(all_objects(&w).len(), all_objects(&base).len(), "{name}");
        }
        w.check_field_consistency().unwrap();
    }
}

/// T14 de bout en bout (suivi de revue P5b, lot P6c2) : masse 0, −1, `NaN` (que JSON ne sait pas écrire : `null`) et
/// 2 × 10³³ kg (au-delà de 10³³ kg) refusées dès `submit`, journal et `state_hash` inchangés (« Refus, `state_hash`
/// inchangé », evenements-corps-massifs.md T14).
#[test]
fn t14_invalid_masses_are_refused_at_submit_and_leave_the_hash_unchanged() {
    let fx = Fixture::load();
    let mut w = new_world(&fx, 2, default_policy());
    w.advance_to(t(60.0)).unwrap();
    let before = w.state_hash();
    let set_mass = |v: Value| json!({ "object": MOON.0, "properties": [{ "key": "mass", "value_si": v, "unit": "Kg" }] });
    for (name, value) in [
        ("0", json!(0.0)),
        ("-1", json!(-1.0)),
        ("NaN (null)", Value::Null),
        ("2e33", json!(2.0e33)),
    ] {
        let err = w.submit(kind("modify-body"), t(70.0), set_mass(value));
        assert!(
            matches!(err, Err(pandora_world::WorldError::Event(_))),
            "{name} : refus attendu, {err:?}"
        );
        assert!(w.event_log().is_empty(), "{name} : journal inchangé");
        assert_eq!(w.state_hash(), before, "{name} : hachage inchangé");
    }
    w.advance_to(t(100.0)).unwrap();
    let mut plain = new_world(&fx, 2, default_policy());
    plain.advance_to(t(100.0)).unwrap();
    assert_eq!(w.state_hash(), plain.state_hash(), "aucune trace des refus");
}

/// O-1 au niveau monde : une masse sous 1 kg sur un corps massif est refusée sans écriture ; 1 kg exactement passe.
#[test]
fn o1_a_mass_below_one_kilogram_is_refused_and_one_kilogram_is_accepted() {
    let fx = Fixture::load();
    let mut base = new_world(&fx, 2, default_policy());
    base.advance_to(t(60.0)).unwrap();
    let set_mass = |m: f64| json!({ "object": MOON.0, "properties": [{ "key": "mass", "value_si": m, "unit": "Kg" }] });
    let mut refused = new_world(&fx, 2, default_policy());
    let err = refused.submit(kind("modify-body"), t(30.0), set_mass(0.999));
    assert!(
        matches!(
            err,
            Err(pandora_world::WorldError::Event(
                pandora_events::EventError::OutOfBounds { .. }
            ))
        ),
        "{err:?}"
    );
    assert!(refused.event_log().is_empty());
    refused.advance_to(t(60.0)).unwrap();
    assert_eq!(
        refused.state_hash(),
        base.state_hash(),
        "0,999 kg : même état qu'un témoin sans l'événement"
    );
    assert_eq!(all_objects(&refused), all_objects(&base));
    let mut accepted = new_world(&fx, 2, default_policy());
    let e = accepted
        .submit(kind("modify-body"), t(30.0), set_mass(1.0))
        .unwrap();
    accepted.advance_to(t(60.0)).unwrap();
    assert_eq!(accepted.event_status(e), Some(EventStatus::Applied));
    accepted.check_field_consistency().unwrap();
}

#[test]
fn a_massive_event_is_deterministic_for_threads_and_cadence() {
    let fx = Fixture::load();
    let run = |threads: usize, slices: u32| {
        let mut w = new_world(&fx, threads, default_policy());
        let tm = tm_ids(&w);
        w.submit(kind("remove-body"), t(33.3), remove(JUPITER))
            .unwrap();
        let gm = set_gm(&w, SUN, 0.75);
        w.submit(kind("modify-body"), t(70.7), gm).unwrap();
        w.submit(
            kind("modify-body"),
            t(71.0),
            p5a_common::modify_state(tm[0], 1.0),
        )
        .unwrap();
        p5a_common::advance_sliced(&mut w, t(160.0), 160.0 / f64::from(slices), 0.0);
        w.check_field_consistency().unwrap();
        (w.state_hash(), all_objects(&w))
    };
    let base = run(1, 1);
    for (threads, slices) in [(2, 1), (4, 7), (7, 160), (1, 3600)] {
        assert_eq!(
            run(threads, slices),
            base,
            "{threads} fils, {slices} tranches"
        );
    }
}

#[test]
fn proof_7_test_mass_and_massive_events_in_the_same_block_in_both_orders() {
    let fx = Fixture::load();
    let probe = new_world(&fx, 2, default_policy());
    let tm = tm_ids(&probe);
    // Même instant (ordre de `seq`) et instants distincts dans le même bloc de 32 j.
    type Plan = Vec<(f64, &'static str, Value)>;
    let tm_event = |k: f64| ("modify-body", p5a_common::modify_state(tm[0], k));
    let massive_event = || ("remove-body", remove(JUPITER));
    let plans: Vec<(&str, Plan)> = vec![
        (
            "même instant : masse-test puis massif",
            vec![
                (10.0, tm_event(1.0).0, tm_event(1.0).1),
                (10.0, massive_event().0, massive_event().1),
            ],
        ),
        (
            "même instant : massif puis masse-test",
            vec![
                (10.0, massive_event().0, massive_event().1),
                (10.0, tm_event(1.0).0, tm_event(1.0).1),
            ],
        ),
        (
            "instants distincts : masse-test à 10 j, massif à 20 j",
            vec![
                (10.0, tm_event(1.0).0, tm_event(1.0).1),
                (20.0, massive_event().0, massive_event().1),
            ],
        ),
        (
            "instants distincts : massif à 10 j, masse-test à 20 j",
            vec![
                (10.0, massive_event().0, massive_event().1),
                (20.0, tm_event(1.0).0, tm_event(1.0).1),
            ],
        ),
    ];
    for (name, plan) in plans {
        let mut w = new_world(&fx, 2, default_policy());
        for (days, k, payload) in &plan {
            w.submit(kind(k), t(*days), payload.clone()).unwrap();
        }
        w.advance_to(t(45.0)).unwrap();
        let direct = w.state_hash();
        for e in w.event_log().iter() {
            assert_eq!(w.event_status(e.id), Some(EventStatus::Applied), "{name}");
        }
        w.check_field_consistency().unwrap();
        for back in [0.0, 5.0, 10.0, 15.0, 20.0, 25.0] {
            w.rewind_to(t(back)).unwrap();
            w.advance_to(t(45.0)).unwrap();
            assert_eq!(
                w.state_hash(),
                direct,
                "{name} : restauration à +{back} j puis rejeu"
            );
        }
        // Fils : mêmes bits.
        let mut other = new_world(&fx, 6, default_policy());
        for (days, k, payload) in &plan {
            other.submit(kind(k), t(*days), payload.clone()).unwrap();
        }
        assert_eq!(digest_after(&mut other, t(45.0)), direct, "{name} : 6 fils");
    }
}

#[test]
fn e5_without_a_primary_the_panel_has_no_heliocentric_state() {
    let fx = Fixture::load();
    let mut w = new_world(&fx, 2, default_policy());
    assert!(w.state_of(EARTH).unwrap().distance_to_sun_m.is_some());
    w.submit(kind("remove-body"), t(20.0), remove(SUN)).unwrap();
    w.advance_to(t(40.0)).unwrap();
    for id in [EARTH, MOON, tm_ids(&w)[0]] {
        let s = w.state_of(id).unwrap();
        assert!(s.heliocentric.is_none(), "{id:?}");
        assert!(s.distance_to_sun_m.is_none(), "{id:?}");
    }
    assert!(
        w.state_at(EARTH, t(30.0))
            .unwrap()
            .distance_to_sun_m
            .is_none()
    );
    assert_eq!(w.regions()[0].primary, None);
    // L'état local reste lisible et change avec le temps.
    assert_ne!(state_bits(&w, EARTH), Vec::<u64>::new());
}

#[test]
fn t18_the_report_of_a_massive_event_carries_the_out_of_domain_marks() {
    let fx = Fixture::load();
    let mut w = new_world(&fx, 2, default_policy());
    let gm = set_gm(&w, SUN, 3.0);
    let e = w.submit(kind("modify-body"), t(20.0), gm).unwrap();
    let report = w.advance_to(t(30.0)).unwrap();
    assert_eq!(w.event_status(e), Some(EventStatus::Applied));
    let warnings: Vec<String> = report
        .reports
        .iter()
        .flat_map(|(_, r)| r.warnings.iter().map(|k| k.0.to_string()))
        .collect();
    // Soleil x 3 : primaire au-delà de 2 GM nominal (condition 6) ; l'étoile reste dans 0,179 à 31 M☉ (condition 1 non).
    assert!(
        warnings.contains(&"event-warning-test-mass-accuracy".to_owned()),
        "{warnings:?}"
    );
    assert!(
        !warnings.contains(&"event-warning-star-mass-range".to_owned()),
        "{warnings:?}"
    );
    // Un retrait sans rien de hors domaine ne marque rien.
    let mut quiet = new_world(&fx, 2, default_policy());
    quiet
        .submit(kind("remove-body"), t(20.0), remove(MERCURY))
        .unwrap();
    let report = quiet.advance_to(t(30.0)).unwrap();
    assert!(report.reports.iter().all(|(_, r)| r.warnings.is_empty()));
}

#[test]
fn the_host_brings_the_clock_to_te_after_a_massive_event() {
    use pandora_world::HostNotice;
    use pandora_world::host::{HostCommand, spawn};
    use std::time::{Duration, Instant};

    let fx = Fixture::load();
    let mut w = new_world(&fx, 2, default_policy());
    w.submit(kind("remove-body"), t(5.0), remove(JUPITER))
        .unwrap();
    let host = spawn(w, Fixture::load().root, Arc::new(Fixture::load().ds)).unwrap();
    // Horloge lente (1 j/s) : la production avance de 0,25 s d'avance par rapport à la date présentée.
    host.send(HostCommand::SetWarp(86_400.0)).unwrap();
    let begun = Instant::now();
    let mut applied = false;
    while begun.elapsed() < Duration::from_secs(60) && !applied {
        applied = host
            .notices()
            .iter()
            .any(|n| matches!(n, HostNotice::EventApplied(_)));
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(applied, "événement massif appliqué par l'hôte");
    // Dès l'application, la date présentée est au moins `t_e` (jamais avant l'anneau vidé).
    let (present, _) = host.present_tdb_s();
    assert!(
        present >= t(5.0) - 1.0e-6,
        "date présentée {present} avant t_e"
    );
    let mut frame = FrameState {
        t_tdb_s: 0.0,
        objects: Vec::new(),
        test_mass_positions: Vec::new(),
        fidelity_by_region: Vec::new(),
    };
    assert!(host.latest_into(present, &mut frame) || frame.t_tdb_s >= t(5.0));
    assert!(frame.objects.iter().all(|o| o.id != JUPITER));
    host.stop().unwrap();
}
