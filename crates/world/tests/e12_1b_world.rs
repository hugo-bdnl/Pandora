//! Lot 1b d'E1.2 : le terme zonal J2 / J4 dans le monde à 26 corps (EF-04 (3), CA-111, D113).
//!
//! | Test | Critère |
//! |---|---|
//! | `the_zonal_term_acts_in_the_26_body_world_and_conserves_momentum` | J2 actif : les lunes s'écartent d'un monde sans J2 ; quantité de mouvement conservée à l'arrondi |
//! | `ca111_after_a_mass_or_radius_event_the_constants_are_unchanged_and_marked_not_recomputed` | EF-16 sur Saturne : J2, J4, `R_ref` bit-identiques, statut « non recalculé » ; annulation : statut d'origine |
//! | `ca111_the_pole_is_bit_identical_around_each_of_the_four_event_types` | EF-16, EF-20, EF-21 à EF-23, impact : pôle de chacun des 8 corps aplatis |
//! | `a_removal_keeps_the_zonal_field_on_the_right_bodies` | retrait d'un corps : le J2 de Saturne agit toujours sur Titan, ses `ΔJ_n` aussi (remappage des indices) |
//! | `a_rewind_after_a_removal_is_bit_exact_with_the_zonal_field` | retour arrière à travers un retrait : hachage égal à la marche directe |

mod support;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use pandora_data::{DataRoot, DataSet, load, locate_root};
use pandora_events::EventKind;
use pandora_model::galactic::solar_system_origin;
use pandora_model::{Fidelity, ObjectId, PropertyKey};
use pandora_scenario::Settings;
use pandora_sim::constants::DAY_S;
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::world::solar_nbody_region;
use pandora_world::{
    GameMeta, SolarBuild, World, WorldConfig, ZonalStatus, solar_initial_conditions,
};
use serde_json::{Value, json};

/// 2026-01-01 00:00 TDB.
const T0_2026: f64 = 820_497_600.0;
const OBJECT_PLACEHOLDER: u64 = 1 << 32;

fn real() -> (DataRoot, DataSet) {
    let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = locate_root(Some(&dir), Path::new(".")).expect("racine des données");
    let ds = load(&root).expect("chargement");
    (root, ds)
}

fn config() -> WorldConfig {
    WorldConfig {
        snapshot_policy: SnapshotPolicy::default(),
        threads: 1,
    }
}

fn world(root: &DataRoot, ds: &DataSet) -> World {
    let solar = SolarBuild {
        root,
        ds,
        test_masses: None,
        origin: solar_system_origin(),
        cfg: config(),
    };
    let registries = Arc::new(pandora_content::builtin().expect("registres livrés"));
    // Lot 1d : ces tests portent sur le terme zonal du GLOBAL (lot 1b) : le bloc de 26 corps, référence conservée.
    World::new_solar_single_block(registries, &solar, T0_2026, &mut |_| {})
        .expect("monde à 26 corps")
}

/// Même monde SANS corps aplati (liste vidée avant la construction) : le témoin « sans J2 ».
fn world_without_j2(root: &DataRoot, ds: &DataSet) -> World {
    let mut init =
        solar_initial_conditions(root, ds, None, T0_2026, 1, &mut |_| {}).expect("conditions");
    init.oblate.clear();
    let registries = pandora_content::builtin().expect("registres livrés");
    World::new_with_factory(
        registries.categories.clone(),
        init,
        solar_system_origin(),
        config(),
        |build| solar_nbody_region(build, 1),
    )
    .expect("monde sans J2")
}

fn id_of(w: &World, name: &str) -> ObjectId {
    w.objects()
        .iter()
        .find(|o| o.name == name)
        .unwrap_or_else(|| panic!("objet {name}"))
        .id
}

fn local(w: &World, id: ObjectId) -> [f64; 3] {
    w.state_of(id).expect("état").local.position_m
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn norm(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

/// Séparation lune-planète vue du monde, m.
fn separation(w: &World, moon: &str, planet: &str) -> [f64; 3] {
    sub(local(w, id_of(w, moon)), local(w, id_of(w, planet)))
}

fn at(days: f64) -> f64 {
    T0_2026 + days * DAY_S
}

fn kind(k: &str) -> EventKind {
    EventKind(k.to_owned())
}

fn gm_of(w: &World, id: ObjectId) -> f64 {
    w.objects().get(id).unwrap().properties[&PropertyKey::new("gm")].value_si
}

fn mass_event(id: ObjectId, gm: f64) -> Value {
    // Le magasin porte le GM (EF-16 « masse » : le GM du corps, la masse en est déduite).
    json!({ "object": id.0, "properties": [{ "key": "gm", "value_si": gm, "unit": "M3PerS2" }] })
}

fn radius_event(id: ObjectId, m: f64) -> Value {
    json!({ "object": id.0, "properties": [{ "key": "radius", "value_si": m, "unit": "M" }] })
}

fn remove_event(id: ObjectId) -> Value {
    json!({ "object": id.0 })
}

fn spawn_event(mass_kg: f64, radius_m: f64, at: [f64; 3], v: [f64; 3]) -> Value {
    json!({
        "object": OBJECT_PLACEHOLDER, "kind": "planet", "name": "Créé", "region": 0,
        "mass_kg": mass_kg, "radius_m": radius_m,
        "trajectory": { "frame": "barycentric", "state": { "position_m": at, "velocity_m_per_s": v } },
    })
}

#[test]
fn the_zonal_term_acts_in_the_26_body_world_and_conserves_momentum() {
    let (root, ds) = real();
    let (mut with, mut without) = (world(&root, &ds), world_without_j2(&root, &ds));
    // Même état de départ, bit à bit, pour tous les objets (le hachage D7 couvre le champ zonal depuis la revue du lot 1g,
    // m2 : il ne peut plus servir de preuve d'égalité d'état).
    let ids: Vec<ObjectId> = with.objects().iter().map(|o| o.id).collect();
    assert_eq!(
        ids,
        without.objects().iter().map(|o| o.id).collect::<Vec<_>>(),
        "mêmes objets"
    );
    for &id in &ids {
        let (a, b) = (with.state_of(id), without.state_of(id));
        let bits = |s: Option<_>| {
            s.map(|s: pandora_model::SelectedState| {
                let v = s.local;
                v.position_m
                    .iter()
                    .chain(v.velocity_m_per_s.iter())
                    .map(|x| x.to_bits())
                    .collect::<Vec<u64>>()
            })
        };
        assert_eq!(bits(a), bits(b), "même état de départ (objet {})", id.0);
        assert_eq!(
            gm_of(&with, id).to_bits(),
            gm_of(&without, id).to_bits(),
            "même GM (objet {})",
            id.0
        );
    }
    assert_ne!(
        with.state_hash(),
        without.state_hash(),
        "le champ zonal est dans le hachage"
    );
    with.advance_to(at(10.0)).unwrap();
    without.advance_to(at(10.0)).unwrap();
    assert_ne!(with.state_hash(), without.state_hash());
    // Lune, Io, Titan : l'écart d'avec le monde sans J2 est celui de l'aplatissement (mesuré, rapporté).
    for (moon, planet) in [
        ("Moon", "Earth"),
        ("Io", "Jupiter"),
        ("Titan", "Saturn"),
        ("Triton", "Neptune"),
    ] {
        let d = norm(sub(
            separation(&with, moon, planet),
            separation(&without, moon, planet),
        ));
        println!("J2 actif contre sans J2, {moon} à + 10 j : écart de séparation {d:.4e} m");
        assert!(d > 1.0, "{moon} : le J2 n'a aucun effet ({d} m)");
    }
    // Quantité de mouvement `sum gm_i v_i` (repère du monde) : la réaction du zonal sur la planète la conserve ; la dérive du
    // monde avec J2 reste au niveau de celle du monde sans J2 (arrondi de l'intégration).
    let momentum = |w: &World| {
        let mut p = [0.0; 3];
        for o in w.objects().iter() {
            let gm = o.properties[&PropertyKey::new("gm")].value_si;
            let v = w.state_of(o.id).unwrap().local.velocity_m_per_s;
            for c in 0..3 {
                p[c] += gm * v[c];
            }
        }
        p
    };
    let scale = {
        let mut s = 0.0;
        for o in with.objects().iter() {
            let gm = o.properties[&PropertyKey::new("gm")].value_si;
            s += gm * norm(with.state_of(o.id).unwrap().local.velocity_m_per_s);
        }
        s
    };
    let (pw, po) = (momentum(&with), momentum(&without));
    let drift = norm(sub(pw, po)) / scale;
    println!("écart de quantité de mouvement avec / sans J2 : {drift:.3e} (relatif à sum gm |v|)");
    assert!(drift < 1.0e-12, "{drift}");
}

#[test]
fn ca111_after_a_mass_or_radius_event_the_constants_are_unchanged_and_marked_not_recomputed() {
    let (root, ds) = real();
    let mut w = world(&root, &ds);
    let saturn = id_of(&w, "Saturn");
    let bits = |c: &pandora_world::ZonalConstants| {
        (
            c.r_ref_m.value_si.to_bits(),
            c.j2.value_si.to_bits(),
            c.j4.as_ref().map(|q| q.value_si.to_bits()),
            c.r_ref_m.provenance.clone(),
            c.j2.provenance.clone(),
            c.j4.as_ref().map(|q| q.provenance.clone()),
        )
    };
    let before = w.zonal_constants(saturn).expect("Saturne est aplatie");
    assert_eq!(before.status, ZonalStatus::FromSource);
    // Les valeurs sont celles de constantes.md (JUP365 / SAT441), avec source.
    assert_eq!(before.r_ref_m.value_si, 60_330_000.0);
    assert_eq!(before.j2.value_si, 1.629061510215236e-2);
    assert_eq!(before.j4.as_ref().unwrap().value_si, -9.351185734877162e-4);
    // Un corps non aplati : rien.
    assert!(w.zonal_constants(id_of(&w, "Io")).is_none());
    // EF-16 : masse x 2.
    let kg = gm_of(&w, saturn);
    let e = w
        .submit(kind("modify-body"), at(2.0), mass_event(saturn, 2.0 * kg))
        .expect("saisie");
    w.advance_to(at(4.0)).unwrap();
    let after = w.zonal_constants(saturn).unwrap();
    assert_eq!(bits(&before), bits(&after), "J2, J4, R_ref inchangés");
    assert_eq!(after.status, ZonalStatus::NotRecomputed { event: e });
    // Les autres corps aplatis ne sont pas touchés.
    let jupiter = w.zonal_constants(id_of(&w, "Jupiter")).unwrap();
    assert_eq!(jupiter.status, ZonalStatus::FromSource);
    // Annulation : le statut revient à l'origine (il se lit dans le magasin).
    w.cancel(e).unwrap();
    assert_eq!(
        w.zonal_constants(saturn).unwrap().status,
        ZonalStatus::FromSource
    );
    // EF-16 sur le rayon seul : aussi « non recalculé ».
    let radius = w.objects().get(saturn).unwrap().properties[&PropertyKey::new("radius")].value_si;
    let e2 = w
        .submit(
            kind("modify-body"),
            at(3.0),
            radius_event(saturn, 1.1 * radius),
        )
        .expect("saisie");
    w.advance_to(at(5.0)).unwrap();
    let after = w.zonal_constants(saturn).unwrap();
    assert_eq!(bits(&before), bits(&after));
    assert_eq!(after.status, ZonalStatus::NotRecomputed { event: e2 });
}

#[test]
fn ca111_the_pole_is_bit_identical_around_each_of_the_four_event_types() {
    let (root, ds) = real();
    let bodies = [
        "Mercury", "Venus", "Earth", "Mars", "Jupiter", "Saturn", "Uranus", "Neptune",
    ];
    let probe = [at(0.0), at(20.0), 1.0e9, -2.0e8];
    let poles = |w: &World| -> Vec<[u64; 3]> {
        bodies
            .iter()
            .flat_map(|name| {
                let id = id_of(w, name);
                probe.map(|t| {
                    w.zonal_pole(id, t)
                        .unwrap()
                        .expect("pôle")
                        .map(f64::to_bits)
                })
            })
            .collect()
    };
    type Make = Box<dyn Fn(&World) -> (&'static str, Value)>;
    let cases: Vec<(&str, Make)> = vec![
        (
            "EF-16 modifier (masse de Saturne x 2)",
            Box::new(|w| {
                let s = id_of(w, "Saturn");
                ("modify-body", mass_event(s, 2.0 * gm_of(w, s)))
            }),
        ),
        (
            "EF-20 supprimer (Pallas)",
            Box::new(|w| ("remove-body", remove_event(id_of(w, "Pallas")))),
        ),
        (
            "EF-21 à EF-23 créer (planète lointaine)",
            Box::new(|_| {
                (
                    "spawn-body",
                    spawn_event(1.0e24, 6.0e6, [4.0e12, 1.0e12, 2.0e11], [0.0, 3.0e3, 0.0]),
                )
            }),
        ),
    ];
    for (label, make) in cases {
        let mut w = world(&root, &ds);
        let before = poles(&w);
        let (k, payload) = make(&w);
        let e = w.submit(kind(k), at(3.0), payload).expect("saisie");
        w.advance_to(at(6.0)).unwrap();
        assert_eq!(
            w.event_status(e),
            Some(pandora_world::EventStatus::Applied),
            "{label}"
        );
        assert_eq!(before, poles(&w), "{label} : pôle modifié");
        println!(
            "{label} : pôles des 8 corps aplatis bit-identiques ({} évaluations)",
            before.len()
        );
    }
    // Impact : un corps massif créé DANS la Terre fusionne avec elle au même instant ; la Terre est modifiée (masse), son
    // pôle ne l'est pas, ses constantes zonales non plus (statut « non recalculé »).
    let mut w = world(&root, &ds);
    let earth = id_of(&w, "Earth");
    let before = poles(&w);
    // La Terre bouge de 2,6e9 m en 3 jours : l'état est lu à l'instant de l'événement.
    w.advance_to(at(3.0)).unwrap();
    let earth_state = w.state_of(earth).unwrap().local;
    let radius = w.objects().get(earth).unwrap().properties[&PropertyKey::new("radius")].value_si;
    let mut at_surface = earth_state.position_m;
    at_surface[0] += 0.5 * radius;
    let constants_before = w.zonal_constants(earth).unwrap();
    let e = w
        .submit(
            kind("spawn-body"),
            at(3.0),
            spawn_event(1.0e22, 1.0e5, at_surface, earth_state.velocity_m_per_s),
        )
        .expect("saisie");
    let report = w.advance_to(at(6.0)).unwrap();
    assert_eq!(w.event_status(e), Some(pandora_world::EventStatus::Applied));
    assert!(!report.contacts.is_empty(), "un impact devait avoir lieu");
    assert_eq!(before, poles(&w), "impact : pôle modifié");
    let after = w.zonal_constants(earth).unwrap();
    assert_eq!(constants_before.j2, after.j2);
    assert_eq!(constants_before.r_ref_m, after.r_ref_m);
    assert!(
        matches!(after.status, ZonalStatus::NotRecomputed { .. }),
        "la masse de la Terre a changé : {:?}",
        after.status
    );
}

#[test]
fn a_removal_keeps_the_zonal_field_on_the_right_bodies() {
    let (root, ds) = real();
    let (mut kept, mut removed) = (world(&root, &ds), world(&root, &ds));
    let pallas = id_of(&removed, "Pallas");
    removed
        .submit(kind("remove-body"), at(1.0), remove_event(pallas))
        .expect("saisie");
    kept.advance_to(at(10.0)).unwrap();
    removed.advance_to(at(10.0)).unwrap();
    // Pallas (1,4e10 m³/s², entre Mars et Jupiter) agit sur Titan et Saturne à l'ordre 1e-3 m ; si le retrait désalignait
    // le champ zonal (indices décalés d'un cran), le J2 de Saturne (effet de l'ordre de 5e5 m sur Titan en 10 j) ou ses
    // ΔJ_n (1,3 % de cet effet) changeraient de corps : des centaines de mètres au moins.
    for (moon, planet) in [
        ("Titan", "Saturn"),
        ("Io", "Jupiter"),
        ("Triton", "Neptune"),
        ("Moon", "Earth"),
    ] {
        let d = norm(sub(
            separation(&kept, moon, planet),
            separation(&removed, moon, planet),
        ));
        println!("retrait de Pallas : {moon} - {planet} à + 10 j, écart {d:.3e} m");
        assert!(
            d < 1.0,
            "{moon} : {d} m, le champ zonal ne suit pas les indices"
        );
    }
}

#[test]
fn a_rewind_after_a_removal_is_bit_exact_with_the_zonal_field() {
    let (root, ds) = real();
    let mut direct = world(&root, &ds);
    let pallas = id_of(&direct, "Pallas");
    direct
        .submit(kind("remove-body"), at(2.0), remove_event(pallas))
        .expect("saisie");
    direct.advance_to(at(8.0)).unwrap();
    let reference = direct.state_hash();
    let mut w = world(&root, &ds);
    w.submit(kind("remove-body"), at(2.0), remove_event(pallas))
        .expect("saisie");
    w.advance_to(at(12.0)).unwrap();
    w.rewind_to(at(1.0))
        .expect("retour arrière avant le retrait");
    w.advance_to(at(8.0)).unwrap();
    assert_eq!(w.state_hash(), reference, "rejeu à travers le retrait");
    // Et un retour arrière APRÈS le retrait.
    w.advance_to(at(12.0)).unwrap();
    w.rewind_to(at(5.0))
        .expect("retour arrière après le retrait");
    w.advance_to(at(8.0)).unwrap();
    assert_eq!(w.state_hash(), reference);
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

fn level_event(level: Fidelity) -> Value {
    json!({ "region": 0, "level": serde_json::to_value(level).expect("niveau") })
}

/// Charge `file` dans un monde neuf construit des mêmes données.
fn reload(root: &DataRoot, ds: &DataSet, file: &pandora_scenario::save::SaveFile) -> World {
    let build = SolarBuild {
        root,
        ds,
        test_masses: None,
        origin: solar_system_origin(),
        cfg: config(),
    };
    let registries = Arc::new(pandora_content::builtin().expect("registres livrés"));
    World::from_game(registries, &build, file, &[])
        .expect("chargement")
        .0
}

/// Revue du lot 1b (majeur) : après sauvegarde puis chargement, le monde garde ses corps aplatis (constantes, statut
/// « non recalculé » d'un EF-16 enregistré), et un passage Frozen -> N-corps après la reprise reconstruit la région AVEC le
/// J2 / J4 : hachage égal à celui du monde vivant qui a fait le même passage (D7).
#[test]
fn a_loaded_game_keeps_its_oblate_bodies_and_rebuilds_the_zonal_field_after_a_fidelity_change() {
    let (root, ds) = real();
    // Monde à UN SEUL bloc (référence du lot 1b) ; un monde rechargé (`from_game`) reçoit les constantes des sous-systèmes du jeu de
    // données (lot 1d d'E1.2 : produit), donc reforme ses systèmes au passage figé -> N-corps. Le monde vivant les reçoit aussi,
    // pour que la comparaison porte sur le champ zonal et non sur la structure de la région reconstruite.
    let mut live = world(&root, &ds).with_systems_context(
        pandora_world::solar_systems::systems_context(&ds)
            .expect("contexte")
            .expect("sous-systèmes"),
    );
    let saturn = id_of(&live, "Saturn");
    let kg = gm_of(&live, saturn);
    let e = live
        .submit(kind("modify-body"), at(1.0), mass_event(saturn, 2.0 * kg))
        .expect("EF-16");
    live.submit(kind("set-fidelity"), at(4.0), level_event(Fidelity::Frozen))
        .expect("figé");
    live.submit(kind("set-fidelity"), at(6.0), level_event(Fidelity::NBody))
        .expect("N-corps");
    live.advance_to(at(3.0)).unwrap();
    let before = live.zonal_constants(saturn).expect("Saturne aplatie");
    assert_eq!(before.status, ZonalStatus::NotRecomputed { event: e });
    let file = live.to_game(&game_meta()).expect("partie");

    let mut loaded = reload(&root, &ds, &file);
    let after = loaded
        .zonal_constants(saturn)
        .expect("Saturne aplatie après chargement");
    assert_eq!(after.status, ZonalStatus::NotRecomputed { event: e });
    assert_eq!(after.j2.value_si.to_bits(), before.j2.value_si.to_bits());
    assert_eq!(
        after.r_ref_m.value_si.to_bits(),
        before.r_ref_m.value_si.to_bits()
    );
    assert_eq!(
        loaded.zonal_pole(saturn, at(3.0)).unwrap(),
        live.zonal_pole(saturn, at(3.0)).unwrap()
    );
    assert_eq!(loaded.state_hash(), live.state_hash());

    // Frozen (jour 4) puis N-corps (jour 6) après la reprise : le champ zonal est reconstruit, les deux mondes coïncident.
    live.advance_to(at(9.0)).unwrap();
    loaded.advance_to(at(9.0)).unwrap();
    assert_eq!(loaded.state_hash(), live.state_hash());
    // Et le J2 agit bien dans la région reconstruite : un monde sans J2 s'en écarte.
    let mut without = world_without_j2(&root, &ds).with_registries(Arc::new(
        pandora_content::builtin().expect("registres livrés"),
    ));
    without
        .submit(kind("modify-body"), at(1.0), mass_event(saturn, 2.0 * kg))
        .expect("EF-16");
    without
        .submit(kind("set-fidelity"), at(4.0), level_event(Fidelity::Frozen))
        .expect("figé");
    without
        .submit(kind("set-fidelity"), at(6.0), level_event(Fidelity::NBody))
        .expect("N-corps");
    without.advance_to(at(9.0)).unwrap();
    assert_ne!(without.state_hash(), loaded.state_hash());
}

/// Revue du lot 1b (mineur) : quand les corps aplatis existent mais que le champ ne peut pas être recomposé pour une région
/// (ids locaux qui ne correspondent pas au snapshot), le chargement refuse au lieu d'abandonner le J2 en silence (D7).
#[test]
fn a_load_that_cannot_recompose_the_zonal_field_is_refused() {
    let (root, ds) = real();
    let mut live = world(&root, &ds);
    live.advance_to(at(1.0)).unwrap();
    let mut file = live.to_game(&game_meta()).expect("partie");
    assert!(!file.header.locals[0].is_empty());
    file.header.locals[0].pop();
    let build = SolarBuild {
        root: &root,
        ds: &ds,
        test_masses: None,
        origin: solar_system_origin(),
        cfg: config(),
    };
    let registries = Arc::new(pandora_content::builtin().expect("registres livrés"));
    let err = World::from_game(registries, &build, &file, &[]).err();
    assert!(
        matches!(
            err,
            Some(pandora_world::WorldError::SaveMismatch { what: "locals" })
        ),
        "refus attendu, obtenu {err:?}"
    );
}
