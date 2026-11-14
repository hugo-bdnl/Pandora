//! Lot P6c2, niveau monde : contacts rendus par la région, événements `impact` d'origine `Simulation`, fusion parfaite et
//! rapport (plan-p6.md § P6c2, tests d1 à d6, d8, d16 ; la boucle, le journal et le retrait au retour arrière sont dans
//! `p6c_impacts_journal.rs`).
//!
//! | Test | Critère |
//! |---|---|
//! | d1 `d1_*` | météore (masse connue) sur la Lune : événement `impact`, origine `Simulation`, époque = `t_c`, rapport complet (EF-24, EF-26 à EF-29) |
//! | d2 `d2_*` | fusion masse-test → Lune, corps (GM de Mars) → Terre (cas B), comète → Soleil : masse, quantité de mouvement, barycentre, `TOL-21` |
//! | d3 `d3_*` | fusion massif–massif : bilan d'énergie N-corps, `TOL-23` |
//! | d4 `d4_*` | fusion avec le primaire : indice 0, identité, rayon par la relation stellaire |
//! | d5 `d5_*` | masse-test dans le Soleil : « sans surface solide », « hors domaine gazeux » |
//! | d6 `d6_*` | masse inconnue (D62) : absorption sans transfert ; masse d'impact d'Eros, `G × mass`, inconnue (A5) |
//! | d16 `d16_*` | survivant et cible des lois (A3) : masse-test plus lourde que la Lune, étoile de 2 M☉ sur le Soleil, deux massifs de même `μ` |
//! | d8 `d8_*` | une fusion qui recouvre un troisième corps : second impact au même `t_c` |

mod p6c_common;

use p6c_common::*;
use pandora_events::{EventEnvelope, Report};
use pandora_model::{ObjectId, Original, PropertyKey, Provenance, StateVector, Unit};
use pandora_sim::constants::{
    CONTACT_TIME_TOLERANCE_S, DAY_S, GM_SUN_M3_PER_S2, GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 as G,
};
use pandora_world::World;

/// `TOL-21` (tolerances.md) : `|ΔM| / M_total` et `|ΔP| / Σ|m_i v_i|`.
const TOL_21: f64 = 1.0e-12;
/// `TOL-22` : énergie dissipée contre `½ μ_red V_i²`.
const TOL_22: f64 = 1.0e-9;
/// `TOL-23` : résidu du bilan d'énergie N-corps rapporté à `Q_diss`.
const TOL_23: f64 = 1.0e-6;

fn meteor_props() -> Vec<(&'static str, f64, Unit)> {
    vec![("mass", 5.0e8, Unit::Kg), ("radius", 50.0, Unit::M)]
}

fn report_of<'a>(report: &'a pandora_world::AdvanceReport, e: &EventEnvelope) -> &'a Report {
    &report
        .reports
        .iter()
        .find(|(id, _)| *id == e.id)
        .expect("rapport de l'impact")
        .1
}

fn item(r: &Report, key: &str) -> Option<f64> {
    r.items
        .iter()
        .find(|(k, _)| k.0 == key)
        .map(|(_, q)| q.value_si)
}

fn warns(r: &Report, key: &str) -> bool {
    r.warnings.iter().any(|k| k.0 == key)
}

/// Le seul événement de simulation du journal.
fn one_impact(w: &World) -> EventEnvelope {
    let all = simulation_events(w);
    assert_eq!(all.len(), 1, "un impact attendu : {all:?}");
    all[0].clone()
}

// ------------------------------------------------------------------------------------------------------------- d1

#[test]
fn d1_a_meteor_on_the_moon_is_an_impact_event_of_the_simulation() {
    let mut objs = solar_scene();
    let strike = moon_strike(&objs, 100, &meteor_props(), 0.0);
    objs.push(strike);
    let (t_ref, ..) = first_contact(&mut *reference_region(&objs), DAY_S);
    let mut w = world_of(objs, 1);
    let report = w.advance_to(DAY_S).unwrap();
    let impact = one_impact(&w);
    assert_eq!(impact.kind.0, "impact");
    assert_eq!(impact.origin, pandora_events::EventOrigin::Simulation);
    assert!(
        impact.seq >= pandora_world::SIMULATION_SEQ_BASE,
        "bande haute"
    );
    assert_eq!(report.contacts, vec![impact.id]);
    assert_eq!(report.applied, vec![impact.id]);
    assert_eq!(
        (
            impact.payload["target"].as_u64(),
            impact.payload["projectile"].as_u64()
        ),
        (Some(MOON), Some(100))
    );
    let gap = (impact.epoch_tdb_s - t_ref).abs();
    println!(
        "d1 : t_c du monde = {:.6} s, de la région de référence = {t_ref:.6} s, |écart| = {gap:.3e} s",
        impact.epoch_tdb_s
    );
    assert!(
        gap <= CONTACT_TIME_TOLERANCE_S,
        "EF-24 : instant du contact"
    );
    // Le rapport est complet : géométrie, énergie, cratère, régime, débris (EF-26 à EF-29).
    let r = report_of(&report, &impact);
    for key in [
        "impact-speed",
        "impact-angle",
        "impact-energy",
        "impact-energy-tnt",
        "impact-mutual-potential",
        "impact-third-body-energy",
        "impact-angular-momentum",
        "crater-transient-diameter",
        "crater-transient-depth",
        "crater-final-diameter",
        "crater-excavated-mass",
        "regime-specific-energy",
        "debris-unbound-mass",
    ] {
        assert!(item(r, key).is_some(), "grandeur {key} du rapport");
    }
    assert!(warns(r, "impact-estimate"), "{:?}", r.warnings);
    // EF-26 : `Q_diss = ½ μ_red V_i²`, `TOL-22`.
    let (m_t, m_p) = (GM_MOON / G, 5.0e8);
    let speed = item(r, "impact-speed").unwrap();
    let q = 0.5 * (m_t * m_p / (m_t + m_p)) * speed * speed;
    let rel = (item(r, "impact-energy").unwrap() / q - 1.0).abs();
    println!(
        "d1 : vitesse d'impact {speed:.1} m/s, énergie {q:.4e} J, écart à la formule {rel:.2e} (TOL-22 {TOL_22:e})"
    );
    assert!(rel <= TOL_22);
    assert!(
        (5.3e3..5.7e3).contains(&speed),
        "vitesse d'approche 5 km/s accrue par la gravité : {speed}"
    );
    assert_eq!(
        w.event_status(impact.id),
        Some(pandora_world::EventStatus::Applied)
    );
    assert!(
        w.objects().get(ObjectId(100)).is_none(),
        "la masse-test est absorbée"
    );
    w.check_field_consistency().unwrap();
}

// ------------------------------------------------------------------------------------------------------------- d2

/// Avant l'impact (états exacts de la région de référence à `t_c`), puis `TOL-21` sur le monde après lui.
struct Case {
    name: &'static str,
    objects: Vec<(pandora_model::Object, StateVector)>,
    survivor: u64,
    absorbed: u64,
    until_s: f64,
}

fn mu_of(o: &pandora_model::Object) -> f64 {
    props_of(o).gm_m3_per_s2.max(
        o.properties
            .get(&pandora_model::PropertyKey::new("gm"))
            .map_or(0.0, |q| q.value_si),
    )
}

/// Vérifie la fusion (`TOL-21`) ; rend `(t_c, μ_s, μ_a, états avant)`.
fn check_merge(c: &Case) -> (World, f64, [StateVector; 2]) {
    let mut reference = reference_region(&c.objects);
    let (t_c, a, b, sa, sb) = first_contact(&mut *reference, c.until_s);
    let ids = (c.objects[a].0.id.0, c.objects[b].0.id.0);
    assert!(
        ids == (c.survivor, c.absorbed) || ids == (c.absorbed, c.survivor),
        "{} : paire {ids:?}",
        c.name
    );
    let (before_s, before_a) = if ids.0 == c.survivor {
        (sa, sb)
    } else {
        (sb, sa)
    };
    let object = |id| &c.objects.iter().find(|(o, _)| o.id.0 == id).unwrap().0;
    let (mu_s, mu_a) = (mu_of(object(c.survivor)), mu_of(object(c.absorbed)));
    let mut w = world_of(c.objects.clone(), 1);
    w.advance_to(c.until_s).unwrap();
    let impact = simulation_events(&w).into_iter().next().expect("impact");
    assert_eq!(
        impact.payload["target"], c.survivor,
        "{} : survivant",
        c.name
    );
    assert_eq!(
        impact.payload["projectile"], c.absorbed,
        "{} : absorbé",
        c.name
    );
    assert!(
        (impact.epoch_tdb_s - t_c).abs() <= CONTACT_TIME_TOLERANCE_S,
        "{}",
        c.name
    );
    let after = w
        .local_state_of(ObjectId(c.survivor), impact.epoch_tdb_s)
        .unwrap();
    let mu = mu_s + mu_a;
    // Masse : le `gm` du survivant est la somme, au bit près ; |ΔM| / M_total.
    let gm_after = quantity_of(&w, c.survivor, "gm").unwrap();
    let dm = (gm_after - mu).abs() / mu;
    // Quantité de mouvement : |ΔP| / Σ|m_i v_i| (le facteur G se simplifie) ; barycentre.
    let (mut dp2, mut scale) = (0.0_f64, 0.0_f64);
    let mut dx = 0.0_f64;
    for k in 0..3 {
        let p_before = mu_s * before_s.velocity_m_per_s[k] + mu_a * before_a.velocity_m_per_s[k];
        dp2 += {
            let d = mu * after.velocity_m_per_s[k] - p_before;
            d * d
        };
        let x = (mu_s * before_s.position_m[k] + mu_a * before_a.position_m[k]) / mu;
        dx = dx.max((after.position_m[k] - x).abs());
    }
    scale += mu_s * norm(before_s.velocity_m_per_s) + mu_a * norm(before_a.velocity_m_per_s);
    let dp = dp2.sqrt() / scale;
    println!(
        "{} : t_c = {t_c:.3} s, |ΔM|/M = {dm:.2e}, |ΔP|/Σ|mv| = {dp:.2e} (TOL-21 {TOL_21:e}), |Δ barycentre| = {dx:.2e} m",
        c.name
    );
    assert!(dm <= TOL_21, "{} : |ΔM|/M = {dm:e}", c.name);
    assert!(dp <= TOL_21, "{} : |ΔP|/Σ|mv| = {dp:e}", c.name);
    assert!(
        dx <= 4.0 * f64::EPSILON * norm(after.position_m).max(1.0),
        "{} : barycentre {dx:e} m",
        c.name
    );
    assert!(
        w.objects().get(ObjectId(c.absorbed)).is_none(),
        "{} : absorbé retiré",
        c.name
    );
    w.check_field_consistency().unwrap();
    (w, t_c, [before_s, before_a])
}

fn mars_on_earth() -> Case {
    let mut objects = solar_scene();
    let earth = state_in(&objects, EARTH);
    // Corps de la masse de Mars qui arrive sur la Terre à 10 km/s (cas B d'impacts.md).
    let mars = massive(
        3,
        "planet",
        GM_MARS,
        R_MARS_M,
        st(
            add(earth.position_m, [0.0, 0.0, 1.0e8]),
            sub(earth.velocity_m_per_s, [0.0, 0.0, 1.0e4]),
        ),
    );
    objects.push(mars);
    Case {
        name: "d2 corps (GM de Mars) sur la Terre",
        objects,
        survivor: EARTH,
        absorbed: 3,
        until_s: DAY_S,
    }
}

#[test]
fn d2_a_perfect_merge_conserves_mass_momentum_and_barycentre() {
    let mut moon = solar_scene();
    let strike = moon_strike(&moon, 100, &meteor_props(), 0.0);
    moon.push(strike);
    let mut comet = solar_scene();
    comet.push(sun_fall(
        100,
        &[("mass", 1.0e13, Unit::Kg), ("radius", 1.0e3, Unit::M)],
        0.5 * R_SUN_M,
    ));
    for case in [
        Case {
            name: "d2 masse-test sur la Lune",
            objects: moon,
            survivor: MOON,
            absorbed: 100,
            until_s: DAY_S,
        },
        mars_on_earth(),
        Case {
            name: "d2 comète sur le Soleil",
            objects: comet,
            survivor: SUN,
            absorbed: 100,
            until_s: 120.0 * DAY_S,
        },
    ] {
        check_merge(&case);
    }
}

#[test]
fn a_merge_keeps_the_target_original_gm() {
    let case = mars_on_earth();
    let initial = case
        .objects
        .iter()
        .find(|(o, _)| o.id.0 == case.survivor)
        .unwrap()
        .0
        .properties[&PropertyKey::new("gm")]
        .clone();
    let (w, _, _) = check_merge(&case);
    let impact = simulation_events(&w).into_iter().next().expect("impact");
    let gm = &w.objects().get(ObjectId(case.survivor)).unwrap().properties[&PropertyKey::new("gm")];
    let Provenance::Modified {
        event,
        original,
        rule,
    } = &gm.provenance
    else {
        panic!(
            "GM de la cible : provenance « modifié » attendue, reçu {:?}",
            gm.provenance
        )
    };
    assert_eq!(*event, impact.id, "l'événement de la fusion");
    // La valeur d'avant la fusion et sa source, pas la valeur fusionnée.
    assert_eq!(original.as_ref(), &Original::Quantity(initial.clone()));
    assert_eq!(gm.provenance.origin(), Some(original.as_ref()));
    assert!(gm.value_si > initial.value_si);
    // La loi : la fusion parfaite, entrées conservées.
    assert!(
        matches!(rule.as_deref(), Some(Provenance::Derived { model, .. }) if model.0 == "impact-perfect-merge"),
        "loi : {rule:?}"
    );
}

// ------------------------------------------------------------------------------------------------------------- d3

/// `E = Σ ½ m_i v_i² − Σ_{i<j} G m_i m_j / r_ij` des corps massifs (états `(μ, état)`), J.
fn energy_j(bodies: &[(f64, StateVector)]) -> f64 {
    let kinetic: f64 = bodies
        .iter()
        .map(|(mu, s)| {
            0.5 * (mu / G) * {
                let v = norm(s.velocity_m_per_s);
                v * v
            }
        })
        .sum();
    let mut potential = 0.0;
    for (i, (mu_i, s_i)) in bodies.iter().enumerate() {
        for (mu_j, s_j) in &bodies[i + 1..] {
            potential -= mu_i * mu_j / G / norm(sub(s_i.position_m, s_j.position_m));
        }
    }
    kinetic + potential
}

#[test]
fn d3_a_massive_pair_merge_closes_the_n_body_energy_balance() {
    let case = mars_on_earth();
    let mut reference = reference_region(&case.objects);
    let (t_c, ..) = first_contact(&mut *reference, DAY_S);
    let massive_ids = [SUN, EARTH, MOON, 3];
    let mus: Vec<f64> = massive_ids
        .iter()
        .map(|id| mu_of(&case.objects.iter().find(|(o, _)| o.id.0 == *id).unwrap().0))
        .collect();
    let before: Vec<(f64, StateVector)> = massive_ids
        .iter()
        .zip(&mus)
        .enumerate()
        .map(|(local, (_, mu))| (*mu, reference.state(local, t_c).unwrap()))
        .collect();
    let mut w = world_of(case.objects.clone(), 1);
    let report = w.advance_to(DAY_S).unwrap();
    let impact = one_impact(&w);
    let after: Vec<(f64, StateVector)> = [SUN, EARTH, MOON]
        .iter()
        .map(|id| {
            (
                quantity_of(&w, *id, "gm").unwrap(),
                w.local_state_of(ObjectId(*id), t_c).unwrap(),
            )
        })
        .collect();
    let q_diss = item(report_of(&report, &impact), "impact-energy").expect("Q_diss");
    let (mu_t, mu_p) = (mus[1], mus[3]);
    let potential = mu_t * mu_p / G / (R_EARTH_M + R_MARS_M);
    let balance = energy_j(&after) - energy_j(&before) + q_diss - potential;
    let rel = balance.abs() / q_diss;
    println!(
        "d3 : E_avant = {:.6e} J, E_après = {:.6e} J, Q_diss = {q_diss:.6e} J, résidu / Q_diss = {rel:.3e} (TOL-23 {TOL_23:e})",
        energy_j(&before),
        energy_j(&after)
    );
    assert!(rel <= TOL_23, "TOL-23 : {rel:e}");
}

// ------------------------------------------------------------------------------------------------------------- d4

#[test]
fn d4_a_merge_with_the_primary_keeps_its_identity_index_and_stellar_radius() {
    use pandora_content::stellar::{SUN_ANCHOR, star_values};
    let mut objects = solar_scene();
    let body = massive(
        3,
        "planet",
        0.02 * GM_SUN_M3_PER_S2,
        5.0e8,
        st([1.6e9, 0.0, 0.0], [-2.0e5, 0.0, 0.0]),
    );
    objects.push(body);
    let sun_before = objects[0].0.clone();
    let mut w = world_of(objects, 2);
    w.advance_to(DAY_S).unwrap();
    let impact = one_impact(&w);
    assert_eq!(
        (
            impact.payload["target"].as_u64(),
            impact.payload["projectile"].as_u64()
        ),
        (Some(SUN), Some(3)),
        "le primaire survit"
    );
    let sun = w.objects().get(ObjectId(SUN)).expect("le Soleil subsiste");
    assert_eq!(
        (&sun.category, &sun.name, &sun.horizons_id),
        (
            &sun_before.category,
            &sun_before.name,
            &sun_before.horizons_id
        )
    );
    let mu = GM_SUN_M3_PER_S2 + 0.02 * GM_SUN_M3_PER_S2;
    assert_eq!(
        quantity_of(&w, SUN, "gm"),
        Some(mu),
        "μ = somme, au bit près"
    );
    // Rayon, luminosité et température : la relation stellaire à la masse fusionnée, Soleil ancré (EF-18).
    let values = star_values(mu, Some(&SUN_ANCHOR));
    assert_eq!(quantity_of(&w, SUN, "radius"), Some(values.radius_m));
    assert_eq!(
        quantity_of(&w, SUN, "luminosity"),
        Some(values.luminosity_w)
    );
    assert_eq!(
        quantity_of(&w, SUN, "effective_temperature"),
        Some(values.effective_temperature_k)
    );
    // Primaire de la région inchangé, indice 0 et 1PN : champ massif cohérent (le 1PN suit le primaire).
    assert_eq!(w.regions()[0].primary, Some(ObjectId(SUN)));
    w.check_field_consistency().unwrap();
    assert!(w.state_of(ObjectId(SUN)).is_some());
}

// ------------------------------------------------------------------------------------------------------------- d5

#[test]
fn d5_a_test_mass_entering_the_sun_has_no_solid_surface_and_a_gaseous_regime() {
    let mut objects = solar_scene();
    objects.push(sun_fall(
        100,
        &[("mass", 1.0e13, Unit::Kg), ("radius", 1.0e3, Unit::M)],
        0.5 * R_SUN_M,
    ));
    let mut w = world_of(objects, 1);
    let report = w.advance_to(120.0 * DAY_S).unwrap();
    let impact = one_impact(&w);
    assert_eq!(impact.payload["target"], SUN);
    let r = report_of(&report, &impact);
    println!(
        "d5 : mentions {:?}",
        r.warnings.iter().map(|k| k.0.as_ref()).collect::<Vec<_>>()
    );
    assert!(warns(r, "impact-crater-not-applicable-no-solid-surface"));
    assert!(warns(r, "impact-regime-gaseous-out-of-domain"));
    assert!(item(r, "crater-transient-diameter").is_none());
    assert!(
        item(r, "impact-speed").unwrap() > 5.0e5,
        "chute dans le Soleil : plus de 500 km/s"
    );
}

// ------------------------------------------------------------------------------------------------------------- d6

#[test]
fn d6_an_unknown_mass_is_absorbed_without_transfer_and_the_moon_is_untouched() {
    let mut objects = solar_scene();
    let strike = moon_strike(&objects, 100, &[("radius", 50.0, Unit::M)], 0.0);
    objects.push(strike);
    let moon_before = objects[2].0.clone();
    // Référence : la région seule, contact résolu puis retrait de la masse-test (ce que fait l'absorption).
    let mut reference = reference_region(&objects);
    let (t_c, _, b, ..) = first_contact(&mut *reference, DAY_S);
    reference
        .apply(
            &pandora_events::Change::RemoveObject { id: ObjectId(100) },
            Some(b),
        )
        .unwrap();
    let later = t_c + 3600.0;
    reference.advance_to(later).unwrap();
    let mut w = world_of(objects, 1);
    let report = w.advance_to(later).unwrap();
    let impact = one_impact(&w);
    let r = report_of(&report, &impact);
    assert!(warns(r, "impact-mass-unknown"), "{:?}", r.warnings);
    assert!(item(r, "impact-speed").is_some() && item(r, "impact-energy").is_none());
    assert!(
        w.objects().get(ObjectId(100)).is_none(),
        "la masse-test a disparu"
    );
    assert_eq!(
        w.objects().get(ObjectId(MOON)),
        Some(&moon_before),
        "la Lune est inchangée (objet)"
    );
    // Le massif suit la référence (retrait seul) bit à bit.
    for (local, id) in [SUN, EARTH, MOON].into_iter().enumerate() {
        let (a, b) = (
            w.local_state_of(ObjectId(id), later).unwrap(),
            reference.state(local, later).unwrap(),
        );
        assert_eq!(
            a.position_m.map(f64::to_bits),
            b.position_m.map(f64::to_bits),
            "corps {id} : état bit à bit"
        );
    }
}

#[test]
fn d6_the_impact_mass_follows_the_a5_rule_in_the_world() {
    // (propriétés de la masse-test, masse d'impact attendue ; None : inconnue)
    type Variant = (&'static str, Vec<(&'static str, f64, Unit)>, Option<f64>);
    let variants: [Variant; 3] = [
        (
            "Eros : gm",
            vec![
                ("gm", 446_300.0, Unit::M3PerS2),
                ("mass", 6.7e15, Unit::Kg),
                ("radius", 8.0e3, Unit::M),
            ],
            Some(446_300.0),
        ),
        (
            "gm = 0 et mass = 1e12 kg",
            vec![
                ("gm", 0.0, Unit::M3PerS2),
                ("mass", 1.0e12, Unit::Kg),
                ("radius", 100.0, Unit::M),
            ],
            Some(G * 1.0e12),
        ),
        ("ni l'un ni l'autre", vec![("radius", 100.0, Unit::M)], None),
    ];
    for (name, props, expected) in variants {
        let mut objects = solar_scene();
        let strike = moon_strike(&objects, 100, &props, 0.0);
        objects.push(strike);
        let mut w = world_of(objects, 1);
        w.advance_to(DAY_S).unwrap();
        let after = quantity_of(&w, MOON, "gm").unwrap();
        match expected {
            Some(mu) => assert_eq!(after, GM_MOON + mu, "{name}"),
            None => assert_eq!(after, GM_MOON, "{name} : absorption, Lune inchangée"),
        }
        one_impact(&w);
    }
}

// ------------------------------------------------------------------------------------------------------------ d16

#[test]
fn d16_a_test_mass_heavier_than_the_moon_leaves_the_moon_as_survivor() {
    let mut objects = solar_scene();
    let strike = moon_strike(
        &objects,
        100,
        &[("mass", 1.0e24, Unit::Kg), ("radius", 5.0e5, Unit::M)],
        0.0,
    );
    objects.push(strike);
    let moon_before = objects[2].0.clone();
    let mut w = world_of(objects, 1);
    let report = w.advance_to(DAY_S).unwrap();
    let impact = one_impact(&w);
    assert_eq!(impact.payload["target"], MOON, "le corps massif survit");
    let moon = w.objects().get(ObjectId(MOON)).unwrap();
    assert_eq!(
        (&moon.category, &moon.name),
        (&moon_before.category, &moon_before.name)
    );
    assert_eq!(
        quantity_of(&w, MOON, "gm"),
        Some(GM_MOON + G * 1.0e24),
        "μ = somme"
    );
    let r = report_of(&report, &impact);
    assert!(warns(r, "impact-survivor-lighter"), "{:?}", r.warnings);
}

#[test]
fn d16_a_two_solar_mass_star_on_the_sun_leaves_the_sun_as_survivor() {
    let mut objects = solar_scene();
    let star = massive(
        3,
        "star",
        2.0 * GM_SUN_M3_PER_S2,
        1.0e9,
        st([4.0e9, 0.0, 0.0], [-3.0e5, 0.0, 0.0]),
    );
    objects.push(star);
    let mut w = world_of(objects, 1);
    let report = w.advance_to(DAY_S).unwrap();
    let impact = one_impact(&w);
    assert_eq!(
        (
            impact.payload["target"].as_u64(),
            impact.payload["projectile"].as_u64()
        ),
        (Some(SUN), Some(3)),
        "le primaire survit même plus léger"
    );
    let r = report_of(&report, &impact);
    assert!(warns(r, "impact-survivor-lighter"), "{:?}", r.warnings);
    assert!(
        warns(r, "impact-regime-gaseous-out-of-domain"),
        "{:?}",
        r.warnings
    );
    assert_eq!(w.regions()[0].primary, Some(ObjectId(SUN)));
    assert_eq!(
        quantity_of(&w, SUN, "gm"),
        Some(GM_SUN_M3_PER_S2 + 2.0 * GM_SUN_M3_PER_S2)
    );
    w.check_field_consistency().unwrap();
}

#[test]
fn d16_two_massive_bodies_of_the_same_mu_keep_the_smaller_object_id() {
    let mut objects = solar_scene();
    let orbit = circular(&objects[0].1, GM_SUN_M3_PER_S2, 2.0 * AU_M, 1.0);
    let v = orbit.velocity_m_per_s;
    let toward = |sign: f64| {
        let e = [cos_phase(), sin_phase(), 0.0];
        sub(v, e.map(|c| sign * 1.0e3 * c))
    };
    // Deux corps de même `μ`, sur la même orbite, à 3e6 m l'un de l'autre, qui se rapprochent à 2 km/s.
    let e = [cos_phase(), sin_phase(), 0.0];
    objects.push(massive(
        6,
        "planet",
        1.0e13,
        1.0e6,
        st(add(orbit.position_m, e.map(|c| 3.0e6 * c)), toward(1.0)),
    ));
    objects.push(massive(
        5,
        "planet",
        1.0e13,
        1.0e6,
        st(orbit.position_m, toward(-1.0)),
    ));
    let mut w = world_of(objects, 1);
    w.advance_to(DAY_S).unwrap();
    let impact = one_impact(&w);
    assert_eq!(
        (
            impact.payload["target"].as_u64(),
            impact.payload["projectile"].as_u64()
        ),
        (Some(5), Some(6)),
        "à `μ` égal, le plus petit identifiant survit"
    );
    assert_eq!(quantity_of(&w, 5, "gm"), Some(2.0e13));
}

fn cos_phase() -> f64 {
    pandora_sim::det_math::cos(1.0)
}

fn sin_phase() -> f64 {
    pandora_sim::det_math::sin(1.0)
}

use pandora_sim::constants::AU_M;

// ------------------------------------------------------------------------------------------------------------- d8

#[test]
fn d8_a_merge_that_overlaps_a_third_body_gives_a_second_impact_at_the_same_instant() {
    let mut objects = solar_scene();
    let earth = state_in(&objects, EARTH);
    let v_c = (GM_EARTH / 7.0e6).sqrt();
    // A : GM 0,1 GM_Terre, 8 000 km de rayon, arrive par +x à 30 km/s ; C : astéroïde sur orbite circulaire autour de la
    // Terre à 7 000 km, côté -x, hors de la sphère (6 381 km) mais dans celle du corps fusionné (9 170 km).
    objects.push(massive(
        3,
        "planet",
        0.1 * GM_EARTH,
        8.0e6,
        st(
            add(earth.position_m, [1.74e7, 0.0, 0.0]),
            sub(earth.velocity_m_per_s, [3.0e4, 0.0, 0.0]),
        ),
    ));
    objects.push(massive(
        4,
        "asteroid",
        1.0e10,
        1.0e4,
        st(
            add(earth.position_m, [-7.0e6, 0.0, 0.0]),
            add(earth.velocity_m_per_s, [0.0, -v_c, 0.0]),
        ),
    ));
    let mut w = world_of(objects, 1);
    w.advance_to(DAY_S).unwrap();
    let impacts = simulation_events(&w);
    assert_eq!(impacts.len(), 2, "{impacts:?}");
    let pairs: Vec<_> = impacts
        .iter()
        .map(|e| {
            (
                e.payload["target"].as_u64().unwrap(),
                e.payload["projectile"].as_u64().unwrap(),
            )
        })
        .collect();
    println!(
        "d8 : impacts {pairs:?} à {:?} s",
        impacts.iter().map(|e| e.epoch_tdb_s).collect::<Vec<_>>()
    );
    assert_eq!(pairs, vec![(EARTH, 3), (EARTH, 4)]);
    assert_eq!(
        impacts[0].epoch_tdb_s.to_bits(),
        impacts[1].epoch_tdb_s.to_bits(),
        "même t_c"
    );
    assert!(
        pandora_events::EventKey::from(&impacts[0]) < pandora_events::EventKey::from(&impacts[1])
    );
    for e in &impacts {
        assert_eq!(
            w.event_status(e.id),
            Some(pandora_world::EventStatus::Applied)
        );
    }
    let gm = quantity_of(&w, EARTH, "gm").unwrap();
    let expected = GM_EARTH + 0.1 * GM_EARTH + 1.0e10;
    assert!(
        (gm / expected - 1.0).abs() <= 4.0 * f64::EPSILON,
        "μ = somme : {gm} contre {expected}"
    );
    w.check_field_consistency().unwrap();
}
