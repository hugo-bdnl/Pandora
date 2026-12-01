//! Lot 1a d'E1.2 : CA-100 (26 corps massifs sourcés) et CA-101 (conditions initiales au corps, trois T0), sur les données
//! réelles de `data/`.
//!
//! Références indépendantes du chargeur : (1) les états DE441 des barycentres, lus dans `data/ephemeris/<année>.json`
//! (`TOL-60` (a), égalité f64) ; (2) le texte brut de Horizons `500@b` de `fixtures/horizons-500b-t0.csv`
//! (`tools/data/make_fixture_subsystems.py`, requêtes TLIST indépendantes de l'extraction) pour `TOL-61` et Mars (`TOL-31`).
//! La construction refaite ici est celle de `docs/physics/lunes-et-aplatissement.md` § 4.1.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use pandora_data::{DataRoot, DataSet, InitialConditions, initial_conditions, load, locate_root};
use pandora_model::{DerivedInput, ObjectId, Provenance, StateVector};
use serde_json::Value;

const DAY_S: f64 = 86_400.0;
const JD_J2000: f64 = 2_451_545.0;
/// 1976-01-01, 2026-01-01 (T0 de la scène de référence, `product.rs::DEFAULT_T0_TDB_S`), 2076-12-30 (JD TDB).
const T0_JD: [f64; 3] = [2_442_778.5, 2_461_041.5, 2_479_667.5];
const T0_YEAR: [i32; 3] = [1976, 2026, 2076];
/// `TOL-61` (b) : décalage structurel de la planète effective contre la planète seule de Horizons, en km.
const TOL61_B_KM: [(&str, f64); 5] = [("5", 0.01), ("6", 15.0), ("7", 0.1), ("8", 0.1), ("9", 0.3)];

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn real() -> (DataRoot, DataSet) {
    let root = locate_root(Some(&repo_root()), Path::new(".")).expect("racine des données");
    let ds = load(&root).expect("chargement de data/");
    (root, ds)
}

fn t0_tdb_s(jd: f64) -> f64 {
    (jd - JD_J2000) * DAY_S
}

fn ulp(x: f64) -> f64 {
    let a = x.abs();
    f64::from_bits(a.to_bits() + 1) - a
}

type Vec3 = [f64; 3];

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn norm(a: Vec3) -> f64 {
    a.iter().map(|c| c * c).sum::<f64>().sqrt()
}

/// Texte Horizons (km, km/s) × 1000 : états `w` du fixture, clés `(COMMAND, CENTER, JD)`.
fn fixture() -> BTreeMap<(String, String, u64), StateVector> {
    let text =
        fs::read_to_string(repo_root().join("crates/data/tests/fixtures/horizons-500b-t0.csv"))
            .expect("fixture Horizons");
    let mut out = BTreeMap::new();
    for line in text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.starts_with("source,"))
    {
        let f: Vec<&str> = line.split(',').collect();
        let jd: f64 = f[2].parse().unwrap();
        let v: Vec<f64> = f[3..9]
            .iter()
            .map(|s| s.parse::<f64>().unwrap() * 1000.0)
            .collect();
        out.insert(
            (f[0].to_owned(), f[1].to_owned(), jd.to_bits()),
            StateVector {
                position_m: [v[0], v[1], v[2]],
                velocity_m_per_s: [v[3], v[4], v[5]],
            },
        );
    }
    out
}

fn year_json(year: i32) -> Value {
    let text = fs::read_to_string(repo_root().join(format!("data/ephemeris/{year}.json"))).unwrap();
    serde_json::from_str(&text).unwrap()
}

/// État DE441 (JSON de E1.1) du corps `horizons_id` au nœud `t0` de l'année.
fn de441_state(json: &Value, horizons_id: &str, t0: f64) -> StateVector {
    let first = json["first_epoch_tdb_s"].as_f64().unwrap();
    let node = ((t0 - first) / DAY_S) as usize;
    let body = json["bodies"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["horizons_id"].as_str() == Some(horizons_id))
        .unwrap_or_else(|| panic!("corps {horizons_id} absent de l'année"));
    let r: Vec<f64> = body["states"][node]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap())
        .collect();
    StateVector {
        position_m: [r[0], r[1], r[2]],
        velocity_m_per_s: [r[3], r[4], r[5]],
    }
}

fn gm_of(ds: &DataSet, id: ObjectId) -> f64 {
    ds.bodies
        .iter()
        .find(|b| b.id == id)
        .unwrap()
        .gm_m3_per_s2
        .value_si
}

#[test]
fn ca100_the_26_massive_bodies_with_sourced_gm_and_radius() {
    let (_, ds) = real();
    assert_eq!(ds.bodies.len(), 26);
    let names: Vec<&str> = ds.bodies.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Sun", "Mercury", "Venus", "Earth", "Moon", "Mars", "Jupiter", "Saturn", "Uranus",
            "Neptune", "Pluto", "Ceres", "Pallas", "Vesta", "Io", "Europa", "Ganymede", "Callisto",
            "Titan", "Miranda", "Ariel", "Umbriel", "Titania", "Oberon", "Triton", "Charon"
        ]
    );
    let ids: Vec<&str> = ds.bodies.iter().map(|b| b.horizons_id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "10", "199", "299", "399", "301", "499", "599", "699", "799", "899", "999", "1;", "2;",
            "4;", "501", "502", "503", "504", "606", "705", "701", "702", "703", "704", "801",
            "901"
        ]
    );
    // Les identifiants d'objet sont contigus : les planètes gardent ceux des barycentres d'E1.1 (5 à 10).
    assert!(
        ds.bodies
            .iter()
            .enumerate()
            .all(|(k, b)| b.id.0 == k as u64)
    );
    // Suppression du choix par `horizons_id` 1 à 9 : aucun corps ne porte un numéro de barycentre.
    assert!(
        ds.bodies
            .iter()
            .all(|b| !matches!(b.horizons_id.as_str(), "4" | "5" | "6" | "7" | "8" | "9"))
    );
    assert!(ds.bodies.iter().all(|b| !b.system_barycentre));
    let moons = ds
        .bodies
        .iter()
        .filter(|b| b.category.0.as_str() == "moon")
        .count();
    assert_eq!(moons, 13, "12 lunes d'E1.2 et la Lune");
    for b in &ds.bodies {
        assert!(
            b.gm_m3_per_s2.value_si.is_finite() && b.gm_m3_per_s2.value_si > 0.0,
            "{}",
            b.name
        );
        assert!(
            b.radius_m.value_si.is_finite() && b.radius_m.value_si > 0.0,
            "{}",
            b.name
        );
        for q in [&b.gm_m3_per_s2, &b.radius_m] {
            assert!(q.provenance.is_complete(&ds.sources), "{} : source", b.name);
        }
    }
}

#[test]
fn ca100_systems_are_barycentres_without_object_with_the_sum_of_the_simulated_gm() {
    let (_, ds) = real();
    let key: Vec<(&str, u64, usize)> = ds
        .systems
        .iter()
        .map(|s| {
            (
                s.barycentre_horizons_id.as_str(),
                s.planet.0,
                s.members.len(),
            )
        })
        .collect();
    assert_eq!(
        key,
        [
            ("4", 5, 0),
            ("5", 6, 4),
            ("6", 7, 1),
            ("7", 8, 5),
            ("8", 9, 1),
            ("9", 10, 1)
        ]
    );
    for s in &ds.systems {
        // TOL-60 (c) : GM_B = Σ μ_k, même somme, même ordre (planète effective, puis membres).
        let mut sum = gm_of(&ds, s.planet);
        for m in &s.members {
            sum += gm_of(&ds, *m);
        }
        assert_eq!(
            s.gm_m3_per_s2.value_si.to_bits(),
            sum.to_bits(),
            "{}",
            s.name
        );
        assert!(matches!(
            s.gm_m3_per_s2.provenance,
            Provenance::Derived { .. }
        ));
        assert!(s.gm_m3_per_s2.provenance.is_complete(&ds.sources));
        // Le barycentre n'est le corps d'aucun objet : ni son numéro Horizons ni son GM DE440 n'entrent dans `bodies`.
        assert!(
            ds.bodies
                .iter()
                .all(|b| b.horizons_id != s.barycentre_horizons_id)
        );
        assert!(s.gm_de440_m3_per_s2.value_si > 0.0);
    }
}

#[test]
fn ca100_ef02_4_the_planet_mass_and_its_provenance_list_the_folded_moons() {
    let (_, ds) = real();
    let by_name = |n: &str| ds.bodies.iter().find(|b| b.name == n).unwrap();
    let jupiter = by_name("Jupiter");
    let Provenance::Derived { model, inputs } = &jupiter.gm_m3_per_s2.provenance else {
        panic!("GM effectif de Jupiter : provenance Derived attendue");
    };
    assert_eq!(model.0, "planet-effective-gm");
    let names: Vec<&str> = inputs
        .iter()
        .map(|i| match i {
            DerivedInput::SourceValue { name, .. } => name.as_str(),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(
        names,
        [
            "planet",
            "folded:505",
            "folded:514",
            "folded:515",
            "folded:516"
        ]
    );
    // Masse affichée : la planète seule, avec sa propre source (EF-02 (3)) ; elle diffère de la masse dynamique.
    let shown = jupiter
        .gm_display_m3_per_s2
        .as_ref()
        .expect("GM affiché de Jupiter");
    assert!(shown.value_si < jupiter.gm_m3_per_s2.value_si);
    assert!(matches!(shown.provenance, Provenance::Real { .. }));
    // Mars : GM de DE440 (système au centre de Mars, Phobos et Déimos compris) ; affichage : MAR099, planète seule.
    let mars = by_name("Mars");
    assert!(matches!(
        mars.gm_m3_per_s2.provenance,
        Provenance::Real { .. }
    ));
    let mars_shown = mars
        .gm_display_m3_per_s2
        .as_ref()
        .expect("GM affiché de Mars");
    assert!(mars_shown.value_si < mars.gm_m3_per_s2.value_si);
    assert_ne!(mars_shown.provenance, mars.gm_m3_per_s2.provenance);
    // Pluton : aucune lune repliée, la masse dynamique est celle de la planète seule.
    assert!(by_name("Pluto").gm_display_m3_per_s2.is_none());
    for n in ["Io", "Titan", "Charon", "Sun"] {
        assert!(
            matches!(by_name(n).gm_m3_per_s2.provenance, Provenance::Real { .. }),
            "{n}"
        );
        assert!(by_name(n).gm_display_m3_per_s2.is_none(), "{n}");
    }
}

fn conditions(root: &DataRoot, ds: &DataSet, jd: f64) -> InitialConditions {
    initial_conditions(root, ds, t0_tdb_s(jd)).expect("conditions initiales")
}

#[test]
fn ca101_tol60_barycentres_equal_de441_and_each_system_is_centred() {
    let (root, ds) = real();
    for (jd, year) in T0_JD.iter().zip(T0_YEAR) {
        let init = conditions(&root, &ds, *jd);
        assert_eq!(init.objects.len(), 26);
        assert_eq!(init.systems.len(), 6);
        let json = year_json(year);
        let mut report = Vec::new();
        for s in &init.systems {
            let de441 = de441_state(&json, &s.barycentre_horizons_id, t0_tdb_s(*jd));
            // (a) égalité f64 avec le barycentre DE441 du JSON d'E1.1.
            for i in 0..3 {
                assert_eq!(
                    s.barycentre.position_m[i].to_bits(),
                    de441.position_m[i].to_bits()
                );
                assert_eq!(
                    s.barycentre.velocity_m_per_s[i].to_bits(),
                    de441.velocity_m_per_s[i].to_bits()
                );
            }
            // Chaque membre est à `B + ρ`, composante par composante.
            for (id, rho) in &s.rho {
                let (_, state) = init.objects.iter().find(|(o, _)| o.id == *id).unwrap();
                for i in 0..3 {
                    assert_eq!(
                        state.position_m[i],
                        s.barycentre.position_m[i] + rho.position_m[i]
                    );
                    assert_eq!(
                        state.velocity_m_per_s[i],
                        s.barycentre.velocity_m_per_s[i] + rho.velocity_m_per_s[i]
                    );
                }
            }
            if s.barycentre_horizons_id == "4" {
                continue; // Mars : un seul corps, vecteur depuis le centre (pas de recentrage)
            }
            // (b) |Σ μ_k ρ_k| / μ_S ≤ 4 ulp(max_k |ρ_k|), en position et en vitesse.
            let (mut p, mut v) = ([0.0f64; 3], [0.0f64; 3]);
            let (mut rmax, mut vmax) = (0.0f64, 0.0f64);
            for (id, rho) in &s.rho {
                let mu = gm_of(&ds, *id);
                for i in 0..3 {
                    p[i] += mu * rho.position_m[i];
                    v[i] += mu * rho.velocity_m_per_s[i];
                    rmax = rmax.max(rho.position_m[i].abs());
                    vmax = vmax.max(rho.velocity_m_per_s[i].abs());
                }
            }
            let mu_s = s.gm_m3_per_s2.value_si;
            let (dp, dv) = (norm(p) / mu_s, norm(v) / mu_s);
            report.push(format!(
                "{} dp={dp:.3e} m ({:.2} ulp) dv={dv:.3e} m/s ({:.2} ulp)",
                s.barycentre_horizons_id,
                dp / ulp(rmax),
                dv / ulp(vmax)
            ));
            assert!(
                dp <= 4.0 * ulp(rmax),
                "{} position : {dp} > 4 ulp({rmax})",
                s.barycentre_horizons_id
            );
            assert!(
                dv <= 4.0 * ulp(vmax),
                "{} vitesse : {dv} > 4 ulp({vmax})",
                s.barycentre_horizons_id
            );
        }
        println!("TOL-60 JD {jd} : {}", report.join(" ; "));
    }
}

/// `w_P'` = (μ_P w_P + Σ_f μ_f w_f) / μ_P' (somme dans l'ordre NAIF), `lunes-et-aplatissement.md` § 4.1 point 1.
fn effective_planet(
    ds: &DataSet,
    sys: &pandora_data::SystemBarycentre,
    fx: &BTreeMap<(String, String, u64), StateVector>,
    jd: f64,
) -> (Vec3, Vec3) {
    let centre = format!("500@{}", sys.barycentre_horizons_id);
    let get = |cmd: &str| fx[&(cmd.to_owned(), centre.clone(), jd.to_bits())];
    let planet = ds
        .subsystems
        .as_ref()
        .unwrap()
        .bodies
        .iter()
        .find(|b| b.id == sys.planet)
        .unwrap();
    let mu_p = planet.gm_m3_per_s2.value_si;
    let w_p = get(&planet.horizons_id);
    let mut mu_eff = mu_p;
    let mut p = [
        mu_p * w_p.position_m[0],
        mu_p * w_p.position_m[1],
        mu_p * w_p.position_m[2],
    ];
    let mut v = [
        mu_p * w_p.velocity_m_per_s[0],
        mu_p * w_p.velocity_m_per_s[1],
        mu_p * w_p.velocity_m_per_s[2],
    ];
    for f in &sys.folded {
        let w = get(&f.horizons_id);
        let mu = f.gm_m3_per_s2.value_si;
        mu_eff += mu;
        for i in 0..3 {
            p[i] += mu * w.position_m[i];
            v[i] += mu * w.velocity_m_per_s[i];
        }
    }
    (
        [p[0] / mu_eff, p[1] / mu_eff, p[2] / mu_eff],
        [v[0] / mu_eff, v[1] / mu_eff, v[2] / mu_eff],
    )
}

#[test]
fn ca101_tol61_planet_and_moons_relative_to_the_barycentre_match_horizons() {
    let (root, ds) = real();
    let fx = fixture();
    for jd in T0_JD {
        let init = conditions(&root, &ds, jd);
        let mut report = Vec::new();
        for s in init
            .systems
            .iter()
            .filter(|s| s.barycentre_horizons_id != "4")
        {
            let sys = ds
                .systems
                .iter()
                .find(|d| d.barycentre_horizons_id == s.barycentre_horizons_id)
                .unwrap();
            let centre = format!("500@{}", sys.barycentre_horizons_id);
            let (w_pe, v_pe) = effective_planet(&ds, sys, &fx, jd);
            let rho_p = s.rho[0].1;
            // (a) vecteur planétocentrique de chaque lune : (ρ_m − ρ_P') contre (w_m − w_P'), ≤ 4 ulp(|w_m| + |c|) par composante.
            let mut worst_ulp = 0.0f64;
            for (id, rho_m) in &s.rho[1..] {
                let hid = &ds.bodies.iter().find(|b| b.id == *id).unwrap().horizons_id;
                let w_m = fx[&(hid.clone(), centre.clone(), jd.to_bits())];
                let (dr, dv) = (
                    sub(rho_m.position_m, rho_p.position_m),
                    sub(rho_m.velocity_m_per_s, rho_p.velocity_m_per_s),
                );
                let (er, ev) = (sub(w_m.position_m, w_pe), sub(w_m.velocity_m_per_s, v_pe));
                for i in 0..3 {
                    // |c| est au plus |w_m| + |ρ_m| ; on borne par |w_m| + |w_P'|, le centroïde étant entre les deux.
                    let unit_r = ulp(w_m.position_m[i].abs() + w_pe[i].abs());
                    let unit_v = ulp(w_m.velocity_m_per_s[i].abs() + v_pe[i].abs());
                    let (kr, kv) = (
                        (dr[i] - er[i]).abs() / unit_r,
                        (dv[i] - ev[i]).abs() / unit_v,
                    );
                    worst_ulp = worst_ulp.max(kr).max(kv);
                    assert!(kr <= 4.0, "{hid} {centre} JD {jd} position {i} : {kr} ulp");
                    assert!(kv <= 4.0, "{hid} {centre} JD {jd} vitesse {i} : {kv} ulp");
                }
            }
            // (b) décalage structurel de la planète effective contre la planète seule de Horizons.
            let planet_hid = &ds
                .bodies
                .iter()
                .find(|b| b.id == sys.planet)
                .unwrap()
                .horizons_id;
            let w_p = fx[&(planet_hid.clone(), centre.clone(), jd.to_bits())];
            let shift_km = norm(sub(rho_p.position_m, w_p.position_m)) / 1000.0;
            let limit = TOL61_B_KM
                .iter()
                .find(|(b, _)| *b == s.barycentre_horizons_id)
                .unwrap()
                .1;
            report.push(format!(
                "{} (a) {worst_ulp:.2} ulp ; (b) {shift_km:.4} km / {limit} km",
                s.barycentre_horizons_id
            ));
            assert!(
                shift_km <= limit,
                "{} : décalage {shift_km} km > {limit} km",
                s.barycentre_horizons_id
            );
        }
        println!("TOL-61 JD {jd} : {}", report.join(" | "));
    }
}

/// Mars n'a pas de lune dans le simulateur : Phobos et Déimos sont repliés dans la planète effective (`lunes-et-aplatissement.md`
/// § 2), dont l'état est celui du barycentre `4` (§ 4.1, `w_P' = 0`). L'état initial de Mars est donc l'état DE441 de `4`, bit à
/// bit (`TOL-31`), SANS le vecteur `w` de Horizons : `w` porte le reflet de Phobos (7,65 h), qui deviendrait une erreur permanente
/// de vitesse (revue du lot 1d : 3,28 km à + 1 an).
#[test]
fn ca101_mars_starts_from_the_de441_state_of_its_barycentre() {
    let (root, ds) = real();
    let fx = fixture();
    for (jd, year) in T0_JD.iter().zip(T0_YEAR) {
        let init = conditions(&root, &ds, *jd);
        let json = year_json(year);
        let b4 = de441_state(&json, "4", t0_tdb_s(*jd));
        let direct = fx[&("499".to_owned(), "500@0".to_owned(), jd.to_bits())];
        let (mars, state) = init.objects.iter().find(|(o, _)| o.name == "Mars").unwrap();
        assert_eq!(mars.horizons_id.as_deref(), Some("499"));
        // TOL-31 : égalité f64 avec l'état DE441 du barycentre 4 du fichier de l'année.
        for i in 0..3 {
            assert_eq!(state.position_m[i].to_bits(), b4.position_m[i].to_bits());
            assert_eq!(
                state.velocity_m_per_s[i].to_bits(),
                b4.velocity_m_per_s[i].to_bits()
            );
        }
        // Provenance : l'état DE441 du barycentre 4, rien d'ajouté.
        assert!(matches!(
            mars.state_provenance,
            pandora_model::Provenance::Real { .. }
        ));
        assert!(mars.state_provenance.is_complete(&ds.sources));
        // Contre le texte de Horizons `499` depuis `500@0` : l'écart est le reflet de Phobos et Déimos (position < 1 m, vitesse
        // < 1e-4 m/s), seul terme que le simulateur ne porte pas.
        let gap = norm(sub(state.position_m, direct.position_m));
        let gap_v = norm(sub(state.velocity_m_per_s, direct.velocity_m_per_s));
        println!("Mars JD {jd} : |B4 - 499@0| = {gap:.3e} m, {gap_v:.3e} m/s");
        assert!(gap < 1.0, "Mars JD {jd} : {gap} m");
        assert!(gap_v < 1.0e-4, "Mars JD {jd} : {gap_v} m/s");
    }
}

#[test]
fn ca101_members_start_from_one_object_per_body_and_barycentre_gm_is_not_an_object_property() {
    let (root, ds) = real();
    let init = conditions(&root, &ds, T0_JD[1]);
    let ids: Vec<u64> = init.objects.iter().map(|(o, _)| o.id.0).collect();
    assert_eq!(ids, (0..26).collect::<Vec<u64>>());
    for (o, _) in &init.objects {
        assert!(o.provenance.is_complete(&ds.sources), "{}", o.name);
        assert!(o.state_provenance.is_complete(&ds.sources), "{}", o.name);
    }
    // Les 8 corps lus tels quels de la grille d'E1.1 restent `Real` ; planètes et lunes viennent de la construction.
    let derived: Vec<&str> = init
        .objects
        .iter()
        .filter(|(o, _)| matches!(o.state_provenance, Provenance::Derived { .. }))
        .map(|(o, _)| o.name.as_str())
        .collect();
    // Mars (499) est à l'état DE441 de son barycentre : `Real`, pas construit (Phobos et Déimos repliés, lot 1d).
    assert_eq!(derived.len(), 17, "{derived:?}");
    assert!(derived.contains(&"Io") && !derived.contains(&"Mars") && !derived.contains(&"Earth"));
}

/// Revue 1a (m3) : l'état d'un membre cite le barycentre `B` du système (`barycentre:<id>`, source `data/ephemeris/`)
/// en plus de l'état de ρ.
#[test]
fn ca101_a_member_state_provenance_cites_its_system_barycentre() {
    let (root, ds) = real();
    let init = conditions(&root, &ds, T0_JD[1]);
    let (io, _) = init.objects.iter().find(|(o, _)| o.name == "Io").unwrap();
    let Provenance::Derived { inputs, .. } = &io.state_provenance else {
        panic!("l'état d'Io est dérivé");
    };
    let found = inputs.iter().any(|i| {
        matches!(i, DerivedInput::SourceValue { name, value_si, .. }
            if name == "barycentre:5" && value_si.is_finite() && *value_si > 0.0)
    });
    assert!(found, "{inputs:?}");
}

/// Revue 1a (m6) : deux corps de même numéro Horizons (une lune numérotée 399, déjà la Terre) sont refusés au
/// chargement, même quand leurs identifiants d'objet diffèrent et que le tri ne les rend pas voisins.
#[test]
fn a_moon_numbered_like_an_existing_body_is_refused_at_load() {
    let src = repo_root().join("data");
    let dir = std::env::temp_dir().join(format!("pandora-ca100-dup-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("data/bodies")).unwrap();
    fs::copy(src.join("sources.json"), dir.join("data/sources.json")).unwrap();
    fs::copy(
        src.join("bodies/bodies.json"),
        dir.join("data/bodies/bodies.json"),
    )
    .unwrap();
    let text = fs::read_to_string(src.join("bodies/subsystems.json")).unwrap();
    assert!(text.contains("\"501\""));
    fs::write(
        dir.join("data/bodies/subsystems.json"),
        text.replace("\"501\"", "\"399\""),
    )
    .unwrap();
    let root = locate_root(Some(&dir), Path::new(".")).expect("racine temporaire");
    let Err(err) = load(&root) else {
        panic!("numéro Horizons en double : refus attendu");
    };
    let text = format!("{err}");
    assert!(text.contains("399") && text.contains("double"), "{text}");
}
