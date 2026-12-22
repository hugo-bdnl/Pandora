//! Lot 4c d'E1.2 : bancs de la campagne de performance (`tools/q4c`, protocole `measurements/4c/PROTOCOLE.md` § 7).
//!
//! Tests `#[ignore]` : mesures manuelles, profil release, machine au repos. Commande (depuis la racine, un seul cargo à la fois) :
//!
//! ```text
//! cargo nextest run -p pandora-world --release --locked --run-ignored ignored-only --test-threads 1 --no-capture \
//!     -E 'binary(e12_4c_bench)'
//! ```
//!
//! | Test | CA | Sortie |
//! |---|---|---|
//! | `ca156_test_mass_cost_e11_against_product` | CA-156 (D111, D113) | une ligne `CA156 threads=<n> e11_s_per_year=.. e12_s_per_year=.. j2_earth=<bool> test_masses=10000 rounds=<k> ratio_min=.. ratio_max=.. invalid_rounds=<k>` par nombre de fils (1 et 6) |
//! | `ca157_rate_at_5_years_per_s_one_thread`, `..._six_threads` | CA-157 (m5) | une ligne `CA157 threads=<n> warp_years_per_s=5 achieved_years_per_s=.. moons=12 test_masses=10000` |
//!
//! Le seuil de CA-156 (rapport `e12 / e11` <= 1,2) est contrôlé par le harnais (`tools/q4c/checks.py`), pas ici : ce banc mesure.
//!
//! # Méthode de CA-156 (le monde n'expose pas de minuteur de phase)
//!
//! Le coût « des masses-tests seules » est la DIFFÉRENCE, par année simulée, entre deux mondes de même scène massive, l'un avec les
//! 10^4 masses-tests (jeu complet, jamais l'échantillon), l'autre sans : `coût = t(avec) - t(sans)`. Le noyau massif (IAS15 du bloc
//! ou des sous-systèmes) ne dépend pas des masses-tests, il se soustrait donc ; ce qui reste est la propagation des masses-tests
//! (schéma P-B, J2 terrestre compris pour le produit) et ce qu'elle impose au monde (champ d'ancrage, publication). Pour chacune des
//! deux scènes (E1.1 : 14 corps, un bloc, sans J2 ; produit : 26 corps, sous-systèmes, J2 terrestre actif, D113), quatre mondes (E1.1 et
//! produit, avec et sans masses-tests) sont avancés ENTRELACÉS, ronde par ronde (l'ordre tourne à chaque ronde : la dérive thermique de
//! la machine ne favorise personne), après 0,05 an de chauffe. Une ronde dure au moins 2 s pour le plus lent des quatre mondes : un
//! essai de 0,25 an règle la durée simulée de la ronde (multiple de 0,25 an), la même pour les quatre ; 10 rondes, l'ordre est inversé une ronde sur deux. Une ronde dont un coût est <= 0 est invalide (comptée dans `invalid_rounds`, hors des rapports et des médianes). Chaque durée est ramenée
//! à des secondes par an ; le coût d'une ronde est `avec - sans` pour chaque scène, le rapport `e12 / e11` est calculé APPARIÉ à chaque
//! ronde ; la ligne imprimée donne les coûts médians des rondes et le min et le max des rapports (la dispersion). Départ en 1976 (plage
//! des éphémérides jusqu'en 2076). Limites : le coût du couplage (p. ex. une tranche massive plus fine à cause des masses-tests) est
//! attribué aux masses-tests, ce qui est voulu. Durée du banc : 10 rondes x (somme des quatre mondes, >= 2 s pour le plus lent) par
//! nombre de fils, plus les constructions ; supérieure à 60 s, il est donc lancé par son nom (il est `#[ignore]`, hors `nextest` par défaut).
//!
//! # Méthode de CA-157
//!
//! Hôte réel (`host::spawn`) sur le monde du produit (26 corps dont 12 lunes, sous-systèmes, 10^4 masses-tests), `SetWarp(5 ans/s)`
//! (D73 plafonne l'INTERFACE à 1 an/s, pas l'hôte), 2 s de chauffe puis au moins 8 s murales ; le débit atteint est l'avance de la
//! date du MONDE (dernière image publiée, lecture sans attente du fil de simulation) sur la durée murale entre les deux lectures. Sans présentation d'images (pas de rendu) : c'est la
//! borne que l'hôte tient, pas le produit complet. Départ en 1976 : la plage des éphémérides s'arrête en 2076.

mod e12_1d_common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use e12_1d_common::real;
use pandora_data::testmasses::{TestMassSet, load_index_of};
use pandora_data::{DataRoot, DataSet, calendar, load_e11_scene};
use pandora_model::galactic::solar_system_origin;
use pandora_sim::constants::{DAY_S, JULIAN_YEAR_S};
use pandora_world::host::{HostCommand, HostNotice, spawn};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{FrameState, SolarBuild, World, WorldConfig};

const TEST_MASSES: usize = 10_000;
const E11_BODIES: usize = 14;
const PRODUCT_BODIES: usize = 26;
const EARTH_HORIZONS_ID: &str = "399";

const WARMUP_S: f64 = 0.05 * JULIAN_YEAR_S;
/// Rondes de CA-156 : au moins 9, PAIRES (l'ordre avec/sans s'équilibre), chacune d'au moins `MIN_ROUND_S` pour chacun des quatre mondes.
const ROUNDS: usize = 10;
const MIN_ROUND_S: f64 = 2.0;
/// Marge sur la durée minimale de ronde (l'essai de réglage est bruité).
const PILOT_MARGIN: f64 = 1.15;
/// Départ de CA-156 (1er janvier) : la plage des éphémérides s'arrête en 2076, les rondes de 2 s couvrent plusieurs années.
const START_YEAR: i32 = 1976;
const END_YEAR_MAX: i32 = 2070;

const WARP_YEARS_PER_S: f64 = 5.0;
const RATE_WARMUP: Duration = Duration::from_secs(2);
const RATE_MEASURE: Duration = Duration::from_millis(8500);

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

/// Monde de `ds` à `t0` : `systems` vrai, sous-systèmes (chemin du produit) ; faux, un seul bloc (E1.1). `test_masses` : le jeu complet.
fn build_world(
    root: &DataRoot,
    ds: &DataSet,
    t0_tdb_s: f64,
    systems: bool,
    test_masses: bool,
    threads: usize,
) -> World {
    let index = test_masses.then(|| {
        let index = load_index_of(root, &ds.sources, TestMassSet::Full)
            .expect("jeu complet data/testmasses/full/ requis : jamais de repli sur l'échantillon");
        assert_eq!(index.entries.len(), TEST_MASSES);
        Arc::new(index)
    });
    let build = SolarBuild {
        root,
        ds,
        test_masses: index,
        origin: solar_system_origin(),
        cfg: WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads,
        },
    };
    let registries = Arc::new(pandora_content::builtin().expect("registres livrés"));
    if systems {
        World::new_solar(registries, &build, t0_tdb_s, &mut |_| {}).expect("monde")
    } else {
        World::new_solar_single_block(registries, &build, t0_tdb_s, &mut |_| {}).expect("monde")
    }
}

/// Un monde mesuré : sa date courante et ses durées par année simulée (une par ronde).
struct Timed {
    world: World,
    s_per_year: Vec<f64>,
}

impl Timed {
    fn new(mut world: World) -> Self {
        let t = world.time_tdb_s() + WARMUP_S;
        world.advance_to(t).expect("chauffe");
        Self {
            world,
            s_per_year: Vec::new(),
        }
    }

    /// Avance de `span_s`, par pas de 32 j (le motif de l'hôte) ; rend la durée murale en secondes.
    fn advance(&mut self, span_s: f64) -> f64 {
        let end = self.world.time_tdb_s() + span_s;
        let start = Instant::now();
        while self.world.time_tdb_s() < end {
            let next = end.min(self.world.time_tdb_s() + 32.0 * DAY_S);
            self.world.advance_to(next).expect("avance");
        }
        start.elapsed().as_secs_f64()
    }

    /// Une ronde de `span_s` simulées, consignée en secondes par an.
    fn round(&mut self, span_s: f64) {
        let wall_s = self.advance(span_s);
        self.s_per_year.push(wall_s / (span_s / JULIAN_YEAR_S));
    }
}

/// Les quatre mondes d'un nombre de fils : (E1.1, produit) x (avec, sans masses-tests).
struct Quad {
    e11_with: Timed,
    e11_without: Timed,
    e12_with: Timed,
    e12_without: Timed,
}

impl Quad {
    fn new(root: &DataRoot, e11: &DataSet, product: &DataSet, threads: usize) -> Self {
        let t0 = calendar::jan_1_tdb_s(START_YEAR);
        let world = |ds: &DataSet, systems: bool, tm: bool| {
            Timed::new(build_world(root, ds, t0, systems, tm, threads))
        };
        Self {
            e11_with: world(e11, false, true),
            e11_without: world(e11, false, false),
            e12_with: world(product, true, true),
            e12_without: world(product, true, false),
        }
    }

    fn worlds(&mut self) -> [&mut Timed; 4] {
        [
            &mut self.e11_with,
            &mut self.e11_without,
            &mut self.e12_with,
            &mut self.e12_without,
        ]
    }

    /// Durée d'une ronde en années simulées : la plus petite, multiple de 0,25 an, qui fait durer au moins `MIN_ROUND_S` le plus
    /// lent des quatre mondes (essai de 0,25 an sur chaque monde, qui avance donc d'autant et ne sert pas aux rondes).
    fn round_span_s(&mut self) -> f64 {
        let quarter_s = 0.25 * JULIAN_YEAR_S;
        let slowest_s = self
            .worlds()
            .into_iter()
            .map(|w| w.advance(quarter_s))
            .fold(0.0_f64, f64::max);
        let quarters = (MIN_ROUND_S * PILOT_MARGIN / slowest_s).ceil().max(1.0);
        quarters * quarter_s
    }
}

/// Résultat de CA-156 pour un nombre de fils : coûts médians (s par an) et rapports appariés par ronde.
struct Ca156 {
    e11_cost: f64,
    e12_cost: f64,
    ratio_min: f64,
    ratio_max: f64,
    round_span_years: f64,
    rounds: usize,
    detail: [f64; 4],
    invalid_rounds: usize,
}

/// Coût des masses-tests de chaque scène, en s par an, par ronde : `avec - sans` ; les quatre mondes avancent ENTRELACÉS dans chaque
/// ronde (l'ordre tourne d'une ronde à l'autre : la dérive thermique ne favorise personne) ; le rapport `e12 / e11` est apparié par ronde.
fn ca156_measure(root: &DataRoot, e11: &DataSet, product: &DataSet, threads: usize) -> Ca156 {
    let mut quad = Quad::new(root, e11, product, threads);
    let span_s = quad.round_span_s();
    let rounds_years = ROUNDS as f64 * span_s / JULIAN_YEAR_S;
    assert!(
        calendar::jan_1_tdb_s(START_YEAR) + (rounds_years + 1.0) * JULIAN_YEAR_S
            < calendar::jan_1_tdb_s(END_YEAR_MAX),
        "CA-156 : {ROUNDS} rondes de {:.2} an dépasseraient la plage du monde (avant {END_YEAR_MAX})",
        span_s / JULIAN_YEAR_S
    );
    for round in 0..ROUNDS {
        // Ordre inversé une ronde sur deux : chaque scène a autant de « avec d'abord » que de « sans d'abord » (ROUNDS pair), et
        // la scène E1.1 autant de fois avant qu'après le produit.
        let mut order = [0_usize, 1, 2, 3];
        if round % 2 == 1 {
            order.reverse();
        }
        let worlds = quad.worlds();
        for i in order {
            worlds[i].round(span_s);
        }
    }
    let [e11_with, e11_without, e12_with, e12_without] = [
        &quad.e11_with.s_per_year,
        &quad.e11_without.s_per_year,
        &quad.e12_with.s_per_year,
        &quad.e12_without.s_per_year,
    ];
    let cost = |with: &[f64], without: &[f64]| -> Vec<f64> {
        with.iter().zip(without).map(|(a, b)| a - b).collect()
    };
    let (all11, all12) = (cost(e11_with, e11_without), cost(e12_with, e12_without));
    // Une ronde dont un coût est <= 0 (bruit plus grand que le coût) est invalide : hors des rapports et des médianes, comptée.
    let valid: Vec<usize> = (0..all11.len())
        .filter(|&i| all11[i] > 0.0 && all12[i] > 0.0)
        .collect();
    let invalid_rounds = all11.len() - valid.len();
    let c11: Vec<f64> = valid.iter().map(|&i| all11[i]).collect();
    let c12: Vec<f64> = valid.iter().map(|&i| all12[i]).collect();
    let ratios: Vec<f64> = c12.iter().zip(&c11).map(|(a, b)| a / b).collect();
    let med = |v: Vec<f64>| if v.is_empty() { f64::NAN } else { median(v) };
    Ca156 {
        invalid_rounds,
        e11_cost: med(c11),
        e12_cost: med(c12),
        ratio_min: ratios.iter().copied().fold(f64::INFINITY, f64::min),
        ratio_max: ratios.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        round_span_years: span_s / JULIAN_YEAR_S,
        rounds: ROUNDS,
        detail: [
            median(e11_with.clone()),
            median(e11_without.clone()),
            median(e12_with.clone()),
            median(e12_without.clone()),
        ],
    }
}

/// J2 terrestre porté par les données de la scène (D113 : appliqué aux masses-tests par le modèle). Faux pour E1.1.
fn earth_j2_in(ds: &DataSet) -> bool {
    ds.subsystems.as_ref().is_some_and(|s| {
        s.extras.iter().any(|e| {
            e.horizons_id == EARTH_HORIZONS_ID && e.j2.as_ref().is_some_and(|j| j.value_si != 0.0)
        })
    })
}

#[test]
#[ignore = "banc CA-156 : profil release, machine au repos, voir le doc du fichier"]
fn ca156_test_mass_cost_e11_against_product() {
    let (root, product) = real();
    let e11 = load_e11_scene(&root).expect("scène d'E1.1");
    assert_eq!(e11.bodies.len(), E11_BODIES);
    assert_eq!(product.bodies.len(), PRODUCT_BODIES);
    let j2_earth = earth_j2_in(&product);
    assert!(!earth_j2_in(&e11), "E1.1 ne porte pas de J2 terrestre");
    for threads in [1, 6] {
        let r = ca156_measure(&root, &e11, &product, threads);
        println!(
            "CA156-DETAIL threads={threads} e11 avec={:.4} sans={:.4} ; e12 avec={:.4} sans={:.4} (s par an, médianes) ; ronde de {:.2} an",
            r.detail[0], r.detail[1], r.detail[2], r.detail[3], r.round_span_years
        );
        println!(
            "CA156 threads={threads} e11_s_per_year={:.5} e12_s_per_year={:.5} j2_earth={j2_earth} test_masses={TEST_MASSES} rounds={} ratio_min={:.4} ratio_max={:.4} invalid_rounds={}",
            r.e11_cost, r.e12_cost, r.rounds, r.ratio_min, r.ratio_max, r.invalid_rounds
        );
    }
}

fn rate_bench(threads: usize) {
    let (root, ds) = real();
    let moons = ds.bodies.len() - E11_BODIES;
    assert_eq!(ds.bodies.len(), PRODUCT_BODIES);
    let t0 = calendar::jan_1_tdb_s(1976);
    let world = build_world(&root, &ds, t0, true, true, threads);
    let host = spawn(world, root, Arc::new(ds)).expect("hôte");
    host.send(HostCommand::SetWarp(WARP_YEARS_PER_S * JULIAN_YEAR_S))
        .expect("facteur");
    let started = Instant::now();
    let mut frame = FrameState {
        t_tdb_s: 0.0,
        objects: Vec::new(),
        test_mass_positions: Vec::new(),
        fidelity_by_region: Vec::new(),
    };
    // Lectures SANS attendre le fil de simulation (`latest_into`) : `HostHandle::time_tdb_s` prend le verrou du monde, que l'hôte
    // reprend sans relâche à 5 ans/s (la lecture attendrait des dizaines de secondes et fausserait la fenêtre). Image exacte : le
    // monde a au moins l'avance voulue, le débit tenu est celui de l'horloge ; sinon l'image est celle de l'instant produit le plus
    // récent, la date du monde.
    let mut world_date = || {
        let (t_present, _) = host.present_tdb_s();
        let exact = host.latest_into(t_present, &mut frame);
        (
            if exact { t_present } else { frame.t_tdb_s },
            Instant::now(),
        )
    };
    std::thread::sleep(RATE_WARMUP);
    let (t_a, wall_a) = world_date();
    std::thread::sleep(RATE_MEASURE);
    let (t_b, wall_b) = world_date();
    assert!(
        started.elapsed() < Duration::from_secs(20),
        "plage des éphémérides"
    );
    for n in host.notices() {
        assert!(
            !matches!(
                n,
                HostNotice::Rejected { .. }
                    | HostNotice::Fatal { .. }
                    | HostNotice::EventSkipped { .. }
            ),
            "notice d'échec : {n:?}"
        );
    }
    host.stop().expect("arrêt");
    let wall_s = wall_b.duration_since(wall_a).as_secs_f64();
    assert!(wall_s >= 8.0, "fenêtre de mesure de {wall_s} s");
    let achieved = (t_b - t_a) / JULIAN_YEAR_S / wall_s;
    println!(
        "CA157 threads={threads} warp_years_per_s={WARP_YEARS_PER_S} achieved_years_per_s={achieved:.4} moons={moons} test_masses={TEST_MASSES}"
    );
}

#[test]
#[ignore = "banc CA-157 : profil release, machine au repos, voir le doc du fichier"]
fn ca157_rate_at_5_years_per_s_one_thread() {
    rate_bench(1);
}

#[test]
#[ignore = "banc CA-157 : profil release, machine au repos, voir le doc du fichier"]
fn ca157_rate_at_5_years_per_s_six_threads() {
    rate_bench(6);
}
