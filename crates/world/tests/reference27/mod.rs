//! Modèle de RÉFÉRENCE à 27 corps des contrôles de données (CA-26, décision owner D59, option E ;
//! `docs/physics/arbitrage-ca26-fermeture.md` § 2.1, § 2.2 et § 4 E).
//!
//! Horizons intègre les petits corps avec les 16 plus massifs astéroïdes de la ceinture principale (liste
//! SB441-N16) ; le produit n'en attire que 3 (Cérès, Pallas, Vesta, EF-02 : 14 corps). Ce module ajoute au massif les 13
//! autres pour les SEULS contrôles de données : fermeture des époques stockées et exactitude à T0. Le modèle du produit
//! n'est pas modifié (`MassiveExtension` : le produit passe `ProductModel`, ce module est une autre implémentation, dans
//! les tests seulement).
//!
//! # Sources
//! - Liste des 16 et GM : D. Farnocchia, *Small-Body Perturber Files SB441-N16 and SB441-N343*, JPL IOM 392R-21-005,
//!   2021-03-30, <https://ssd.jpl.nasa.gov/ftp/eph/small_bodies/asteroids_de441/SB441_IOM392R-21-005_perturbers.pdf>,
//!   table 1 (nom, numéro, identifiant SPICE, GM en au³/j², « les GM sont ceux de DE441 », Park et al. 2021, AJ 161,
//!   105). Les 13 GM ci-dessous sont recopiés de la table 1 en pleine précision (17 chiffres), jamais de mémoire. La liste
//!   des 16 est confirmée par les identifiants SPICE lus dans `sb441-n16.bsp` lui-même (cible 2000001 ... 2000704,
//!   centre 10, repère J2000, type 2).
//! - États : `sb441-n16.bsp` (SPK de type 2, polynômes de Tchebychev, centre le Soleil), même répertoire que le mémo,
//!   <https://ssd.jpl.nasa.gov/ftp/eph/small_bodies/asteroids_de441/sb441-n16.bsp>, 645 727 232 octets. Chemin :
//!   `PANDORA_SB441_N16` ou, par défaut, `.cache/sb441-n16.bsp` à la racine du dépôt (`/.cache/` est ignoré par git ;
//!   615,8 Mo, hors dépôt, à télécharger pour ce seul contrôle, ADR-0019). Le fichier est contrôlé par sa taille et
//!   son empreinte SHA-256.
//! - Diamètres (rayons, sans effet hors contact) : JPL SBDB, `sbdb.api?sstr=<n>&phys-par=1`, champ `diameter` en km,
//!   consulté le 2026-11-04 (NEOWISE, IRAS, Shepard et al. 2021 selon l'objet, [SBDB] de `masses-tests-donnees.md` § 1).
//!
//! Les 3 corps déjà dans le produit gardent leurs GM de DE440 (`bodies.json`) ; ceux de la table 1 pour ces trois-là
//! diffèrent au plus de l'écart DE440/DE441, sans effet ici.
//!
//! Contrôle du lecteur (2026-11-04, hors dépôt) : états des 13 corps tous les 7 jours de 1975 à 2078 comparés à l'export
//! CSPICE (`spkez`) de l'astrophysicist : 0,24 mm et 1,1 x 10^-11 m/s au pire ; GM identiques à 2 x 10^-16 près.
//!
//! Lecture du SPK : `std` seulement (pas de bibliothèque SPICE, le test est autonome). Les états héliocentriques sont
//! ramenés au barycentre du système solaire par l'état du Soleil de la grille Horizons du massif (`massive.bodies[0]`),
//! le même Soleil qu'utilise le reste du massif.
#![allow(dead_code)]

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;

use pandora_data::calendar;
use pandora_sim::constants::{AU_M, DAY_S};
use pandora_sim::{BodyState, SimError, State};
use pandora_world::WorldError;
use pandora_world::region::testmass_start::MassiveExtension;
use sha2::{Digest, Sha256};

/// Taille de `sb441-n16.bsp` (octets), contrôlée avant toute lecture.
pub const SPK_SIZE_BYTES: u64 = 645_727_232;
/// SHA-256 de `sb441-n16.bsp` tel que téléchargé le 2026-11-04 (empreinte constatée : le serveur JPL n'en publie pas).
pub const SPK_SHA256: &str = "919d612ce3c72a78fc7158f9120156542d0f21e6b8b052e4c1339c759747fd90";

/// Un perturbateur de SB441-N16 absent du modèle du produit.
#[derive(Debug, Clone, Copy)]
pub struct Perturber {
    pub number: u32,
    pub name: &'static str,
    /// Identifiant SPICE (2000000 + numéro).
    pub spice_id: i32,
    /// GM, au³/j² (table 1 de l'IOM 392R-21-005).
    pub gm_au3_per_d2: f64,
    /// Diamètre SBDB, km.
    pub diameter_km: f64,
}

impl Perturber {
    pub fn gm_m3_per_s2(&self) -> f64 {
        self.gm_au3_per_d2 * AU_M * AU_M * AU_M / (DAY_S * DAY_S)
    }

    pub fn radius_m(&self) -> f64 {
        self.diameter_km * 500.0
    }
}

macro_rules! perturber {
    ($n:expr, $name:expr, $gm:expr, $d:expr) => {
        Perturber {
            number: $n,
            name: $name,
            spice_id: 2_000_000 + $n as i32,
            gm_au3_per_d2: $gm,
            diameter_km: $d,
        }
    };
}

/// Les 13 perturbateurs ajoutés, par GM décroissant (ordre de la table 1). Les chiffres sont ceux de la table 1, en
/// pleine précision (17 chiffres, au-delà du `f64` : recopiés sans troncature pour pouvoir être relus contre le mémo).
#[allow(clippy::excessive_precision)]
pub const PERTURBERS: [Perturber; 13] = [
    perturber!(10, "Hygiea", 1.2542530761640810e-14, 407.12),
    perturber!(511, "Davida", 8.6836253492286545e-15, 270.327),
    perturber!(704, "Interamnia", 6.3110343420878887e-15, 306.313),
    perturber!(52, "Europa", 5.9824315264869841e-15, 303.918),
    perturber!(87, "Sylvia", 4.8345606546105521e-15, 253.051),
    perturber!(15, "Eunomia", 4.5107799051436795e-15, 231.689),
    perturber!(3, "Juno", 4.2823439677995011e-15, 246.596),
    perturber!(16, "Psyche", 3.5445002842488978e-15, 222.0),
    perturber!(107, "Camilla", 3.2191392075878588e-15, 210.370),
    perturber!(88, "Thisbe", 2.6529436610356353e-15, 232.0),
    perturber!(7, "Iris", 2.5416014973471498e-15, 199.83),
    perturber!(31, "Euphrosyne", 2.4067012218937576e-15, 267.080),
    perturber!(65, "Cybele", 2.0917175955133682e-15, 237.26),
];

/// Les 3 des 16 déjà dans le massif du produit (numéros).
pub const PRODUCT_PERTURBERS: [u32; 3] = [1, 2, 4];

/// Évalue en `s` (dans [-1, 1]) le polynôme de Tchebychev `sum c_k T_k(s)` et sa dérivée par rapport à `s`.
pub fn chebyshev(coefficients: &[f64], s: f64) -> (f64, f64) {
    let (mut t_prev, mut t) = (1.0, s);
    let (mut d_prev, mut d) = (0.0, 1.0);
    let mut value = coefficients[0];
    let mut derivative = 0.0;
    if coefficients.len() > 1 {
        value += coefficients[1] * t;
        derivative += coefficients[1] * d;
    }
    for c in coefficients.iter().skip(2) {
        let t_next = 2.0 * s * t - t_prev;
        let d_next = 2.0 * t + 2.0 * s * d - d_prev;
        (t_prev, t) = (t, t_next);
        (d_prev, d) = (d, d_next);
        value += c * t;
        derivative += c * d;
    }
    (value, derivative)
}

/// Segment SPK de type 2 : une cible, un centre, un intervalle de temps ET, des enregistrements de Tchebychev.
#[derive(Debug, Clone)]
struct Segment {
    target: i32,
    center: i32,
    frame: i32,
    start_et: f64,
    end_et: f64,
    /// Mot (1-indexé) de début du segment et de fin.
    begin: u64,
    end: u64,
    init: f64,
    interval_s: f64,
    record_words: usize,
    records: usize,
}

/// Lecteur de `sb441-n16.bsp`.
pub struct Spk {
    file: File,
    segments: Vec<Segment>,
    /// Dernier enregistrement lu par cible : `(cible, indice de segment, indice d'enregistrement, mots)`.
    cache: Vec<(i32, usize, usize, Vec<f64>)>,
}

fn invalid(what: impl Into<String>) -> WorldError {
    WorldError::Sim(SimError::Invalid(what.into()))
}

pub fn spk_path() -> PathBuf {
    std::env::var_os("PANDORA_SB441_N16").map_or_else(
        || {
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .join(".cache")
                .join("sb441-n16.bsp")
        },
        PathBuf::from,
    )
}

impl Spk {
    /// Ouvre le fichier et lit les résumés de segments (DAF/SPK, petit-boutiste).
    ///
    /// # Errors
    /// Fichier absent, de taille inattendue ou qui n'est pas un SPK DAF `LTL-IEEE` de type 2.
    pub fn open(path: &std::path::Path) -> Result<Self, String> {
        let mut file = File::open(path).map_err(|e| {
            format!(
                "{} : {e} (télécharger sb441-n16.bsp, voir l'en-tête de tests/reference27/mod.rs)",
                path.display()
            )
        })?;
        let size = file.metadata().map_err(|e| e.to_string())?.len();
        if size != SPK_SIZE_BYTES {
            return Err(format!(
                "{} : {size} octets, {SPK_SIZE_BYTES} attendus",
                path.display()
            ));
        }
        let mut header = [0_u8; 1024];
        file.read_exact(&mut header).map_err(|e| e.to_string())?;
        if &header[..8] != b"DAF/SPK " || &header[88..96] != b"LTL-IEEE" {
            return Err("pas un SPK DAF petit-boutiste".to_owned());
        }
        let i32_at = |o: usize| i32::from_le_bytes(header[o..o + 4].try_into().unwrap());
        let (nd, ni, forward) = (i32_at(8), i32_at(12), i32_at(76));
        if (nd, ni) != (2, 6) {
            return Err(format!("ND = {nd}, NI = {ni} : un SPK a ND = 2 et NI = 6"));
        }
        let mut segments = Vec::new();
        let mut record = forward;
        while record > 0 {
            let mut buf = [0_u8; 1024];
            file.seek(SeekFrom::Start((record as u64 - 1) * 1024))
                .map_err(|e| e.to_string())?;
            file.read_exact(&mut buf).map_err(|e| e.to_string())?;
            let f64_at = |o: usize| f64::from_le_bytes(buf[o..o + 8].try_into().unwrap());
            let (next, count) = (f64_at(0) as i32, f64_at(16) as usize);
            for k in 0..count {
                let o = 24 + k * 40;
                let ints: Vec<i32> = (0..6)
                    .map(|j| {
                        i32::from_le_bytes(buf[o + 16 + 4 * j..o + 20 + 4 * j].try_into().unwrap())
                    })
                    .collect();
                if ints[3] != 2 {
                    return Err(format!(
                        "segment de type {}, seul le type 2 est lu",
                        ints[3]
                    ));
                }
                segments.push(Segment {
                    target: ints[0],
                    center: ints[1],
                    frame: ints[2],
                    start_et: f64_at(o),
                    end_et: f64_at(o + 8),
                    begin: ints[4] as u64,
                    end: ints[5] as u64,
                    init: 0.0,
                    interval_s: 0.0,
                    record_words: 0,
                    records: 0,
                });
            }
            record = next;
        }
        let mut spk = Self {
            file,
            segments,
            cache: Vec::new(),
        };
        for k in 0..spk.segments.len() {
            let end = spk.segments[k].end;
            let tail = spk.words(end - 3, 4)?;
            let s = &mut spk.segments[k];
            (s.init, s.interval_s, s.record_words, s.records) =
                (tail[0], tail[1], tail[2] as usize, tail[3] as usize);
        }
        Ok(spk)
    }

    /// Les cibles du fichier (sans doublon, dans l'ordre d'apparition).
    pub fn targets(&self) -> Vec<i32> {
        let mut out: Vec<i32> = Vec::new();
        for s in &self.segments {
            if !out.contains(&s.target) {
                out.push(s.target);
            }
        }
        out
    }

    /// `count` mots à partir du mot (1-indexé) `first`.
    fn words(&mut self, first: u64, count: usize) -> Result<Vec<f64>, String> {
        let mut buf = vec![0_u8; count * 8];
        self.file
            .seek(SeekFrom::Start((first - 1) * 8))
            .map_err(|e| e.to_string())?;
        self.file.read_exact(&mut buf).map_err(|e| e.to_string())?;
        Ok(buf
            .as_chunks::<8>()
            .0
            .iter()
            .map(|c| f64::from_le_bytes(*c))
            .collect())
    }

    /// État de `target` par rapport à son centre (le Soleil, 10) à `et` (s TDB depuis J2000), repère J2000, en km et
    /// km/s.
    ///
    /// # Errors
    /// Cible ou date hors du fichier, lecture impossible.
    pub fn state_km(&mut self, target: i32, et: f64) -> Result<[f64; 6], String> {
        let idx = self
            .segments
            .iter()
            .position(|s| s.target == target && s.start_et <= et && et <= s.end_et)
            .ok_or_else(|| format!("cible {target} à ET = {et} hors du fichier"))?;
        let seg = self.segments[idx].clone();
        if seg.center != 10 || seg.frame != 1 {
            return Err(format!(
                "cible {target} : centre {} repère {}, le Soleil (10) et J2000 (1) sont attendus",
                seg.center, seg.frame
            ));
        }
        let rec =
            (((et - seg.init) / seg.interval_s).floor().max(0.0) as usize).min(seg.records - 1);
        let hit = self
            .cache
            .iter()
            .position(|c| c.0 == target && c.1 == idx && c.2 == rec);
        let words = if let Some(p) = hit {
            self.cache[p].3.clone()
        } else {
            let w = self.words(
                seg.begin + (rec * seg.record_words) as u64,
                seg.record_words,
            )?;
            match self.cache.iter().position(|c| c.0 == target) {
                Some(p) => self.cache[p] = (target, idx, rec, w.clone()),
                None => self.cache.push((target, idx, rec, w.clone())),
            }
            w
        };
        let (mid, radius) = (words[0], words[1]);
        let n = (seg.record_words - 2) / 3;
        let s = (et - mid) / radius;
        let mut out = [0.0; 6];
        for axis in 0..3 {
            let c = &words[2 + axis * n..2 + (axis + 1) * n];
            let (value, derivative) = chebyshev(c, s);
            out[axis] = value;
            out[3 + axis] = derivative / radius;
        }
        Ok(out)
    }
}

/// SHA-256 d'un fichier, en hexadécimal.
pub fn sha256_hex(path: &std::path::Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0_u8; 1 << 20];
    loop {
        let n = file.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

/// Les 13 perturbateurs sur la grille journalière : états héliocentriques ICRF/J2000 (m, m/s), du 1er janvier 1975 à
/// 00:00 TDB sur [`Reference27::DAYS`] jours (couvre 1976-01-01 à 2077-01-01 avec les débordements de tronçon).
pub struct Reference27 {
    origin_tdb_s: f64,
    /// `[jour][perturbateur]`.
    states: Vec<[[f64; 6]; 13]>,
}

impl Reference27 {
    pub const DAYS: usize = 38_000;

    /// Construit la table depuis le SPK (taille et empreinte contrôlées).
    ///
    /// # Errors
    /// Fichier absent ou altéré, cible absente.
    pub fn load() -> Result<Self, String> {
        let path = spk_path();
        let mut spk = Spk::open(&path)?;
        if !SPK_SHA256.is_empty() {
            let h = sha256_hex(&path)?;
            if h != SPK_SHA256 {
                return Err(format!(
                    "{} : SHA-256 {h}, {SPK_SHA256} attendu",
                    path.display()
                ));
            }
        }
        let origin_tdb_s = calendar::jan_1_tdb_s(1975);
        let mut states = Vec::with_capacity(Self::DAYS);
        for day in 0..Self::DAYS {
            let t = origin_tdb_s + day as f64 * DAY_S;
            let mut row = [[0.0; 6]; 13];
            for (b, p) in PERTURBERS.iter().enumerate() {
                let x = spk.state_km(p.spice_id, t)?;
                row[b] = x.map(|v| v * 1000.0);
            }
            states.push(row);
        }
        Ok(Self {
            origin_tdb_s,
            states,
        })
    }

    /// État héliocentrique (m, m/s) du perturbateur `index` de [`PERTURBERS`] au nœud `day` (jours depuis 1975-01-01).
    pub fn heliocentric(&self, day: usize, index: usize) -> [f64; 6] {
        self.states[day][index]
    }
}

impl MassiveExtension for Reference27 {
    /// R2 (D59, reserve au controle par D60) : massif recale sur la grille Horizons tous les 16 j.
    fn resync_interval_d(&self) -> f64 {
        pandora_world::region::testmass_start::MASSIVE_RESYNC_INTERVAL_D
    }

    fn extend(&self, node_tdb_s: f64, massive: &mut State) -> Result<(), WorldError> {
        let d = (node_tdb_s - self.origin_tdb_s) / DAY_S;
        if d != d.round() || d < 0.0 || d as usize >= self.states.len() {
            return Err(invalid(format!(
                "modèle de référence : {node_tdb_s} s TDB n'est pas un nœud de 1975 à 2078"
            )));
        }
        let (sun_x, sun_v) = (
            massive.bodies[0].position_m,
            massive.bodies[0].velocity_m_per_s,
        );
        for (p, x) in PERTURBERS.iter().zip(&self.states[d as usize]) {
            massive.bodies.push(BodyState {
                position_m: [0, 1, 2].map(|i| x[i] + sun_x[i]),
                velocity_m_per_s: [0, 1, 2].map(|i| x[3 + i] + sun_v[i]),
                gm_m3_per_s2: p.gm_m3_per_s2(),
                radius_m: p.radius_m(),
            });
        }
        Ok(())
    }
}
