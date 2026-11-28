//! Scène E1.2 réelle du lot 1c : le global à 14 corps dont les 5 barycentres de systèmes portent `GM_B = mu_S`, et les 5
//! sous-systèmes (Jupiter, Saturne, Uranus, Neptune, Pluton) construits depuis `data/` (jamais de valeur de mémoire).
//!
//! Sources lues : `data/bodies/bodies.json` (GM de DE440 du global), `data/ephemeris/2026.json` (états DE441 à T0),
//! `data/bodies/subsystems.json` (GM, zonaux, figure, pôle IAU, `ΔJ_n`), `data/ephemeris-subsystems/AAAA.json` (états
//! `rho` Horizons `500@b` au centroïde du système simulé, une époque par jour à 00:00 TDB). Le montage reproduit
//! l'ordre d'ADR-0029 § 2 sans l'enrobage de région (lot 1d) : le global produit ses pas dans un anneau, les sous-systèmes
//! avancent dans le champ de cet anneau.
#![allow(dead_code)]

use crate::common::{self, Json};
use pandora_sim::integrator::{Integrator, step_natural};
use pandora_sim::subsystem::{SubsystemIntegrator, SubsystemSet, SubsystemSpec, TideField};
use pandora_sim::testmass::ring::PolynomialRing;
use pandora_sim::{
    BodyState, ForceKernel, ForceModel, Ias15, Ias15Config, IauPole, PoleAngle, State,
};

/// 2026-01-01 00:00 TDB, première époque de `data/ephemeris/2026.json` (secondes depuis J2000).
pub const T0_TDB_S: f64 = 820_497_600.0;
pub const DAY_S: f64 = 86_400.0;
/// Année julienne en jours : 100 ans = 36 525 j.
pub const JULIAN_YEAR_DAYS: f64 = 365.25;

fn data(rel: &str) -> Json {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../data")
        .join(rel);
    let text =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{} : {e}", path.display()));
    Json::parse(&text).unwrap_or_else(|e| panic!("{rel} : {e}"))
}

fn is_null(j: &Json) -> bool {
    matches!(j, Json::Null)
}

/// Champ numérique `{value}` absent ou nul : 0 (système sans lune repliée).
fn opt_field(j: &Json, key: &str) -> f64 {
    if j.has(key) && !is_null(j.get(key)) {
        value(j.get(key))
    } else {
        0.0
    }
}

fn value(j: &Json) -> f64 {
    j.get("value").f64()
}

fn state6(j: &Json) -> ([f64; 3], [f64; 3]) {
    let a = j.array();
    assert_eq!(a.len(), 6, "état à 6 composantes");
    (
        [a[0].f64(), a[1].f64(), a[2].f64()],
        [a[3].f64(), a[4].f64(), a[5].f64()],
    )
}

fn find<'a>(list: &'a Json, key: &str, wanted: &str) -> &'a Json {
    list.array()
        .iter()
        .find(|b| b.get(key).str() == wanted)
        .unwrap_or_else(|| panic!("{key} = {wanted} absent"))
}

fn pole_of(j: &Json) -> IauPole {
    let poly = |k: &str| {
        let a = j.get(k).array();
        [a[0].f64(), a[1].f64(), a[2].f64()]
    };
    let angles = j
        .get("angles")
        .array()
        .iter()
        .map(|a| PoleAngle {
            phase_deg: a.get("phase_deg").f64(),
            rate_deg_per_cy: a.get("rate_deg_per_cy").f64(),
            accel_deg_per_cy2: a.get("accel_deg_per_cy2").f64(),
        })
        .collect();
    let terms = |k: &str| -> Vec<(usize, f64)> {
        j.get(k)
            .array()
            .iter()
            .map(|p| (p.array()[0].u64() as usize, p.array()[1].f64()))
            .collect()
    };
    IauPole::new(
        poly("alpha0_deg_poly"),
        poly("delta0_deg_poly"),
        angles,
        terms("alpha_sin_terms_deg"),
        terms("delta_cos_terms_deg"),
    )
    .expect("pôle IAU")
}

/// Un système de la scène : sa construction à T0 et les identifiants de ses membres.
#[derive(Debug, Clone)]
pub struct SceneSystem {
    pub name: String,
    pub global_index: usize,
    pub planet_id: String,
    pub member_ids: Vec<String>,
    pub spec: SubsystemSpec,
}

/// Le global et les systèmes à T0.
#[derive(Debug, Clone)]
pub struct Scene {
    /// Global à 14 corps ; le GM des barycentres de systèmes est `mu_S`.
    pub global: State,
    pub systems: Vec<SceneSystem>,
}

/// Charge la scène E1.2 à T0.
pub fn load_scene() -> Scene {
    let bodies = data("bodies/bodies.json");
    let eph = data("ephemeris/2026.json");
    assert_eq!(
        eph.get("first_epoch_tdb_s").f64(),
        T0_TDB_S,
        "époque de départ"
    );
    let subs = data("bodies/subsystems.json");
    let grid = data("ephemeris-subsystems/2026.json");
    let mut global = Vec::new();
    for (b, e) in bodies
        .get("bodies")
        .array()
        .iter()
        .zip(eph.get("bodies").array())
    {
        assert_eq!(
            b.get("horizons_id").str(),
            e.get("horizons_id").str(),
            "ordre des corps"
        );
        let (position_m, velocity_m_per_s) = state6(&e.get("states").array()[0]);
        global.push(BodyState {
            position_m,
            velocity_m_per_s,
            gm_m3_per_s2: value(b.get("gm_m3_per_s2")),
            radius_m: value(b.get("radius_m")),
        });
    }
    let index_of = |barycentre: &str| {
        bodies
            .get("bodies")
            .array()
            .iter()
            .position(|b| b.get("horizons_id").str() == barycentre)
            .unwrap_or_else(|| panic!("barycentre {barycentre} absent du global"))
    };
    let mut systems = Vec::new();
    for barycentre in ["5", "6", "7", "8", "9"] {
        let head = find(subs.get("systems"), "barycentre_horizons_id", barycentre);
        let grid_head = find(grid.get("systems"), "barycentre_horizons_id", barycentre);
        let planet_id = head.get("planet_horizons_id").str().to_owned();
        let member_ids: Vec<String> = head
            .get("member_horizons_ids")
            .array()
            .iter()
            .map(|m| m.str().to_owned())
            .collect();
        let planet = find(subs.get("bodies"), "horizons_id", &planet_id);
        let zonal = planet.get("zonal");
        let opt = |j: &Json| if is_null(j) { 0.0 } else { value(j) };
        let (mut gm, mut k) = (Vec::new(), Vec::new());
        for id in &member_ids {
            let m = find(subs.get("bodies"), "horizons_id", id);
            gm.push(value(m.get("gm_m3_per_s2")));
            let fig = m.get("figure");
            k.push(if is_null(fig) {
                0.0
            } else {
                let r = value(fig.get("r_s_m"));
                r * r * (value(fig.get("j2_s")) / 2.0 + 3.0 * value(fig.get("c22_s")))
            });
        }
        let (mut rho, mut drho) = (Vec::new(), Vec::new());
        for id in std::iter::once(&planet_id).chain(&member_ids) {
            let (r, v) = grid_state(&grid, id, 0);
            rho.push(r);
            drho.push(v);
        }
        let global_index = index_of(barycentre);
        let spec = SubsystemSpec {
            name: head.get("name").str().to_owned(),
            barycentre: global_index,
            mu_planet_alone_m3_per_s2: value(planet.get("gm_m3_per_s2")),
            mu_planet_effective_m3_per_s2: value(head.get("planet_effective_gm_m3_per_s2")),
            member_gm_m3_per_s2: gm,
            // Pluton : J2 = 0 sans rayon de référence ; 1 m évite toute division par zéro, le terme reste nul.
            r_ref_m: if is_null(zonal.get("r_ref_m")) {
                1.0
            } else {
                value(zonal.get("r_ref_m"))
            },
            j2: opt(zonal.get("j2")),
            j4: opt(zonal.get("j4")),
            delta_j2: opt_field(head, "delta_j2"),
            delta_j4: opt_field(head, "delta_j4"),
            pole: pole_of(planet.get("pole")),
            figure_k_m2: k,
            planet_1pn: true,
            rho_m: rho,
            drho_m_per_s: drho,
            t0_tdb_s: T0_TDB_S,
            eps: pandora_sim::constants::DEFAULT_EPS,
        };
        // GM du barycentre : la somme des GM du système (ADR-0029 § 1) ; contrôle croisé avec le fichier de la grille.
        let mu_s = spec.system_gm_m3_per_s2();
        let file_mu_s = grid_head.get("system_gm_m3_per_s2").f64();
        assert!(
            (mu_s / file_mu_s - 1.0).abs() < 8.0 * f64::EPSILON,
            "{barycentre}: {mu_s} {file_mu_s}"
        );
        global[global_index].gm_m3_per_s2 = mu_s;
        systems.push(SceneSystem {
            name: spec.name.clone(),
            global_index,
            planet_id,
            member_ids,
            spec,
        });
    }
    Scene {
        global: State {
            t_tdb_s: T0_TDB_S,
            bodies: global,
        },
        systems,
    }
}

fn grid_state(grid: &Json, id: &str, day: usize) -> ([f64; 3], [f64; 3]) {
    let b = find(grid.get("bodies"), "horizons_id", id);
    state6(&b.get("states").array()[day])
}

/// États de référence Horizons (`rho` au centroïde du système simulé) du jour `day` du fichier de l'année `year` :
/// la planète effective d'abord, puis les membres. Jamais produits par le simulateur.
pub fn reference_rho(year: i32, day: usize, system: &SceneSystem) -> Vec<([f64; 3], [f64; 3])> {
    let grid = data(&format!("ephemeris-subsystems/{year}.json"));
    assert_eq!(
        grid.get("first_epoch_tdb_s").f64() + day as f64 * DAY_S,
        grid.get("first_epoch_tdb_s").f64() + day as f64 * grid.get("step_s").f64(),
        "pas quotidien"
    );
    std::iter::once(&system.planet_id)
        .chain(&system.member_ids)
        .map(|id| grid_state(&grid, id, day))
        .collect()
}

/// Époque (s TDB) du jour `day` du fichier de l'année `year` (lue dans le fichier).
pub fn grid_epoch_tdb_s(year: i32, day: usize) -> f64 {
    let grid = data(&format!("ephemeris-subsystems/{year}.json"));
    grid.get("first_epoch_tdb_s").f64() + day as f64 * grid.get("step_s").f64()
}

fn global_forces() -> ForceModel {
    ForceModel {
        kernel: ForceKernel::Pairwise,
        solar_1pn: true,
    }
}

/// Global `Ias15` produisant ses polynômes dans un anneau, et les sous-systèmes avançant dans son champ.
pub struct Montage {
    pub global: Ias15,
    pub ring: PolynomialRing,
    pub gm: Vec<f64>,
    pub set: Option<SubsystemSet>,
    pub global_steps: u64,
    /// Libère les anneaux derrière le plus ancien consommateur (la capacité ne change aucun résultat, ADR-0009 règle 9).
    pub prune_rings: bool,
    /// Plus grand `|sum mu_k rho_k| / mu_S` observé après chaque pas global, par système, m.
    pub worst_barycentre_offset_m: Vec<f64>,
}

impl Montage {
    /// Montage à T0. `threads` : fils des sous-systèmes ; `keep_rings` : anneaux des sous-systèmes (lecture à un instant).
    pub fn new(scene: &Scene, with_subsystems: bool, threads: usize, keep_rings: bool) -> Self {
        let mut global = Ias15::new(Ias15Config::default()).expect("Ias15");
        global.reset(&scene.global, global_forces()).expect("reset");
        let n = scene.global.bodies.len();
        let set = with_subsystems.then(|| {
            let systems = scene
                .systems
                .iter()
                .map(|s| {
                    let init = s.spec.clone().into_init().expect("spec");
                    SubsystemIntegrator::new(&init, keep_rings).expect("sous-système")
                })
                .collect();
            let set = SubsystemSet::new(systems, threads).expect("ensemble");
            let gm: Vec<f64> = scene.global.bodies.iter().map(|b| b.gm_m3_per_s2).collect();
            set.check_global_gm(&gm).expect("GM des barycentres");
            set
        });
        Self {
            global,
            ring: PolynomialRing::new(n),
            gm: scene.global.bodies.iter().map(|b| b.gm_m3_per_s2).collect(),
            set,
            global_steps: 0,
            prune_rings: true,
            worst_barycentre_offset_m: vec![0.0; scene.systems.len()],
        }
    }

    fn push_global_step(&mut self) {
        step_natural(&mut self.global).expect("pas global");
        let n = self.gm.len();
        self.ring
            .push(self.global.step_polynomial(), vec![[0.0; 3]; n])
            .expect("anneau");
        self.global_steps += 1;
    }

    fn advance_subsystems(&mut self) {
        let t_g = self.global.time_tdb_s();
        let Some(set) = self.set.as_mut() else { return };
        let tide = TideField {
            ring: &self.ring,
            ring_origin_tdb_s: T0_TDB_S,
            global_gm_m3_per_s2: &self.gm,
            barycentre: 0,
            primary_1pn: Some(0),
        };
        set.advance_within(&tide, t_g).expect("sous-systèmes");
        for (slot, s) in set.systems().iter().enumerate() {
            let (pos, _) = s.current_state();
            let gm = s.gm();
            let mu_s: f64 = gm.iter().sum();
            let mut sum = [0.0; 3];
            for (m, r) in pos.iter().enumerate() {
                for c in 0..3 {
                    sum[c] += gm[m] * r[c];
                }
            }
            let off = (sum[0] * sum[0] + sum[1] * sum[1] + sum[2] * sum[2]).sqrt() / mu_s;
            self.worst_barycentre_offset_m[slot] = self.worst_barycentre_offset_m[slot].max(off);
        }
    }

    /// Avance le global, puis les sous-systèmes, jusqu'à ce que tout couvre `t_tdb_s` (ADR-0029 § 2, étapes 1 et 2) ;
    /// libère les anneaux derrière le plus ancien consommateur.
    pub fn advance_to(&mut self, t_tdb_s: f64) {
        loop {
            while self.global.time_tdb_s() < t_tdb_s {
                self.push_global_step();
                self.advance_subsystems();
                self.prune(t_tdb_s);
            }
            self.advance_subsystems();
            let covered = self
                .set
                .as_ref()
                .is_none_or(|s| s.min_time_tdb_s() >= t_tdb_s);
            if covered {
                return;
            }
            self.push_global_step();
            self.advance_subsystems();
        }
    }

    fn prune(&mut self, target_tdb_s: f64) {
        if !self.prune_rings {
            return;
        }
        let oldest = self
            .set
            .as_ref()
            .map_or(self.global.time_tdb_s(), SubsystemSet::min_time_tdb_s);
        self.ring.drop_before(oldest);
        if let Some(set) = self.set.as_mut() {
            // Garde 40 jours avant la cible pour pouvoir la lire dans les anneaux des sous-systèmes.
            set.drop_rings_before(target_tdb_s - 40.0 * DAY_S);
        }
    }

    /// SHA-256 D7 de l'état du global seul.
    pub fn global_hash(&self) -> String {
        common::hash_hex(&self.global.state())
    }

    /// Hachage D7 de l'ensemble : global, puis sous-systèmes par indice croissant.
    pub fn full_hash(&self) -> String {
        let mut parts = self.global_hash();
        if let Some(set) = &self.set {
            parts.push_str(&pandora_sim::to_hex(set.hash()));
        }
        parts
    }

    /// Champ du global (pour lire les états absolus).
    pub fn tide(&self) -> TideField<'_> {
        TideField {
            ring: &self.ring,
            ring_origin_tdb_s: T0_TDB_S,
            global_gm_m3_per_s2: &self.gm,
            barycentre: 0,
            primary_1pn: Some(0),
        }
    }
}
