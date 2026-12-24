//! Étude d'entrée d'E2.2 (`measurements/e22-entree/LECTURE.md`) : le noyau actuel au-delà de 100 ans. Mesure manuelle, sans
//! seuil : ces tests écrivent des états et des durées, `measurements/e22-entree/e22_long_horizon.py` les compare à Horizons.
//!
//! | Test | Mesure | Variables d'environnement |
//! |---|---|---|
//! | `e22_run_scene` | intègre la scène d'un fichier texte (écrit par le script), global seul, états aux instants demandés, énergie, durée | `PANDORA_E22_SCENE`, `PANDORA_E22_OUT` (chemins ABSOLUS), `PANDORA_E22_EPS` (facultatif) |
//! | `e22_cost_with_moons` | durée du global seul puis du global et des 5 systèmes de lunes, mêmes pas globaux | `PANDORA_E22_YEARS` (100 par défaut) |
//!
//! Commande : `measurements/e22-entree/LECTURE.md`, « Rejouer ». Le global est celui du produit (`world`) : GM de DE440, 1PN
//! du Soleil, J2 terrestre, limiteur de rencontre. Les J2 de Mercure, Vénus et Mars sont omis : aucun corps massif n'entre dans
//! leur rayon d'application. Le global ne lit jamais les sous-systèmes de lunes (sens unique, ADR-0029) : ses états valent
//! donc avec et sans lunes ; seul le coût change.

mod common;
mod e12_1c_support;

use std::io::Write;
use std::sync::Arc;
use std::time::Instant;

use common::{NeumaierSum, dense_at, forces, invariants, norm};
use e12_1c_support::scene::{DAY_S, JULIAN_YEAR_DAYS, Montage, T0_TDB_S, load_scene};
use pandora_sim::constants::SPEED_OF_LIGHT_M_PER_S;
use pandora_sim::{
    BodyState, Ias15, Ias15Config, IauPole, Integrator, State, ZonalBody, ZonalBodySpec, ZonalField,
};

struct SceneFile {
    state: State,
    zonal: Vec<ZonalBody>,
    /// Instants de sortie, en jours depuis T0.
    days: Vec<f64>,
}

fn numbers(fields: &[&str]) -> Vec<f64> {
    fields
        .iter()
        .map(|f| f.parse().unwrap_or_else(|e| panic!("nombre {f} : {e}")))
        .collect()
}

/// Lignes : `t0 s`, `body id gm rayon x y z vx vy vz`, `zonal indice gm r_ref j2 a0 a1 d0 d1`, `days ...`.
fn read_scene(path: &str) -> SceneFile {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path} : {e}"));
    let (mut t0, mut bodies, mut zonal, mut days) = (f64::NAN, vec![], vec![], vec![]);
    for line in text.lines().filter(|l| !l.is_empty()) {
        let f: Vec<&str> = line.split_whitespace().collect();
        match f[0] {
            "t0" => t0 = numbers(&f[1..])[0],
            "body" => {
                let v = numbers(&f[2..]);
                assert_eq!(v.len(), 8, "ligne body");
                bodies.push(BodyState {
                    gm_m3_per_s2: v[0],
                    radius_m: v[1],
                    position_m: [v[2], v[3], v[4]],
                    velocity_m_per_s: [v[5], v[6], v[7]],
                });
            }
            "zonal" => zonal.push(read_zonal(&numbers(&f[1..]))),
            "days" => days = numbers(&f[1..]),
            other => panic!("ligne inconnue : {other}"),
        }
    }
    SceneFile {
        state: State {
            t_tdb_s: t0,
            bodies,
        },
        zonal,
        days,
    }
}

fn read_zonal(v: &[f64]) -> ZonalBody {
    ZonalBody::new(ZonalBodySpec {
        index: v[0] as usize,
        mu_alone_m3_per_s2: v[1],
        folded_gm_m3_per_s2: 0.0,
        r_ref_m: v[2],
        j2: v[3],
        j4: 0.0,
        members: vec![],
        delta_j2: 0.0,
        delta_j4: 0.0,
        pole: IauPole::new([v[4], v[5], 0.0], [v[6], v[7], 0.0], vec![], vec![], vec![])
            .expect("pôle"),
    })
    .expect("corps aplati")
}

/// Énergie / G du modèle intégré : Newton, puis avec les termes 1PN (limite de masse-test, coordonnées harmoniques) et le J2
/// terrestre sur la Lune. Seule la seconde est (presque) conservée par ce modèle.
fn energies(state: &State, earth: Option<&ZonalBody>) -> (f64, f64) {
    let b = &state.bodies;
    let newton = invariants(state).energy;
    let c2 = SPEED_OF_LIGHT_M_PER_S * SPEED_OF_LIGHT_M_PER_S;
    let mut total = NeumaierSum::default();
    total.add(newton);
    for p in &b[1..] {
        let r = [0, 1, 2].map(|c| p.position_m[c] - b[0].position_m[c]);
        let v = [0, 1, 2].map(|c| p.velocity_m_per_s[c] - b[0].velocity_m_per_s[c]);
        let (u, v2) = (b[0].gm_m3_per_s2 / norm(r), norm(v) * norm(v));
        total.add(p.gm_m3_per_s2 * (0.375 * v2 * v2 + 1.5 * u * v2 + 0.5 * u * u) / c2);
    }
    if let Some(z) = earth {
        let (e, m) = (&b[z.index()], &b[z.index() + 1]);
        let r = [0, 1, 2].map(|c| m.position_m[c] - e.position_m[c]);
        let (d, k) = (norm(r), z.pole().direction_at(state.t_tdb_s));
        let s = (r[0] * k[0] + r[1] * k[1] + r[2] * k[2]) / d;
        let (q, p2) = (z.j2() * z.r_ref_m() * z.r_ref_m(), 1.5 * s * s - 0.5);
        total.add(e.gm_m3_per_s2 * m.gm_m3_per_s2 * q * p2 / (d * d * d));
    }
    (newton, total.value())
}

#[test]
#[ignore = "mesure manuelle d'E2.2, longue : voir measurements/e22-entree/LECTURE.md"]
fn e22_run_scene() {
    let path = std::env::var("PANDORA_E22_SCENE").expect("PANDORA_E22_SCENE");
    let out = std::env::var("PANDORA_E22_OUT").expect("PANDORA_E22_OUT");
    let scene = read_scene(&path);
    let mut config = Ias15Config {
        encounter_limiter: true,
        ..Ias15Config::default()
    };
    if let Ok(eps) = std::env::var("PANDORA_E22_EPS") {
        config.eps = eps.parse().expect("eps");
    }
    let field = ZonalField::new(scene.zonal.clone()).expect("champ zonal");
    let mut it = Ias15::new(config).expect("configuration");
    it.set_zonal(Some(Arc::new(field))).expect("zonal");
    it.reset(&scene.state, forces(true)).expect("état initial");
    // Terre : indice 3 du global du produit, Lune à l'indice suivant.
    let earth = scene.zonal.iter().find(|z| z.index() == 3);
    let mut file = std::fs::File::create(&out).expect("fichier de sortie");
    writeln!(file, "jours;duree_s;pas;E_newton;E_modele;etats").unwrap();
    let n = scene.state.bodies.len();
    let start = Instant::now();
    for day in std::iter::once(0.0).chain(scene.days.iter().copied()) {
        let t = scene.state.t_tdb_s + day * DAY_S;
        let state = if day == 0.0 {
            scene.state.clone()
        } else {
            let (pos, vel) = dense_at(&mut it, t, n);
            let mut s = scene.state.clone();
            s.t_tdb_s = t;
            for (b, (p, v)) in s.bodies.iter_mut().zip(pos.into_iter().zip(vel)) {
                (b.position_m, b.velocity_m_per_s) = (p, v);
            }
            s
        };
        let (newton, model) = energies(&state, earth);
        let states: Vec<String> = state
            .bodies
            .iter()
            .flat_map(|b| b.position_m.iter().chain(&b.velocity_m_per_s))
            .map(|x| format!("{x:?}"))
            .collect();
        writeln!(
            file,
            "{day};{:.3};{};{newton:?};{model:?};{}",
            start.elapsed().as_secs_f64(),
            it.accepted_step_count(),
            states.join(" ")
        )
        .unwrap();
        file.flush().unwrap();
    }
    println!(
        "E22 {path} : {} pas, {} rejets, {:.1} s",
        it.accepted_step_count(),
        it.rejection_count(),
        start.elapsed().as_secs_f64()
    );
}

#[test]
#[ignore = "mesure manuelle d'E2.2 (temps de calcul) : voir measurements/e22-entree/LECTURE.md"]
fn e22_cost_with_moons() {
    let years: f64 =
        std::env::var("PANDORA_E22_YEARS").map_or(100.0, |y| y.parse().expect("PANDORA_E22_YEARS"));
    let scene = load_scene();
    for (with_moons, threads) in [(false, 1), (true, 1), (true, 5)] {
        let mut m = Montage::new(&scene, with_moons, threads, false);
        let start = Instant::now();
        m.advance_to(T0_TDB_S + years * JULIAN_YEAR_DAYS * DAY_S);
        let s = start.elapsed().as_secs_f64();
        println!(
            "E22C lunes {with_moons} | fils {threads} | {years} ans | {s:.2} s | {:.0} s par millénaire | pas globaux {}",
            s * 1000.0 / years,
            m.global_steps
        );
    }
}
