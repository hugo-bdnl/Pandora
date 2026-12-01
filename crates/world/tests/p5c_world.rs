//! Lot P5c, niveau monde : ce qu'un changement de masse d'un corps massif entraîne (EF-17 loi de rayon, EF-18 relations
//! stellaires, EF-19 hors domaine), par `content::builtin()`, annulation, retour arrière, saut, déterminisme, recouvrement
//! (evenements-corps-massifs.md § 5.2 ; etoiles.md ; ADR-0012, ADR-0021).
//!
//! | Test | Exigence |
//! |---|---|
//! | `ef17_a_planet_keeps_its_density_unless_the_radius_is_kept` | EF-17, `TOL-27` ; rayon constant inchangé au bit ; défaut = densité constante |
//! | `ef18_the_sun_follows_the_relations_at_three_masses` | EF-18, `TOL-28` (formule 1e-12, table 1e-6) |
//! | `ef18_the_sun_modified_then_restored_returns_to_the_iau_nominal_values` | EF-18, Soleil remis à sa masse |
//! | `ef19_bounds_warn_outside_and_stay_silent_inside_and_values_are_speculative` | EF-19 : bornes exactes et voisines |
//! | `a_radius_that_grows_into_a_neighbour_becomes_impacts_at_te` | C10 (lot P6c2) : recouvrement = impacts à `t_e` |
//! | `undo_rewind_and_jump_after_a_stellar_mass_change_restore_every_field` | EF-15, EF-07, ADR-0012 |
//! | `a_mass_change_with_derived_quantities_is_deterministic_for_threads_and_cadence` | ENF-08 |
//! | `a_mass_change_keeps_the_original_radius_and_its_source` | ADR-0024, ENF-24, EF-44 : rayon d'origine, source, loi, événement |
//! | `an_extrapolated_star_keeps_the_out_of_domain_rule_and_the_original` | ADR-0024, D27 : « hors domaine » gardé |
//! | `cancel_restores_the_recomputed_quantities` | ADR-0024, CA-53 : valeurs sérialisées identiques |
//! | `the_state_hash_ignores_the_rule` | ADR-0024, D7 : provenance hors du hachage |

mod p5a_common;
mod support;

use p5a_common::{
    Fixture, all_objects, assert_same, default_policy, kind, new_bare_world, new_world,
    new_world_at, reference, t,
};
use pandora_content::stellar::{
    self, Domain, EXTRAPOLATED_REASON_KEY, LUMINOSITY_SUN_NOMINAL_W, RADIUS_SUN_NOMINAL_M,
    TEMPERATURE_SUN_NOMINAL_K, star_values, to_solar_masses,
};
use pandora_model::{
    BadgeKind, EventId, MessageKey, ModelId, ObjectId, Original, PropertyKey, Provenance, Quantity,
};
use pandora_sim::constants::{GM_SUN_NOMINAL_M3_PER_S2, GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 as G};
use pandora_world::{EventStatus, World};
use serde_json::{Value, json};

const SUN: ObjectId = ObjectId(0);
const EARTH: ObjectId = ObjectId(3);
/// `TOL-27`.
const TOL_27: f64 = 1.0e-12;
/// 2^(1/3) à 17 chiffres (Python 3, hors dépôt) : rapport des rayons pour une masse x 2 à densité constante.
const CBRT_2: f64 = 1.259_921_049_894_873_2;
/// `TOL-28` contre la formule, puis contre la table arrondie d'etoiles.md.
const TOL_28_FORMULA: f64 = 1.0e-12;
const TOL_28_TABLE: f64 = 1.0e-6;

fn prop(w: &World, id: ObjectId, key: &str) -> Quantity {
    w.objects().get(id).unwrap().properties[&PropertyKey::new(key)].clone()
}

/// Provenance de la loi qui a produit la grandeur : `rule` d'une grandeur « modifiée » (ADR-0024), sinon la provenance.
fn law(q: &Quantity) -> &Provenance {
    match &q.provenance {
        Provenance::Modified {
            rule: Some(rule), ..
        } => rule,
        other => other,
    }
}

fn has(w: &World, id: ObjectId, key: &str) -> bool {
    w.objects()
        .get(id)
        .unwrap()
        .properties
        .contains_key(&PropertyKey::new(key))
}

fn rel(measured: f64, reference: f64) -> f64 {
    (measured / reference - 1.0).abs()
}

fn mass_event(id: ObjectId, kg: f64, extra: Value) -> Value {
    let mut p =
        json!({ "object": id.0, "properties": [{ "key": "mass", "value_si": kg, "unit": "Kg" }] });
    if let Value::Object(fields) = extra {
        for (k, v) in fields {
            p[k] = v;
        }
    }
    p
}

fn gm_event(id: ObjectId, gm: f64) -> Value {
    json!({ "object": id.0, "properties": [{ "key": "gm", "value_si": gm, "unit": "M3PerS2" }] })
}

/// Un GM dont le rapport à `(GM)☉ᴺ` vaut exactement `solar_masses` (la multiplication puis la division peuvent
/// s'écarter d'un ulp : on corrige).
fn gm_for_solar(solar_masses: f64) -> f64 {
    let mut gm = solar_masses * GM_SUN_NOMINAL_M3_PER_S2;
    for _ in 0..8 {
        let seen = to_solar_masses(gm);
        if seen == solar_masses {
            break;
        }
        gm = if seen < solar_masses {
            gm.next_up()
        } else {
            gm.next_down()
        };
    }
    gm
}

/// Le premier GM, en s'éloignant de `solar_masses`, dont le rapport sort de `solar_masses`.
fn gm_just_beyond(solar_masses: f64, above: bool) -> f64 {
    let mut gm = gm_for_solar(solar_masses);
    loop {
        gm = if above { gm.next_up() } else { gm.next_down() };
        let seen = to_solar_masses(gm);
        if (above && seen > solar_masses) || (!above && seen < solar_masses) {
            return gm;
        }
    }
}

fn warnings_of(report: &pandora_world::AdvanceReport) -> Vec<String> {
    report
        .reports
        .iter()
        .flat_map(|(_, r)| r.warnings.iter().map(|k| k.0.to_string()))
        .collect()
}

fn speculative() -> Provenance {
    Provenance::Speculative {
        model: ModelId(stellar::MODEL_ID.to_owned()),
        reason: MessageKey::from_static(EXTRAPOLATED_REASON_KEY),
    }
}

/// Soleil ancré à `gm` dans un monde sans masse-test : `(monde, EventStatus, rapport)` après `t_e` + 2 jours.
fn sun_at(gm: f64) -> (World, Option<EventStatus>, pandora_world::AdvanceReport) {
    let fx = Fixture::load();
    let mut w = new_bare_world(&fx, 1);
    let e = w
        .submit(kind("modify-body"), t(5.0), gm_event(SUN, gm))
        .unwrap();
    let report = w.advance_to(t(7.0)).unwrap();
    let status = w.event_status(e);
    (w, status, report)
}

#[test]
fn ef17_a_planet_keeps_its_density_unless_the_radius_is_kept() {
    let fx = Fixture::load();
    let before = {
        let w = new_world(&fx, 2, default_policy());
        (prop(&w, EARTH, "radius"), prop(&w, EARTH, "gm"))
    };
    let kg = 8.0 * before.1.value_si / G;
    let run = |extra: Value| {
        let mut w = new_world(&fx, 2, default_policy());
        let e = w
            .submit(kind("modify-body"), t(20.0), mass_event(EARTH, kg, extra))
            .unwrap();
        w.advance_to(t(40.0)).unwrap();
        assert_eq!(w.event_status(e), Some(EventStatus::Applied));
        w.check_field_consistency().unwrap();
        w
    };
    // Planète sans choix explicite : densité constante, masse × 8, rayon × 2 (`TOL-27`).
    let by_default = run(json!({}));
    let radius = prop(&by_default, EARTH, "radius");
    assert!(
        rel(radius.value_si, 2.0 * before.0.value_si) <= TOL_27,
        "écart {:e}",
        rel(radius.value_si, 2.0 * before.0.value_si)
    );
    assert!(matches!(law(&radius), Provenance::Derived { .. }));
    assert!(
        rel(
            prop(&by_default, EARTH, "gm").value_si,
            8.0 * before.1.value_si
        ) < 1.0e-15
    );
    // Le choix explicite de la densité constante est le défaut.
    let explicit = run(json!({ "radius_law": "constant-density" }));
    assert_eq!(explicit.state_hash(), by_default.state_hash());
    assert_eq!(all_objects(&explicit), all_objects(&by_default));
    // Rayon constant : le rayon est inchangé AU BIT, provenance comprise ; seul le GM change.
    let kept = run(json!({ "radius_law": "constant-radius" }));
    let radius = prop(&kept, EARTH, "radius");
    assert_eq!(radius.value_si.to_bits(), before.0.value_si.to_bits());
    assert_eq!(radius, before.0);
    assert!(!has(&kept, EARTH, "luminosity"), "une planète n'a pas de L");
    assert_ne!(
        prop(&kept, EARTH, "gm").value_si.to_bits(),
        before.1.value_si.to_bits()
    );
}

/// Références Python 3 (hors dépôt) à 17 chiffres, Soleil ancré : (M en M☉, R en m, L en W, T en K).
const SUN_REFERENCE: [(f64, f64, f64, f64); 3] = [
    (
        0.5,
        297_355_645.034_954_6,
        1.293_191_341_505_090_7e25,
        3_785.052_825_629_886_7,
    ),
    (
        2.0,
        1_511_205_790.461_509_7,
        8.000_751_462_134_445e27,
        8_373.658_248_963_118,
    ),
    (
        10.0,
        3_763_249_181.645_085,
        3.630_545_871_030_488e30,
        24_490.961_521_612_62,
    ),
];
/// Table d'etoiles.md (« Soleil ancré »), arrondie : (M, L, R, T).
const SUN_TABLE: [(f64, f64, f64, f64); 3] = [
    (0.5, 1.293_191e25, 2.973_556e8, 3_785.052_8),
    (2.0, 8.000_751e27, 1.511_206e9, 8_373.658_2),
    (10.0, 3.630_546e30, 3.763_249e9, 24_490.961_5),
];

#[test]
fn ef18_the_sun_follows_the_relations_at_three_masses() {
    for ((m, r, l, tk), (_, tl, tr, tt)) in SUN_REFERENCE.into_iter().zip(SUN_TABLE) {
        let (w, status, _) = sun_at(gm_for_solar(m));
        assert_eq!(status, Some(EventStatus::Applied), "{m} M☉");
        w.check_field_consistency().unwrap();
        let (radius, lum, temp) = (
            prop(&w, SUN, "radius"),
            prop(&w, SUN, "luminosity"),
            prop(&w, SUN, "effective_temperature"),
        );
        let worst = [
            rel(radius.value_si, r),
            rel(lum.value_si, l),
            rel(temp.value_si, tk),
        ]
        .into_iter()
        .fold(0.0_f64, f64::max);
        assert!(worst <= TOL_28_FORMULA, "{m} M☉ : écart max {worst:e}");
        let worst_table = [
            rel(radius.value_si, tr),
            rel(lum.value_si, tl),
            rel(temp.value_si, tt),
        ]
        .into_iter()
        .fold(0.0_f64, f64::max);
        assert!(
            worst_table <= TOL_28_TABLE,
            "{m} M☉ : table {worst_table:e}"
        );
        // Les trois valeurs et le GM viennent du même événement ; unités SI.
        assert_eq!(
            (lum.unit, temp.unit),
            (pandora_model::Unit::W, pandora_model::Unit::K)
        );
        assert!(matches!(law(&radius), Provenance::Derived { .. }));
        assert!(matches!(lum.provenance, Provenance::Derived { .. }));
        assert!(matches!(temp.provenance, Provenance::Derived { .. }));
        // Le rayon du propagateur est celui du magasin (T15) : vérifié par `check_field_consistency`.
    }
}

#[test]
fn ef18_the_sun_modified_then_restored_returns_to_the_iau_nominal_values() {
    let fx = Fixture::load();
    let mut w = new_world(&fx, 2, default_policy());
    let original = prop(&w, SUN, "gm");
    let original_radius = prop(&w, SUN, "radius");
    assert!(
        !has(&w, SUN, "luminosity"),
        "les données du Soleil n'ont ni L ni T"
    );
    w.submit(
        kind("modify-body"),
        t(10.0),
        gm_event(SUN, gm_for_solar(2.0)),
    )
    .unwrap();
    // Remis à sa masse par `mass` (kg, `mu = G m`) : l'aller-retour des unités reste à l'ulp près.
    let back = w
        .submit(
            kind("modify-body"),
            t(20.0),
            mass_event(SUN, original.value_si / G, json!({})),
        )
        .unwrap();
    let report = w.advance_to(t(30.0)).unwrap();
    assert_eq!(w.event_status(back), Some(EventStatus::Applied));
    w.check_field_consistency().unwrap();
    let (r, l, tk) = (
        prop(&w, SUN, "radius").value_si,
        prop(&w, SUN, "luminosity").value_si,
        prop(&w, SUN, "effective_temperature").value_si,
    );
    assert!(
        rel(r, RADIUS_SUN_NOMINAL_M) <= TOL_28_FORMULA,
        "R {:e}",
        rel(r, RADIUS_SUN_NOMINAL_M)
    );
    assert!(
        rel(l, LUMINOSITY_SUN_NOMINAL_W) <= TOL_28_FORMULA,
        "L {:e}",
        rel(l, LUMINOSITY_SUN_NOMINAL_W)
    );
    assert!(
        rel(tk, TEMPERATURE_SUN_NOMINAL_K) <= TOL_28_FORMULA,
        "T {:e}",
        rel(tk, TEMPERATURE_SUN_NOMINAL_K)
    );
    // Le rayon de départ (données : 695 700 km) est aussi le rayon nominal.
    assert!(rel(original_radius.value_si, RADIUS_SUN_NOMINAL_M) <= TOL_28_FORMULA);
    // Dans le domaine tout du long : aucun avertissement stellaire.
    assert!(!warnings_of(&report).contains(&"event-warning-star-mass-range".to_owned()));
}

#[test]
fn ef19_bounds_warn_outside_and_stay_silent_inside_and_values_are_speculative() {
    // (nom, GM, avertissement attendu). Les voisins immédiats des bornes sont jugés par le rapport reconverti, comme
    // le monde et `stellar` : même résultat des deux côtés.
    let cases = [
        ("0,1 M☉", gm_for_solar(0.1), true),
        ("0,178 M☉", gm_for_solar(0.178), true),
        ("juste sous 0,179", gm_just_beyond(0.179, false), true),
        ("0,179 exact", gm_for_solar(0.179), false),
        ("1 M☉", gm_for_solar(1.0), false),
        ("31 exact", gm_for_solar(31.0), false),
        ("juste au-dessus de 31", gm_just_beyond(31.0, true), true),
        ("31,5 M☉", gm_for_solar(31.5), true),
        ("40 M☉", gm_for_solar(40.0), true),
    ];
    for (name, gm, warns) in cases {
        let expected_domain = star_values(gm, None).domain;
        assert_eq!(expected_domain != Domain::Inside, warns, "{name} : attente");
        let (w, status, report) = sun_at(gm);
        // L'événement est appliqué : la simulation n'est pas bloquée, elle avance après `t_e`.
        assert_eq!(status, Some(EventStatus::Applied), "{name}");
        assert!(w.time_tdb_s() >= t(7.0), "{name} : le temps avance");
        w.check_field_consistency().unwrap();
        let warnings = warnings_of(&report);
        assert_eq!(
            warnings.contains(&"event-warning-star-mass-range".to_owned()),
            warns,
            "{name} : {warnings:?}"
        );
        for key in ["radius", "luminosity", "effective_temperature"] {
            let q = prop(&w, SUN, key);
            assert!(q.value_si.is_finite() && q.value_si > 0.0, "{name} {key}");
            if warns {
                assert_eq!(law(&q), &speculative(), "{name} {key} : spéculatif");
            } else {
                assert!(
                    matches!(law(&q), Provenance::Derived { .. }),
                    "{name} {key}"
                );
            }
        }
    }
}

/// C10, lot P6c2 : un rayon qui grossit jusqu'à un voisin n'est plus refusé (`world-event-overlap` levé, décision O-2) :
/// l'événement est appliqué, et chaque recouvrement à `t_e` est un impact de simulation, appliqué après lui, de
/// survivant le primaire (Soleil) ou la Terre. Les impacts de `t_e` se suivent au même instant (la fusion agrandit le
/// survivant, qui peut en recouvrir un autre).
#[test]
fn a_radius_that_grows_into_a_neighbour_becomes_impacts_at_te() {
    let fx = Fixture::load();
    let mut base = new_world(&fx, 2, default_policy());
    base.advance_to(t(60.0)).unwrap();
    let earth_gm = prop(&base, EARTH, "gm").value_si;
    // Soleil à 10^33 kg (≈ 503 M☉) : la relation stellaire lui donne ~0,9 au, Mercure est dedans.
    // Terre × 3 × 10^5 : à densité constante son rayon dépasse la distance Terre-Lune.
    let cases = [
        (
            "Soleil à 10^33 kg (relation stellaire)",
            SUN,
            mass_event(SUN, 1.0e33, json!({})),
            ObjectId(1),
            t(60.0),
        ),
        (
            "Terre × 3e5 (densité constante par défaut)",
            EARTH,
            mass_event(EARTH, 3.0e5 * earth_gm / G, json!({})),
            ObjectId(4),
            t(60.0),
        ),
    ];
    for (name, survivor, payload, absorbed, until) in cases {
        let mut w = new_world(&fx, 2, default_policy());
        let e = w.submit(kind("modify-body"), t(30.0), payload).unwrap();
        let report = w.advance_to(until).unwrap();
        assert_eq!(w.event_status(e), Some(EventStatus::Applied), "{name}");
        let user_key = pandora_events::EventKey::from(w.event_log().get(e).unwrap());
        let impacts: Vec<_> = w
            .event_log()
            .iter()
            // Hors `dissolve-subsystem` (lot 1d d'E1.2) : un Soleil de 10^33 kg défait des systèmes de lunes, ce n'est pas un impact.
            .filter(|x| {
                x.origin == pandora_events::EventOrigin::Simulation
                    && x.kind.0 != "dissolve-subsystem"
            })
            .collect();
        for x in &impacts {
            println!(
                "{name} : impact {} +{:.6} j {}",
                x.id.0,
                (x.epoch_tdb_s - t(0.0)) / 86400.0,
                x.payload
            );
        }
        assert!(!impacts.is_empty(), "{name} : au moins un impact");
        assert_eq!(report.contacts.len(), impacts.len(), "{name} : rapport");
        let first = impacts[0];
        assert_eq!(
            first.epoch_tdb_s.to_bits(),
            t(30.0).to_bits(),
            "{name} : époque = t_e"
        );
        assert!(
            pandora_events::EventKey::from(first) > user_key,
            "{name} : après l'événement de l'utilisateur"
        );
        assert!(
            impacts.iter().any(|x| x.epoch_tdb_s == t(30.0)
                && x.payload["target"] == survivor.0
                && x.payload["projectile"] == absorbed.0),
            "{name} : {survivor:?} absorbe {absorbed:?} à t_e"
        );
        assert!(
            w.objects().get(absorbed).is_none(),
            "{name} : absorbé retiré"
        );
        for x in &impacts {
            assert_eq!(w.event_status(x.id), Some(EventStatus::Applied), "{name}");
        }
        w.check_field_consistency().unwrap();
        assert_ne!(w.state_hash(), base.state_hash(), "{name}");
    }
    // Contrôle positif : la même masse à RAYON CONSTANT ne recouvre rien (le refus vient bien du rayon dérivé).
    let mut ok = new_world(&fx, 2, default_policy());
    let e = ok
        .submit(
            kind("modify-body"),
            t(30.0),
            mass_event(
                EARTH,
                3.0e5 * earth_gm / G,
                json!({ "radius_law": "constant-radius" }),
            ),
        )
        .unwrap();
    ok.advance_to(t(31.0)).unwrap();
    assert_eq!(ok.event_status(e), Some(EventStatus::Applied));
    ok.check_field_consistency().unwrap();
    // Et un rayon dérivé qui ne recouvre rien passe, le rayon du propagateur suivant (Terre × 8 : R × 2).
    let mut small = new_world(&fx, 2, default_policy());
    let e = small
        .submit(
            kind("modify-body"),
            t(30.0),
            mass_event(EARTH, 8.0 * earth_gm / G, json!({})),
        )
        .unwrap();
    small.advance_to(t(40.0)).unwrap();
    assert_eq!(small.event_status(e), Some(EventStatus::Applied));
    small.check_field_consistency().unwrap();
}

#[test]
fn undo_rewind_and_jump_after_a_stellar_mass_change_restore_every_field() {
    let fx = Fixture::load();
    let half = |w: &World| gm_event(SUN, 0.5 * prop(w, SUN, "gm").value_si);
    let mut w = new_world(&fx, 2, default_policy());
    let payload = half(&w);
    let e = w.submit(kind("modify-body"), t(50.0), payload).unwrap();
    w.advance_to(t(130.0)).unwrap();
    assert_eq!(w.event_status(e), Some(EventStatus::Applied));
    w.check_field_consistency().unwrap();
    assert!(has(&w, SUN, "luminosity") && has(&w, SUN, "effective_temperature"));
    let direct = (w.state_hash(), all_objects(&w));
    // Retour arrière de part et d'autre de l'événement, puis rejeu : mêmes bits, mêmes objets (provenances comprises).
    for back in [10.0, 49.0, 50.0, 90.0] {
        w.rewind_to(t(back)).unwrap();
        w.check_field_consistency().unwrap();
        w.advance_to(t(130.0)).unwrap();
        assert_eq!(
            (w.state_hash(), all_objects(&w)),
            direct,
            "retour à +{back} j"
        );
    }
    // Monde de référence construit avec le même journal.
    let log = w.event_log().clone();
    let mut replayed = reference(&fx, 2, default_policy(), log);
    replayed.advance_to(t(130.0)).unwrap();
    assert_same(&w, &replayed, "rejeu du journal");
    // Saut confirmé (D57) : repart de Horizons, journal vidé, le rayon redevient la donnée réelle, ni L ni T.
    let target = t(500.0);
    let mut jumped = new_world(&fx, 2, default_policy());
    let payload = half(&jumped);
    jumped
        .submit(kind("modify-body"), t(50.0), payload)
        .unwrap();
    jumped.advance_to(t(130.0)).unwrap();
    jumped.jump_to_confirmed(&fx.root, &fx.ds, target).unwrap();
    let fresh = new_world_at(&fx, target, 2, default_policy());
    assert_eq!(jumped.state_hash(), fresh.state_hash(), "saut : hachage");
    assert_eq!(all_objects(&jumped), all_objects(&fresh), "saut : objets");
    assert!(!has(&jumped, SUN, "luminosity"));
    // Annulation : jamais eu lieu (GM, rayon, provenance, ni L ni T).
    w.cancel(e).unwrap();
    w.check_field_consistency().unwrap();
    let mut plain = new_world(&fx, 2, default_policy());
    plain.advance_to(t(130.0)).unwrap();
    assert_eq!(w.state_hash(), plain.state_hash(), "annulé : hachage");
    assert_eq!(all_objects(&w), all_objects(&plain), "annulé : objets");
    assert!(!has(&w, SUN, "luminosity") && !has(&w, SUN, "effective_temperature"));
    assert_eq!(
        prop(&w, SUN, "radius").value_si.to_bits(),
        prop(&plain, SUN, "radius").value_si.to_bits()
    );
    plain.advance_to(t(200.0)).unwrap();
    w.advance_to(t(200.0)).unwrap();
    assert_eq!(w.state_hash(), plain.state_hash(), "annulé, + 200 j");
}

#[test]
fn a_mass_change_with_derived_quantities_is_deterministic_for_threads_and_cadence() {
    let fx = Fixture::load();
    let run = |threads: usize, slices: u32| {
        let mut w = new_world(&fx, threads, default_policy());
        let earth_gm = prop(&w, EARTH, "gm").value_si;
        let sun_gm = prop(&w, SUN, "gm").value_si;
        w.submit(kind("modify-body"), t(33.3), gm_event(SUN, 1.5 * sun_gm))
            .unwrap();
        w.submit(
            kind("modify-body"),
            t(70.7),
            mass_event(EARTH, 2.0 * earth_gm / G, json!({})),
        )
        .unwrap();
        p5a_common::advance_sliced(&mut w, t(160.0), 160.0 / f64::from(slices), 0.0);
        w.check_field_consistency().unwrap();
        (w.state_hash(), all_objects(&w))
    };
    let base = run(1, 1);
    for (threads, slices) in [(2, 1), (3, 7), (6, 160)] {
        assert_eq!(
            run(threads, slices),
            base,
            "{threads} fils, {slices} tranches"
        );
    }
}

// ------------------------------------------------------------------------------------------------ ADR-0024 (U2p)

/// `(événement, original, loi)` de la provenance `Modified` d'une grandeur ; échoue sinon.
fn modified_parts(q: &Quantity) -> (EventId, &Original, Option<&Provenance>) {
    let Provenance::Modified {
        event,
        original,
        rule,
    } = &q.provenance
    else {
        panic!("provenance « modifié » attendue, reçu {:?}", q.provenance)
    };
    (*event, original.as_ref(), rule.as_deref())
}

#[test]
fn a_mass_change_keeps_the_original_radius_and_its_source() {
    let fx = Fixture::load();
    let before = {
        let w = new_world(&fx, 2, default_policy());
        (prop(&w, EARTH, "radius"), prop(&w, EARTH, "gm"))
    };
    // La donnée d'origine du rayon est réelle (Archinal et al. 2018) : sa source doit survivre au recalcul.
    assert!(matches!(before.0.provenance, Provenance::Real { .. }));
    let mut w = new_world(&fx, 2, default_policy());
    let e = w
        .submit(
            kind("modify-body"),
            t(20.0),
            mass_event(EARTH, 2.0 * before.1.value_si / G, json!({})),
        )
        .unwrap();
    w.advance_to(t(40.0)).unwrap();
    assert_eq!(w.event_status(e), Some(EventStatus::Applied));
    // Densité constante : R x 2^(1/3) (`TOL-27`).
    let radius = prop(&w, EARTH, "radius");
    assert!(rel(radius.value_si, before.0.value_si * CBRT_2) <= TOL_27);
    // Badge « modifié » (ADR-0024) ; événement, loi, valeur d'origine et source d'origine consultables.
    assert_eq!(radius.provenance.badge(), BadgeKind::Modified);
    let (event, original, rule) = modified_parts(&radius);
    assert_eq!(event, e, "l'événement de la modification");
    assert!(
        matches!(rule, Some(Provenance::Derived { model, .. }) if model.0 == "radius-constant-density"),
        "loi : {rule:?}"
    );
    assert_eq!(original, &Original::Quantity(before.0.clone()));
    assert_eq!(radius.provenance.origin(), Some(original));
    let Some(Original::Quantity(first)) = radius.provenance.origin() else {
        panic!("valeur d'origine absente")
    };
    assert_eq!(first.value_si.to_bits(), before.0.value_si.to_bits());
    assert!(matches!(first.provenance, Provenance::Real { .. }));
    assert_eq!(first.provenance, before.0.provenance, "source d'origine");
    // Le GM saisi reste « modifié » sans loi (valeur saisie).
    let gm = prop(&w, EARTH, "gm");
    let (gm_event, gm_original, gm_rule) = modified_parts(&gm);
    assert_eq!(gm_event, e);
    assert_eq!(gm_original, &Original::Quantity(before.1.clone()));
    assert!(gm_rule.is_none());
    // Une grandeur que la loi crée (absente avant) garde la provenance reçue : pas d'original à restituer.
    let (sun, _, _) = sun_at(gm_for_solar(2.0));
    assert!(matches!(
        prop(&sun, SUN, "luminosity").provenance,
        Provenance::Derived { .. }
    ));
    assert!(matches!(
        modified_parts(&prop(&sun, SUN, "radius")).2,
        Some(Provenance::Derived { .. })
    ));
    w.check_field_consistency().unwrap();
}

#[test]
fn an_extrapolated_star_keeps_the_out_of_domain_rule_and_the_original() {
    let fx = Fixture::load();
    let original_radius = prop(&new_world(&fx, 2, default_policy()), SUN, "radius");
    for solar in [0.1, 40.0] {
        let (w, status, _) = sun_at(gm_for_solar(solar));
        assert_eq!(status, Some(EventStatus::Applied), "{solar} M☉");
        let radius = prop(&w, SUN, "radius");
        let (_, original, rule) = modified_parts(&radius);
        // D27 : la loi « hors domaine » n'est pas perdue, avec son motif.
        assert_eq!(rule, Some(&speculative()), "{solar} M☉");
        assert_eq!(radius.provenance.badge(), BadgeKind::Modified);
        assert_eq!(original, &Original::Quantity(original_radius.clone()));
        // L et T n'existaient pas : provenance reçue telle quelle (spéculative).
        for key in ["luminosity", "effective_temperature"] {
            assert_eq!(prop(&w, SUN, key).provenance, speculative(), "{key}");
        }
    }
}

#[test]
fn cancel_restores_the_recomputed_quantities() {
    let fx = Fixture::load();
    let serialized = |w: &World| -> Vec<String> {
        w.objects()
            .iter()
            .map(|o| serde_json::to_string(o).unwrap())
            .collect()
    };
    let mut plain = new_world(&fx, 2, default_policy());
    plain.advance_to(t(130.0)).unwrap();
    let earth_gm = prop(&plain, EARTH, "gm").value_si;
    for payload in [
        gm_event(SUN, gm_for_solar(2.0)),
        gm_event(SUN, gm_for_solar(40.0)),
        mass_event(EARTH, 8.0 * earth_gm / G, json!({})),
    ] {
        let mut w = new_world(&fx, 2, default_policy());
        let e = w.submit(kind("modify-body"), t(50.0), payload).unwrap();
        w.advance_to(t(130.0)).unwrap();
        assert_ne!(serialized(&w), serialized(&plain), "l'événement agit");
        assert!(serialized(&w).iter().any(|s| s.contains("\"rule\"")));
        w.cancel(e).unwrap();
        // CA-53 : valeurs sérialisées identiques (grandeurs, provenances, lois comprises).
        assert_eq!(serialized(&w), serialized(&plain));
        assert!(!serialized(&w).iter().any(|s| s.contains("\"rule\"")));
    }
}

#[test]
fn the_state_hash_ignores_the_rule() {
    let fx = Fixture::load();
    let earth_gm = prop(&new_world(&fx, 2, default_policy()), EARTH, "gm").value_si;
    // A : le rayon est recalculé par la loi (provenance « modifié » avec `rule`).
    let mut law = new_world(&fx, 2, default_policy());
    law.submit(
        kind("modify-body"),
        t(20.0),
        gm_event(EARTH, 8.0 * earth_gm),
    )
    .unwrap();
    law.advance_to(t(40.0)).unwrap();
    let radius = prop(&law, EARTH, "radius");
    assert!(modified_parts(&radius).2.is_some());
    // B : mêmes valeurs, rayon saisi (provenance « modifié » sans `rule`).
    let mut typed = new_world(&fx, 2, default_policy());
    typed
        .submit(
            kind("modify-body"),
            t(20.0),
            json!({ "object": EARTH.0, "properties": [
                { "key": "gm", "value_si": 8.0 * earth_gm, "unit": "M3PerS2" },
                { "key": "radius", "value_si": radius.value_si, "unit": "M" } ] }),
        )
        .unwrap();
    typed.advance_to(t(40.0)).unwrap();
    let typed_radius = prop(&typed, EARTH, "radius");
    assert!(modified_parts(&typed_radius).2.is_none());
    assert_eq!(typed_radius.value_si.to_bits(), radius.value_si.to_bits());
    assert_ne!(
        all_objects(&law),
        all_objects(&typed),
        "les provenances diffèrent"
    );
    assert_eq!(law.state_hash(), typed.state_hash(), "hachage D7");
}
