//! Lot P7, CA-51 (volet noyau) : critère d'ENF-22 par appels directs (le chemin par événement `set-fidelity` est
//! prouvé par P5). Preuves d'ADR-0013 : (1) deux mondes, avec et sans région fictive à 1 pc, hachage et états du
//! système solaire identiques bit à bit ; (2) changement de niveau par appel direct au propagateur : saut <= 1 m ;
//! (3) niveau de chaque région publié.
//!
//! Le « système solaire » est ici un propagateur `NBody` de test (`support::DriftNBody`) : le branchement du vrai
//! `NBodyRegion` est le lot P3. Ce que l'on prouve est l'indépendance des régions dans `World`.

mod support;

use pandora_coords::UniversePos;
use pandora_coords::glam::DVec3;
use pandora_events::Change;
use pandora_model::galactic::solar_system_origin;
use pandora_model::{
    Fidelity, ModelId, ObjectId, ObjectStore, PropertyKey, Provenance, Region, RegionId,
    StateVector, Unit,
};
use pandora_sim::constants::{AU_M, GM_SUN_M3_PER_S2};
use pandora_world::WorldError;
use pandora_world::region::{AnalyticRegion, FrozenRegion, RegionPropagator};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::world::{RegionSlot, World, WorldConfig};
use support::{DriftNBody, bits, empty_frame, object, quantity, registry, state};

const PARSEC_M: f64 = 3.085_677_581e16;
/// Saut de position toléré au passage de niveau (ENF-22, `docs/00-cadrage/exigences.md`).
const ENF_22_JUMP_M: f64 = 1.0;
const GM_STAR: f64 = 1.2e20;

fn cfg() -> WorldConfig {
    WorldConfig {
        snapshot_policy: SnapshotPolicy::default(),
        threads: 1,
    }
}

fn circular_speed(gm: f64, r: f64) -> f64 {
    (gm / r).sqrt()
}

/// Soleil (0), Terre (1), Mars (2) : région 0, N-corps de test.
fn solar_objects() -> Vec<pandora_model::Object> {
    vec![
        object(0, "star", "Sun", 0, GM_SUN_M3_PER_S2, 6.957e8),
        object(1, "planet", "Earth", 0, 3.986_004_418e14, 6.371e6),
        object(2, "planet", "Mars", 0, 4.282_837e13, 3.3895e6),
    ]
}

fn solar_states() -> Vec<StateVector> {
    vec![
        state([0.0; 3], [0.0; 3]),
        state(
            [AU_M, 0.0, 0.0],
            [0.0, circular_speed(GM_SUN_M3_PER_S2, AU_M) * 1.01, 0.0],
        ),
        state(
            [0.0, 1.52 * AU_M, 0.0],
            [-circular_speed(GM_SUN_M3_PER_S2, 1.52 * AU_M), 0.0, 0.0],
        ),
    ]
}

fn solar_slot(t0: f64) -> RegionSlot {
    RegionSlot {
        region: Region {
            id: RegionId(0),
            name: "solar-system".into(),
            origin: solar_system_origin(),
            fidelity: Fidelity::NBody,
            primary: Some(ObjectId(0)),
        },
        propagator: Box::new(DriftNBody::new(t0, solar_states())),
        locals: vec![ObjectId(0), ObjectId(1), ObjectId(2)],
    }
}

/// Système fictif à 1 pc : une étoile (100) et une planète (101).
fn fictitious_objects() -> Vec<pandora_model::Object> {
    vec![
        object(100, "star", "Fictive A", 1, GM_STAR, 7.0e8),
        object(101, "planet", "Fictive A b", 1, 3.0e14, 6.0e6),
    ]
}

fn fictitious_states() -> Vec<StateVector> {
    let r = 1.2e11;
    vec![
        state([0.0; 3], [0.0; 3]),
        state([r, 0.0, 0.0], [0.0, circular_speed(GM_STAR, r), 0.0]),
    ]
}

fn fictitious_region(level: Fidelity) -> Region {
    Region {
        id: RegionId(1),
        name: "fictive-1pc".into(),
        origin: solar_system_origin()
            .try_add(DVec3::new(PARSEC_M, 0.0, 0.0))
            .unwrap(),
        fidelity: level,
        primary: Some(ObjectId(100)),
    }
}

fn fictitious_slot(level: Fidelity, t0: f64) -> RegionSlot {
    let propagator: Box<dyn RegionPropagator> = match level {
        Fidelity::Analytic => {
            Box::new(AnalyticRegion::new(t0, 0, GM_STAR, fictitious_states()).unwrap())
        }
        Fidelity::Frozen => Box::new(FrozenRegion::new(t0, fictitious_states()).unwrap()),
        Fidelity::NBody => Box::new(DriftNBody::new(t0, fictitious_states())),
    };
    RegionSlot {
        region: fictitious_region(level),
        propagator,
        locals: vec![ObjectId(100), ObjectId(101)],
    }
}

fn store_of(objects: impl IntoIterator<Item = pandora_model::Object>) -> ObjectStore {
    let reg = registry();
    objects
        .into_iter()
        .fold(ObjectStore::empty(), |s, o| s.with_object(o, &reg).unwrap())
}

fn solar_world(t0: f64) -> World {
    World::from_parts(
        registry(),
        store_of(solar_objects()),
        vec![solar_slot(t0)],
        t0,
        cfg(),
    )
    .unwrap()
}

fn world_with_fictitious(level: Fidelity, t0: f64) -> World {
    let store = store_of(solar_objects().into_iter().chain(fictitious_objects()));
    World::from_parts(
        registry(),
        store,
        vec![solar_slot(t0), fictitious_slot(level, t0)],
        t0,
        cfg(),
    )
    .unwrap()
}

#[test]
fn solar_region_is_bit_identical_with_or_without_a_fictitious_region() {
    for level in [Fidelity::Analytic, Fidelity::Frozen, Fidelity::NBody] {
        let mut alone = solar_world(0.0);
        let mut with = world_with_fictitious(level, 0.0);
        assert_ne!(
            alone.state_hash(),
            with.state_hash(),
            "la région fictive est bien dans le hachage du monde"
        );
        for t in [0.0, 1000.0, 12_345.5, 86_400.0 * 30.0, 86_400.0 * 400.25] {
            alone.advance_to(t).unwrap();
            with.advance_to(t).unwrap();
            assert_eq!(
                alone.region_hash(RegionId(0)).unwrap(),
                with.region_hash(RegionId(0)).unwrap(),
                "niveau fictif {level:?}, t = {t}"
            );
            for id in 0..3 {
                let (a, b) = (
                    alone.state_of(ObjectId(id)).unwrap(),
                    with.state_of(ObjectId(id)).unwrap(),
                );
                assert_eq!(a, b, "objet {id}, niveau fictif {level:?}, t = {t}");
                assert_eq!(
                    bits(a.heliocentric.unwrap().position_m),
                    bits(b.heliocentric.unwrap().position_m)
                );
            }
        }
        // Les échantillons publiés du système solaire sont identiques aussi.
        let (mut fa, mut fb) = (empty_frame(), empty_frame());
        alone.publish(alone.time_tdb_s(), &mut fa).unwrap();
        with.publish(with.time_tdb_s(), &mut fb).unwrap();
        let solar_in_b: Vec<_> = fb
            .objects
            .iter()
            .filter(|o| o.id.0 < 100)
            .cloned()
            .collect();
        assert_eq!(fa.objects, solar_in_b);
    }
}

#[test]
fn each_regions_fidelity_is_a_published_datum() {
    let w = world_with_fictitious(Fidelity::Analytic, 0.0);
    let regions: Vec<_> = w.regions().iter().map(|r| (r.id, r.fidelity)).collect();
    assert_eq!(
        regions,
        [
            (RegionId(0), Fidelity::NBody),
            (RegionId(1), Fidelity::Analytic)
        ]
    );
    let mut frame = empty_frame();
    w.publish(0.0, &mut frame).unwrap();
    assert_eq!(frame.fidelity_by_region, regions);
    assert_eq!(frame.t_tdb_s, 0.0);
    // 3 + 2 objets, aucune masse-test.
    assert_eq!(frame.objects.len(), 5);
    assert!(frame.test_mass_positions.is_empty());
}

#[test]
fn analytic_region_one_parsec_away_keeps_millimetre_relative_positions() {
    let mut w = world_with_fictitious(Fidelity::Analytic, 0.0);
    for t in [0.0, 3.0e6, 1.0e8] {
        w.advance_to(t).unwrap();
        let star = w.state_of(ObjectId(100)).unwrap();
        let planet = w.state_of(ObjectId(101)).unwrap();
        // Distance relative dans l'univers contre le même vecteur dans le repère local de la région.
        let universe_delta = UniversePos::delta_m(star.position, planet.position);
        let local_delta = DVec3::from_array(planet.heliocentric.unwrap().position_m);
        assert!(
            (universe_delta - local_delta).abs().max_element() <= 1.0e-3,
            "t = {t}"
        );
        // Orbite circulaire : la distance reste le rayon d'origine (TOL-16, |dr|/a).
        assert!(
            (planet.distance_to_sun_m.unwrap() - 1.2e11).abs() / 1.2e11 <= 1.0e-10,
            "t = {t}"
        );
        assert_eq!(planet.model, ModelId("kepler-conic".into()));
    }
    // Le système fictif est bien à ~1 pc du système solaire.
    let sun = w.state_of(ObjectId(0)).unwrap();
    let star = w.state_of(ObjectId(100)).unwrap();
    let d = UniversePos::delta_m(sun.position, star.position).length();
    assert!((d - PARSEC_M).abs() / PARSEC_M <= 1.0e-6, "{d}");
}

#[test]
fn changing_level_by_direct_call_jumps_by_at_most_one_metre() {
    // N-corps -> analytique -> figé -> analytique, à l'instant du changement de niveau.
    let t_switch = 5.0e5;
    let mut nbody = DriftNBody::new(0.0, solar_states());
    nbody.advance_to(t_switch).unwrap();
    let before: Vec<StateVector> = (0..3).map(|i| nbody.state(i, t_switch).unwrap()).collect();

    let analytic = AnalyticRegion::new(t_switch, 0, GM_SUN_M3_PER_S2, before.clone()).unwrap();
    assert_eq!(analytic.fidelity(), Fidelity::Analytic);
    let mut worst = 0.0_f64;
    for (i, b) in before.iter().enumerate() {
        let a = analytic.state(i, t_switch).unwrap();
        for k in 0..3 {
            worst = worst.max((a.position_m[k] - b.position_m[k]).abs());
        }
        // La vitesse est reprise aussi (pas seulement la position).
        assert!(
            (0..3).all(|k| (a.velocity_m_per_s[k] - b.velocity_m_per_s[k]).abs() <= 1.0e-6),
            "vitesse de l'objet {i}"
        );
    }
    println!("saut de position N-corps -> analytique : {worst:e} m");
    assert!(worst <= ENF_22_JUMP_M, "saut {worst} m");

    // Analytique -> figé : recopie exacte.
    let analytic_states: Vec<StateVector> = (0..3)
        .map(|i| analytic.state(i, t_switch).unwrap())
        .collect();
    let frozen = FrozenRegion::new(t_switch, analytic_states.clone()).unwrap();
    assert_eq!(frozen.fidelity(), Fidelity::Frozen);
    for (i, s) in analytic_states.iter().enumerate() {
        assert_eq!(frozen.state(i, t_switch).unwrap(), *s);
        // Le temps n'a pas d'effet sur un état figé.
        assert_eq!(frozen.state(i, t_switch + 1.0e9).unwrap(), *s);
    }
    // Figé -> analytique : même saut borné.
    let back = AnalyticRegion::new(t_switch, 0, GM_SUN_M3_PER_S2, analytic_states.clone()).unwrap();
    for (i, s) in analytic_states.iter().enumerate() {
        let b = back.state(i, t_switch).unwrap();
        assert!((0..3).all(|k| (b.position_m[k] - s.position_m[k]).abs() <= ENF_22_JUMP_M));
    }
}

/// TOL-42 (`docs/physics/tolerances.md`) : `|dr|/a <= 20 eps (1 + 0,05/(1 - e)) + 8 pi eps N`, N = nombre de périodes.
fn tol_42(e: f64, periods: f64) -> f64 {
    let eps = f64::EPSILON;
    20.0 * eps * (1.0 + 0.05 / (1.0 - e)) + 8.0 * std::f64::consts::PI * eps * periods
}

#[test]
fn kepler_propagation_matches_the_stored_high_precision_reference() {
    // Fixture produite par `tools/physics-lab/kepler_reference.py` (mpmath, 50 chiffres), jamais par le simulateur :
    // instants non multiples de la période, jusqu'à 10^5 périodes, e de 0,0167 à 0,999 999.
    let text = include_str!("fixtures/kepler_reference.txt");
    let mut worst_ratio = 0.0_f64;
    let mut cases = 0;
    for line in text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
    {
        let v: Vec<f64> = line
            .split_whitespace()
            .map(|x| x.parse().unwrap())
            .collect();
        let el = pandora_sim::ConicElements {
            a_m: v[0],
            e: v[1],
            i_rad: v[2],
            raan_rad: v[3],
            arg_periapsis_rad: v[4],
            mean_anomaly_at_epoch_rad: v[5],
            epoch_tdb_s: 0.0,
            mu_m3_per_s2: v[6],
        };
        let (t, period, reference) = (v[7], v[8], [v[9], v[10], v[11]]);
        let (r, _) = pandora_sim::state_from_elements(&el, t).unwrap();
        let d = (0..3)
            .map(|k| (r[k] - reference[k]) * (r[k] - reference[k]))
            .sum::<f64>()
            .sqrt();
        let bound = tol_42(el.e, t / period);
        worst_ratio = worst_ratio.max(d / el.a_m / bound);
        assert!(
            d / el.a_m <= bound,
            "e = {}, t/P = {}: {} > {bound}",
            el.e,
            t / period,
            d / el.a_m
        );
        cases += 1;
    }
    println!("TOL-42 : {cases} cas, pire |dr|/a rapporté à la borne = {worst_ratio:.3}");
    assert_eq!(cases, 36);
}

#[test]
fn analytic_region_follows_the_closed_form_over_many_periods() {
    let r = 1.2e11;
    let period = 2.0 * std::f64::consts::PI * (r * r * r / GM_STAR).sqrt();
    let mut region = AnalyticRegion::new(0.0, 0, GM_STAR, fictitious_states()).unwrap();
    for n in [1.0, 10.0, 1000.0, 100_000.0] {
        let t = n * period;
        region.advance_to(t).unwrap();
        let s = region.state(1, t).unwrap();
        let start = fictitious_states()[1].position_m;
        let d = (0..3)
            .map(|k| (s.position_m[k] - start[k]) * (s.position_m[k] - start[k]))
            .sum::<f64>()
            .sqrt();
        let tolerance = tol_42(0.0, n);
        assert!(d / r <= tolerance, "n = {n}, d/a = {} > {tolerance}", d / r);
    }
}

#[test]
fn analytic_snapshot_restores_the_exact_state() {
    let mut region = AnalyticRegion::new(0.0, 0, GM_STAR, fictitious_states()).unwrap();
    region.advance_to(1.0e6).unwrap();
    let snap = region.snapshot();
    assert!(snap.bytes() > 0);
    let hash = |r: &AnalyticRegion| {
        let mut h = sha2::Sha256::default();
        r.hash_into(&mut h);
        sha2::Digest::finalize(h)
    };
    let before = hash(&region);
    region.advance_to(9.0e6).unwrap();
    region
        .apply(
            &Change::SetState {
                id: ObjectId(101),
                state: state([2.0e11, 0.0, 0.0], [0.0, 1.0e4, 0.0]),
            },
            Some(1),
        )
        .unwrap();
    assert_ne!(hash(&region), before);
    region.restore(snap.as_ref()).unwrap();
    assert_eq!(hash(&region), before);
    assert_eq!(region.time_tdb_s(), 1.0e6);
    // Un snapshot d'un autre propagateur est refusé, pas ignoré.
    let other = FrozenRegion::new(0.0, fictitious_states())
        .unwrap()
        .snapshot();
    assert!(region.restore(other.as_ref()).is_err());
}

#[test]
fn analytic_apply_keeps_the_state_continuous_at_the_event_instant() {
    let mut region = AnalyticRegion::new(0.0, 0, GM_STAR, fictitious_states()).unwrap();
    region.advance_to(2.0e6).unwrap();
    let before = region.state(1, 2.0e6).unwrap();

    // Changement de GM du primaire : l'état à t_e est conservé, l'orbite change ensuite.
    let new_gm = quantity(GM_STAR * 1.5, Unit::M3PerS2, support::SRC_EPHEMERIS);
    region
        .apply(
            &Change::SetProperty {
                id: ObjectId(100),
                key: PropertyKey::new("gm"),
                quantity: new_gm,
            },
            Some(0),
        )
        .unwrap();
    let after = region.state(1, 2.0e6).unwrap();
    assert!((0..3).all(|k| (after.position_m[k] - before.position_m[k]).abs() <= ENF_22_JUMP_M));
    let later = region.state(1, 9.0e6).unwrap();
    let mut unchanged = AnalyticRegion::new(0.0, 0, GM_STAR, fictitious_states()).unwrap();
    unchanged.advance_to(9.0e6).unwrap();
    assert_ne!(
        later.position_m,
        unchanged.state(1, 9.0e6).unwrap().position_m
    );

    // Ajout puis retrait d'un objet : les indices locaux se décalent comme dans un `Vec`.
    let extra = state(
        [1.8e11, 0.0, 0.0],
        [0.0, circular_speed(GM_STAR * 1.5, 1.8e11), 0.0],
    );
    let add = Change::AddObject {
        object: object(102, "planet", "c", 1, 1.0e14, 1.0e6),
        state: Some(extra),
    };
    region.apply(&add, None).unwrap();
    let c = region.state(2, 2.0e6).unwrap();
    assert!((0..3).all(|k| (c.position_m[k] - extra.position_m[k]).abs() <= ENF_22_JUMP_M));
    region
        .apply(&Change::RemoveObject { id: ObjectId(101) }, Some(1))
        .unwrap();
    let shifted = region.state(1, 2.0e6).unwrap();
    assert!((0..3).all(|k| (shifted.position_m[k] - extra.position_m[k]).abs() <= ENF_22_JUMP_M));
    assert!(
        region.state(2, 2.0e6).is_err(),
        "plus que deux objets locaux"
    );
    // Retirer le primaire d'une région analytique n'est pas pris en charge : erreur, pas de silence.
    assert!(
        region
            .apply(&Change::RemoveObject { id: ObjectId(100) }, Some(0))
            .is_err()
    );
}

#[test]
fn regions_reject_invalid_inputs_and_backwards_time() {
    assert!(
        AnalyticRegion::new(0.0, 0, GM_STAR, vec![state([f64::NAN, 0.0, 0.0], [0.0; 3])]).is_err()
    );
    assert!(
        AnalyticRegion::new(0.0, 5, GM_STAR, fictitious_states()).is_err(),
        "primaire hors de la liste"
    );
    assert!(
        AnalyticRegion::new(0.0, 0, 0.0, fictitious_states()).is_err(),
        "GM nul"
    );
    assert!(FrozenRegion::new(f64::INFINITY, fictitious_states()).is_err());
    // Objet sur le primaire : état non conique.
    let on_primary = vec![state([0.0; 3], [0.0; 3]), state([0.0; 3], [1.0, 0.0, 0.0])];
    assert!(AnalyticRegion::new(0.0, 0, GM_STAR, on_primary).is_err());

    let mut region = AnalyticRegion::new(10.0, 0, GM_STAR, fictitious_states()).unwrap();
    assert!(matches!(
        region.advance_to(5.0),
        Err(WorldError::OutOfRange(_))
    ));
    assert!(matches!(
        region.advance_to(f64::NAN),
        Err(WorldError::OutOfRange(_))
    ));
    assert!(region.advance_to(10.0).is_ok());
    assert!(region.state(7, 10.0).is_err());
    let mut frozen = FrozenRegion::new(10.0, fictitious_states()).unwrap();
    assert!(matches!(
        frozen.advance_to(5.0),
        Err(WorldError::OutOfRange(_))
    ));
}

#[test]
fn world_refuses_inconsistent_compositions() {
    let store = || store_of(solar_objects());
    // Niveau déclaré différent de celui du propagateur.
    let mut slot = solar_slot(0.0);
    slot.region.fidelity = Fidelity::Analytic;
    assert!(World::from_parts(registry(), store(), vec![slot], 0.0, cfg()).is_err());
    // Objet du magasin placé dans aucune région.
    let mut slot = solar_slot(0.0);
    slot.locals.pop();
    slot.propagator = Box::new(DriftNBody::new(0.0, solar_states()[..2].to_vec()));
    assert!(World::from_parts(registry(), store(), vec![slot], 0.0, cfg()).is_err());
    // Objet placé dans deux régions.
    let dup = RegionSlot {
        region: Region {
            id: RegionId(1),
            ..fictitious_region(Fidelity::Frozen)
        },
        propagator: Box::new(FrozenRegion::new(0.0, vec![state([0.0; 3], [0.0; 3])]).unwrap()),
        locals: vec![ObjectId(1)],
    };
    assert!(
        World::from_parts(registry(), store(), vec![solar_slot(0.0), dup], 0.0, cfg()).is_err()
    );
    // Horloge du propagateur différente de celle du monde.
    assert!(World::from_parts(registry(), store(), vec![solar_slot(0.0)], 10.0, cfg()).is_err());
    // Régions dans le désordre.
    let both = store_of(solar_objects().into_iter().chain(fictitious_objects()));
    let in_order = vec![solar_slot(0.0), fictitious_slot(Fidelity::Frozen, 0.0)];
    assert!(World::from_parts(registry(), both.clone(), in_order, 0.0, cfg()).is_ok());
    let reversed = vec![fictitious_slot(Fidelity::Frozen, 0.0), solar_slot(0.0)];
    assert!(World::from_parts(registry(), both, reversed, 0.0, cfg()).is_err());
}

#[test]
fn world_time_only_moves_forward() {
    let mut w = solar_world(100.0);
    assert_eq!(w.time_tdb_s(), 100.0);
    assert!(matches!(w.advance_to(50.0), Err(WorldError::OutOfRange(_))));
    assert!(matches!(
        w.advance_to(f64::NAN),
        Err(WorldError::OutOfRange(_))
    ));
    let report = w.advance_to(100.0).unwrap();
    assert!(report.applied.is_empty() && report.contacts.is_empty());
    w.advance_to(2500.0).unwrap();
    assert_eq!(w.time_tdb_s(), 2500.0);
}

#[test]
fn provenance_of_a_propagated_state_names_its_region_model() {
    let w = world_with_fictitious(Fidelity::Analytic, 0.0);
    let s = w.state_of(ObjectId(101)).unwrap();
    assert!(
        matches!(s.provenance, Provenance::Real { .. }),
        "provenance de l'état à l'ancre"
    );
    assert_eq!(s.model, ModelId("kepler-conic".into()));
    assert_eq!(
        w.state_of(ObjectId(0)).unwrap().model,
        ModelId("drift-test".into())
    );
    assert!(w.state_of(ObjectId(999)).is_none());
}

#[test]
fn world_checks_every_local_has_a_state_and_the_analytic_primary_matches_the_region() {
    let both = || store_of(solar_objects().into_iter().chain(fictitious_objects()));
    // Un local sans état dans le propagateur.
    let mut short = solar_slot(0.0);
    short.propagator = Box::new(DriftNBody::new(0.0, solar_states()[..2].to_vec()));
    let slots = vec![short, fictitious_slot(Fidelity::Frozen, 0.0)];
    assert!(World::from_parts(registry(), both(), slots, 0.0, cfg()).is_err());
    // Primaire de la région analytique différent de `Region.primary`.
    let mut wrong = fictitious_slot(Fidelity::Analytic, 0.0);
    wrong.region.primary = Some(ObjectId(101));
    let slots = vec![solar_slot(0.0), wrong];
    assert!(World::from_parts(registry(), both(), slots, 0.0, cfg()).is_err());
    // Région analytique sans primaire déclaré.
    let mut none = fictitious_slot(Fidelity::Analytic, 0.0);
    none.region.primary = None;
    let slots = vec![solar_slot(0.0), none];
    assert!(World::from_parts(registry(), both(), slots, 0.0, cfg()).is_err());
}

#[test]
fn replacing_the_analytic_primary_keeps_the_absolute_state_of_the_orbiters() {
    let mut region = AnalyticRegion::new(0.0, 0, GM_STAR, fictitious_states()).unwrap();
    region.advance_to(2.0e6).unwrap();
    let before = region.state(1, 2.0e6).unwrap();
    let moved = state([3.0e9, -2.0e9, 1.0e9], [5.0, -3.0, 2.0]);
    region
        .apply(
            &Change::SetState {
                id: ObjectId(100),
                state: moved,
            },
            Some(0),
        )
        .unwrap();
    assert_eq!(region.state(0, 2.0e6).unwrap(), moved);
    let after = region.state(1, 2.0e6).unwrap();
    for k in 0..3 {
        assert!((after.position_m[k] - before.position_m[k]).abs() <= ENF_22_JUMP_M);
        assert!((after.velocity_m_per_s[k] - before.velocity_m_per_s[k]).abs() <= 1.0e-6);
    }
    // Tout ou rien : un primaire qui rend une orbite rectiligne et non liée est refusé, la région ne change pas.
    let digest = |r: &AnalyticRegion| {
        let mut h = sha2::Sha256::default();
        r.hash_into(&mut h);
        sha2::Digest::finalize(h)
    };
    let reference = digest(&region);
    let mut runaway = region.state(1, 2.0e6).unwrap();
    runaway.position_m[0] -= 1.0e11;
    runaway.velocity_m_per_s[0] -= 1.0e6;
    assert!(
        region
            .apply(
                &Change::SetState {
                    id: ObjectId(100),
                    state: runaway
                },
                Some(0)
            )
            .is_err()
    );
    assert_eq!(digest(&region), reference);
}
