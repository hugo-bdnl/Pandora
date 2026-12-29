//! Contrôles d'un snapshot N-corps décodé d'un fichier, AVANT tout rejeu (revue U4, point 1 ; ADR-0027 point 7).
//!
//! `restore` reprend `dt_max`, `epsilon` et l'origine de grille du snapshot, et `instantiate_region` construit la
//! configuration depuis `snapshot.params` : `check_snapshot` y compare donc le snapshot à lui-même. Sans ces contrôles,
//! un fichier au SHA-256 recalculé fait boucler le rejeu ou le fait durer des heures :
//! - `dt_max` absorbé par l'arrondi devant `t` (1e-290) : la fin de bloc `(floor(t/dt)+1)*dt` n'avance plus ;
//! - `dt_max` de 1 s, `level_max` de 52, origine de grille de 1e30 : un nombre énorme de blocs ou de niveaux ;
//! - un écart immense entre l'instant de la région et celui des masses-tests : des décennies de rejeu.
//!
//! Ce que le produit écrit est connu, donc exigé : les valeurs de [`default_step_params`] (seule l'origine de grille est
//! libre ; `epsilon` des masses-tests et des paramètres de pas vaut `DEFAULT_EPS` au bit près : tous les chemins du
//! produit, `world.rs`, `testmass_start.rs`, `world_aim.rs` et `world_fidelity.rs`, écrivent cette valeur, et rien ne
//! borne les sous-pas acceptés d'une masse-test ; l'`epsilon` de l'intégrateur massif reste libre, voir
//! `RESTORE_REPLAY_MAX_PAIR_EVALS`), un `dt_max` de la forme que
//! `test_mass_dt_max_s` peut rendre, les valeurs de production de `shared_level_max` et `retained_spans`, et des
//! instants cohérents entre eux. Un contrôle qui échoue refuse le fichier (`sim-invalid`).

use pandora_sim::constants::{DEFAULT_EPS, TEST_MASS_DT_MAX_S};
use pandora_sim::{Ias15, SimError, StepParams, TestMassConfig, is_test_mass_dt_max_s};

use super::default_step_params;
use super::snapshot::NBodySnapshot;
use crate::time::{SIM_MAX_TDB_S, T0_MIN_TDB_S};

fn invalid(what: impl Into<String>) -> SimError {
    SimError::Invalid(what.into())
}

/// Les paramètres de pas autres que l'origine, `epsilon` et `dt_max` des masses-tests sont ceux du produit, au bit près.
fn same_fixed_params(file: &StepParams, product: &StepParams) -> bool {
    file.dt_max_massive_s.to_bits() == product.dt_max_massive_s.to_bits()
        && file.safety_factor.to_bits() == product.safety_factor.to_bits()
        && file.corrector_threshold.to_bits() == product.corrector_threshold.to_bits()
        && file.corrector_max_iterations == product.corrector_max_iterations
        && file.level_max == product.level_max
        && file.limiter_eta.to_bits() == product.limiter_eta.to_bits()
}

impl NBodySnapshot<Ias15> {
    /// Refuse un snapshot décodé dont un paramètre de bloc n'est pas une valeur que le produit écrit (voir le module).
    ///
    /// Fenêtres d'instants, avec `t_c` l'instant commun des masses-tests, `t_r` celui de la région, `dt` le `dt_max` :
    /// - `-retained_spans x dt <= t_r - t_c <= dt` : un snapshot pris au début du bloc qui contient `t_r` donne
    ///   `0 <= t_r - t_c < dt` ; le repli sur l'état commun courant (`NBodyRegion::snapshot`) peut le laisser en avance
    ///   d'au plus la fenêtre de balayage (`retained_spans` blocs). Le rejeu, lui, ne va que vers l'avant : l'écart
    ///   positif est borné à un bloc ;
    /// - `t_c - dt_max_massive_s <= t_massif <= t_c` : le massif repart du début du pas qui contient `t_c`, et un pas
    ///   massif ne dépasse pas `dt_max_massive_s` (une année julienne). Le pas massif peut être plus long que `dt` des
    ///   masses-tests (un corps léger en orbite serrée ne contraint pas `dt`), d'où cette borne et non `dt`.
    ///
    /// # Errors
    /// `SimError::Invalid` au premier contrôle qui échoue, message nommant le champ.
    pub(super) fn check_production_limits(&self) -> Result<(), SimError> {
        let (tm, p) = (&self.test_masses, &self.params);
        let dt_max_s = tm.dt_max_s();
        if !is_test_mass_dt_max_s(dt_max_s) {
            return Err(invalid(format!(
                "dt_max {dt_max_s} s : de la forme {TEST_MASS_DT_MAX_S} s / 2^k, 0 <= k <= 15 exigé"
            )));
        }
        if dt_max_s.to_bits() != p.dt_max_test_mass_s.to_bits() {
            return Err(invalid(
                "dt_max des masses-tests différent de celui des paramètres de pas",
            ));
        }
        if tm.grid_origin_tdb_s().to_bits() != p.grid_origin_tdb_s.to_bits() {
            return Err(invalid(
                "origine de grille des masses-tests différente de celle des paramètres de pas",
            ));
        }
        if !(T0_MIN_TDB_S..=SIM_MAX_TDB_S).contains(&p.grid_origin_tdb_s) {
            return Err(invalid(format!(
                "origine de grille {} s TDB hors de la plage du monde",
                p.grid_origin_tdb_s
            )));
        }
        if tm.epsilon().to_bits() != p.epsilon.to_bits() {
            return Err(invalid(
                "epsilon des masses-tests différent de celui des paramètres de pas",
            ));
        }
        // Aucun budget ne borne les sous-pas acceptés d'une masse-test (`MAX_REJECTIONS_PER_STEP` ne compte que les
        // rejets consécutifs) : 1e-30 donne des milliers de sous-pas par particule et par bloc, 1e-60 jusqu'à 1e8.
        if p.epsilon.to_bits() != DEFAULT_EPS.to_bits() {
            return Err(invalid(format!(
                "epsilon {} : DEFAULT_EPS ({DEFAULT_EPS}) exigé pour les masses-tests et les paramètres de pas",
                p.epsilon
            )));
        }
        let product = default_step_params(p.grid_origin_tdb_s, DEFAULT_EPS);
        if !same_fixed_params(p, &product) {
            return Err(invalid(
                "paramètres de pas différents de ceux du produit (dt_max massif, facteur de sécurité, correcteur, level_max, limiteur)",
            ));
        }
        let config = TestMassConfig::new(Vec::new(), Vec::new(), None, false, product);
        if self.shared_level_max != config.shared_level_max
            || self.retained_spans != config.retained_spans
        {
            return Err(invalid(
                "shared_level_max ou retained_spans différents des valeurs du produit",
            ));
        }
        self.check_instants(dt_max_s)
    }

    fn check_instants(&self, dt_max_s: f64) -> Result<(), SimError> {
        let (t_region_s, t_common_s) = (self.time_tdb_s, self.test_masses.time_tdb_s());
        if !(T0_MIN_TDB_S..=SIM_MAX_TDB_S).contains(&t_region_s) {
            return Err(invalid(format!(
                "instant de la région {t_region_s} s TDB hors de la plage du monde"
            )));
        }
        let gap_s = t_region_s - t_common_s;
        let lead_s = self.retained_spans as f64 * dt_max_s;
        if !(-lead_s..=dt_max_s).contains(&gap_s) {
            return Err(invalid(format!(
                "écart région / masses-tests {gap_s} s : de {} à {dt_max_s} s exigé",
                -lead_s
            )));
        }
        let massive_s = self.massive.time_tdb_s();
        let step_max_s = self.params.dt_max_massive_s;
        if !(t_common_s - step_max_s..=t_common_s).contains(&massive_s) {
            return Err(invalid(format!(
                "instant massif {massive_s} s hors de [{} ; {t_common_s}] s",
                t_common_s - step_max_s
            )));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    //! Revue U4, N2 : le budget de rejeu d'un snapshot décodé est un coût en évaluations de paires, pas un nombre de pas.
    //! Pas d'horloge ici (règle D5 de `static_rules.rs`) : le délai de refus est borné par `recv_timeout` d'un fil.

    use std::time::Duration;

    use pandora_model::{DynamicsRole, ObjectId, StateVector};
    use pandora_sim::codec::{ByteReader, StateCodec};
    use pandora_sim::constants::{AU_M, DAY_S, DEFAULT_EPS, GM_SUN_M3_PER_S2};
    use pandora_sim::det_math::{cos, sin};
    use pandora_sim::{ForceKernel, ForceModel, Ias15, Ias15Config};

    use super::NBodySnapshot;
    use crate::region::RegionPropagator;
    use crate::region::nbody::replay::{
        RESTORE_REPLAY_MAX_PAIR_EVALS, ReplayBudget, replay_step_cost, replay_substep_cost,
    };
    use crate::region::nbody::{NBodyRegion, default_step_params};
    use crate::world::{RegionBody, RegionBuild};

    /// Délai de refus exigé (ADR-0027, EF-31b : un fichier refusé ne fige pas l'application).
    const REFUSAL_LIMIT: Duration = Duration::from_secs(10);

    fn circular(a_m: f64, phase: f64) -> StateVector {
        let v = (GM_SUN_M3_PER_S2 / a_m).sqrt();
        StateVector {
            position_m: [a_m * cos(phase), a_m * sin(phase), 0.0],
            velocity_m_per_s: [-v * sin(phase), v * cos(phase), 0.0],
        }
    }

    /// Le Soleil, `n_massive - 1` corps légers sur des orbites circulaires espacées de 2 % (sans rencontre) et deux
    /// masses-tests.
    fn build(n_massive: usize) -> RegionBuild {
        let body = |id: u64, role, state, gm, radius_m| RegionBody {
            id: ObjectId(id),
            role,
            state,
            gm_m3_per_s2: gm,
            radius_m,
        };
        let rest = StateVector {
            position_m: [0.0; 3],
            velocity_m_per_s: [0.0; 3],
        };
        let mut bodies = vec![body(
            0,
            DynamicsRole::Massive,
            rest,
            GM_SUN_M3_PER_S2,
            7.0e8,
        )];
        let (mut a_m, mut phase) = (0.3 * AU_M, 0.0);
        for id in 1..n_massive as u64 {
            bodies.push(body(
                id,
                DynamicsRole::Massive,
                circular(a_m, phase),
                1.0e12,
                1.0e5,
            ));
            (a_m, phase) = (a_m * 1.02, phase + 2.399_963);
        }
        for (k, a) in [(0, 2.5), (1, 3.0)] {
            let id = n_massive as u64 + k;
            bodies.push(body(
                id,
                DynamicsRole::TestMass,
                circular(a * AU_M, 1.0 + a),
                0.0,
                0.0,
            ));
        }
        RegionBuild {
            non_gravity: Vec::new(),
            flat_planets: Default::default(),
            zonal: None,
            systems: None,
            t0_tdb_s: 0.0,
            grid_epoch_tdb_s: 0.0,
            primary: Some(ObjectId(0)),
            solar_1pn: true,
            test_mass_categories: Vec::new(),
            bodies,
        }
    }

    fn region(n_massive: usize) -> NBodyRegion<Ias15> {
        NBodyRegion::new(
            &build(n_massive),
            Ias15::new(Ias15Config::default()).unwrap(),
            ForceModel {
                kernel: ForceKernel::Pairwise,
                solar_1pn: true,
            },
            default_step_params(0.0, DEFAULT_EPS),
            1,
        )
        .unwrap()
    }

    /// Le snapshot d'une région de `n_massive` corps massifs à 10 j, encodé, `epsilon` de l'intégrateur massif remplacé,
    /// SHA-256 sans objet ici (le décodeur de section ne le lit pas), puis décodé comme depuis un fichier.
    fn decoded_with_massive_eps(n_massive: usize, eps: f64) -> NBodySnapshot<Ias15> {
        let mut r = region(n_massive);
        r.advance_to(10.0 * DAY_S).unwrap();
        let snapshot = r.snapshot();
        let mut bytes = Vec::new();
        snapshot.encode(&mut bytes);
        // Section : instant, `Ias15Config`, puis le snapshot de l'intégrateur : effectif (8 octets), `eps`.
        let mut cursor = ByteReader::new(&bytes);
        cursor.f64("t").unwrap();
        Ias15Config::decode(&mut cursor).unwrap();
        let at = bytes.len() - cursor.remaining() + 8;
        bytes[at..at + 8].copy_from_slice(&eps.to_le_bytes());
        NBodySnapshot::<Ias15>::decode_ias15(
            &mut ByteReader::new(&bytes),
            &ReplayBudget::for_file_load(),
        )
        .expect("décodage")
    }

    /// Restaure `snapshot` dans une région neuve de `n_massive` corps, sur un fil : `Some(message)` du refus, ou `None`
    /// si la restauration réussit ; panique si elle ne rend pas la main en [`REFUSAL_LIMIT`].
    fn restore_refusal(n_massive: usize, snapshot: NBodySnapshot<Ias15>) -> Option<String> {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut fresh = region(n_massive);
            let outcome = fresh.restore(&snapshot).err().map(|e| format!("{e:?}"));
            let _ = tx.send(outcome);
        });
        rx.recv_timeout(REFUSAL_LIMIT).unwrap_or_else(|_| {
            panic!("restore ne rend pas la main en {REFUSAL_LIMIT:?} ({n_massive} corps massifs)")
        })
    }

    /// N2 : 300 corps massifs, `epsilon` massif de 1e-60 (libre, `j3d`) : un budget en PAS laisserait 50 000 pas de
    /// quelque 8 ms (environ 7 min) ; un budget en évaluations de paires refuse en moins de 10 s.
    #[test]
    fn n2_a_large_region_with_a_tiny_massive_eps_is_refused_fast() {
        let snapshot = decoded_with_massive_eps(300, 1.0e-60);
        let message = restore_refusal(300, snapshot).expect("refus attendu");
        assert!(message.contains("budget"), "{message}");
    }

    /// Scène d'E1.2 (lot 1g, R29). Corps massifs du global : 14 avec les sous-systèmes vivants (le produit au départ), 15 avec le
    /// système Terre–Lune dissous (la lune rasante du pire bloc entre dans le système et le dissout), 26 quand tous le sont, 36
    /// avec 10 corps ajoutés. Pire bloc légitime (lune rasante autour de la Terre, 19 500 pas par bloc de 32 j) et rejeu des
    /// 10 000 masses-tests du jeu complet dans le même fichier : au plus 1 780 000 unités sur les quatre scènes mesurées par
    /// `replay_tests::replay_units_measure` (systèmes vivants : 0,75 à 1,03 million ; un bloc de 26 corps : 1,36 à 1,78 ;
    /// avec 10 corps ajoutés : 0,79 à 1,40), à treize dates de 8 j en 8 j jusqu'à +104 j.
    const LIVE_SYSTEMS_GLOBAL_BODIES: usize = 14;
    const ONE_SYSTEM_DISSOLVED_BODIES: usize = 15;
    const PRODUCT_MASSIVE_BODIES: usize = 26;
    const WORST_LEGITIMATE_STEPS_PER_BLOCK: u64 = 19_500;
    const FULL_SET_TEST_MASS_UNITS: u64 = 1_780_000;

    fn worst_block_units(massive_bodies: usize) -> u64 {
        WORST_LEGITIMATE_STEPS_PER_BLOCK * replay_step_cost(massive_bodies)
            + FULL_SET_TEST_MASS_UNITS
    }

    /// Un monde légitime n'est jamais refusé. Le budget (25 millions, borné par les 10 s de refus d'EF-31b) laisse au moins 2,5
    /// fois le pire bloc quand un seul système est dissous (N = 15, le cas où la lune rasante existe), et 1,5 fois quand les 26 corps
    /// sont dans le global, cas extrême. Avec 36 corps il tombe à environ 1 : la marge de 2,5 de l'étape E1.1 n'est plus tenable
    /// avec la borne de 10 s (R29, rapport du lot 1g).
    #[test]
    fn n2_the_budget_keeps_a_margin_over_the_worst_legitimate_block() {
        let margin = |n| RESTORE_REPLAY_MAX_PAIR_EVALS as f64 / worst_block_units(n) as f64;
        assert!(
            margin(LIVE_SYSTEMS_GLOBAL_BODIES) >= 2.5,
            "14 corps : {}",
            margin(LIVE_SYSTEMS_GLOBAL_BODIES)
        );
        assert!(
            margin(ONE_SYSTEM_DISSOLVED_BODIES) >= 2.5,
            "15 corps : {}",
            margin(ONE_SYSTEM_DISSOLVED_BODIES)
        );
        assert!(
            margin(PRODUCT_MASSIVE_BODIES) >= 1.5,
            "26 corps : {}",
            margin(PRODUCT_MASSIVE_BODIES)
        );
    }

    /// Une tentative de sous-pas de masse-test coûte plus avec plus de corps massifs, et le budget en laisse d'autant
    /// moins : 14 corps (produit) et 300 corps.
    #[test]
    fn n3_the_substep_cost_grows_with_the_massive_body_count() {
        let costs: Vec<u64> = [1, 2, 14, 120, 300]
            .into_iter()
            .map(replay_substep_cost)
            .collect();
        assert!(costs.windows(2).all(|w| w[0] < w[1]), "{costs:?}");
        assert_eq!(replay_substep_cost(14), 12 + 14 + 7);
    }

    /// Partie de démo livrée (jeu complet, 14 corps massifs au global avec les sous-systèmes vivants, 10 000 masses-tests) : son
    /// rejeu consomme au plus [`FULL_SET_TEST_MASS_UNITS`] (la valeur mesurée du calibrage ; un changement de coût la dépasserait).
    /// Fichier généré hors git (`sim-cli game demo --set full`) : sans lui le test ne joue pas (échec si
    /// `PANDORA_REQUIRE_DEMO` est défini) ; présent mais illisible ou périmé, il échoue.
    #[test]
    fn n3_the_full_demo_replay_stays_inside_the_calibration() {
        use crate::region::RebuildContext;
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../data/saves/demo-meteor-moon.pandora-save");
        if !path.is_file() {
            assert!(
                std::env::var_os("PANDORA_REQUIRE_DEMO").is_none(),
                "partie de démo absente et PANDORA_REQUIRE_DEMO défini"
            );
            eprintln!("n3 : partie de démo absente, mesure non jouée");
            return;
        }
        let file = pandora_scenario::save::read_save(&path).expect("partie de démo lisible");
        let budget = ReplayBudget::for_file_load();
        let snapshot =
            NBodySnapshot::<Ias15>::decode_ias15(&mut ByteReader::new(&file.sections[0]), &budget)
                .expect("section de la partie de démo");
        let root = pandora_data::locate_root(
            Some(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")),
            std::path::Path::new("."),
        )
        .expect("racine des données");
        let ds = pandora_data::load(&root).expect("chargement");
        let ctx = RebuildContext {
            flat_planets: Default::default(),
            shards: 1,
            test_mass_categories: Vec::new(),
            oblate: Default::default(),
            local_ids: Vec::new(),
            debris: std::collections::BTreeSet::new(),
            systems: crate::solar_systems::systems_context(&ds).expect("contexte"),
        };
        snapshot.instantiate_region(&ctx).expect("rejeu de la démo");
        let used = RESTORE_REPLAY_MAX_PAIR_EVALS - budget.remaining_units();
        assert_eq!(
            snapshot.massive_template().len(),
            LIVE_SYSTEMS_GLOBAL_BODIES
        );
        assert!(
            snapshot.test_masses.final_len() > 1_000,
            "jeu complet attendu : {} masses-tests",
            snapshot.test_masses.final_len()
        );
        assert!(
            used <= FULL_SET_TEST_MASS_UNITS,
            "{used} unités consommées pour {FULL_SET_TEST_MASS_UNITS} calibrées"
        );
        eprintln!(
            "n3 : rejeu de la démo complète = {used} unités sur {RESTORE_REPLAY_MAX_PAIR_EVALS}"
        );
    }

    /// Le coût d'un pas croît avec N : le même budget permet d'autant moins de pas que la région est grande.
    #[test]
    fn n2_the_step_cost_grows_with_the_pair_count() {
        let costs: Vec<u64> = [1, 2, 14, 300, 3_000]
            .into_iter()
            .map(replay_step_cost)
            .collect();
        assert!(costs.windows(2).all(|w| w[0] < w[1]), "{costs:?}");
        assert_eq!(replay_step_cost(14), 91 + 15 * 14);
        assert!(RESTORE_REPLAY_MAX_PAIR_EVALS / replay_step_cost(3_000) < 10);
    }

    /// Le refus des petites régions (peu de paires) reste rapide aussi : 2 corps, eps massif de 1e-60.
    #[test]
    fn n2_a_two_body_region_with_a_tiny_massive_eps_is_refused_fast() {
        let snapshot = decoded_with_massive_eps(2, 1.0e-60);
        let message = restore_refusal(2, snapshot).expect("refus attendu");
        assert!(message.contains("budget"), "{message}");
    }
}
